//! 壳层偏好：数据目录下的 `rune_settings.json`（设备 ID、主题档、字号/侧栏宽度）。
//!
//! 与 Tauri 的 localStorage / GPUI 的 `settings.json` 同语义，Rune 仍保留
//! `rune_settings.json` 作为本机主档；同时按 R52 接入 `ui_preferences.json`
//! 共享镜像（20 键，与 Tauri `UI_PREFERENCE_KEYS` / GPUI `SHARED_KEYS` 同集），
//! 切换壳时主题/字号/视图/列表折叠等偏好不丢。任务数据仍走同一 SQLite。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use orbit_core::api::ui_preferences_api;
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "rune_settings.json";

/// 双壳共享偏好键（与 Tauri `UI_PREFERENCE_KEYS` / GPUI `SHARED_KEYS` 一一对应）。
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

/// 自定义主题：名称 + 强调色 + 基底亮暗（Tauri `CustomTheme` 同语义，存本机偏好）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`
    pub accent: String,
    /// true = 深色基底，false = 浅色。
    pub dark: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default)]
    pub device_id: Option<String>,
    /// "system" / "light" / "dark"
    #[serde(default)]
    pub theme_mode: Option<String>,
    /// 主题预设 id（default / obsidian / deep-sea / twilight / emerald-night / daylight）。
    #[serde(default)]
    pub theme_preset: Option<String>,
    /// 手动覆盖的侧栏折叠态（None = 未干预，按窄窗断点自动；R47）。
    #[serde(default)]
    pub sidebar_collapsed: Option<bool>,
    /// 侧栏未分组虚拟项的前驱项目 id（None = 最前；R47 拖拽排序持久化）。
    #[serde(default)]
    pub sidebar_ungrouped_after: Option<i64>,
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    #[serde(default)]
    pub font_scale_level: Option<u8>,
    #[serde(default)]
    pub font_weight_level: Option<u8>,
    /// 自定义字体族（None = 未设置；Some("") = 用户显式清空，跨壳镜像空串以清掉他壳值）。
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub hide_completed: Option<bool>,
    /// 自定义主题列表与当前激活项（R13）。
    #[serde(default)]
    pub custom_themes: Option<Vec<CustomTheme>>,
    #[serde(default)]
    pub custom_theme_id: Option<String>,
    /// 详情描述悬浮预览：开关 + 防呆延迟（毫秒；默认开 + 800）。
    #[serde(default)]
    pub desc_preview_enabled: Option<bool>,
    #[serde(default)]
    pub desc_preview_delay_ms: Option<i64>,
    /// 每日容量预算（分钟；None = 未设，今日条只报已排量）。
    #[serde(default)]
    pub capacity_budget: Option<i64>,
    /// 新建持续提醒的默认间隔（分钟；Tauri `todo_constant_interval_default` 同口径，
    /// 只作初值——单条提醒仍可在编辑器中覆盖）。
    #[serde(default)]
    pub constant_interval_default_min: Option<i64>,
    /// 首次收进托盘的系统提示是否已展示（只提示一次）。
    #[serde(default)]
    pub tray_hint_shown: Option<bool>,
    /// 日历周起始：0 = 周一，1 = 周日。
    #[serde(default)]
    pub calendar_week_start: Option<u8>,
    #[serde(default)]
    pub calendar_show_weeks: Option<bool>,
    #[serde(default)]
    pub calendar_lunar: Option<bool>,
    /// 日历日期口径：0 = 按截止 / 1 = 按开始（R8-4）。
    #[serde(default)]
    pub calendar_date_field: Option<u8>,
    /// 主窗口逻辑尺寸（关闭时最后一次定期落盘；位置由系统恢复）。
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
    /// 详情面板宽度（拖拽 280–560）。
    #[serde(default)]
    pub detail_width: Option<f32>,
    /// 视图布局（R-20）：视图档 / 快捷视图 / 看板分组 / 表格排序/列宽/显隐 /
    /// 日历档与跨度；启动恢复上次形态。
    #[serde(default)]
    pub view_mode: Option<String>,
    #[serde(default)]
    pub quick_view: Option<String>,
    /// 退出前侧栏选中的位置（`quick:<key>` / `project:<id>` / `ungrouped`）；
    /// 启动首个快照到达后恢复，项目已删除/归档则回落「全部任务」。
    #[serde(default)]
    pub last_selection: Option<String>,
    #[serde(default)]
    pub board_group: Option<String>,
    #[serde(default)]
    pub table_sort: Option<String>,
    /// 表格排序方向（true = 降序；R52 持久化，此前仅会话内有效）。
    #[serde(default)]
    pub table_sort_desc: Option<bool>,
    #[serde(default)]
    pub table_widths: Option<Vec<f32>>,
    #[serde(default)]
    pub table_hidden: Option<Vec<bool>>,
    #[serde(default)]
    pub calendar_mode: Option<String>,
    #[serde(default)]
    pub calendar_span: Option<i64>,
    /// 列表分组折叠键（overdue / planned-先前|今天|明天|稍后 / done-<day>）；
    /// R52 持久化并镜像到共享 `todo_section_collapsed` + `todo_planned_collapsed`。
    #[serde(default)]
    pub collapsed_groups: Option<Vec<String>>,
    /// 侧栏项目树折叠的项目 id（R52 持久化）。
    #[serde(default)]
    pub collapsed_projects: Option<Vec<i64>>,
    /// 开机自启（Rune login item，带 `--hidden`）。
    #[serde(default)]
    pub autostart: Option<bool>,
    /// 全局搜索跨会话最近搜索词（清洗去重，最多 8 条；R58）。
    #[serde(default)]
    pub recent_searches: Option<Vec<String>>,
    /// 命令面板跨会话最近命令 id（清洗去重，最多 5 条；R58）。
    #[serde(default)]
    pub recent_commands: Option<Vec<String>>,
    /// 界面密度（compact / standard / spacious；None = standard；R58）。
    #[serde(default)]
    pub density: Option<String>,
    /// 应用内减少动效（system / on / off；None = system；R58）。
    #[serde(default)]
    pub reduce_motion: Option<String>,
}

