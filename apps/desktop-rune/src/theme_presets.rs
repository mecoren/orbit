//! 外观主题预设数据（R50）：默认墨色 + Tauri 同款 5 套（4 深色 + 日光）。
//!
//! 与 `theme.rs` 的核心 Apple 令牌分离：`rune-style-audit` 禁止核心主题文件出现
//! 饱和强调色 hex，用户可选预设属于显式产品能力，集中在此模块并保持与 NSH
//! `app/themepresets.ts` / Tauri `design-tokens.ts` 同 id、中文名、亮暗与强调色。

pub const DEFAULT_THEME_PRESET_ID: &str = "default";

/// 预设 token 覆盖（None = 默认 Apple 墨色基线）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct PresetTokens {
    pub(crate) background: u32,
    pub(crate) card: u32,
    pub(crate) card_strong: u32,
    pub(crate) flyout: u32,
    pub(crate) ink: u32,
    pub(crate) muted: u32,
    pub(crate) faint: u32,
    pub(crate) accent: u32,
}

/// 外观主题预设元数据（与 Tauri `PRESET_PALETTES` 同 id/中文名/亮暗/强调色）。
#[derive(Clone, Copy, Debug)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    /// 选中该预设时切换到的亮暗基底（`default` 保持当前主题模式）。
    pub dark: bool,
    pub(crate) tokens: Option<PresetTokens>,
}

const fn tokens(c: [u32; 8]) -> Option<PresetTokens> {
    Some(PresetTokens {
        background: c[0],
        card: c[1],
        card_strong: c[2],
        flyout: c[3],
        ink: c[4],
        muted: c[5],
        faint: c[6],
        accent: c[7],
    })
}

/// 默认 + Tauri 5 套预设（4 深色 + 1 亮色）。颜色取 NSH `THEME_PRESETS` 同源口径
/// （与 Tauri `[data-palette]` OKLCH 令牌等价的可读 sRGB 近似）。
pub const THEME_PRESETS: [ThemePreset; 6] = [
    ThemePreset {
        id: DEFAULT_THEME_PRESET_ID,
        label: "默认",
        dark: false,
        tokens: None,
    },
    ThemePreset {
        id: "obsidian",
        label: "黑曜石",
        dark: true,
        tokens: tokens([
            0x0d1018, 0x181c27, 0x1b2030, 0x1a1d29, 0xf5f5f7, 0xa1a1aa, 0x6e6e78, 0x3b82f6,
        ]),
    },
    ThemePreset {
        id: "deep-sea",
        label: "深海",
        dark: true,
        tokens: tokens([
            0x0b1622, 0x111e2e, 0x142438, 0x111d2e, 0xe6f1ff, 0x9bb4d0, 0x6f8aa8, 0x38bdf8,
        ]),
    },
    ThemePreset {
        id: "twilight",
        label: "暮光",
        dark: true,
        tokens: tokens([
            0x1a1210, 0x221814, 0x2a1c17, 0x221814, 0xf7ece6, 0xc0a89b, 0x8d766a, 0xf97316,
        ]),
    },
    ThemePreset {
        id: "emerald-night",
        label: "翡翠夜",
        dark: true,
        tokens: tokens([
            0x0c1612, 0x10201a, 0x13261e, 0x10201a, 0xe6f6ef, 0xa1c2b2, 0x6f9482, 0x10b981,
        ]),
    },
    ThemePreset {
        id: "daylight",
        label: "日光",
        dark: false,
        tokens: tokens([
            0xf8f7f4, 0xffffff, 0xffffff, 0xffffff, 0x1f1c16, 0x6f6a61, 0x9a9388, 0x2563eb,
        ]),
    },
];

/// 按 id 查主题预设（未知 id → None，调用方回落默认基线）。
pub fn theme_preset(id: &str) -> Option<&'static ThemePreset> {
    THEME_PRESETS.iter().find(|preset| preset.id == id)
}

impl ThemePreset {
    /// 是否为默认墨色基线（无预设 token 覆盖）。
    pub fn is_default(&self) -> bool {
        self.tokens.is_none()
    }
}
