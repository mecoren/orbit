//! Orbit 主题：Apple-inspired（iOS 26 Liquid Glass）设计令牌的 GPUI 实现。
//!
//! 口径（2026-12-18 风格基线切换到 Apple-inspired 规范）：
//! - 颜色只从 [`Palette`] 取；页面不写 `rgb(…)`/`rgba(…)`/`oklch(…)`。
//! - air 底 + 近不透明白卡 + ink/titanium 单色字阶；jade 只做正向数据、
//!   ember 只做破坏性/错误；主操作 = 墨色玻璃胶囊，不再使用饱和蓝强调。
//! - 圆角同心：控件 12 / 菜单行 14 / 内容卡 26 / 胶囊 999（`ui/tokens.rs`）。
//! - 设计规范来自 iOS 26 Liquid Glass card（air mesh、surface 26pt、ink glass）。

#![allow(dead_code)] // 设计系统表面按页面接线逐项消费。

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use crate::ui::tokens::FONT_XS;

/// 全局字号缩放（设置页 5 档；0.923 / 1 / 1.077 / 1.154 / 1.231）。
///
/// 每个 `.text_size(px(…))` 都经 [`font`] 换算；几何常量（行高/间距/宽度）
/// 不随之缩放，保证默认档几何断言不变、档位切换只影响文字。
static FONT_SCALE_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0x3F80_0000); // f32 1.0

