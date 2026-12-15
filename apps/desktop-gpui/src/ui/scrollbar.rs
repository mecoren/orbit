//! Shared scrollbars: a 10 px transparent track and a 4 px rounded thumb.
//! Hover and dragging widen the thumb; scrolling uses the view's scroll handle.
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::Axis;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;
use crate::ui::smooth_scroll;

/// The gutter (`--scrollbar-size`).
pub(crate) const SIZE: f32 = 10.;
/// The shortest thumb: Blink gives an auto-sized custom thumb the platform
/// scrollbar's thickness, 17 px on Windows.
const MIN_THUMB: f32 = 17.;
/// Chromium's page step, as a share of the visible length (`kFractionToStepWhenPaging`).
const PAGE: f32 = 0.875;
/// A held track press repeats after this, then at the repeat interval (Blink's
/// autoscroll timer, which a held spin button uses too).
pub(crate) const REPEAT_DELAY: Duration = Duration::from_millis(250);
pub(crate) const REPEAT_INTERVAL: Duration = Duration::from_millis(50);

/// What the pointer is doing with a scrollbar, kept across frames.
#[derive(Default)]
struct BarState {
    hovered: bool,
    /// While the thumb is held: where in the thumb it was taken.
    grab: Option<Pixels>,
    /// Original offset of a direct touch drag, restored on cancellation.
    touch_start: Option<Point<Pixels>>,
    /// While the track is held: the pointer, and the repeating page steps.
    press: Option<(Point<Pixels>, Task<()>)>,
}

/// The bar's geometry this frame.
#[derive(Clone, Copy)]
struct Geometry {
    axis: Axis,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    visible: Pixels,
    max: Pixels,
}

impl Geometry {
    fn along(&self, point: Point<Pixels>) -> Pixels {
        match self.axis {
            Axis::Vertical => point.y,
            Axis::Horizontal => point.x,
        }
    }

    fn start(&self, bounds: Bounds<Pixels>) -> Pixels {
        self.along(bounds.origin)
    }

    fn length(&self, bounds: Bounds<Pixels>) -> Pixels {
        match self.axis {
            Axis::Vertical => bounds.size.height,
            Axis::Horizontal => bounds.size.width,
        }
    }

    /// The scroll offset (positive, along the axis) that puts the thumb's start at `start`.
    fn offset_for_thumb(&self, start: Pixels) -> Pixels {
        let travel = self.length(self.track) - self.length(self.thumb);
        if travel <= px(0.) {
            return px(0.);
        }
        ((start - self.start(self.track)) / travel * self.max).clamp(px(0.), self.max)
    }
}

/// A scrollbar over the scroller that `handle` tracks.
pub(crate) struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
    axis: Axis,
    /// `::-webkit-scrollbar-track { margin }` at the track's start and end.
    margin: (Pixels, Pixels),
    /// The scroller's border, which the bar sits inside.
    border: Pixels,
    /// The view that paints the scrolled element, when another view paints the bar.
    view: Option<EntityId>,
    /// A horizontal bar in its own rail just below this scroller (the process
    /// table's `.hscroll`), rather than over the scroller's bottom edge.
    rail_below: Option<ScrollHandle>,
    /// 内容总长（虚拟列表不写 `ScrollHandle::max_offset`，由调用方按行高合计下发）。
    content: Option<Pixels>,
    /// 与 `wheel_glide` 共享的滑行 key；设置了才让轨道翻页/连翻走滑行曲线。
    glide_key: Option<u64>,
    dark: bool,
}

/// 给普通滚动容器叠加 Argus 自绘滚动条与滚轮滑行。
///
/// `scroller` 需自行设置尺寸 / `overflow` 并调用 `.track_scroll(handle)`；
/// 返回的容器已 `relative`，调用方可继续追加 `flex_1` / `min_h_0` 等布局样式。
pub(crate) fn scrolled(
    handle: &ScrollHandle,
    key: u64,
    dark: bool,
    view: EntityId,
    bar_id: impl Into<ElementId>,
    scroller: impl IntoElement,
) -> Div {
    div()
        .relative()
        .child(wheel_glide(handle, handle, view, key))
        .child(scroller)
        .child(scrollbar(bar_id, handle, dark).glide_key(key))
}

