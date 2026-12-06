//! GPUI 版外观偏好：替代 React 壳层的 localStorage 外观键。
//!
//! 路径与 Tauri 的数据目录同源：`%APPDATA%/cn.wait.orbit/gpui/settings.json`
//! （`resolve_app_data_dir` 的 identifier 目录）。Tauri 版继续用自己的
//! localStorage，两壳并存期互不干扰（差异 D2）。
//!
//! 视觉基线切换到 Argus 后不再有「色板」概念（亮/暗 + 强调色固定），
//! 只保留亮暗模式与字体档位；旧版 `palette` 字段读取时自动忽略。

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 外观与行为偏好的持久化结构（后续批次按需扩展字段，serde 默认值兜底）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `theme_mode`：system / dark / light。
    pub theme_mode: String,
    pub font_family: Option<String>,
    /// 0..=4，与 React 的 font_size_level 档位一致。
    pub font_size_level: u32,
    /// 0..=4，与 React 的 font_weight_level 档位一致。
    pub font_weight_level: u32,
    /// `todo_view_mode`：list / kanban / calendar / table / matrix（默认 list）。
    pub view_mode: String,
    /// `todo_sort_key`：manual / due / start / priority / title / created。
    pub sort_key: String,
    /// `todo_sort_dir`：asc / desc；None = 沿用该排序键的默认方向。
    pub sort_dir: Option<String>,
    /// `todo_hide_done`：未存过时默认开启（React `loadHideDone` 口径）。
    pub hide_done: bool,
    /// `orbit.sidebar.manualCollapsed`：None = 跟随窗口宽度自动折叠。
    pub sidebar_collapsed: Option<bool>,
    /// `todo_kanban_group`：project / status / priority / label / due。
    pub kanban_group: String,
    /// 详情描述悬浮预览（本机视图态，不随云同步；默认开启）。
    pub desc_preview_enabled: bool,
    /// 悬浮触发延迟（毫秒；默认 800，与 Tauri `desc-preview-pref.ts` 同口径）。
    pub desc_preview_delay_ms: u32,
    /// 新建提醒「持续提醒」的默认间隔（毫秒；默认 5 分钟）。
    pub constant_interval_ms: i64,
    /// 本机设备标识（对齐 React 的 `orbit_device_id`；云端清单/备份命名使用）。
    /// None = 首次启动时生成并落盘。
    pub device_id: Option<String>,
    /// 详情面板宽度（Argus 可拖 248–520；默认 348）。
    pub details_width: f32,
    /// 日历日期口径：`due`（默认）/ `start`（对齐 Tauri `todo_calendar_date_field`）。
    pub calendar_date_field: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: "system".into(),
            font_family: None,
            font_size_level: 1,
            font_weight_level: 1,
            view_mode: "list".into(),
            sort_key: "manual".into(),
            sort_dir: None,
            hide_done: true,
            sidebar_collapsed: None,
            kanban_group: "project".into(),
            desc_preview_enabled: true,
            desc_preview_delay_ms: 800,
            constant_interval_ms: 5 * 60_000,
            device_id: None,
            details_width: crate::theme::DETAILS_WIDTH,
            calendar_date_field: "due".into(),
        }
    }
}

impl Settings {
    /// 用户明确指定的暗色；`system` 返回 None 交给窗口外观判定。
    pub fn dark_mode(&self) -> Option<bool> {
        match self.theme_mode.as_str() {
            "dark" => Some(true),
            "light" => Some(false),
            _ => None,
        }
    }

    /// 字号档位 0..=4 → 缩放（与 React `font_size_level` 同档：12/13/14/15/16）。
    pub fn font_scale(&self) -> f32 {
        match self.font_size_level {
            0 => 12. / 13.,
            1 => 1.,
            2 => 14. / 13.,
            3 => 15. / 13.,
            _ => 16. / 13.,
        }
    }
}

/// `<app_data_dir>/gpui/settings.json`（与 window_state 同目录；debug 走
/// `cn.wait.orbit.dev`，支持 `data_dir_override.json` 覆盖）。
pub fn settings_path() -> Option<PathBuf> {
    Some(
        crate::service::resolve_data_dir()
            .join("gpui")
            .join("settings.json"),
    )
}

/// 启动亮暗：`ORBIT_THEME=dark|light` 优先（截图/验收用），否则读设置。
/// `system` 由调用方再用 `window.appearance()` 兜底。
pub fn initial_dark() -> Option<bool> {
    match std::env::var("ORBIT_THEME").as_deref() {
        Ok("dark") => return Some(true),
        Ok("light") => return Some(false),
        _ => {}
    }
    load().dark_mode()
}

pub fn load() -> Settings {
    let Some(path) = settings_path() else {
        return Settings::default();
    };
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|err| {
            log::warn!("读取 {} 失败，使用默认外观：{err}", path.display());
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

/// 原子写：先写临时文件再 rename，避免半截 JSON 破坏下次启动。
pub fn save(settings: &Settings) -> std::io::Result<()> {
    let Some(path) = settings_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let raw = serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?;
    fs::write(&tmp, raw)?;
    fs::rename(&tmp, &path)
}

/// 只改亮暗模式并落盘；写失败只记日志（外观不阻断使用）。
pub fn save_theme_mode(mode: &str) {
    let mut settings = load();
    settings.theme_mode = mode.to_string();
    if let Err(err) = save(&settings) {
        log::warn!("保存外观偏好失败：{err}");
    }
}

/// 读取或生成进程级设备标识（32 位十六进制）。
///
/// 对齐 React 壳 `orbit_device_id` 的职责：generic_repo 的写事件来源、
/// 云同步 manifest 与备份命名都依赖它；未初始化会让云端写入被 core 拒绝。
pub fn ensure_device_id() -> String {
    let mut settings = load();
    if let Some(id) = settings
        .device_id
        .clone()
        .filter(|id| !id.trim().is_empty())
    {
        return id;
    }
    let id: String = orbit_core::crypto::random_bytes(16)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    settings.device_id = Some(id.clone());
    if let Err(err) = save(&settings) {
        log::warn!("保存设备标识失败：{err}");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_map_to_system() {
        let settings = Settings::default();
        assert_eq!(settings.dark_mode(), None);
        assert_eq!(settings.font_size_level, 1);
        assert_eq!(settings.font_scale(), 1.);
    }

    #[test]
    fn theme_mode_keys() {
        let mut settings = Settings::default();
        settings.theme_mode = "dark".into();
        assert_eq!(settings.dark_mode(), Some(true));
        settings.theme_mode = "light".into();
        assert_eq!(settings.dark_mode(), Some(false));
        settings.theme_mode = "nope".into();
        assert_eq!(settings.dark_mode(), None);
    }

    #[test]
    fn json_roundtrip_keeps_optional_fields() {
        let settings = Settings::default();
        let raw = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.font_family, None);
        assert_eq!(parsed.theme_mode, "system");
    }

    #[test]
    fn legacy_palette_field_is_ignored() {
        let raw = r#"{"palette":"obsidian","theme_mode":"light"}"#;
        let parsed: Settings = serde_json::from_str(raw).unwrap();
        assert_eq!(parsed.dark_mode(), Some(false));
    }
}
