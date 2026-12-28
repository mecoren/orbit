//! 外观主题预设数据（R50 → GPUI 口径收口）：默认 + Tauri 同款 5 套（4 深色 + 日光）。
//!
//! GPUI 视觉真值（Arke：浅色飞书 / 深色 Linear）不再对用户暴露主题预设：预设 id、
//! 中文名与亮暗基底只保留做旧数据读取（`rune_settings.json` 的 `theme_preset` 兼容），
//! **不覆盖色板令牌**（`theme::Palette::with_preset` 为 no-op）。

pub const DEFAULT_THEME_PRESET_ID: &str = "default";

/// 外观主题预设元数据（与 NSH `themepresets.ts` / Tauri `PRESET_PALETTES` 同 id/中文名/亮暗）。
#[derive(Clone, Copy, Debug)]
pub struct ThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    /// 选中该预设时切换到的亮暗基底（`default` 保持当前主题模式）。
    pub dark: bool,
}

/// 默认 + 5 套 legacy 预设（4 深色 + 1 亮色）；只保留 id/标签/亮暗，不携带 token 覆盖。
pub const THEME_PRESETS: [ThemePreset; 6] = [
    ThemePreset {
        id: DEFAULT_THEME_PRESET_ID,
        label: "默认",
        dark: false,
    },
    ThemePreset {
        id: "obsidian",
        label: "黑曜石",
        dark: true,
    },
    ThemePreset {
        id: "deep-sea",
        label: "深海",
        dark: true,
    },
    ThemePreset {
        id: "twilight",
        label: "暮光",
        dark: true,
    },
    ThemePreset {
        id: "emerald-night",
        label: "翡翠夜",
        dark: true,
    },
    ThemePreset {
        id: "daylight",
        label: "日光",
        dark: false,
    },
];

/// 按 id 查主题预设（未知 id → None，调用方回落默认基线）。
pub fn theme_preset(id: &str) -> Option<&'static ThemePreset> {
    THEME_PRESETS.iter().find(|preset| preset.id == id)
}

impl ThemePreset {
    /// 是否为默认基线（`default` 预设）。
    pub fn is_default(&self) -> bool {
        self.id == DEFAULT_THEME_PRESET_ID
    }
}