/// 设置页字号档位对应的缩放（与 `Settings::font_scale` 同口径）。
pub fn set_font_scale(scale: f32) {
    FONT_SCALE_BITS.store(scale.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn font_scale() -> f32 {
    f32::from_bits(FONT_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// 字号缩放入口：所有文本尺寸统一走这里（默认档 = 原值）。
pub fn font(size: f32) -> Pixels {
    px(size * font_scale())
}

/// 全局字重档位（0..=4 → 300/400/500/600/700；默认 1=常规 400）。
///
/// 与 Tauri 的 `<html>` 内联 font-weight 同语义：只影响未显式指定字重的
/// 「裸文字」；显式 MEDIUM/SEMIBOLD/BOLD（组件标题/按钮等）保持绝对值。
static FONT_WEIGHT_LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub fn set_font_weight_level(level: u32) {
    FONT_WEIGHT_LEVEL.store(level.min(4), std::sync::atomic::Ordering::Relaxed);
}

pub fn font_weight_level() -> u32 {
    FONT_WEIGHT_LEVEL.load(std::sync::atomic::Ordering::Relaxed)
}

/// 界面密度三档（本机设置，默认标准 = 既有几何常量不变）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Standard,
    Spacious,
}

impl Density {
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

    pub fn next(self) -> Self {
        match self {
            Self::Compact => Self::Standard,
            Self::Standard => Self::Spacious,
            Self::Spacious => Self::Compact,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Compact => 0,
            Self::Standard => 1,
            Self::Spacious => 2,
        }
    }

    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Compact,
            2 => Self::Spacious,
            _ => Self::Standard,
        }
    }
}

static DENSITY: AtomicU8 = AtomicU8::new(1);

pub fn set_density(density: Density) {
    DENSITY.store(density.code(), Ordering::Relaxed);
}

pub fn density() -> Density {
    Density::from_code(DENSITY.load(Ordering::Relaxed))
}

/// 列表任务行高：紧凑 26 / 标准 30 / 宽松 36。
pub fn row_height() -> f32 {
    match density() {
        Density::Compact => 26.,
        Density::Standard => crate::ui::tokens::ROW_HEIGHT,
        Density::Spacious => 36.,
    }
}

/// 分组标题/Logbook 日头等行高随密度缩放；标准档等于既有几何常量。
pub fn group_header_height() -> f32 {
    match density() {
        Density::Compact => 26.,
        Density::Standard => crate::ui::tokens::GROUP_HEADER_HEIGHT,
        Density::Spacious => 34.,
    }
}

pub fn logbook_day_height() -> f32 {
    match density() {
        Density::Compact => 30.,
        Density::Standard => crate::ui::tokens::LOGBOOK_DAY_HEIGHT,
        Density::Spacious => 40.,
    }
}

pub fn settings_row_height() -> f32 {
    match density() {
        Density::Compact => 60.,
        Density::Standard => crate::ui::tokens::SETTINGS_ROW_HEIGHT,
        Density::Spacious => 76.,
    }
}

pub fn kanban_card_padding() -> f32 {
    match density() {
        Density::Compact => 8.,
        Density::Standard => 10.,
        Density::Spacious => 14.,
    }
}

/// 用户自选字体家族（None = 系统默认 sans）。
///
/// 单槽有界：随外观设置整体替换，旧值丢弃；进程退出即释放。
// bounded-by-lifecycle: 单槽仅存当前字体家族，进程退出释放。
static FONT_FAMILY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// 字体家族版本号：每次 set 递增，用于失效 `fonts` 的线程本地 Font 缓存。
static FONT_FAMILY_VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn set_font_family(family: Option<&str>) {
    let next = family
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    if let Ok(mut slot) = FONT_FAMILY.lock() {
        *slot = next;
    }
    FONT_FAMILY_VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn font_family() -> Option<String> {
    FONT_FAMILY.lock().ok().and_then(|slot| slot.clone())
}

pub fn font_family_version() -> u64 {
    FONT_FAMILY_VERSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// 系统高对比度（Windows「高对比度模式」）。
///
/// 开启时 [`Palette`] 切最大对比档（纯黑白文字/描边、不透明表面），主窗在
/// 创建时改用 Opaque 背景（Mica 透壁纸会破坏对比度）。系统档位热切换需重启；
/// 窗口背景在 `open_window` 时固定。非 Windows 恒 false。
static HIGH_CONTRAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_high_contrast(on: bool) {
    HIGH_CONTRAST.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn high_contrast() -> bool {
    HIGH_CONTRAST.load(std::sync::atomic::Ordering::Relaxed)
}

/// 当前窗口是否以 Mica 合成背景运行（主窗创建时固定，遮罩合成层判据）。
///
/// 与 `main.rs` 的 `WindowBackgroundAppearance` 同一判据：高对比度、
/// `ORBIT_OPAQUE_WINDOW`、非 Windows、Mica 版本不足一律为 false。
static BACKDROP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_backdrop(on: bool) {
    BACKDROP.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn backdrop_enabled() -> bool {
    BACKDROP.load(std::sync::atomic::Ordering::Relaxed)
}

/// 读取 Windows `SPI_GETHIGHCONTRAST`（其他平台恒 false）。
#[cfg(target_os = "windows")]
pub fn system_high_contrast() -> bool {
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            &mut hc as *mut _ as *mut std::ffi::c_void,
            0,
        )
    };
    ok != 0 && hc.dwFlags & HCF_HIGHCONTRASTON != 0
}

#[cfg(not(target_os = "windows"))]
pub fn system_high_contrast() -> bool {
    false
}

/// 裸文字的全局基字重（根 `Font` 与 `text_width` 测量同源）。
pub fn body_weight() -> FontWeight {
    FontWeight(match font_weight_level() {
        0 => 300.,
        2 => 500.,
        3 => 600.,
        4 => 700.,
        _ => 400.,
    })
}

/// 用户自选强调色（`0xRRGGBB`）；`u32::MAX` = 未覆盖，跟随亮暗默认蓝。
static ACCENT_OVERRIDE_BITS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(u32::MAX);

/// 设置页「强调色」：None 恢复 Apple-inspired 默认墨色（亮 #111114 / 暗 #f5f5f7）。
pub fn set_accent_override(hex: Option<u32>) {
    ACCENT_OVERRIDE_BITS.store(
        hex.unwrap_or(u32::MAX),
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn accent_override() -> Option<u32> {
    let bits = ACCENT_OVERRIDE_BITS.load(std::sync::atomic::Ordering::Relaxed);
    (bits != u32::MAX).then_some(bits)
}

/// 是否跟随 Windows 系统强调色（外观页开关；默认开启，Argus 同口径）。
static FOLLOW_SYSTEM_ACCENT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn set_follow_system_accent(follow: bool) {
    FOLLOW_SYSTEM_ACCENT.store(follow, std::sync::atomic::Ordering::Relaxed);
}

fn follow_system_accent() -> bool {
    FOLLOW_SYSTEM_ACCENT.load(std::sync::atomic::Ordering::Relaxed)
}

/// 主题预设元数据（对齐 Tauri `PRESET_PALETTES` / NSH `THEME_PRESETS` 的 5 套：
/// 黑曜石 / 深海 / 暮光 / 翡翠夜 / 日光）。`system`（跟随系统）是 GPUI 的默认
/// Apple-inspired 双模式基底，不在此表内。
///
/// 预设同时固定亮暗基底（与 Tauri 的 `.dark` 同语义）：选中预设会写 `theme_mode`
/// 并退出自定义主题/强调色；切换模式或选强调色会回到 `system` 档。
pub struct PalettePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub dark: bool,
    pub accent: u32,
    pub background: u32,
    card: (u32, f32),
    high: u32,
    flyout: u32,
    input: u32,
    ink: u32,
    muted: u32,
    border: (u32, f32),
    hover_tint: (u32, f32),
}

pub const PALETTE_PRESETS: [PalettePreset; 5] = [
    PalettePreset {
        id: "obsidian",
        label: "黑曜石",
        dark: true,
        accent: 0x3b82f6,
        background: 0x0d1018,
        card: (0x181c27, 0.92),
        high: 0x1b2030,
        flyout: 0x181c27,
        input: 0x1c2233,
        ink: 0xf5f5f7,
        muted: 0x9aa3b2,
        border: (0x94a3ff, 0.12),
        hover_tint: (0x94a3ff, 0.10),
    },
    PalettePreset {
        id: "deep-sea",
        label: "深海",
        dark: true,
        accent: 0x38bdf8,
        background: 0x0b1622,
        card: (0x111e2e, 0.92),
        high: 0x142438,
        flyout: 0x101d2e,
        input: 0x16283a,
        ink: 0xe6f1ff,
        muted: 0x7f98b3,
        border: (0x94c5ff, 0.12),
        hover_tint: (0x93c5fd, 0.10),
    },
    PalettePreset {
        id: "twilight",
        label: "暮光",
        dark: true,
        accent: 0xf97316,
        background: 0x1a1210,
        card: (0x221814, 0.92),
        high: 0x2a1c17,
        flyout: 0x221814,
        input: 0x2e201b,
        ink: 0xf7ece6,
        muted: 0xa68a7d,
        border: (0xffbe96, 0.12),
        hover_tint: (0xffb482, 0.10),
    },
    PalettePreset {
        id: "emerald-night",
        label: "翡翠夜",
        dark: true,
        accent: 0x10b981,
        background: 0x0c1612,
        card: (0x10201a, 0.92),
        high: 0x13261e,
        flyout: 0x10201a,
        input: 0x172a20,
        ink: 0xe6f6ef,
        muted: 0x7a9c8c,
        border: (0xa0ffd2, 0.12),
        hover_tint: (0xa0ffd2, 0.08),
    },
    PalettePreset {
        id: "daylight",
        label: "日光",
        dark: false,
        accent: 0x2563eb,
        background: 0xf8f7f4,
        card: (0xffffff, 0.95),
        high: 0xffffff,
        flyout: 0xffffff,
        input: 0xf1efe9,
        ink: 0x1f1c16,
        muted: 0x8a8378,
        border: (0x3c321e, 0.10),
        hover_tint: (0x3c321e, 0.06),
    },
];

/// 当前主题预设编码：0 = system（Apple 默认基底），1..=5 = [`PALETTE_PRESETS`] 下标 + 1。
static PALETTE_PRESET_CODE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// 按 id 查预设定档（`system` / `custom` / 未知值返回 None）。
pub fn preset_info(id: &str) -> Option<&'static PalettePreset> {
    PALETTE_PRESETS.iter().find(|preset| preset.id == id)
}

/// 切换当前预设（`system` / `custom` / 未知值均回落 Apple 默认基底）。
pub fn set_palette_preset(id: &str) {
    let code = PALETTE_PRESETS
        .iter()
        .position(|preset| preset.id == id)
        .map(|index| index as u32 + 1)
        .unwrap_or(0);
    PALETTE_PRESET_CODE.store(code, std::sync::atomic::Ordering::Relaxed);
}

/// 当前生效的预设（None = `system` Apple 默认基底）。
pub fn palette_preset() -> Option<&'static PalettePreset> {
    let code = PALETTE_PRESET_CODE.load(std::sync::atomic::Ordering::Relaxed);
    (code > 0)
        .then(|| PALETTE_PRESETS.get(code as usize - 1))
        .flatten()
}

/// 系统强调色（亮色模式取 AccentDark1、暗色取 AccentLight2，Argus 同源）。
///
/// WinRT `UISettings` 在进程内只读一次；取不到（非 Windows/精简系统）回落
/// 主题默认蓝。Argus 自身也只在次要化应用时重读，不做实时监听。
fn system_accent() -> Option<(u32, u32)> {
    static CACHE: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    *CACHE.get_or_init(read_system_accent)
}

#[cfg(windows)]
fn read_system_accent() -> Option<(u32, u32)> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let settings = UISettings::new().ok()?;
    let hex = |kind: UIColorType| -> Option<u32> {
        let color = settings.GetColorValue(kind).ok()?;
        Some((color.R as u32) << 16 | (color.G as u32) << 8 | color.B as u32)
    };
    Some((
        hex(UIColorType::AccentDark1)?,
        hex(UIColorType::AccentLight2)?,
    ))
}

#[cfg(not(windows))]
fn read_system_accent() -> Option<(u32, u32)> {
    None
}

/// 强调色上的前景色：墨色与白色取对比度更高者（WCAG 相对亮度）。
///
/// 旧实现按 0.55 阈值切白/黑，导致 `deep-sea` #38bdf8（亮度 0.44）上的白字
/// 对比度仅 ~2.1:1；按实际对比度择优后浅蓝/橙/绿都落到深墨字，满足 ≥3:1。
fn on_accent_for(hex: u32) -> Hsla {
    let ink: Hsla = rgb(0x111114).into();
    let white: Hsla = rgb(0xffffff).into();
    let bg: Hsla = rgb(hex).into();
    if contrast_ratio(ink, bg) >= contrast_ratio(white, bg) {
        ink
    } else {
        white
    }
}

/// 窗口尺寸基线：与 Tauri 版一致（1280×832 / min 900×600）。
pub const WINDOW_WIDTH: f32 = 1280.;
pub const WINDOW_HEIGHT: f32 = 832.;
pub const WINDOW_MIN_WIDTH: f32 = 900.;
pub const WINDOW_MIN_HEIGHT: f32 = 600.;

/// 标题栏高度：Argus `toolbarHeight` = 48。
pub const TOOLBAR_HEIGHT: f32 = 48.;
/// 窗口控制按钮命中区：46×48（占满标题栏高，hover 背景贴满上下边；图标居中
/// 与相邻 32 高动作钮同一中线）。
pub const CAPTION_BUTTON_WIDTH: f32 = 46.;
pub const CAPTION_BUTTON_HEIGHT: f32 = TOOLBAR_HEIGHT;

/// 页签栏：32 高 + 下方 6 间距（Argus `layout.rs:1928-1940`）。
pub const TAB_BAR_HEIGHT: f32 = 32.;
pub const TAB_BAR_GAP: f32 = 6.;
/// 状态栏：Argus 规格 24（默认字号档下 6 + 17 + 8 = 31）。
pub const STATUS_HEIGHT: f32 = 31.;

/// 状态栏行高随字号档增长（Argus `layout.rs:1701-1708` 的 `17 + text_growth(12,1.4)`）。
///
/// 默认档精确等于 [`STATUS_HEIGHT`]（几何探针不漂移）；放大档下 12px 状态文字
/// 不再被 17px 固定行高裁切。
pub fn status_height() -> Pixels {
    px(status_height_for(font_scale()))
}

/// 状态栏高度的纯公式（`scale` = 字号档缩放），供单测与几何探针复用。
pub fn status_height_for(scale: f32) -> f32 {
    STATUS_HEIGHT + (12. * scale - 12.) * 1.4
}

/// 侧导航（可选模式）：默认 184 / 折叠 48 / 区间 150–320 / 内缩 4 / 键盘步进 16。
pub const NAV_WIDTH: f32 = 184.;
pub const NAV_RAIL: f32 = 48.;
pub const NAV_MIN_WIDTH: f32 = 150.;
pub const NAV_MAX_WIDTH: f32 = 320.;
pub const NAV_INSET: f32 = 4.;
pub const NAV_KEY_STEP: f32 = 16.;

/// 详情面板宽度：Argus 默认 348，最小 300、最大 560，且不超过视口 45%。
pub const DETAILS_WIDTH: f32 = 348.;
pub const DETAILS_MIN_WIDTH: f32 = 300.;
pub const DETAILS_MAX_WIDTH: f32 = 560.;
/// 详情面板最多占视口宽度（Argus `WINDOW_SHARE`）。
pub const DETAILS_WINDOW_SHARE: f32 = 0.45;
/// 内容区外边距（Argus 卡片两侧 12）。
pub const CONTENT_INSET: f32 = 12.;
/// 内联详情栏旁保留的最小内容宽度：列表固定列（截止/优先级/项目/动作）+ 标题最小宽。
/// 低于该值时详情栏改右缘覆盖抽屉（Tauri 窄窗 Sheet 同口径），避免 900 最小窗列重叠。
pub const CONTENT_MIN_WIDTH_WITH_DETAILS: f32 = 620.;

/// 详情栏是否改为右缘覆盖抽屉：去掉侧栏、页面左右外边距（12×2）与列间距（10）后，
/// 内容区宽度不足以容纳列表列布局时返回 true。宽窗保持内联 348 栏。
pub fn details_overlay_mode(viewport_width: f32, nav_width: f32, details_width: f32) -> bool {
    viewport_width - nav_width - CONTENT_INSET * 2. - 10. - details_width
        < CONTENT_MIN_WIDTH_WITH_DETAILS
}
/// 统计卡行高：Argus `vitalsHeight` = 128。
pub const VITALS_HEIGHT: f32 = 128.;

/// 字阶（px，Apple 规范正文 15）。
pub const FONT_BASE: f32 = 15.;
pub const LINE_HEIGHT: f32 = 1.4;

/// 同心圆角刻度（Apple-inspired）：控件/内嵌块 12，菜单行 14，内容卡 26，胶囊 999。
pub const RADIUS: f32 = 12.;
pub const RADIUS_MENU: f32 = 14.;
pub const RADIUS_CARD: f32 = 26.;
/// 内嵌分组 tile（26pt 卡内缩 8 的同心档；详情/侧栏内部分组）。
pub const RADIUS_TILE: f32 = 18.;
pub const RADIUS_PILL: f32 = 999.;

/// 兼容别名：旧 GPUI 代码沿用 React 几何常量名，映射到 Argus 最近档。
pub const RADIUS_SM: f32 = RADIUS;
pub const RADIUS_MD: f32 = RADIUS_MENU;
pub const RADIUS_LG: f32 = RADIUS_CARD;
pub const RADIUS_XL: f32 = RADIUS_CARD;
pub const TITLE_BAR_HEIGHT: f32 = TOOLBAR_HEIGHT;
pub const SIDEBAR_EXPANDED: f32 = NAV_WIDTH;
pub const SIDEBAR_COLLAPSED: f32 = NAV_RAIL;

/// 兼容别名：色板选择（Argus 基线只有亮/暗两套，true = dark）。
pub type PaletteId = bool;

/// 优先级六档色（固定序列，供视图快速取色，不依赖当前 Palette）。
pub fn priority_color(level: i32) -> Hsla {
    // 规范：单色墨水/钛灰梯度承载优先级，最高档才用 ember 警示。
    match level {
        1 => rgb(0x9c9ca3).into(),
        2 => rgb(0x63636a).into(),
        3 => rgb(0x111114).into(),
        4 => rgb(0xd9480f).into(),
        5 => rgb(0x8f2e08).into(),
        _ => rgb(0xd1d5db).into(),
    }
}

/// 动效（Argus `--t-med/--t-slow`）。
pub const MOTION_FAST: u64 = 167;
pub const MOTION_SLOW: u64 = 250;
/// 页面入场位移（px）：本壳为侧导航，取 Argus 侧导航档的纵向 24
/// （`frontend/widgets.rs:1816-1821`；顶导航档的横向 32 不适用）。
pub const PAGE_ENTER_SHIFT: f32 = 24.;

use std::sync::atomic::{AtomicU8, Ordering};

static REDUCED_MOTION_OVERRIDE: AtomicU8 = AtomicU8::new(0);

/// 减弱动效解析：显式设置优先，否则回落系统开关/测试 marker。
pub fn resolve_reduced_motion(override_value: Option<bool>, system_enabled: bool) -> bool {
    override_value.unwrap_or(system_enabled)
}

/// 设置应用内「减弱动态效果」覆盖（None = 跟随系统）。
pub fn set_reduced_motion_override(value: Option<bool>) {
    let next = match value {
        Some(true) => 2,
        Some(false) => 1,
        None => 0,
    };
    REDUCED_MOTION_OVERRIDE.store(next, Ordering::Relaxed);
}

/// 减少动效：应用内设置 > 可执行文件同目录 `reduced-motion` marker >
/// Windows 系统「显示动画」开关（截图/评测固定动效）。
pub fn reduced_motion() -> bool {
    match REDUCED_MOTION_OVERRIDE.load(Ordering::Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    use std::sync::OnceLock;
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| {
        if let Ok(exe) = std::env::current_exe()
            && exe
                .parent()
                .is_some_and(|dir| dir.join("reduced-motion").exists())
        {
            return true;
        }
        #[cfg(target_os = "windows")]
        {
            if !system_animations_enabled() {
                return true;
            }
        }
        false
    })
}

#[cfg(target_os = "windows")]
fn system_animations_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    // SAFETY: 传入 4 字节 BOOL 输出缓冲与正确 cbSize；失败按「开启动画」处理。
    unsafe {
        let mut enabled: i32 = 1;
        let ok = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut enabled as *mut _ as *mut core::ffi::c_void,
            0,
        );
        ok != 0 && enabled != 0
    }
}

