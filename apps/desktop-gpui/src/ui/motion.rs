//! 动效档位：所有时长/缓动只在这里定义。
//!
//! 取值来自 Argus `theme.json`：`--t-med` = 167ms、`--t-slow` = 250ms、
//! `--ease-out` = cubic-bezier(0.1, 0.9, 0.2, 1)。视图里的
//! `.with_animation(…)` 必须引用这里的档位；`reduced_motion()` 开启时归零。

#![allow(dead_code)] // 动效档位成套保留，按页面接线逐项消费。

use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, ease_out_quint, px};

use crate::theme::{MOTION_FAST, MOTION_SLOW, PAGE_ENTER_SHIFT, reduced_motion};

/// 即时反馈（悬停本身即时，留给微状态）。
pub const INSTANT: Duration = Duration::ZERO;
/// 悬停/按下（167ms）。
pub const FAST: Duration = Duration::from_millis(MOTION_FAST);
/// 弹层进出、页签下划线（167ms）。
pub const BASE: Duration = Duration::from_millis(MOTION_FAST);
/// 页面切换、面板展开（250ms）。
pub const SLOW: Duration = Duration::from_millis(MOTION_SLOW);

/// 页面入场位移 8px。
pub fn enter_shift() -> Pixels {
    px(PAGE_ENTER_SHIFT)
}

/// 动效时长：减少动效时归零。
pub fn duration(base: Duration) -> Duration {
    if reduced_motion() {
        Duration::ZERO
    } else {
        base
    }
}

pub fn ease_out() -> impl Fn(f32) -> f32 {
    ease_out_quint()
}

pub fn ease_in_out() -> impl Fn(f32) -> f32 {
    gpui_kit::ease_in_out
}

/// 浮层阴影：Argus 无投影，只给一条 1px 的边框替代；保留空向量给调用方。
pub fn popover_shadow(_dark: bool) -> Vec<BoxShadow> {
    Vec::new()
}

pub fn dialog_shadow(_dark: bool) -> Vec<BoxShadow> {
    Vec::new()
}

/// 遮罩色：Argus scrim。
pub fn scrim(palette: &crate::theme::Palette) -> Hsla {
    palette.scrim
}
