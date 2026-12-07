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
use super::tokens::{FONT_SM, RADIUS_CARD, SPACE_TEN};
use super::widgets;

/// 反馈类型（决定图标与颜色）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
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
#[derive(Debug, Clone)]
pub struct ToastEntry {
    pub id: u64,
    pub text: SharedString,
    pub kind: ToastKind,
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
            hovered: false,
            leaving: false,
            remaining_ms: 5000,
            leave_ms: 167,
        }
    }
}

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
    for toast in entries.iter_mut() {
        if toast.leaving {
            toast.leave_ms = toast.leave_ms.saturating_sub(dt_ms);
        } else if !toast.hovered {
            toast.remaining_ms = toast.remaining_ms.saturating_sub(dt_ms);
            if toast.remaining_ms == 0 {
                toast.leaving = true;
            }
        }
    }
    entries.retain(|toast| !(toast.leaving && toast.leave_ms == 0));
}

/// 单条 Toast 卡面。`on_hover` 收到 `(id, hovered)`，由壳层暂停/恢复倒计时。
pub fn card(palette: &Palette, entry: &ToastEntry, on_hover: HoverHandler) -> AnyElement {
    let p = *palette;
    let id = entry.id;
    let handler = on_hover.clone();
    let card = div()
        .id(("toast", id))
        .relative()
        .occlude()
        .flex()
        .items_start()
        .gap(px(SPACE_TEN))
        .pl(px(12.))
        .pr(px(8.))
        .py(px(SPACE_TEN))
        .border_1()
        .border_color(p.stroke_strong)
        .rounded(px(RADIUS_CARD))
        // Argus 浮层一律不透明、无投影。
        .bg(p.flyout.opacity(1.))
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
                .line_height(relative(1.5))
                .child(entry.text.clone()),
        );

    let panel = if entry.leaving {
        card.with_animation(
            ("toast-out", id),
            Animation::new(motion::duration(motion::BASE)).with_easing(motion::ease_in()),
            |toast, delta| toast.left(px(delta * 24.)).opacity(1. - delta),
        )
    } else {
        card.with_animation(
            ("toast-in", id),
            Animation::new(motion::duration(motion::SLOW)).with_easing(motion::ease_out()),
            |toast, delta| toast.top(px((1. - delta) * 16.)).opacity(delta),
        )
    };
    panel.into_any_element()
}

/// 栈容器宽度：`min(380, 视口-40)`。
pub fn stack_width(viewport_width: Pixels) -> Pixels {
    px(380.).min(viewport_width - px(40.))
}
