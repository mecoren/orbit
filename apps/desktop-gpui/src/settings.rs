//! GPUI 版外观偏好：替代 React 壳层的 localStorage 外观键。
//!
//! 路径与 Tauri 的数据目录同源：`%APPDATA%/cn.wait.orbit/gpui/settings.json`
//! （`resolve_app_data_dir` 的 identifier 目录）。Tauri 版继续用自己的
//! localStorage，两壳并存期互不干扰（差异 D2）。
//!
//! 视觉基线切换到 Argus 后不再有「色板」概念；保留亮暗模式、字体档位与
//! 用户自选强调色（`accent_color`，None = 跟随 Argus 默认蓝）。旧版
//! `palette` 字段读取时自动忽略。
//!
//! 写盘：高频开关走 [`save_debounced`]（300ms 合并，后台线程只保留最新快照），
//! 退出前 [`flush_pending`] 保证最后一次修改不丢；一次性写入（主题模式、
//! 设备标识、详情宽度）仍可用 [`save`]。

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use orbit_core::api::ui_preferences_api;
use serde::{Deserialize, Serialize};

/// 外观与行为偏好的持久化结构（后续批次按需扩展字段，serde 默认值兜底）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `theme_mode`：system / dark / light（浅色飞书色板，深色 Linear 色板）。
    pub theme_mode: String,
    /// 主题预设：`system`（默认 Apple 基底）/ obsidian / deep-sea / twilight /
    /// emerald-night / daylight；`custom` 仅作共享值写出口径（由 accent/custom 主题派生）。
    pub color_palette: String,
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
    /// 列表分段/逾期条折叠键（本机视图态，对齐 Tauri `todo_section_collapsed`）。
    pub collapsed_sections: Vec<String>,
    /// 项目树折叠的项目本地 id（本机视图态）。
    pub collapsed_projects: Vec<i64>,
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
    /// 详情面板宽度（0 = 未自定义，按窗口内容宽 22% clamp 280–380 自动计算；可拖 280–640）。
    pub details_width: f32,
    /// 日历日期口径：`due`（默认）/ `start`（对齐 Tauri `todo_calendar_date_field`）。
    pub calendar_date_field: String,
    /// 自选强调色（`#RRGGBB`；None = 跟随亮暗主题的 Argus 默认蓝）。
    pub accent_color: Option<String>,
    /// 跟随 Windows 系统强调色（默认开启；自选强调色/自定义主题优先）。
    pub follow_system_accent: bool,
    /// 窗口置顶（Argus `caption::KEEP_ON_TOP` = `alwaysOnTop`；启动时恢复）。
    pub always_on_top: bool,
    /// 退出前自动同步一次（需已配置云同步；默认开启）。
    pub sync_on_exit: bool,
    /// 每日容量预算（分钟；None = 未设，只报今日已排量）。
    pub capacity_minutes: Option<i64>,
    /// 首次「关闭到托盘」系统提示是否已展示。
    pub tray_hint_shown: bool,
    /// 自定义主题（名称 + 强调色 + 明暗基底；F22，与 Tauri `CustomTheme` 同构）。
    pub custom_themes: Vec<CustomTheme>,
    /// 当前激活的自定义主题 id（None = 未选；手动改主题/强调色会清空）。
    pub current_custom_theme_id: Option<String>,
    /// 侧栏展开宽度（150–320；None = 默认 184；A8）。
    pub sidebar_width: Option<f32>,
    /// 「未分组」虚拟项在项目序列中的前驱项目 id（None = 最前；
    /// 对齐 Tauri `todo_sidebar_ungrouped_after`）。
    pub ungrouped_after: Option<i64>,
    /// 表格列宽（项目/标签/开始/截止/时长；None = 默认常量；A3）。
    pub table_column_widths: Option<Vec<f32>>,
    /// 表格列顺序（列 key 数组；缺省 = 项目/标签/开始/截止/时长）。
    pub table_column_order: Option<Vec<String>>,
    /// 表格隐藏列（列 key 数组；标题/操作列不可隐藏）。
    pub table_hidden_columns: Option<Vec<String>>,
    /// 减弱动态效果：None = 跟随系统（默认）；Some(true/false) = 应用内显式覆盖
    /// （本机设置，不进共享 20 键；对齐 R64 动效可访问性）。
    pub reduce_motion: Option<bool>,
    /// 界面密度（本机设置，不进共享 20 键；默认标准 = 既有几何常量）。
    pub density: crate::theme::Density,
    /// 命令面板跨会话最近命令 id（本机设置，最多 5 条；载入/执行时清洗）。
    pub recent_commands: Vec<String>,
    /// 全局搜索跨会话最近搜索词（本机设置，最多 8 条；载入/写入时清洗）。
    pub recent_searches: Vec<String>,
    /// 退出前侧栏选中的位置（`Selection::key`；空串 = 未记录，启动默认「全部任务」）。
    pub last_selection: String,
}

