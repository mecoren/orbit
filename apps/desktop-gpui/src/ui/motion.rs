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
use gpui_kit::{Animation, BoxShadow, Hsla, Pixels, hsla, point, px};

use crate::theme::{MOTION_FAST, MOTION_SLOW, PAGE_ENTER_SHIFT, reduced_motion};

/// 即时反馈（悬停本身即时，留给微状态）。
pub const INSTANT: Duration = Duration::ZERO;
/// 悬停/按下（120ms，Arke `FAST`）。
pub const FAST: Duration = Duration::from_millis(MOTION_FAST);
/// 面板/浮层/页面进入（180ms，Arke `BASE`）。
pub const BASE: Duration = Duration::from_millis(MOTION_SLOW);
/// 页面切换、面板展开（180ms）。
pub const SLOW: Duration = Duration::from_millis(MOTION_SLOW);
/// 菜单/浮层取消退出（120ms，Arke `EXIT`）。
pub const EXIT: Duration = Duration::from_millis(120);
/// 浮层视觉退场时长（毫秒）：与 [`EXIT`] 同源，关闭状态立即生效、残影只做短淡出。
pub const OVERLAY_EXIT_MS: u64 = 120;
/// 菜单淡入（80ms，Arke `MENU`）。
pub const MENU: Duration = Duration::from_millis(80);
/// 浮层出现下移量（Arke `NUDGE`）。
pub const NUDGE: f32 = 4.;

/// 页面入场位移（px）：顶导航横向 32；侧导航纵向 24。
pub fn enter_shift() -> Pixels {
    px(PAGE_ENTER_SHIFT)
}

/// 右侧抽屉入场横移（px）：进度 0 时右偏 `PAGE_ENTER_SHIFT`（12），终态归零；
/// 减弱动效直接落位（返回 0）。
pub fn drawer_slide_x(progress: f32, reduced: bool) -> Pixels {
    if reduced {
        px(0.)
    } else {
        px(PAGE_ENTER_SHIFT * (1. - progress.clamp(0., 1.)))
    }
}

/// 浮层退场种类：居中/顶部浮层向上轻收，右侧抽屉向右侧滑出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
    Center,
    Drawer,
}

/// 一帧浮层退场姿态：卡面不透明度、遮罩不透明度倍率、上浮位移、抽屉横移与是否结束。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExitPose {
    pub opacity: f32,
    pub scrim: f32,
    pub rise: f32,
    pub slide_x: f32,
    pub done: bool,
}

/// 非阻塞退场曲线：120ms 内透明度线性淡出（与 `presence::pose` 的淡出同口径），
/// 位置按 `ease_in` 轻收/滑出，起笔速度为 0、不跳变；`done` 后调用方立即卸载残影。
/// 减少动效时从第 0 毫秒起 `done = true`，调用方直接不渲染残影。
pub fn overlay_exit_pose(left_ms: f32, kind: ExitKind, reduced: bool) -> ExitPose {
    if reduced {
        return ExitPose {
            opacity: 0.,
            scrim: 0.,
            rise: 0.,
            slide_x: 0.,
            done: true,
        };
    }
    let t = (left_ms.max(0.) / OVERLAY_EXIT_MS as f32).clamp(0., 1.);
    if t >= 1. {
        return ExitPose {
            opacity: 0.,
            scrim: 0.,
            rise: 0.,
            slide_x: 0.,
            done: true,
        };
    }
    let e = ease_in()(t);
    ExitPose {
        opacity: 1. - t,
        scrim: 1. - t,
        rise: match kind {
            ExitKind::Center => -NUDGE * e,
            ExitKind::Drawer => 0.,
        },
        slide_x: match kind {
            ExitKind::Center => 0.,
            ExitKind::Drawer => PAGE_ENTER_SHIFT * e,
        },
        done: false,
    }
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

/// 键盘焦点环（Arke / Argus）：2px 内描边（inset spread）不参与布局，
/// 叠在填充/描边之上仍可见（配合 `focus_visible` 只在键盘导航后显示）。
pub fn focus_ring(color: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }]
}

