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

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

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
    /// 详情面板宽度（Argus 可拖 248–520；默认 348）。
    pub details_width: f32,
    /// 日历日期口径：`due`（默认）/ `start`（对齐 Tauri `todo_calendar_date_field`）。
    pub calendar_date_field: String,
    /// 自选强调色（`#RRGGBB`；None = 跟随亮暗主题的 Argus 默认蓝）。
    pub accent_color: Option<String>,
    /// 跟随 Windows 系统强调色（默认开启；自选强调色/自定义主题优先）。
    pub follow_system_accent: bool,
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
            details_width: crate::theme::DETAILS_WIDTH,
            calendar_date_field: "due".into(),
            accent_color: None,
            follow_system_accent: true,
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
    let parsed = {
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
}