/// 页面入场时长：减少动效时归零。
pub fn page_enter_ms() -> u64 {
    if reduced_motion() { 0 } else { MOTION_SLOW }
}

/// 字体栈：Argus 在 Windows 上的族序。
///
/// 中文族必须排在日文族之前，否则英文系统会把中文字形渲染成日文变体。
pub mod fonts {
    use std::sync::Arc;

    use gpui_kit::{Font, FontFallbacks, FontFeatures, FontStyle, SharedString};

    /// 界面正文（系统字体：Windows Segoe UI Variable，Apple 平台回落 SF Pro）。
    pub const SANS: &str = "Segoe UI Variable Text";
    /// 大号标题 / vitals 数字。
    pub const DISPLAY: &str = "Segoe UI Variable Display";
    /// 等宽：时间戳/哈希/快捷键占位。
    pub const MONO: &str = "Cascadia Mono";
    /// 系统提示浮层。
    pub const TOOLTIP: &str = "Segoe UI";

    /// 回退链（中文族在日文族之前）。
    pub const FALLBACK: &[&str] = &[
        "SF Pro Text",
        "SF Pro Display",
        "PingFang SC",
        "Segoe UI",
        "Microsoft YaHei UI",
        "Yu Gothic UI",
        "Meiryo",
        "Segoe UI Symbol",
    ];
    pub const MONO_FALLBACK: &[&str] = &["Cascadia Code", "Consolas", "Microsoft YaHei UI"];