pub fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

/// 读偏好；文件缺失回落默认，损坏时把坏文件隔离为 `.corrupt-<ts>.json` 并回落默认。
pub fn load(data_dir: &Path) -> Prefs {
    let source = path(data_dir);
    let Ok(raw) = std::fs::read_to_string(&source) else {
        return Prefs::default();
    };
    match serde_json::from_str(&raw) {
        Ok(prefs) => prefs,
        Err(error) => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let backup = data_dir.join(format!("rune_settings.corrupt-{stamp}.json"));
            if std::fs::rename(&source, &backup).is_ok() {
                log::warn!(
                    "[settings] 偏好文件损坏，已隔离到 {}：{error}",
                    backup.display()
                );
            } else {
                log::warn!("[settings] 偏好文件损坏且隔离失败：{error}");
            }
            Prefs::default()
        }
    }
}

/// 原子写（tmp + rename）；失败只记日志，不影响 UI。
pub fn save(data_dir: &Path, prefs: &Prefs) {
    let target = path(data_dir);
    let tmp = target.with_extension("json.tmp");
    let Ok(raw) = serde_json::to_vec_pretty(prefs) else {
        return;
    };
    if std::fs::write(&tmp, raw).is_ok() {
        let _ = std::fs::rename(&tmp, &target);
    }
}

// ── R52：跨壳 UI 偏好共享镜像（ui_preferences.json） ─────────────────────────

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn file_mtime_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn parse_bool_flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_i64(value: &str) -> Option<i64> {
    value.trim().parse::<i64>().ok()
}

fn parse_u32_clamped(value: &str, max: u32) -> Option<u32> {
    value.trim().parse::<u32>().ok().map(|v| v.min(max))
}

/// 共享列表值兼容 Tauri 逗号分隔与 GPUI 旧版 JSON 数组两种形态。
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

fn sort_key_from_label(label: &str) -> Option<&'static str> {
    match label {
        "手动" => Some("manual"),
        "截止" => Some("due"),
        "开始" => Some("start"),
        "优先级" => Some("priority"),
        "标题" => Some("title"),
        "创建" => Some("created"),
        _ => None,
    }
}

fn sort_label_from_key(key: &str) -> Option<&'static str> {
    match key {
        "manual" => Some("手动"),
        "due" => Some("截止"),
        "start" => Some("开始"),
        "priority" => Some("优先级"),
        "title" => Some("标题"),
        "created" => Some("创建"),
        _ => None,
    }
}

fn view_key_out(mode: &str) -> Option<&'static str> {
    match mode {
        "list" => Some("list"),
        "board" | "kanban" => Some("kanban"),
        "calendar" => Some("calendar"),
        "table" => Some("table"),
        "matrix" => Some("matrix"),
        _ => None,
    }
}

fn view_mode_from_shared(value: &str) -> Option<&'static str> {
    match value {
        "list" => Some("list"),
        "board" | "kanban" => Some("board"),
        "calendar" => Some("calendar"),
        "table" => Some("table"),
        "matrix" => Some("matrix"),
        _ => None,
    }
}