fn shadow(alpha: f32, y: f32, blur: f32, inset: bool, light: bool) -> BoxShadow {
    BoxShadow {
        color: if light {
            hsla(0., 0., 1., alpha)
        } else {
            hsla(0., 0., 0., alpha)
        },
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset,
    }
}

fn sheet_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        vec![
            shadow(0.18, 4., 32., false, false),
            shadow(0.06, 0., 0.5, true, true),
        ]
    } else {
        vec![
            shadow(0.06, 4., 32., false, false),
            shadow(0.10, 0., 0.5, true, false),
        ]
    }
}

fn menu_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        vec![
            shadow(0.22, 1., 2., false, false),
            shadow(0.24, 6., 12., false, false),
            shadow(0.10, 0., 0.5, true, true),
        ]
    } else {
        vec![
            shadow(0.16, 0., 1.5, false, false),
            shadow(0.12, 3., 10., false, false),
        ]
    }
}

fn float3_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        vec![
            shadow(0.35, 1., 3., false, false),
            shadow(0.40, 6., 12., false, false),
            shadow(0.14, 0., 0.5, true, true),
        ]
    } else {
        vec![
            shadow(0.16, 0., 2., false, false),
            shadow(0.16, 3., 8., false, false),
        ]
    }
}

fn float_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        vec![
            shadow(0.22, 1., 2., false, false),
            shadow(0.18, 3., 6., false, false),
            shadow(0.14, 0., 0.5, true, true),
        ]
    } else {
        vec![
            shadow(0.14, 0., 1.5, false, false),
            shadow(0.08, 2., 5., false, false),
        ]
    }
}

/// 纸面（列表/页面内容）抬升阴影：浅色轻投影，深色微亮边。
pub fn paper_shadow(dark: bool) -> Vec<BoxShadow> {
    sheet_shadow(dark)
}

/// 右键/下拉菜单阴影（Arke `elev_menu`）。
pub fn menu_shadow_for(dark: bool) -> Vec<BoxShadow> {
    menu_shadow(dark)
}

/// 分段选中块阴影（Arke `elev_thumb`）。
pub fn thumb_shadow(dark: bool) -> Vec<BoxShadow> {
    let mut out = Vec::new();
    if dark {
        out.push(shadow(0.30, 1., 2., false, false));
        out.push(shadow(0.08, 0., 0.5, true, true));
    } else {
        out.push(shadow(0.08, 1., 2., false, false));
    }
    out
}

/// 浮层（视图选项/对话框/对话框卡片）阴影（Arke `elev_3`）。
pub fn popover_shadow(dark: bool) -> Vec<BoxShadow> {
    float3_shadow(dark)
}

/// 对话框阴影（Arke `elev_3`）。
pub fn dialog_shadow(dark: bool) -> Vec<BoxShadow> {
    float3_shadow(dark)
}

/// 卡片阴影：Arke 平面卡片无投影；仅悬停时给浮起档。
pub fn card_shadow(dark: bool, hover: bool) -> Vec<BoxShadow> {
    if hover {
        float_shadow(dark)
    } else {
        Vec::new()
    }
}

/// 轻提示/浮起小卡阴影（Arke `elev_float`）。
pub fn float_shadow_for(dark: bool) -> Vec<BoxShadow> {
    float_shadow(dark)
}

/// Tooltip 阴影（Arke `elev_tooltip`）。
pub fn tooltip_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        vec![
            shadow(0.22, 2., 8., false, false),
            shadow(0.08, 0., 0.5, true, true),
        ]
    } else {
        vec![
            shadow(0.12, 0., 1.5, false, false),
            shadow(0.08, 2., 8., false, false),
        ]
    }
}

pub fn scrim(palette: &crate::theme::Palette) -> Hsla {
    palette.scrim
}

// ───────────────────────── 错峰揭示 / 数值滚动 / 骨架（R64） ─────────────────────────