    pub fn sans() -> SharedString {
        SANS.into()
    }

    pub fn display() -> SharedString {
        DISPLAY.into()
    }

    pub fn mono() -> SharedString {
        MONO.into()
    }

    /// 当前界面字体家族：用户自选优先，未设置时回落系统 sans。
    pub fn active_sans() -> SharedString {
        super::font_family()
            .map(SharedString::from)
            .unwrap_or_else(sans)
    }

    /// 等宽数字特性：时间戳、大小、计数、序号在同一列里不横向抖动。
    pub fn tabular() -> FontFeatures {
        use std::sync::OnceLock;
        static FEATURES: OnceLock<FontFeatures> = OnceLock::new();
        FEATURES
            .get_or_init(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            .clone()
    }

    fn fallbacks(list: &[&str]) -> Option<FontFallbacks> {
        Some(FontFallbacks::from_fonts(
            list.iter().map(|name| (*name).to_string()).collect(),
        ))
    }

    fn build(family: SharedString, mono: bool) -> Font {
        Font {
            family,
            features: if mono {
                FontFeatures::default()
            } else {
                tabular()
            },
            fallbacks: fallbacks(if mono { MONO_FALLBACK } else { FALLBACK }),
            weight: super::body_weight(),
            style: FontStyle::Normal,
        }
    }

    thread_local! {
        // 每线程缓存 4 种常用 Font（ui/display/mono/tooltip），键 = 字体家族版本 + 字重档。
        // Font 字段均为 Arc/SharedString 轻量句柄，命中后只做一次 clone，不再重建
        // fallbacks Vec 或锁全局字体家族。
        static FONT_CACHE: std::cell::RefCell<[Option<(u64, u32, Font)>; 4]> =
            const { std::cell::RefCell::new([None, None, None, None]) };
    }

    fn cached(
        kind: usize,
        family_version: u64,
        family: impl FnOnce() -> SharedString,
        mono: bool,
    ) -> Font {
        let weight = super::font_weight_level();
        FONT_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if let Some((cached_version, cached_weight, font)) = &cache[kind]
                && *cached_version == family_version
                && *cached_weight == weight
            {
                return font.clone();
            }
            let font = build(family(), mono);
            cache[kind] = Some((family_version, weight, font.clone()));
            font
        })
    }

    /// 界面默认字体（根节点 `.font()` 一次）。
    pub fn ui_font() -> Font {
        cached(0, super::font_family_version(), active_sans, false)
    }

    /// 大号标题字体。
    pub fn display_font() -> Font {
        cached(1, 0, display, false)
    }

    /// 等宽字体。
    pub fn mono_font() -> Font {
        cached(2, 0, mono, true)
    }

    /// 系统提示浮层字体（Argus `tooltip` 族序）。
    pub fn tooltip_font() -> Font {
        cached(3, 0, || TOOLTIP.into(), false)
    }

    /// 兼容旧名：界面正文字体。
    pub fn font() -> Font {
        ui_font()
    }
}

