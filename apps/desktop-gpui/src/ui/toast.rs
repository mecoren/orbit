//! Argus Toast：右下角浮起卡片，操作反馈替代状态栏常驻文案。
//!
//! 规格取自 Argus `dialogs/toasts.rs:219-340`：
//! - 容器右下 20/40、宽 `min(380, 视口-40)`、栈间距 8；
//! - 卡面 `flyout` 实底 + 1px `stroke_strong` + 8 圆角 + Arke 轻投影；
//! - `pl12 pr8 py10`、gap10、13px；图标 16，成功/信息 accent、错误 danger；
//! - 进 260ms 弹簧单次（R74），出 120ms `EXIT`（右滑 24 + 淡出 + 槽位高度同步收起）；
//! - 停留 5s（Argus 默认），hover 暂停、移开再留 2.5s。
//!
//! R75 生命周期收口：停留倒计时由 250ms ticker 驱动，但**退场移除**交给与视觉
//! 同档（`leave_ms`）的精确到期定时器——不再被下一个 tick 提前切尾，也不再淡出后
//! 留 0–250ms 透明占位导致兄弟卡延迟瞬跳；减少动效时 `leave_ms = 0` 当帧移除。

use gpui_kit::base::ElementExt as _;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::Palette;

use super::motion;
use super::tokens::{FONT_SM, SPACE_TEN};
use super::widgets;

/// 反馈类型（决定图标与颜色）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
}

/// 卡内动作回调（点击后先收卡再执行）。
pub type ToastCallback = std::rc::Rc<dyn Fn(&mut Window, &mut App)>;

/// 卡内动作钮（标签 + 危险档 + 回调）。
pub type ToastActionRow = (SharedString, bool, ToastCallback);

/// Toast 上的动作钮（推迟提醒/查看任务等）；点击先收卡再执行。
#[derive(Clone)]
pub struct ToastActionItem {
    pub label: SharedString,
    pub danger: bool,
    pub action: ToastCallback,
}

impl ToastActionItem {
    pub fn new(
        label: impl Into<SharedString>,
        action: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            danger: false,
            action: std::rc::Rc::new(action),
        }
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

impl ToastKind {
    fn icon(self) -> &'static str {
        match self {
            ToastKind::Success => widgets::icons::CHECK,
            ToastKind::Info => widgets::icons::INFO,
            ToastKind::Error => "icons/triangle-alert.svg",
        }
    }

    fn color(self, palette: &Palette) -> Hsla {
        match self {
            ToastKind::Success | ToastKind::Info => palette.accent,
            ToastKind::Error => palette.danger,
        }
    }
}

/// 一条 Toast 的运行态。时长字段由壳层 tick 递减，纯数据便于单测。
#[derive(Clone)]
pub struct ToastEntry {
    pub id: u64,
    pub text: SharedString,
    pub kind: ToastKind,
    /// 可选标题（提醒到期等两行结构）。
    pub title: Option<SharedString>,
    /// 卡内动作钮。
    pub actions: Vec<ToastActionItem>,
    /// 指针悬停时暂停倒计时。
    pub hovered: bool,
    /// 已进入视觉退场（默认 120ms，与 `motion::EXIT` 同档）。
    pub leaving: bool,
    /// 停留剩余毫秒（默认 5000，Argus toast 默认档）。
    pub remaining_ms: u32,
    /// 退场剩余毫秒（默认 120；减少动效为 0）。
    pub leave_ms: u32,
    /// 进入退场的本地时刻：绘制帧据此计算高度收起与淡出的当前进度。
    pub leaving_at: Option<std::time::Instant>,
}

