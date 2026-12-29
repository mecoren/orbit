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

use super::tokens::FONT_SM;
use super::widgets;

/// 选项行高（Argus `ITEM`）。
const ITEM: f32 = 32.;
/// 卡与触发钮间距。
const GAP: f32 = 4.;
/// 视口边距。
const MARGIN: f32 = 8.;
/// 卡内边距。
const PAD: f32 = 4.;
/// 打开动画 167ms（Argus widgets.rs 1582-1647）。
const ENTER_MS: u64 = 167;
/// 关闭收回动画 83ms（Argus leaving 档；减少动效时立即摘层）。
const LEAVE_MS: u64 = 83;

/// listbox 收起进度：从当前展开高度线性收场。
///
/// `entered` 是关闭瞬间的入场进度（0..=1）；Argus `widgets.rs` 的离场从
/// 当前高度继续收，而不是把卡面跳回满格再收（入场 167ms 内点外部/选中的
/// 场景尤其明显）。减少动效时由 `begin_leave` 直接摘层，本函数返回 0。
pub fn collapse_progress(entered: f32, leave_elapsed_ms: f32, animate: bool) -> f32 {
    if !animate {
        return 0.;
    }
    let entered = entered.clamp(0., 1.);
    let left = (leave_elapsed_ms / LEAVE_MS as f32).clamp(0., 1.);
    entered * (1. - left)
}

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
/// `app` 用于渲染期读取 `SelectHost`：本钮打开的 listbox 存续期间保持
/// `control_hover` 面（Argus widgets.rs 1419-1424 `if open` 同口径）。
pub fn select_button(
    p: &Palette,
    app: &App,
    id: impl Into<ElementId>,
    current: impl Into<SharedString>,
    options: Vec<SelectOption>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let accessible: SharedString = current.into();
    let hover = p.control_hover;
    let press = p.control_checked;
    let on_pick: SelectPick = Rc::new(on_pick);
    let selected = options
        .iter()
        .position(|option| option.checked)
        .unwrap_or(0);
    let trigger_bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let prepaint_bounds = trigger_bounds.clone();
    // 上一帧的触发钮 bounds 即本钮锚点；与宿主当前锚点相同 = 由本钮打开。
    let open = trigger_bounds.get().is_some_and(|bounds| {
        app.try_global::<SelectHostGlobal>()
            .is_some_and(|handle| handle.0.read(app).matches_trigger(&bounds))
    });
    // Argus `select_with`：所有选项文案同列排布，非当前项 `h_0 + invisible`——
    // 触发钮宽度按最长选项固定，不随当前值变化而抖动。
    let labels: Vec<SharedString> = options.iter().map(|option| option.label.clone()).collect();

    let button = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(32.))
        .pl(px(11.))
        .pr(px(10.))
        .rounded(px(crate::theme::radius_control()))
        // Argus 非 compact select：1px stroke + 控件面，13px/ChevronDown 12。
        .border_1()
        .border_color(p.stroke)
        .bg(if open { hover } else { p.control })
        .relative()
        // 底缘强边与输入框同档（Argus widgets.rs 1393-1407）。
        .child(crate::ui::field::control_edge(p))
        .text_size(crate::theme::font(FONT_SM))
        .text_color(p.ink)
        .role(Role::ComboBox)
        .aria_label(accessible)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press).text_color(p.muted))
        .child(
            div()
                .flex()
                .flex_col()
                .children(labels.into_iter().enumerate().map(|(index, label)| {
                    div()
                        .whitespace_nowrap()
                        .when(index != selected, |slot| {
                            slot.h_0().overflow_hidden().invisible()
                        })
                        .child(label)
                })),
        )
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
            let key = event.keystroke.key.as_str();
            // 展开期间键位交宿主处理，但焦点始终留在本钮（A29-11 / Argus
            // widgets.rs 1468-1538：↑↓/Home/End/Enter/Esc/Tab 都挂在触发钮）。
            if let Some(handle) = cx.try_global::<SelectHostGlobal>() {
                let host = handle.0.clone();
                let is_ours = key_bounds
                    .get()
                    .is_some_and(|bounds| host.read(cx).matches_trigger(&bounds));
                if is_ours {
                    if host.update(cx, |host, cx| host.handle_key(key, window, cx)) {
                        cx.stop_propagation();
                    }
                    return;
                }
            }
            // Argus SelectUp/SelectDown：关闭态按 ↑/↓ 也直接展开 listbox。
            if matches!(key, "enter" | "space" | "down" | "up") {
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
            // 键盘 Enter/Space 已由 `on_key_down` 处理（开/选/收都由宿主键路径
            // 走完）；忽略库内合成的键盘 click，避免减少动效下「选中即摘层 →
            // 同一按键的 click 又把列表重开」。
            if matches!(event, ClickEvent::Keyboard(_)) {
                return;
            }
            let fallback = match event {
                ClickEvent::Mouse(click) => click.down.position,
                _ => window.mouse_position(),
            };
            let anchor = trigger_bounds.get().unwrap_or(Bounds {
                origin: fallback,
                size: size(px(120.), px(32.)),
            });
            // Argus widgets.rs 1330-1334：同一触发钮再次点击 → 收起，
            // 而不是关掉后同帧重新展开。
            if let Some(handle) = cx.try_global::<SelectHostGlobal>() {
                let host = handle.0.clone();
                if host.read(cx).matches_trigger(&anchor) {
                    host.update(cx, |host, cx| host.close(window, cx));
                    return;
                }
            }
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
    /// 触发钮左上角（同一触发钮再次点击要收起）。
    trigger_origin: Point<Pixels>,
    size: Size<Pixels>,
    up: bool,
    /// 完整内容高度（可能大于视口；`scrolls` 由它与卡面高度比较得出）。
    full_height: f32,
    opened: Instant,
    scroll: ScrollHandle,
    on_pick: SelectPick,
    /// 收起动画起点（83ms 高度收拢；None = 展开中/已落定）。
    leaving_at: Option<Instant>,
}