/// 颜色令牌。light / dark 两套按 Argus `theme.json` 逐字取值。
#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub background: Hsla,
    /// 卡片/表格/详情面板的半透明底（叠在 Mica 上）。
    pub layer: Hsla,
    pub layer_strong: Hsla,
    /// 浮层面（菜单/对话框/命令面板），**不透明**。
    pub flyout: Hsla,
    pub stroke: Hsla,
    pub stroke_strong: Hsla,
    /// 控件底边：`stroke` 叠在 `stroke_strong` 上的不透明等效色。
    pub control_edge: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub control_checked: Hsla,
    pub hover: Hsla,
    pub hover_strong: Hsla,
    pub press: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    /// 表格右键行描边等（Argus 用库默认 selection：暗 #55a0fc / 亮 #1d4ed8）。
    pub selection: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
    pub ok: Hsla,
    pub warn: Hsla,
    /// 收藏星标（orbit 语义色，Argus 无）。
    pub fav: Hsla,
    pub scrim: Hsla,
    pub scroll_thumb: Hsla,
    pub scroll_thumb_hover: Hsla,
    pub tip: Hsla,
    pub dark: bool,
}

impl Palette {
    pub fn current(cx: &App) -> Self {
        Self::of(cx.theme().mode == ThemeMode::Dark)
    }

    /// 按（亮暗 × 强调色）缓存：调色板纯由这两项派生，每帧重建 30 个
    /// Hsla 只是浪费。与 Argus `Palette::current` 的线程局部缓存同口径；
    /// 自选强调色切换时缓存键变化，下一帧即重建。
    pub fn of(dark: bool) -> Self {
        use std::cell::RefCell;
        thread_local! {
            static LIGHT: RefCell<Option<(u32, Palette)>> = const { RefCell::new(None) };
            static DARK: RefCell<Option<(u32, Palette)>> = const { RefCell::new(None) };
        }
        let key = ACCENT_OVERRIDE_BITS.load(std::sync::atomic::Ordering::Relaxed)
            ^ if follow_system_accent() {
                0x8000_0000
            } else {
                0
            }
            ^ if high_contrast() { 0x4000_0000 } else { 0 }
            ^ (PALETTE_PRESET_CODE.load(std::sync::atomic::Ordering::Relaxed) << 8);
        let cell = if dark { &DARK } else { &LIGHT };
        cell.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.as_ref().is_none_or(|(cached, _)| *cached != key) {
                *slot = Some((key, Palette::build(dark)));
            }
            slot.as_ref().expect("palette just built").1
        })
    }

    fn build(dark: bool) -> Self {
        if high_contrast() {
            return Self::high_contrast_palette(dark);
        }
        if let Some(preset) = palette_preset() {
            return Self::build_preset(preset);
        }
        let mut palette = Self::build_base(dark);
        // 用户自选强调色 > 自定义主题已写 override > 系统强调色 > Argus 默认蓝。
        let accent = accent_override().or_else(|| {
            if follow_system_accent() {
                system_accent().map(|(light, dark_theme)| if dark { dark_theme } else { light })
            } else {
                None
            }
        });
        if let Some(hex) = accent {
            palette.accent = rgb(hex).into();
            palette.on_accent = on_accent_for(hex);
        }
        palette
    }

    /// 5 套主题预设在 Apple-inspired 令牌上的落地（色值取自 NSH `themepresets.ts`）。
    fn build_preset(preset: &PalettePreset) -> Self {
        let mut palette = Self::build_base(preset.dark);
        let accent: Hsla = rgb(preset.accent).into();
        let ink: Hsla = rgb(preset.ink).into();
        palette.dark = preset.dark;
        palette.background = rgb(preset.background).into();
        palette.layer = rgba(preset.card.0, preset.card.1);
        palette.layer_strong = rgba(preset.high, 0.96);
        palette.flyout = rgb(preset.flyout).into();
        palette.ink = ink;
        palette.muted = rgb(preset.muted).into();
        palette.faint = mix(palette.muted, palette.background, 0.55);
        palette.stroke = rgba(preset.border.0, preset.border.1);
        palette.stroke_strong = rgba(preset.border.0, (preset.border.1 + 0.12).min(0.45));
        palette.control_edge = remainder(palette.stroke, palette.stroke_strong);
        palette.control = rgba(preset.input, 0.86);
        palette.control_hover = mix(palette.control, ink, 0.08);
        palette.control_checked = mix(palette.control, accent, 0.22);
        palette.hover = rgba(preset.hover_tint.0, preset.hover_tint.1);
        palette.hover_strong = rgba(preset.hover_tint.0, (preset.hover_tint.1 + 0.06).min(0.50));
        palette.press = rgba(preset.hover_tint.0, (preset.hover_tint.1 + 0.10).min(0.50));
        palette.accent = accent;
        palette.on_accent = on_accent_for(preset.accent);
        palette.selection = accent;
        palette.fav = accent;
        palette.scroll_thumb = rgba(preset.ink, if preset.dark { 0.20 } else { 0.22 });
        palette.scroll_thumb_hover = rgba(preset.ink, if preset.dark { 0.34 } else { 0.38 });
        palette.tip = rgba(preset.flyout, 0.96);
        palette
    }

    fn build_base(dark: bool) -> Self {
        if dark {
            Self {
                ink: rgb(0xf5f5f7).into(),
                muted: rgb(0xa1a1aa).into(),
                faint: rgb(0x6e6e78).into(),
                background: rgb(0x0f1013).into(),
                layer: rgba(0xffffff, 0.07),
                layer_strong: rgba(0xffffff, 0.10),
                flyout: blend(rgb(0x0f1013), rgb(0x25262c), 0.94),
                stroke: rgba(0xffffff, 0.08),
                stroke_strong: rgba(0xffffff, 0.14),
                control_edge: remainder(rgba(0xffffff, 0.08), rgba(0xffffff, 0.14)),
                control: rgba(0xffffff, 0.08),
                control_hover: rgba(0xffffff, 0.12),
                control_checked: rgba(0xffffff, 0.16),
                hover: rgba(0xffffff, 0.06),
                hover_strong: rgba(0xffffff, 0.10),
                press: rgba(0xffffff, 0.14),
                accent: rgb(0xf5f5f7).into(),
                on_accent: rgb(0x111114).into(),
                selection: rgb(0xf5f5f7).into(),
                danger: rgb(0xff6b3d).into(),
                on_danger: rgb(0x1a0a04).into(),
                ok: rgb(0x34c48f).into(),
                warn: rgb(0xff6b3d).into(),
                fav: rgb(0xf5f5f7).into(),
                scrim: rgba(0x000000, 0.50),
                scroll_thumb: rgba(0xffffff, 0.20),
                scroll_thumb_hover: rgba(0xffffff, 0.34),
                tip: rgba(0x2c2d34, 0.96),
                dark,
            }
        } else {
            Self {
                ink: rgb(0x111114).into(),
                muted: rgb(0x63636a).into(),
                faint: rgb(0x9c9ca3).into(),
                background: rgb(0xf3f4f6).into(),
                layer: rgba(0xffffff, 0.90),
                layer_strong: rgba(0xffffff, 0.96),
                flyout: blend(rgb(0xf3f4f6), rgb(0xffffff), 0.95),
                stroke: rgba(0x111114, 0.07),
                stroke_strong: rgba(0x111114, 0.14),
                control_edge: remainder(rgba(0x111114, 0.07), rgba(0x111114, 0.14)),
                control: rgba(0xffffff, 0.78),
                control_hover: rgba(0xffffff, 0.94),
                control_checked: rgb(0xffffff).into(),
                hover: rgba(0x111114, 0.04),
                hover_strong: rgba(0x111114, 0.07),
                press: rgba(0x111114, 0.09),
                accent: rgb(0x111114).into(),
                on_accent: rgb(0xffffff).into(),
                selection: rgb(0x111114).into(),
                danger: rgb(0xd9480f).into(),
                on_danger: rgb(0xffffff).into(),
                ok: rgb(0x1a9e6f).into(),
                warn: rgb(0xd9480f).into(),
                fav: rgb(0x111114).into(),
                scrim: rgba(0x000000, 0.32),
                scroll_thumb: rgba(0x111114, 0.22),
                scroll_thumb_hover: rgba(0x111114, 0.38),
                tip: rgba(0x111114, 0.94),
                dark,
            }
        }
    }

    /// 高对比度调色板（纯函数，便于单测对比度）。
    ///
    /// 只覆盖「文字/表面/描边/控件」等会直接承载可读性的令牌；语义色
    /// （accent/danger/ok/warn）保持原值，避免高对比模式下丢失危险/成功语义。
    pub fn high_contrast_palette(dark: bool) -> Self {
        let mut palette = Self::build_base(dark);
        palette.apply_high_contrast(dark);
        palette
    }

    fn apply_high_contrast(&mut self, dark: bool) {
        if dark {
            self.background = rgb(0x000000).into();
            self.flyout = rgb(0x000000).into();
            self.ink = rgb(0xffffff).into();
            self.muted = rgb(0xe8e8e8).into();
            self.faint = rgb(0xcfcfcf).into();
            self.layer = rgb(0x0a0a0a).into();
            self.layer_strong = rgb(0x141414).into();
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
            self.tip = rgb(0x000000).into();
        } else {
            self.background = rgb(0xffffff).into();
            self.flyout = rgb(0xffffff).into();
            self.ink = rgb(0x000000).into();
            self.muted = rgb(0x1a1a1a).into();
            self.faint = rgb(0x333333).into();
            self.layer = rgb(0xf5f5f5).into();
            self.layer_strong = rgb(0xececec).into();
            self.stroke = rgba(0x000000, 0.55);
            self.stroke_strong = rgba(0x000000, 0.85);
            self.control_edge = rgba(0x000000, 0.55);
            self.control = rgb(0xf2f2f2).into();
            self.control_hover = rgb(0xe6e6e6).into();
            self.control_checked = rgb(0xdcdcdc).into();
            self.hover = rgba(0x000000, 0.08);
            self.hover_strong = rgba(0x000000, 0.14);
            self.press = rgba(0x000000, 0.12);
            self.scrim = rgba(0x000000, 0.45);
            self.scroll_thumb = rgba(0x000000, 0.55);
            self.scroll_thumb_hover = rgba(0x000000, 0.75);
            self.tip = rgb(0xf2f2f2).into();
        }
    }

    /// 强调色底：与 Argus `table_active = primary.opacity(.15)` 同口径。
    pub fn accent_soft(&self) -> Hsla {
        self.accent.opacity(0.15)
    }

    /// 控件面上的强调选中底：`mix(control, accent, .15)`（分段控件选中档）。
    pub fn accent_on_control(&self) -> Hsla {
        mix(self.control, self.accent, 0.15)
    }

    /// 搜索命中块：强调色自身的不透明度（亮色更淡，暗色更亮）。
    pub fn highlight(&self) -> Hsla {
        self.accent
            .opacity(if self.dark { 0.40 } else { 77. / 255. })
    }

    /// 半透明 token 叠在窗口底 + 卡片层上的不透明等效色。
    ///
    /// 大块卡片/表格/详情必须用它：半透明层叠在 Mica 上会随壁纸漂移。
    pub fn on_card(&self, token: Hsla) -> Hsla {
        let card = self.background.blend(self.layer);
        let blended = card.blend(token);
        Hsla { a: 1., ..blended }
    }

    /// 卡片面（不透明等效色）：`background` 叠 `layer`。
    pub fn card(&self) -> Hsla {
        Hsla {
            a: 1.,
            ..self.background.blend(self.layer)
        }
    }

    /// 分节标题（组标题 / CAPTION）。
    pub fn eyebrow(&self) -> Hsla {
        self.faint
    }

    pub fn success(&self) -> Hsla {
        self.ok
    }

    /// 状态色：优先级六档（与 `features/todo/shared/constants.ts` 同源）。
    pub fn priority(&self, level: i32) -> Hsla {
        match level {
            1 => rgb(0x9c9ca3).into(),
            2 => rgb(0x63636a).into(),
            3 => self.ink,
            4 => rgb(0xd9480f).into(),
            5 => rgb(0x8f2e08).into(),
            _ => {
                if self.dark {
                    rgb(0x4a4a52).into()
                } else {
                    rgb(0xd1d5db).into()
                }
            }
        }
    }
}

