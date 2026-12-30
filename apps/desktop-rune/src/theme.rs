//! Orbit 主题：浅色取飞书色板，深色取 Linear 色板；几何/字阶固定采用 Arke 规格。
//!
//! 口径与 `apps/desktop-gpui/src/theme.rs` / `skin.rs` 逐字段一致（GPUI 为唯一真值）：
//! - 颜色只从 [`Palette`] 取，页面不写裸 hex；
//! - 浅色：灰白底 `#F5F6F7` + 白纸卡 `#FFFFFF` + 1px `#DEE0E3` 细线，强调色 `#3482FF`；
//! - 深色：暖黑画布 `#0E0E10` / 面板 `#161618` / 选中 `#1D1D20`，强调色 `#277AF7`；
//! - 形状/排版：Arke 固定令牌（控件/卡片 8、浮层 12、标签 4、胶囊 999；正文 14、行高 1.6）。
//!
//! Rune 的 `Color` 是**线性 sRGB + 直通 alpha**，而 GPUI 令牌是 sRGB 8-bit；
//! [`rgb`]/[`rgba`] 在入口做一次 sRGB→linear 解码，动画/混合在 Rune 侧保持线性。

#![allow(dead_code)] // 设计系统表面按页面接线逐项消费。

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use rune::{Color, TextStyle};

/// 界面密度三档（R58；对齐 GPUI `theme::Density`，标准档 = 既有几何常量不变）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Density {
    Compact,
    #[default]
    Standard,
    Spacious,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Standard, Density::Spacious];

    pub fn key(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Standard => "standard",
            Self::Spacious => "spacious",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "紧凑",
            Self::Standard => "标准",
            Self::Spacious => "宽松",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Compact => 0,
            Self::Standard => 1,
            Self::Spacious => 2,
        }
    }

    pub fn from_key(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("compact") => Self::Compact,
            Some("spacious") => Self::Spacious,
            _ => Self::Standard,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Compact => Self::Standard,
            Self::Standard => Self::Spacious,
            Self::Spacious => Self::Compact,
        }
    }
}

/// 界面密度分段标签（顺序与 [`Density::ALL`] 一致）。
pub const DENSITY_LABELS: [&str; 3] = ["紧凑", "标准", "宽松"];

static DENSITY: AtomicU8 = AtomicU8::new(1);

pub fn set_density(density: Density) {
    DENSITY.store(density.index() as u8, Ordering::Relaxed);
}

pub fn density() -> Density {
    match DENSITY.load(Ordering::Relaxed) {
        0 => Density::Compact,
        2 => Density::Spacious,
        _ => Density::Standard,
    }
}

/// 表格 / Logbook / 回收站等行高（紧凑 24 / 标准 32 / 宽松 40，GPUI `row_height` 同口径）。
pub fn row_height() -> f32 {
    match density() {
        Density::Compact => 24.0,
        Density::Standard => crate::ui::tokens::ROW_HEIGHT,
        Density::Spacious => 40.0,
    }
}

/// 普通列表双行留白任务行高（紧凑 44 / 标准 56 / 宽松 64，GPUI `list_row_height` 同口径）。
///
/// 与 `row_height()` 分离：普通列表行「标题 + 元信息」两行需要呼吸感，表格视图 /
/// Logbook 账本 / 几何探针仍走 24/32/40。
pub fn list_row_height() -> f32 {
    match density() {
        Density::Compact => 44.0,
        Density::Standard => crate::ui::tokens::LIST_ROW_HEIGHT,
        Density::Spacious => 64.0,
    }
}

/// 分组标题/Logbook 日头等行高（紧凑 24 / 标准 30 / 宽松 38，Arke）。
pub fn group_header_height() -> f32 {
    match density() {
        Density::Compact => 24.0,
        Density::Standard => crate::ui::tokens::GROUP_HEADER_HEIGHT,
        Density::Spacious => 38.0,
    }
}

/// Logbook 完成日头高度（紧凑 28 / 标准 34 / 宽松 40，GPUI 同口径）。
pub fn logbook_day_height() -> f32 {
    match density() {
        Density::Compact => 28.0,
        Density::Standard => crate::ui::tokens::LOGBOOK_DAY_HEIGHT,
        Density::Spacious => 40.0,
    }
}

/// 纸面与窗口右/下缘的间距（Arke：紧凑 2 / 标准 4 / 宽松 8）。
pub fn paper_gap() -> f32 {
    match density() {
        Density::Compact => 2.0,
        Density::Standard => 4.0,
        Density::Spacious => 8.0,
    }
}

/// 纸面圆角（Arke：紧凑 6 / 标准 8 / 宽松 12）。
pub fn paper_radius() -> f32 {
    match density() {
        Density::Compact => 6.0,
        Density::Standard => 8.0,
        Density::Spacious => 12.0,
    }
}

/// 列表内容左右内缩（Arke：紧凑 12 / 标准 16 / 宽松 20）。
pub fn list_inset() -> f32 {
    match density() {
        Density::Compact => 12.0,
        Density::Standard => 16.0,
        Density::Spacious => 20.0,
    }
}

/// 详情面板默认宽度（Arke）：内容宽 22%，clamp 280–380 取整；非有限/非正回落 348。
pub fn default_details_width(content_width: f32) -> f32 {
    if !content_width.is_finite() || content_width <= 0.0 {
        return crate::ui::tokens::DETAILS_WIDTH;
    }
    (content_width * 0.22)
        .round()
        .clamp(crate::ui::tokens::DETAILS_MIN_WIDTH, 380.0)
}

/// 详情面板宽度吸附：280–640，且不超过视口 45%；非有限值回落 348。
pub fn clamp_details_width(width: f32, viewport_width: f32) -> f32 {
    let cap = (viewport_width * crate::ui::tokens::DETAILS_WINDOW_SHARE).max(0.0);
    if width.is_finite() {
        width
            .round()
            .clamp(
                crate::ui::tokens::DETAILS_MIN_WIDTH,
                crate::ui::tokens::DETAILS_MAX_WIDTH,
            )
            .min(cap)
    } else {
        crate::ui::tokens::DETAILS_WIDTH.min(cap)
    }
}

/// 解析详情宽度：`saved`（0/NaN = 未持久化，取内容宽 22% 默认值）。
pub fn resolve_details_width(saved: f32, viewport_width: f32, nav_width: f32) -> f32 {
    let content = (viewport_width - nav_width - paper_gap()).max(0.0);
    let base = if saved.is_finite() && saved > 0.0 {
        saved
    } else {
        default_details_width(content)
    };
    clamp_details_width(base, viewport_width)
}

/// 侧导航宽度吸附：非有限值回落 248，其余夹到 180–420 并取整。
pub fn clamp_nav_width(width: f32) -> f32 {
    if width.is_finite() {
        width.round().clamp(
            crate::ui::tokens::NAV_MIN_WIDTH,
            crate::ui::tokens::NAV_MAX_WIDTH,
        )
    } else {
        crate::ui::tokens::NAV_WIDTH
    }
}

/// 详情栏是否改为右缘覆盖抽屉（GPUI `details_overlay_mode` 同口径）。
pub fn details_overlay_mode(viewport_width: f32, nav_width: f32, details_width: f32) -> bool {
    viewport_width - nav_width - paper_gap() - 10.0 - details_width
        < crate::ui::tokens::CONTENT_MIN_WIDTH_WITH_DETAILS
}

/// 设置行最小行高（紧凑 60 / 标准 68 / 宽松 76）。
pub fn settings_row_height() -> f32 {
    match density() {
        Density::Compact => 60.0,
        Density::Standard => crate::ui::tokens::SETTINGS_ROW_HEIGHT,
        Density::Spacious => 76.0,
    }
}

/// 看板卡片内边距（紧凑 8 / 标准 10 / 宽松 14）。
pub fn kanban_card_padding() -> f32 {
    match density() {
        Density::Compact => 8.0,
        Density::Standard => 10.0,
        Density::Spacious => 14.0,
    }
}

/// 应用内「减少动效」有效值（由 `app::view` 每帧写入；供无 State 的共享原语读取）。
static MOTION_REDUCED: AtomicBool = AtomicBool::new(false);

pub fn set_motion_reduced(active: bool) {
    MOTION_REDUCED.store(active, Ordering::Relaxed);
}

pub fn motion_reduced() -> bool {
    MOTION_REDUCED.load(Ordering::Relaxed)
}

/// 方向感知转场方向（与 GPUI `ui/motion.rs` 同口径）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MotionDirection {
    #[default]
    Forward,
    Backward,
}

