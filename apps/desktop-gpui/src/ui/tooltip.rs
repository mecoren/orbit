//! 系统提示浮层：Argus `widgets::tooltip` 口径。
//!
//! 12px 系统提示字体、行高 4/3、`tip` 底 + 1px `stroke`、圆角 4、
//! 内边距 6/4、500ms 悬停延迟、无投影（库默认投影由样式覆盖关闭）。

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

/// 悬停多久后出现（Argus 菜单/表格一致 500ms）。
pub fn delay() -> Duration {
    Duration::from_millis(500)
}

/// 菜单 / 锚定选择浮层已打开时不再弹提示。
///
/// Argus widgets.rs 496-502：浮层打开会先 dismiss 一次，但背景控件的 hover
/// 仍会重新排队；这里在排队入口与真正显示前各挡一次，避免提示越过浮层。
fn overlay_open(cx: &App) -> bool {
    cx.try_global::<super::menu::MenuHostGlobal>()
        .is_some_and(|handle| handle.0.read(cx).is_open())
        || cx
            .try_global::<super::select::SelectHostGlobal>()
            .is_some_and(|handle| handle.0.read(cx).is_open())
}

/// 统一规格的提示浮层。
pub fn tooltip(palette: &Palette, text: impl Into<SharedString>) -> Tooltip {
    Tooltip::new(text.into())
        .font(theme::fonts::tooltip_font())
        .text_size(crate::theme::font(12.))
        .line_height(relative(4. / 3.))
        // Arke tooltip：overlay 面、圆角 8、内边距 8×4、12px。
        .bg(palette.flyout)
        .border_color(palette.flyout)
        .rounded(px(8.))
        .py(px(4.))
        .px(px(8.))
}

/// 自定义提示宿主：Argus 规格（12px/4:3、popover 底、r6、无投影、500ms 延迟）。
pub struct TooltipHost {
    state: Option<TooltipState>,
    seq: u64,
}

struct TooltipState {
    text: SharedString,
    anchor: Bounds<Pixels>,
    /// 指针位置（真实悬停路径）：Argus/gpui 以光标右下 (1,1) 为锚，
    /// 越界才上/左翻。None = 合成锚点（截图探针/表格列拖拽提示）。
    pointer: Option<Point<Pixels>>,
    seq: u64,
    /// 单元格提示的最大宽（Argus `tips.rs` 420 换行档）；None = 单行自然宽。
    max_width: Option<f32>,
    #[allow(dead_code)]
    opened: Instant,
}

/// 全局提示宿主句柄（任意视图/控件经 `trigger` 注册悬停）。
pub struct TooltipHostGlobal(pub Entity<TooltipHost>);

impl Global for TooltipHostGlobal {}

impl Default for TooltipHost {
    fn default() -> Self {
        Self::new()
    }
}

impl TooltipHost {
    pub fn new() -> Self {
        Self {
            state: None,
            seq: 0,
        }
    }

    pub fn show(
        &mut self,
        text: SharedString,
        anchor: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.show_limited(text, anchor, None, cx)
    }

    /// 指定最大宽的提示：超宽按 Argus 表格单元格提示换行（`tips.rs` 420）。
    pub fn show_limited(
        &mut self,
        text: SharedString,
        anchor: Bounds<Pixels>,
        max_width: Option<f32>,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.seq += 1;
        self.state = Some(TooltipState {
            text,
            anchor,
            pointer: None,
            seq: self.seq,
            max_width,
            opened: Instant::now(),
        });
        cx.notify();
        self.seq
    }

    /// 真实悬停路径：以指针位置为锚（Argus/gpui `bounds = mouse + (1,1)`，
    /// 越界右/下翻到指针左侧/上方）。
    pub fn show_at_pointer(
        &mut self,
        text: SharedString,
        pointer: Point<Pixels>,
        max_width: Option<f32>,
        cx: &mut Context<Self>,
    ) -> u64 {
        self.seq += 1;
        self.state = Some(TooltipState {
            text,
            anchor: Bounds::new(pointer, size(px(1.), px(1.))),
            pointer: Some(pointer),
            seq: self.seq,
            max_width,
            opened: Instant::now(),
        });
        cx.notify();
        self.seq
    }

    /// 只在当前展示的仍是 `seq` 时才收起（用于 300ms 宽限期内被新提示顶替的场景）。
    pub fn hide_if(&mut self, seq: u64, cx: &mut Context<Self>) {
        if self.state.as_ref().is_some_and(|state| state.seq == seq) {
            self.hide(cx);
        }
    }