/// `under` 上叠 `over` 得到 `over` 时，`over` 自身的等效 alpha。
pub fn remainder(under: Hsla, over: Hsla) -> Hsla {
    if under.a >= 1. {
        return over;
    }
    Hsla {
        a: (1. - (1. - over.a) / (1. - under.a)).clamp(0., 1.),
        ..over
    }
}

/// `from` 向 `to` 移动 `t`：预乘 sRGB（含 alpha）线性插值，与 Argus
/// `theme::mix` 同实现（CSS `color-mix` 语义）。HSL 分量插值会让半透明
/// 描边混出脏色，故不用。
pub fn mix(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let t = t.clamp(0., 1.);
    let alpha = a.a + (b.a - a.a) * t;
    if alpha <= 0. {
        return Hsla::transparent_black();
    }
    let channel = |x: f32, y: f32| (x * a.a + (y * b.a - x * a.a) * t) / alpha;
    Rgba {
        r: channel(a.r, b.r),
        g: channel(a.g, b.g),
        b: channel(a.b, b.b),
        a: alpha,
    }
    .into()
}

/// Argus 的 `brighter()`：HSL 亮度放大 8%，用于强调/危险按钮 hover。
pub fn brighter(color: Hsla) -> Hsla {
    Hsla {
        l: (color.l * 1.08).min(1.),
        ..color
    }
}