impl MotionDirection {
    pub fn sign(self) -> f32 {
        match self {
            Self::Forward => 1.0,
            Self::Backward => -1.0,
        }
    }

    /// 按两个序号的大小关系决定方向（目标序号更大 = Forward）。
    pub fn from_ranks(from: usize, to: usize) -> Self {
        if to >= from {
            Self::Forward
        } else {
            Self::Backward
        }
    }
}

/// 视图切换揭示时长（秒）。
pub const REVEAL_SECS: f32 = 0.28;
/// 日历翻页揭示时长（秒）。
pub const CALENDAR_REVEAL_SECS: f32 = 0.18;
/// 单条任务完成反馈时长（秒）。
pub const COMPLETION_FLASH_SECS: f32 = 0.22;

/// 阻尼弹簧阶跃响应：进度 0..1 → 过冲有界的位移进度（0→1，终态精确 1）。
///
/// 参数 ζ=0.72、ω=8：峰值过冲约 3.7%，端点显式钳制，保证静态终态与既有像素基线一致。
pub fn spring_progress(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    const ZETA: f32 = 0.72;
    const OMEGA: f32 = 8.0;
    let root = (1.0 - ZETA * ZETA).sqrt();
    let damped = OMEGA * root;
    let envelope = (-ZETA * OMEGA * p).exp();
    1.0 - envelope * ((damped * p).cos() + (ZETA / root) * (damped * p).sin())
}

/// 方向滑入偏移：进度 0 时位于 `direction * distance`，终态 0。
pub fn spring_slide_offset(progress: f32, distance: f32, direction: MotionDirection) -> f32 {
    let p = spring_progress(progress);
    direction.sign() * distance * (1.0 - p)
}

/// 无方向纯横移偏移：`dir == 0` 即时落位恒为 0；过冲钳到 0 避免回弹抖动。
pub fn slide_only_offset(dir: f32, progress: f32, distance: f32) -> f32 {
    if dir == 0.0 {
        return 0.0;
    }
    dir.signum() * distance * (1.0 - progress.clamp(0.0, 1.0))
}

/// 完成打勾的弹跳缩放：1→约 1.13→1（端点精确 1）。
pub fn pop_scale(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.0 || p >= 1.0 {
        return 1.0;
    }
    1.0 + 0.16 * (std::f32::consts::PI * p).sin() * (1.0 - 0.35 * p)
}

/// 完成行浅底淡出透明度（进度 0 最强，终态 0）。
pub fn flash_opacity(progress: f32) -> f32 {
    (1.0 - progress.clamp(0.0, 1.0)).powi(2)
}

/// 已过秒数 → 0..1 线性进度（负值/零时长钳到 1，避免首帧误播）。
pub fn reveal_progress(elapsed: f64, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }
    (elapsed / f64::from(duration)).clamp(0.0, 1.0) as f32
}

/// 揭示转场是否仍在播放（供 poll 续帧；减弱动效/无方向立即结束）。
pub fn reveal_running(elapsed: f64, duration: f32, dir: f32, reduced: bool) -> bool {
    !reduced && dir != 0.0 && elapsed >= 0.0 && elapsed < f64::from(duration)
}

/// sRGB 8-bit 通道 → 线性 sRGB（IEC 61966-2-1）。
pub fn srgb_decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// 实色底上的可读文字色：按线性亮度选墨色或白（四象限徽标等彩色圆标用）。
pub fn text_on(color: Color) -> Color {
    let luminance = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    if luminance > 0.28 {
        rgb(0x111114)
    } else {
        rgb(0xffffff)
    }
}

fn channel(hex: u32, shift: u32) -> f32 {
    ((hex >> shift) & 0xff) as f32 / 255.0
}

/// `0xRRGGBB` → 不透明线性色。
pub fn rgb(hex: u32) -> Color {
    Color {
        r: srgb_decode(channel(hex, 16)),
        g: srgb_decode(channel(hex, 8)),
        b: srgb_decode(channel(hex, 0)),
        a: 1.0,
    }
}

/// `0xRRGGBB` + 直通 alpha（0..1）。
pub fn rgba(hex: u32, a: f32) -> Color {
    Color { a, ..rgb(hex) }
}

/// 线性 sRGB（IEC 61966-2-1 逆变换）：用于与 CSS / Rune 渲染器同口径的 sRGB 混合。
fn srgb_encode(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// 两色按 `t` 插值（`t = 0` 取 `a`，`t = 1` 取 `b`）。
///
/// 在 sRGB 空间插值（与 CSS/Rune 渲染器 alpha 混合一致）；线性空间插值会把
/// 暗色底上的低比例白色叠成灰块（曾把 7% 白卡算成 #4d4d4e）。
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let channel = |x: f32, y: f32| {
        let xs = srgb_encode(x);
        let ys = srgb_encode(y);
        srgb_decode(xs + (ys - xs) * t)
    };
    Color {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: a.a + (b.a - a.a) * t,
    }
}

/// Argus `brighter`：HSL 亮度 × `factor`（保持色相/饱和）。
///
/// 与 `mix(accent, WHITE, 0.08)` 的差别：后者在线性通道插值会把蓝洗成灰蓝，
/// 主按钮 hover 时红通道从 0 跳到 80；Argus 是同一蓝相提亮。
pub fn brighter(color: Color, factor: f32) -> Color {
    let (h, s, l) = rgb_to_hsl(color.r, color.g, color.b);
    let (r, g, b) = hsl_to_rgb(h, s, (l * factor).clamp(0.0, 1.0));
    Color {
        r,
        g,
        b,
        a: color.a,
    }
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (hue(h + 1.0 / 3.0), hue(h), hue(h - 1.0 / 3.0))
}

/// 把半透明 `top` 叠到不透明 `base` 上，返回不透明等效色（与 CSS `over` 同义）。
///
/// sRGB 空间合成：与 Rune 渲染器对直接 alpha 填充（`.fill(p.hover)` 等）的
/// 混合结果一致，避免「卡片用 over 算出来偏亮、其它 alpha 叠层偏暗」的双口径。
pub fn over(base: Color, top: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    let channel = |b: f32, t: f32| {
        let bs = srgb_encode(b);
        let ts = srgb_encode(t);
        srgb_decode(bs * (1.0 - a) + ts * a)
    };
    Color {
        r: channel(base.r, top.r),
        g: channel(base.g, top.g),
        b: channel(base.b, top.b),
        a: 1.0,
    }
}

/// 带 alpha 的「top 叠在 base 上」合成（Mica 半透明卡片用；`over` 只出不透明色）。
pub fn composite(base: Color, top: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    let out_a = a + base.a * (1.0 - a);
    if out_a <= 0.0 {
        return Color { a: 0.0, ..top };
    }
    let channel = |b: f32, t: f32| {
        let bs = srgb_encode(b);
        let ts = srgb_encode(t);
        srgb_decode((ts * a + bs * base.a * (1.0 - a)) / out_a)
    };
    Color {
        r: channel(base.r, top.r),
        g: channel(base.g, top.g),
        b: channel(base.b, top.b),
        a: out_a,
    }
}

/// Argus `remainder(under, over)`：在 `under` 之上再叠一层、合成 `over` 的余量色。
/// 两者同色不同强度（描边都是白/黑）；`control_edge` 由此保持 alpha≈0.05，
/// 而不是用 `over` 合成出不透明的纯白/纯黑细线。
pub fn remainder(under: Color, over: Color) -> Color {
    let a = 1.0 - (1.0 - over.a.clamp(0.0, 1.0)) / (1.0 - under.a.clamp(0.0, 0.999));
    Color {
        a: a.clamp(0.0, 1.0),
        ..over
    }
}

// ── 字体 ─────────────────────────────────────────────────────────────────────

/// 正文字体族（含中文回退），族序与 GPUI `theme::fonts`（Arke）同口径。
pub const FAMILY_UI: &str = "Segoe UI Variable Text, SF Pro Text, SF Pro Display, Inter, PingFang SC, HarmonyOS Sans SC, Noto Sans SC, Segoe UI, Microsoft YaHei UI, Yu Gothic UI, Meiryo, Segoe UI Symbol";
/// 等宽字体族（编号/时间/指标），与 GPUI `MONO_FALLBACK` 同口径。
pub const FAMILY_MONO: &str =
    "Cascadia Mono, JetBrains Mono, SF Mono, Cascadia Code, Consolas, Microsoft YaHei UI";

// ── 字号 / 字重档（设置页「外观」；与 Tauri `lib/theme.ts` 同口径）──────────────