/// 根级 listbox 宿主：独立实体，列表状态不触发整页重绘。
///
/// 焦点始终留在触发钮（Argus widgets.rs 1379 `track_focus` 同口径）：宿主
/// 不持焦点、不抢焦点；键位由触发钮的 `on_key_down` 转给
/// [`SelectHost::handle_key`]，保证触发钮的焦点环在展开期间不丢。
#[derive(Default)]
pub struct SelectHost {
    state: Option<SelectState>,
    seq: u64,
}

impl SelectHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.state.is_some()
    }

    /// 当前 listbox 是否由这条触发钮打开（同一锚点再次点击应收起）。
    pub fn matches_trigger(&self, anchor: &Bounds<Pixels>) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.trigger_origin == anchor.origin)
    }

    pub fn open(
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
        // 卡高 = 行数×行高 + 列表内边距(4×2) + 卡面 1px 上下边框（Argus
        // widgets.rs:1675 `n*ITEM + 10`）。少算边框会把末项底部裁掉 2px。
        let wanted = options.len() as f32 * ITEM + 2. * PAD + 2.;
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
            trigger_origin: anchor.origin,
            size: size(px(width), px(height)),
            up,
            full_height: wanted,
            opened: Instant::now(),
            scroll: ScrollHandle::new(),
            on_pick,
            leaving_at: None,
        });
        // 菜单/下拉打开期间收起背景提示（Argus 同口径）。
        if let Some(handle) = cx.try_global::<crate::ui::tooltip::TooltipHostGlobal>() {
            let host = handle.0.clone();
            host.update(cx, |host, cx| host.dismiss(cx));
        }
        // 焦点保持在触发钮（点击/回车打开时它已聚焦）；宿主不接管键盘。
        // 打开即把当前项滚进可视区（Argus widgets.rs 1549；60 项分钟列表必需）。
        if let Some(state) = &self.state {
            state.scroll.scroll_to_item(active);
        }
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_leave(window, cx);
    }

    /// 收起：83ms 高度收拢后摘层；焦点始终在触发钮，无需归还。
    fn begin_leave(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = &mut self.state else {
            return;
        };
        if state.leaving_at.is_some() {
            return;
        }
        crate::ui::smooth_scroll::cancel(crate::ui::smooth_scroll::seeded_key("select", self.seq));
        state.leaving_at = Some(Instant::now());
        if theme::reduced_motion() {
            self.state = None;
        }
        cx.notify();
    }

    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = &self.state else {
            return;
        };
        if state.leaving_at.is_some() || index >= state.options.len() {
            return;
        }
        let on_pick = state.on_pick.clone();
        let is_same = index == state.selected;
        self.begin_leave(window, cx);
        // Argus widgets.rs 1631：点当前已选项只收起，不回调（避免重复写库）。
        if !is_same {
            on_pick(index, window, cx);
        }
    }

    /// 触发钮转来的键位（Argus widgets.rs 1468-1538：键处理在触发钮上）。
    ///
    /// 返回是否消费了该键；未开/收场中一律 false，交调用方继续按关闭态处理。
    pub fn handle_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(len) = self.state.as_ref().map(|state| state.options.len()) else {
            return false;
        };
        if self
            .state
            .as_ref()
            .is_some_and(|state| state.leaving_at.is_some())
        {
            return false;
        }
        match key {
            "escape" | "tab" => self.close(window, cx),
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
            _ => return false,
        }
        // 键盘移动后把高亮行滚进可视区（Argus widgets.rs 60-64）。
        if let Some(state) = &self.state {
            state.scroll.scroll_to_item(state.active);
        }
        true
    }
}