impl ToastEntry {
    pub fn new(id: u64, text: impl Into<SharedString>, kind: ToastKind) -> Self {
        Self {
            id,
            text: text.into(),
            kind,
            title: None,
            actions: Vec::new(),
            hovered: false,
            leaving: false,
            remaining_ms: 5000,
            leave_ms: LEAVE_DURATION_MS as u32,
            leaving_at: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn action(mut self, action: ToastActionItem) -> Self {
        self.actions.push(action);
        self
    }

    /// 覆盖停留时长（提醒到期卡 10s，普通卡 5s）。
    pub fn dwell(mut self, ms: u32) -> Self {
        self.remaining_ms = ms;
        self
    }
}

/// 关闭回调（点 × 或动作钮后收卡）。
pub type DismissHandler = std::rc::Rc<dyn Fn(u64, &mut Window, &mut App)>;

/// 按文案归类：失败/错误 → 错误，已/成功 → 成功，其余信息。
///
/// 壳层历史上有 50+ 处 `notice = Some(...)`，统一在此归类，避免逐点改口。
pub fn classify(text: &str) -> ToastKind {
    if text.contains("失败") || text.contains("错误") || text.contains("无法") {
        ToastKind::Error
    } else if text.starts_with('已') || text.contains("成功") {
        ToastKind::Success
    } else {
        ToastKind::Info
    }
}

/// 悬停回调（多张卡共享同一实例）：`(id, hovered)`。
pub type HoverHandler = std::rc::Rc<dyn Fn(u64, bool, &mut Window, &mut App)>;

/// 退场时长（毫秒）：与 `motion::EXIT`（120ms）同源，替换原 167ms 硬编码。
pub const LEAVE_DURATION_MS: u64 = motion::EXIT.as_millis() as u64;

/// 当前动效偏好下的退场时长（毫秒）：减少动效为 0（当帧移除，不留占位空盒）。
pub fn leave_ms(reduced: bool) -> u32 {
    if reduced { 0 } else { LEAVE_DURATION_MS as u32 }
}

/// Toast 退场单帧姿态：槽位高度倍率、卡面不透明度、右滑距离与是否播完。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastExitPose {
    pub slot: f32,
    pub opacity: f32,
    pub offset_x: f32,
    pub done: bool,
}

/// 退场曲线：120ms 内槽位高度与不透明度同步从 1 → 0（`ease_in` 位移），
/// 卡面右滑 24px。槽位收起到 0 时配 `-8 * (1 - slot)` 负下边距精确抵消栈间距，
/// 净占位归零；兄弟卡随槽位连续上移，定时移除那一帧零跳变。
pub fn toast_exit_pose(elapsed_ms: f32, reduced: bool) -> ToastExitPose {
    if reduced || elapsed_ms >= LEAVE_DURATION_MS as f32 {
        return ToastExitPose {
            slot: 0.,
            opacity: 0.,
            offset_x: 24.,
            done: true,
        };
    }
    let t = (elapsed_ms.max(0.) / LEAVE_DURATION_MS as f32).clamp(0., 1.);
    let e = motion::ease_in()(t);
    ToastExitPose {
        slot: 1. - e,
        opacity: 1. - e,
        offset_x: 24. * e,
        done: false,
    }
}

/// 按 `dt_ms` 推进队列：悬停暂停；停留结束进入退场，退场结束移除。
///
/// 纯函数（时钟由壳层注入），单测覆盖停留/悬停/退场三条路径。
pub fn advance(entries: &mut Vec<ToastEntry>, dt_ms: u32) {
    let _ = advance_reporting(entries, dt_ms);
}

/// 同 [`advance`]，但返回「本 tick 是否有可见状态变化」。
///
/// 纯时钟聚合口径保留给测试与外部调用；`ToastHost` 运行期走
/// [`advance_dwell_reporting`] + 精确退场定时器，不再用本函数减 `leave_ms`。
pub fn advance_reporting(entries: &mut Vec<ToastEntry>, dt_ms: u32) -> bool {
    let mut changed = false;
    for toast in entries.iter_mut() {
        if toast.leaving {
            toast.leave_ms = toast.leave_ms.saturating_sub(dt_ms);
        } else if !toast.hovered {
            toast.remaining_ms = toast.remaining_ms.saturating_sub(dt_ms);
            if toast.remaining_ms == 0 {
                toast.leaving = true;
                if toast.leaving_at.is_none() {
                    toast.leaving_at = Some(std::time::Instant::now());
                }
                changed = true;
            }
        }
    }
    let before = entries.len();
    entries.retain(|toast| !(toast.leaving && toast.leave_ms == 0));
    changed || entries.len() != before
}

/// 壳层 ticker 专用：只推进「非退场且未悬停」卡的停留倒计时。
///
/// 已经在退场的卡**不再由 250ms tick 减 `leave_ms`**（那会在 0–250ms 的随机时刻
/// 提前切尾或延迟滞留）；进入退场的新卡返回 `newly` id 列表，交给调用方排一个
/// 精确 `leave_duration_ms` 的移除定时器。`leave_duration_ms == 0`（减少动效）
/// 当场移除。返回 `(是否有可见变化, 新进入退场的 id 列表)`。
pub fn advance_dwell_reporting(
    entries: &mut Vec<ToastEntry>,
    dt_ms: u32,
    leave_duration_ms: u32,
) -> (bool, Vec<u64>) {
    let mut changed = false;
    let mut newly = Vec::new();
    let now = std::time::Instant::now();
    for toast in entries.iter_mut() {
        if toast.leaving || toast.hovered {
            continue;
        }
        toast.remaining_ms = toast.remaining_ms.saturating_sub(dt_ms);
        if toast.remaining_ms == 0 {
            toast.leaving = true;
            toast.leave_ms = leave_duration_ms;
            toast.leaving_at = Some(now);
            toast.hovered = false;
            changed = true;
            newly.push(toast.id);
        }
    }
    if leave_duration_ms == 0 {
        entries.retain(|toast| !toast.leaving);
        newly.clear();
    }
    (changed, newly)
}

/// Toast 栈独立宿主（P14）：倒计时 ticker 只 `cx.notify()` 自身，
/// 不再唤醒整个 `OrbitApp` 渲染树。
pub struct ToastHost {
    toasts: Vec<ToastEntry>,
    seq: u64,
    ticker: bool,
    /// 非退场卡的实测高度（`on_prepaint` 记录）：退场槽位据此从实测高度收起到 0，
    /// 避免硬编码固定高度在双行/动作钮卡上收一半或提前夹断。
    heights: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<u64, f32>>>,
}

impl Default for ToastHost {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastHost {
    pub fn new() -> Self {
        Self {
            toasts: Vec::new(),
            seq: 0,
            ticker: false,
            heights: std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
        }
    }