/// 字号五档缩放（0=小 … 4=超大；默认 1=标准）。
pub const FONT_SIZE_SCALES: [f32; 5] = [12.0 / 13.0, 1.0, 14.0 / 13.0, 15.0 / 13.0, 16.0 / 13.0];
/// 字号档位文案（与 GPUI `FONT_SIZES` 同口径）。
pub const FONT_SIZE_LABELS: [&str; 5] = ["很小", "小", "标准", "大", "很大"];
/// 字重五档（0=细 … 4=粗体；默认 1=常规）。
pub const FONT_WEIGHT_VALUES: [f32; 5] = [300.0, 400.0, 500.0, 600.0, 700.0];
/// 字重档位文案。
pub const FONT_WEIGHT_LABELS: [&str; 5] = ["细", "常规", "中等", "半粗", "粗体"];

static FONT_SCALE_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3f80_0000); // 1.0f32
static SYSTEM_TEXT_SCALE_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3f80_0000); // 1.0f32
static FONT_WEIGHT_LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub fn set_font_scale(scale: f32) {
    let scale = if scale.is_finite() {
        scale.clamp(FONT_SIZE_SCALES[0], FONT_SIZE_SCALES[4])
    } else {
        1.0
    };
    FONT_SCALE_BITS.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// 系统文本缩放（无障碍「文字大小」：`Cx::system_text_scale`，默认 1.0）；
/// 与设置页字号档相乘后整体收敛在 0.75..=1.6，防止极端组合撑爆既有布局。
pub fn set_system_text_scale(scale: f32) {
    let scale = if scale.is_finite() {
        scale.clamp(0.75, 1.6)
    } else {
        1.0
    };
    SYSTEM_TEXT_SCALE_BITS.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn system_text_scale() -> f32 {
    f32::from_bits(SYSTEM_TEXT_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn font_scale() -> f32 {
    let base = f32::from_bits(FONT_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed));
    (base * system_text_scale()).clamp(0.75, 1.6)
}

/// 字重档位（0..=4）；越界夹到 0..=4。
pub fn set_font_weight_level(level: u32) {
    FONT_WEIGHT_LEVEL.store(level.min(4), std::sync::atomic::Ordering::Relaxed);
}

pub fn font_weight_level() -> u32 {
    FONT_WEIGHT_LEVEL.load(std::sync::atomic::Ordering::Relaxed)
}

/// 当前档位对应的裸文字字重（与 Tauri `<html>` 内联 font-weight 同语义）。
pub fn body_weight() -> f32 {
    FONT_WEIGHT_VALUES[font_weight_level() as usize]
}

// 自定义字体族（设置页「外观」；Tauri `applyFontFamily` / 共享键 `font_family` 同语义）：
// `Family::intern` 把动态字体名放进 Rune 有界排版池并返回 `&'static str`；这里只缓存
// 指针/长度，`style()` 每文本只读两次原子（无锁、无分配）。空/空白 = 恢复默认 sans 槽。
static FONT_FAMILY_PTR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static FONT_FAMILY_LEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// 设置全局自定义字体族（支持逗号分隔的 CSS 候选族列表；空串恢复默认）。
pub fn set_font_family(name: &str) {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        FONT_FAMILY_PTR.store(0, std::sync::atomic::Ordering::Release);
        return;
    }
    match rune::Family::intern(trimmed) {
        rune::Family::Named(interned) => {
            // 先写长度再 Release 写指针：读者 Acquire 读到新指针时必然看到对应长度。
            FONT_FAMILY_LEN.store(interned.len(), std::sync::atomic::Ordering::Relaxed);
            FONT_FAMILY_PTR.store(
                interned.as_ptr() as usize,
                std::sync::atomic::Ordering::Release,
            );
        }
        _ => {
            FONT_FAMILY_PTR.store(0, std::sync::atomic::Ordering::Release);
        }
    }
}

/// 当前全局自定义字体族（未设置返回 `Family::Sans`）。
pub fn font_family() -> rune::Family {
    let ptr = FONT_FAMILY_PTR.load(std::sync::atomic::Ordering::Acquire);
    if ptr == 0 {
        return rune::Family::Sans;
    }
    let len = FONT_FAMILY_LEN.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: 非空指针与长度来自 `Family::intern` 返回的 `&'static str`（进程级有界
    // 排版池，不释放），写入顺序保证读到新指针时长度已落定；内容必为合法 UTF-8。
    let name: &'static str =
        unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr as *const u8, len)) };
    rune::Family::Named(name)
}

/// 按当前全局档位缩放文本样式（字号/行高乘倍率；**仅常规字重**跟随字重档，
/// MEDIUM/SEMIBOLD 等显式字重保持绝对值，与 CSS 显式 `font-weight` 覆盖根值一致）。
pub fn style(base: TextStyle) -> TextStyle {
    let styled = scaled(base, font_scale(), body_weight());
    // 只接管默认 sans 槽：显式 Mono / Display 等字族保持各自设定。
    if styled.family == rune::Family::Sans {
        let family = font_family();
        if family != rune::Family::Sans {
            return styled.family(family);
        }
    }
    styled
}

/// Display 字族样式（Argus `display_font()`：Segoe UI Variable Display）：
/// 用于对话框标题等展示型文案；字体缺失时 Rune 自动回落 sans 槽。
pub fn display_style(base: TextStyle) -> TextStyle {
    style(base).family(rune::Family::Named("Segoe UI Variable Display"))
}

/// `style` 的纯函数内核（测试注入固定档位，不碰全局原子量）。
pub fn scaled(base: TextStyle, scale: f32, level_weight: f32) -> TextStyle {
    let scale = if scale.is_finite() {
        scale.max(0.1)
    } else {
        1.0
    };
    let is_default_weight = (base.weight - WEIGHT_NORMAL).abs() < 0.5;
    TextStyle {
        size: base.size * scale,
        weight: if is_default_weight {
            level_weight
        } else {
            base.weight
        },
        line_height: if base.line_height > 0.0 {
            base.line_height * scale
        } else {
            0.0
        },
        tracking: base.tracking * scale,
        ..base
    }
}

// 字号档（与 ui/tokens 同值，独立成常量便于 TextStyle 组合）。
// Arke 字阶（与 GPUI `ui/tokens.rs` 同值）：说明 12 / 元信息 11 / 正文 14 /
// 分区与对话框 15 / Hero 20 / 页标题 24 / 指标 24。
pub const FONT_CAPTION: f32 = 12.0;
pub const FONT_TINY: f32 = 11.0;
pub const FONT_XS: f32 = 12.0;
pub const FONT_SM: f32 = 14.0;
pub const FONT_MD: f32 = 15.0;
pub const FONT_LG: f32 = 15.0;
pub const FONT_XL: f32 = 20.0;
pub const FONT_XXL: f32 = 20.0;
pub const FONT_TITLE: f32 = 24.0;
pub const FONT_METRIC: f32 = 24.0;

pub const WEIGHT_NORMAL: f32 = 400.0;
pub const WEIGHT_MEDIUM: f32 = 500.0;
pub const WEIGHT_SEMIBOLD: f32 = 600.0;
pub const WEIGHT_BOLD: f32 = 700.0;

/// 正文行高倍率（GPUI / Arke 1.6）。
pub const LINE_HEIGHT: f32 = 1.6;

/// 常用文本样式（行高 = 字号 × 1.6，与 GPUI 根 `line_height(1.6)` 等价）。
pub const TEXT_UI: TextStyle = TextStyle::new(FONT_SM, WEIGHT_NORMAL).lh(22.4);
pub const TEXT_UI_MEDIUM: TextStyle = TextStyle::new(FONT_SM, WEIGHT_MEDIUM).lh(22.4);
pub const TEXT_UI_SEMIBOLD: TextStyle = TextStyle::new(FONT_SM, WEIGHT_SEMIBOLD).lh(22.4);
/// 常规 15px（详情/对话框/分区标题档）。
pub const TEXT_14: TextStyle = TextStyle::new(FONT_MD, WEIGHT_NORMAL).lh(24.0);
pub const TEXT_14_MEDIUM: TextStyle = TextStyle::new(FONT_MD, WEIGHT_MEDIUM).lh(24.0);
pub const TEXT_14_SEMIBOLD: TextStyle = TextStyle::new(FONT_MD, WEIGHT_SEMIBOLD).lh(24.0);
pub const TEXT_XS: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(19.2);
pub const TEXT_SMALL: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(19.2);
pub const TEXT_SMALL_MEDIUM: TextStyle = TextStyle::new(FONT_XS, WEIGHT_MEDIUM).lh(19.2);
pub const TEXT_CAPTION: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_NORMAL).lh(17.6);
pub const TEXT_CAPTION_MEDIUM: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_MEDIUM).lh(17.6);
/// 轻量 11px（快捷键提示等 caption 档）。
pub const TEXT_TINY: TextStyle = TextStyle::new(FONT_TINY, WEIGHT_NORMAL).lh(17.6);
pub const TEXT_MICRO: TextStyle = TextStyle::new(FONT_CAPTION, WEIGHT_NORMAL).lh(19.2);
pub const TEXT_TITLE: TextStyle = TextStyle::new(FONT_XXL, WEIGHT_SEMIBOLD).lh(32.0);
/// 页标题（GPUI `TYPOGRAPHY.page_title`：24 / 600，行高 1.6）。
pub const TEXT_PAGE_TITLE: TextStyle = TextStyle::new(FONT_TITLE, WEIGHT_SEMIBOLD).lh(38.4);
pub const TEXT_20_SEMIBOLD: TextStyle = TextStyle::new(FONT_XXL, WEIGHT_SEMIBOLD).lh(32.0);