/// 文本行宽（Argus `theme::text_width` 同口径）：菜单/页签测量用，
/// 与渲染文本共用同一字体与 tabular 数字特性。
pub fn text_width(text: &str, size: Pixels, window: &Window, _cx: &App) -> Pixels {
    let mut font = fonts::ui_font();
    font.weight = body_weight();
    text_width_with(text, size, font, window)
}

/// 指定字体的文本行宽（提示浮层用独立字体族，测量必须与渲染同字体）。
pub fn text_width_with(text: &str, size: Pixels, font: Font, window: &Window) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font,
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .layout_line(text, size, &[run], None)
        .width
}

/// 字号缩放带来的行高增量（Argus `theme::text_growth`）：固定行高加此值，
/// 字体档位放大时容器随文字一起长高。
pub fn text_growth(size: f32, line_height: f32) -> Pixels {
    (font(size) - px(size)) * line_height
}

/// 不透明色 `base` 与 `over` 按 `t` 混合（用于 Mica 上的浮层等效色）。
pub fn blend(base: Rgba, over: Rgba, t: f32) -> Hsla {
    let mixed = mix(Hsla::from(base), Hsla::from(over), t);
    Hsla { a: 1., ..mixed }
}

fn rgba(hex: u32, alpha: f32) -> Hsla {
    Hsla::from(rgb(hex)).opacity(alpha)
}