/// 自定义主题：单强调色 + 明暗基底（对齐 Tauri `color-theme.ts::CustomTheme`）。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`
    pub accent: String,
    /// `dark` / `light`
    pub mode: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme_mode: "system".into(),
            color_palette: "system".into(),
            font_family: None,
            font_size_level: 1,
            font_weight_level: 1,
            view_mode: "list".into(),
            sort_key: "manual".into(),
            sort_dir: None,
            hide_done: true,
            sidebar_collapsed: None,
            collapsed_sections: Vec::new(),
            collapsed_projects: Vec::new(),
            kanban_group: "project".into(),
            desc_preview_enabled: true,
            desc_preview_delay_ms: 800,
            constant_interval_ms: 5 * 60_000,
            device_id: None,
            details_width: 0.,
            calendar_date_field: "due".into(),
            accent_color: None,
            follow_system_accent: true,
            always_on_top: false,
            sync_on_exit: true,
            capacity_minutes: None,
            tray_hint_shown: false,
            custom_themes: Vec::new(),
            current_custom_theme_id: None,
            sidebar_width: None,
            ungrouped_after: None,
            table_column_widths: None,
            table_column_order: None,
            table_hidden_columns: None,
            reduce_motion: None,
            density: crate::theme::Density::Standard,
            recent_commands: Vec::new(),
            recent_searches: Vec::new(),
            last_selection: String::new(),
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
        Self::font_scale_for_level(self.font_size_level)
    }

    /// 字号档位缩放纯函数（验收钩子 `ORBIT_START_FONT_SIZE` 与默认路径共用）。
    pub fn font_scale_for_level(level: u32) -> f32 {
        match level {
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
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    Some(
        PATH.get_or_init(|| {
            crate::service::resolve_data_dir()
                .join("gpui")
                .join("settings.json")
        })
        .clone(),
    )
}

/// 双壳共享偏好键（与 Tauri `UI_PREFERENCE_KEYS` 一一对应）。
///
/// 键名统一取 Tauri localStorage 口径；GPUI 只映射自己认识的子集，其余键
/// 由 core 的合并写入保留（另一壳的视图态）。
pub const SHARED_KEYS: [&str; 20] = [
    "theme_mode",
    "color_palette",
    "custom_palette_accent",
    "font_family",
    "font_size_level",
    "font_weight_level",
    "todo_view_mode",
    "todo_sort_key",
    "todo_sort_dir",
    "todo_hide_done",
    "todo_calendar_date_field",
    "todo_capacity_budget_minutes",
    "todo_constant_interval_default",
    "todo_sidebar_ungrouped_after",
    "todo_planned_collapsed",
    "todo_section_collapsed",
    "desc_preview_enabled",
    "desc_preview_delay",
    "color_theme_custom_themes",
    "color_theme_current_custom_id",
];

/// 应用数据目录（settings.json 的上两级：`<data>/gpui/settings.json`）。
fn shared_data_dir() -> Option<PathBuf> {
    settings_path()?
        .parent()?
        .parent()
        .map(std::path::Path::to_path_buf)
}

fn parse_bool_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_u32_clamped(value: &str, max: u32) -> Option<u32> {
    value.trim().parse::<u32>().ok().map(|v| v.min(max))
}

fn parse_i64_nonempty(value: &str) -> Option<i64> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<i64>().ok()
}