/// 列表/卡片错峰步长（毫秒）：总延迟封顶，不随列表长度线性增长。
pub const STAGGER_STEP_MS: u64 = 18;
/// 错峰总延迟上界（毫秒）：第 11 项起同批入场。
pub const STAGGER_MAX_MS: u64 = 180;
/// 单个元素揭示时长（毫秒）。
pub const REVEAL_ITEM_MS: u64 = 220;
/// 整批揭示总时长（毫秒）= 错峰上界 + 单项时长。
pub const REVEAL_TOTAL_MS: u64 = STAGGER_MAX_MS + REVEAL_ITEM_MS;
/// 数值滚动时长（毫秒）。
pub const COUNT_MS: u64 = 400;
/// 骨架呼吸周期（毫秒）。
pub const SKELETON_PULSE_MS: u64 = 900;
/// 揭示起始纵向偏移（px）。
pub const REVEAL_SHIFT_PX: f32 = 6.;

/// 第 `index` 项的错峰起始延迟（毫秒，封顶 `STAGGER_MAX_MS`）。
pub fn stagger_delay_ms(index: usize) -> u64 {
    (index as u64)
        .saturating_mul(STAGGER_STEP_MS)
        .min(STAGGER_MAX_MS)
}

/// 给定整批进度 0..1 与项下标，返回该项的本地揭示进度 0..1。
pub fn reveal_progress(overall: f32, index: usize) -> f32 {
    let total = REVEAL_TOTAL_MS as f32;
    let elapsed = overall.clamp(0., 1.) * total;
    ((elapsed - stagger_delay_ms(index) as f32) / REVEAL_ITEM_MS as f32).clamp(0., 1.)
}

/// 减弱动效时直接返回终态 1；否则同 [`reveal_progress`]。
pub fn reveal_progress_or(overall: f32, index: usize, reduced: bool) -> f32 {
    if reduced {
        1.
    } else {
        reveal_progress(overall, index)
    }
}

/// 揭示进度 → 局部缓动进度（ease-out，端点精确 0/1）。
///
/// 错峰时钟必须是线性总体进度：`Animation` 不挂 easing（挂上会把整批揭示
/// 压进前 ~40% 时长，错峰几乎看不见——R74 修正），缓动只加在每一项的局部进度上。
pub fn reveal_ease(progress: f32) -> f32 {
    let p = progress.clamp(0., 1.);
    if p <= 0. {
        0.
    } else if p >= 1. {
        1.
    } else {
        ease_out()(p).clamp(0., 1.)
    }
}

/// 揭示进度 → 不透明度（单项 ease-out）。
pub fn reveal_opacity(progress: f32) -> f32 {
    reveal_ease(progress)
}

/// 揭示进度 → 纵向起始偏移（px，单项 ease-out 收敛到 0）。
pub fn reveal_offset(progress: f32) -> f32 {
    (1. - reveal_ease(progress)) * REVEAL_SHIFT_PX
}

/// 数值滚动：进度 → 当前值。
pub fn count_value(progress: f32, target: f64) -> f64 {
    target * f64::from(progress.clamp(0., 1.))
}

/// 数值滚动（带减弱动效闸门：直接落目标值）。
pub fn count_display(target: f64, progress: f32, reduced: bool) -> f64 {
    if reduced {
        target
    } else {
        count_value(progress, target)
    }
}

/// 把「前缀数字 + 后缀」文案按进度滚动（如 `45%` / `7 天` / `128`）。
/// 无数字前缀的文案原样返回；减弱动效时原样返回。
pub fn count_text(raw: &str, progress: f32, reduced: bool) -> String {
    if reduced {
        return raw.to_string();
    }
    let trimmed = raw.trim();
    let split = trimmed
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .unwrap_or(trimmed.len());
    let (number, suffix) = trimmed.split_at(split);
    let Ok(target) = number.parse::<f64>() else {
        return raw.to_string();
    };
    let decimals = number
        .split_once('.')
        .map(|(_, frac)| frac.len())
        .unwrap_or(0);
    let value = count_display(target, progress, false);
    if decimals > 0 {
        format!("{value:.decimals$}{suffix}")
    } else {
        format!("{}{suffix}", value.round() as i64)
    }
}

