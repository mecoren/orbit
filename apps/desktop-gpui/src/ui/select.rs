//! 共享 select（A9/C14）：当前值按钮 + Argus listbox 形态浮层。
//!
//! 规格取自 Argus `widgets.rs` 的 select（`open_select` / `select_overlay`）：
//! - 列表行 32、内边距 4、卡面 r8、1px `stroke_strong`、不透明 `flyout`、无投影；
//! - 打开 167ms 展开（`ease_out`）、关闭 83ms 收回，不淡入；
//! - 选中项左侧 3×16 强调条；指针移动改 active 行（hover 底），↑/↓/Home/End/
//!   Enter/Space/Esc/Tab，焦点留在浮层上；空间不足时向上弹出；
//! - 点浮层外关闭（同一次点击不吞掉下方控件）。
//!
//! `select_button` 只负责触发钮形态（当前值 + 双箭头 + ComboBox 语义），
//! 列表状态放在根级 `SelectHost`，与菜单宿主分离——listbox 不是菜单。

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::base::ElementExt as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::{self, Palette};

use super::tokens::{FONT_SM, RADIUS};
use super::widgets;

/// 选项行高（Argus `ITEM`）。
const ITEM: f32 = 32.;
/// 卡与触发钮间距。
const GAP: f32 = 4.;
/// 视口边距。
const MARGIN: f32 = 8.;
/// 卡内边距。
const PAD: f32 = 4.;
/// 打开动画 167ms（收起与 MenuHost 同口径即时摘层）。
const ENTER_MS: u64 = 167;

/// 选择回调：被点选项下标（浮层宿主与视图解耦）。
pub type SelectPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// 一个选项：文案 + 是否当前档（当前档左侧画强调条）。
#[derive(Clone, Debug)]
pub struct SelectOption {
    pub label: SharedString,
    pub checked: bool,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            label: label.into(),
            checked,
            disabled: checked,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// 当前值按钮：透明底，hover 出浅面，右侧双箭头；点击展开 listbox。
///
/// `on_pick` 收到被点选项在 `options` 中的下标（当前档 disabled，不会被调）。
pub fn select_button(
    p: &Palette,
    id: impl Into<ElementId>,
    current: impl Into<SharedString>,
    options: Vec<SelectOption>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let current: SharedString = current.into();
    let accessible = current.clone();
    let hover = p.hover;
    let press = p.press;
    let on_pick: SelectPick = Rc::new(on_pick);
    let selected = options
        .iter()
        .position(|option| option.checked)
        .unwrap_or(0);
    let trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let prepaint_bounds = trigger_bounds.clone();

    let button = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(32.))
        .pl(px(11.))
        .pr(px(10.))
        .rounded(px(RADIUS))
        // Argus 非 compact select：1px stroke + 控件面，13px/ChevronDown 12。
        .border_1()
        .border_color(p.stroke)
        .bg(p.control)
        .text_size(crate::theme::font(FONT_SM))
        .text_color(p.ink)
        .role(Role::ComboBox)
        .aria_label(accessible)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press).text_color(p.muted))
        .child(current)
        .child(
            // Argus：触发钮 chevron 取 muted（widgets.rs 1424）。
            widgets::glyph(widgets::icons::CHEVRON_DOWN, 12.).text_color(p.muted),
        )
        .on_prepaint(move |bounds, _window, _cx| prepaint_bounds.set(Some(bounds)));
    let key_options = options.clone();
    let key_pick = on_pick.clone();
    let key_bounds = trigger_bounds.clone();
    widgets::keyboard_focus(button, p.accent)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                let anchor = key_bounds.get().unwrap_or(Bounds {
                    origin: window.mouse_position(),
                    size: size(px(120.), px(32.)),
                });
                open_global(
                    anchor,
                    key_options.clone(),
                    selected,
                    key_pick.clone(),
                    window,
                    cx,
                );
            }
        })
        .on_click(move |event: &ClickEvent, window, cx| {
            let fallback = match event {
                ClickEvent::Mouse(click) => click.down.position,
                _ => window.mouse_position(),
            };
            let anchor = trigger_bounds.get().unwrap_or(Bounds {
                origin: fallback,
                size: size(px(120.), px(32.)),
            });
            open_global(
                anchor,
                options.clone(),
                selected,
                on_pick.clone(),
                window,
                cx,
            );
        })
}

/// 全局 listbox 宿主句柄。
pub struct SelectHostGlobal(pub Entity<SelectHost>);

impl Global for SelectHostGlobal {}

/// 从任意上下文打开 listbox（宿主未装配时静默忽略）。
pub fn open_global(
    anchor: Bounds<Pixels>,
    options: Vec<SelectOption>,
    selected: usize,
    on_pick: SelectPick,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handle) = cx.try_global::<SelectHostGlobal>() else {
        return;
    };
    let host = handle.0.clone();
    host.update(cx, |host, cx| {
        host.open(anchor, options, selected, on_pick, window, cx)
    });
}

struct SelectState {
    options: Vec<SelectOption>,
    selected: usize,
    active: usize,
    /// 卡面最终位置（full height 时的左上角）。
    origin: Point<Pixels>,
    size: Size<Pixels>,
    up: bool,
    /// 打开时完整高度与列表内容高度。
    full_height: f32,
    opened: Instant,
    scroll: ScrollHandle,
    on_pick: SelectPick,
}

/// 根级 listbox 宿主：独立实体，列表状态不触发整页重绘。
pub struct SelectHost {
    focus: FocusHandle,
    state: Option<SelectState>,
    seq: u64,
}