/// GPUI Settings → 共享文件更新集（`None` 表示删除；本函数按「只覆盖、不删
/// 未知/空值」策略：可空字段为空时**跳过**，避免首次迁移清掉 Tauri 已有值）。
pub fn shared_values(settings: &Settings) -> BTreeMap<String, Option<String>> {
    let mut values = BTreeMap::new();
    values.insert("theme_mode".into(), Some(settings.theme_mode.clone()));
    values.insert(
        "font_size_level".into(),
        Some(settings.font_size_level.to_string()),
    );
    values.insert(
        "font_weight_level".into(),
        Some(settings.font_weight_level.to_string()),
    );
    values.insert("todo_view_mode".into(), Some(settings.view_mode.clone()));
    values.insert("todo_sort_key".into(), Some(settings.sort_key.clone()));
    values.insert(
        "todo_hide_done".into(),
        Some(if settings.hide_done { "1" } else { "0" }.into()),
    );
    values.insert(
        "todo_calendar_date_field".into(),
        Some(settings.calendar_date_field.clone()),
    );
    values.insert(
        "todo_constant_interval_default".into(),
        Some(settings.constant_interval_ms.to_string()),
    );
    values.insert(
        "desc_preview_enabled".into(),
        Some(
            if settings.desc_preview_enabled {
                "1"
            } else {
                "0"
            }
            .into(),
        ),
    );
    values.insert(
        "desc_preview_delay".into(),
        Some(settings.desc_preview_delay_ms.to_string()),
    );
    // 折叠键与 Tauri 同口径：section 逗号串（overdue…），planned 用 bucket 名
    // （earlier/today/tomorrow/later）；同时兼容读取旧版 JSON 数组与 Rune 的逗号串。
    let section_collapsed = settings
        .collapsed_sections
        .iter()
        .filter(|key| !key.starts_with("planned-"))
        .cloned()
        .collect::<Vec<_>>()
        .join(",");
    values.insert("todo_section_collapsed".into(), Some(section_collapsed));
    let planned_collapsed = settings
        .collapsed_sections
        .iter()
        .filter_map(|key| match key.as_str() {
            "planned-0" | "earlier" | "planned-先前" => Some("earlier"),
            "planned-1" | "today" | "planned-今天" => Some("today"),
            "planned-2" | "tomorrow" | "planned-明天" => Some("tomorrow"),
            "planned-3" | "later" | "planned-稍后" => Some("later"),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(",");
    values.insert("todo_planned_collapsed".into(), Some(planned_collapsed));
    if let Some(font) = &settings.font_family {
        values.insert("font_family".into(), Some(font.clone()));
    }
    if let Some(dir) = &settings.sort_dir {
        values.insert("todo_sort_dir".into(), Some(dir.clone()));
    }
    if let Some(capacity) = settings.capacity_minutes {
        values.insert(
            "todo_capacity_budget_minutes".into(),
            Some(capacity.to_string()),
        );
    }
    if let Some(after) = settings.ungrouped_after {
        values.insert(
            "todo_sidebar_ungrouped_after".into(),
            Some(after.to_string()),
        );
    }
    // 主题：显式保留 GPUI 选择的 5 套预设（与 NSH/Tauri 同 id）；当前激活
    // 自定义主题或自选强调色时写 color_palette=custom（Tauri 按主题 id 还原 accent）；
    // 其余（默认 Apple 基底 / 跟随系统）写 system，不再把预设静默折叠成亮暗默认。
    let active_theme = settings
        .current_custom_theme_id
        .as_ref()
        .and_then(|id| settings.custom_themes.iter().find(|theme| &theme.id == id));
    let (palette, accent) = if active_theme.is_some() || settings.accent_color.is_some() {
        (
            "custom",
            settings
                .accent_color
                .clone()
                .or_else(|| active_theme.map(|theme| theme.accent.clone())),
        )
    } else if crate::theme::preset_info(&settings.color_palette).is_some() {
        (settings.color_palette.as_str(), None)
    } else {
        ("system", None)
    };
    values.insert("color_palette".into(), Some(palette.into()));
    if let Some(accent) = accent {
        values.insert("custom_palette_accent".into(), Some(accent));
    }
    // 主题列表只在非空时导出：GPUI 首次迁移空列表不能清掉 Tauri 已有主题；
    // 代价是「在 GPUI 删光主题」不会同步到 Tauri（已登记）。
    if !settings.custom_themes.is_empty()
        && let Ok(json) = serde_json::to_string(&settings.custom_themes)
    {
        values.insert("color_theme_custom_themes".into(), Some(json));
    }
    if let Some(id) = &settings.current_custom_theme_id {
        values.insert("color_theme_current_custom_id".into(), Some(id.clone()));
    }
    values
}

/// 共享文件值 → GPUI Settings（只读认识的键；缺键保留本地值）。
pub fn apply_shared_values(settings: &mut Settings, values: &BTreeMap<String, String>) {
    if let Some(value) = values.get("theme_mode")
        && matches!(value.as_str(), "system" | "light" | "dark")
    {
        settings.theme_mode = value.clone();
    }
    if let Some(value) = values.get("font_family") {
        settings.font_family = (!value.trim().is_empty()).then(|| value.clone());
    }
    if let Some(level) = values
        .get("font_size_level")
        .and_then(|value| parse_u32_clamped(value, 4))
    {
        settings.font_size_level = level;
    }
    if let Some(level) = values
        .get("font_weight_level")
        .and_then(|value| parse_u32_clamped(value, 4))
    {
        settings.font_weight_level = level;
    }
    if let Some(value) = values.get("todo_view_mode")
        && matches!(
            value.as_str(),
            "list" | "kanban" | "calendar" | "table" | "matrix"
        )
    {
        settings.view_mode = value.clone();
    }
    if let Some(value) = values.get("todo_sort_key")
        && matches!(
            value.as_str(),
            "manual" | "due" | "start" | "priority" | "title" | "created"
        )
    {
        settings.sort_key = value.clone();
    }
    if let Some(value) = values.get("todo_sort_dir") {
        settings.sort_dir = match value.as_str() {
            "asc" | "desc" => Some(value.clone()),
            _ => None,
        };
    }
    if let Some(value) = values
        .get("todo_hide_done")
        .and_then(|value| parse_bool_flag(value))
    {
        settings.hide_done = value;
    }
    if let Some(value) = values.get("todo_calendar_date_field")
        && matches!(value.as_str(), "due" | "start")
    {
        settings.calendar_date_field = value.clone();
    }
    if let Some(capacity) = values
        .get("todo_capacity_budget_minutes")
        .and_then(|value| parse_i64_nonempty(value))
    {
        settings.capacity_minutes = (capacity > 0).then_some(capacity);
    }
    if let Some(interval) = values
        .get("todo_constant_interval_default")
        .and_then(|value| parse_i64_nonempty(value))
        && interval > 0
    {
        settings.constant_interval_ms = interval;
    }
    if let Some(after) = values
        .get("todo_sidebar_ungrouped_after")
        .and_then(|value| parse_i64_nonempty(value))
    {
        settings.ungrouped_after = Some(after);
    }
    if let Some(value) = values
        .get("desc_preview_enabled")
        .and_then(|value| parse_bool_flag(value))
    {
        settings.desc_preview_enabled = value;
    }
    if let Some(delay) = values
        .get("desc_preview_delay")
        .and_then(|value| parse_u32_clamped(value, 10_000))
    {
        settings.desc_preview_delay_ms = delay;
    }
    if let Some(raw) = values.get("color_theme_custom_themes")
        && let Ok(themes) = serde_json::from_str::<Vec<CustomTheme>>(raw)
    {
        settings.custom_themes = themes;
    }
    if let Some(id) = values.get("color_theme_current_custom_id") {
        settings.current_custom_theme_id = (!id.trim().is_empty()).then(|| id.clone());
    }
    if let Some(palette) = values.get("color_palette") {
        match palette.as_str() {
            "custom" => {
                settings.color_palette = "custom".into();
                settings.follow_system_accent = false;
                if let Some(accent) = values.get("custom_palette_accent") {
                    settings.accent_color = (!accent.trim().is_empty()).then(|| accent.clone());
                }
            }
            "system" => {
                settings.color_palette = "system".into();
                settings.follow_system_accent = true;
                settings.accent_color = None;
            }
            id if crate::theme::preset_info(id).is_some() => {
                let preset = crate::theme::preset_info(id).expect("preset_info checked");
                settings.color_palette = id.to_string();
                settings.follow_system_accent = false;
                settings.accent_color = None;
                settings.current_custom_theme_id = None;
                settings.theme_mode = if preset.dark { "dark" } else { "light" }.into();
            }
            _ => {}
        }
    }
    if let Some(raw) = values.get("todo_section_collapsed") {
        settings
            .collapsed_sections
            .retain(|section| section.starts_with("planned-"));
        for section in parse_shared_list(raw) {
            if !settings.collapsed_sections.contains(&section) {
                settings.collapsed_sections.push(section);
            }
        }
    }
    if let Some(raw) = values.get("todo_planned_collapsed") {
        settings
            .collapsed_sections
            .retain(|section| !section.starts_with("planned-"));
        for token in parse_shared_list(raw) {
            let section = match token.as_str() {
                "earlier" | "planned-0" | "planned-先前" => "planned-0",
                "today" | "planned-1" | "planned-今天" => "planned-1",
                "tomorrow" | "planned-2" | "planned-明天" => "planned-2",
                "later" | "planned-3" | "planned-稍后" => "planned-3",
                _ => continue,
            };
            if !settings.collapsed_sections.iter().any(|key| key == section) {
                settings.collapsed_sections.push(section.to_string());
            }
        }
    }
}

/// 共享列表值兼容 Tauri/Rune 逗号分隔与 GPUI 旧版 JSON 数组两种形态。
fn parse_shared_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') {
        return serde_json::from_str::<Vec<String>>(trimmed).unwrap_or_default();
    }
    trimmed
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn file_mtime_ms(path: &std::path::Path) -> i64 {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// 把 GPUI 设置合并写入共享文件（失败只记日志；不阻断 UI）。
fn export_shared(settings: &Settings) {
    let Some(dir) = shared_data_dir() else {
        return;
    };
    if let Err(error) = ui_preferences_api::merge(&dir, &shared_values(settings), now_ms()) {
        log::warn!("写入共享 UI 偏好失败：{error}");
    }
}

/// 本地共享键集合是否已与共享文件一致（一致则跳过启动期无谓的读改写+rename）。
fn shared_values_match(
    settings: &Settings,
    existing: &std::collections::BTreeMap<String, String>,
) -> bool {
    shared_values(settings)
        .iter()
        .all(|(key, value)| match value {
            Some(value) => existing.get(key) == Some(value),
            None => !existing.contains_key(key),
        })
}

/// 启动时与共享文件对账：
/// - settings.json 不存在或比共享文件旧 → 导入共享值（写回本地）；
/// - 本地更新/共享缺失 → 导出本地值（首次迁移，合并保留 Tauri 已有键）。
/// - 本地与共享值已一致 → 不重复写盘（每帧启动省一次同步读+写+rename）。
fn apply_shared_on_load(settings: &mut Settings) {
    let Some(dir) = shared_data_dir() else {
        return;
    };
    match ui_preferences_api::read(&dir) {
        Ok(Some(preferences)) => {
            let local_ms = settings_path()
                .map(|path| file_mtime_ms(&path))
                .unwrap_or(0);
            if preferences.updated_at > local_ms {
                apply_shared_values(settings, &preferences.values);
                if let Err(error) = write_local(settings) {
                    log::warn!("共享偏好导入后写回本地失败：{error}");
                }
            } else if !shared_values_match(settings, &preferences.values) {
                export_shared(settings);
            }
        }
        Ok(None) => export_shared(settings),
        Err(error) => log::warn!("读取共享 UI 偏好失败：{error}"),
    }
}

/// 启动亮暗：`ORBIT_THEME=dark|light` 优先（截图/验收用），否则用已载入设置。
/// `system` 由调用方再用 `window.appearance()` 兜底。
pub fn initial_dark_for(settings: &Settings) -> Option<bool> {
    match std::env::var("ORBIT_THEME").as_deref() {
        Ok("dark") => Some(true),
        Ok("light") => Some(false),
        _ => settings.dark_mode(),
    }
}

/// 进程内已生效快照：去抖写盘期间 `load()` 必须返回最新值（否则设置页
/// 改完立刻读会拿到旧文件）。单槽有界，随进程存活。
// bounded-by-lifecycle: 单槽只存当前生效的一份 Settings，进程退出即释放。
static CURRENT: OnceLock<Mutex<Option<Settings>>> = OnceLock::new();

fn current_slot() -> &'static Mutex<Option<Settings>> {
    CURRENT.get_or_init(|| Mutex::new(None))
}

fn cache_current(settings: &Settings) {
    if let Ok(mut guard) = current_slot().lock() {
        *guard = Some(settings.clone());
    }
}

pub fn load() -> Settings {
    if let Some(settings) = current_slot().lock().ok().and_then(|guard| guard.clone()) {
        return settings;
    }
    let mut parsed = {
        let Some(path) = settings_path() else {
            return Settings::default();
        };
        match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|err| {
                log::warn!("读取 {} 失败，使用默认外观：{err}", path.display());
                // 单文件 JSON 损坏时不能连设备标识一起重置：device_id 是云同步的
                // 来源身份（core 写路径/清单/备份命名都依赖它），重新生成等于换设备。
                // 与 Tauri 分键存储同语义：能从坏档里抢救的就抢救。
                let device_id = salvage_device_id(&raw);
                // 留档供排障，避免下一次 save 把现场覆盖掉。
                let _ = fs::rename(&path, path.with_extension("json.corrupt"));
                Settings {
                    device_id,
                    ..Settings::default()
                }
            }),
            Err(_) => Settings::default(),
        }
    };
    apply_shared_on_load(&mut parsed);
    cache_current(&parsed);
    parsed
}