/// 骨架呼吸不透明度：0→1（亮）→0.55（暗）→1 周期变化。
pub fn skeleton_opacity(progress: f32) -> f32 {
    let phase = progress.clamp(0., 1.) * std::f32::consts::TAU;
    0.55 + 0.45 * (0.5 + 0.5 * phase.cos())
}

// ───────────────────────── 弹簧 / 方向转场 / 完成反馈（R67） ─────────────────────────

/// 弹簧转场时长（毫秒）：视图切换、面板揭示、批量条入场共用。
pub const SPRING_MS: u64 = 280;
/// 日历期间切换时长（毫秒）。
pub const CALENDAR_PERIOD_MS: u64 = 180;
/// 视图切换横向滑入距离（px）。
pub const VIEW_SLIDE_PX: f32 = 12.;
/// 完成反馈时长（毫秒）。
pub const POP_MS: u64 = 220;

/// 方向语言：Forward = 从右侧/下方进入，Backward = 从左侧进入。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MotionDirection {
    #[default]
    Forward,
    Backward,
}

impl MotionDirection {
    pub fn sign(self) -> f32 {
        match self {
            MotionDirection::Forward => 1.,
            MotionDirection::Backward => -1.,
        }
    }

    /// 按两个序号的大小关系决定方向（目标序号更大 = Forward）。
    pub fn from_ranks(from: usize, to: usize) -> Self {
        if to >= from {
            MotionDirection::Forward
        } else {
            MotionDirection::Backward
        }
    }
}

/// 阻尼弹簧阶跃响应：进度 0..1 → 过冲有界的位移进度（0→1，终态精确 1）。
///
/// 参数 ζ=0.72、ω=8：峰值过冲约 3.7%，约 60% 进度已收敛到 1 附近；不循环、
/// 端点显式钳制，保证静态终态与既有像素基线一致。
pub fn spring_progress(progress: f32) -> f32 {
    let p = progress.clamp(0., 1.);
    if p <= 0. {
        return 0.;
    }
    if p >= 1. {
        return 1.;
    }
    const ZETA: f32 = 0.72;
    const OMEGA: f32 = 8.0;
    let root = (1. - ZETA * ZETA).sqrt();
    let damped = OMEGA * root;
    let envelope = (-ZETA * OMEGA * p).exp();
    1. - envelope * ((damped * p).cos() + (ZETA / root) * (damped * p).sin())
}

/// 弹簧缓动函数（供 `Animation::with_easing` / `Transition::ease` 使用）。
pub fn spring_ease() -> impl Fn(f32) -> f32 + 'static {
    |progress| spring_progress(progress)
}

/// 弹簧时长过渡（减弱动效下时长归零）。
pub fn spring_transition_ms(ms: u64) -> Transition {
    Transition::new(duration(Duration::from_millis(ms))).ease(spring_ease())
}

/// 弹簧动画时钟（线性时长）：进度只在渲染闭包里用 [`spring_progress`] 取一次。
///
/// 不要给返回的 `Animation` 再挂 `.with_easing(spring_ease())`——那会让弹簧
/// 被二次套用（约 150ms 就撞到终值，余下 ~130ms 空转，R74 审计实测），
/// 守卫见 `perf-metrics/gpui-style-audit.mjs`「R74 动效审计」。
pub fn spring_animation(ms: u64) -> Animation {
    Animation::new(duration(Duration::from_millis(ms)))
}

/// 方向滑入偏移：进度 0 时位于 `direction * distance`，终态 0。
pub fn spring_slide_offset(progress: f32, distance: f32, direction: MotionDirection) -> Pixels {
    let p = spring_progress(progress);
    px(direction.sign() * distance * (1. - p))
}

/// 纯横移偏移（不改变不透明度）：`dir == 0` 视为即时切换，恒为 0。
///
/// 日历翻页与视图切换曾对整页从 25% 不透明度淡入，滚轮连续翻页/切档时整页发白闪动；
/// 这里统一成「无方向即时落位、有方向只做轻横移」，进度过冲也钳到 0 避免回弹抖动。
pub fn slide_only_offset(dir: f32, progress: f32, distance: f32) -> f32 {
    if dir == 0. {
        return 0.;
    }
    dir.signum() * distance * (1. - progress.clamp(0., 1.))
}