    /// 当前是否有提示在屏（宽限期内移入相邻目标应立即换文案，不重等 500ms）。
    pub fn is_visible(&self) -> bool {
        self.state.is_some()
    }

    /// 菜单/浮层打开时立即收起（Argus `menus::in_the_way` 同口径）。
    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.hide(cx);
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        if self.state.take().is_some() {
            cx.notify();
        }
    }
}

impl Render for TooltipHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = &self.state else {
            return div().into_any_element();
        };
        let p = Palette::current(cx);
        let viewport = window.viewport_size();
        // 与渲染同字体逐行实测（shape_line），不再按字符估算；
        // 单元格提示超宽按 max_width 换行（Argus tips.rs 420），显式换行也计入行数。
        let mut max_line = 0f32;
        let mut wrapped_lines = 0f32;
        for line in state.text.split('\n') {
            let measured = f32::from(theme::text_width_with(
                line,
                crate::theme::font(12.),
                theme::fonts::tooltip_font(),
                window,
            ));
            max_line = max_line.max(measured);
            wrapped_lines += 1.;
        }
        let content_width = (max_line + 16.).min(state.max_width.unwrap_or(f32::MAX));
        let width = content_width.clamp(24., f32::from(viewport.width) - 24.);
        let lines = if state.max_width.is_some() {
            (max_line / (width - 16.).max(1.)).ceil().max(1.) * wrapped_lines
        } else {
            wrapped_lines
        };
        let height = lines * (4. / 3. * 12.) + 8.;
        // 真实悬停：gpui 把提示视图放在指针 +(1,1)，Argus 的提示卡自带 m3
        // （12px）边距，因此可见卡面离指针 12px；右/下越界翻到另一侧。
        let (x, y) = if let Some(mouse) = state.pointer {
            let gap = px(12.);
            let mut x = mouse.x + gap;
            let mut y = mouse.y + gap;
            if x + px(width) > viewport.width - px(12.) {
                x = mouse.x - px(width) - gap;
            }
            if y + px(height) > viewport.height - px(12.) {
                y = mouse.y - px(height) - gap;
            }
            (x.max(px(12.)), y.max(px(12.)))
        } else {
            let center = state.anchor.center().x;
            let x = (center - px(width / 2.))
                .max(px(12.))
                .min(viewport.width - px(width) - px(12.));
            // Argus/gpui 默认优先上方，空间不足才下翻。
            let above = state.anchor.origin.y - px(height) - px(12.);
            let below = state.anchor.origin.y + state.anchor.size.height + px(12.);
            let y = if above >= px(12.) {
                above
            } else if below + px(height) <= viewport.height - px(12.) {
                below
            } else {
                (state.anchor.origin.y - px(height) - px(12.)).max(px(12.))
            };
            (x, y)
        };
        let tip = div()
            .absolute()
            .left(x)
            .top(y)
            .w(px(width))
            // Arke tooltip：overlay 面、px8/py4、r8、elev_tooltip。
            .px(px(8.))
            .py(px(4.))
            .rounded(px(8.))
            .bg(p.flyout)
            .shadow(super::motion::tooltip_shadow(p.dark))
            .font(theme::fonts::tooltip_font())
            .text_size(crate::theme::font(12.))
            .line_height(relative(4. / 3.))
            .text_color(p.ink)
            .when(state.max_width.is_some(), |tip| tip.whitespace_normal())
            .when(state.max_width.is_none(), |tip| tip.whitespace_nowrap())
            // R74：提示改为 110ms 淡入 + 2px 上浮（原先瞬显像闪出）；时长走
            // motion::duration()，减弱动效归零直接落位；消失仍即时（输入即收起）。
            .child(state.text.clone())
            .with_animation(
                ("tooltip-enter", state.seq),
                Animation::new(super::motion::duration(Duration::from_millis(
                    super::motion::TOOLTIP_ENTER_MS,
                )))
                .with_easing(super::motion::ease_out()),
                move |tip, delta| {
                    let (opacity, rise) = super::motion::tooltip_enter(delta);
                    tip.opacity(opacity).top(y + px(rise))
                },
            )
            .into_any_element();
        InputDismiss {
            child: tip,
            weak: cx.entity().downgrade(),
        }
        .into_any_element()
    }
}