impl SelectHost {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            state: None,
            seq: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }

    fn open(
        &mut self,
        anchor: Bounds<Pixels>,
        options: Vec<SelectOption>,
        selected: usize,
        on_pick: SelectPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if options.is_empty() {
            return;
        }
        self.seq += 1;
        let viewport = window.viewport_size();
        // 按钮宽度之外，长选项也不得被截断（Argus 触发钮按最长选项取宽）。
        let mut width = f32::from(anchor.size.width);
        for option in &options {
            width = width.max(
                f32::from(theme::text_width(
                    option.label.as_ref(),
                    crate::theme::font(13.),
                    window,
                    cx,
                )) + 24.
                    + 3.,
            );
        }
        let width = width.min(f32::from(viewport.width) - 2. * MARGIN);
        let wanted = options.len() as f32 * ITEM + 2. * PAD;
        let below = f32::from(viewport.height - anchor.bottom()) - GAP - MARGIN;
        let above = f32::from(anchor.top()) - GAP - MARGIN;
        let up = below < wanted && above > below;
        let max_height = (if up { above } else { below }).max(ITEM * 3.);
        let height = wanted.min(max_height);
        let top = if up {
            f32::from(anchor.top()) - GAP - height
        } else {
            f32::from(anchor.bottom()) + GAP
        };
        let left = f32::from(anchor.left())
            .min(f32::from(viewport.width) - MARGIN - width)
            .max(MARGIN);
        let active = if selected < options.len() {
            selected
        } else {
            0
        };
        self.state = Some(SelectState {
            options,
            selected,
            active,
            origin: point(px(left), px(top)),
            size: size(px(width), px(height)),
            up,
            full_height: height,
            opened: Instant::now(),
            scroll: ScrollHandle::new(),
            on_pick,
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.state.take().is_some() {
            cx.notify();
        }
    }

    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.state.take() else {
            return;
        };
        if index >= state.options.len() {
            return;
        }
        (state.on_pick)(index, window, cx);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(len) = self.state.as_ref().map(|state| state.options.len()) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" | "tab" => self.close(cx),
            "down" => {
                if let Some(state) = &mut self.state {
                    state.active = (state.active + 1).min(len.saturating_sub(1));
                    cx.notify();
                }
            }
            "up" => {
                if let Some(state) = &mut self.state {
                    state.active = state.active.saturating_sub(1);
                    cx.notify();
                }
            }
            "home" => {
                if let Some(state) = &mut self.state {
                    state.active = 0;
                    cx.notify();
                }
            }
            "end" => {
                if let Some(state) = &mut self.state {
                    state.active = len.saturating_sub(1);
                    cx.notify();
                }
            }
            "enter" | "space" => {
                if let Some(index) = self.state.as_ref().map(|state| state.active) {
                    self.pick(index, window, cx);
                }
            }
            _ => {}
        }
    }
}

impl Render for SelectHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = &self.state else {
            return div().into_any_element();
        };
        let p = Palette::current(cx);
        let now = Instant::now();
        let motion = !theme::reduced_motion();
        let progress = if motion {
            let elapsed = now.saturating_duration_since(state.opened).as_secs_f32();
            super::motion::ease_out()((elapsed * 1000. / ENTER_MS as f32).min(1.))
        } else {
            1.
        };
        if progress < 1. {
            window.request_animation_frame();
        }
        let height = state.full_height * progress;
        let card_top = if state.up {
            state.origin.y + px(state.full_height - height)
        } else {
            state.origin.y
        };
        let inner_top = if state.up {
            height - state.full_height
        } else {
            0.
        };
        let origin = state.origin;
        let size = state.size;
        let scrolls = state.full_height > f32::from(size.height) + 0.5;
        let selected = state.selected;
        let active = state.active;

        let rows = state
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let is_selected = index == selected;
                div()
                    .id(("orbit-select-option", index))
                    .relative()
                    .h(px(ITEM))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .whitespace_nowrap()
                    .when(index == active, |row| row.bg(p.hover))
                    .when(is_selected, move |row| {
                        row.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px((ITEM - 16.) / 2.))
                                .w(px(3.))
                                .h(px(16.))
                                .rounded(px(2.))
                                .bg(p.accent),
                        )
                    })
                    .child(option.label.clone())
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _window, cx| {
                        if let Some(state) = &mut this.state
                            && state.active != index
                        {
                            state.active = index;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            this.pick(index, window, cx);
                            cx.stop_propagation();
                        }),
                    )
            })
            .collect::<Vec<_>>();

        let card = div()
            .id("orbit-select-card")
            .absolute()
            .left(origin.x)
            .top(card_top)
            .w(size.width)
            .h(px(height.max(1.)))
            .rounded(px(theme::RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .text_size(crate::theme::font(13.))
            .text_color(p.ink)
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id(("orbit-select-list", self.seq))
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(inner_top))
                    .h(px(state.full_height))
                    .track_scroll(&state.scroll)
                    .overflow_y_scroll()
                    .p(px(PAD))
                    .when(scrolls, |list| list.pr(px(PAD + 10.)))
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .children(rows),
            );

        let hit_origin = origin;
        let hit_size = size;
        div()
            .id("orbit-select-overlay")
            .absolute()
            .inset_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_any_mouse_down(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if this.state.is_none() {
                    return;
                }
                let inside = event.position.x >= hit_origin.x
                    && event.position.x <= hit_origin.x + hit_size.width
                    && event.position.y >= hit_origin.y
                    && event.position.y <= hit_origin.y + hit_size.height;
                if !inside {
                    this.close(cx);
                }
            }))
            .child(card)
            .into_any_element()
    }
}