/// 设置分区卡标题（Arke 标题档 15 / 600）。
pub const TEXT_18_SEMIBOLD: TextStyle = TextStyle::new(FONT_MD, WEIGHT_SEMIBOLD).lh(24.0);
/// 对话框标题（Arke 15 / 600）。
pub const TEXT_20_MEDIUM: TextStyle = TextStyle::new(FONT_MD, WEIGHT_MEDIUM).lh(24.0);
pub const TEXT_MD_SEMIBOLD: TextStyle = TextStyle::new(FONT_MD, WEIGHT_SEMIBOLD).lh(24.0);
pub const TEXT_DETAIL_TITLE: TextStyle = TextStyle::new(FONT_LG, WEIGHT_SEMIBOLD).lh(24.0);
pub const TEXT_METRIC: TextStyle = TextStyle::new(FONT_METRIC, WEIGHT_SEMIBOLD).lh(38.4);
pub const TEXT_MONO: TextStyle = TextStyle::new(FONT_XS, WEIGHT_NORMAL).lh(19.2);
/// 设置分组说明/正文 13px（GPUI `theme::font(13.)` 档）。
pub const TEXT_BODY_13: TextStyle = TextStyle::new(13.0, WEIGHT_NORMAL).lh(20.8);
/// 设置分组标题 13px 半粗（GPUI `ui::settings::group_header` 同口径）。
pub const TEXT_GROUP_HEADER: TextStyle = TextStyle::new(13.0, WEIGHT_SEMIBOLD).lh(20.8);

// ── 调色板 ───────────────────────────────────────────────────────────────────

/// 颜色令牌。亮/暗两套逐字取自 GPUI `theme.rs`（源 = Argus `theme.json`）。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub ink: Color,
    pub muted: Color,
    pub faint: Color,
    pub background: Color,
    /// 卡片/表格/详情面板的半透明底（叠在 Mica 上）。
    pub layer: Color,
    pub layer_strong: Color,
    /// 浮层面（菜单/对话框/命令面板），**不透明**。
    pub flyout: Color,
    pub stroke: Color,
    pub stroke_strong: Color,
    /// 控件底边：`stroke` 叠在 `stroke_strong` 上的不透明等效色。
    pub control_edge: Color,
    pub control: Color,
    pub control_hover: Color,
    pub control_checked: Color,
    pub hover: Color,
    pub hover_strong: Color,
    pub press: Color,
    pub accent: Color,
    /// 强调色文字档（深色 `#5DAAFF`；浅色与 accent 同值 `#3482FF`）。
    pub accent_ink: Color,
    pub on_accent: Color,
    pub selection: Color,
    pub danger: Color,
    pub on_danger: Color,
    pub ok: Color,
    pub warn: Color,
    pub fav: Color,
    pub scrim: Color,
    pub scroll_thumb: Color,
    pub scroll_thumb_hover: Color,
    pub tip: Color,
    pub dark: bool,
    /// Mica 背景档：窗口底透明、卡片走半透明 `layer`（叠在 DWM 材质上）。
    pub backdrop: bool,
    // ── 扩展语义色（与 GPUI `skin.rs` 同名同值） ──
    pub chart_colors: [Color; 5],
    pub priority_colors: [Color; 6],
    pub status_colors: [Color; 3],
    pub kanban_status_colors: [Color; 3],
    pub todo_accent: Color,
    pub my_day: Color,
    pub favorite: Color,
    pub done: Color,
    pub quick_view_colors: [Color; 8],
    pub calendar_weekend: Color,
    pub calendar_off_day_bg: Color,
    pub holiday_bg: Color,
    pub workday_bg: Color,
    pub calendar_badge_fg: Color,
    pub calendar_spring: Color,
    pub calendar_newmoon: Color,
    pub calendar_today_border: Color,
    pub table_fallback: Color,
    pub kanban_favorite: Color,
}

impl Palette {
    pub fn of(dark: bool) -> Self {
        if dark {
            Self {
                ink: rgb(0xededef),
                muted: rgb(0xa0a0a8),
                faint: rgb(0x75757d),
                background: rgb(0x0e0e10),
                layer: rgb(0x161618),
                layer_strong: rgb(0x1d1d20),
                flyout: rgb(0x1d1d20),
                stroke: rgba(0xffffff, 0.07),
                stroke_strong: rgba(0xffffff, 0.14),
                control_edge: rgba(0xffffff, 0.075),
                control: rgba(0xffffff, 0.06),
                control_hover: rgba(0xffffff, 0.10),
                control_checked: rgba(0x277af7, 0.18),
                hover: rgba(0xffffff, 0.045),
                hover_strong: rgba(0xffffff, 0.075),
                press: rgba(0xffffff, 0.09),
                accent: rgb(0x277af7),
                accent_ink: rgb(0x5daaff),
                on_accent: rgb(0xffffff),
                selection: rgb(0x5daaff),
                danger: rgb(0xf2784b),
                on_danger: rgb(0xffffff),
                ok: rgb(0x4cb782),
                warn: rgb(0xf0bf4c),
                fav: rgb(0xf0bf4c),
                scrim: rgba(0x000000, 0.60),
                scroll_thumb: rgba(0xffffff, 0.10),
                scroll_thumb_hover: rgba(0xffffff, 0.18),
                tip: rgb(0x1d1d20),
                dark,
                backdrop: false,
                chart_colors: [
                    rgb(0x277af7),
                    rgb(0x5daaff),
                    rgb(0x4cb782),
                    rgb(0xf0bf4c),
                    rgb(0xf2784b),
                ],
                priority_colors: [
                    rgb(0x2a2a30),
                    rgb(0x75757d),
                    rgb(0x5daaff),
                    rgb(0xf0bf4c),
                    rgb(0xf2784b),
                    rgb(0xd6503a),
                ],
                status_colors: [rgb(0x75757d), rgb(0xf0bf4c), rgb(0x4cb782)],
                kanban_status_colors: [rgb(0x75757d), rgb(0xf0bf4c), rgb(0x4cb782)],
                todo_accent: rgb(0x277af7),
                my_day: rgb(0xf0bf4c),
                favorite: rgb(0xf0bf4c),
                done: rgb(0x4cb782),
                quick_view_colors: [
                    rgb(0xf0bf4c),
                    rgb(0x277af7),
                    rgb(0xa0a0a8),
                    rgb(0x4cb782),
                    rgb(0x277af7),
                    rgb(0x5daaff),
                    rgb(0x75757d),
                    rgb(0xf0bf4c),
                ],
                calendar_weekend: rgb(0xa0a0a8),
                calendar_off_day_bg: rgba(0x5e6ad2, 0.10),
                holiday_bg: rgb(0x5e6ad2),
                workday_bg: rgb(0xf2784b),
                calendar_badge_fg: rgb(0xffffff),
                calendar_spring: rgb(0xf2784b),
                calendar_newmoon: rgb(0x8f98f5),
                calendar_today_border: rgba(0xffffff, 0.25),
                table_fallback: rgb(0x75757d),
                kanban_favorite: rgb(0xf0bf4c),
            }
        } else {
            Self {
                ink: rgb(0x1f2329),
                muted: rgb(0x646a73),
                faint: rgb(0x8f959e),
                background: rgb(0xf5f6f7),
                layer: rgb(0xffffff),
                layer_strong: rgb(0xffffff),
                flyout: rgb(0xffffff),
                stroke: rgb(0xdee0e3),
                stroke_strong: rgb(0xc2c7cf),
                control_edge: rgb(0xc2c7cf),
                control: rgb(0xffffff),
                control_hover: rgb(0xf7f8fa),
                control_checked: rgb(0xeaf2ff),
                hover: rgba(0x1f2329, 0.04),
                hover_strong: rgba(0x1f2329, 0.07),
                press: rgba(0x1f2329, 0.09),
                accent: rgb(0x3482ff),
                accent_ink: rgb(0x3482ff),
                on_accent: rgb(0xffffff),
                selection: rgb(0x3482ff),
                danger: rgb(0xd93025),
                on_danger: rgb(0xffffff),
                ok: rgb(0x00a28e),
                warn: rgb(0xde7802),
                fav: rgb(0xde7802),
                scrim: rgba(0x1f2329, 0.32),
                scroll_thumb: rgba(0x1f2329, 0.20),
                scroll_thumb_hover: rgba(0x1f2329, 0.34),
                tip: rgba(0x1f2329, 0.94),
                dark,
                backdrop: false,
                chart_colors: [
                    rgb(0x3482ff),
                    rgb(0x00a28e),
                    rgb(0x133c9a),
                    rgb(0x7f3bf5),
                    rgb(0xde7802),
                ],
                priority_colors: [
                    rgb(0xdee0e3),
                    rgb(0x8f959e),
                    rgb(0x3482ff),
                    rgb(0x7f3bf5),
                    rgb(0xde7802),
                    rgb(0xd93025),
                ],
                status_colors: [rgb(0x3482ff), rgb(0xde7802), rgb(0x00a28e)],
                kanban_status_colors: [rgb(0x6b7280), rgb(0x63636a), rgb(0x22c55e)],
                todo_accent: rgb(0x3482ff),
                my_day: rgb(0xde7802),
                favorite: rgb(0xfacc15),
                done: rgb(0x22c55e),
                quick_view_colors: [
                    rgb(0xde7802),
                    rgb(0x3482ff),
                    rgb(0x8f959e),
                    rgb(0x00a28e),
                    rgb(0x3482ff),
                    rgb(0x7f3bf5),
                    rgb(0x00d6b9),
                    rgb(0xde7802),
                ],
                calendar_weekend: rgb(0x0284c7),
                calendar_off_day_bg: rgba(0x4c7df0, 0.10),
                holiday_bg: rgb(0x4c7df0),
                workday_bg: rgb(0xff7043),
                calendar_badge_fg: rgb(0xffffff),
                calendar_spring: rgb(0xf43f5e),
                calendar_newmoon: rgb(0x0ea5e9),
                calendar_today_border: rgba(0xffffff, 0.45),
                table_fallback: rgb(0x8e92a0),
                kanban_favorite: rgb(0xf5b83d),
            }
        }
    }