/// WCAG 2.x 对比度（1–21）。用于高对比度调色板的单测断言。
pub fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let (l1, l2) = (hsl_luminance(a), hsl_luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn hsl_luminance(color: Hsla) -> f32 {
    let (r, g, b) = hsl_to_rgb(color);
    let linear = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// HSL → sRGB（GPUI 的 h 是 0..1 一周；与 CSS hsl() 同算法）。
fn hsl_to_rgb(color: Hsla) -> (f32, f32, f32) {
    if color.s <= 0. {
        return (color.l, color.l, color.l);
    }
    let q = if color.l < 0.5 {
        color.l * (1. + color.s)
    } else {
        color.l + color.s - color.l * color.s
    };
    let p = 2. * color.l - q;
    let hue = |t: f32| {
        let t = t.rem_euclid(1.);
        if t < 1. / 6. {
            p + (q - p) * 6. * t
        } else if t < 0.5 {
            q
        } else if t < 2. / 3. {
            p + (q - p) * (2. / 3. - t) * 6.
        } else {
            p
        }
    };
    (hue(color.h + 1. / 3.), hue(color.h), hue(color.h - 1. / 3.))
}

/// 详情面板宽度吸附：Argus 300–560，且不超过视口 45%；非有限值回落 348。
pub fn clamp_details_width(width: f32, viewport_width: f32) -> f32 {
    let cap = (viewport_width * DETAILS_WINDOW_SHARE).max(0.);
    if width.is_finite() {
        width
            .round()
            .clamp(DETAILS_MIN_WIDTH, DETAILS_MAX_WIDTH)
            .min(cap)
    } else {
        DETAILS_WIDTH.min(cap)
    }
}

/// 侧导航宽度吸附：非有限值回落 184，其余夹到 150–320 并取整。
pub fn clamp_nav_width(width: f32) -> f32 {
    if width.is_finite() {
        width.round().clamp(NAV_MIN_WIDTH, NAV_MAX_WIDTH)
    } else {
        NAV_WIDTH
    }
}

/// 把 Argus 令牌写进 GPUI Kit 的全局主题；窗口建立前 `window = None`。
pub fn apply(dark: bool, window: Option<&mut Window>, cx: &mut App) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        window,
        cx,
    );
    // 光标闪烁只在输入活跃时进行：3 秒无编辑即停。
    // 默认策略（500ms 无限闪）会让任何聚焦输入框的弹层持续请求重绘——
    // 实测新建抽屉打开后空转 ~1 核（50k 任务库下每帧仍要过一遍列表布局）。
    gpui_kit::base::Theme::global_mut(cx).cursor_blink =
        gpui_kit::base::input::CursorBlink::blinking(std::time::Duration::from_millis(500))
            .with_idle_timeout(std::time::Duration::from_secs(3));
    let p = Palette::of(dark);
    // Argus `style_library`：10px 透明槽 + 4px 拇指（hover/press 6px），
    // 始终显示、零进出门动画。不覆盖时库默认 16px 槽，观感明显更粗。
    // 滚动条归 gpui-base 的全局 Theme 所有；组件 Theme 的同名 `scrollbar`
    // 只是颜色 token，不能赋 ScrollbarTheme。
    {
        use gpui_kit::base::{ScrollbarMode, ScrollbarMotion, ScrollbarStyles, ScrollbarTheme};
        let clear = p.background.opacity(0.);
        gpui_kit::base::Theme::global_mut(cx).scrollbar = ScrollbarTheme::new()
            .with_mode(ScrollbarMode::Always)
            .with_motion(
                ScrollbarMotion::default()
                    .with_enter(std::time::Duration::ZERO)
                    .with_exit(std::time::Duration::ZERO)
                    .with_expand(std::time::Duration::ZERO),
            )
            .with_styles(
                ScrollbarStyles::default()
                    .track(|track| track.bg(clear).border_color(clear).width(px(10.)))
                    .track_hover(|track| track.bg(clear).border_color(clear).width(px(10.)))
                    .track_active(|track| track.bg(clear).border_color(clear).width(px(10.)))
                    .thumb(|thumb| {
                        thumb
                            .bg(p.scroll_thumb)
                            .width(px(4.))
                            .inset(px(3.))
                            .radius(px(2.))
                            .min_length(px(17.))
                    })
                    .thumb_hover(|thumb| {
                        thumb
                            .bg(p.scroll_thumb_hover)
                            .width(px(6.))
                            .inset(px(2.))
                            .radius(px(3.))
                            .min_length(px(17.))
                    })
                    .thumb_active(|thumb| {
                        thumb
                            .bg(p.scroll_thumb_hover)
                            .width(px(6.))
                            .inset(px(2.))
                            .radius(px(3.))
                            .min_length(px(17.))
                    }),
            );
    }
    let theme = Theme::global_mut(cx);
    theme.font_family = fonts::active_sans();
    let mut tokens = theme.semantic_tokens();
    tokens.colors.background = p.background;
    tokens.colors.foreground = p.ink;
    tokens.colors.surface = p.flyout;
    tokens.colors.surface_foreground = p.ink;
    tokens.colors.primary = p.accent;
    tokens.colors.primary_foreground = p.on_accent;
    tokens.colors.secondary = p.control;
    tokens.colors.secondary_foreground = p.ink;
    tokens.colors.muted = p.layer;
    // 输入框占位色：gpui-component 每次都把该 token 投影进 `InputEditorStyle`，
    // 逐 state 覆写会被下一次渲染冲掉；本壳未接 Argus 的「field 自绘 faint 占位」
    // 覆盖层（61 处调用点），因此统一取 faint 让库内占位直接落地。
    tokens.colors.muted_foreground = p.faint;
    tokens.colors.accent = p.hover;
    tokens.colors.accent_foreground = p.ink;
    tokens.colors.destructive = p.danger;
    tokens.colors.destructive_foreground = p.on_danger;
    tokens.colors.border = p.stroke;
    tokens.colors.input = p.control;
    tokens.colors.ring = p.accent;
    // 文本选择色不覆写：Argus 用 gpui-component 默认（#55a0fc / #1d4ed8）。
    tokens.typography.sans = fonts::active_sans();
    tokens.typography.mono = fonts::mono();
    let scale = font_scale();
    tokens.typography.xs.size = px(11. * scale);
    tokens.typography.xs.line_height = px(11. * scale * LINE_HEIGHT);
    tokens.typography.sm.size = px(FONT_XS * scale);
    tokens.typography.sm.line_height = px(FONT_XS * scale * LINE_HEIGHT);
    tokens.typography.md.size = px(FONT_BASE * scale);
    tokens.typography.md.line_height = px(FONT_BASE * scale * LINE_HEIGHT);
    tokens.typography.lg.size = px(15. * scale);
    tokens.typography.lg.line_height = px(15. * scale * LINE_HEIGHT);
    tokens.typography.xl.size = px(20. * scale);
    tokens.typography.mono_md.size = px(FONT_XS * scale);
    theme.apply_semantic_tokens(&tokens);

    theme.colors.group_box = p.layer;
    theme.colors.group_box_foreground = p.ink;
    theme.colors.list = p.layer.opacity(0.);
    theme.colors.list_hover = p.hover;
    theme.colors.list_active = p.accent_soft();
    theme.colors.list_active_border = p.accent.opacity(0.);
    theme.colors.list_head = p.layer.opacity(0.);
    theme.colors.list_highlight_foreground = p.highlight();
    theme.colors.table = p.layer.opacity(0.);
    theme.colors.table_head = p.layer.opacity(0.);
    theme.colors.table_head_foreground = p.muted;
    theme.colors.table_hover = p.hover;
    theme.colors.table_row_border = p.stroke.opacity(0.);
    theme.colors.table_active = p.accent_soft();
    theme.colors.table_active_border = p.accent.opacity(0.);
    theme.colors.title_bar = p.background.opacity(0.);
    theme.colors.title_bar_border = p.stroke.opacity(0.);
    theme.colors.status_bar = p.background.opacity(0.);
    theme.colors.status_bar_border = p.stroke.opacity(0.);
    theme.colors.tab_foreground = p.muted;
    theme.colors.tab_active_foreground = p.ink;
    theme.colors.tab_active = p.control_checked;
    theme.colors.tab_bar = p.control;
    theme.colors.tab_bar_segmented = p.background.blend(p.control);
    theme.colors.switch = p.faint;
    theme.colors.switch_thumb = p.background;
    theme.colors.danger = p.danger;
    theme.colors.danger_hover = p.danger;
    theme.colors.danger_active = p.danger.opacity(0.9);
    theme.colors.danger_foreground = p.on_danger;
    theme.colors.warning = p.warn;
    theme.colors.success = p.ok;
    theme.colors.overlay = p.tip.opacity(0.);
    theme.colors.button = p.control;
    theme.colors.button_foreground = p.ink;
    theme.colors.button_hover = p.control_hover;
    theme.colors.button_active = p.press;
    theme.colors.button_secondary = p.control;
    theme.colors.button_secondary_foreground = p.ink;
    theme.colors.button_secondary_hover = p.control_hover;
    theme.colors.button_secondary_active = p.press;
    theme.colors.button_primary = p.accent;
    theme.colors.button_primary_foreground = p.on_accent;
    theme.colors.button_primary_hover = mix(p.accent, p.on_accent, 0.08);
    theme.colors.button_primary_active = mix(p.accent, p.on_accent, 0.14);
    // Apple-inspired 图表：单色墨水梯度 + jade 正向点/ember 警示，不铺饱和蓝。
    if dark {
        theme.colors.chart_1 = rgb(0xf5f5f7).into();
        theme.colors.chart_2 = rgb(0xa1a1aa).into();
        theme.colors.chart_3 = rgb(0x6e6e78).into();
        theme.colors.chart_4 = rgb(0x34c48f).into();
        theme.colors.chart_5 = rgb(0xff6b3d).into();
    } else {
        theme.colors.chart_1 = rgb(0x111114).into();
        theme.colors.chart_2 = rgb(0x63636a).into();
        theme.colors.chart_3 = rgb(0x9c9ca3).into();
        theme.colors.chart_4 = rgb(0x1a9e6f).into();
        theme.colors.chart_5 = rgb(0xd9480f).into();
    }
    theme.colors.popover = p.flyout;
    theme.colors.popover_foreground = p.ink;
    theme.colors.primary_hover = mix(p.accent, p.on_accent, 0.08);
    theme.colors.primary_active = mix(p.accent, p.on_accent, 0.14);
    theme.colors.secondary = p.control;
    theme.colors.secondary_foreground = p.ink;
    theme.colors.secondary_hover = p.control_hover;
    theme.colors.secondary_active = p.press;
    theme.colors.scrollbar = p.background.opacity(0.);
    theme.colors.scrollbar_thumb = p.scroll_thumb;
    theme.colors.scrollbar_thumb_hover = p.scroll_thumb_hover;
    theme.colors.caret = p.accent;
    theme.font_size = px(FONT_BASE * font_scale());
    theme.mono_font_family = fonts::mono();
    theme.mono_font_size = px(12.);
    // 基础主题圆角取库默认 6（Argus 未覆写 `theme.radius`，仅把 radius_lg 提到 8）；
    // 显式要 4 的控件（Argus `.btn`/输入框/菜单行）由调用点传 `RADIUS`。
    theme.radius = px(RADIUS_MENU);
    theme.radius_lg = px(RADIUS_CARD);
    theme.motion.duration_fast = std::time::Duration::from_millis(MOTION_FAST);
    theme.motion.duration_normal = std::time::Duration::from_millis(MOTION_FAST);
    theme.motion.duration_slow = std::time::Duration::from_millis(MOTION_SLOW);
    theme.tokens = theme.colors.into();
    Theme::sync_base(cx);
}

/// 项目色：`#RRGGBB` → Hsla；非法值回落待办强调色。
///
/// 侧栏、列表行、回顾中心与详情面板共用同一入口，避免各处各写一份解析。
pub fn project_color(hex: &str) -> Hsla {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return Hsla::from(rgb(crate::state::TODO_ACCENT));
    }
    u32::from_str_radix(value, 16)
        .map(|value| Hsla::from(rgb(value)))
        .unwrap_or_else(|_| Hsla::from(rgb(crate::state::TODO_ACCENT)))
}