/// 在提示渲染期挂全局输入监听：按下 / 滚轮 / 任意键盘输入立即收起
/// （Argus `tips.rs` 397-457：键盘隐藏 + capture 阶段 mousedown/scroll dismiss）。
struct InputDismiss {
    child: AnyElement,
    weak: WeakEntity<TooltipHost>,
}

impl Element for InputDismiss {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        // 只在 paint 阶段注册（window.debug_assert_paint 约束）。
        let weak = self.weak.clone();
        window.on_mouse_event(move |_: &MouseDownEvent, _phase, _window, cx| {
            weak.update(cx, |host, cx| host.hide(cx)).ok();
        });
        let weak = self.weak.clone();
        window.on_mouse_event(move |_: &ScrollEvent, _phase, _window, cx| {
            weak.update(cx, |host, cx| host.hide(cx)).ok();
        });
        let weak = self.weak.clone();
        window.on_key_event(move |_: &KeyDownEvent, _phase, _window, cx| {
            weak.update(cx, |host, cx| host.hide(cx)).ok();
        });
        self.child.paint(window, cx);
    }
}

/// 悬停提示包装元素：除 `IntoElement` 外还实现 `Selectable`，
/// 因而可以直接作为 `Popover::trigger`（其触发件要求 `Selectable`）。
pub struct TooltipTrigger {
    inner: Stateful<Div>,
    selected: bool,
}

impl IntoElement for TooltipTrigger {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        self.inner.into_any_element()
    }
}

impl gpui_kit::base::Selectable for TooltipTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

/// 任意控件套一层悬停提示：500ms 后显示，移出立即收起。
///
/// 回调不抢焦点、不改变布局；`id` 在本窗口内唯一即可。
pub fn trigger<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    trigger_delay(id, text, Duration::from_millis(500), child, cx)
}

/// 指定延迟的悬停提示（描述预览等用户可配延迟的场景）。
pub fn trigger_delay<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    delay: Duration,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    trigger_with(id, text, delay, None, |inner| inner, child, cx)
}

/// 带布局样式与最大宽的悬停提示（表格截断单元格：保持 flex 宽度 + 420px 换行）。
pub fn trigger_styled<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    max_width: Option<f32>,
    style: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    trigger_with(
        id,
        text,
        Duration::from_millis(500),
        max_width,
        style,
        child,
        cx,
    )
}

fn trigger_with<T: 'static>(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    delay: Duration,
    max_width: Option<f32>,
    style: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> TooltipTrigger {
    let text: SharedString = text.into();
    let token = Rc::new(Cell::new(0u64));
    let shown = Rc::new(Cell::new(0u64));
    let token_writer = token.clone();
    let inner =
        div()
            .id(id)
            .relative()
            .on_hover(cx.listener(move |_this, hovered: &bool, window, cx| {
                let Some(handle) = cx.try_global::<TooltipHostGlobal>() else {
                    return;
                };
                let host = handle.0.clone();
                if *hovered {
                    if overlay_open(cx) {
                        return;
                    }
                    // Argus dwell 口径：提示仍在屏（300ms 宽限内）时移到相邻目标立即换文案，
                    // 不重等 500ms；已收起才走完整延迟。
                    let wait = if host.read(cx).is_visible() {
                        Duration::ZERO
                    } else {
                        delay
                    };
                    // 指针位置在进 hover 时冻结：提示以光标右下为锚（Argus 同口径）。
                    let pointer = window.mouse_position();
                    let next = token_writer.get() + 1;
                    token_writer.set(next);
                    let text = text.clone();
                    let token = token.clone();
                    let shown = shown.clone();
                    cx.spawn(async move |_this, cx| {
                        cx.background_executor().timer(wait).await;
                        if token.get() != next {
                            return;
                        }
                        let seq = host.update(cx, |host, cx| {
                            if overlay_open(cx) {
                                return 0;
                            }
                            host.show_at_pointer(text, pointer, max_width, cx)
                        });
                        shown.set(seq);
                    })
                    .detach();
                } else {
                    // Argus/gpui：移出后 300ms 宽限，期内重新进入则取消收起。
                    let next = token_writer.get() + 1;
                    token_writer.set(next);
                    let token = token.clone();
                    let shown = shown.clone();
                    cx.spawn(async move |_this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(300))
                            .await;
                        if token.get() != next {
                            return;
                        }
                        let seq = shown.get();
                        host.update(cx, |host, cx| host.hide_if(seq, cx));
                    })
                    .detach();
                }
            }));
    let inner = style(inner).child(child);
    TooltipTrigger {
        inner,
        selected: false,
    }
}