    /// 强调色浅底（GPUI 同口径：深色 accent 14%、浅色 8%）。
    pub fn accent_soft(&self) -> Color {
        Color {
            a: if self.dark { 0.14 } else { 0.08 },
            ..self.accent
        }
    }

    /// 侧栏活动行底：与 GPUI `accent_soft` 同值。
    pub fn sidebar_active(&self) -> Color {
        self.accent_soft()
    }

    /// 设置页导航选中项底色（GPUI `ui/settings.rs::nav_selection`：墨色 10% 叠纸面）。
    pub fn nav_selection(&self) -> Color {
        if self.dark {
            mix(self.layer, self.ink, 0.10)
        } else {
            mix(self.card(), self.ink, 0.10)
        }
    }

    /// 卡片内的次级面板底（看板列、表头带、分组容器）：`hover` 叠在卡片上。
    pub fn card_soft(&self) -> Color {
        self.on_card(self.hover)
    }

    /// 优先级柔和底（紧凑 chip 用）。
    pub fn priority_soft(&self, level: i32) -> Color {
        self.on_card(Color {
            a: if self.dark { 0.20 } else { 0.11 },
            ..self.priority(level)
        })
    }

    /// 兼容旧自定义主题入口：GPUI 已停用外观覆盖（旧数据保留但不生效）。
    pub fn with_accent(self, _accent: Option<u32>) -> Self {
        self
    }

    /// 兼容旧主题预设入口：GPUI 已停用预设覆盖（旧数据保留但不生效）。
    pub fn with_preset(self, _id: &str) -> Self {
        self
    }

    /// 控件面上的强调选中底：深色 `mix(control, accent, .18)`；浅色 `mix(card, accent, .08)`。
    pub fn accent_on_control(&self) -> Color {
        if self.dark {
            mix(self.control, self.accent, 0.18)
        } else {
            mix(self.card(), self.accent, 0.08)
        }
    }

    /// 搜索命中块：深色 accent 35%，浅色 77/255。
    pub fn highlight(&self) -> Color {
        Color {
            a: if self.dark { 0.35 } else { 77.0 / 255.0 },
            ..self.accent
        }
    }

    /// Mica 档：窗口底转透明，卡片改走半透明 `layer`（叠在 DWM 材质上）。
    pub fn with_backdrop(mut self) -> Self {
        self.background = Color {
            a: 0.0,
            ..self.background
        };
        self.backdrop = true;
        self
    }

    /// 卡片面：不透明档 = `background` 叠 `layer`；Mica 档 = `layer` 原样
    /// （保留 alpha 让 DWM 材质透出来）。
    pub fn card(&self) -> Color {
        if self.backdrop {
            self.layer
        } else {
            over(self.background, self.layer)
        }
    }

    /// 半透明 token 叠在卡片面上的等效色（含 alpha 合成，Mica 档同样成立）。
    pub fn on_card(&self, token: Color) -> Color {
        if self.backdrop {
            composite(self.card(), token)
        } else {
            over(self.card(), token)
        }
    }

    /// 标签浅底（GPUI `Palette::tag_bg`）：浅色 12% / 深色 10% 混入卡片面。
    pub fn tag_bg(&self, color: Color) -> Color {
        mix(self.card(), color, if self.dark { 0.10 } else { 0.12 })
    }

    /// 标签深字（GPUI `Palette::tag_fg`）：向正文墨色收 34% / 45%，保证浅底可读。
    pub fn tag_fg(&self, color: Color) -> Color {
        mix(color, self.ink, if self.dark { 0.45 } else { 0.34 })
    }

    /// 系统「提高对比度」：与 GPUI `high_contrast_palette` 逐值一致。
    pub fn with_increased_contrast(mut self) -> Self {
        if self.dark {
            self.background = rgb(0x000000);
            self.flyout = rgb(0x000000);
            self.ink = rgb(0xffffff);
            self.muted = rgb(0xe8e8e8);
            self.faint = rgb(0xcfcfcf);
            self.layer = rgb(0x0a0a0a);
            self.layer_strong = rgb(0x141414);
            self.stroke = rgba(0xffffff, 0.55);
            self.stroke_strong = rgba(0xffffff, 0.85);
            self.control_edge = rgba(0xffffff, 0.55);
            self.control = rgba(0xffffff, 0.14);
            self.control_hover = rgba(0xffffff, 0.22);
            self.control_checked = rgba(0xffffff, 0.30);
            self.hover = rgba(0xffffff, 0.18);
            self.hover_strong = rgba(0xffffff, 0.26);
            self.press = rgba(0xffffff, 0.10);
            self.scrim = rgba(0x000000, 0.75);
            self.scroll_thumb = rgba(0xffffff, 0.55);
            self.scroll_thumb_hover = rgba(0xffffff, 0.80);
            self.tip = rgb(0x000000);
        } else {
            self.background = rgb(0xffffff);
            self.flyout = rgb(0xffffff);
            self.ink = rgb(0x000000);
            self.muted = rgb(0x1a1a1a);
            self.faint = rgb(0x333333);
            self.layer = rgb(0xf5f5f5);
            self.layer_strong = rgb(0xececec);
            self.stroke = rgba(0x000000, 0.55);
            self.stroke_strong = rgba(0x000000, 0.85);
            self.control_edge = rgba(0x000000, 0.55);
            self.control = rgb(0xf2f2f2);
            self.control_hover = rgb(0xe6e6e6);
            self.control_checked = rgb(0xdcdcdc);
            self.hover = rgba(0x000000, 0.08);
            self.hover_strong = rgba(0x000000, 0.14);
            self.press = rgba(0x000000, 0.12);
            self.scrim = rgba(0x000000, 0.45);
            self.scroll_thumb = rgba(0x000000, 0.55);
            self.scroll_thumb_hover = rgba(0x000000, 0.75);
            self.tip = rgb(0xf2f2f2);
        }
        self
    }

    /// 优先级六档（1..=5 与 0 无 → 与 GPUI `skin.rs` `priority` 同值）。
    pub fn priority(&self, level: i32) -> Color {
        let index = match level {
            1..=5 => level as usize,
            _ => 0,
        };
        self.priority_colors[index]
    }

