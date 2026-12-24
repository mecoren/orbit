//! 动效档位与缓动：全部时长/曲线只在这里定义。
//!
//! 取值来自 Argus `src-gpui/src/frontend/theme.rs`：
//! - `transition()` = 167ms（`--t-med`）；
//! - `transition_slow()` = 250ms，`ease_move` 曲线（导航指示条/面板宽度）；
//! - `ease_out` = cubic-bezier(.1,.9,.2,1)（Fluent 入场）；
//! - `ease_enter` = cubic-bezier(.33,1,.68,1)（页面滑入）；
//! - `ease_in` = cubic-bezier(.7,0,1,.5)（退场）；
//! - `ease_move` = cubic-bezier(.33,0,.1,1)（位置移动）。
//!
//! 视图里的 `.with_animation(…)` / `base::motion::transition(…)` 必须引用
//! 这里的档位；`reduced_motion()` 开启时全部归零。

use std::time::Duration;

use gpui_kit::base::motion::Transition;
use gpui_kit::{BoxShadow, Hsla, Pixels, hsla, point, px};

use crate::theme::{MOTION_FAST, MOTION_SLOW, PAGE_ENTER_SHIFT, reduced_motion};

/// 即时反馈（悬停本身即时，留给微状态）。
pub const INSTANT: Duration = Duration::ZERO;
/// 悬停/按下（167ms）。
pub const FAST: Duration = Duration::from_millis(MOTION_FAST);
/// 弹层进出、页签下划线（167ms）。
pub const BASE: Duration = Duration::from_millis(MOTION_FAST);
/// 页面切换、面板展开（250ms）。
pub const SLOW: Duration = Duration::from_millis(MOTION_SLOW);

/// 页面入场位移（px）：顶导航横向 32；侧导航纵向 24。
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

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 + 'static {
    gpui_kit::base::animation::cubic_bezier(x1, y1, x2, y2)
}

/// Fluent 入场曲线。
pub fn ease_out() -> impl Fn(f32) -> f32 + 'static {
    bezier(0.1, 0.9, 0.2, 1.)
}

/// 页面滑入（先快后慢，无淡入）。
pub fn ease_enter() -> impl Fn(f32) -> f32 + 'static {
    bezier(0.33, 1., 0.68, 1.)
}

/// 图标切换的「进入」曲线（Argus icon_motion.rs：0.34/1.56/0.64/1 带过冲）。
pub fn ease_back_out() -> impl Fn(f32) -> f32 + 'static {
    bezier(0.34, 1.56, 0.64, 1.)
}

/// Fluent 退场。
pub fn ease_in() -> impl Fn(f32) -> f32 + 'static {
    bezier(0.7, 0., 1., 0.5)
}

/// 位置移动（导航指示条/面板宽度/开关拇指）。
pub fn ease_move() -> impl Fn(f32) -> f32 + 'static {
    bezier(0.33, 0., 0.1, 1.)
}

/// 对话框落位曲线（Argus `dialogs/presence.rs` 的 `settle`：cubic-bezier(0,0,0,1)）。
pub fn dialog_settle() -> impl Fn(f32) -> f32 + 'static {
    bezier(0., 0., 0., 1.)
}

/// 167ms 过渡。
pub fn transition() -> Transition {
    Transition::new(duration(FAST)).ease(ease_out())
}

/// 250ms 过渡（`ease_move`）。
pub fn transition_slow() -> Transition {
    Transition::new(duration(SLOW)).ease(ease_move())
}

/// 指定时长的过渡。
pub fn transition_ms(ms: u64, easing: impl Fn(f32) -> f32 + 'static) -> Transition {
    Transition::new(duration(Duration::from_millis(ms))).ease(easing)
}

/// 浮层阴影：Argus 菜单/下拉/toast/tooltip 一律无投影。
pub fn popover_shadow(_dark: bool) -> Vec<BoxShadow> {
    Vec::new()
}

/// 对话框阴影（Argus `flyout_shadow`）：只给对话框，不给菜单。
pub fn dialog_shadow(dark: bool) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0., 0., 0., if dark { 0.42 } else { 0.14 }),
            offset: point(px(0.), px(if dark { 12. } else { 8. })),
            blur_radius: px(if dark { 32. } else { 28. }),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0., 0., 0., if dark { 0.25 } else { 0.06 }),
            offset: point(px(0.), px(2.)),
            blur_radius: px(if dark { 8. } else { 6. }),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// 遮罩色：Argus scrim。
/// 卡片阴影（Tauri `shadow-sm hover:shadow-md` 同档）：休息态很轻，
/// 悬停态略抬升；深色主题提高黑度避免阴影不可见。
pub fn card_shadow(dark: bool, hover: bool) -> Vec<BoxShadow> {
    let (alpha, offset, blur) = if hover {
        (if dark { 0.36 } else { 0.12 }, 4., 12.)
    } else {
        (if dark { 0.24 } else { 0.05 }, 1., 4.)
    };
    vec![BoxShadow {
        color: hsla(0., 0., 0., alpha),
        offset: point(px(0.), px(offset)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }]
}

pub fn scrim(palette: &crate::theme::Palette) -> Hsla {
    palette.scrim
}