fn planned_token_out(key: &str) -> Option<&'static str> {
    match key {
        "planned-先前" => Some("earlier"),
        "planned-今天" => Some("today"),
        "planned-明天" => Some("tomorrow"),
        "planned-稍后" => Some("later"),
        _ => None,
    }
}

fn planned_key_from_token(token: &str) -> Option<&'static str> {
    match token {
        "earlier" | "planned-0" | "planned-先前" => Some("planned-先前"),
        "today" | "planned-1" | "planned-今天" => Some("planned-今天"),
        "tomorrow" | "planned-2" | "planned-明天" => Some("planned-明天"),
        "later" | "planned-3" | "planned-稍后" => Some("planned-稍后"),
        _ => None,
    }
}

/// 共享文件里的自定义主题采用 Tauri/GPUI 的 `mode` schema；读取时兼容旧 `dark` bool。
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SharedCustomTheme {
    id: String,
    name: String,
    accent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dark: Option<bool>,
}

/// Rune Prefs → 共享镜像更新集（可空字段缺失时不写，避免首次迁移清掉其他壳已有值）。
pub fn shared_values(prefs: &Prefs) -> BTreeMap<String, Option<String>> {
    let mut values = BTreeMap::new();
    if let Some(mode) = prefs.theme_mode.as_deref() {
        values.insert("theme_mode".into(), Some(mode.to_string()));
    }
    let active_theme = prefs.custom_theme_id.as_ref().and_then(|id| {
        prefs
            .custom_themes
            .as_ref()
            .and_then(|themes| themes.iter().find(|theme| &theme.id == id))
    });
    let (palette, accent) = if let Some(theme) = active_theme {
        ("custom", Some(theme.accent.clone()))
    } else if let Some(preset) = prefs
        .theme_preset
        .as_deref()
        .filter(|id| *id != "default" && crate::theme::theme_preset(id).is_some())
    {
        (preset, None)
    } else {
        match prefs.theme_mode.as_deref() {
            Some("dark") => ("obsidian", None),
            Some("light") => ("daylight", None),
            Some("system") => ("system", None),
            _ => ("", None),
        }
    };
    if !palette.is_empty() {
        values.insert("color_palette".into(), Some(palette.to_string()));
    }
    if let Some(accent) = accent {
        values.insert("custom_palette_accent".into(), Some(accent));
    }
    if let Some(level) = prefs.font_scale_level {
        values.insert("font_size_level".into(), Some(level.min(4).to_string()));
    }
    if let Some(level) = prefs.font_weight_level {
        values.insert("font_weight_level".into(), Some(level.min(4).to_string()));
    }
    if let Some(family) = prefs.font_family.as_ref() {
        values.insert("font_family".into(), Some(family.trim().to_string()));
    }
    if let Some(mode) = prefs.view_mode.as_deref().and_then(view_key_out) {
        values.insert("todo_view_mode".into(), Some(mode.to_string()));
    }
    if let Some(key) = prefs.table_sort.as_deref().and_then(sort_key_from_label) {
        values.insert("todo_sort_key".into(), Some(key.to_string()));
    }
    if let Some(desc) = prefs.table_sort_desc {
        values.insert(
            "todo_sort_dir".into(),
            Some(if desc { "desc" } else { "asc" }.to_string()),
        );
    }
    if let Some(hide) = prefs.hide_completed {
        values.insert(
            "todo_hide_done".into(),
            Some(if hide { "1" } else { "0" }.to_string()),
        );
    }
    if let Some(field) = prefs.calendar_date_field {
        values.insert(
            "todo_calendar_date_field".into(),
            Some(if field == 1 { "start" } else { "due" }.to_string()),
        );
    }
    if let Some(capacity) = prefs.capacity_budget.filter(|minutes| *minutes > 0) {
        values.insert(
            "todo_capacity_budget_minutes".into(),
            Some(capacity.to_string()),
        );
    }
    if let Some(minutes) = prefs.constant_interval_default_min {
        values.insert(
            "todo_constant_interval_default".into(),
            Some((minutes.clamp(1, 60) * 60_000).to_string()),
        );
    }
    if let Some(after) = prefs.sidebar_ungrouped_after {
        values.insert(
            "todo_sidebar_ungrouped_after".into(),
            Some(after.to_string()),
        );
    }
    if let Some(groups) = prefs.collapsed_groups.as_deref() {
        let section = if groups.iter().any(|key| key == "overdue") {
            "overdue"
        } else {
            ""
        };
        values.insert("todo_section_collapsed".into(), Some(section.to_string()));
        let planned = groups
            .iter()
            .filter_map(|key| planned_token_out(key))
            .collect::<Vec<_>>()
            .join(",");
        values.insert("todo_planned_collapsed".into(), Some(planned));
    }
    if let Some(enabled) = prefs.desc_preview_enabled {
        values.insert(
            "desc_preview_enabled".into(),
            Some(if enabled { "1" } else { "0" }.to_string()),
        );
    }
    if let Some(delay) = prefs.desc_preview_delay_ms {
        values.insert("desc_preview_delay".into(), Some(delay.to_string()));
    }
    if let Some(themes) = prefs
        .custom_themes
        .as_ref()
        .filter(|themes| !themes.is_empty())
    {
        let shared: Vec<SharedCustomTheme> = themes
            .iter()
            .map(|theme| SharedCustomTheme {
                id: theme.id.clone(),
                name: theme.name.clone(),
                accent: theme.accent.clone(),
                mode: Some(if theme.dark { "dark" } else { "light" }.to_string()),
                dark: None,
            })
            .collect();
        if let Ok(json) = serde_json::to_string(&shared) {
            values.insert("color_theme_custom_themes".into(), Some(json));
        }
    }
    if let Some(id) = prefs.custom_theme_id.as_ref().filter(|id| !id.is_empty()) {
        values.insert("color_theme_current_custom_id".into(), Some(id.clone()));
    }
    values
}