/// 从损坏的设置 JSON 里抢救 `device_id`（纯字符串扫描，不依赖 serde）。
///
/// 设置文件是 pretty JSON，字段名与值的引号转义可预期；只接受非空、长度合理的
/// 值，扫不到就返回 None（首次启动语义）。
pub fn salvage_device_id(raw: &str) -> Option<String> {
    const KEY: &str = "\"device_id\"";
    let after_key = &raw[raw.find(KEY)? + KEY.len()..];
    let after_colon = &after_key[after_key.find(':')? + 1..];
    let after_quote = &after_colon[after_colon.find('"')? + 1..];
    let value = &after_quote[..after_quote.find('"')?];
    (value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| value.to_string())
}

/// 原子写：先写临时文件再 rename，避免半截 JSON 破坏下次启动。
pub fn save(settings: &Settings) -> std::io::Result<()> {
    cache_current(settings);
    write_local(settings)?;
    export_shared(settings);
    Ok(())
}

/// 只写本地 settings.json（导入共享值后回写用，不再反向导出）。
fn write_local(settings: &Settings) -> std::io::Result<()> {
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

/// 待写快照：只保留最后一次 `Settings`（单槽，天然有界——设置对象整体替换）。
// bounded-by-data: 单槽只存最新一份 Settings，写入线程取走即空。
static PENDING: OnceLock<Mutex<Option<Settings>>> = OnceLock::new();
/// 后台写盘线程是否在跑（单飞：多次调用只会合并到同一个线程）。
static WRITER_ACTIVE: AtomicBool = AtomicBool::new(false);

/// 去抖写盘：300ms 窗口内只落最后一次快照（设置页高频开关/滑杆用）。
///
/// 失败只记日志：设置写失败不阻断交互；下次修改会再次尝试。
pub fn save_debounced(settings: &Settings) {
    cache_current(settings);
    let slot = PENDING.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(settings.clone());
    }
    if WRITER_ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let next = PENDING
                .get()
                .and_then(|slot| slot.lock().ok().and_then(|mut guard| guard.take()));
            if let Some(settings) = next {
                if let Err(error) = save(&settings) {
                    log::warn!("保存外观偏好失败：{error}");
                }
                continue;
            }
            // 取空后再确认一次：避免「刚取空、新值写入、线程退出」丢最后一笔。
            // 先释放 active 再查 pending：新写入若在查之前到达会自己起线程，
            // 若在查之后到达也会看到 active=false 并起线程。
            WRITER_ACTIVE.store(false, Ordering::SeqCst);
            let has_pending = PENDING
                .get()
                .and_then(|slot| slot.lock().ok().map(|guard| guard.is_some()))
                .unwrap_or(false);
            if has_pending && !WRITER_ACTIVE.swap(true, Ordering::SeqCst) {
                continue;
            }
            break;
        }
    });
}