/// 横向普通滚动容器（看板板面等）的自绘滚动条外壳，其余同 [`scrolled`]。
pub(crate) fn scrolled_horizontal(
    handle: &ScrollHandle,
    key: u64,
    dark: bool,
    view: EntityId,
    bar_id: impl Into<ElementId>,
    scroller: impl IntoElement,
) -> Div {
    div()
        .relative()
        .child(wheel_glide(handle, handle, view, key))
        .child(scroller)
        .child(scrollbar(bar_id, handle, dark).horizontal().glide_key(key))
}

/// 只推进已有滑行目标、不接管滚轮事件的动画驱动。
///
/// 给自带 `on_scroll` 逻辑（日历月/年/时间轴）的容器使用：滚轮行为保持不变，
/// 滚动条轨道翻页与连翻仍走 `glide_to` 曲线。
pub(crate) fn glide_driver(handle: &ScrollHandle, key: u64) -> impl IntoElement {
    let handle = handle.clone();
    canvas(
        move |_, window, _| {
            if smooth_scroll::advance(&handle, key, window) {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// A vertical scrollbar for the scroller tracked by `handle`.
pub(crate) fn scrollbar(id: impl Into<ElementId>, handle: &ScrollHandle, dark: bool) -> Scrollbar {
    Scrollbar {
        id: id.into(),
        handle: handle.clone(),
        axis: Axis::Vertical,
        margin: (px(0.), px(0.)),
        border: px(0.),
        view: None,
        rail_below: None,
        content: None,
        glide_key: None,
        dark,
    }
}

impl Scrollbar {
    /// 横向滚动条（Argus `scrollbar.horizontal()`；轨道贴滚动器底边）。
    pub fn horizontal(mut self) -> Self {
        self.axis = Axis::Horizontal;
        self
    }

    /// 内容总长（虚拟列表可滚动高度的来源；不设则读 `ScrollHandle::max_offset`）。
    pub fn content(mut self, length: Pixels) -> Self {
        self.content = Some(length);
        self
    }

    /// 绑定同滚动容器的滑行 key（与 `wheel_glide` 传同一个 key）。
    pub fn glide_key(mut self, key: u64) -> Self {
        self.glide_key = Some(key);
        self
    }

    /// 滚动器内缩的边框宽度（Argus 菜单滚动条传 1，与卡面 1px 描边对齐）。
    pub fn border(mut self, width: f32) -> Self {
        self.border = px(width);
        self
    }

    fn geometry(&self) -> Option<Geometry> {
        let viewport = self.handle.bounds();
        let border = self.border;
        let offset = self.handle.offset();
        // 虚拟列表只更新 offset/bounds，不写 max_offset：用内容总长推算。
        let explicit_max = |extent: Pixels| -> Pixels {
            match self.content {
                Some(content) => (content - extent - border * 2.).max(px(0.)),
                None => px(0.),
            }
        };
        let (length, max, offset) = match self.axis {
            Axis::Vertical => (
                viewport.size.height,
                match self.content {
                    Some(_) => explicit_max(viewport.size.height),
                    None => self.handle.max_offset().y,
                },
                -offset.y,
            ),
            Axis::Horizontal => (
                viewport.size.width,
                match self.content {
                    Some(_) => explicit_max(viewport.size.width),
                    None => self.handle.max_offset().x,
                },
                -offset.x,
            ),
        };
        // Chromium shows no bar for an overflow under half a pixel either.
        if max < px(0.5) || length <= px(0.) {
            return None;
        }
        let visible = length - border * 2.;
        let track = match self.axis {
            Axis::Vertical => Bounds::new(
                point(
                    viewport.right() - border - px(SIZE),
                    viewport.top() + border + self.margin.0,
                ),
                size(px(SIZE), visible - self.margin.0 - self.margin.1),
            ),
            Axis::Horizontal => Bounds::new(
                point(
                    viewport.left() + border + self.margin.0,
                    match &self.rail_below {
                        Some(above) => above.bounds().bottom(),
                        None => viewport.bottom() - border - px(SIZE),
                    },
                ),
                size(visible - self.margin.0 - self.margin.1, px(SIZE)),
            ),
        };
        let track_length = f32::from(match self.axis {
            Axis::Vertical => track.size.height,
            Axis::Horizontal => track.size.width,
        })
        .floor();
        if track_length <= 0. {
            return None;
        }
        // Blink: the thumb's share of the track is the visible share of the
        // content, rounded; its position is truncated, but never 0 once scrolled.
        let total = f32::from(visible + max);
        let thumb_length = (f32::from(visible) / total * track_length)
            .round()
            .max(MIN_THUMB)
            .min(track_length);
        let position = (f32::from(offset.clamp(px(0.), max)) * (track_length - thumb_length)
            / f32::from(max))
        .max(0.);
        let position = if position > 0. && position < 1. {
            1.
        } else {
            position.trunc()
        };
        let thumb = match self.axis {
            Axis::Vertical => Bounds::new(
                point(track.left(), track.top() + px(position)),
                size(px(SIZE), px(thumb_length)),
            ),
            Axis::Horizontal => Bounds::new(
                point(track.left() + px(position), track.top()),
                size(px(thumb_length), px(SIZE)),
            ),
        };
        Some(Geometry {
            axis: self.axis,
            track,
            thumb,
            visible,
            max,
        })
    }
}

pub(crate) struct ScrollbarPrepaint {
    geometry: Geometry,
    hitbox: Hitbox,
    state: Rc<RefCell<BarState>>,
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = Option<ScrollbarPrepaint>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // No room taken, so the scrolled content's size is the content's own.
        let mut style = Style {
            position: Position::Absolute,
            ..Default::default()
        };
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = px(0.).into();
        style.size.height = px(0.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
        let state = window.with_element_state(id?, |state: Option<Rc<RefCell<BarState>>>, _| {
            let state = state.unwrap_or_default();
            (state.clone(), state)
        });
        let Some(geometry) = self.geometry() else {
            // Nothing to scroll: a held thumb or track lets go.
            *state.borrow_mut() = BarState::default();
            return None;
        };
        // Over the bar the content gets no hover or clicks, but the wheel still scrolls it.
        let hitbox = window.insert_hitbox(geometry.track, HitboxBehavior::BlockMouseExceptScroll);
        Some(ScrollbarPrepaint {
            geometry,
            hitbox,
            state,
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(ScrollbarPrepaint {
            geometry,
            hitbox,
            state,
        }) = prepaint.take()
        else {
            return;
        };
        let active = {
            let state = state.borrow();
            state.hovered || state.grab.is_some()
        };
        // `border: 3px solid transparent` (2 px when active) with `border-radius:
        // 10px`, which CSS scales down to half the box's narrower side.
        let inset = px(if active { 2. } else { 3. });
        let thumb = geometry.thumb;
        let outer = (thumb.size.width.min(thumb.size.height) / 2.).min(px(10.));
        let fill = Bounds::new(
            thumb.origin + point(inset, inset),
            size(
                thumb.size.width - inset * 2.,
                thumb.size.height - inset * 2.,
            ),
        );
        let color = thumb_color(self.dark, active);
        if fill.size.width > px(0.) && fill.size.height > px(0.) {
            window
                .paint_quad(gpui_kit::fill(fill, color).corner_radii((outer - inset).max(px(0.))));
        }
        window.set_cursor_style(CursorStyle::Arrow, &hitbox);

        let painter = window.current_view();
        let scroller = self.view.unwrap_or(painter);
        let notify = move |cx: &mut App| {
            cx.notify(painter);
            if scroller != painter {
                cx.notify(scroller);
            }
        };
        let handle = self.handle.clone();
        let axis = geometry.axis;
        let set_along = move |handle: &ScrollHandle, value: Pixels| {
            let mut offset = handle.offset();
            match axis {
                Axis::Vertical => offset.y = -value,
                Axis::Horizontal => offset.x = -value,
            }
            handle.set_offset(offset);
        };

        window.on_mouse_event({
            let state = state.clone();
            let hitbox = hitbox.clone();
            let handle = handle.clone();
            move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let mut bar = state.borrow_mut();
                match event.phase {
                    TouchPhase::Started => {
                        if !hitbox.is_hovered(window)
                            || !geometry.thumb.contains(&event.start_position)
                        {
                            return;
                        }
                        bar.touch_start = Some(handle.offset());
                        bar.grab = Some(
                            geometry.along(event.start_position) - geometry.start(geometry.thumb),
                        );
                        bar.press = None;
                        window.prevent_default();
                    }
                    TouchPhase::Moved | TouchPhase::Ended if bar.touch_start.is_some() => {
                        let start = geometry.along(event.position) - bar.grab.unwrap_or_default();
                        set_along(&handle, geometry.offset_for_thumb(start));
                        if event.phase == TouchPhase::Ended {
                            bar.touch_start = None;
                            bar.grab = None;
                        }
                    }
                    TouchPhase::Cancelled if bar.touch_start.is_some() => {
                        handle.set_offset(bar.touch_start.take().unwrap());
                        bar.grab = None;
                    }
                    _ => return,
                }
                bar.hovered = false;
                notify(cx);
                cx.stop_propagation();
            }
        });

        window.on_mouse_event({
            let state = state.clone();
            let hitbox = hitbox.clone();
            let handle = handle.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let mut state = state.borrow_mut();
                if state.touch_start.is_some() {
                    return;
                }
                if let Some(grab) = state.grab {
                    if event.pressed_button == Some(MouseButton::Left) {
                        let start = geometry.along(event.position) - grab;
                        set_along(&handle, geometry.offset_for_thumb(start));
                        notify(cx);
                        return;
                    }
                    state.grab = None;
                    notify(cx);
                }
                if let Some((pointer, _)) = state.press.as_mut() {
                    *pointer = event.position;
                }
                let hovered = hitbox.is_hovered(window) && geometry.thumb.contains(&event.position);
                if hovered != state.hovered {
                    state.hovered = hovered;
                    notify(cx);
                }
            }
        });

        window.on_mouse_event({
            let state = state.clone();
            let hitbox = hitbox.clone();
            let handle = handle.clone();
            let glide_key = self.glide_key;
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                    return;
                }
                cx.stop_propagation();
                if event.button != MouseButton::Left {
                    return;
                }
                let mut bar = state.borrow_mut();
                if geometry.thumb.contains(&event.position) {
                    bar.grab =
                        Some(geometry.along(event.position) - geometry.start(geometry.thumb));
                    bar.hovered = true;
                    notify(cx);
                    return;
                }
                // A track press pages toward the pointer, then repeats while held
                // until the thumb reaches it.
                page_toward(&handle, geometry, event.position, glide_key);
                notify(cx);
                let repeat = {
                    let state = state.clone();
                    let handle = handle.clone();
                    window.spawn(cx, async move |cx| {
                        cx.background_executor().timer(REPEAT_DELAY).await;
                        loop {
                            let pointer = state.borrow().press.as_ref().map(|(p, _)| *p);
                            let Some(pointer) = pointer else {
                                break;
                            };
                            let moved = cx
                                .update(|_, cx| {
                                    let moved = page_toward(&handle, geometry, pointer, glide_key);
                                    if moved {
                                        notify(cx);
                                    }
                                    moved
                                })
                                .unwrap_or(false);
                            if !moved {
                                break;
                            }
                            cx.background_executor().timer(REPEAT_INTERVAL).await;
                        }
                    })
                };
                bar.press = Some((event.position, repeat));
            }
        });

        window.on_mouse_event({
            let state = state.clone();
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                let mut state = state.borrow_mut();
                if state.grab.is_none() && state.press.is_none() {
                    return;
                }
                state.grab = None;
                state.press = None;
                state.hovered =
                    hitbox.is_hovered(window) && geometry.thumb.contains(&event.position);
                notify(cx);
            }
        });
    }
}

/// Pages toward `pointer` from the current offset, unless the thumb will
/// already be under it. Returns whether it moved.
///
/// 官方 GPUI 没有 vendor 的滚轮滑行：这里直接落到目标偏移（`set_offset`），
/// 页步进失去缓动但按下/长按的语义不变。
fn page_toward(
    handle: &ScrollHandle,
    geometry: Geometry,
    pointer: Point<Pixels>,
    glide_key: Option<u64>,
) -> bool {
    let target = match glide_key {
        Some(key) => smooth_scroll::target_offset(handle, key),
        None => handle.offset(),
    };
    let target_along = match geometry.axis {
        Axis::Vertical => -target.y,
        Axis::Horizontal => -target.x,
    };
    // Where the thumb will be once the running page step lands.
    let travel = geometry.length(geometry.track) - geometry.length(geometry.thumb);
    let start = geometry.start(geometry.track)
        + if geometry.max > px(0.) {
            travel * (target_along / geometry.max).clamp(0., 1.)
        } else {
            px(0.)
        };
    let end = start + geometry.length(geometry.thumb);
    let at = geometry.along(pointer);
    let step = geometry.visible * PAGE;
    let next = if at < start {
        target_along - step
    } else if at >= end {
        target_along + step
    } else {
        return false;
    };
    let to = match geometry.axis {
        Axis::Vertical => point(target.x, -next),
        Axis::Horizontal => point(-next, target.y),
    };
    let before = handle.offset();
    let to = point(
        to.x.clamp(-handle.max_offset().x, px(0.)),
        to.y.clamp(-handle.max_offset().y, px(0.)),
    );
    if to == before {
        return false;
    }
    if let Some(key) = glide_key
        && !crate::theme::reduced_motion()
    {
        return smooth_scroll::glide_to(handle, key, to);
    }
    handle.set_offset(to);
    true
}

fn thumb_color(dark: bool, active: bool) -> Hsla {
    // Palette 的 scroll-thumb 令牌（与库内滚动条主题同源）。
    let palette = Palette::of(dark);
    if active {
        palette.scroll_thumb_hover
    } else {
        palette.scroll_thumb
    }
}

/// Wheel notches over a scroller. Paint it before the scroller: it takes the
/// notch in the capture phase, converts line/page deltas with Argus's smooth
/// scroll curve, and advances the glide during prepaint.
///
/// `key` must match the `glide_key` given to the scroller's scrollbar (if any).
/// `view` paints the scroller and is notified on wheel input.
pub(crate) fn wheel_glide(
    vertical: &ScrollHandle,
    horizontal: &ScrollHandle,
    view: EntityId,
    key: u64,
) -> impl IntoElement {
    let vertical = vertical.clone();
    let horizontal = horizontal.clone();
    let horizontal_slot = smooth_scroll::horizontal_key(key);
    let advance_vertical = vertical.clone();
    let advance_horizontal = horizontal.clone();
    canvas(
        move |bounds, window, _| {
            let mut active = smooth_scroll::advance(&advance_vertical, key, window);
            active |= smooth_scroll::advance(&advance_horizontal, horizontal_slot, window);
            if active {
                window.request_animation_frame();
            }
            window.insert_hitbox(bounds, HitboxBehavior::Normal)
        },
        move |_, hitbox, window, _| {
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture
                    || event.touch_phase != TouchPhase::Moved
                    || !hitbox.should_handle_scroll(window)
                {
                    return;
                }
                // A wheel set to scroll one screen at a time is delivered as
                // lines by the platform; precise pixel deltas stay with the
                // scroller's own handling.
                let amount = match event.delta {
                    ScrollDelta::Lines(lines) => lines,
                    ScrollDelta::Pixels(_) => return,
                };
                let (axis, amount) = wheel_axis(amount, event.modifiers.shift);
                let body = vertical.bounds();
                let header = horizontal.bounds();
                let rail = Bounds::new(
                    point(header.left(), body.bottom()),
                    size(header.size.width, px(SIZE)),
                );
                if !body.contains(&event.position)
                    && (axis == Axis::Vertical
                        || (!header.contains(&event.position) && !rail.contains(&event.position)))
                {
                    return;
                }
                let handle = if axis == Axis::Horizontal {
                    &horizontal
                } else {
                    &vertical
                };
                if amount.x == 0. && amount.y == 0. {
                    return;
                }
                let target_key = if axis == Axis::Horizontal {
                    horizontal_slot
                } else {
                    key
                };
                let moved = if crate::theme::reduced_motion() {
                    smooth_scroll::scroll_lines_now(handle, amount)
                } else {
                    smooth_scroll::wheel_lines(handle, target_key, amount)
                };
                if moved {
                    cx.notify(view);
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

/// The axis a notch of `amount` (lines) scrolls along, and the amount on it.
fn wheel_axis(amount: Point<f32>, shift: bool) -> (Axis, Point<f32>) {
    // Windows already maps Shift+wheel to x. Synthetic and other platform events
    // can retain y, so only map it when x is empty.
    if shift && amount.x == 0. {
        (Axis::Horizontal, point(amount.y, 0.))
    } else if amount.x.abs() > amount.y.abs() {
        (Axis::Horizontal, point(amount.x, 0.))
    } else {
        (Axis::Vertical, point(0., amount.y))
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::{Axis, point, wheel_axis};
    #[test]
    fn horizontal_wheels_and_shift_wheels_keep_their_direction() {
        assert_eq!(
            wheel_axis(point(0., -3.), true),
            (Axis::Horizontal, point(-3., 0.))
        );
        assert_eq!(
            wheel_axis(point(3., 0.), true),
            (Axis::Horizontal, point(3., 0.))
        );
        assert_eq!(
            wheel_axis(point(-3., 0.), false),
            (Axis::Horizontal, point(-3., 0.))
        );
        assert_eq!(
            wheel_axis(point(0., -3.), false),
            (Axis::Vertical, point(0., -3.))
        );
    }
}