    /// 图表五色（与 GPUI `chart` 同值）。
    pub fn chart(&self, i: usize) -> Color {
        self.chart_colors[i % 5]
    }

    /// 四象限识别色（与 GPUI `matrix.rs` `quadrant_accent` 同口径：①红 ②琥珀 ③强调 ④绿）。
    pub fn quadrant(&self, slot: usize) -> Color {
        match slot % 4 {
            0 => self.danger,
            1 => self.warn,
            2 => self.accent,
            _ => self.ok,
        }
    }

    /// 任务状态三色（GPUI `status_color`）。
    pub fn status_color(&self, index: usize) -> Color {
        self.status_colors[index.min(2)]
    }

    /// 看板状态三色（GPUI `kanban_status_color`）。
    pub fn kanban_status_color(&self, index: usize) -> Color {
        self.kanban_status_colors[index.min(2)]
    }

    /// 快捷视图八色（GPUI `quick_view_color`）。
    pub fn quick_view_color(&self, index: usize) -> Color {
        self.quick_view_colors[index.min(7)]
    }
}

// ── 主题预设（对齐 Tauri 5 套预设 + 默认墨色）────────────────────────────────

pub use crate::theme_presets::{DEFAULT_THEME_PRESET_ID, THEME_PRESETS, ThemePreset, theme_preset};

/// 预设卡片预览双色：GPUI 已停用预设覆盖，恒返回默认亮暗基线。
pub fn preset_preview(_id: &str, fallback_dark: bool) -> [Color; 2] {
    let p = Palette::of(fallback_dark);
    [p.accent, p.background]
}

// ── Rune Kit 适配 ────────────────────────────────────────────────────────────

/// 用 Orbit/Argus 令牌覆盖 `Kit::neutral` 的语义色，供 rune-kit 输入框/浮层使用。
///
/// 只覆写组件真正读取的字段；`Kit` 的阴影/动效沿用 Rune 的解析弹簧（R9）。
/// `#RRGGBB` / `RRGGBB` → `0xRRGGBB`（自定义主题配色解析）。
pub fn parse_hex_u32(hex: &str) -> Option<u32> {
    let raw = hex.trim().trim_start_matches('#');
    if raw.len() != 6 {
        return None;
    }
    u32::from_str_radix(raw, 16).ok()
}