/// 完成打勾的弹跳缩放：1→约 1.13→1（端点精确 1）。
pub fn pop_scale(progress: f32) -> f32 {
    let p = progress.clamp(0., 1.);
    if p <= 0. || p >= 1. {
        return 1.;
    }
    1. + 0.16 * (std::f32::consts::PI * p).sin() * (1. - 0.35 * p)
}

/// 完成行浅底淡出透明度（进度 0 最强，终态 0）。
pub fn flash_opacity(progress: f32) -> f32 {
    (1. - progress.clamp(0., 1.)).powi(2)
}

// ───────────────────────── 内容切换轻过渡（R72） ─────────────────────────

/// 内容切换轻过渡（详情换任务 / 设置换分区）时长（毫秒）。
pub const SWITCH_MS: u64 = 160;

/// 切换揭示姿态：返回 (opacity, 下移 px)。
///
/// 进度 0 → 0.60 不透明度 + 4px 下移，1 → 1.0 + 0（只做轻落位，不整块闪白；
/// 越界进度夹紧到端点）。减弱动效由调用方跳过整段动画直接落位。
pub fn switch_reveal(progress: f32) -> (f32, f32) {
    let p = progress.clamp(0., 1.);
    (0.60 + 0.40 * p, (1. - p) * 4.)
}

// ───────────────────────── 浮层入场姿态（R74） ─────────────────────────
//
// 官方 GPUI 0.3.0 没有任意子树绘制期缩放（只有 SVG 可变换），浮层的「缩放」
// 体感改由「短距上浮 + 淡入」承担；每种浮层一个纯函数，`pure_logic` 直接断言，
// 时长都走 `duration()`，减弱动效归零后直接落终态。

/// 菜单入场时长（毫秒）：140ms 淡入 + 4px 上浮（原 80ms 纯淡入显得生硬）。
pub const MENU_ENTER_MS: u64 = 140;

/// 菜单入场纵向偏移（px）：进度 0 时在落位点下方 `NUDGE`，进度 1 归零。
pub fn menu_enter_offset(progress: f32) -> f32 {
    (1. - progress.clamp(0., 1.)) * NUDGE
}

/// 提示浮层入场时长（毫秒）。
pub const TOOLTIP_ENTER_MS: u64 = 110;
/// 提示浮层上浮距离（px）。
pub const TOOLTIP_RISE_PX: f32 = 2.;

/// 提示浮层入场姿态：进度 → (不透明度, 纵向偏移 px)。
pub fn tooltip_enter(progress: f32) -> (f32, f32) {
    let p = progress.clamp(0., 1.);
    (p, (1. - p) * TOOLTIP_RISE_PX)
}

/// 对话框入场/退场上浮距离（px）：`pose.scale` 0.96（SMALL）时上浮 8px，
/// 落位 1.0 时归零；退场按同一比例回落（与 `presence::pose` 的缩放同步）。
pub const DIALOG_RISE_PX: f32 = 8.;

/// 由 `presence::pose().scale` 推导纵向落位偏移（px，越界钳到 [0, DIALOG_RISE_PX]）。
pub fn dialog_rise(scale: f32) -> f32 {
    let t = ((1. - scale) / 0.04).clamp(0., 1.);
    t * DIALOG_RISE_PX
}

/// Toast 入场时长（毫秒）：弹簧单次（`spring_progress`）驱动上浮与淡入。
pub const TOAST_ENTER_MS: u64 = 260;
/// Toast 入场上浮距离（px）。
pub const TOAST_LIFT_PX: f32 = 14.;

/// Toast 入场姿态：进度（线性时钟）→ (不透明度, 上浮 px)。
///
/// 位移用弹簧（带 ~3.7% 过冲后自然落位），不透明度钳到 0..1 不跟着过冲。
pub fn toast_enter(progress: f32) -> (f32, f32) {
    let p = spring_progress(progress);
    (p.clamp(0., 1.), (1. - p) * TOAST_LIFT_PX)
}