/// 立即落盘待写快照（退出前调用；无待写时是空操作）。
pub fn flush_pending() {
    let Some(settings) = PENDING
        .get()
        .and_then(|slot| slot.lock().ok().and_then(|mut guard| guard.take()))
    else {
        return;
    };
    if let Err(error) = save(&settings) {
        log::warn!("退出前保存外观偏好失败：{error}");
    }
}

/// 解析 `#RRGGBB`（也接受不带 `#`）；非法值返回 None。
pub fn parse_hex_color(value: &str) -> Option<u32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// 标题栏主题钮的下一档：按当前生效亮暗直接取反（浅 ⇄ 深）。
///
/// 不沿用三态循环（system → light → dark）：系统浅色且处于 system 档时，
/// 第一次点击落到 light 与当前画面完全相同，视觉上像“要点两下才切换”。
/// 「跟随系统」仍可在设置页显式选择。
pub fn toggled_theme_mode(dark: bool) -> &'static str {
    if dark { "light" } else { "dark" }
}

/// 只改亮暗模式并落盘；写失败只记日志（外观不阻断使用）。
pub fn save_theme_mode(mode: &str) {
    let mut settings = load();
    settings.theme_mode = mode.to_string();
    // 手动切亮暗模式即退出预设与自定义主题（与 Tauri setThemeMode 同语义）。
    settings.color_palette = "system".into();
    settings.current_custom_theme_id = None;
    if let Err(err) = save(&settings) {
        log::warn!("保存外观偏好失败：{err}");
    }
}