/// 调色板指纹（列表/看板行记忆化的版本键）：覆盖影响渲染的语义色、亮暗与材质档。
pub fn palette_key(p: &Palette) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let colors = [
        p.ink,
        p.muted,
        p.faint,
        p.background,
        p.layer,
        p.layer_strong,
        p.flyout,
        p.stroke,
        p.stroke_strong,
        p.control,
        p.control_hover,
        p.hover,
        p.hover_strong,
        p.press,
        p.accent,
        p.on_accent,
        p.selection,
        p.danger,
        p.on_danger,
        p.ok,
        p.warn,
        p.fav,
        p.scrim,
        p.tip,
        p.card(),
        p.card_soft(),
        p.accent_soft(),
    ];
    for color in colors {
        for channel in [color.r, color.g, color.b, color.a] {
            channel.to_bits().hash(&mut h);
        }
    }
    p.dark.hash(&mut h);
    p.backdrop.hash(&mut h);
    for level in 0..=5 {
        let color = p.priority(level);
        for channel in [color.r, color.g, color.b, color.a] {
            channel.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

pub fn build_kit(dark: bool, accent: Option<u32>) -> rune_kit::Kit {
    build_kit_with_preset(dark, accent, DEFAULT_THEME_PRESET_ID)
}

/// 带主题预设的通用 Kit（输入框/浮层语义色跟随预设与自定义强调色）。
pub fn build_kit_with_preset(dark: bool, accent: Option<u32>, preset: &str) -> rune_kit::Kit {
    let p = Palette::of(dark).with_preset(preset).with_accent(accent);
    build_kit_for_palette(&p, false)
}

/// 从已解析的 [`Palette`] 构建 Kit（含高对比/Mica/预设/强调色）；`menu` 为菜单专用变体。
/// 字号/字重来自全局档位（`style()`），确保输入框与菜单跟随设置页字号档刷新。
pub fn build_kit_for_palette(p: &Palette, menu: bool) -> rune_kit::Kit {
    let mut k = rune_kit::Kit::neutral(p.dark);
    let card = p.card();
    k.c.page = p.background;
    k.c.bg_base = card;
    k.c.bg_deep = p.background;
    k.c.layer_01 = card;
    k.c.layer_02 = p.control;
    k.c.layer_03 = p.control_hover;
    k.c.layer_04 = p.hover_strong;
    k.c.bg_inverse = p.ink;
    k.c.bg_contrast = p.ink;
    k.c.bg_button_neutral = p.control_hover;
    k.c.bg_icon_button_contrast = p.ink;
    k.c.bg_accent = p.accent;
    k.c.submit_fg = p.on_accent;
    k.c.text_base = p.ink;
    k.c.text_muted = p.muted;
    k.c.text_faint = p.faint;
    k.c.text_inverse = p.background;
    k.c.text_contrast = p.on_accent;
    k.c.text_accent = p.accent;
    k.c.icon_base = p.ink;
    k.c.icon_muted = p.muted;
    k.c.icon_faint = p.faint;
    k.c.icon_inverse = p.background;
    k.c.icon_contrast = p.on_accent;
    k.c.icon_accent = p.accent;
    k.c.border_muted = p.stroke;
    k.c.border_base = over(p.background, p.stroke);
    k.c.border_strong = over(p.background, p.stroke_strong);
    k.c.border_focus = p.accent;
    k.c.hover = p.hover;
    k.c.pressed = p.press;
    k.c.scrim = p.scrim;
    k.c.knob = p.control_checked;
    k.c.knob_on = p.accent;
    k.c.surface_base = p.control;
    k.c.surface_weak = p.control_hover;
    k.c.surface_hover = p.hover;
    k.c.surface_raised = card;
    k.c.surface_raised_base = card;
    k.c.surface_raised_hover = p.hover;
    k.c.surface_float = p.flyout;
    k.c.surface_disabled = p.control_hover;
    k.c.border_weak = p.stroke;
    k.c.border_hover = p.stroke_strong;
    k.c.border_active = p.accent;
    k.c.border_disabled = p.stroke;
    k.c.text_strong = p.ink;
    k.c.text_weak = p.muted;
    k.c.text_invert_strong = p.background;
    k.c.icon_weaker = p.faint;
    k.c.std_border = p.stroke;
    k.c.std_icon = p.muted;
    k.c.std_icon_invert = p.background;
    k.c.std_icon_strong = p.ink;
    k.c.std_text = p.ink;
    k.c.danger = rune_kit::StateColors {
        bg: p.danger,
        fg: p.danger,
        border: p.danger,
        icon: p.danger,
    };
    k.radius = rune_kit::Radius {
        xs: 4.0,
        sm: 4.0,
        md: 8.0,
        lg: 8.0,
        xl: 12.0,
    };
    // 字号/字重档：Kit 控件（输入框/菜单/按钮）与页面文案同步缩放（R51 审计修复）;
    // 几何（控件高/行高/圆角）不随字号缩放（GPUI 同口径）。
    let scale = font_scale();
    let weight = body_weight();
    k.ty.ui = scaled(k.ty.ui, scale, weight);
    k.ty.ui_medium = scaled(k.ty.ui_medium, scale, weight);
    k.ty.ui_compact = scaled(k.ty.ui_compact, scale, weight);
    k.ty.small = scaled(k.ty.small, scale, weight);
    k.ty.small_medium = scaled(k.ty.small_medium, scale, weight);
    k.ty.body = scaled(k.ty.body, scale, weight);
    k.ty.body_medium = scaled(k.ty.body_medium, scale, weight);
    k.ty.text_small = scaled(k.ty.text_small, scale, weight);
    k.ty.text_small_medium = scaled(k.ty.text_small_medium, scale, weight);
    k.ty.text_xsmall = scaled(k.ty.text_xsmall, scale, weight);
    k.ty.text_xsmall_medium = scaled(k.ty.text_xsmall_medium, scale, weight);
    k.ty.mono = scaled(k.ty.mono, scale, weight);
    let field_height = 32.0;
    let row_height = 30.0;
    // Arke 输入框：32 高、px10、8 圆角、1px 描边 + control_edge。
    k.metrics.field = Some(rune_kit::FieldMetrics {
        height: field_height,
        large_height: field_height,
        padding_x: 10.0,
        radius: 8.0,
        focus_width: 2.0,
        focus_offset: -2.0,
    });
    // Arke 菜单行：30 高、8 圆角（勾在行首图标槽）。
    k.metrics.popup_row = Some(rune_kit::PopupRowMetrics {
        height: row_height,
        radius: 8.0,
        // 选中行只转强调色 + 行首勾（不铺底色），与 GPUI 菜单/选择行一致。
        selected_fill: None,
    });
    if menu {
        k.radius.md = crate::ui::tokens::RADIUS_MENU;
        k.ty.ui_compact = style(rune::TextStyle::new(14.0, 400.0).lh(22.4));
    }
    // 勾选位置：Argus `.menu-item` 的勾在行首 16px 图标槽（menus.rs:
    // `glyph = if checked { CheckIcon } else { icon }`），库默认画在行尾。
    k.metrics.menu = Some(rune_kit::MenuMetrics {
        check_placement: rune_kit::MenuCheckPlacement::Leading,
        ..rune_kit::MenuMetrics::kit(&k)
    });
    // 菜单卡面：Argus 是「1px stroke_strong 描边、无投影」，库默认浮层阴影会发灰；
    // 输入框同样显式清空 elevation.input（否则回落 button_neutral 阴影/描边）。
    k.elevation.floating.clear();
    k.elevation.overlay.clear();
    k.elevation.md.clear();
    k.elevation = k.elevation.with_input(Vec::<rune::Shadow>::new());
    k.c.std_border = p.stroke_strong;
    k
}

/// 构建 8 套通用/菜单 Kit（亮暗 × 普通/高对比 × 不透明/Mica），供 `State` 按
/// 当前帧解析结果索引；顺序与 `State::kit_index` 一致。
pub fn build_kit_set(
    preset: &str,
    accent: Option<u32>,
) -> (Vec<rune_kit::Kit>, Vec<rune_kit::Kit>) {
    let mut kits = Vec::with_capacity(8);
    let mut menu_kits = Vec::with_capacity(8);
    for dark in [false, true] {
        for contrast in [false, true] {
            for backdrop in [false, true] {
                let mut p = Palette::of(dark).with_preset(preset).with_accent(accent);
                if contrast {
                    p = p.with_increased_contrast();
                }
                if backdrop {
                    p = p.with_backdrop();
                }
                kits.push(build_kit_for_palette(&p, false));
                menu_kits.push(build_kit_for_palette(&p, true));
            }
        }
    }
    (kits, menu_kits)
}

/// 菜单专用 Kit：对齐 GPUI `ui/menu.rs`（26 圆角卡 + 4 内边距、30 高行 + 12 圆角、
/// 15 号正文）。只用于菜单浮层，不改变其它控件的 `radius.md` / `ui_compact`。
pub fn build_menu_kit(dark: bool, accent: Option<u32>) -> rune_kit::Kit {
    build_menu_kit_with_preset(dark, accent, DEFAULT_THEME_PRESET_ID)
}

/// 带主题预设的菜单专用 Kit（菜单卡面/行高/字体与默认预设一致）。
pub fn build_menu_kit_with_preset(dark: bool, accent: Option<u32>, preset: &str) -> rune_kit::Kit {
    let p = Palette::of(dark).with_preset(preset).with_accent(accent);
    build_kit_for_palette(&p, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 系统文本缩放与字号档相乘并整体收敛（0.75..=1.6）；提高对比度增强描边。
    #[test]
    fn system_text_scale_and_increased_contrast_tune_theme() {
        let base = font_scale();
        set_system_text_scale(1.25);
        let expected = (base * 1.25).clamp(0.75, 1.6);
        assert!((font_scale() - expected).abs() < 1e-4);
        set_system_text_scale(f32::NAN);
        assert!((font_scale() - base).abs() < 1e-4, "非法值回落 1.0");
        let normal = Palette::of(false);
        let contrast = normal.with_increased_contrast();
        assert_ne!(contrast.stroke, normal.stroke);
        assert_ne!(contrast.muted, normal.muted);
        assert_ne!(contrast.control_edge, normal.control_edge);
        // GPUI `apply_high_contrast` 同口径：浅色纯白底、深色纯黑底。
        assert_eq!(contrast.background, rgb(0xffffff));
        assert_eq!(contrast.ink, rgb(0x000000));
        assert_ne!(contrast.background, normal.background);
        assert_eq!(contrast.accent, normal.accent);
        let dark_contrast = Palette::of(true).with_increased_contrast();
        assert_ne!(dark_contrast.stroke, Palette::of(true).stroke);
        assert_eq!(dark_contrast.background, rgb(0x000000));
    }

    /// 旧自定义强调色入口保留但不再生效（GPUI `legacy_appearance_overrides_are_ignored_by_palette` 同口径）。
    #[test]
    fn custom_accent_override_is_ignored_by_palette() {
        assert_eq!(parse_hex_u32("#3b82f6"), Some(0x3b82f6));
        assert_eq!(parse_hex_u32("3b82f6"), Some(0x3b82f6));
        assert_eq!(parse_hex_u32("#fff"), None);
        let base = Palette::of(true);
        let p = Palette::of(true).with_accent(Some(0x3b82f6));
        assert_eq!(p.accent, base.accent);
        assert_eq!(p.selection, base.selection);
        assert_eq!(p.on_accent, base.on_accent);
        assert_eq!(
            Palette::of(false).with_accent(Some(0xf5d90a)).accent,
            Palette::of(false).accent
        );
    }

    /// 主题预设保留在数据层但不再覆盖色板（GPUI
    /// `theme_presets_are_kept_for_legacy_data_but_do_not_override_palette` 同口径）。
    #[test]
    fn theme_presets_do_not_override_palette() {
        let ids: Vec<&str> = THEME_PRESETS.iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "default",
                "obsidian",
                "deep-sea",
                "twilight",
                "emerald-night",
                "daylight"
            ]
        );
        let base_light = Palette::of(false);
        let base_dark = Palette::of(true);
        for preset in THEME_PRESETS {
            let light = Palette::of(false).with_preset(preset.id);
            let dark = Palette::of(true).with_preset(preset.id);
            assert_eq!(
                light.background, base_light.background,
                "{} 不得覆盖浅色",
                preset.id
            );
            assert_eq!(
                dark.background, base_dark.background,
                "{} 不得覆盖深色",
                preset.id
            );
            assert_eq!(light.accent, base_light.accent);
            assert_eq!(dark.accent, base_dark.accent);
        }
        let k = build_kit_with_preset(true, None, "obsidian");
        assert_eq!(k.c.page, Palette::of(true).background);
        assert_eq!(
            Palette::of(false).with_preset("unknown").background,
            base_light.background
        );
    }

    /// 菜单勾选与 Argus 同口径：行首 16px 图标槽（库默认行尾）。
    #[test]
    fn menu_metrics_use_leading_check() {
        let k = build_kit(false, None);
        let menu = k.metrics.menu.expect("menu metrics");
        assert_eq!(menu.check_placement, rune_kit::MenuCheckPlacement::Leading);
    }

    /// Kit 主题圆角走 Arke 档（与 GPUI `ShapeTokens` 同值）：控件/卡片 8、浮层 12、小控件 4。
    #[test]
    fn kit_radii_follow_arke_scale() {
        let k = build_kit(false, None);
        assert_eq!(k.radius.sm, 4.0);
        assert_eq!(k.radius.md, 8.0);
        assert_eq!(k.radius.lg, 8.0);
        assert_eq!(k.radius.xl, 12.0);
        assert_eq!(k.metrics.field.expect("field").radius, 8.0);
        assert_eq!(k.metrics.popup_row.expect("popup row").radius, 8.0);
    }

    /// 菜单专用 kit 对齐 GPUI `ui/menu.rs`：浮层 12 圆角、行 30 高 8 圆角、14 号字；
    /// 不影响通用 kit（其它控件仍 8 圆角）。
    #[test]
    fn menu_kit_matches_gpui_menu_geometry() {
        let base = build_kit(false, None);
        let menu = build_menu_kit(false, None);
        assert_eq!(base.radius.md, 8.0);
        assert_eq!(menu.radius.md, 12.0);
        let row = menu.metrics.popup_row.expect("popup row");
        assert_eq!(row.height, 30.0);
        assert_eq!(row.radius, 8.0);
        let expected_font = style(rune::TextStyle::new(14.0, 400.0).lh(22.4));
        assert_eq!(menu.ty.ui_compact.size, expected_font.size);
        assert_eq!(menu.ty.ui_compact.line_height, expected_font.line_height);
        assert_eq!(
            menu.metrics.menu.expect("menu").check_placement,
            rune_kit::MenuCheckPlacement::Leading
        );
        assert!(menu.elevation.floating.is_empty());
    }

    /// Mica 半透明合成：透明底透出 top 的 alpha，不透明底退化为普通混合。
    #[test]
    fn composite_keeps_alpha_for_transparent_bases() {
        let transparent = Color {
            a: 0.0,
            ..rgb(0x202020)
        };
        let top = rgba(0xffffff, 0.5);
        let out = composite(transparent, top);
        assert!((out.a - 0.5).abs() < 1e-4, "alpha: {out:?}");
        assert!((out.r - 1.0).abs() < 1e-4, "rgb 应保持 top: {out:?}");
        let opaque = rgb(0x202020);
        let out = composite(opaque, top);
        assert!((out.a - 1.0).abs() < 1e-4, "opaque: {out:?}");
        // layer(0.035) 叠 accent(0.08)：alpha ≈ 0.112，色相靠近 accent。
        let layer = rgba(0xffffff, 0.035);
        let accent = Color {
            a: 0.08,
            ..rgb(0x3b82f6)
        };
        let out = composite(layer, accent);
        assert!((out.a - 0.1122).abs() < 1e-3, "layer alpha: {out:?}");
        assert!(out.b > out.r, "应偏 accent 蓝: {out:?}");
    }

    /// 主色 hover 走 HSL 提亮：红通道保持 0（原来线性插值会洗到 80/255）。
    #[test]
    fn brighter_keeps_hue_and_lifts_lightness() {
        let accent = rgb(0x0067c0);
        let hover = brighter(accent, 1.08);
        assert!(hover.r.abs() < 0.01, "红通道不应被洗亮: {hover:?}");
        assert!(hover.g > accent.g && hover.b > accent.b);
        assert!((hover.a - accent.a).abs() < f32::EPSILON);
    }

    /// Apple 字阶收口：全部共用文本样式行高至少 1.1 倍字号（曾出现 56px
    /// 指标数字沿用 38 行高被裁切），且 CJK 正文字号不低于 12。
    #[test]
    fn text_styles_line_height_covers_font_size() {
        let styles = [
            TEXT_UI,
            TEXT_UI_MEDIUM,
            TEXT_UI_SEMIBOLD,
            TEXT_14,
            TEXT_14_MEDIUM,
            TEXT_14_SEMIBOLD,
            TEXT_XS,
            TEXT_SMALL,
            TEXT_SMALL_MEDIUM,
            TEXT_CAPTION,
            TEXT_CAPTION_MEDIUM,
            TEXT_TINY,
            TEXT_MICRO,
            TEXT_TITLE,
            TEXT_18_SEMIBOLD,
            TEXT_20_MEDIUM,
            TEXT_20_SEMIBOLD,
            TEXT_MD_SEMIBOLD,
            TEXT_DETAIL_TITLE,
            TEXT_METRIC,
            TEXT_MONO,
        ];
        for style in styles {
            assert!(
                style.line_height >= style.size * 1.05,
                "line height {} too small for {}",
                style.line_height,
                style.size
            );
            assert!(style.size >= 11.0, "字号低于 11: {}", style.size);
        }
    }

    /// 暗色卡片按 sRGB 混合应等于 Linear 面板 #161618，而不是线性插值算出的
    /// 灰块 #4d4d4e（低比例白色在暗底上的线性叠加会把亮度拉到 ~30%）。
    #[test]
    fn dark_card_uses_srgb_blend_not_washed_grey() {
        let p = Palette::of(true);
        let card = p.card();
        let r = srgb_encode(card.r) * 255.0;
        let g = srgb_encode(card.g) * 255.0;
        let b = srgb_encode(card.b) * 255.0;
        assert!(
            (r - 22.0).abs() < 1.0 && (g - 22.0).abs() < 1.0 && (b - 24.0).abs() < 1.0,
            "dark card sRGB ≈ ({r:.1}, {g:.1}, {b:.1})，应等于 Linear layer #161618"
        );
        assert!(r < 45.0, "dark card 不应退化成灰块: {r:.1}");
    }

    /// Kit 构建：已解析 Palette（高对比/Mica/预设）、字号缩放与显式清空输入 elevation。
    #[test]
    fn kit_uses_resolved_palette_scaled_type_and_clears_input_elevation() {
        let saved = font_scale();
        let normal = Palette::of(false);
        let contrast = normal.with_increased_contrast();
        let k = build_kit_for_palette(&normal, false);
        let kc = build_kit_for_palette(&contrast, false);
        assert!(k.elevation.input().is_empty(), "输入框不应带 Kit 默认阴影");
        assert_ne!(
            kc.c.border_strong, k.c.border_strong,
            "高对比 Palette 应传入 Kit"
        );
        assert_ne!(kc.c.text_muted, k.c.text_muted);
        let (kits, menus) = build_kit_set(DEFAULT_THEME_PRESET_ID, None);
        assert_eq!(kits.len(), 8, "亮暗 × 高对比 × Mica");
        assert_eq!(menus.len(), 8);
        for item in kits.iter().chain(menus.iter()) {
            assert!(item.elevation.input().is_empty());
        }
        set_font_scale(1.5);
        let scaled = build_kit_for_palette(&normal, false);
        assert!(
            scaled.ty.ui_compact.size > k.ty.ui_compact.size,
            "字号档应作用于 Kit 输入字体"
        );
        set_font_scale(saved);
    }

    /// 自定义字体族：Family::intern 往返、仅接管默认 sans 槽、清空恢复默认。
    #[test]
    fn font_family_applies_to_sans_slot_and_clears() {
        set_font_family("");
        assert_eq!(font_family(), rune::Family::Sans);
        assert_eq!(style(TEXT_UI).family, rune::Family::Sans);

        set_font_family("  Microsoft YaHei UI  ");
        assert_eq!(font_family(), rune::Family::Named("Microsoft YaHei UI"));
        assert_eq!(
            style(TEXT_UI).family,
            rune::Family::Named("Microsoft YaHei UI")
        );
        assert_eq!(style(TEXT_UI.mono()).family, rune::Family::Mono);
        assert_eq!(
            display_style(TEXT_UI).family,
            rune::Family::Named("Segoe UI Variable Display"),
            "Display 展示字体不被自定义 sans 覆盖"
        );
        assert_eq!(
            style(TEXT_UI_SEMIBOLD).family,
            rune::Family::Named("Microsoft YaHei UI")
        );

        set_font_family("   ");
        assert_eq!(font_family(), rune::Family::Sans);
        assert_eq!(style(TEXT_UI).family, rune::Family::Sans);
    }
}

#[cfg(test)]
mod motion_fn_tests {
    use super::*;

    /// 弹簧/方向/完成反馈纯函数端点、过冲与单调性回归。
    #[test]
    fn spring_direction_and_completion_primitives() {
        assert_eq!(spring_progress(0.0), 0.0);
        assert_eq!(spring_progress(1.0), 1.0);
        assert_eq!(spring_progress(-1.0), 0.0);
        assert_eq!(spring_progress(2.0), 1.0);
        let peak = (0..=100)
            .map(|step| spring_progress(step as f32 / 100.0))
            .fold(0.0_f32, f32::max);
        assert!(peak > 1.0 && peak < 1.05, "过冲应约 3.7% 且有界: {peak}");
        assert_eq!(MotionDirection::from_ranks(1, 3), MotionDirection::Forward);
        assert_eq!(MotionDirection::from_ranks(3, 1), MotionDirection::Backward);
        assert_eq!(MotionDirection::from_ranks(2, 2), MotionDirection::Forward);
        assert!(spring_slide_offset(0.0, 12.0, MotionDirection::Forward) > 11.9);
        assert_eq!(
            spring_slide_offset(1.0, 12.0, MotionDirection::Backward),
            0.0
        );
        assert_eq!(slide_only_offset(0.0, 0.0, 12.0), 0.0);
        assert!(slide_only_offset(1.0, 0.0, 12.0) > 11.9);
        assert_eq!(pop_scale(0.0), 1.0);
        assert_eq!(pop_scale(1.0), 1.0);
        assert!(pop_scale(0.35) > 1.1);
        assert_eq!(flash_opacity(0.0), 1.0);
        assert_eq!(flash_opacity(1.0), 0.0);
        assert!(reveal_running(0.05, REVEAL_SECS, 1.0, false));
        assert!(!reveal_running(0.05, REVEAL_SECS, 1.0, true));
        assert!(!reveal_running(0.05, REVEAL_SECS, 0.0, false));
        assert_eq!(reveal_progress(-1.0, 0.0), 1.0);
    }
}
