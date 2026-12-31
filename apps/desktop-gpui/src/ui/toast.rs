//! Argus Toast：右下角浮起卡片，操作反馈替代状态栏常驻文案。
//!
//! 规格取自 Argus `dialogs/toasts.rs:219-340`：
//! - 容器右下 20/40、宽 `min(380, 视口-40)`、栈间距 8；
//! - 卡面 `flyout` 实底 + 1px `stroke_strong` + 8 圆角，**无投影**；
//! - `pl12 pr8 py10`、gap10、13px；图标 16，成功/信息 accent、错误 danger；
//! - 进 250ms `ease_out`（上移 16 + 淡入），出 167ms `ease_in`（左移 24 + 淡出）；
//! - 停留 5s（Argus 默认），hover 暂停、移开再留 2.5s（生命周期由壳层 tick 驱动）。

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
    /// 已进入 167ms 退场。
    pub leaving: bool,
    /// 停留剩余毫秒（默认 5000，Argus toast 默认档）。
    pub remaining_ms: u32,
    /// 退场剩余毫秒（默认 167）。
    pub leave_ms: u32,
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
            leave_ms: 167,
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

/// 按 `dt_ms` 推进队列：悬停暂停；停留结束进入 167ms 退场，退场结束移除。
///
/// 纯函数（时钟由壳层注入），单测覆盖停留/悬停/退场三条路径。
pub fn advance(entries: &mut Vec<ToastEntry>, dt_ms: u32) {
    let _ = advance_reporting(entries, dt_ms);
}

/// 同 [`advance`]，但返回「本 tick 是否有可见状态变化」。
///
/// 只有进入退场 / 移除两条路径需要重绘（进/退场各由 `with_animation`
/// 驱动）；普通倒计时不触发 notify，Toast 栈因此不会每 250ms 重绘整棵树（P14）。
pub fn advance_reporting(entries: &mut Vec<ToastEntry>, dt_ms: u32) -> bool {
    let mut changed = false;
    for toast in entries.iter_mut() {
        if toast.leaving {
            toast.leave_ms = toast.leave_ms.saturating_sub(dt_ms);
        } else if !toast.hovered {
            toast.remaining_ms = toast.remaining_ms.saturating_sub(dt_ms);
            if toast.remaining_ms == 0 {
                toast.leaving = true;
                changed = true;
            }
        }
    }
    let before = entries.len();
    entries.retain(|toast| !(toast.leaving && toast.leave_ms == 0));
    changed || entries.len() != before
}

/// Toast 栈独立宿主（P14）：倒计时 ticker 只 `cx.notify()` 自身，
/// 不再唤醒整个 `OrbitApp` 渲染树。
pub struct ToastHost {
    toasts: Vec<ToastEntry>,
    seq: u64,
    ticker: bool,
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
        }
    }

    /// 推入一条 Toast：满 4 条先让最旧一条进入退场；有内容才启动 ticker。
    pub fn push(&mut self, mut entry: ToastEntry, cx: &mut Context<Self>) {
        self.seq += 1;
        entry.id = self.seq;
        // 上限只数「还在显示」的卡（退场中的不占位，Argus toasts.rs 126-146）。
        let live = self.toasts.iter().filter(|toast| !toast.leaving).count();
        if live >= 4
            && let Some(oldest) = self.toasts.iter_mut().find(|toast| !toast.leaving)
        {
            oldest.leaving = true;
            oldest.leave_ms = 167;
            oldest.hovered = false;
        }
        self.toasts.push(entry);
        // bounded: 队列硬上限 8 条；突发推送超过时丢弃最旧的（含退场中），
        // 防止只剩 leaving 卡时无限堆积到 ticker 回收。
        const TOAST_QUEUE_MAX: usize = 8;
        while self.toasts.len() > TOAST_QUEUE_MAX {
            self.toasts.remove(0);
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
                            let changed = advance_reporting(&mut this.toasts, 250);
                            if this.toasts.is_empty() {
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

    /// 立即收掉一条（点 × / 动作钮）：先播 167ms 退场再移除。
    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.leaving = true;
        }
        cx.notify();
    }

    /// 悬停暂停；移开后重新留 2.5 秒（Argus 同口径）。
    fn set_hover(&mut self, id: u64, hovered: bool, cx: &mut Context<Self>) {
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.hovered = hovered;
            if !hovered {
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
        div()
            .w(width)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(
                self.toasts
                    .iter()
                    .map(|toast| card(&p, toast, on_hover.clone(), on_dismiss.clone())),
            )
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
    let card = div()
        .id(("toast", id))
        .relative()
        .occlude()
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
        .text_color(p.ink)
        .on_hover(move |hovered, window, cx| {
            handler(id, *hovered, window, cx);
        })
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
                                    widgets::button_small(
                                        &p,
                                        SharedString::from(format!("toast-action-{id}-{index}")),
                                        label.clone(),
                                        // Argus Toast 动作钮固定 Plain（控件面 + 描边 + 底缘）。
                                        widgets::ButtonKind::Secondary,
                                    )
                                    .on_click(
                                        move |_, window, cx| {
                                            dismiss(id, window, cx);
                                            action(window, cx);
                                        },
                                    )
                                }),
                        ),
                    )
                }),
        )
        .child(
            div()
                .id(("toast-close", id))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(crate::theme::radius_control()))
                .role(Role::Button)
                .aria_label("关闭提示")
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover))
                .on_click(move |_, window, cx| {
                    close(id, window, cx);
                })
                .child(widgets::icon(widgets::icons::X, 16., p.ink)),
        );

    let panel = if entry.leaving {
        card.with_animation(
            ("toast-out", id),
            Animation::new(motion::duration(motion::EXIT)).with_easing(motion::ease_in()),
            |toast, delta| toast.left(px(delta * 24.)).opacity(1. - delta),
        )
    } else {
        card.with_animation(
            ("toast-in", id),
            // R74：弹簧单次驱动上浮 + 淡入（260ms），替换 180ms ease_out 的直线升起。
            motion::spring_animation(motion::TOAST_ENTER_MS),
            |toast, delta| {
                let (opacity, lift) = motion::toast_enter(delta);
                toast.top(px(lift)).opacity(opacity)
            },
        )
    };
    panel.into_any_element()
}

/// 栈容器宽度：`min(380, 视口-40)`。
pub fn stack_width(viewport_width: Pixels) -> Pixels {
    px(380.).min(viewport_width - px(40.))
}