impl Render for SelectHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 83ms 收起落下后摘层（Argus leaving 档同口径）。
        let leave_done = self
            .state
            .as_ref()
            .and_then(|state| state.leaving_at)
            .is_some_and(|started| started.elapsed().as_millis() as u64 >= LEAVE_MS);
        if leave_done {
            self.state = None;
            return div().into_any_element();
        }
        let Some(state) = &self.state else {
            return div().into_any_element();
        };
        let p = Palette::current(cx);
        let now = Instant::now();
        let motion = !theme::reduced_motion();
        // 入场进度（展开高度 0→100%；减少动效时直接落定）。
        let entered = if motion {
            let elapsed = now.saturating_duration_since(state.opened).as_secs_f32();
            super::motion::ease_out()((elapsed * 1000. / ENTER_MS as f32).min(1.))
        } else {
            1.
        };
        let progress = if let Some(started) = state.leaving_at {
            let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.;
            if elapsed_ms < LEAVE_MS as f32 {
                window.request_animation_frame();
            }
            // Argus widgets.rs 1657-1664：收起为线性 83ms（不是 ease_in）；
            // 入场未播完就关闭时从当前高度收场，不跳回满格。
            collapse_progress(entered, elapsed_ms, motion)
        } else if motion {
            entered
        } else {
            1.
        };
        if progress < 1. && state.leaving_at.is_none() && motion {
            window.request_animation_frame();
        }
        let size = state.size;
        let card_height = (state.full_height * progress).min(f32::from(size.height));
        let card_top = if state.up {
            state.origin.y + px(f32::from(size.height) - card_height)
        } else {
            state.origin.y
        };
        let inner_top = if state.up {
            card_height - state.full_height
        } else {
            0.
        };
        let origin = state.origin;
        let scrolls = state.full_height > f32::from(size.height) + 0.5;
        let selected = state.selected;
        let active = state.active;
        // Argus widgets.rs 1650-1656/1703：收起 83ms 窗内遮罩不再拦截背景点击。
        let interactive = state.leaving_at.is_none();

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
                    .rounded(px(crate::theme::radius_chip()))
                    .whitespace_nowrap()
                    .when(index == active, |row| row.bg(p.hover))
                    .active(move |style| style.bg(p.press))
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
                        if this
                            .state
                            .as_ref()
                            .is_none_or(|state| state.leaving_at.is_some())
                        {
                            return;
                        }
                        if let Some(state) = &mut this.state
                            && state.active != index
                        {
                            state.active = index;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if this
                            .state
                            .as_ref()
                            .is_some_and(|state| state.leaving_at.is_some())
                        {
                            return;
                        }
                        this.pick(index, window, cx);
                        cx.stop_propagation();
                    }))
            })
            .collect::<Vec<_>>();

        let mut card = div()
            .id("orbit-select-card")
            .absolute()
            .left(origin.x)
            .top(card_top)
            .w(size.width)
            .h(px(card_height.max(1.)))
            .rounded(px(crate::theme::radius_menu()))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .text_size(crate::theme::font(13.))
            .text_color(p.ink)
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child({
                let glide_key = crate::ui::smooth_scroll::seeded_key("select", self.seq);
                crate::ui::scrollbar::wheel_glide(
                    &state.scroll,
                    &state.scroll,
                    cx.entity().entity_id(),
                    glide_key,
                )
            })
            .child({
                // 滚动容器 bounds 必须等于卡内可视高度（而不是内容总高）：
                // GPUI 用 content + padding - bounds 算 max_offset，若容器与内容同高，
                // 可滚动距离恒为 0，滚轮与滚动条都会失效。
                let mut list = div()
                    .id(("orbit-select-list", self.seq))
                    .absolute()
                    .left_0()
                    .right_0();
                list = if scrolls {
                    let viewport_height = (f32::from(size.height) - 2.).max(ITEM);
                    if state.up {
                        // 上方弹出时保留「贴底展开」姿态：视口贴卡片底缘向上生长，卡片裁切。
                        list.h(px(viewport_height)).bottom_0()
                    } else {
                        list.h(px(viewport_height)).top_0()
                    }
                } else {
                    list.top(px(inner_top)).h(px(state.full_height))
                };
                list.track_scroll(&state.scroll)
                    .overflow_y_scroll()
                    .p(px(PAD))
                    .when(scrolls, |list| list.pr(px(PAD + 10.)))
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .children(rows)
            });
        // B2：长列表补 Argus 自绘滚动条（10px 槽；行已让出右侧 gutter）。
        if scrolls {
            card = card.child(
                crate::ui::scrollbar::scrollbar(
                    ("orbit-select-scrollbar", self.seq),
                    &state.scroll,
                    p.dark,
                )
                .glide_key(crate::ui::smooth_scroll::seeded_key("select", self.seq)),
            );
        }

        let hit_origin = origin;
        let hit_size = size;
        div()
            .id("orbit-select-overlay")
            .absolute()
            .inset_0()
            // B1：列表外遮罩吞掉点击（否则关掉 listbox 的同一次点击会穿透到背景控件）。
            // 收起窗内不拦截（Argus 仅 interactive 时 occlude）。
            // 不挂 track_focus：焦点始终留在触发钮（A29-11）。
            .when(interactive, |overlay| overlay.occlude())
            // Argus widgets.rs 1755-1768：列表外滚轮收起 listbox 且不滚背后页面。
            .on_scroll(cx.listener(|this, _: &ScrollEvent, window, cx| {
                this.close(window, cx);
                cx.stop_propagation();
            }))
            .on_any_mouse_down(
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    if this
                        .state
                        .as_ref()
                        .is_none_or(|state| state.leaving_at.is_some())
                    {
                        return;
                    }
                    let inside = event.position.x >= hit_origin.x
                        && event.position.x <= hit_origin.x + hit_size.width
                        && event.position.y >= hit_origin.y
                        && event.position.y <= hit_origin.y + hit_size.height;
                    if !inside {
                        this.close(window, cx);
                    }
                }),
            )
            .child(card)
            .into_any_element()
    }
}