    pub fn len(&self) -> usize {
        self.toasts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    /// 推入一条 Toast：满 4 条先让最旧一条进入退场；有内容才启动 ticker。
    pub fn push(&mut self, mut entry: ToastEntry, cx: &mut Context<Self>) {
        self.seq += 1;
        entry.id = self.seq;
        // 上限只数「还在显示」的卡（退场中的不占位，Argus toasts.rs 126-146）。
        let live = self.toasts.iter().filter(|toast| !toast.leaving).count();
        if live >= 4
            && let Some(oldest_id) = self
                .toasts
                .iter()
                .find(|toast| !toast.leaving)
                .map(|toast| toast.id)
        {
            self.begin_leave_by_id(oldest_id, cx);
        }
        self.toasts.push(entry);
        // bounded: 队列硬上限 8 条；突发推送超过时丢弃最旧的（含退场中），
        // 防止只剩 leaving 卡时无限堆积到 ticker 回收。
        const TOAST_QUEUE_MAX: usize = 8;
        while self.toasts.len() > TOAST_QUEUE_MAX {
            let removed = self.toasts.remove(0);
            self.heights.borrow_mut().remove(&removed.id);
        }
        if !self.ticker {
            self.ticker = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(250))
                        .await;
                    let keep = this
                        .update(cx, |this, cx| {
                            let dur = leave_ms(crate::theme::reduced_motion());
                            let (changed, newly) =
                                advance_dwell_reporting(&mut this.toasts, 250, dur);
                            for id in newly {
                                this.schedule_leave_removal(id, dur as u64, cx);
                            }
                            if this.toasts.is_empty() {
                                // 只在这里清 ticker 并退出循环：外部改动 ticker 会与
                                // 尚未醒来的旧 ticker 叠加出双计时器。
                                this.ticker = false;
                                false
                            } else {
                                if changed {
                                    cx.notify();
                                }
                                true
                            }
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// 收掉一条（点 × / 动作钮）：立即进入退场（视觉 120ms 右滑淡出 + 槽位收起），
    /// 并在退场结束的同一时刻精确移除，不等 250ms ticker 边界。
    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        self.begin_leave_by_id(id, cx);
        cx.notify();
    }

    fn begin_leave_by_id(&mut self, id: u64, cx: &mut Context<Self>) {
        let dur = leave_ms(crate::theme::reduced_motion());
        let mut found = false;
        for toast in self.toasts.iter_mut() {
            if toast.id == id && !toast.leaving {
                found = true;
                toast.hovered = false;
                toast.leaving = true;
                toast.leave_ms = dur;
                toast.leaving_at = Some(std::time::Instant::now());
            }
        }
        if !found {
            return;
        }
        if dur == 0 {
            // 减少动效：立即移除，不留空盒也不等下一个 tick。
            self.toasts.retain(|toast| toast.id != id);
            self.heights.borrow_mut().remove(&id);
        } else {
            self.schedule_leave_removal(id, dur as u64, cx);
        }
        cx.notify();
    }

    fn schedule_leave_removal(&self, id: u64, delay_ms: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay_ms.max(1)))
                .await;
            this.update(cx, |this, cx| {
                let before = this.toasts.len();
                // 只移除仍处于 leaving 的目标卡：若 id 被复用或卡已不在退场态不误删。
                this.toasts.retain(|t| !(t.id == id && t.leaving));
                if this.toasts.len() != before {
                    this.heights.borrow_mut().remove(&id);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 悬停暂停；移开后重新留 2.5 秒（Argus 同口径）。
    fn set_hover(&mut self, id: u64, hovered: bool, cx: &mut Context<Self>) {
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.hovered = hovered;
            if !hovered && !toast.leaving {
                toast.remaining_ms = 2500;
            }
        }
        let _ = cx;
    }
}

impl Render for ToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.toasts.is_empty() {
            return div().into_any_element();
        }
        let p = Palette::current(cx);
        let width = stack_width(window.viewport_size().width);
        let entity = cx.entity().downgrade();
        let on_hover: HoverHandler = std::rc::Rc::new(move |id, hovered, _window, cx| {
            entity
                .update(cx, |this, cx| this.set_hover(id, hovered, cx))
                .ok();
        });
        let entity = cx.entity().downgrade();
        let on_dismiss: DismissHandler = std::rc::Rc::new(move |id, _window, cx| {
            entity.update(cx, |this, cx| this.dismiss(id, cx)).ok();
        });
        let reduced = crate::theme::reduced_motion();
        let now = std::time::Instant::now();
        let mut has_active_exit = false;
        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.toasts.len());
        for toast in &self.toasts {
            let card_el = card(&p, toast, on_hover.clone(), on_dismiss.clone());
            if toast.leaving {
                let elapsed = toast
                    .leaving_at
                    .map(|at| now.saturating_duration_since(at).as_secs_f32() * 1000.)
                    .unwrap_or(LEAVE_DURATION_MS as f32);
                let pose = toast_exit_pose(elapsed, reduced);
                if pose.done {
                    // 已到终态：先以零净占位（h=0, mb=-8）占住渲染位，等精确定时器移除。
                    rows.push(
                        div()
                            .w_full()
                            .h(px(0.))
                            .mb(px(-8.))
                            .overflow_hidden()
                            .into_any_element(),
                    );
                    continue;
                }
                has_active_exit = true;
                let h0 = self.heights.borrow().get(&toast.id).copied().unwrap_or(44.);
                rows.push(
                    div()
                        .w_full()
                        .h(px(h0 * pose.slot))
                        .mb(px(-8. * (1. - pose.slot)))
                        .overflow_hidden()
                        .child(
                            div()
                                .relative()
                                .left(px(pose.offset_x))
                                .opacity(pose.opacity)
                                .child(card_el),
                        )
                        .into_any_element(),
                );
            } else {
                let tid = toast.id;
                let heights = self.heights.clone();
                rows.push(
                    div()
                        .w_full()
                        .on_prepaint(move |bounds, _window, _cx| {
                            heights
                                .borrow_mut()
                                .insert(tid, f32::from(bounds.size.height));
                        })
                        .child(card_el)
                        .into_any_element(),
                );
            }
        }
        if has_active_exit {
            // 只标脏 ToastHost 自身（request_animation_frame 取 current_view），
            // 120ms 退场帧不唤醒 OrbitApp 整棵树。
            window.request_animation_frame();
        }
        div()
            .w(width)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(rows)
            .into_any_element()
    }
}

/// 单条 Toast 卡面。`on_hover` 收到 `(id, hovered)`，由壳层暂停/恢复倒计时；
/// `on_dismiss` 在点 × 或动作钮时先收卡。
pub fn card(
    palette: &Palette,
    entry: &ToastEntry,
    on_hover: HoverHandler,
    on_dismiss: DismissHandler,
) -> AnyElement {
    let p = *palette;
    let id = entry.id;
    let handler = on_hover.clone();
    let dismiss = on_dismiss.clone();
    let close = on_dismiss.clone();
    let actions: Vec<ToastActionRow> = entry
        .actions
        .iter()
        .map(|item| (item.label.clone(), item.danger, item.action.clone()))
        .collect();
    // 读屏播报：Toast 是即时状态，Role::Alert 在 Windows 上映射为 live region；
    // 名称把标题与正文合并，避免焦点不在卡面上时只念「提示」。
    let announce = match entry.title.as_ref() {
        Some(title) => SharedString::from(format!("{title}：{}", entry.text)),
        None => entry.text.clone(),
    };
    let base = div()
        .id(("toast", id))
        .relative()
        .role(Role::Alert)
        .aria_label(announce)
        .flex()
        .items_start()
        .gap(px(SPACE_TEN))
        .pl(px(12.))
        .pr(px(8.))
        .py(px(SPACE_TEN))
        .border_1()
        .border_color(p.stroke_strong)
        .rounded(px(crate::theme::radius_toast()))
        // Arke `elev_float`：轻提示浮起档阴影。
        .bg(p.flyout.opacity(1.))
        .shadow(crate::ui::motion::float_shadow_for(p.dark))
        .text_size(crate::theme::font(FONT_SM))
        .text_color(p.ink);
    // 退场中的卡不挂 occlude / hover 监听：残影对鼠标点击与滚轮完全透明。
    let card = if entry.leaving {
        base
    } else {
        base.occlude().on_hover(move |hovered, window, cx| {
            handler(id, *hovered, window, cx);
        })
    };
    let card = card
        .child(
            div()
                .mt(px(2.))
                .child(widgets::icon(entry.kind.icon(), 16., entry.kind.color(&p))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .when_some(entry.title.clone(), |body, title| {
                    // Argus `toasts.rs` 297-316：标题继承 1.4；正文 mt3 + 1.5。
                    // 容器不设 gap / line-height（此前 2px + 1.5 两行偏松）。
                    body.child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(1.4))
                            .child(title),
                    )
                    .child(
                        div()
                            .mt(px(3.))
                            .line_height(relative(1.5))
                            .text_color(p.muted)
                            .child(entry.text.clone()),
                    )
                })
                .when(entry.title.is_none(), |body| {
                    body.child(div().line_height(relative(1.4)).child(entry.text.clone()))
                })
                .when(!actions.is_empty(), |body| {
                    body.child(
                        div().flex().flex_wrap().gap(px(6.)).mt(px(8.)).children(
                            actions
                                .iter()
                                .enumerate()
                                .map(|(index, (label, _danger, action))| {
                                    let dismiss = dismiss.clone();
                                    let action = action.clone();
                                    let btn = widgets::button_small(
                                        &p,
                                        SharedString::from(format!("toast-action-{id}-{index}")),
                                        label.clone(),
                                        // Argus Toast 动作钮固定 Plain（控件面 + 描边 + 底缘）。
                                        widgets::ButtonKind::Secondary,
                                    );
                                    if entry.leaving {
                                        btn.into_any_element()
                                    } else {
                                        btn.on_click(move |_, window, cx| {
                                            dismiss(id, window, cx);
                                            action(window, cx);
                                        })
                                        .into_any_element()
                                    }
                                }),
                        ),
                    )
                }),
        )
        .child({
            let close_btn = div()
                .id(("toast-close", id))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(crate::theme::radius_control()))
                .child(widgets::icon(widgets::icons::X, 16., p.ink));
            if entry.leaving {
                close_btn.into_any_element()
            } else {
                close_btn
                    .role(Role::Button)
                    .aria_label("关闭提示")
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .on_click(move |_, window, cx| {
                        close(id, window, cx);
                    })
                    .into_any_element()
            }
        });

    if entry.leaving {
        // 右滑/淡出/高度收起统一由 ToastHost 的槽位容器按帧驱动，
        // 卡内不再叠 `toast-out` 动画（双时钟会打架）。
        return card.into_any_element();
    }
    card.with_animation(
        ("toast-in", id),
        // R74：弹簧单次驱动上浮 + 淡入（260ms），替换 180ms ease_out 的直线升起。
        motion::spring_animation(motion::TOAST_ENTER_MS),
        |toast, delta| {
            let (opacity, lift) = motion::toast_enter(delta);
            toast.top(px(lift)).opacity(opacity)
        },
    )
    .into_any_element()
}

/// 栈容器宽度：`min(380, 视口-40)`。
pub fn stack_width(viewport_width: Pixels) -> Pixels {
    px(380.).min(viewport_width - px(40.))
}