/// 共享镜像值 → Rune Prefs（只改认识的键；缺键保留本地值）。
pub fn apply_shared_values(prefs: &mut Prefs, values: &BTreeMap<String, String>) {
    if let Some(mode) = values.get("theme_mode")
        && matches!(mode.as_str(), "system" | "light" | "dark")
    {
        prefs.theme_mode = Some(mode.clone());
    }
    if let Some(family) = values.get("font_family") {
        prefs.font_family = Some(family.trim().to_string());
    }
    if let Some(level) = values
        .get("font_size_level")
        .and_then(|value| parse_u32_clamped(value, 4))
    {
        prefs.font_scale_level = Some(level as u8);
    }
    if let Some(level) = values
        .get("font_weight_level")
        .and_then(|value| parse_u32_clamped(value, 4))
    {
        prefs.font_weight_level = Some(level as u8);
    }
    if let Some(mode) = values
        .get("todo_view_mode")
        .and_then(|value| view_mode_from_shared(value))
    {
        prefs.view_mode = Some(mode.to_string());
    }
    if let Some(label) = values
        .get("todo_sort_key")
        .and_then(|value| sort_label_from_key(value))
    {
        prefs.table_sort = Some(label.to_string());
    }
    if let Some(dir) = values.get("todo_sort_dir") {
        prefs.table_sort_desc = Some(dir == "desc");
    }
    if let Some(value) = values
        .get("todo_hide_done")
        .and_then(|value| parse_bool_flag(value))
    {
        prefs.hide_completed = Some(value);
    }
    if let Some(field) = values.get("todo_calendar_date_field") {
        match field.as_str() {
            "start" => prefs.calendar_date_field = Some(1),
            "due" => prefs.calendar_date_field = Some(0),
            _ => {}
        }
    }
    if let Some(raw) = values.get("todo_capacity_budget_minutes") {
        if let Some(minutes) = parse_i64(raw) {
            prefs.capacity_budget = (minutes > 0).then_some(minutes);
        } else if raw.trim().is_empty() {
            prefs.capacity_budget = None;
        }
    }
    if let Some(ms) = values
        .get("todo_constant_interval_default")
        .and_then(|value| parse_i64(value))
        .filter(|ms| *ms > 0)
    {
        prefs.constant_interval_default_min = Some(((ms + 30_000) / 60_000).clamp(1, 60));
    }
    if let Some(raw) = values.get("todo_sidebar_ungrouped_after") {
        if let Some(after) = parse_i64(raw) {
            prefs.sidebar_ungrouped_after = Some(after);
        } else if raw.trim().is_empty() {
            prefs.sidebar_ungrouped_after = None;
        }
    }
    let mut groups = prefs.collapsed_groups.clone().unwrap_or_default();
    let mut groups_touched = false;
    if let Some(raw) = values.get("todo_section_collapsed") {
        groups.retain(|key| key != "overdue");
        if parse_shared_list(raw).iter().any(|item| item == "overdue") {
            groups.push("overdue".to_string());
        }
        groups_touched = true;
    }
    if let Some(raw) = values.get("todo_planned_collapsed") {
        groups.retain(|key| !key.starts_with("planned-"));
        for token in parse_shared_list(raw) {
            if let Some(key) = planned_key_from_token(&token)
                && !groups.iter().any(|item| item == key)
            {
                groups.push(key.to_string());
            }
        }
        groups_touched = true;
    }
    if groups_touched {
        prefs.collapsed_groups = Some(groups);
    }
    if let Some(enabled) = values
        .get("desc_preview_enabled")
        .and_then(|value| parse_bool_flag(value))
    {
        prefs.desc_preview_enabled = Some(enabled);
    }
    if let Some(delay) = values
        .get("desc_preview_delay")
        .and_then(|value| parse_u32_clamped(value, 60_000))
    {
        prefs.desc_preview_delay_ms = Some(delay as i64);
    }
    if let Some(raw) = values.get("color_theme_custom_themes")
        && let Ok(shared) = serde_json::from_str::<Vec<SharedCustomTheme>>(raw)
    {
        let themes: Vec<CustomTheme> = shared
            .into_iter()
            .filter_map(|theme| {
                let dark = match theme.mode.as_deref() {
                    Some("dark") => Some(true),
                    Some("light") => Some(false),
                    _ => theme.dark,
                }?;
                Some(CustomTheme {
                    id: theme.id,
                    name: theme.name,
                    accent: theme.accent,
                    dark,
                })
            })
            .collect();
        prefs.custom_themes = Some(themes);
    }
    if let Some(id) = values.get("color_theme_current_custom_id") {
        let trimmed = id.trim();
        prefs.custom_theme_id = (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    if let Some(palette) = values.get("color_palette") {
        match palette.as_str() {
            "custom" => {
                prefs.theme_preset = Some("default".to_string());
                let current_known = prefs.custom_theme_id.as_ref().is_some_and(|id| {
                    prefs
                        .custom_themes
                        .as_ref()
                        .is_some_and(|themes| themes.iter().any(|theme| &theme.id == id))
                });
                if !current_known
                    && let Some(accent) = values
                        .get("custom_palette_accent")
                        .map(|accent| accent.trim())
                        .filter(|accent| !accent.is_empty())
                {
                    let id = "shared-custom".to_string();
                    let dark = prefs.theme_mode.as_deref() == Some("dark");
                    let themes = prefs.custom_themes.get_or_insert_with(Vec::new);
                    if let Some(theme) = themes.iter_mut().find(|theme| theme.id == id) {
                        theme.accent = accent.to_string();
                    } else {
                        themes.push(CustomTheme {
                            id: id.clone(),
                            name: "跨壳自定义".to_string(),
                            accent: accent.to_string(),
                            dark,
                        });
                    }
                    prefs.custom_theme_id = Some(id);
                }
                if let Some(theme) = prefs.custom_theme_id.as_ref().and_then(|id| {
                    prefs
                        .custom_themes
                        .as_ref()
                        .and_then(|themes| themes.iter().find(|theme| &theme.id == id))
                }) {
                    prefs.theme_mode = Some(if theme.dark { "dark" } else { "light" }.to_string());
                }
            }
            "system" => {
                prefs.theme_mode = Some("system".to_string());
                prefs.theme_preset = Some("default".to_string());
                prefs.custom_theme_id = None;
            }
            other => {
                if let Some(preset) = crate::theme::theme_preset(other)
                    && !preset.is_default()
                {
                    prefs.theme_preset = Some(preset.id.to_string());
                    prefs.theme_mode = Some(if preset.dark { "dark" } else { "light" }.to_string());
                    prefs.custom_theme_id = None;
                }
            }
        }
    }
}

fn export_shared(data_dir: &Path, prefs: &Prefs) {
    if let Err(error) = ui_preferences_api::merge(data_dir, &shared_values(prefs), now_ms()) {
        log::warn!("写入共享 UI 偏好失败：{error}");
    }
}

/// 启动读偏好：与共享文件按 `updated_at` / 本机文件 mtime 对账
/// （共享更新 → 导入并回写本地；否则导出本地，首次迁移不清掉其他壳已有键）。
pub fn load_synced(data_dir: &Path) -> Prefs {
    let mut prefs = load(data_dir);
    match ui_preferences_api::read(data_dir) {
        Ok(Some(shared)) => {
            let local_ms = file_mtime_ms(&path(data_dir));
            if shared.updated_at > local_ms {
                apply_shared_values(&mut prefs, &shared.values);
                save(data_dir, &prefs);
            } else {
                export_shared(data_dir, &prefs);
            }
        }
        Ok(None) => {
            if path(data_dir).exists() {
                export_shared(data_dir, &prefs);
            }
        }
        Err(error) => log::warn!("读取共享 UI 偏好失败：{error}"),
    }
    prefs
}

/// 写本地主档并同步镜像共享偏好（偏好保存的唯一出口）。
pub fn save_synced(data_dir: &Path, prefs: &Prefs) {
    save(data_dir, prefs);
    export_shared(data_dir, prefs);
}

/// 窗口位置（物理桌面像素；与 `rune::WindowPlacement` 同字段子集）。
///
/// 独立 `window_placement.json`：位置随拖动高频变化，不能与 3s 布局落盘共用
/// `rune_settings.json`（两者 load-modify-save 会互相覆盖）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f64,
    pub maximized: bool,
}

const PLACEMENT_FILE: &str = "window_placement.json";
/// 拖动节流：1s 内只写一次（Rune `on_placement` 空闲合并后仍可能连发）。
static LAST_PLACEMENT_WRITE: std::sync::Mutex<Option<(std::time::Instant, Placement)>> =
    std::sync::Mutex::new(None);

pub fn load_placement(data_dir: &Path) -> Option<Placement> {
    let raw = std::fs::read_to_string(data_dir.join(PLACEMENT_FILE)).ok()?;
    let placement: Placement = serde_json::from_str(&raw).ok()?;
    (placement.w >= 900 && placement.h >= 600).then_some(placement)
}

/// 保存窗口位置；1s 内同几何变更跳过（拖动/缩放连续事件）。
pub fn save_placement(data_dir: &Path, placement: Placement) {
    let Ok(mut last) = LAST_PLACEMENT_WRITE.lock() else {
        return;
    };
    if let Some((at, previous)) = last.as_ref()
        && *previous == placement
        && at.elapsed() < std::time::Duration::from_secs(1)
    {
        return;
    }
    *last = Some((std::time::Instant::now(), placement));
    drop(last);
    write_placement(data_dir, placement);
}

/// 拖动/缩放期异步落盘：UI 线程只覆盖待写值，200ms 静默后由后台线程写盘
/// （移动/缩放每帧几何都在变，同步 tmp+rename 会在慢盘上卡 UI；末次位置不丢）。
static PLACEMENT_PENDING: std::sync::Mutex<Option<(std::path::PathBuf, Placement)>> =
    std::sync::Mutex::new(None);
static PLACEMENT_WAKE: std::sync::Condvar = std::sync::Condvar::new();
static PLACEMENT_WORKER: std::sync::Once = std::sync::Once::new();

pub fn queue_placement(data_dir: &Path, placement: Placement) {
    PLACEMENT_WORKER.call_once(|| {
        std::thread::Builder::new()
            .name("orbit-placement".into())
            .spawn(|| {
                loop {
                    let Ok(mut pending) = PLACEMENT_PENDING.lock() else {
                        return;
                    };
                    while pending.is_none() {
                        pending = match PLACEMENT_WAKE.wait(pending) {
                            Ok(guard) => guard,
                            Err(_) => return,
                        };
                    }
                    // 200ms 合并窗：期间每来一个新事件就重置等待，安静后写最新值。
                    loop {
                        let (guard, timeout) = match PLACEMENT_WAKE
                            .wait_timeout(pending, std::time::Duration::from_millis(200))
                        {
                            Ok(pair) => pair,
                            Err(_) => return,
                        };
                        pending = guard;
                        if timeout.timed_out() {
                            break;
                        }
                    }
                    let item = pending.take();
                    drop(pending);
                    if let Some((dir, placement)) = item {
                        write_placement(&dir, placement);
                    }
                }
            })
            .ok();
    });
    if let Ok(mut pending) = PLACEMENT_PENDING.lock() {
        *pending = Some((data_dir.to_path_buf(), placement));
        PLACEMENT_WAKE.notify_one();
    }
}

fn write_placement(data_dir: &Path, placement: Placement) {
    let raw = serde_json::to_vec_pretty(&placement).unwrap_or_default();
    let target = data_dir.join(PLACEMENT_FILE);
    let tmp = target.with_extension("json.tmp");
    if std::fs::write(&tmp, raw).is_ok() {
        let _ = std::fs::rename(&tmp, &target);
    }
}

/// 设备 ID：首次启动生成并持久化；已有值直接复用。
pub fn ensure_device_id(data_dir: &Path) -> String {
    let mut prefs = load(data_dir);
    if let Some(id) = prefs.device_id.as_ref().filter(|s| !s.is_empty()) {
        return id.clone();
    }
    let id = generate_device_id();
    prefs.device_id = Some(id.clone());
    save(data_dir, &prefs);
    id
}

/// 32 位十六进制设备 ID：机器名 + 启动时刻 + 进程号 + 单调计数，足够区分设备。
fn generate_device_id() -> String {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::env::var("COMPUTERNAME")
        .unwrap_or_default()
        .hash(&mut hasher);
    now.hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    SEQ.fetch_add(1, Ordering::Relaxed).hash(&mut hasher);
    format!(
        "{:016x}{:016x}",
        hasher.finish(),
        now.rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orbit-rune-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn sample_prefs() -> Prefs {
        Prefs {
            theme_mode: Some("dark".to_string()),
            theme_preset: Some("default".to_string()),
            font_scale_level: Some(3),
            font_weight_level: Some(2),
            font_family: Some("  Microsoft YaHei UI  ".to_string()),
            view_mode: Some("board".to_string()),
            table_sort: Some("截止".to_string()),
            table_sort_desc: Some(true),
            hide_completed: Some(true),
            calendar_date_field: Some(1),
            capacity_budget: Some(480),
            constant_interval_default_min: Some(5),
            sidebar_ungrouped_after: Some(12),
            collapsed_groups: Some(vec![
                "overdue".to_string(),
                "planned-今天".to_string(),
                "done-123".to_string(),
            ]),
            desc_preview_enabled: Some(false),
            desc_preview_delay_ms: Some(1200),
            custom_themes: Some(vec![CustomTheme {
                id: "c1".to_string(),
                name: "海".to_string(),
                accent: "#123456".to_string(),
                dark: true,
            }]),
            custom_theme_id: Some("c1".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn shared_values_map_core_preferences_and_theme_schema() {
        let values = shared_values(&sample_prefs());
        let get = |key: &str| values.get(key).and_then(Option::as_deref);
        assert_eq!(get("theme_mode"), Some("dark"));
        assert_eq!(get("color_palette"), Some("custom"));
        assert_eq!(get("custom_palette_accent"), Some("#123456"));
        assert_eq!(get("font_size_level"), Some("3"));
        assert_eq!(get("font_weight_level"), Some("2"));
        assert_eq!(get("font_family"), Some("Microsoft YaHei UI"));
        assert_eq!(get("todo_view_mode"), Some("kanban"));
        assert_eq!(get("todo_sort_key"), Some("due"));
        assert_eq!(get("todo_sort_dir"), Some("desc"));
        assert_eq!(get("todo_hide_done"), Some("1"));
        assert_eq!(get("todo_calendar_date_field"), Some("start"));
        assert_eq!(get("todo_capacity_budget_minutes"), Some("480"));
        assert_eq!(get("todo_constant_interval_default"), Some("300000"));
        assert_eq!(get("todo_sidebar_ungrouped_after"), Some("12"));
        assert_eq!(get("todo_section_collapsed"), Some("overdue"));
        assert_eq!(get("todo_planned_collapsed"), Some("today"));
        assert_eq!(get("desc_preview_enabled"), Some("0"));
        assert_eq!(get("desc_preview_delay"), Some("1200"));
        assert_eq!(get("color_theme_current_custom_id"), Some("c1"));
        let themes = get("color_theme_custom_themes").expect("shared themes");
        assert!(
            themes.contains("\"mode\":\"dark\""),
            "Tauri/GPUI mode schema: {themes}"
        );
        assert!(
            !themes.contains("\"dark\":true"),
            "不应导出 Rune 私有 dark bool"
        );
    }

    #[test]
    fn apply_shared_values_roundtrips_cross_shell_preferences() {
        let mut prefs = Prefs::default();
        let values: BTreeMap<String, String> = [
            ("theme_mode", "light"),
            ("font_family", " 霞鹜文楷, Microsoft YaHei UI "),
            ("font_size_level", "4"),
            ("font_weight_level", "3"),
            ("todo_view_mode", "kanban"),
            ("todo_sort_key", "priority"),
            ("todo_sort_dir", "desc"),
            ("todo_hide_done", "0"),
            ("todo_calendar_date_field", "due"),
            ("todo_capacity_budget_minutes", "240"),
            ("todo_constant_interval_default", "600000"),
            ("todo_sidebar_ungrouped_after", "7"),
            ("todo_section_collapsed", "overdue"),
            ("todo_planned_collapsed", "today,later"),
            ("desc_preview_enabled", "0"),
            ("desc_preview_delay", "1500"),
            (
                "color_theme_custom_themes",
                r##"[{"id":"t1","name":"海","accent":"#123456","mode":"dark"}]"##,
            ),
            ("color_theme_current_custom_id", "t1"),
            ("color_palette", "custom"),
            ("custom_palette_accent", "#123456"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
        apply_shared_values(&mut prefs, &values);
        assert_eq!(prefs.theme_mode.as_deref(), Some("dark"));
        assert_eq!(prefs.theme_preset.as_deref(), Some("default"));
        assert_eq!(prefs.custom_theme_id.as_deref(), Some("t1"));
        assert_eq!(prefs.font_scale_level, Some(4));
        assert_eq!(prefs.font_weight_level, Some(3));
        assert_eq!(
            prefs.font_family.as_deref(),
            Some("霞鹜文楷, Microsoft YaHei UI")
        );
        assert_eq!(prefs.view_mode.as_deref(), Some("board"));
        assert_eq!(prefs.table_sort.as_deref(), Some("优先级"));
        assert_eq!(prefs.table_sort_desc, Some(true));
        assert_eq!(prefs.hide_completed, Some(false));
        assert_eq!(prefs.calendar_date_field, Some(0));
        assert_eq!(prefs.capacity_budget, Some(240));
        assert_eq!(prefs.constant_interval_default_min, Some(10));
        assert_eq!(prefs.sidebar_ungrouped_after, Some(7));
        assert_eq!(prefs.desc_preview_delay_ms, Some(1500));
        assert_eq!(
            prefs.collapsed_groups.as_deref(),
            Some(
                ["overdue", "planned-今天", "planned-稍后"]
                    .map(str::to_string)
                    .as_slice()
            )
        );
        let themes = prefs.custom_themes.as_ref().expect("themes");
        assert_eq!(themes.len(), 1);
        assert_eq!(themes[0].id, "t1");
        assert!(themes[0].dark);
        let shared = shared_values(&prefs);
        assert_eq!(
            shared
                .get("todo_planned_collapsed")
                .and_then(Option::as_deref),
            Some("today,later")
        );

        // JSON 数组旧口径（GPUI 旧导出）同样能解析折叠键。
        let legacy: BTreeMap<String, String> = [
            ("todo_section_collapsed", r#"["overdue"]"#),
            ("todo_planned_collapsed", r#"["planned-0","planned-3"]"#),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        apply_shared_values(&mut prefs, &legacy);
        let groups = prefs.collapsed_groups.as_ref().expect("groups");
        assert!(groups.iter().any(|key| key == "overdue"));
        assert!(groups.iter().any(|key| key == "planned-先前"));
        assert!(groups.iter().any(|key| key == "planned-稍后"));
        assert!(!groups.iter().any(|key| key == "planned-今天"));
    }

    #[test]
    fn sync_shared_preferences_imports_newer_and_exports_newer_local() {
        let dir = temp_dir("shared-prefs");
        let mut updates = BTreeMap::new();
        updates.insert("theme_mode".to_string(), Some("dark".to_string()));
        updates.insert("todo_view_mode".to_string(), Some("kanban".to_string()));
        updates.insert(
            "todo_constant_interval_default".to_string(),
            Some("60000".to_string()),
        );
        ui_preferences_api::merge(&dir, &updates, now_ms() + 60_000).expect("write shared");
        let imported = load_synced(&dir);
        assert_eq!(imported.theme_mode.as_deref(), Some("dark"));
        assert_eq!(imported.view_mode.as_deref(), Some("board"));
        assert_eq!(imported.constant_interval_default_min, Some(1));
        assert!(path(&dir).exists(), "导入后应回写本地 rune_settings.json");

        // 反向：本地文件比共享新 → 导出本地值到共享镜像。
        let dir2 = temp_dir("shared-prefs-export");
        let local = Prefs {
            theme_mode: Some("light".to_string()),
            theme_preset: Some("daylight".to_string()),
            table_sort_desc: Some(true),
            ..Default::default()
        };
        save(&dir2, &local);
        let old: BTreeMap<String, Option<String>> =
            [("theme_mode".to_string(), Some("dark".to_string()))]
                .into_iter()
                .collect();
        ui_preferences_api::merge(&dir2, &old, 1).expect("old shared");
        let loaded = load_synced(&dir2);
        assert_eq!(loaded.theme_mode.as_deref(), Some("light"));
        let shared = ui_preferences_api::read(&dir2)
            .expect("read")
            .expect("some");
        assert_eq!(
            shared.values.get("color_palette").map(String::as_str),
            Some("daylight")
        );
        assert_eq!(
            shared.values.get("todo_sort_dir").map(String::as_str),
            Some("desc")
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn corrupt_prefs_are_isolated_and_defaults_returned() {
        let dir =
            std::env::temp_dir().join(format!("orbit-rune-corrupt-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(super::path(&dir), "{not json").expect("write corrupt");
        let prefs = super::load(&dir);
        assert!(prefs.device_id.is_none(), "损坏文件应回落默认偏好");
        let backup = std::fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("rune_settings.corrupt-")
            });
        assert!(backup, "损坏偏好应隔离为 .corrupt-<ts>.json");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