/// 只改窗口置顶并落盘（标题栏第 4 钮；与 Argus `keep_on_top` 同键名语义）。
pub fn save_always_on_top(on: bool) {
    let mut settings = load();
    settings.always_on_top = on;
    if let Err(err) = save(&settings) {
        log::warn!("保存窗口置顶失败：{err}");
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

    #[test]
    fn accent_hex_parser_accepts_hash_and_bare_forms() {
        assert_eq!(parse_hex_color("#4E8CFF"), Some(0x4E8CFF));
        assert_eq!(parse_hex_color("4e8cff"), Some(0x4E8CFF));
        assert_eq!(parse_hex_color(" #0067C0 "), Some(0x0067C0));
        assert_eq!(parse_hex_color(""), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#zzzzzz"), None);
    }

    #[test]
    fn sync_on_exit_defaults_on_and_accent_defaults_off() {
        let settings = Settings::default();
        assert!(settings.sync_on_exit);
        assert_eq!(settings.accent_color, None);
    }

    #[test]
    fn shared_collapsed_keys_use_tauri_comma_format_and_parse_both() {
        let mut settings = Settings::default();
        settings.collapsed_sections = vec!["overdue".into(), "planned-1".into()];
        let values = shared_values(&settings);
        assert_eq!(
            values
                .get("todo_section_collapsed")
                .and_then(Option::as_deref),
            Some("overdue")
        );
        assert_eq!(
            values
                .get("todo_planned_collapsed")
                .and_then(Option::as_deref),
            Some("today")
        );

        let mut parsed = Settings::default();
        let mut values = BTreeMap::new();
        values.insert("todo_section_collapsed".into(), "overdue".into());
        values.insert("todo_planned_collapsed".into(), "tomorrow".into());
        apply_shared_values(&mut parsed, &values);
        assert_eq!(
            parsed.collapsed_sections,
            vec!["overdue".to_string(), "planned-2".to_string()]
        );

        values.insert("todo_section_collapsed".into(), r#"["overdue"]"#.into());
        values.insert(
            "todo_planned_collapsed".into(),
            r#"["planned-0","planned-3"]"#.into(),
        );
        apply_shared_values(&mut parsed, &values);
        assert_eq!(
            parsed.collapsed_sections,
            vec![
                "overdue".to_string(),
                "planned-0".to_string(),
                "planned-3".to_string()
            ]
        );
    }
}
