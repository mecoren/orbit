//! 设置页（GPUI 壳）——左侧分区导航 + 右侧滚动内容区。
//!
//! 分区能力现状（诚实标注，不假冒）：
//! - **外观**：主题模式 / 字号 / 字重真实写入 `crate::settings::Settings` 并落盘，
//!   主题切换额外调 [`theme::apply`] 即时换肤，并通过 [`SettingsEvent`] 通知宿主。
//! - **待办**：视图模式 / 排序方式 / 隐藏已完成同样真实读写 settings。
//! - **数据**：数据目录/容量统计、未引用附件扫描与清理、开机自启。
//! - **日历 / 安全 / 同步 / 备份 / 快捷键 / 模板 / 冲突记录 / 通知 / 诊断**：
//!   全部接通 orbit-core（节假日元数据、主密码、WebDAV/S3、备份恢复、模板管理、
//!   同步冲突留档、通知历史、诊断快照）。
//! - **关于**：版本、渲染引擎、core changelog 与手动检查更新。
//!
//! 本页所有读写都经宿主注入的 `SqlitePool` / `SyncCryptoService`；统计由宿主注入。

#![allow(dead_code)]

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::ui::toggle::toggle as orbit_toggle;
use crate::ui::toggle::toggle_with as orbit_toggle_with;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, Entity, EventEmitter, FontWeight, Hsla, SharedString,
    Stateful, Subscription, Window, WindowAppearance, div, px, rgb,
};
use orbit_core::full_sync_backup::backup_repository::BackupEntry;
use orbit_core::models::sync_config::{SyncConfigRecord, SyncConfigSaveInput};
use orbit_core::sync_crypto::SyncCryptoService;
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::service;
use crate::settings::{self, Settings};
use crate::theme::{self, Palette, PaletteId};
use crate::ui::settings::{
    LABEL_WIDTH, LOCATED_DURATION_SECS, LocatedScope, ROW_HEIGHT, SECTION_TITLE_SIZE,
    SETTINGS_SECTIONS, card_footer, card_header, card_header_with_badge, empty_row, info_row,
    label_cell, located_tint, message_line, row_frame, search_settings, section_subtitle,
    setting_meta, warning_line,
};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind, icons};

/// 页面内点击处理器的统一装箱类型（分段选择器需按「选项值」生成处理器）。
type ClickFn = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// 破坏性确认冷静期：Tauri `DangerousConfirmDialog` 默认 5s 同口径。
const CONFIRM_HOLD_SECS: u64 = 5;

/// 截图钩子只读一次：避免设置页每帧渲染都做一次环境变量查询。
fn accent_locked_hook() -> bool {
    static HOOK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HOOK.get_or_init(|| std::env::var_os("ORBIT_START_ACCENT_LOCKED").is_some())
}
/// DEV 测试数据两步确认每步的冷静期（Tauri `holdSeconds={3}` 同口径）。
#[cfg(debug_assertions)]
const DEV_SEED_HOLD_SECS: u64 = 3;

/// 备份恢复来源：本地列表 / 云端副本 / 用户手选外部文件。
#[derive(Clone)]
enum RestoreSource {
    Local(PathBuf),
    Cloud(String),
    External(PathBuf),
}

/// 待确认的恢复：预览已解密（未写库），确认后才覆盖当前数据。
#[derive(Clone)]
struct PendingRestore {
    source: RestoreSource,
    preview: orbit_core::api::full_sync_backup_api::BackupPreview,
    label: String,
}

/// 自定义主题编辑器草稿（新增 / 编辑共用；保存前不写设置）。
struct ThemeDraft {
    editing_id: Option<String>,
    name: Entity<InputState>,
    /// 强调色 HEX 输入（预设色点与手输共用同一份）。
    accent_input: Entity<InputState>,
    accent: String,
    mode: String,
}

/// 左栏宽度（任务规格：180px）。
const NAV_WIDTH: f32 = 184.0;
/// 右侧内容区最大宽度。
const CONTENT_MAX_WIDTH: f32 = 720.0;
/// 分段选择器单段高度。
const SEGMENT_HEIGHT: f32 = 26.0;

/// 主题模式三档（值, 文案）。
const THEME_MODES: [(&str, &str); 3] =
    [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")];
/// 减弱动态效果三档（None = 跟随系统；Some(true)=开启；Some(false)=关闭）。
const REDUCE_MOTION_MODES: [(Option<bool>, &str); 3] = [
    (None, "跟随系统"),
    (Some(true), "开启"),
    (Some(false), "关闭"),
];
/// 界面密度三档（默认标准 = 既有几何常量）。
const DENSITY_MODES: [(crate::theme::Density, &str); 3] = [
    (crate::theme::Density::Compact, "紧凑"),
    (crate::theme::Density::Standard, "标准"),
    (crate::theme::Density::Spacious, "宽松"),
];
/// 字号五档（settings.font_size_level 0..=4）。
const FONT_SIZES: [(u8, &str); 5] = [(0, "很小"), (1, "小"), (2, "标准"), (3, "大"), (4, "很大")];
/// 字重五档：0=细(300)、1=常规(400)、2=中等(500)、3=半粗(600)、4=粗体(700)。
const FONT_WEIGHTS: [(u8, &str); 5] = [
    (0, "细"),
    (1, "常规"),
    (2, "中等"),
    (3, "半粗"),
    (4, "粗体"),
];
/// 字重档位对应的绝对字重（分段标签自身按该值预览，Tauri 同款）。
const FONT_WEIGHT_VALUES: [f32; 5] = [300., 400., 500., 600., 700.];
/// 待办视图五档。
const VIEW_MODES: [(&str, &str); 5] = [
    ("list", "列表"),
    ("kanban", "看板"),
    ("calendar", "日历"),
    ("table", "表格"),
    ("matrix", "矩阵"),
];
/// 待办排序六档。
const SORT_KEYS: [(&str, &str); 6] = [
    ("manual", "手动"),
    ("due", "截止"),
    ("start", "开始"),
    ("priority", "优先级"),
    ("title", "标题"),
    ("created", "创建"),
];
/// 隐藏已完成二档。
const HIDE_DONE_MODES: [(&str, &str); 2] = [("hide", "隐藏"), ("show", "显示")];
/// 同步历史筛选四档（A20；序号与 core `incremental_history` scope 一一对应）。
const SYNC_HISTORY_SCOPES: [(usize, &str); 4] =
    [(0, "全部"), (1, "完整同步"), (2, "仅推送"), (3, "先拉后推")];

/// 同步历史筛选序号 → core scope 键。
fn sync_history_scope_key(scope: usize) -> &'static str {
    match scope {
        1 => "incremental",
        2 => "push_only",
        3 => "pull_only",
        _ => "all",
    }
}
/// 模板优先级六档（与 `PRIORITY_LABELS` 同序）。
const TEMPLATE_PRIORITIES: [(&str, &str); 6] = [
    ("0", "无"),
    ("1", "低"),
    ("2", "中"),
    ("3", "高"),
    ("4", "紧急"),
    ("5", "立即"),
];
/// 回收站保留四档（0 = 永久；core 只接受这四个值）。
const TRASH_RETENTION_OPTIONS: [(&str, &str); 4] = [
    ("7", "7 天"),
    ("30", "30 天"),
    ("90", "90 天"),
    ("0", "永久"),
];
/// 描述悬浮预览延迟五档（毫秒）。
const DESC_PREVIEW_DELAYS: [(&str, &str); 5] = [
    ("300", "0.3 秒"),
    ("500", "0.5 秒"),
    ("800", "0.8 秒"),
    ("1500", "1.5 秒"),
    ("3000", "3 秒"),
];
/// 持续提醒默认间隔六档（毫秒）。
const CONSTANT_INTERVALS: [(&str, &str); 6] = [
    ("60000", "1 分钟"),
    ("300000", "5 分钟"),
    ("600000", "10 分钟"),
    ("900000", "15 分钟"),
    ("1800000", "30 分钟"),
    ("3600000", "60 分钟"),
];
/// CSV 导入预设四档（core `CsvImportPreset` 同键）。
const CSV_PRESETS: [(&str, &str); 4] = [
    ("orbit", "Orbit"),
    ("todoist", "Todoist"),
    ("ticktick", "TickTick"),
    ("ics", "ICS"),
];
/// 自动备份调度六档（core `ScheduleType` 同键）。
const BACKUP_SCHEDULES: [(&str, &str); 6] = [
    ("off", "关闭"),
    ("hourly", "每小时"),
    ("daily", "每天"),
    ("weekly", "每周"),
    ("monthly", "每月"),
    ("yearly", "每年"),
];
/// 周几（core `schedule_weekday`：0=周日）。
const BACKUP_WEEKDAYS: [(usize, &str); 7] = [
    (0, "日"),
    (1, "一"),
    (2, "二"),
    (3, "三"),
    (4, "四"),
    (5, "五"),
    (6, "六"),
];
/// 月份（core `schedule_month`：1-12）。
const BACKUP_MONTHS: [(usize, &str); 12] = [
    (1, "1月"),
    (2, "2月"),
    (3, "3月"),
    (4, "4月"),
    (5, "5月"),
    (6, "6月"),
    (7, "7月"),
    (8, "8月"),
    (9, "9月"),
    (10, "10月"),
    (11, "11月"),
    (12, "12月"),
];

/// 设置页左侧分区（顺序即导航顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Appearance,
    Data,
    Todo,
    Calendar,
    Security,
    Sync,
    Backup,
    Shortcuts,
    Templates,
    SyncConflicts,
    Notifications,
    Diagnostics,
    TestData,
    About,
}

impl SettingsSection {
    /// 全部分区（导航顺序）。
    pub const ALL: [SettingsSection; 14] = [
        Self::Appearance,
        Self::Data,
        Self::Todo,
        Self::Calendar,
        Self::Security,
        Self::Sync,
        Self::Backup,
        Self::Shortcuts,
        Self::Templates,
        Self::SyncConflicts,
        Self::Notifications,
        Self::Diagnostics,
        Self::TestData,
        Self::About,
    ];

    /// 导航标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "外观",
            Self::Data => "数据",
            Self::Todo => "待办",
            Self::Calendar => "日历",
            Self::Security => "安全",
            Self::Sync => "同步",
            Self::Backup => "备份",
            Self::Shortcuts => "快捷键",
            Self::Templates => "模板",
            Self::SyncConflicts => "冲突记录",
            Self::Notifications => "通知",
            Self::Diagnostics => "诊断",
            Self::TestData => "测试数据",
            Self::About => "关于",
        }
    }

    /// 导航图标（gpui-kit-assets 的 lucide 路径）。
    pub fn icon(self) -> &'static str {
        match self {
            Self::Appearance => "icons/palette.svg",
            Self::Data => "icons/database.svg",
            Self::Todo => "icons/list-todo.svg",
            Self::Calendar => "icons/calendar.svg",
            Self::Security => "icons/shield.svg",
            Self::Sync => "icons/refresh-cw.svg",
            Self::Backup => "icons/archive.svg",
            Self::Shortcuts => "icons/keyboard.svg",
            Self::Templates => "icons/file-text.svg",
            Self::SyncConflicts => "icons/git-compare.svg",
            Self::Notifications => "icons/bell.svg",
            Self::Diagnostics => "icons/stethoscope.svg",
            Self::TestData => "icons/flask-conical.svg",
            Self::About => "icons/info.svg",
        }
    }

    /// 页面内唯一的导航 id。
    pub fn id(self) -> &'static str {
        match self {
            Self::Appearance => "settings-nav-appearance",
            Self::Data => "settings-nav-data",
            Self::Todo => "settings-nav-todo",
            Self::Calendar => "settings-nav-calendar",
            Self::Security => "settings-nav-security",
            Self::Sync => "settings-nav-sync",
            Self::Backup => "settings-nav-backup",
            Self::Shortcuts => "settings-nav-shortcuts",
            Self::Templates => "settings-nav-templates",
            Self::SyncConflicts => "settings-nav-sync-conflicts",
            Self::Notifications => "settings-nav-notifications",
            Self::Diagnostics => "settings-nav-diagnostics",
            Self::TestData => "settings-nav-test-data",
            Self::About => "settings-nav-about",
        }
    }
}

/// 数据区展示的库统计（任务 / 项目 / 标签）。
///
/// 本组件不直接读库：宿主在拿到快照后调用 [`SettingsPage::set_stats`] 注入；
/// 未注入时显示 0，属于刻意占位而非真实读数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DataStats {
    pub tasks: i64,
    pub projects: i64,
    pub labels: i64,
}

/// 设置页向外发出的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsEvent {
    /// 主题模式改变（"system" / "light" / "dark"），宿主可据此重建主题并刷新窗口。
    ThemeModeChanged(String),
    /// 主题预设切换（"system" / obsidian / deep-sea / twilight / emerald-night / daylight）。
    PaletteChanged(String),
    /// 字号档位改变（0..=4 对应 settings.font_size_level）。
    FontSizeChanged(u8),
    /// 字重档位改变（0..=4 对应 settings.font_weight_level）。
    FontWeightChanged(u8),
    /// 字体家族改变（None = 恢复系统默认 sans）。
    FontFamilyChanged(Option<String>),
    /// 强调色改变（`Some("#RRGGBB")`；None = 跟随亮暗默认蓝）。
    AccentChanged(Option<String>),
    /// 跟随系统强调色开关（C12；主题需重应用）。
    FollowSystemAccentChanged(bool),
    /// 减弱动态效果覆盖（None = 跟随系统；Some(true/false) = 开/关）。
    ReduceMotionChanged(Option<bool>),
    /// 界面密度切换（紧凑/标准/宽松；本机设置）。
    DensityChanged(crate::theme::Density),
    /// 请求关闭设置页（宿主据此回退页面/关闭窗口）。
    Closed,
    /// 数据被整体替换（备份恢复）——宿主必须重载快照。
    DataChanged,
    /// 待办本机偏好变化（描述预览开关/延迟、持续提醒默认间隔）。
    TodoPrefsChanged,
}

/// 设置页实体。
pub struct SettingsPage {
    /// core 运行时句柄：暂存，供后续接线数据统计与同步能力；本页不发起任何任务。
    service: Handle,
    /// 宿主传入的主题 id（bool：true = 深色），仅作记录，渲染以全局 Palette 为准。
    palette: PaletteId,
    /// 当前已载入的设置（外观/待办分区直接读写它并落盘）。
    settings: Settings,
    /// 自定义主题编辑器（Some = 展开；新增/编辑共用）。
    theme_editor: Option<ThemeDraft>,
    /// 待删除的自定义主题 id（行内二次确认）。
    confirm_delete_theme: Option<String>,
    /// 当前选中的分区。
    section: SettingsSection,
    /// 分区搜索框（Argus `section_search`：输入即跨分区检索设置项）。
    section_search: Entity<InputState>,
    /// 深链定位中的设置项标题与起始时刻（1.8s 缓出高亮；Argus `located_tint`）。
    located: Option<(String, std::time::Instant)>,
    /// 截图/验收钩子（`ORBIT_START_SETTINGS_SEARCH` / `ORBIT_START_SETTINGS_LOCATE`）
    /// 只在首帧消费一次；生产运行无环境变量即 no-op。
    startup_hooks_pending: bool,
    /// 主内容区滚动句柄（Argus 自绘滚动条 + 滚轮滑行）。
    scroll: ScrollHandle,
    /// 云端孤儿附件清单滚动句柄。
    cloud_unused_scroll: ScrollHandle,
    /// 备份恢复预览样本清单滚动句柄。
    backup_samples_scroll: ScrollHandle,
    /// CSV 导入预览卡滚动句柄。
    csv_import_scroll: ScrollHandle,
    /// 同步恢复浮层滚动句柄。
    recovery_scroll: ScrollHandle,
    /// 未引用附件清单（None = 尚未扫描）。
    unused_attachments: Option<Vec<orbit_core::api::asset_api::UnusedAttachmentView>>,
    /// 已勾选的未引用附件 hash。
    unused_selected: HashSet<String>,
    /// 诊断日志目录与实际文件（只读；进入诊断分区后展示）。
    log_dir: PathBuf,
    log_files: Vec<service::LogFile>,
    /// DEV-only 测试数据播种：忙碌标记与所选规模（release 编译期不出现）。
    #[cfg(debug_assertions)]
    dev_seed_busy: bool,
    #[cfg(debug_assertions)]
    dev_seed_tasks: i64,
    /// 测试数据播种/清除的两步确认载荷（Some((clear, step 1..=2))）。
    #[cfg(debug_assertions)]
    dev_seed_confirm: Option<(bool, u8)>,
    /// 测试数据确认当前步的冷静期起点（3s 走完前确认钮禁用）。
    #[cfg(debug_assertions)]
    dev_seed_hold_started: Option<std::time::Instant>,
    /// 明文导出是否排除软删墓碑行（默认排除）。
    export_exclude_deleted: bool,
    /// 同步冲突记录（仅本地留档，不随同步）。
    conflicts: Vec<orbit_core::api::sync_conflict_api::SyncConflict>,
    conflicts_loaded: bool,
    /// 冲突总数/待处理数（core 权威计数，列表分页截断时角标仍准确）。
    conflicts_total: i64,
    conflicts_pending: i64,
    /// 冲突行内确认：(记录 id, true = 恢复 / false = 忽略)。
    confirm_conflict: Option<(i64, bool)>,
    /// 展开字段 diff 的冲突记录 id。
    conflict_expanded: Option<i64>,
    /// 清空冲突记录的行内确认。
    confirm_clear_conflicts: bool,
    /// 冲突列表只看待处理（false = 全部）。
    conflicts_pending_only: bool,
    /// 清理未引用附件的行内确认态。
    confirm_clean_unused: bool,
    /// 待确认删除的附件 hash（行内二次确认的载荷）。
    pending_unused: Option<Vec<String>>,
    /// 待办偏好：回收站保留天数 / 每日摘要开关与时刻（进入分区时懒加载）。
    trash_retention: i64,
    todo_prefs_loaded: bool,
    digest_enabled: bool,
    digest_time: Entity<InputState>,
    /// 字体家族输入框（外观分区；空 = 系统默认 sans）。
    font_family_input: Entity<InputState>,
    /// 今日摘要实时预览（due_today / overdue / done_today）。
    digest_preview: Option<orbit_core::api::digest_api::DigestSummary>,
    /// 每日摘要输入框的异步预填值（下一帧写入 InputState）。
    digest_prefill: Option<String>,
    /// 模板编辑器：新建/编辑状态与五字段草稿。
    template_editor_open: bool,
    template_editing_id: Option<i64>,
    template_name: Entity<InputState>,
    template_title: Entity<InputState>,
    template_notes: Entity<TextareaState>,
    template_priority: i32,
    template_due_offset: Entity<InputState>,
    template_subtasks: Entity<TextareaState>,
    /// 模板删除的行内确认（记录 id）。
    confirm_delete_template: Option<i64>,
    /// CSV 导入：已选文件 (名称, 内容)、预设、预览结果与忙碌态。
    csv_import_file: Option<(String, String)>,
    csv_import_preset: String,
    csv_import_preview: Option<orbit_core::api::csv_import_api::CsvImportPreview>,
    csv_import_busy: bool,
    /// 可取消导入任务的 id 与最近一次进度快照（F25）。
    csv_job_id: Option<String>,
    csv_job: Option<orbit_core::api::csv_import_api::ImportJobStatus>,
    /// 同步账本（`sync_state.json` 只读快照；展开才拉取）。
    sync_ledger: Option<orbit_core::cloud_sync::state::SyncState>,
    sync_ledger_open: bool,
    sync_ledger_loaded: bool,
    sync_ledger_failed: bool,
    /// 同步历史折叠/筛选（A20：四档 + 展开才拉 50 条）。
    sync_history_open: bool,
    sync_history_scope: usize,
    sync_history_loading: bool,
    /// 单向同步排障进行中的模式（"push" / "pull"）。
    diag_sync_busy: Option<&'static str>,
    /// 孤儿数据桶回收：行内确认与忙碌态。
    confirm_chunk_gc: bool,
    chunk_gc_busy: bool,
    /// Mica 链路读数（进入诊断分区时采集一次，点刷新重采）。
    mica: Option<crate::mica::MicaReadout>,
    /// 数据库维护的破坏性确认态。
    confirm_maintenance: bool,
    /// 清空通知历史的行内确认态。
    confirm_clear_notifications: bool,
    /// 云端孤儿附件扫描结果（None = 未扫描）。
    cloud_unused: Option<orbit_core::api::cloud_sync_api::CloudUnusedScanResult>,
    cloud_unused_busy: bool,
    /// 云端孤儿附件已勾选的 hash（重扫后按现存对象收敛）。
    cloud_unused_selected: HashSet<String>,
    /// 待确认删除的云端附件 hash（行内二次确认载荷；None = 无确认）。
    pending_clean_cloud: Option<Vec<String>>,
    /// 删除成功后自动重扫的提示（避免被扫描结果条数覆盖）。
    cloud_scan_note: Option<String>,
    /// 自动备份偏好（core `full_sync_backup_prefs.json`）。
    backup_prefs: Option<orbit_core::full_sync_backup::backup_prefs::BackupPrefs>,
    backup_time: Entity<InputState>,
    backup_time_prefill: Option<String>,
    /// 自动备份的周/月/年粒度与每小时分钟（core `schedule_*` 字段）。
    backup_weekday: u32,
    backup_month: u32,
    backup_day: Entity<InputState>,
    backup_day_prefill: Option<String>,
    backup_minute: Entity<InputState>,
    backup_minute_prefill: Option<String>,
    /// 子实体订阅（输入框变化 → 重绘导航过滤）。
    subscriptions: Vec<Subscription>,
    /// 宿主注入的库统计。
    stats: DataStats,
    /// 数据目录（用于「打开数据目录」与只读展示）。
    data_dir: PathBuf,
    /// 最近一次落盘失败的错误文案。
    error: Option<String>,
    /// 宿主注入的连接池（同步配置 / 备份列表需要）。
    pool: Option<SqlitePool>,
    /// 同步加密服务与当前激活配置（宿主注入同一单例，Data Key 跨页存活）。
    crypto: Option<SyncCryptoService>,
    engine: Option<orbit_core::cloud_sync::engine::SyncEngine>,
    record: Option<SyncConfigRecord>,
    sync_status: (bool, bool),
    /// 同步附加开关（Tauri 同步分区同字段）：自动同步 / 随改同步 / 跳过 TLS。
    auto_sync: bool,
    sync_on_change: bool,
    skip_tls_verify: bool,
    /// 同步超时秒数与会话令牌（令牌留空沿用已存值，不回显）。
    timeout_input: Entity<InputState>,
    session_input: Entity<InputState>,
    /// 读取到激活同步配置后，下一渲染帧把连接字段回填进输入框。
    sync_prefill_pending: bool,
    sync_message: Option<String>,
    /// 安全分区独立反馈（不再借用同步卡片提示位）。
    security_message: Option<String>,
    /// 主密码启用/清除完成后要求重启（展示「立即重启」）。
    security_restart_required: bool,
    /// 明文 HTTP 安全警告（保存成功后常驻；改用 https/断开时清除）。
    sync_warning: Option<String>,
    /// 手动同步在途：150ms 轮询 core 进度并刷新文案。
    sync_running: bool,
    /// 增量同步历史（最近 20 条）。
    sync_history: Vec<orbit_core::models::business::SyncHistory>,
    /// 当前同步密钥方案（None = 未设置；v1 存量设备可升级）。
    crypto_version: Option<String>,
    /// KeyMismatch 恢复浮层：打开状态、密码输入、结果文案与忙碌标记。
    recovery_open: bool,
    recovery_password: Entity<InputState>,
    recovery_message: Option<String>,
    recovery_busy: bool,
    /// 恢复浮层打开后首次渲染时把焦点交给密码框（异步回调里拿不到 Window）。
    recovery_focus_pending: bool,
    /// 设置页模态浮层（CSV 导入 / 同步恢复）的焦点陷阱容器句柄。
    overlay_focus: FocusHandle,
    /// CSV 导入浮层打开后首次渲染把焦点移入卡面。
    csv_import_focus_pending: bool,
    /// 全窗模态上一帧是否打开（用于过渡时记录/归还焦点）。
    overlay_was_open: bool,
    /// 模态打开前的焦点句柄（关闭后归还触发钮）。
    overlay_return_focus: Option<FocusHandle>,
    /// 模态打开期间的 App 级 Esc 拦截器（焦点在密码框时根层收不到 Esc）。
    overlay_interceptor: Option<Subscription>,
    /// 已选待导入的密钥包：(文件名, JSON 文本)。
    pending_bundle: Option<(String, String)>,
    /// 密钥包导入遇到本地元数据不一致时的「强制覆盖」待确认态。
    confirm_bundle_force: bool,
    /// 以本机为准重加密云端的破坏性确认态。
    confirm_rekey: bool,
    /// v1 → v2 升级的破坏性确认态。
    confirm_upgrade: bool,
    /// 破坏性确认冷静期起点（5s 内确认钮禁用；Tauri DangerousConfirmDialog 同口径）。
    confirm_hold_started: Option<std::time::Instant>,
    /// 修改同步密码的二段确认态（首次点击先进入 5 秒冷静期）。
    confirm_sync_change: bool,
    /// 修改同步密码：展开态与旧/新密码输入框。
    sync_change_open: bool,
    sync_old_password: Entity<InputState>,
    sync_new_password: Entity<InputState>,
    /// 断开云同步的行内确认态。
    confirm_disconnect: bool,
    /// 清除本机同步密码缓存的行内确认态（Tauri「忘记此设备的同步密码缓存」）。
    confirm_forget_cache: bool,
    /// 本地备份列表与恢复确认。
    backups: Vec<BackupEntry>,
    backups_loaded: bool,
    /// 云端备份列表（无云同步配置时为空）。
    cloud_backups: Vec<service::CloudBackupEntry>,
    cloud_backups_loaded: bool,
    /// 待确认的恢复（预览已解密，确认前不写库）。
    pending_restore: Option<PendingRestore>,
    /// 恢复写入进行中（时停：禁止重入，确认卡保留到完成）。
    restoring: bool,
    /// 恢复两段确认：第一段点「确认恢复」后进入 5 秒冷静期，第二段才写库。
    restore_armed: bool,
    restore_hold_started: Option<std::time::Instant>,
    /// schema 不一致时必须单独勾选「已知晓」才允许进入第二段。
    restore_schema_ack: bool,
    /// 待确认的明文导出（true = CSV，false = JSON）；确认前不写盘。
    pending_plaintext_export: Option<bool>,
    /// 同步配置表单（空白 = 沿用已存值；密码不回显）。
    engine_choice: String,
    endpoint_input: Entity<InputState>,
    bucket_input: Entity<InputState>,
    region_input: Entity<InputState>,
    username_input: Entity<InputState>,
    password_input: Entity<InputState>,
    base_path_input: Entity<InputState>,
    interval_input: Entity<InputState>,
    /// 同步密码 / 主密码输入。
    sync_password: Entity<InputState>,
    /// 首次设置同步密码的二次确认（Tauri `sync-section.tsx` 同口径）。
    sync_confirm_password: Entity<InputState>,
    old_password: Entity<InputState>,
    new_password: Entity<InputState>,
    confirm_password: Entity<InputState>,
    /// 清除主密码的校验输入与两段式确认态。
    clear_password: Entity<InputState>,
    confirm_setup_password: bool,
    confirm_clear_password: bool,
    // === 日历 / 模板 / 通知 / 诊断四区的 core 数据（每区首次进入时懒加载）===
    /// 日历：core 节假日元数据（上次更新/失败次数/自动更新开关）。
    holiday: Option<orbit_core::api::holiday_api::HolidayMeta>,
    holiday_loaded: bool,
    /// 已缓存节假日按年计数（设置页浏览 + 按年补写；年份倒序）。
    holiday_years: Vec<(i32, usize)>,
    /// 节假日逐日清单（list_holidays 原序；渲染时按年分组）。
    holiday_rows: Vec<orbit_core::api::holiday_api::HolidayInfo>,
    /// 展开的年份（默认最新年；同 Tauri `<details open={years[0]}>`）。
    holiday_expanded_year: Option<i32>,
    /// 范围补写进度（订阅 core 广播；终态保留到用户收起）。
    holiday_progress: Option<orbit_core::api::holiday_api::HolidayProgress>,
    /// 进度订阅任务（离页或重新开始范围补写时替换）。
    holiday_progress_task: Option<Task<()>>,
    /// 日历：内置节假日条目数（core 内置表，无网络）。
    holiday_builtin: usize,
    /// 日历：自选补写范围的起止年与进行中态（A19）。
    holiday_range_start: i32,
    holiday_range_end: i32,
    holiday_range_busy: bool,
    /// 模板：core `todo_templates` 列表。
    templates: Vec<orbit_core::models::business::TodoTemplate>,
    templates_loaded: bool,
    /// 通知：`notification_log` 最近 50 条。
    notifications: Vec<orbit_core::api::notification_log_api::NotificationLogRow>,
    notifications_loaded: bool,
    /// 诊断：core 诊断快照（库体积/表行数/墓碑/附件缓存）。
    diagnostics: Option<orbit_core::api::diagnostics_api::DiagnosticsSnapshot>,
    diagnostics_loaded: bool,
    /// 关于：检查更新的最近一次结果（None = 尚未检查；不做自动轮询）。
    /// 与「下载并安装」同源：均读 GPUI 独立清单 `latest-gpui.json`，
    /// `Ok(None)` = 清单可达且已最新（Tauri 的 `latest.json` 不参与本壳）。
    update_check: Option<Result<Option<crate::updater::DesktopUpdate>, String>>,
    update_checking: bool,
    /// 最近一次检查更新时间（毫秒；None = 尚未检查）。
    update_checked_at: Option<i64>,
    /// 关于：下载 / 安装更新进行中（禁用按钮，防重复触发）。
    update_downloading: bool,
    /// 关于：当前展开的更新日志版本下标（None = 全部收起）。
    changelog_open: Option<usize>,
    /// 四区共用的最近一次异步结果文案（成功/失败）。
    section_message: Option<String>,
}

impl SettingsPage {
    /// 创建设置页：载入本机设置、解析数据目录，默认停留在「外观」分区。
    pub fn new(
        handle: Handle,
        palette: PaletteId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut settings = settings::load();
        settings.font_size_level = settings.font_size_level.min(4);
        let data_dir = service::resolve_data_dir();
        let log_dir = service::resolve_log_dir(&data_dir);
        let log_files = service::list_log_files(&log_dir);
        let text = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let endpoint_input = text("https://dav.example.com/remote.php/dav", window, cx);
        let bucket_input = text("存储桶名称（S3）", window, cx);
        let region_input = text("区域，如 us-east-1", window, cx);
        let username_input = text("用户名 / Access Key", window, cx);
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("密码 / Secret Key（留空沿用）")
                .masked(true)
        });
        let base_path_input = text("云端根路径（默认 orbit）", window, cx);
        let interval_input = text("自动同步间隔（分钟，0=关闭）", window, cx);
        let timeout_input = text("超时秒数（默认 30）", window, cx);
        let session_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("会话令牌（留空沿用）")
                .masked(true)
        });
        let sync_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("同步密码（至少 6 位）")
                .masked(true)
        });
        let sync_confirm_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("再次输入同步密码")
                .masked(true)
        });
        let sync_old_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("当前同步密码")
                .masked(true)
        });
        let sync_new_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("新同步密码（至少 6 位）")
                .masked(true)
        });
        let old_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("当前主密码")
                .masked(true)
        });
        let new_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("新主密码（至少 4 位）")
                .masked(true)
        });
        let section_search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索设置…"));
        let section_search_sub = cx.subscribe_in(
            &section_search,
            window,
            |_this, _, _event: &InputEvent, _window, cx| cx.notify(),
        );
        // Esc：搜索非空时清空结果页（Argus `clear_section_search` 同口径）；
        // Input 自身会消费 Esc，必须用 App 级拦截器才能先于焦点链拿到。
        let search_interceptor = {
            let entity = cx.weak_entity();
            cx.intercept_keystrokes(move |event, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                let handled = entity
                    .update(cx, |this, cx| {
                        if this.section_search.read(cx).value().trim().is_empty() {
                            return false;
                        }
                        this.section_search
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if handled {
                    cx.stop_propagation();
                }
            })
        };
        let confirm_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("再次输入新主密码")
                .masked(true)
        });
        let recovery_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("加密云端的设备使用的同步密码")
                .masked(true)
        });
        let clear_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("当前主密码")
                .masked(true)
        });
        let digest_time = cx.new(|cx| InputState::new(window, cx).placeholder("HH:mm"));
        let initial_font_family = settings.font_family.clone();
        let font_family_input = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx).placeholder("系统默认（如 Microsoft YaHei UI）");
            if let Some(family) = initial_font_family.as_deref() {
                state.set_value(family, window, cx);
            }
            state
        });
        let font_family_sub = cx.subscribe_in(
            &font_family_input,
            window,
            |this, _input, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let value = this.font_family_input.read(cx).value().trim().to_string();
                    this.apply_font_family((!value.is_empty()).then_some(value), cx);
                }
            },
        );
        let backup_time = cx.new(|cx| InputState::new(window, cx).placeholder("HH:mm"));
        let backup_day = cx.new(|cx| InputState::new(window, cx).placeholder("1-28"));
        let backup_minute = cx.new(|cx| InputState::new(window, cx).placeholder("0-59"));
        let template_name = cx.new(|cx| InputState::new(window, cx).placeholder("模板名称"));
        let template_title = cx.new(|cx| InputState::new(window, cx).placeholder("任务标题"));
        let template_notes =
            cx.new(|cx| TextareaState::new(window, cx).placeholder("备注（可选）"));
        let template_due_offset =
            cx.new(|cx| InputState::new(window, cx).placeholder("截止偏移天数（可选）"));
        let template_subtasks =
            cx.new(|cx| TextareaState::new(window, cx).placeholder("子任务，每行一条（可选）"));
        let overlay_focus = cx.focus_handle();
        // 截图/验收钩子：直接展开同步恢复浮层，验证全窗模态遮罩与焦点陷阱。
        let start_recovery = std::env::var_os("ORBIT_START_SYNC_RECOVERY").is_some();
        let mut page = Self {
            service: handle,
            palette,
            settings,
            theme_editor: None,
            confirm_delete_theme: None,
            section: std::env::var("ORBIT_START_SETTINGS_SECTION")
                .ok()
                .and_then(|value| match value.as_str() {
                    "data" => Some(SettingsSection::Data),
                    "todo" => Some(SettingsSection::Todo),
                    "calendar" => Some(SettingsSection::Calendar),
                    "security" => Some(SettingsSection::Security),
                    "sync" => Some(SettingsSection::Sync),
                    "backup" => Some(SettingsSection::Backup),
                    "shortcuts" => Some(SettingsSection::Shortcuts),
                    "templates" => Some(SettingsSection::Templates),
                    "conflicts" => Some(SettingsSection::SyncConflicts),
                    "notifications" => Some(SettingsSection::Notifications),
                    "diagnostics" => Some(SettingsSection::Diagnostics),
                    "about" => Some(SettingsSection::About),
                    _ => None,
                })
                .unwrap_or(SettingsSection::Appearance),
            stats: DataStats::default(),
            data_dir,
            error: None,
            pool: None,
            crypto: None,
            engine: None,
            record: None,
            sync_status: (false, false),
            sync_message: None,
            security_message: None,
            security_restart_required: false,
            sync_warning: None,
            sync_running: false,
            sync_history: Vec::new(),
            sync_change_open: false,
            sync_old_password,
            sync_new_password,
            confirm_disconnect: false,
            confirm_forget_cache: false,
            crypto_version: None,
            recovery_open: start_recovery,
            recovery_password,
            recovery_message: None,
            recovery_busy: false,
            recovery_focus_pending: start_recovery,
            overlay_focus,
            csv_import_focus_pending: false,
            overlay_was_open: false,
            overlay_return_focus: None,
            overlay_interceptor: None,
            pending_bundle: None,
            confirm_bundle_force: false,
            confirm_rekey: false,
            confirm_upgrade: false,
            confirm_hold_started: None,
            confirm_sync_change: false,
            backups: Vec::new(),
            backups_loaded: false,
            cloud_backups: Vec::new(),
            cloud_backups_loaded: false,
            pending_restore: None,
            restoring: false,
            restore_armed: false,
            restore_hold_started: None,
            restore_schema_ack: false,
            pending_plaintext_export: None,
            engine_choice: "webdav".to_string(),
            endpoint_input,
            bucket_input,
            region_input,
            username_input,
            password_input,
            base_path_input,
            interval_input,
            timeout_input,
            session_input,
            sync_prefill_pending: false,
            auto_sync: true,
            sync_on_change: false,
            skip_tls_verify: false,
            sync_password,
            sync_confirm_password,
            old_password,
            new_password,
            confirm_password,
            clear_password,
            confirm_setup_password: false,
            confirm_clear_password: false,
            holiday: None,
            holiday_loaded: false,
            holiday_years: Vec::new(),
            holiday_builtin: orbit_core::api::holiday_api::builtin_holidays().len(),
            holiday_range_start: chrono::Datelike::year(&chrono::Local::now()).saturating_sub(1),
            holiday_range_end: chrono::Datelike::year(&chrono::Local::now()) + 1,
            holiday_range_busy: false,
            holiday_rows: Vec::new(),
            holiday_expanded_year: None,
            holiday_progress: None,
            holiday_progress_task: None,
            templates: Vec::new(),
            templates_loaded: false,
            notifications: Vec::new(),
            notifications_loaded: false,
            diagnostics: None,
            diagnostics_loaded: false,
            update_check: None,
            update_checking: false,
            update_checked_at: None,
            update_downloading: false,
            changelog_open: None,
            section_message: None,
            section_search,
            located: None,
            startup_hooks_pending: true,
            scroll: ScrollHandle::new(),
            cloud_unused_scroll: ScrollHandle::new(),
            backup_samples_scroll: ScrollHandle::new(),
            csv_import_scroll: ScrollHandle::new(),
            recovery_scroll: ScrollHandle::new(),
            unused_attachments: None,
            unused_selected: HashSet::new(),
            log_dir,
            log_files,
            #[cfg(debug_assertions)]
            dev_seed_busy: false,
            #[cfg(debug_assertions)]
            dev_seed_tasks: 1_200,
            #[cfg(debug_assertions)]
            dev_seed_confirm: None,
            #[cfg(debug_assertions)]
            dev_seed_hold_started: None,
            export_exclude_deleted: true,
            confirm_clean_unused: false,
            pending_unused: None,
            trash_retention: 30,
            todo_prefs_loaded: false,
            digest_enabled: false,
            digest_time,
            font_family_input,
            digest_preview: None,
            digest_prefill: None,
            template_editor_open: false,
            template_editing_id: None,
            template_name,
            template_title,
            template_notes,
            template_priority: 0,
            template_due_offset,
            template_subtasks,
            confirm_delete_template: None,
            csv_import_file: None,
            csv_import_preset: "orbit".into(),
            csv_import_preview: None,
            csv_import_busy: false,
            csv_job_id: None,
            csv_job: None,
            sync_ledger: None,
            sync_ledger_open: false,
            sync_ledger_loaded: false,
            sync_ledger_failed: false,
            sync_history_open: false,
            sync_history_scope: 0,
            sync_history_loading: false,
            diag_sync_busy: None,
            confirm_chunk_gc: false,
            chunk_gc_busy: false,
            mica: Some(crate::mica::collect()),
            confirm_maintenance: false,
            confirm_clear_notifications: false,
            cloud_unused: None,
            cloud_unused_busy: false,
            cloud_unused_selected: HashSet::new(),
            pending_clean_cloud: None,
            cloud_scan_note: None,
            backup_prefs: None,
            backup_time,
            backup_time_prefill: None,
            backup_weekday: 0,
            backup_month: 1,
            backup_day,
            backup_day_prefill: None,
            backup_minute,
            backup_minute_prefill: None,
            conflicts: Vec::new(),
            conflicts_loaded: false,
            conflicts_total: 0,
            conflicts_pending: 0,
            confirm_conflict: None,
            conflict_expanded: None,
            confirm_clear_conflicts: false,
            conflicts_pending_only: true,
            subscriptions: vec![section_search_sub, font_family_sub, search_interceptor],
        };
        // 验收钩子（只读环境变量，与 ORBIT_START_* 同族）：
        // 让截图批采能展开同步账本/自定义主题编辑器。
        if std::env::var_os("ORBIT_START_SYNC_LEDGER").is_some() {
            page.sync_ledger_open = true;
        }
        if std::env::var_os("ORBIT_START_THEME_EDITOR").is_some() {
            page.open_theme_editor(None, window, cx);
        }
        page
    }

    /// 宿主在启动成功后注入连接池与同步单例。
    /// 宿主数据换代后失效懒加载：下次进入分区重拉（展示当前数据直到切换）。
    pub fn invalidate(&mut self) {
        self.templates_loaded = false;
        self.holiday_loaded = false;
        self.notifications_loaded = false;
        self.backups_loaded = false;
        self.cloud_backups_loaded = false;
        self.conflicts_loaded = false;
        self.todo_prefs_loaded = false;
        self.sync_ledger_loaded = false;
        self.diagnostics_loaded = false;
    }

    /// 离开设置页时释放大列表（模板/备份/冲突/通知/日志/节假日），
    /// 懒加载标志一并失效，下次进入对应分区自动重拉。
    pub fn release_lists(&mut self) {
        self.invalidate();
        self.templates.clear();
        self.backups.clear();
        self.cloud_backups.clear();
        self.conflicts.clear();
        self.notifications.clear();
        self.log_files.clear();
        self.holiday = None;
        self.holiday_years.clear();
        self.holiday_rows.clear();
        self.holiday_expanded_year = None;
        self.holiday_progress = None;
        self.holiday_progress_task = None;
        self.unused_attachments = None;
    }

    pub fn set_pool(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.refresh_sync(cx);
        // 冲突计数徽标要求进设置即知道待处理数：无条件预载一次（幂等）。
        self.load_conflicts(cx);
        // 直接用 `ORBIT_START_SETTINGS_SECTION` 打开非默认分区时，首次进入
        // 不会走 `select_section`；这里补一次与点击相同的懒加载。
        match self.section {
            SettingsSection::Data | SettingsSection::Todo => self.load_todo_prefs(cx),
            SettingsSection::Calendar => self.load_holidays(cx),
            SettingsSection::Templates => self.load_templates(cx),
            SettingsSection::SyncConflicts => self.load_conflicts(cx),
            SettingsSection::Notifications => self.load_notifications(cx),
            SettingsSection::Diagnostics => {
                self.load_diagnostics(cx);
                self.refresh_mica(cx);
            }
            SettingsSection::Backup => self.load_backups(cx),
            _ => {}
        }
        self.maybe_load_ledger(cx);
    }

    /// 账本已在 UI 展开且引擎就绪时补拉一次（截图钩子 / 先开设置页再注入引擎）。
    fn maybe_load_ledger(&mut self, cx: &mut Context<Self>) {
        if self.sync_ledger_open && self.engine.is_some() && !self.sync_ledger_loaded {
            self.load_sync_ledger(cx);
        }
    }

    /// 注入同步加密服务（同一进程单例）与引擎（「立即同步」用）。
    pub fn set_sync_crypto(
        &mut self,
        crypto: SyncCryptoService,
        engine: orbit_core::cloud_sync::engine::SyncEngine,
        cx: &mut Context<Self>,
    ) {
        self.sync_status = service::sync_crypto_status(&crypto);
        self.crypto_version = service::sync_crypto_meta_version(&crypto).ok().flatten();
        self.crypto = Some(crypto);
        self.engine = Some(engine);
        self.maybe_load_ledger(cx);
        cx.notify();
    }

    /// 重新从磁盘载入设置（设置文件被外部改动后由宿主调用）。
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.settings = settings::load();
        self.settings.font_size_level = self.settings.font_size_level.min(4);
        cx.notify();
    }

    /// 宿主注入库统计（任务 / 项目 / 标签），用于数据分区只读展示。
    pub fn set_stats(&mut self, stats: DataStats, cx: &mut Context<Self>) {
        self.stats = stats;
        cx.notify();
    }

    /// 请求关闭设置页：只发事件，是否真的关闭由宿主决定。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(SettingsEvent::Closed);
    }

    /// 宿主从「关于」页跳转到设置·关于与更新分区。
    pub fn open_about_section(&mut self, cx: &mut Context<Self>) {
        self.section = SettingsSection::About;
        self.section_message = None;
        cx.notify();
    }

    /// 宿主从标题栏进入同步分区。
    pub fn open_sync_section(&mut self, cx: &mut Context<Self>) {
        self.select_section(SettingsSection::Sync, cx);
    }

    /// 宿主直达任意设置分区（命令面板「设置分区」命令）。
    pub fn open_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        self.select_section(section, cx);
    }

    /// 当前分区。
    pub fn section(&self) -> SettingsSection {
        self.section
    }

    /// 清空设置搜索框（结果页「清空」按钮与 Esc 共用）。
    fn clear_section_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.section_search
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 深链定位设置项（Argus `locate_setting` 同口径）：切到分区、清空搜索，
    /// 并让目标行在 1.8 秒内从强调色缓出回卡片色。
    fn locate_setting(
        &mut self,
        section_index: u8,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(section) = SettingsSection::ALL.get(section_index as usize).copied() else {
            return;
        };
        self.select_section(section, cx);
        self.section_search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.scroll
            .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
        self.located = Some((title.to_string(), std::time::Instant::now()));
        // 即使原本就在目标分区（select_section 不触发重绘），也要开帧动画。
        cx.notify();
    }

    /// 设置搜索结果页（Argus `section_search` 同口径）：按分区分组列出命中项，
    /// 点一行切到该分区并定位高亮目标行；空结果给清空入口。
    fn search_results(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let query = self.section_search.read(cx).value().trim().to_string();
        let hits = search_settings(&query);
        let mut out = div().flex().flex_col().w_full().gap(px(SPACE_XL)).child(
            div()
                .flex()
                .items_center()
                .w_full()
                .gap(px(SPACE_MD))
                .child(widgets::icon(icons::SEARCH, ICON_LG, p.accent))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(format!("搜索设置「{query}」")),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.muted)
                        .child(format!("{} 项匹配", hits.len())),
                )
                .child(
                    widgets::button(p, "settings-search-clear", "清空", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.clear_section_search(window, cx)
                        })),
                ),
        );
        if hits.is_empty() {
            return out
                .child(
                    widgets::card(p).child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .w_full()
                            .py(px(SPACE_XXXL))
                            .gap(px(SPACE_MD))
                            .child(widgets::icon(icons::SEARCH, SPACE_XXXL, p.faint))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child(format!("没有找到与「{query}」匹配的设置")),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("换个关键词，或清空搜索回到当前分区"),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "settings-search-empty-clear",
                                    "清空搜索",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.clear_section_search(window, cx)
                                    },
                                )),
                            ),
                    ),
                )
                .into_any_element();
        }
        for section_index in 0..SETTINGS_SECTIONS.len() as u8 {
            let titles: Vec<&'static str> = hits
                .iter()
                .filter(|(section, _)| *section == section_index)
                .map(|(_, title)| *title)
                .collect();
            if titles.is_empty() {
                continue;
            }
            let count = titles.len();
            let mut body = div().flex().flex_col().w_full();
            for (index, title) in titles.into_iter().enumerate() {
                let (icon, description) = setting_meta(title);
                let last = index + 1 == count;
                let hit = row_frame(p, last)
                    .id(SharedString::from(format!(
                        "settings-hit-{section_index}-{title}"
                    )))
                    .role(Role::Button)
                    .aria_label(title)
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.locate_setting(section_index, title, window, cx);
                    }))
                    .child(
                        div()
                            .w(px(ICON_XL))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(widgets::icon(icon, ICON_XL, p.ink)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child(title),
                            )
                            .when_some(description, |column, description| {
                                column.child(
                                    div()
                                        .truncate()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(p.muted)
                                        .child(description),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(SETTINGS_SECTIONS[section_index as usize]),
                    );
                body = body.child(hit);
            }
            out = out.child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(SPACE_XS))
                    .child(
                        div()
                            .px(px(SPACE_XS))
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.muted)
                            .child(SETTINGS_SECTIONS[section_index as usize]),
                    )
                    .child(widgets::card(p).child(body)),
            );
        }
        out.into_any_element()
    }

    /// 切分区。
    fn select_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        if self.section != section {
            self.section = section;
            self.section_message = None;
            self.located = None;
            // 离开分区时丢弃未完成的破坏性确认（含冷静期），避免跨区残留。
            self.confirm_hold_started = None;
            self.confirm_clean_unused = false;
            self.pending_clean_cloud = None;
            self.confirm_chunk_gc = false;
            self.confirm_sync_change = false;
            if matches!(section, SettingsSection::Sync | SettingsSection::Backup) {
                self.refresh_sync(cx);
                if section == SettingsSection::Backup {
                    self.load_backups(cx);
                }
            }
            match section {
                SettingsSection::Data | SettingsSection::Todo => self.load_todo_prefs(cx),
                SettingsSection::Calendar => self.load_holidays(cx),
                SettingsSection::Templates => self.load_templates(cx),
                SettingsSection::SyncConflicts => self.load_conflicts(cx),
                SettingsSection::Notifications => self.load_notifications(cx),
                SettingsSection::Diagnostics => {
                    self.load_diagnostics(cx);
                    self.refresh_mica(cx);
                }
                _ => {}
            }
            cx.notify();
        }
    }

    /// 日历分区数据：core 节假日元数据（只读；自动更新开关在卡内切换）。
    fn load_holidays(&mut self, cx: &mut Context<Self>) {
        if self.holiday_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.holiday_loaded = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    let meta = orbit_core::api::holiday_api::holiday_meta(&pool)
                        .await
                        .map_err(|e| e.to_string())?;
                    let rows = orbit_core::api::holiday_api::list_holidays(&pool)
                        .await
                        .map_err(|e| e.to_string())?;
                    let mut years: std::collections::BTreeMap<i32, usize> =
                        std::collections::BTreeMap::new();
                    for row in &rows {
                        *years.entry(row.year).or_insert(0) += 1;
                    }
                    let years: Vec<(i32, usize)> = years.into_iter().rev().collect();
                    Ok::<_, String>((meta, years, rows))
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok((meta, years, rows)) => {
                        this.holiday = Some(meta);
                        this.holiday_years = years;
                        this.holiday_rows = rows;
                        // 默认展开最新年（与 Tauri 首个 `<details open>` 同口径）。
                        this.holiday_expanded_year =
                            this.holiday_years.first().map(|(year, _)| *year);
                    }
                    Err(error) => {
                        this.holiday_loaded = false;
                        this.section_message = Some(format!("读取节假日元数据失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 按年补写节假日（Tauri 「更新该年」同语义）。
    fn fetch_holiday_year_now(&mut self, year: i32, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.section_message = Some(format!("正在更新 {year} 年节假日…"));
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::fetch_holiday_year(&pool, year)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(outcome) => {
                        this.holiday = Some(outcome.meta);
                        this.section_message =
                            Some(format!("{year} 年节假日已更新：{} 天", outcome.row_count));
                        this.holiday_loaded = false;
                        this.load_holidays(cx);
                    }
                    Err(error) => {
                        this.section_message = Some(format!("更新 {year} 年失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 范围补写节假日（去年–今年–明年；core 并发 4 / 串行落库，Tauri `holiday_fetch_range` 同口径）。
    fn fetch_holiday_range_now(&mut self, start: i32, end: i32, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        // A19：提交前统一 min/max 排序（Tauri calendar-section 同口径）。
        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        self.holiday_range_busy = true;
        self.holiday_progress = None;
        self.section_message = Some(format!("正在更新 {start}–{end} 年节假日…"));
        cx.notify();
        // 先订阅再发起补写：广播在接收端创建后即缓冲，Starting 不会丢。
        let mut progress_rx = orbit_core::api::holiday_api::subscribe_holiday_progress();
        self.holiday_progress_task = Some(cx.spawn(async move |this, cx| {
            use orbit_core::api::holiday_api::HolidayProgress;
            while let Ok(progress) = progress_rx.recv().await {
                let terminal = matches!(
                    progress,
                    HolidayProgress::Done { .. } | HolidayProgress::Error { .. }
                );
                this.update(cx, |this, cx| {
                    this.holiday_progress = Some(progress);
                    cx.notify();
                })
                .ok();
                if terminal {
                    break;
                }
            }
        }));
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::fetch_holiday_range(&pool, start, end)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.holiday_range_busy = false;
                match result {
                    Ok(summary) => {
                        this.section_message = Some(format!(
                            "{start}–{end} 年节假日更新完成：成功 {} 年，无数据 {} 年，失败 {} 年{}",
                            summary.ok,
                            summary.empty,
                            summary.failed,
                            if summary.cancelled { "（已取消）" } else { "" }
                        ));
                        this.holiday_loaded = false;
                        this.load_holidays(cx);
                    }
                    Err(error) => {
                        this.section_message =
                            Some(format!("更新 {start}–{end} 年失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A19：取消进行中的范围补写（core 级取消；已落库年份保留）。
    fn cancel_holiday_range(&mut self, cx: &mut Context<Self>) {
        orbit_core::api::holiday_api::cancel_holiday_range_fetch();
        self.section_message = Some("正在取消范围补写…".into());
        cx.notify();
    }

    /// A19：起止年选择。
    fn set_holiday_range_start(&mut self, year: i32, cx: &mut Context<Self>) {
        self.holiday_range_start = year;
        cx.notify();
    }

    fn set_holiday_range_end(&mut self, year: i32, cx: &mut Context<Self>) {
        self.holiday_range_end = year;
        cx.notify();
    }

    /// 立即拉取节假日（与日历工具栏「更新节假日」同一 core 入口）。
    fn update_holidays_now(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.section_message = Some("正在更新节假日…".into());
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::update_holidays(&pool)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(meta) => {
                        this.holiday = Some(meta);
                        this.section_message = Some("节假日已更新".into());
                    }
                    Err(error) => this.section_message = Some(format!("更新失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开自动更新开关后写回 core（保持「是否该自动更新」的既有判据）。
    fn set_holiday_auto(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(meta) = self.holiday.as_mut() {
            meta.auto_enabled = enabled;
        }
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::set_holiday_auto_enabled(&pool, enabled)
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.section_message = Some(format!("保存自动更新开关失败：{error}"));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 模板分区数据：core `todo_templates` 列表。
    fn load_templates(&mut self, cx: &mut Context<Self>) {
        if self.templates_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.templates_loaded = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    orbit_core::api::template_api::list_templates(&pool)
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(list) => this.templates = list,
                    Err(error) => {
                        this.templates_loaded = false;
                        this.section_message = Some(format!("读取模板失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 删除模板（core 软删；确认由卡内两段式按钮承担）。
    fn delete_template(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::template_api::delete_template(&pool, id)
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.templates.retain(|template| template.id != id);
                        this.confirm_delete_template = None;
                        this.section_message = Some("模板已删除".into());
                        cx.emit(SettingsEvent::DataChanged);
                    }
                    Err(error) => this.section_message = Some(format!("删除模板失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 待办分区懒加载：回收站保留档位 + 每日摘要偏好（都存 core `cfg_kv`）。
    fn load_todo_prefs(&mut self, cx: &mut Context<Self>) {
        if self.todo_prefs_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.todo_prefs_loaded = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let retention = {
                let pool = pool.clone();
                handle
                    .spawn(async move { service::trash_retention_days(&pool).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
            };
            let pool_summary = pool.clone();
            let digest = handle
                .spawn(async move { service::digest_prefs(&pool).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let summary = handle
                .spawn(async move {
                    orbit_core::api::digest_api::digest_summary(
                        &pool_summary,
                        chrono::Local::now().timestamp_millis(),
                    )
                    .await
                    .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.digest_preview = summary.ok();
                match retention {
                    Ok(days) => this.trash_retention = days,
                    Err(error) => {
                        this.section_message = Some(format!("读取回收站策略失败：{error}"))
                    }
                }
                match digest {
                    Ok(prefs) => {
                        this.digest_enabled = prefs.enabled;
                        this.digest_prefill = Some(orbit_core::api::digest_api::format_hhmm(
                            prefs.hour,
                            prefs.minute,
                        ));
                    }
                    Err(error) => this.section_message = Some(format!("读取摘要偏好失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 设置回收站保留天数（core 强校验 0/7/30/90）。
    fn set_trash_retention(&mut self, days: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.trash_retention = days;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_trash_retention_days(&pool, days).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.section_message = Some(if days == 0 {
                            "回收站已设为永久保留".into()
                        } else {
                            format!("回收站保留时间已设为 {days} 天")
                        });
                    }
                    Err(error) => {
                        this.section_message = Some(format!("保存回收站策略失败：{error}"))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 保存每日摘要偏好（开关 + HH:mm）；时刻非法时不落库。
    fn save_digest_prefs(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let raw = self.digest_time.read(cx).value().to_string();
        let Some((hour, minute)) = orbit_core::api::digest_api::parse_hhmm(&raw) else {
            self.section_message = Some("摘要时刻格式应为 HH:mm（如 09:00）".into());
            cx.notify();
            return;
        };
        let enabled = self.digest_enabled;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_digest_prefs(&pool, enabled, hour, minute).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.section_message = Some(if enabled {
                            format!(
                                "已开启每日摘要提醒（每天 {}）",
                                orbit_core::api::digest_api::format_hhmm(hour, minute)
                            )
                        } else {
                            "已关闭每日摘要提醒".into()
                        });
                    }
                    Err(error) => this.section_message = Some(format!("保存摘要偏好失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开模板编辑器；`id = None` 表示新建。
    fn open_template_editor(
        &mut self,
        id: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.template_editor_open = true;
        self.template_editing_id = id;
        self.template_priority = 0;
        let mut name = String::new();
        let mut title = String::new();
        let mut notes = String::new();
        let mut due_offset = String::new();
        let mut subtasks = String::new();
        if let Some(id) = id {
            let Some(template) = self.templates.iter().find(|template| template.id == id) else {
                return;
            };
            name = template.name.clone();
            let Ok(payload) = serde_json::from_str::<serde_json::Value>(&template.payload) else {
                self.section_message =
                    Some("模板内容已损坏，为避免空白覆盖已禁止编辑；请删除后重建".into());
                self.template_editor_open = false;
                cx.notify();
                return;
            };
            let Some(object) = payload.as_object() else {
                self.section_message =
                    Some("模板内容已损坏，为避免空白覆盖已禁止编辑；请删除后重建".into());
                self.template_editor_open = false;
                cx.notify();
                return;
            };
            title = object
                .get("title")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            notes = object
                .get("notes")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string();
            self.template_priority = object
                .get("priority")
                .and_then(|value| value.as_i64())
                .unwrap_or(0)
                .clamp(0, 5) as i32;
            due_offset = object
                .get("due_offset_days")
                .and_then(|value| value.as_i64())
                .map(|value| value.to_string())
                .unwrap_or_default();
            if let Some(items) = object.get("subtasks").and_then(|value| value.as_array()) {
                subtasks = items
                    .iter()
                    .filter_map(|item| item.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
            }
        }
        self.template_name
            .update(cx, |state, cx| state.set_value(&name, window, cx));
        self.template_title
            .update(cx, |state, cx| state.set_value(&title, window, cx));
        self.template_notes
            .update(cx, |state, cx| state.set_value(&notes, window, cx));
        self.template_due_offset
            .update(cx, |state, cx| state.set_value(&due_offset, window, cx));
        self.template_subtasks
            .update(cx, |state, cx| state.set_value(&subtasks, window, cx));
        let handle = self.template_name.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 关闭模板编辑器并清空确认态。
    fn close_template_editor(&mut self, cx: &mut Context<Self>) {
        self.template_editor_open = false;
        self.template_editing_id = None;
        cx.notify();
    }

    /// 保存模板（只存有值字段，与 Tauri `draftToPayload` 同口径）。
    fn save_template(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let name = self.template_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.section_message = Some("模板名称不能为空".into());
            cx.notify();
            return;
        }
        let payload = match build_template_payload_json(
            &self.template_title.read(cx).value(),
            &self.template_notes.read(cx).value(),
            self.template_priority,
            &self.template_due_offset.read(cx).value(),
            &self.template_subtasks.read(cx).value(),
        ) {
            Ok(payload) => payload,
            Err(error) => {
                self.section_message = Some(error);
                cx.notify();
                return;
            }
        };
        let editing = self.template_editing_id;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = match editing {
                Some(id) => handle
                    .spawn(async move { service::update_template(&pool, id, name, payload).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string())),
                None => handle
                    .spawn(async move { service::create_template(&pool, name, payload).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string())),
            };
            this.update(cx, |this, cx| {
                match result {
                    Ok(template) => {
                        if let Some(index) = this
                            .templates
                            .iter()
                            .position(|existing| existing.id == template.id)
                        {
                            this.templates[index] = template;
                        } else {
                            this.templates.push(template);
                        }
                        this.templates.sort_by_key(|template| template.sort_order);
                        this.template_editor_open = false;
                        this.template_editing_id = None;
                        this.section_message = Some("模板已保存".into());
                        cx.emit(SettingsEvent::DataChanged);
                    }
                    Err(error) => this.section_message = Some(format!("保存模板失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 明文导出 JSON / CSV：先选保存路径，再在后台读库并写文件。
    fn export_plaintext(&mut self, csv: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let extension = if csv { "csv" } else { "json" };
        let default_name = format!(
            "orbit-export-{}.{extension}",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter(extension.to_uppercase(), &[extension])
            .save_file()
        else {
            return;
        };
        let handle = self.service.clone();
        let label = extension.to_uppercase();
        let write_path = path.clone();
        let exclude_deleted = self.export_exclude_deleted;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let result = service::export_plaintext(&pool, csv, exclude_deleted).await?;
                    std::fs::write(&write_path, &result.content)
                        .map_err(|error| format!("写入导出文件失败：{error}"))?;
                    Ok::<_, String>((result.table_counts, result.content.len()))
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok((counts, bytes)) => {
                        let rows: usize = counts.values().sum();
                        this.section_message = Some(format!(
                            "{label} 已导出：{rows} 行 / {bytes} 字节 → {}",
                            path.display()
                        ));
                    }
                    Err(error) => this.section_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 导出 ICS（VTODO 日历）：先选保存路径，再在后台生成内容并写文件。
    fn export_ics(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!(
                "orbit-{}.ics",
                chrono::Local::now().format("%Y-%m-%d")
            ))
            .add_filter("ICS", &["ics"])
            .save_file()
        else {
            return;
        };
        let handle = self.service.clone();
        let write_path = path.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let (content, _suggested, _len) = service::export_ics(&pool).await?;
                    std::fs::write(&write_path, &content)
                        .map_err(|error| format!("写入 ICS 文件失败：{error}"))?;
                    Ok::<_, String>(content.len())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(bytes) => {
                        this.section_message =
                            Some(format!("ICS 已导出：{bytes} 字节 → {}", path.display()));
                    }
                    Err(error) => this.section_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 选择 CSV 文件并解析预览（不写库）。
    fn pick_csv_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV / ICS", &["csv", "ics"])
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "导入文件".to_string());
        // 先按 stat 体积预检再读文本：超大文件直接拒绝，避免整份读入内存后才发现超限
        // （与 Tauri sync-section 的 csv_import_limits 预检同口径）。
        if let Ok(metadata) = std::fs::metadata(&path)
            && let Err(error) =
                orbit_core::api::csv_import_api::check_import_bytes(metadata.len() as usize)
        {
            self.section_message = Some(format!("文件超过导入上限：{error}"));
            cx.notify();
            return;
        }
        let content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) => {
                self.section_message = Some(format!("读取 CSV 失败：{error}"));
                cx.notify();
                return;
            }
        };
        if let Err(error) = orbit_core::api::csv_import_api::check_import_bytes(content.len()) {
            self.section_message = Some(format!("文件超过导入上限：{error}"));
            cx.notify();
            return;
        }
        self.csv_import_preset = if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            "ics".to_string()
        } else {
            "orbit".to_string()
        };
        self.csv_job = None;
        self.csv_job_id = None;
        self.csv_import_file = Some((name, content));
        self.csv_import_focus_pending = true;
        self.repreview_csv(cx);
    }

    /// 按当前预设重新解析预览。
    fn repreview_csv(&mut self, cx: &mut Context<Self>) {
        let Some((_, content)) = self.csv_import_file.clone() else {
            return;
        };
        let preset = self.csv_import_preset.clone();
        let handle = self.service.clone();
        self.csv_job = None;
        self.csv_job_id = None;
        self.csv_import_busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::preview_csv_import(&content, &preset).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.csv_import_busy = false;
                match result {
                    Ok(preview) => this.csv_import_preview = Some(preview),
                    Err(error) => {
                        this.csv_import_preview = None;
                        this.section_message = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 执行 CSV 导入（确认后）：启动可取消任务，150ms 轮询行级进度。
    fn execute_csv_import(&mut self, cx: &mut Context<Self>) {
        let (Some(pool), Some((name, content))) = (self.pool.clone(), self.csv_import_file.clone())
        else {
            return;
        };
        let preset = self.csv_import_preset.clone();
        let handle = self.service.clone();
        self.csv_import_busy = true;
        self.csv_job = None;
        cx.spawn(async move |this, cx| {
            let started = handle
                .spawn(async move {
                    orbit_core::api::csv_import_api::start_csv_import_job(pool, content, preset)
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, move |this, cx| {
                match started {
                    Ok(job_id) => {
                        this.csv_job_id = Some(job_id.clone());
                        this.section_message = Some(format!("正在导入「{name}」…"));
                        this.poll_csv_job(job_id, cx);
                    }
                    Err(error) => {
                        this.csv_import_busy = false;
                        this.section_message = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 轮询导入任务；终态后清理任务条目并关闭预览。
    fn poll_csv_job(&mut self, job_id: String, cx: &mut Context<Self>) {
        let poll_id = job_id.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let status = orbit_core::api::csv_import_api::csv_import_job_status(&job_id);
                let keep_polling = this
                    .update(cx, |this, cx| {
                        // 预览被手动关闭/换了一次导入：停止旧任务轮询（任务本身继续写库）。
                        if this.csv_job_id.as_deref() != Some(poll_id.as_str()) {
                            return false;
                        }
                        match status {
                            Ok(status) => {
                                let finished = status.finished;
                                this.csv_job = Some(status.clone());
                                if finished {
                                    this.finish_csv_job(status, cx);
                                }
                                !finished
                            }
                            Err(error) => {
                                this.csv_import_busy = false;
                                this.csv_job_id = None;
                                this.csv_job = None;
                                this.section_message = Some(error.to_string());
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !keep_polling {
                    orbit_core::api::csv_import_api::csv_import_job_drop(&job_id);
                    break;
                }
            }
        })
        .detach();
    }

    /// 导入终态：统计/取消/失败三种文案；成功或取消都关闭预览并刷新宿主。
    fn finish_csv_job(
        &mut self,
        status: orbit_core::api::csv_import_api::ImportJobStatus,
        cx: &mut Context<Self>,
    ) {
        self.csv_import_busy = false;
        self.csv_job_id = None;
        self.csv_job = None;
        let name = self
            .csv_import_file
            .as_ref()
            .map(|(name, _)| name.clone())
            .unwrap_or_else(|| "CSV".to_string());
        if status.cancelled {
            self.csv_import_file = None;
            self.csv_import_preview = None;
            self.section_message = Some(format!(
                "已取消「{name}」导入：已处理 {} 行（已写入的行保留）",
                status.processed
            ));
            cx.emit(SettingsEvent::DataChanged);
        } else if let Some(error) = status.error {
            // 失败关闭预览，把错误落到设置分区文案，重新选文件即可重试。
            self.csv_import_file = None;
            self.csv_import_preview = None;
            self.section_message = Some(format!("「{name}」导入失败：{error}"));
        } else if let Some(stats) = status.stats {
            self.csv_import_file = None;
            self.csv_import_preview = None;
            self.section_message = Some(format!(
                "「{name}」导入完成：成功 {} / 跳过 {} / 失败 {}",
                stats.success, stats.skipped, stats.failed
            ));
            cx.emit(SettingsEvent::DataChanged);
        } else {
            self.section_message = Some(format!("「{name}」导入结束（无统计）"));
        }
        cx.notify();
    }

    /// 请求取消导入任务（行边界生效，已写入的行保留）。
    fn cancel_csv_job(&mut self, cx: &mut Context<Self>) {
        let Some(job_id) = self.csv_job_id.clone() else {
            return;
        };
        match orbit_core::api::csv_import_api::csv_import_job_cancel(&job_id) {
            Ok(()) => {
                self.section_message = Some("已请求取消，当前行写完后停止".into());
            }
            Err(error) => self.section_message = Some(format!("取消失败：{error}")),
        }
        cx.notify();
    }

    /// 设置页模态浮层是否打开（根层据此阻断全局快捷键并渲染全窗遮罩）。
    pub fn overlay_open(&self) -> bool {
        self.recovery_open || self.csv_import_file.is_some()
    }

    /// 根级渲染设置页模态浮层（同步恢复 / CSV 导入预览）。
    ///
    /// 浮层挂在 OrbitApp 根节点而非设置页子树内：遮罩覆盖标题栏/侧栏/状态栏，
    /// 与 Tauri 的 Dialog portal 全窗模态一致。返回 None 时根节点不产生额外节点。
    pub fn root_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.overlay_open() {
            if self.overlay_was_open {
                self.overlay_was_open = false;
                self.overlay_interceptor = None;
                if let Some(handle) = self.overlay_return_focus.take() {
                    window.focus(&handle, cx);
                }
            }
            return None;
        }
        if !self.overlay_was_open {
            self.overlay_was_open = true;
            self.overlay_return_focus = window.focused(cx);
        }
        // 焦点在恢复密码框时 Input 的 Esc 绑定可能吞掉事件；用 App 级拦截器
        // 保证 Esc 在任意焦点下都先关闭模态（与搜索/命令面板同口径）。
        if self.overlay_interceptor.is_none() {
            let this = cx.weak_entity();
            self.overlay_interceptor = Some(cx.intercept_keystrokes(move |event, _window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                let handled = this
                    .update(&mut *cx, |this, cx| {
                        if !this.overlay_open() {
                            return false;
                        }
                        this.dismiss_overlay(cx);
                        true
                    })
                    .unwrap_or(false);
                if handled {
                    cx.stop_propagation();
                }
            }));
        }
        if self.recovery_focus_pending && self.recovery_open {
            self.recovery_focus_pending = false;
            let handle = self.recovery_password.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
        if self.csv_import_focus_pending && self.csv_import_file.is_some() {
            self.csv_import_focus_pending = false;
            let handle = self.overlay_focus.clone();
            window.focus(&handle, cx);
        }
        let palette = Palette::current(cx);
        let recovery = self.recovery_overlay(&palette, cx);
        let csv_import = self.csv_import_overlay(&palette, window, cx);
        match (recovery, csv_import) {
            (Some(recovery), Some(csv_import)) => Some(
                div()
                    .absolute()
                    .inset_0()
                    .child(recovery)
                    .child(csv_import)
                    .into_any_element(),
            ),
            (Some(recovery), None) => Some(recovery),
            (None, Some(csv_import)) => Some(csv_import),
            (None, None) => None,
        }
    }

    /// 关闭设置页瞬态弹层（同步恢复 / CSV 导入预览）；返回是否消费本次 Esc。
    ///
    /// 根层 Esc 兜底调用；忙碌态（导入/恢复在途）不关闭，避免中断写入。
    pub fn dismiss_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        if self.recovery_open {
            if !self.recovery_busy {
                self.close_recovery(cx);
            }
            return true;
        }
        if self.csv_import_file.is_some() {
            if self.csv_job.as_ref().is_none_or(|job| job.finished) {
                self.cancel_csv_import(cx);
            }
            return true;
        }
        false
    }

    /// 关闭 CSV 导入预览。
    fn cancel_csv_import(&mut self, cx: &mut Context<Self>) {
        self.csv_import_file = None;
        self.csv_import_preview = None;
        self.csv_import_busy = false;
        self.csv_job = None;
        self.csv_job_id = None;
        cx.notify();
    }

    /// 数据库维护（附件 GC + 日志 TTL + ANALYZE + VACUUM）。
    fn run_maintenance(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.confirm_maintenance = false;
        self.section_message = Some("数据库维护中…".into());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::db_maintenance(&pool, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(result) => {
                        this.section_message = Some(format!(
                            "维护完成：回收 {} 页 / 清理附件 {} 个 / 日志 {} 行 / WAL {} 字节",
                            result.pages_reclaimed,
                            result.attachments_cleaned,
                            result.log_rows_pruned,
                            result.wal_bytes_after_checkpoint
                        ));
                    }
                    Err(error) => this.section_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 扫描云端孤儿附件（需已解锁同步密码）。
    fn scan_cloud_unused(&mut self, cx: &mut Context<Self>) {
        let (Some(engine), Some(record)) = (self.engine.clone(), self.record.clone()) else {
            self.section_message = Some("请先在同步分区保存云同步配置".into());
            cx.notify();
            return;
        };
        let handle = self.service.clone();
        // 删除成功后自动重扫：把删除摘要留到本次扫描返回，避免被「N 个」覆盖。
        let note = self.cloud_scan_note.take();
        self.cloud_unused_busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::cloud_unused_scan(&engine, &record).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.cloud_unused_busy = false;
                match result {
                    Ok(result) => {
                        this.section_message =
                            Some(note.unwrap_or_else(|| {
                                format!("云端孤儿附件：{} 个", result.items.len())
                            }));
                        this.cloud_unused = Some(result);
                        this.cloud_unused_selected.clear();
                        this.pending_clean_cloud = None;
                    }
                    Err(error) => {
                        this.section_message = Some(match note {
                            Some(note) => format!("{note}；重新扫描失败：{error}"),
                            None => error,
                        });
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 勾选/取消一个云端孤儿附件。
    fn toggle_cloud_unused_selection(&mut self, hash: &str, cx: &mut Context<Self>) {
        if self.cloud_unused_selected.contains(hash) {
            self.cloud_unused_selected.remove(hash);
        } else {
            self.cloud_unused_selected.insert(hash.to_string());
        }
        cx.notify();
    }

    /// 全选/取消全选云端孤儿附件。
    fn select_all_cloud_unused(&mut self, cx: &mut Context<Self>) {
        let items: Vec<(String, u64)> = self
            .cloud_unused
            .as_ref()
            .map(|scan| {
                scan.items
                    .iter()
                    .map(|item| {
                        (
                            item.hash.clone(),
                            crate::logic::cloud_item_bytes(item.cipher_bytes, item.size_bytes),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.cloud_unused_selected =
            crate::logic::cloud_toggle_all(&items, &self.cloud_unused_selected);
        cx.notify();
    }

    /// 是否已全选云端孤儿附件（空清单视为未全选）。
    fn cloud_unused_all_selected(&self) -> bool {
        self.cloud_unused.as_ref().is_some_and(|scan| {
            !scan.items.is_empty()
                && scan
                    .items
                    .iter()
                    .all(|item| self.cloud_unused_selected.contains(&item.hash))
        })
    }

    /// 发起删除：先记下待删 hash 并展开行内二次确认。
    fn request_clean_cloud_unused(&mut self, hashes: Vec<String>, cx: &mut Context<Self>) {
        if hashes.is_empty() {
            return;
        }
        self.pending_clean_cloud = Some(hashes);
        self.arm_confirm_hold(cx);
        cx.notify();
    }

    /// 删除勾选的云端孤儿附件（带 epoch CAS；完成后自动重扫收敛清单）。
    fn clean_cloud_unused(&mut self, cx: &mut Context<Self>) {
        let (Some(engine), Some(record), Some(scan)) = (
            self.engine.clone(),
            self.record.clone(),
            self.cloud_unused.clone(),
        ) else {
            return;
        };
        let Some(hashes) = self.pending_clean_cloud.take() else {
            return;
        };
        self.confirm_hold_started = None;
        if hashes.is_empty() {
            cx.notify();
            return;
        }
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        let epoch = scan.epoch;
        let deleting: HashSet<String> = hashes.iter().cloned().collect();
        self.cloud_unused_busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    service::cloud_unused_delete(&engine, &record, &data_dir, hashes, epoch).await
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.cloud_unused_busy = false;
                match result {
                    Ok(result) => {
                        for hash in &deleting {
                            this.cloud_unused_selected.remove(hash);
                        }
                        this.cloud_unused = None;
                        let detail = if result.stale_manifest {
                            "云端刚有新的同步活动，清单可能已变化；已重新扫描，请确认后再清理"
                                .to_string()
                        } else if result.deleted_assets == 0 {
                            "没有可清理的云端附件（清单可能已过期）；已重新扫描".to_string()
                        } else {
                            let skipped = if result.skipped_referenced > 0 {
                                format!(
                                    "；{} 个仍被其他设备引用，已跳过",
                                    result.skipped_referenced
                                )
                            } else {
                                String::new()
                            };
                            let errors = if result.errors.is_empty() {
                                String::new()
                            } else {
                                format!("；部分失败：{}", result.errors[0])
                            };
                            format!(
                                "已清理云端附件 {} 个（对象 {} 个，本地账本 {} 行{skipped}）{errors}",
                                result.deleted_assets,
                                result.deleted_objects,
                                result.local_rows_cleaned
                            )
                        };
                        this.section_message = Some(detail.clone());
                        this.cloud_scan_note = Some(detail);
                        this.scan_cloud_unused(cx);
                    }
                    Err(error) => this.section_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 展开/收起同步账本；首次展开（或上次失败）时重新读取。
    fn toggle_sync_ledger(&mut self, cx: &mut Context<Self>) {
        self.sync_ledger_open = !self.sync_ledger_open;
        if self.sync_ledger_open && (!self.sync_ledger_loaded || self.sync_ledger_failed) {
            self.load_sync_ledger(cx);
        }
        cx.notify();
    }

    /// 读取本地同步账本（`sync_state.json`；只读，不触发网络）。
    fn load_sync_ledger(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.clone() else {
            self.sync_ledger_failed = true;
            self.sync_ledger_loaded = true;
            cx.notify();
            return;
        };
        match service::sync_state(&engine) {
            Ok(state) => {
                self.sync_ledger = Some(state);
                self.sync_ledger_failed = false;
            }
            Err(error) => {
                self.sync_ledger = None;
                self.sync_ledger_failed = true;
                self.section_message = Some(format!("读取同步账本失败：{error}"));
            }
        }
        self.sync_ledger_loaded = true;
        cx.notify();
    }

    /// 单向同步排障：仅推送 / 先拉后推（不要当常规同步入口）。
    fn run_diag_sync(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        if self.diag_sync_busy.is_some() {
            return;
        }
        let (Some(engine), Some(record)) = (self.engine.clone(), self.record.clone()) else {
            self.section_message = Some("请先在同步分区保存云同步配置".into());
            cx.notify();
            return;
        };
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.diag_sync_busy = Some(mode);
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    if mode == "push" {
                        service::sync_push_only(&engine, &record, &data_dir).await
                    } else {
                        service::sync_pull_then_push(&engine, &record, &data_dir).await
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.diag_sync_busy = None;
                match result {
                    Ok(summary) => this.section_message = Some(summary),
                    Err(error) => this.section_message = Some(format!("诊断同步失败：{error}")),
                }
                if this.conflicts_loaded {
                    this.load_conflicts(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 回收云端孤儿数据分桶（只动 `tables/`，24 小时窗口）。
    fn run_chunk_gc(&mut self, cx: &mut Context<Self>) {
        if self.chunk_gc_busy {
            return;
        }
        let (Some(engine), Some(record)) = (self.engine.clone(), self.record.clone()) else {
            self.section_message = Some("请先在同步分区保存云同步配置".into());
            cx.notify();
            return;
        };
        let handle = self.service.clone();
        self.confirm_chunk_gc = false;
        self.confirm_hold_started = None;
        self.chunk_gc_busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::cloud_orphan_chunks_gc(&engine, &record).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.chunk_gc_busy = false;
                match result {
                    Ok(result) if result.deleted_buckets == 0 => {
                        this.section_message = Some(
                            "没有可回收的孤儿数据桶：清单仍引用的桶全部保留，24 小时内写入的桶留给下一轮"
                                .into(),
                        );
                    }
                    Ok(result) if !result.errors.is_empty() => {
                        this.section_message = Some(format!(
                            "已回收 {} 个孤儿分桶（部分失败：{}）",
                            result.deleted_buckets, result.errors[0]
                        ));
                    }
                    Ok(result) => {
                        this.section_message =
                            Some(format!("已回收 {} 个孤儿数据分桶", result.deleted_buckets));
                    }
                    Err(error) => {
                        this.section_message = Some(format!("回收孤儿数据分桶失败：{error}"))
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 重采 Mica 读数（进入诊断/点刷新时调用；失败保持原值）。
    fn refresh_mica(&mut self, cx: &mut Context<Self>) {
        self.mica = Some(crate::mica::collect());
        cx.notify();
    }

    /// 通知分区数据：`notification_log` 最近 50 条。
    fn load_notifications(&mut self, cx: &mut Context<Self>) {
        if self.notifications_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.notifications_loaded = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    orbit_core::api::notification_log_api::list_notification_log(
                        &pool,
                        None,
                        Some(100),
                    )
                    .await
                    .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(rows) => this.notifications = rows,
                    Err(error) => {
                        this.notifications_loaded = false;
                        this.section_message = Some(format!("读取通知历史失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 清空通知历史（core 物理 DELETE；这里先清本地列表）。
    fn clear_notifications(&mut self, cx: &mut Context<Self>) {
        self.confirm_clear_notifications = false;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::notification_log_api::clear_notification_log(&pool)
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(count) => {
                        this.notifications.clear();
                        this.section_message = Some(format!("已清空 {count} 条通知记录"));
                    }
                    Err(error) => this.section_message = Some(format!("清空失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 诊断分区数据：core 诊断快照（含附件缓存体积，按数据目录统计）。
    fn load_diagnostics(&mut self, cx: &mut Context<Self>) {
        if self.diagnostics_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let attachments = self
            .data_dir
            .join("attachments")
            .to_string_lossy()
            .into_owned();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    orbit_core::api::diagnostics_api::diagnostics_snapshot(&pool, &attachments)
                        .await
                        .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(snapshot) => {
                        this.diagnostics = Some(snapshot);
                        this.diagnostics_loaded = true;
                    }
                    Err(error) => {
                        this.diagnostics_loaded = false;
                        this.section_message = Some(format!("采集诊断快照失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 诊断分区刷新：重采 core 快照与 Mica 读数。
    fn refresh_diagnostics(&mut self, cx: &mut Context<Self>) {
        self.diagnostics_loaded = false;
        self.load_diagnostics(cx);
        self.refresh_mica(cx);
    }

    /// 重新读取激活同步配置与加密状态。
    fn refresh_sync(&mut self, cx: &mut Context<Self>) {
        if let Some(crypto) = &self.crypto {
            self.sync_status = service::sync_crypto_status(crypto);
            self.crypto_version = service::sync_crypto_meta_version(crypto).ok().flatten();
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        let scope = sync_history_scope_key(self.sync_history_scope);
        self.sync_history_loading = true;
        cx.spawn(async move |this, cx| {
            let record_pool = pool.clone();
            let loaded = handle
                .spawn(async move { service::sync_config_record(&record_pool).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let history = handle
                .spawn(async move { service::sync_history(&pool, scope, 50).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(record) => {
                        this.engine_choice = record
                            .as_ref()
                            .map(|record| record.protocol.clone())
                            .unwrap_or_else(|| "webdav".to_string());
                        if let Some(record) = &record {
                            this.auto_sync = record.is_auto_sync != 0;
                            this.sync_on_change = record.sync_on_change != 0;
                            this.skip_tls_verify = record.skip_tls_verify != 0;
                            this.sync_prefill_pending = true;
                        }
                        this.record = record;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                this.sync_history_loading = false;
                match history {
                    Ok(history) => this.sync_history = history,
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 展开/收起同步历史（A20）：展开时才拉最近 50 条。
    fn toggle_sync_history(&mut self, cx: &mut Context<Self>) {
        self.sync_history_open = !self.sync_history_open;
        if self.sync_history_open {
            self.refresh_sync(cx);
        }
        cx.notify();
    }

    /// 切换同步历史筛选档：清空旧列表后按范围重拉。
    fn set_sync_history_scope(&mut self, scope: usize, cx: &mut Context<Self>) {
        if self.sync_history_scope == scope {
            return;
        }
        self.sync_history_scope = scope;
        self.sync_history.clear();
        self.refresh_sync(cx);
        cx.notify();
    }

    /// 保存同步配置：非空字段覆盖，空字段沿用已存值（密码不回显）。
    fn save_sync(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        let record = self.record.clone();
        let text = |entity: &Entity<InputState>, cx: &Context<Self>| {
            entity.read(cx).value().trim().to_string()
        };
        let pick = |value: String, fallback: Option<String>| {
            if value.is_empty() {
                fallback.unwrap_or_default()
            } else {
                value
            }
        };
        let endpoint = text(&self.endpoint_input, cx);
        let bucket = text(&self.bucket_input, cx);
        let region = text(&self.region_input, cx);
        let username = text(&self.username_input, cx);
        let password = text(&self.password_input, cx);
        let base_path = text(&self.base_path_input, cx);
        let interval = text(&self.interval_input, cx)
            .parse::<i64>()
            .unwrap_or_else(|_| record.as_ref().map(|r| r.sync_interval).unwrap_or(0));
        if endpoint.is_empty()
            && record
                .as_ref()
                .map(|r| r.endpoint.is_empty())
                .unwrap_or(true)
        {
            self.sync_message = Some("服务器地址不能为空".into());
            cx.notify();
            return;
        }
        let engine = self.engine_choice.clone();
        if engine == "s3"
            && bucket.is_empty()
            && record.as_ref().map(|r| r.bucket.is_empty()).unwrap_or(true)
        {
            self.sync_message = Some("S3 存储桶不能为空".into());
            cx.notify();
            return;
        }
        let input = SyncConfigSaveInput {
            id: record.as_ref().map(|record| record.id),
            protocol: engine,
            endpoint: pick(endpoint, record.as_ref().map(|r| r.endpoint.clone())),
            bucket: pick(bucket, record.as_ref().map(|r| r.bucket.clone())),
            region: pick(region, record.as_ref().map(|r| r.region.clone())),
            path: {
                let path = pick(base_path, record.as_ref().map(|r| r.path.clone()));
                let path = path.trim_matches('/').to_string();
                if path.is_empty() {
                    "orbit".to_string()
                } else {
                    path
                }
            },
            device_id: pick(username, record.as_ref().map(|r| r.device_id.clone())),
            credential: password,
            encryption_key_id: String::new(),
            merge_strategy: "lww".to_string(),
            sync_mode: "two_way".to_string(),
            max_update_age_hours: 0,
            is_encrypted: 1,
            is_active: 1,
            is_auto_sync: i64::from(self.auto_sync),
            sync_interval: interval.clamp(0, 24 * 60),
            sync_on_change: i64::from(self.sync_on_change),
            concurrent_reqs: 8,
            timeout: text(&self.timeout_input, cx)
                .parse::<i64>()
                .ok()
                .filter(|timeout| *timeout > 0)
                .unwrap_or_else(|| record.as_ref().map(|r| r.timeout).unwrap_or(30)),
            skip_tls_verify: i64::from(self.skip_tls_verify),
            session_token: {
                let token = text(&self.session_input, cx);
                if token.is_empty() {
                    record
                        .as_ref()
                        .map(|r| r.session_token.clone())
                        .unwrap_or_default()
                } else {
                    token
                }
            },
            targets: "todo".to_string(),
            local_path: None,
            schedule_type: "interval".to_string(),
            schedule_time: None,
            schedule_weekday: None,
            sync_scope: "all".to_string(),
            full_sync_interval: 0,
            history_keep_count: 5,
            notify_progress: 1,
        };
        // Tauri `sync-section.tsx`：明文 HTTP 不拦截（局域网自建 WebDAV 是真实用法），
        // 但保存后必须让用户知道凭据会以同网段可嗅探的方式传输。
        let plain_http = input.endpoint.to_ascii_lowercase().starts_with("http://");
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let saved = handle
                .spawn(async move { service::save_sync_config(&pool, input).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match saved {
                    Ok(record) => {
                        this.engine_choice = record.protocol.clone();
                        this.record = Some(record);
                        this.sync_message = Some("同步配置已保存".into());
                        this.sync_warning = plain_http.then(|| {
                            "当前使用明文 HTTP：账号与密码会以明文经过网络，同网段可被嗅探。\
                         建议改用 https://；自建局域网服务请确认网络可信。"
                                .to_string()
                        });
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 设置或解锁同步密码（PBKDF2 较重，投递到 runtime）。
    fn unlock_sync(&mut self, cx: &mut Context<Self>) {
        let Some(crypto) = self.crypto.clone() else {
            self.sync_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        let password = self.sync_password.read(cx).value().to_string();
        if password.is_empty() {
            self.sync_message = Some("请输入同步密码".into());
            cx.notify();
            return;
        }
        let has_password = crypto.has_sync_password();
        // Tauri `sync-section.tsx` 同口径：首次设置要求 ≥6 位且两次输入一致；
        // 已设置后的解锁只校验非空（旧密码可能更短，不能拦门）。
        if !has_password {
            if password.chars().count() < 6 {
                self.sync_message = Some("同步密码至少 6 位".into());
                cx.notify();
                return;
            }
            let confirm = self.sync_confirm_password.read(cx).value().to_string();
            if confirm != password {
                self.sync_message = Some("两次输入的同步密码不一致".into());
                cx.notify();
                return;
            }
        }
        let engine = self.engine.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let password_for_engine = password.clone();
            let password_for_cache = password.clone();
            let result = handle
                .spawn(async move {
                    if has_password {
                        service::sync_crypto_unlock(&crypto, &password)
                    } else {
                        service::sync_crypto_init(&crypto, &password)
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            if result.is_ok() {
                // 持久会话：下次启动静默恢复（Tauri cache_sync_password 同口径）。
                crate::keystore::cache_sync_password(&password_for_cache);
            }
            if result.is_ok()
                && let Some(engine) = engine
            {
                engine.set_sync_password(password_for_engine);
            }
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.sync_status = (true, true);
                        this.sync_message = Some(if has_password {
                            "同步密码已解锁".into()
                        } else {
                            "同步密码已设置".into()
                        });
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 锁定同步加密：清除内存 Data Key 与引擎密码，本机 meta 保留。
    fn lock_sync(&mut self, cx: &mut Context<Self>) {
        let (Some(crypto), Some(engine)) = (self.crypto.clone(), self.engine.clone()) else {
            self.sync_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        service::sync_lock(&crypto, &engine);
        self.sync_status.1 = false;
        self.sync_message = Some("同步已锁定：内存 Data Key 已清除".into());
        cx.notify();
    }

    /// 清除本机记住的同步密码缓存（Tauri `sync_crypto_forget_session` 同语义：
    /// 只删钥匙串缓存，不锁定当前会话、不清内存 Data Key；锁定态也可用）。
    fn forget_sync_cache(&mut self, cx: &mut Context<Self>) {
        crate::keystore::clear_cached_sync_password();
        self.confirm_forget_cache = false;
        self.sync_message = Some(
            if self.sync_status.1 {
                "已清除本机同步密码缓存（当前会话仍保持解锁）"
            } else {
                "已清除本机同步密码缓存，下次启动需重新输入"
            }
            .into(),
        );
        cx.notify();
    }

    /// 修改同步密码：v1 只重包装；v2 改密后全量重传，失败自动回滚。
    fn change_sync_password(&mut self, cx: &mut Context<Self>) {
        let (Some(crypto), Some(engine), Some(pool)) =
            (self.crypto.clone(), self.engine.clone(), self.pool.clone())
        else {
            self.sync_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        let old_password = self.sync_old_password.read(cx).value().to_string();
        let new_password = self.sync_new_password.read(cx).value().to_string();
        if old_password.is_empty() || new_password.is_empty() {
            self.sync_message = Some("请填写当前与新同步密码".into());
            cx.notify();
            return;
        }
        // Tauri `sync-section.tsx:512`：新同步密码至少 6 位（按钮同口径禁用）。
        if new_password.chars().count() < 6 {
            self.sync_message = Some("新同步密码至少 6 位".into());
            cx.notify();
            return;
        }
        let handle = self.service.clone();
        self.sync_message = Some(if self.crypto_version.as_deref() == Some("v2") {
            "正在修改同步密码并全量重传云端…".into()
        } else {
            "正在修改同步密码…".into()
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let password_for_cache = new_password.clone();
            let result = handle
                .spawn(async move {
                    service::sync_change_password(
                        &pool,
                        &crypto,
                        &engine,
                        &old_password,
                        &new_password,
                    )
                    .await
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, move |this, cx| {
                match result {
                    Ok(message) => {
                        // 改密成功：钥匙串缓存换成新密码（旧密码已失效）。
                        crate::keystore::cache_sync_password(&password_for_cache);
                        this.sync_change_open = false;
                        this.sync_status = (true, true);
                        this.sync_message = Some(message);
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 测试连接（不落盘）：凭据留空时沿用已存激活配置。
    fn test_sync_connection(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        let text = |entity: &Entity<InputState>, cx: &Context<Self>| {
            entity.read(cx).value().trim().to_string()
        };
        let record_token = self
            .record
            .as_ref()
            .map(|record| record.session_token.clone())
            .unwrap_or_default();
        let session_token = {
            let token = text(&self.session_input, cx);
            if token.is_empty() {
                record_token
            } else {
                token
            }
        };
        let probe = service::ConnectionProbe {
            engine: self.engine_choice.clone(),
            endpoint: text(&self.endpoint_input, cx),
            bucket: text(&self.bucket_input, cx),
            region: text(&self.region_input, cx),
            username: text(&self.username_input, cx),
            password: text(&self.password_input, cx),
            timeout_secs: text(&self.timeout_input, cx).parse::<i64>().unwrap_or(30),
            skip_tls_verify: self.skip_tls_verify,
            session_token,
        };
        let handle = self.service.clone();
        self.sync_message = Some("正在测试连接…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::sync_test_connection(&pool, probe).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.sync_message = Some(match result {
                    Ok(count) => format!("连接成功：云端根目录 {count} 个对象"),
                    Err(error) => error,
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 断开云同步：软删激活配置 + 清空同步状态账本；云端数据与 crypto meta 保留。
    fn disconnect_sync(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::sync_disconnect(&pool, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.record = None;
                        this.confirm_disconnect = false;
                        this.sync_warning = None;
                        this.sync_message = Some("已断开云同步：本地与云端数据均保留".into());
                        this.sync_status = this
                            .crypto
                            .as_ref()
                            .map(service::sync_crypto_status)
                            .unwrap_or((false, false));
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 立即执行一次完整同步（需已解锁同步密码）。
    ///
    /// `[key_mismatch]` 是恢复流程的唯一入口：重输密码无效（密码本身正确，
    /// 是 Data Key 与云端密文不匹配），必须自动展开恢复浮层给出三条出路。
    fn run_sync_now(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let (Some(engine), Some(record)) = (self.engine.clone(), self.record.clone()) else {
            self.sync_message = Some("请先保存同步配置".into());
            cx.notify();
            return;
        };
        if !self.sync_status.1 {
            self.sync_message = Some("请先解锁同步密码".into());
            cx.notify();
            return;
        }
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.sync_message = Some("同步中…".into());
        self.sync_running = true;
        cx.notify();
        // 进度轮询：core 每次推进（推送/拉取/合并/附件）刷新一行文案。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        if let Some(progress) = service::take_sync_progress() {
                            this.sync_message = Some(format!(
                                "{} · {}%",
                                progress.display_text(),
                                progress.percent()
                            ));
                            cx.notify();
                        }
                        this.sync_running
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::run_sync(&engine, &record, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match &result {
                    Ok(message) => {
                        this.sync_message = Some(message.clone());
                        this.recovery_open = false;
                    }
                    Err(error) => {
                        this.sync_message = Some(error.clone());
                        if error.contains("[key_mismatch]") {
                            this.recovery_open = true;
                            this.recovery_message = Some(error.clone());
                            this.recovery_focus_pending = true;
                        }
                    }
                }
                this.sync_running = false;
                // A20：同步结束后刷新历史（含筛选档与展开态）。
                this.refresh_sync(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开 KeyMismatch 恢复浮层（同步失败后也可从同步卡手动进入）。
    fn open_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recovery_open = true;
        self.recovery_message = None;
        let handle = self.recovery_password.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 后台同步命中 KeyMismatch：切到同步分区并展开恢复浮层（主线程调用）。
    pub fn show_sync_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_section(SettingsSection::Sync, cx);
        self.open_recovery(window, cx);
    }

    /// 关闭恢复浮层。
    fn close_recovery(&mut self, cx: &mut Context<Self>) {
        self.recovery_open = false;
        self.recovery_busy = false;
        self.confirm_bundle_force = false;
        cx.notify();
    }

    /// 恢复路径 1：输入「加密云端的那台设备使用的同步密码」解锁。
    fn recovery_unlock(&mut self, cx: &mut Context<Self>) {
        let Some(crypto) = self.crypto.clone() else {
            self.recovery_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        let password = self.recovery_password.read(cx).value().to_string();
        if password.is_empty() {
            self.recovery_message = Some("请输入同步密码".into());
            cx.notify();
            return;
        }
        self.recovery_busy = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let password_for_cache = password.clone();
            let result = handle
                .spawn(async move { service::sync_crypto_unlock(&crypto, &password) })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            if result.is_ok() {
                crate::keystore::cache_sync_password(&password_for_cache);
            }
            this.update(cx, |this, cx| {
                this.recovery_busy = false;
                match result {
                    Ok(()) => {
                        if let Some(crypto) = &this.crypto {
                            this.sync_status = service::sync_crypto_status(crypto);
                        }
                        this.recovery_open = false;
                        this.recovery_message = None;
                        this.sync_message = Some(
                            "已解锁。若此密码正是加密云端的密码，请点「立即同步」完成对账".into(),
                        );
                    }
                    Err(error) => this.recovery_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 导出密钥包（JSON 另存为；不包含明文密码）。
    fn export_crypto_bundle(&mut self, cx: &mut Context<Self>) {
        let Some(crypto) = self.crypto.clone() else {
            self.sync_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        let json = match service::sync_export_bundle_json(&crypto) {
            Ok(json) => json,
            Err(error) => {
                self.sync_message = Some(error);
                cx.notify();
                return;
            }
        };
        let default_name = format!(
            "orbit-crypto-bundle-{}.json",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        self.sync_message = Some(match std::fs::write(&path, json) {
            Ok(()) => format!("密钥包已导出：{}", path.display()),
            Err(error) => format!("写入密钥包失败：{error}"),
        });
        cx.notify();
    }

    /// 选择待导入的密钥包（两段式：先校验 JSON，再输入密码导入）。
    fn pick_crypto_bundle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "密钥包".to_string());
        match std::fs::read_to_string(&path) {
            Ok(json) => {
                if serde_json::from_str::<orbit_core::sync_crypto::SyncCryptoMeta>(&json).is_err() {
                    self.recovery_message = Some("密钥包格式无效：不是 orbit 同步密钥包".into());
                    self.recovery_open = true;
                } else {
                    self.pending_bundle = Some((name, json));
                    self.confirm_bundle_force = false;
                    self.recovery_open = true;
                    self.recovery_focus_pending = true;
                }
            }
            Err(error) => {
                self.recovery_message = Some(format!("读取密钥包失败：{error}"));
                self.recovery_open = true;
            }
        }
        let handle = self.recovery_password.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 导入已选密钥包；本地元数据不一致时先弹「强制覆盖」确认。
    fn import_crypto_bundle(&mut self, force: bool, cx: &mut Context<Self>) {
        let (Some(crypto), Some((name, json))) = (self.crypto.clone(), self.pending_bundle.clone())
        else {
            self.recovery_message = Some("请先选择密钥包".into());
            cx.notify();
            return;
        };
        let password = self.recovery_password.read(cx).value().to_string();
        if password.is_empty() {
            self.recovery_message = Some("请输入同步密码".into());
            cx.notify();
            return;
        }
        self.recovery_busy = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result =
                handle
                    .spawn(async move {
                        service::sync_import_bundle_json(&crypto, &json, &password, force)
                    })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.recovery_busy = false;
                match result {
                    Ok(()) => {
                        if let Some(crypto) = &this.crypto {
                            this.sync_status = service::sync_crypto_status(crypto);
                            this.crypto_version =
                                service::sync_crypto_meta_version(crypto).ok().flatten();
                        }
                        this.pending_bundle = None;
                        this.confirm_bundle_force = false;
                        this.recovery_open = false;
                        this.recovery_message = None;
                        this.sync_message = Some(format!("密钥包「{name}」已导入并解锁"));
                    }
                    Err(error) if error.contains("[local_meta_exists]") && !force => {
                        this.confirm_bundle_force = true;
                        this.recovery_message = Some(error);
                    }
                    Err(error) => this.recovery_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 以本机 Data Key 为准全量重加密云端（破坏性：云端独有数据会丢失）。
    fn rekey_cloud(&mut self, cx: &mut Context<Self>) {
        let (Some(engine), Some(record)) = (self.engine.clone(), self.record.clone()) else {
            self.sync_message = Some("请先保存同步配置".into());
            cx.notify();
            return;
        };
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.confirm_rekey = false;
        self.confirm_hold_started = None;
        self.recovery_busy = true;
        self.sync_message = Some("正在以本机为准重加密云端…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::sync_rekey(&engine, &record, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.recovery_busy = false;
                match result {
                    Ok(message) => {
                        this.recovery_open = false;
                        this.recovery_message = None;
                        this.sync_message = Some(message);
                    }
                    Err(error) => {
                        this.sync_message = Some(error.clone());
                        this.recovery_message = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// v1 → v2 升级；升级成功后自动接一次 rekey（云端仍是 v1 密文）。
    fn upgrade_crypto_v2(&mut self, cx: &mut Context<Self>) {
        let Some(crypto) = self.crypto.clone() else {
            self.sync_message = Some("同步服务未就绪".into());
            cx.notify();
            return;
        };
        let recovery_password = self.recovery_password.read(cx).value().to_string();
        let password = if recovery_password.is_empty() {
            self.sync_password.read(cx).value().to_string()
        } else {
            recovery_password
        };
        if password.is_empty() {
            self.sync_message = Some("请先在「同步密码」输入框填写当前同步密码".into());
            cx.notify();
            return;
        }
        let (engine, record) = (self.engine.clone(), self.record.clone());
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.confirm_upgrade = false;
        self.confirm_hold_started = None;
        self.sync_message = Some("正在升级到 v2 并重加密云端…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let upgraded = handle
                .spawn(async move { service::sync_upgrade_v2(&crypto, &password) })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                if let Err(error) = &upgraded {
                    this.sync_message = Some(error.clone());
                    this.recovery_message = Some(error.clone());
                    cx.notify();
                    return;
                }
                if let Some(crypto) = &this.crypto {
                    this.crypto_version = service::sync_crypto_meta_version(crypto).ok().flatten();
                    this.sync_status = service::sync_crypto_status(crypto);
                }
                this.recovery_message = None;
                this.sync_message = Some("已升级到 v2；正在重加密云端…".into());
                cx.notify();
            })
            .ok();
            if upgraded.is_err() {
                return;
            }
            let (Some(engine), Some(record)) = (engine, record) else {
                this.update(cx, |this, cx| {
                    this.sync_message =
                        Some("已升级到 v2；当前未配置云同步，无需重加密云端".into());
                    cx.notify();
                })
                .ok();
                return;
            };
            let result = handle
                .spawn(async move { service::sync_rekey(&engine, &record, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(message) => {
                        this.recovery_open = false;
                        this.sync_message = Some(format!("已升级到 v2；{message}"));
                    }
                    Err(error) => {
                        this.sync_message = Some(format!(
                            "已升级到 v2，但云端重加密失败：{error}；下次同步会进入 KeyMismatch 恢复"
                        ));
                        this.recovery_message = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 读取本地与云端备份列表。
    fn load_backups(&mut self, cx: &mut Context<Self>) {
        let dir = self.data_dir.clone();
        let pool = self.pool.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn({
                    let dir = dir.clone();
                    async move { service::backup_list(&dir).await }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let prefs = handle
                .spawn({
                    let dir = dir.clone();
                    async move { service::backup_prefs(&dir).await }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let cloud = match pool {
                Some(pool) => handle
                    .spawn(async move { service::backup_list_cloud(&pool).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string())),
                None => Ok(Vec::new()),
            };
            this.update(cx, |this, cx| {
                match result {
                    Ok(backups) => {
                        this.backups = backups;
                        this.backups_loaded = true;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                if let Ok(cloud) = cloud {
                    this.cloud_backups = cloud;
                }
                this.cloud_backups_loaded = true;
                if let Ok(prefs) = prefs {
                    this.backup_time_prefill = Some(prefs.schedule_time.clone());
                    this.backup_weekday = prefs.schedule_weekday;
                    this.backup_month = prefs.schedule_month;
                    this.backup_day_prefill = Some(prefs.schedule_day_of_month.to_string());
                    this.backup_minute_prefill = Some(prefs.schedule_minute.to_string());
                    this.backup_prefs = Some(prefs);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 自动备份偏好的调度档 / 时刻描述（静态档位，供分段控件取当前值）。
    fn backup_schedule_key(&self) -> &'static str {
        use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
        match self.backup_prefs.as_ref().map(|prefs| prefs.schedule_type) {
            Some(ScheduleType::Hourly) => "hourly",
            Some(ScheduleType::Daily) => "daily",
            Some(ScheduleType::Weekly) => "weekly",
            Some(ScheduleType::Monthly) => "monthly",
            Some(ScheduleType::Yearly) => "yearly",
            _ => "off",
        }
    }

    /// 保存自动备份偏好（调度档 + 时刻 + 本地/云端/仅保留最新）。
    fn save_backup_prefs(&mut self, cx: &mut Context<Self>) {
        use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
        let Some(mut prefs) = self.backup_prefs.clone() else {
            return;
        };
        if prefs.schedule_type == ScheduleType::Hourly {
            let Some(minute) = self
                .backup_minute
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|minute| *minute < 60)
            else {
                self.sync_message = Some("每小时分钟应为 0-59".into());
                cx.notify();
                return;
            };
            prefs.schedule_minute = minute;
        } else if prefs.schedule_type != ScheduleType::Off {
            let raw = self.backup_time.read(cx).value().to_string();
            let Some((hour, minute)) = orbit_core::api::digest_api::parse_hhmm(&raw) else {
                self.sync_message = Some("自动备份时刻格式应为 HH:mm".into());
                cx.notify();
                return;
            };
            prefs.schedule_time = orbit_core::api::digest_api::format_hhmm(hour, minute);
        }
        if prefs.schedule_type == ScheduleType::Weekly {
            prefs.schedule_weekday = self.backup_weekday.min(6);
        }
        if matches!(
            prefs.schedule_type,
            ScheduleType::Monthly | ScheduleType::Yearly
        ) {
            let Some(day) = self
                .backup_day
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|day| (1..=28).contains(day))
            else {
                self.sync_message = Some("每月日期应为 1-28（避免月末歧义）".into());
                cx.notify();
                return;
            };
            prefs.schedule_day_of_month = day;
        }
        if prefs.schedule_type == ScheduleType::Yearly {
            prefs.schedule_month = self.backup_month.clamp(1, 12);
        }
        let now = chrono::Utc::now().timestamp();
        prefs.next_backup_at =
            orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(now, &prefs);
        let data_dir = self.data_dir.clone();
        let handle = self.service.clone();
        let saved = prefs.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::save_backup_prefs(&data_dir, &saved).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.backup_time_prefill = Some(prefs.schedule_time.clone());
                        this.backup_prefs = Some(prefs);
                        this.sync_message = Some("自动备份偏好已保存".into());
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 立即导出全量备份到本地 backups/；`upload_cloud` 额外上传云端副本。
    fn export_backup(&mut self, upload_cloud: bool, cx: &mut Context<Self>) {
        let (Some(pool), Some(crypto)) = (self.pool.clone(), self.crypto.clone()) else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if !self.sync_status.1 {
            self.sync_message = Some("请先在同步分区解锁同步密码".into());
            cx.notify();
            return;
        }
        let dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.sync_message = Some(if upload_cloud {
            "备份并上传云端…".into()
        } else {
            "备份中…".into()
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(
                    async move { service::backup_export(&pool, &dir, &crypto, upload_cloud).await },
                )
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(export) => {
                        let size = export.file_size;
                        let message = if let Some(path) = export.local_path.clone() {
                            if upload_cloud {
                                if export.cloud_uploaded {
                                    format!("备份完成并上传云端：{path}（{size} 字节）")
                                } else {
                                    format!(
                                        "本地备份完成：{path}（{size} 字节），但云端上传失败：{}",
                                        export.cloud_error.as_deref().unwrap_or("未知错误")
                                    )
                                }
                            } else {
                                format!("备份完成：{path}（{size} 字节）")
                            }
                        } else {
                            format!(
                                "备份本地写入失败：{}",
                                export.local_error.as_deref().unwrap_or("未知错误")
                            )
                        };
                        this.sync_message = Some(message);
                        if export.local_path.is_some() {
                            this.load_backups(cx);
                        }
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 预览本地/外部备份：解密 + 抽样，不写库；成功后进入待确认恢复。
    fn preview_local_backup(&mut self, path: PathBuf, external: bool, cx: &mut Context<Self>) {
        let (Some(pool), Some(crypto)) = (self.pool.clone(), self.crypto.clone()) else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if !self.sync_status.1 {
            self.sync_message = Some("请先在同步分区解锁同步密码".into());
            cx.notify();
            return;
        }
        let label = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let source = if external {
            RestoreSource::External(path.clone())
        } else {
            RestoreSource::Local(path.clone())
        };
        let handle = self.service.clone();
        self.sync_message = Some("正在读取备份预览…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::backup_peek_local(&pool, &crypto, &path).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(preview) => {
                        this.sync_message = Some("已读取备份预览，请确认恢复".into());
                        this.pending_restore = Some(PendingRestore {
                            source,
                            preview,
                            label,
                        });
                        this.restore_armed = false;
                        this.restore_hold_started = None;
                        this.restore_schema_ack = false;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 预览云端备份（下载后解密，不写库）。
    fn preview_cloud_backup(&mut self, cloud_path: String, label: String, cx: &mut Context<Self>) {
        let (Some(pool), Some(crypto)) = (self.pool.clone(), self.crypto.clone()) else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if !self.sync_status.1 {
            self.sync_message = Some("请先在同步分区解锁同步密码".into());
            cx.notify();
            return;
        }
        let handle = self.service.clone();
        self.sync_message = Some("正在下载云端备份并读取预览…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let path = cloud_path.clone();
            let result = handle
                .spawn(async move { service::backup_peek_cloud(&pool, &crypto, &path).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(preview) => {
                        this.sync_message = Some("已读取云端备份预览，请确认恢复".into());
                        this.pending_restore = Some(PendingRestore {
                            source: RestoreSource::Cloud(cloud_path),
                            preview,
                            label,
                        });
                        this.restore_armed = false;
                        this.restore_hold_started = None;
                        this.restore_schema_ack = false;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 手选外部 `.orfullsync` 备份文件并进入预览。
    fn pick_external_backup(&mut self, cx: &mut Context<Self>) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Orbit 全量备份", &["orfullsync", "waitfullsync", "orsync"])
            .pick_file()
        else {
            return;
        };
        self.preview_local_backup(path, true, cx);
    }

    /// 确认恢复：按来源走本地文件 / 云端下载 / 外部文件导入。
    fn restore_pending(&mut self, cx: &mut Context<Self>) {
        // 恢复是长写路径：进行中禁止重入（按钮同时置灰）。
        if self.restoring {
            return;
        }
        let Some(pending) = self.pending_restore.clone() else {
            return;
        };
        let (Some(pool), Some(crypto)) = (self.pool.clone(), self.crypto.clone()) else {
            self.sync_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        if !self.sync_status.1 {
            self.sync_message = Some("请先在同步分区解锁同步密码".into());
            cx.notify();
            return;
        }
        // schema 不一致必须单独勾选确认，不能一次点击就强制导入。
        if pending.preview.schema_mismatch && !self.restore_schema_ack {
            self.sync_message = Some("schema 不一致：请先勾选「我已知晓并强制导入」".into());
            cx.notify();
            return;
        }
        // 两段确认：第一段只进入 5 秒冷静期，第二段才真正写库。
        if !self.restore_armed {
            self.arm_restore_hold(cx);
            self.sync_message = Some(format!("再次点击确认恢复（冷静期 {CONFIRM_HOLD_SECS} 秒）"));
            cx.notify();
            return;
        }
        if self.restore_hold_remaining() > 0 {
            self.sync_message = Some(format!(
                "请等待冷静期结束（剩余 {} 秒）",
                self.restore_hold_remaining()
            ));
            cx.notify();
            return;
        }
        let ignore_schema_mismatch = pending.preview.schema_mismatch;
        let source = pending.source.clone();
        let handle = self.service.clone();
        self.restoring = true;
        self.restore_armed = false;
        self.restore_hold_started = None;
        self.sync_message = Some("恢复中…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    match source {
                        RestoreSource::Cloud(cloud_path) => {
                            service::backup_restore_cloud(
                                &pool,
                                &crypto,
                                &cloud_path,
                                ignore_schema_mismatch,
                            )
                            .await
                        }
                        RestoreSource::Local(path) | RestoreSource::External(path) => {
                            service::backup_import(&pool, &crypto, &path, ignore_schema_mismatch)
                                .await
                        }
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok((success, errors)) => {
                        this.restoring = false;
                        this.pending_restore = None;
                        this.restore_armed = false;
                        this.restore_hold_started = None;
                        this.restore_schema_ack = false;
                        this.sync_message =
                            Some(format!("恢复完成：成功 {success} 张表，失败 {errors}"));
                        cx.emit(SettingsEvent::DataChanged);
                    }
                    Err(error) => {
                        this.restoring = false;
                        this.sync_message = Some(error);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 修改主密码（旧密码校验；DB Key 不变，无需重加密数据库）。
    fn change_password(&mut self, cx: &mut Context<Self>) {
        let old = self.old_password.read(cx).value().to_string();
        let new = self.new_password.read(cx).value().to_string();
        let confirm = self.confirm_password.read(cx).value().to_string();
        if new.len() < 4 {
            self.security_message = Some("新密码至少 4 位".into());
            cx.notify();
            return;
        }
        if new != confirm {
            self.security_message = Some("两次输入的新密码不一致".into());
            cx.notify();
            return;
        }
        let dir = self.data_dir.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::change_master_password(&dir, &old, &new) })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.security_restart_required = false;
                this.security_message = Some(match result {
                    Ok(()) => "主密码已修改，下次启动使用新密码".into(),
                    Err(error) => error,
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 首次启用数据库加密：设置主密码并把明文库迁移成 SQLCipher 库。
    fn setup_master_password(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            self.security_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        let password = self.new_password.read(cx).value().to_string();
        let confirm = self.confirm_password.read(cx).value().to_string();
        if password.len() < 4 {
            self.security_message = Some("主密码至少 4 位".into());
            cx.notify();
            return;
        }
        if password != confirm {
            self.security_message = Some("两次输入的主密码不一致".into());
            cx.notify();
            return;
        }
        let dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.confirm_setup_password = false;
        self.security_message = Some("正在把数据库迁移为加密库…".into());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::setup_master_password(&pool, &dir, &password).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.security_restart_required = result.is_ok();
                this.security_message = Some(match result {
                    Ok(()) => "已启用主密码并完成加密迁移；请立即重启应用后解锁".into(),
                    Err(error) => error,
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 清除主密码：校验当前密码后把加密库迁移回明文库。
    fn clear_master_password(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            self.security_message = Some("数据库未初始化".into());
            cx.notify();
            return;
        };
        let password = self.clear_password.read(cx).value().to_string();
        if password.is_empty() {
            self.security_message = Some("请输入当前主密码".into());
            cx.notify();
            return;
        }
        let dir = self.data_dir.clone();
        let handle = self.service.clone();
        self.confirm_clear_password = false;
        self.security_message = Some("正在把数据库迁移为明文库…".into());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::clear_master_password(&pool, &dir, &password).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.security_restart_required = result.is_ok();
                this.security_message = Some(match result {
                    Ok(()) => "已清除主密码；请立即重启应用以明文模式打开".into(),
                    Err(error) => error,
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 切换主题模式：写 settings + 落盘 + 即时换肤 + emit 事件。
    fn choose_theme_mode(
        &mut self,
        mode: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.theme_mode = mode.to_string();
        // 手动切主题模式即退出「主题预设」与「自定义主题」选中态。
        self.settings.color_palette = "system".into();
        self.settings.current_custom_theme_id = None;
        theme::set_palette_preset("system");
        let dark = match mode {
            "dark" => true,
            "light" => false,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        self.palette = dark;
        theme::apply(dark, Some(window), cx);
        self.persist(cx);
        cx.emit(SettingsEvent::ThemeModeChanged(mode.to_string()));
    }

    /// 切换主题预设：`system` = 默认 Apple 基底；其余 5 套固定亮暗基底并退出
    /// 自定义主题/强调色/系统强调色（对齐 Tauri `setPalette` 语义）。
    fn choose_palette_preset(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if id == "system" {
            self.settings.color_palette = "system".into();
            self.settings.current_custom_theme_id = None;
            self.settings.accent_color = None;
            self.settings.follow_system_accent = true;
            theme::set_palette_preset("system");
            theme::set_accent_override(None);
            theme::set_follow_system_accent(true);
            let dark = self.settings.dark_mode().unwrap_or_else(|| {
                matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                )
            });
            self.palette = dark;
            theme::apply(dark, Some(window), cx);
            self.persist(cx);
            cx.emit(SettingsEvent::PaletteChanged("system".into()));
            cx.notify();
            return;
        }
        let Some(preset) = theme::preset_info(id) else {
            return;
        };
        self.settings.color_palette = preset.id.into();
        self.settings.theme_mode = if preset.dark { "dark" } else { "light" }.into();
        self.settings.accent_color = None;
        self.settings.current_custom_theme_id = None;
        self.settings.follow_system_accent = false;
        theme::set_palette_preset(preset.id);
        theme::set_accent_override(None);
        theme::set_follow_system_accent(false);
        self.palette = preset.dark;
        theme::apply(preset.dark, Some(window), cx);
        self.persist(cx);
        cx.emit(SettingsEvent::PaletteChanged(preset.id.to_string()));
        cx.notify();
    }

    /// 切换字号档位。
    fn choose_font_size(&mut self, level: u8, cx: &mut Context<Self>) {
        if self.settings.font_size_level != u32::from(level) {
            self.settings.font_size_level = u32::from(level);
            self.persist(cx);
            cx.emit(SettingsEvent::FontSizeChanged(level));
        }
    }

    /// 切换字重档位。
    fn choose_font_weight(&mut self, level: u8, cx: &mut Context<Self>) {
        if self.settings.font_weight_level != u32::from(level) {
            self.settings.font_weight_level = u32::from(level);
            self.persist(cx);
            cx.emit(SettingsEvent::FontWeightChanged(level));
        }
    }

    /// 应用字体家族（空串/None = 恢复系统默认 sans）。
    fn apply_font_family(&mut self, family: Option<String>, cx: &mut Context<Self>) {
        let next = family
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        if self.settings.font_family != next {
            self.settings.font_family = next.clone();
            self.persist(cx);
            cx.emit(SettingsEvent::FontFamilyChanged(next));
        }
    }

    /// 切换强调色（None = 恢复亮暗主题的默认强调色）。
    fn choose_accent(&mut self, hex: Option<&'static str>, cx: &mut Context<Self>) {
        let next = hex.map(str::to_string);
        if self.settings.accent_color != next {
            self.settings.accent_color = next.clone();
            self.settings.color_palette = if next.is_some() {
                "custom".into()
            } else {
                "system".into()
            };
            self.settings.current_custom_theme_id = None;
            theme::set_palette_preset("system");
            self.persist(cx);
            cx.emit(SettingsEvent::AccentChanged(next));
        }
    }

    /// 切换「跟随系统强调色」（C12；默认开启，自选强调色/自定义主题优先）。
    fn choose_follow_system_accent(&mut self, follow: bool, cx: &mut Context<Self>) {
        if self.settings.follow_system_accent != follow {
            self.settings.follow_system_accent = follow;
            self.persist(cx);
            cx.emit(SettingsEvent::FollowSystemAccentChanged(follow));
            cx.notify();
        }
    }

    /// 切换「减弱动态效果」：写本机设置并即时通知宿主刷新动效闸门。
    fn choose_reduce_motion(&mut self, value: Option<bool>, cx: &mut Context<Self>) {
        if self.settings.reduce_motion != value {
            self.settings.reduce_motion = value;
            self.persist(cx);
            cx.emit(SettingsEvent::ReduceMotionChanged(value));
            cx.notify();
        }
    }

    /// 切换「界面密度」：写本机设置并即时通知宿主刷新几何。
    fn choose_density(&mut self, value: crate::theme::Density, cx: &mut Context<Self>) {
        if self.settings.density != value {
            self.settings.density = value;
            self.persist(cx);
            cx.emit(SettingsEvent::DensityChanged(value));
            cx.notify();
        }
    }

    /// 打开自定义主题编辑器（`editing_id = None` 为新增）。
    fn open_theme_editor(
        &mut self,
        editing_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = editing_id.as_ref().and_then(|id| {
            self.settings
                .custom_themes
                .iter()
                .find(|theme| &theme.id == id)
                .cloned()
        });
        let (name, accent, mode) = match existing {
            Some(theme) => (theme.name, theme.accent, theme.mode),
            None => (
                String::new(),
                self.settings
                    .accent_color
                    .clone()
                    .unwrap_or_else(|| "#0EA5E9".to_string()),
                if self.settings.theme_mode == "light" {
                    "light".to_string()
                } else {
                    "dark".to_string()
                },
            ),
        };
        let name_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("主题名称，如：海盐蓝");
            input.set_value(name, window, cx);
            input
        });
        let accent_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("#RRGGBB");
            input.set_value(accent.clone(), window, cx);
            input
        });
        let focus = name_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        self.theme_editor = Some(ThemeDraft {
            editing_id,
            name: name_input,
            accent_input,
            accent,
            mode,
        });
        self.confirm_delete_theme = None;
        cx.notify();
    }

    /// 保存自定义主题：新增或编辑后立即应用（模式 + 强调色一起切换）。
    fn save_theme_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.theme_editor.as_ref() else {
            return;
        };
        let name = draft.name.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.section_message = Some("主题名称不能为空".into());
            cx.notify();
            return;
        }
        let accent = draft.accent_input.read(cx).value().trim().to_string();
        if settings::parse_hex_color(&accent).is_none() {
            self.section_message = Some("强调色需为 #RRGGBB".into());
            cx.notify();
            return;
        }
        let mode = draft.mode.clone();
        let editing_id = draft.editing_id.clone();
        let theme = settings::CustomTheme {
            id: editing_id
                .clone()
                .unwrap_or_else(|| format!("custom-{}", chrono::Local::now().timestamp_millis())),
            name,
            accent: if accent.starts_with('#') {
                accent
            } else {
                format!("#{accent}")
            },
            mode,
        };
        if let Some(id) = editing_id {
            if let Some(slot) = self
                .settings
                .custom_themes
                .iter_mut()
                .find(|item| item.id == id)
            {
                *slot = theme.clone();
            }
        } else {
            self.settings.custom_themes.push(theme.clone());
        }
        self.theme_editor = None;
        self.apply_custom_theme(&theme.id, window, cx);
    }

    /// 应用自定义主题：写模式 + 强调色并记为当前自定义主题。
    fn apply_custom_theme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(theme) = self
            .settings
            .custom_themes
            .iter()
            .find(|theme| theme.id == id)
            .cloned()
        else {
            return;
        };
        let mode: &'static str = if theme.mode == "light" {
            "light"
        } else {
            "dark"
        };
        let dark = mode == "dark";
        self.settings.theme_mode = mode.to_string();
        self.settings.color_palette = "custom".into();
        self.settings.accent_color = Some(theme.accent.clone());
        self.settings.current_custom_theme_id = Some(theme.id.clone());
        self.settings.follow_system_accent = false;
        theme::set_palette_preset("system");
        theme::set_accent_override(settings::parse_hex_color(&theme.accent));
        theme::set_follow_system_accent(false);
        self.palette = dark;
        theme::apply(dark, Some(window), cx);
        self.persist(cx);
        cx.emit(SettingsEvent::PaletteChanged("custom".into()));
        cx.notify();
    }

    /// 删除自定义主题；若删的是当前主题则清空选中与强调色。
    fn delete_custom_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        self.settings.custom_themes.retain(|theme| theme.id != id);
        if self.settings.current_custom_theme_id.as_deref() == Some(id) {
            self.settings.current_custom_theme_id = None;
            self.settings.accent_color = None;
            if self.settings.color_palette == "custom" {
                self.settings.color_palette = "system".into();
            }
            theme::set_palette_preset("system");
            self.persist(cx);
            cx.emit(SettingsEvent::AccentChanged(None));
        } else {
            self.persist(cx);
        }
        self.confirm_delete_theme = None;
        cx.notify();
    }

    /// 切换待办默认视图。
    fn choose_view_mode(&mut self, mode: &'static str, cx: &mut Context<Self>) {
        if self.settings.view_mode != mode {
            self.settings.view_mode = mode.to_string();
            self.persist(cx);
        }
    }

    /// 切换待办排序：优先级默认降序（高→低），其余维度清空显式方向交回默认。
    fn choose_sort_key(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if self.settings.sort_key != key {
            self.settings.sort_key = key.to_string();
            self.settings.sort_dir = if key == "priority" {
                Some("desc".to_string())
            } else {
                None
            };
            self.persist(cx);
        }
    }

    /// 切换「隐藏已完成」。
    fn set_hide_done(&mut self, hide: bool, cx: &mut Context<Self>) {
        if self.settings.hide_done != hide {
            self.settings.hide_done = hide;
            self.persist(cx);
        }
    }

    /// 把当前 settings 原子写盘；失败时把错误留在页面顶部提示条里。
    ///
    /// 高频开关走 300ms 去抖（后台只保留最新快照）；`Settings` 进程内快照
    /// 同步更新，页面内 `settings::load()` 不会读到旧值。
    fn persist(&mut self, cx: &mut Context<Self>) {
        settings::save_debounced(&self.settings);
        self.error = None;
        cx.notify();
    }

    /// 用系统文件管理器打开数据目录。
    fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        self.error = open_in_file_manager(&self.data_dir)
            .err()
            .map(|err| format!("打开数据目录失败：{err}"));
        cx.notify();
    }

    /// 扫描未引用附件（账本行无存活任务关联；只读），清单供逐项勾选清理。
    fn scan_unused_attachments(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    orbit_core::api::asset_api::list_unused_attachments(&pool)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(rows) => {
                        let count = rows.len();
                        this.unused_attachments = Some(rows);
                        this.unused_selected.clear();
                        this.pending_unused = None;
                        this.confirm_clean_unused = false;
                        this.section_message = Some(if count == 0 {
                            "没有未引用的附件".into()
                        } else {
                            format!("发现 {count} 个未引用附件")
                        });
                    }
                    Err(error) => this.error = Some(format!("扫描附件失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 勾选/取消一个未引用附件。
    fn toggle_unused_selection(&mut self, hash: &str, cx: &mut Context<Self>) {
        if self.unused_selected.contains(hash) {
            self.unused_selected.remove(hash);
        } else {
            self.unused_selected.insert(hash.to_string());
        }
        cx.notify();
    }

    /// 全选/取消全选未引用附件。
    fn select_all_unused(&mut self, selected: bool, cx: &mut Context<Self>) {
        self.unused_selected.clear();
        if selected && let Some(rows) = &self.unused_attachments {
            self.unused_selected
                .extend(rows.iter().map(|row| row.hash.clone()));
        }
        cx.notify();
    }

    /// 是否已全选未引用附件。
    fn unused_all_selected(&self) -> bool {
        self.unused_attachments.as_ref().is_some_and(|rows| {
            !rows.is_empty()
                && rows
                    .iter()
                    .all(|row| self.unused_selected.contains(&row.hash))
        })
    }

    /// 发起删除：先记下待删 hash 并展开行内二次确认。
    fn request_clean_unused(&mut self, hashes: Vec<String>, cx: &mut Context<Self>) {
        if hashes.is_empty() {
            return;
        }
        self.pending_unused = Some(hashes);
        self.confirm_clean_unused = true;
        self.arm_confirm_hold(cx);
        cx.notify();
    }

    /// 删除确认的未引用附件（执行时 core 复核关联，避免过期清单误删活跃附件）。
    fn clean_unused_attachments(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(hashes) = self.pending_unused.take() else {
            return;
        };
        self.confirm_clean_unused = false;
        self.confirm_hold_started = None;
        if hashes.is_empty() {
            cx.notify();
            return;
        }
        let handle = self.service.clone();
        let attachments = self
            .data_dir
            .join("attachments")
            .to_string_lossy()
            .into_owned();
        let removing = hashes.clone();
        cx.spawn(async move |this, cx| {
            let cleaned = handle
                .spawn(async move {
                    orbit_core::api::asset_api::delete_unused_attachments(
                        &pool,
                        &attachments,
                        &hashes,
                    )
                    .await
                    .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match cleaned {
                    Ok(count) => {
                        this.section_message = Some(format!("已清理 {count} 个未引用附件"));
                        if let Some(rows) = this.unused_attachments.as_mut() {
                            rows.retain(|row| !removing.contains(&row.hash));
                        }
                        for hash in &removing {
                            this.unused_selected.remove(hash);
                        }
                    }
                    Err(error) => this.error = Some(format!("清理附件失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 重扫日志目录（只读，供诊断分区刷新）。
    fn refresh_log_files(&mut self, cx: &mut Context<Self>) {
        self.log_dir = service::resolve_log_dir(&self.data_dir);
        self.log_files = service::list_log_files(&self.log_dir);
        cx.notify();
    }

    /// 用系统文件管理器打开日志文件/目录。
    fn open_log_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.error = open_in_file_manager(&path)
            .err()
            .map(|err| format!("打开日志失败：{err}"));
        cx.notify();
    }

    /// 同步冲突记录（本地留档；`unresolved` 行可恢复为败方版本或忽略）。
    fn load_conflicts(&mut self, cx: &mut Context<Self>) {
        if self.conflicts_loaded {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.conflicts_loaded = true;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    let list =
                        orbit_core::api::sync_conflict_api::list_conflicts(&pool, None, 200, 0)
                            .await
                            .map_err(|error| error.to_string())?;
                    let total = orbit_core::api::sync_conflict_api::count_conflicts(&pool, None)
                        .await
                        .unwrap_or(list.len() as i64);
                    let pending = orbit_core::api::sync_conflict_api::count_conflicts(
                        &pool,
                        Some("unresolved".into()),
                    )
                    .await
                    .unwrap_or_else(|_| {
                        list.iter()
                            .filter(|conflict| conflict.resolution == "unresolved")
                            .count() as i64
                    });
                    Ok::<_, String>((list, total, pending))
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match loaded {
                    Ok((conflicts, total, pending)) => {
                        this.conflicts = conflicts;
                        this.conflicts_total = total;
                        this.conflicts_pending = pending;
                    }
                    Err(error) => {
                        this.conflicts_loaded = false;
                        this.error = Some(format!("加载冲突记录失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn reload_conflicts(&mut self, cx: &mut Context<Self>) {
        self.conflicts_loaded = false;
        self.load_conflicts(cx);
    }

    fn resolve_conflict(&mut self, id: i64, restore: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        self.confirm_conflict = None;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    if restore {
                        orbit_core::api::sync_conflict_api::restore_conflict(&pool, id)
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    } else {
                        orbit_core::api::sync_conflict_api::dismiss_conflict(&pool, id)
                            .await
                            .map_err(|error| error.to_string())
                    }
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.section_message = Some(if restore {
                            "已恢复为败方版本；下次同步以该版本为准".into()
                        } else {
                            "已忽略该冲突记录".into()
                        });
                        if restore {
                            cx.emit(SettingsEvent::DataChanged);
                        }
                        this.reload_conflicts(cx);
                    }
                    Err(error) => {
                        this.error = Some(format!("处理冲突失败：{error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clear_conflicts(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        self.confirm_clear_conflicts = false;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::sync_conflict_api::clear_conflicts(&pool, None)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match result {
                    Ok(count) => {
                        this.section_message = Some(format!("已清空冲突记录（{count} 条）"));
                        this.reload_conflicts(cx);
                    }
                    Err(error) => this.error = Some(format!("清空冲突记录失败：{error}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn conflicts_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut card = widgets::card(p).child(card_header(
            p,
            "冲突记录",
            "多端同时修改同一条数据时，本机保留被覆盖的那一版；可恢复为败方版本。仅存本机，不随云同步。",
        ));

        // 筛选：待处理 / 全部（Tauri 冲突页签同语义）。列表分页截断时
        // 角标取 core 权威计数（count_conflicts），不再按当前页长度冒充总数。
        let list_pending = self
            .conflicts
            .iter()
            .filter(|conflict| conflict.resolution == "unresolved")
            .count() as i64;
        let pending_count = if self.conflicts_loaded {
            self.conflicts_pending
        } else {
            list_pending
        };
        let total_count = if self.conflicts_loaded {
            self.conflicts_total
        } else {
            self.conflicts.len() as i64
        };
        card = card.child(
            row_frame(p, false).child(label_cell(p, "筛选")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_SM))
                    .child(
                        widgets::button(
                            p,
                            "conflicts-pending",
                            format!("待处理 {pending_count}"),
                            if self.conflicts_pending_only {
                                ButtonKind::Primary
                            } else {
                                ButtonKind::Ghost
                            },
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.conflicts_pending_only = true;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::button(
                            p,
                            "conflicts-all",
                            format!("全部 {total_count}"),
                            if self.conflicts_pending_only {
                                ButtonKind::Ghost
                            } else {
                                ButtonKind::Primary
                            },
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.conflicts_pending_only = false;
                                cx.notify();
                            },
                        )),
                    ),
            ),
        );

        if self.conflicts.is_empty() {
            card = card.child(
                div()
                    .py(px(SPACE_XXL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(if self.conflicts_loaded {
                        "没有冲突记录"
                    } else {
                        "正在加载冲突记录…"
                    }),
            );
        } else {
            // P-P2-22：行数据按引用遍历，渲染帧不再克隆整张冲突表。
            for conflict in self.conflicts.iter().filter(|conflict| {
                !self.conflicts_pending_only || conflict.resolution == "unresolved"
            }) {
                let id = conflict.id;
                let pending = conflict.resolution == "unresolved";
                // 载荷损坏时与 Tauri 同口径：禁止展开与恢复，只允许忽略。
                let payload_broken = crate::logic::conflict_payload_broken(
                    &conflict.loser_payload,
                    &conflict.winner_payload,
                );
                let resolution = match conflict.resolution.as_str() {
                    "restored" => "已恢复",
                    "dismissed" => "已忽略",
                    _ => "待处理",
                };
                let table = conflict_table_label(&conflict.table_name);
                let mut row = div()
                    .id(("conflict-row", id as usize))
                    .role(Role::ListItem)
                    .aria_label(SharedString::from(format!(
                        "{table} · {} · {resolution}",
                        conflict.record_title
                    )))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .border_b_1()
                    .border_color(p.stroke)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.ink)
                                    .child(format!("{table} · {}", conflict.record_title)),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.faint)
                                    .child(format!(
                                        "{}{} · {}",
                                        resolution,
                                        if payload_broken {
                                            " · 载荷损坏"
                                        } else {
                                            ""
                                        },
                                        crate::date_utils::format_date_time(conflict.created_at)
                                    )),
                            ),
                    );
                if pending {
                    if payload_broken {
                        // 只允许忽略：恢复会把无法校验的版本写回业务表。
                        row = row
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.danger)
                                    .child("载荷损坏，无法恢复"),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    ("conflict-dismiss", id as usize),
                                    "忽略",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_conflict = Some((id, false));
                                        cx.notify();
                                    },
                                )),
                            );
                    } else if self.confirm_conflict == Some((id, true))
                        || self.confirm_conflict == Some((id, false))
                    {
                        let restore = self.confirm_conflict.is_some_and(|(_, restore)| restore);
                        row = row
                            .child(
                                widgets::button(
                                    p,
                                    ("conflict-cancel", id as usize),
                                    "取消",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_conflict = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    ("conflict-confirm", id as usize),
                                    if restore {
                                        "确认恢复"
                                    } else {
                                        "确认忽略"
                                    },
                                    if restore {
                                        ButtonKind::Primary
                                    } else {
                                        ButtonKind::DangerGhost
                                    },
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.resolve_conflict(id, restore, cx);
                                    },
                                )),
                            );
                    } else {
                        row = row
                            .child(
                                widgets::button(
                                    p,
                                    ("conflict-restore", id as usize),
                                    "恢复",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_conflict = Some((id, true));
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    ("conflict-dismiss", id as usize),
                                    "忽略",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_conflict = Some((id, false));
                                        cx.notify();
                                    },
                                )),
                            );
                    }
                }
                if !payload_broken {
                    row = row.child(
                        widgets::button(
                            p,
                            ("conflict-diff", id as usize),
                            if self.conflict_expanded == Some(id) {
                                "收起"
                            } else {
                                "详情"
                            },
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.conflict_expanded =
                                    (this.conflict_expanded != Some(id)).then_some(id);
                                cx.notify();
                            },
                        )),
                    );
                }
                card = card.child(row);
                if !payload_broken && self.conflict_expanded == Some(id) {
                    let diff =
                        conflict_field_diff(&conflict.loser_payload, &conflict.winner_payload);
                    if !diff.is_empty() {
                        let mut diff_block = div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .px(px(SPACE_LG))
                            .py(px(SPACE_MD))
                            .border_b_1()
                            .border_color(p.stroke)
                            .bg(p.background)
                            .child(
                                div()
                                    .flex()
                                    .gap(px(SPACE_LG))
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.faint)
                                    .child(div().w(px(112.)).child("字段"))
                                    .child(div().flex_1().child("本机被覆盖"))
                                    .child(div().flex_1().child("云端胜出")),
                            );
                        for (field, loser_text, winner_text) in diff {
                            diff_block = diff_block.child(
                                div()
                                    .flex()
                                    .gap(px(SPACE_LG))
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .child(
                                        div()
                                            .w(px(112.))
                                            .flex_shrink_0()
                                            .text_color(p.muted)
                                            .child(field),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(p.muted)
                                            .child(loser_text),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(p.ink)
                                            .child(winner_text),
                                    ),
                            );
                        }
                        card = card.child(diff_block);
                    }
                    let pretty = |raw: &str| {
                        serde_json::from_str::<serde_json::Value>(raw)
                            .map(|value| value.to_string())
                            .unwrap_or_else(|_| "载荷损坏，无法解析".to_string())
                    };
                    card = card.child(
                        div()
                            .flex()
                            .gap(px(SPACE_LG))
                            .px(px(SPACE_LG))
                            .py(px(SPACE_MD))
                            .border_b_1()
                            .border_color(p.stroke)
                            .bg(p.background)
                            .child(conflict_payload_column(
                                p,
                                "本机被覆盖的版本",
                                &pretty(&conflict.loser_payload),
                            ))
                            .child(conflict_payload_column(
                                p,
                                "云端胜出版本",
                                &pretty(&conflict.winner_payload),
                            )),
                    );
                }
            }
        }

        let mut footer = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .px(px(SPACE_LG))
            .py(px(SPACE_MD));
        footer = footer.child(
            div()
                .flex_1()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child("清空只删除本地留档，不影响业务数据。"),
        );
        if self.confirm_clear_conflicts {
            footer = footer
                .child(
                    widgets::button(p, "conflicts-clear-cancel", "取消", ButtonKind::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.confirm_clear_conflicts = false;
                            cx.notify();
                        })),
                )
                .child(
                    widgets::button(
                        p,
                        "conflicts-clear-confirm",
                        "确认清空",
                        ButtonKind::DangerGhost,
                    )
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.clear_conflicts(cx)),
                    ),
                );
        } else if !self.conflicts.is_empty() {
            footer = footer.child(
                widgets::button(p, "conflicts-clear", "清空记录", ButtonKind::DangerGhost)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.confirm_clear_conflicts = true;
                        cx.notify();
                    })),
            );
        }
        card.child(footer).into_any_element()
    }

    /// 内容区按分区分发渲染。
    fn render_section(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.section {
            SettingsSection::Appearance => self.appearance_card(p, window, cx),
            SettingsSection::Data => self.data_card(p, window, cx),
            SettingsSection::Todo => self.todo_card(p, window, cx),
            SettingsSection::Calendar => self.calendar_card(p, cx),
            SettingsSection::Security => self.security_card(p, window, cx),
            SettingsSection::Sync => self.sync_card(p, window, cx),
            SettingsSection::Backup => self.backup_card(p, window, cx),
            SettingsSection::Shortcuts => shortcuts_card(p),
            SettingsSection::Templates => self.templates_card(p, window, cx),
            SettingsSection::SyncConflicts => self.conflicts_card(p, cx),
            SettingsSection::Notifications => self.notifications_card(p, cx),
            SettingsSection::Diagnostics => self.diagnostics_card(p, cx),
            SettingsSection::TestData => self.test_data_card(p, cx),
            SettingsSection::About => self.about_card(p, cx),
        }
    }

    /// 日历分区：core 节假日记账（上次更新 / 上次尝试 / 连续失败 / 自动更新开关）
    /// + 内置节假日条目数。日历视图本身读取同一份 core 数据。
    fn calendar_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let meta = self.holiday.clone();
        let auto = meta.as_ref().map(|m| m.auto_enabled).unwrap_or(true);
        let last_update = meta
            .as_ref()
            .map(|m| format_time_ms(m.last_update_ms))
            .unwrap_or_else(|| "—".to_string());
        let last_attempt = meta
            .as_ref()
            .map(|m| format_time_ms(m.last_attempt_ms))
            .unwrap_or_else(|| "—".to_string());
        let failures = meta.as_ref().map(|m| m.failure_count).unwrap_or(0);
        let next_due = meta
            .as_ref()
            .map(|m| {
                if m.auto_enabled {
                    "本月首次启动 / 新月首次启动时自动拉取"
                } else {
                    "自动更新已关闭，仅手动更新"
                }
            })
            .unwrap_or("等待数据");

        let mut card = widgets::card(p)
            .child(card_header(
                p,
                "日历",
                "任务日期的语义底座：节假日的放假日与调休补班日由 orbit-core 缓存，日历视图按同一份数据渲染。",
            ))
            .child(info_row(p, "内置节假日", SharedString::from(format!(
                "{} 条（{} 年，无需联网）",
                self.holiday_builtin,
                orbit_core::api::holiday_api::HOLIDAY_BUILTIN_YEAR
            )), false))
            .child(info_row(p, "上次更新", SharedString::from(last_update), false))
            .child(info_row(p, "上次尝试", SharedString::from(last_attempt), false))
            .child(info_row(
                p,
                "连续失败",
                SharedString::from(if failures > 0 {
                    format!("{failures} 次（失败不影响已缓存数据）")
                } else {
                    "0 次".to_string()
                }),
                false,
            ))
            .child(info_row(p, "更新时机", SharedString::from(next_due), true));
        let holiday_rows = self.holiday_rows.clone();
        for (year, count) in self.holiday_years.clone() {
            let expanded = self.holiday_expanded_year == Some(year);
            card = card.child(
                row_frame(p, false)
                    .id(("holiday-year", year as usize))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.holiday_expanded_year = if this.holiday_expanded_year == Some(year) {
                            None
                        } else {
                            Some(year)
                        };
                        cx.notify();
                    }))
                    .child(label_cell(p, format!("{year} 年（{count} 条）")))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button_small(
                                    p,
                                    SharedString::from(format!("holiday-refresh-{year}")),
                                    "更新该年",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        cx.stop_propagation();
                                        this.fetch_holiday_year_now(year, cx)
                                    },
                                )),
                            )
                            .child(widgets::glyph(
                                if expanded {
                                    widgets::icons::CHEVRON_UP
                                } else {
                                    widgets::icons::CHEVRON_DOWN
                                },
                                12.,
                            )),
                    ),
            );
            if expanded {
                let mut days = div()
                    .flex()
                    .flex_col()
                    .px(px(SPACE_XL))
                    .pb(px(SPACE_MD))
                    .gap(px(SPACE_XXS));
                for item in holiday_rows.iter().filter(|row| row.year == year) {
                    days = days.child(holiday_item_row(p, item));
                }
                card = card.child(days);
            }
        }
        let now_year = {
            use chrono::Datelike as _;
            chrono::Local::now().year()
        };
        let max_year = orbit_core::api::holiday_api::holiday_fetch_year_max(now_year);
        let year_buttons: Vec<i32> = (now_year.saturating_sub(1)..=now_year + 1)
            .filter(|year| *year <= max_year)
            .collect();
        if !year_buttons.is_empty() {
            card = card.child(
                row_frame(p, false).child(label_cell(p, "按年补写")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_SM))
                        .children(year_buttons.into_iter().map(|year| {
                            widgets::button_small(
                                p,
                                SharedString::from(format!("holiday-fetch-{year}")),
                                SharedString::from(format!("{year}")),
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.fetch_holiday_year_now(year, cx)
                                },
                            ))
                        }))
                        // F4：范围批量补写（去年–今年–明年，core 范围接口）。
                        .child(
                            widgets::button_small(
                                p,
                                "holiday-fetch-range",
                                "更新三年",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    let start = now_year.saturating_sub(1);
                                    let end = (now_year + 1).min(max_year);
                                    this.fetch_holiday_range_now(start, end, cx)
                                },
                            )),
                        ),
                ),
            );
        }
        // A19：自选起止年补写（core 范围接口；提交前 min/max 排序，可取消）。
        let min_year = orbit_core::api::holiday_api::HOLIDAY_FETCH_YEAR_MIN;
        let years: Vec<i32> = (min_year..=max_year).collect();
        let start_years = years.clone();
        let start_options: Vec<crate::ui::select::SelectOption> = years
            .iter()
            .map(|year| {
                crate::ui::select::SelectOption::new(
                    SharedString::from(year.to_string()),
                    *year == self.holiday_range_start,
                )
            })
            .collect();
        let end_years = years.clone();
        let end_options: Vec<crate::ui::select::SelectOption> = years
            .iter()
            .map(|year| {
                crate::ui::select::SelectOption::new(
                    SharedString::from(year.to_string()),
                    *year == self.holiday_range_end,
                )
            })
            .collect();
        let entity = cx.entity();
        let start_entity = entity.clone();
        let end_entity = entity;
        let busy = self.holiday_range_busy;
        let range_start = self.holiday_range_start;
        let range_end = self.holiday_range_end;
        card = card.child(
            row_frame(p, false).child(label_cell(p, "补写范围")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_SM))
                    .child(crate::ui::select::select_button(
                        p,
                        cx,
                        "holiday-range-start",
                        SharedString::from(range_start.to_string()),
                        start_options,
                        move |index, _window, cx| {
                            if let Some(year) = start_years.get(index).copied() {
                                start_entity
                                    .update(cx, |this, cx| this.set_holiday_range_start(year, cx));
                            }
                        },
                    ))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("至"),
                    )
                    .child(crate::ui::select::select_button(
                        p,
                        cx,
                        "holiday-range-end",
                        SharedString::from(range_end.to_string()),
                        end_options,
                        move |index, _window, cx| {
                            if let Some(year) = end_years.get(index).copied() {
                                end_entity
                                    .update(cx, |this, cx| this.set_holiday_range_end(year, cx));
                            }
                        },
                    ))
                    .child(if busy {
                        widgets::button_small(p, "holiday-range-cancel", "取消", ButtonKind::Ghost)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.cancel_holiday_range(cx)
                            }))
                    } else {
                        widgets::button_small(p, "holiday-range-fetch", "获取", ButtonKind::Ghost)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.fetch_holiday_range_now(range_start, range_end, cx)
                            }))
                    }),
            ),
        );
        // Tauri `use-holiday-progress` 同口径：范围补写在途或留有终态时显示
        // 文案 +（已知总量时）进度条；在途可取消，终态可收起。
        if busy || self.holiday_progress.is_some() {
            let label = self
                .holiday_progress
                .as_ref()
                .map(crate::logic::holiday_progress_label)
                .unwrap_or_else(|| "准备中…".to_string());
            let ratio = self
                .holiday_progress
                .as_ref()
                .and_then(crate::logic::holiday_progress_percent);
            let bar = match ratio {
                Some(ratio) => widgets::progress(p, ratio).into_any_element(),
                None => crate::ui::spinner::spinner(p, 14.),
            };
            card = card.child(
                div()
                    .mx(px(SPACE_XL))
                    .mb(px(SPACE_MD))
                    .p(px(SPACE_MD))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_SM))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.ink)
                                    .child(label),
                            )
                            .child(if busy {
                                widgets::button_small(
                                    p,
                                    "holiday-progress-cancel",
                                    "取消",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.cancel_holiday_range(cx)
                                }))
                                .into_any_element()
                            } else {
                                widgets::button_small(
                                    p,
                                    "holiday-progress-clear",
                                    "收起",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.holiday_progress = None;
                                    cx.notify();
                                }))
                                .into_any_element()
                            }),
                    )
                    .child(bar),
            );
        }
        card = card.child(
            row_frame(p, true)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.ink)
                                .child("自动更新节假日"),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("每月首次启动时向 timor.tech 拉取当年（12 月起含明年）节假日；关闭后仅保留手动与按年补写。"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_SM))
                        .child(
                            widgets::button(
                                p,
                                "settings-holiday-update",
                                "立即更新",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.update_holidays_now(cx)
                            })),
                        )
                        .child(
                            widgets::button(
                                p,
                                "settings-holiday-auto",
                                if auto { "自动：已开启" } else { "自动：已关闭" },
                                if auto {
                                    ButtonKind::Primary
                                } else {
                                    ButtonKind::Secondary
                                },
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.set_holiday_auto(!auto, cx)
                            })),
                        ),
                ),
        );
        if let Some(message) = &self.section_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 快捷键分区：与 React 版「设置 → 快捷键」同一张只读清单（三组）。
    fn templates_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut card = widgets::card(p).child(card_header(
            p,
            "模板",
            "任务模板存于 orbit-core 的 todo_templates 表；模板是自包含 JSON（标题 / 备注 / 优先级 / 截止偏移 / 子任务），不引用项目与标签 id。",
        ));
        card = card.child(
            row_frame(p, false)
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("模板是自包含 JSON：套用时不会引用当前项目/标签 id。"),
                )
                .child(
                    widgets::button(p, "template-new", "新建模板", ButtonKind::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_template_editor(None, window, cx)
                        }),
                    ),
                ),
        );
        if self.templates.is_empty() {
            card = card.child(empty_row(
                p,
                if self.templates_loaded {
                    "还没有任务模板。新建一个，把常用任务骨架存下来。"
                } else {
                    "正在读取模板列表…"
                },
            ));
        } else {
            for template in &self.templates {
                let subtitle = template_summary(&template.payload);
                let id = template.id;
                let confirming = self.confirm_delete_template == Some(id);
                card = card.child(
                    row_frame(p, true)
                        .id(("template-row", id as usize))
                        .role(Role::ListItem)
                        .aria_label(SharedString::from(format!(
                            "{} · {subtitle}",
                            template.name
                        )))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(crate::theme::font(FONT_SM))
                                        .text_color(p.ink)
                                        .child(SharedString::from(template.name.clone())),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(p.muted)
                                        .child(SharedString::from(subtitle)),
                                ),
                        )
                        .child(if confirming {
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        format!("template-delete-cancel-{id}"),
                                        "取消",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_delete_template = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        format!("template-delete-confirm-{id}"),
                                        "确认删除",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            this.delete_template(id, cx)
                                        },
                                    )),
                                )
                        } else {
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        format!("edit-template-{id}"),
                                        "编辑",
                                        ButtonKind::Ghost,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            this.open_template_editor(Some(id), window, cx)
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        format!("delete-template-{id}"),
                                        "删除",
                                        ButtonKind::DangerGhost,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_delete_template = Some(id);
                                            cx.notify();
                                        },
                                    )),
                                )
                        }),
                );
            }
        }
        card = card.child(card_footer(
            p,
            "在这里新增、编辑或删除任务模板（名称 + 默认项目/标签/优先级/截止偏移/描述）。",
        ));
        if let Some(message) = &self.section_message {
            card = card.child(message_line(p, message));
        }

        let mut root = div().flex().flex_col().gap(px(SPACE_XL)).child(card);
        if self.template_editor_open {
            root = root.child(self.template_editor_card(p, window, cx));
        }
        root.into_any_element()
    }

    /// 模板编辑器卡：名称 + 五字段草稿（标题/备注/优先级/截止偏移/子任务）。
    fn template_editor_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let priority = match self.template_priority {
            1 => "1",
            2 => "2",
            3 => "3",
            4 => "4",
            5 => "5",
            _ => "0",
        };
        widgets::card(p)
            .child(card_header(
                p,
                if self.template_editing_id.is_some() {
                    "编辑模板"
                } else {
                    "新建模板"
                },
                "只保存有值字段；空字符串不会写进 payload。",
            ))
            .child(self.input_row(p, "名称", &self.template_name, false, window, cx))
            .child(self.input_row(p, "标题", &self.template_title, false, window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "备注")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .rounded(px(theme::RADIUS_SM))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .p(px(SPACE_SM))
                        .child(
                            Textarea::new(&self.template_notes)
                                .appearance(false)
                                .bordered(false)
                                .text_size(crate::theme::font(FONT_SM))
                                .h(px(64.)),
                        ),
                ),
            )
            .child(segmented_row(
                p,
                "优先级",
                "template-priority",
                &TEMPLATE_PRIORITIES,
                priority,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.template_priority = value.parse().unwrap_or(0);
                        cx.notify();
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(self.input_row(p, "截止偏移", &self.template_due_offset, false, window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "子任务")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .rounded(px(theme::RADIUS_SM))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .p(px(SPACE_SM))
                        .child(
                            Textarea::new(&self.template_subtasks)
                                .appearance(false)
                                .bordered(false)
                                .text_size(crate::theme::font(FONT_SM))
                                .h(px(80.)),
                        ),
                ),
            )
            .child(
                row_frame(p, true)
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("截止偏移单位：天（可正可负，套用时按今天加减）。"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(SPACE_MD))
                            .child(
                                widgets::button(
                                    p,
                                    "template-editor-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.close_template_editor(cx)
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "template-editor-save",
                                    "保存",
                                    ButtonKind::Primary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.save_template(cx),
                                )),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// 通知分区：`notification_log` 最近 50 条 + 清空。
    fn notifications_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut card = widgets::card(p).child(card_header(
            p,
            "通知",
            "提醒到期 / 贪睡 / 完成与启动跳过的轨迹记录在本地通知日志里，只留在本机，不上报。\
             Windows 关机后仍由系统计划通知提醒；macOS/Linux 仅在应用运行时提醒。",
        ));
        if self.notifications.is_empty() {
            card = card.child(empty_row(
                p,
                if self.notifications_loaded {
                    "还没有通知记录。提醒到期后会在此留下一条。"
                } else {
                    "正在读取通知历史…"
                },
            ));
        } else {
            card = card.child(info_row(
                p,
                "记录数",
                SharedString::from(format!("最近 {} 条", self.notifications.len())),
                false,
            ));
            for (index, row) in self.notifications.iter().enumerate() {
                card = card.child(
                    row_frame(p, true)
                        .id(("notification-row", index))
                        .role(Role::ListItem)
                        .aria_label(SharedString::from(format!(
                            "{} · {}",
                            notification_kind_label(&row.kind),
                            row.task_title
                        )))
                        .child(
                            div()
                                .w(px(76.))
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.faint)
                                .child(SharedString::from(notification_kind_label(&row.kind))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.ink)
                                .child(SharedString::from(row.task_title.clone())),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.faint)
                                .child(SharedString::from(format_time_ms(row.created_at))),
                        ),
                );
            }
            card = card.child(
                row_frame(p, true)
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(if self.confirm_clear_notifications {
                                "将删除全部本地通知记录，此操作不可撤销（不影响任务数据与云同步）。"
                            } else {
                                ""
                            }),
                    )
                    .when(self.confirm_clear_notifications, |row| {
                        row.child(
                            widgets::button(p, "notif-clear-cancel", "取消", ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.confirm_clear_notifications = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            widgets::button(
                                p,
                                "notif-clear-confirm",
                                "确认清空",
                                ButtonKind::Danger,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| this.clear_notifications(cx),
                            )),
                        )
                    })
                    .when(!self.confirm_clear_notifications, |row| {
                        row.child(
                            widgets::button(
                                p,
                                "settings-clear-notifications",
                                "清空通知历史",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.confirm_clear_notifications = true;
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            );
        }
        if let Some(message) = &self.section_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 测试数据分区（DEV-only 内容；与 Tauri 独立 test-data 分类对齐）。
    fn test_data_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        #[cfg(not(debug_assertions))]
        let _ = cx;
        let card = widgets::card(p).child(card_header(
            p,
            "测试数据",
            "开发构建专用的示例数据播种与清除入口；生产构建不编译该能力。",
        ));
        #[cfg(debug_assertions)]
        let card = card.child(self.dev_seed_section(p, cx));
        #[cfg(not(debug_assertions))]
        let card = card.child(
            row_frame(p, false).child(
                div()
                    .flex_1()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("生产构建不提供测试数据播种入口"),
            ),
        );
        card.into_any_element()
    }

    /// 诊断分区：core 诊断快照（库体积 / 表行数 / 墓碑 / 附件缓存）。
    fn diagnostics_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut card = widgets::card(p).child(card_header(
            p,
            "诊断",
            "排障用的只读快照：库体积、各同步表活行数、墓碑行数与附件缓存占用。全部在本机计算，不上报。",
        ));
        card = card.child(
            row_frame(p, false)
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("快照与 Mica 读数在本机采集"),
                )
                .child(
                    widgets::button(p, "settings-diagnostics-refresh", "刷新", ButtonKind::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.refresh_diagnostics(cx)
                        })),
                ),
        );
        match &self.diagnostics {
            Some(snapshot) => {
                card = card
                    .child(info_row(
                        p,
                        "数据库体积",
                        SharedString::from(format_bytes(snapshot.db_size_bytes)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "墓碑行数",
                        SharedString::from(format!("{} 行（软删待同步）", snapshot.tombstone_rows)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "附件缓存",
                        SharedString::from(format!(
                            "{}（{} 个文件）",
                            format_bytes(snapshot.attachment_cache_bytes),
                            snapshot.attachment_cache_files
                        )),
                        false,
                    ));
                card = card.child(section_subtitle(p, "云端存储"));
                if self.record.is_some() {
                    card = card.child(
                        row_frame(p, false)
                            .child(label_cell(p, "孤儿数据桶"))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(SPACE_MD))
                                    .child(
                                        div()
                                            .text_size(crate::theme::font(FONT_TINY))
                                            .text_color(p.muted)
                                            .child(
                                                "清单未引用、写入超 24 小时的分桶（只动 tables/）",
                                            ),
                                    )
                                    .child(
                                        widgets::button(
                                            p,
                                            "diagnostics-chunk-gc",
                                            "回收孤儿数据桶",
                                            ButtonKind::Secondary,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.confirm_chunk_gc = true;
                                                this.arm_confirm_hold(cx);
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    );
                    if self.confirm_chunk_gc {
                        card = card.child(
                    row_frame(p, false)
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.danger)
                                .child(SharedString::from(if self.confirm_hold_remaining() > 0 {
                                    format!(
                                        "请阅读后果（{}s）：确认回收孤儿数据分桶？只删除同步清单已不再引用、且写入超过 24 小时的 tables/ 分桶；附件对象不受影响。",
                                        self.confirm_hold_remaining()
                                    )
                                } else {
                                    "确认回收孤儿数据分桶？只删除同步清单已不再引用、且写入超过 24 小时的 tables/ 分桶；附件对象不受影响。".to_string()
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        "diagnostics-chunk-gc-cancel",
                                        "取消",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_chunk_gc = false;
                                            this.confirm_hold_started = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "diagnostics-chunk-gc-confirm",
                                        if self.chunk_gc_busy {
                                            "回收中…"
                                        } else {
                                            "确认回收"
                                        },
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            if this.confirm_hold_remaining() == 0 {
                                                this.confirm_hold_started = None;
                                                this.run_chunk_gc(cx);
                                            }
                                        },
                                    )),
                                ),
                        ),
                );
                    }
                    card = card.child(
                row_frame(p, false)
                    .child(label_cell(p, "单向同步"))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .when_some(self.diag_sync_busy, |row, mode| {
                                row.child(
                                    div()
                                        .text_size(crate::theme::font(FONT_TINY))
                                        .text_color(p.muted)
                                        .child(if mode == "push" {
                                            "仅推送进行中…"
                                        } else {
                                            "先拉后推进行中…"
                                        }),
                                )
                            })
                            .child(
                                widgets::button(
                                    p,
                                    "diagnostics-sync-push",
                                    "仅推送",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.run_diag_sync("push", cx)
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "diagnostics-sync-pull",
                                    "先拉后推",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.run_diag_sync("pull", cx)
                                    },
                                )),
                            ),
                    ),
            )
            .child(card_footer(
                p,
                "云端附件清理见「数据」分区。单向同步只用于判断卡在拉取还是推送，会跳过另一侧，不要当作常规同步使用；两项都需同步密码已解锁。",
            ));
                } else {
                    card = card.child(empty_row(p, "尚未配置云同步（WebDAV / S3）"));
                }

                // 环境信息（与 Tauri 诊断页对齐）：版本/设备 ID/平台，只读。
                card = card.child(section_subtitle(p, "环境"));
                card = card
                    .child(info_row(
                        p,
                        "应用版本",
                        SharedString::from(format!("v{}", crate::updater::CURRENT_VERSION)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "设备 ID",
                        SharedString::from(service::backup_device_id()),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "系统",
                        SharedString::from(format!(
                            "{} · {}",
                            std::env::consts::OS,
                            std::env::consts::ARCH
                        )),
                        false,
                    ));
                card = card.child(section_subtitle(p, "Mica 材质读数"));
                if let Some(mica) = self.mica.clone() {
                    card = card
                        .child(info_row(
                            p,
                            "平台",
                            SharedString::from(mica.platform),
                            false,
                        ))
                        .child(info_row(
                            p,
                            "Windows 版本",
                            SharedString::from(mica.windows_version.unwrap_or_else(|| "—".into())),
                            false,
                        ))
                        .child(info_row(
                            p,
                            "Mica 支持",
                            SharedString::from(match mica.mica_supported {
                                Some(true) => "是（build ≥ 22000）",
                                Some(false) => "否",
                                None => "非 Windows / 未读取",
                            }),
                            false,
                        ))
                        .child(info_row(
                            p,
                            "系统透明效果",
                            SharedString::from(match mica.transparency_enabled {
                                Some(true) => "已开启",
                                Some(false) => "已关闭（Mica 不会渲染）",
                                None => "未读取",
                            }),
                            false,
                        ))
                        .child(info_row(
                            p,
                            "请求材质",
                            SharedString::from(mica.requested),
                            false,
                        ))
                        .child(info_row(p, "采集结果", SharedString::from(mica.note), true));
                } else {
                    card = card.child(empty_row(p, "尚未采集 Mica 读数，点刷新重试"));
                }

                let mut table = div().flex().flex_col();
                for row in &snapshot.table_rows {
                    table = table.child(
                        row_frame(p, false)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(SharedString::from(row.table.clone())),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.ink)
                                    .child(SharedString::from(row.rows.to_string())),
                            ),
                    );
                }
                card = card.child(section_subtitle(p, "各表活行数")).child(table);
            }
            None => {
                card = card.child(empty_row(
                    p,
                    if self.diagnostics_loaded {
                        "暂无诊断数据。"
                    } else {
                        "正在采集诊断快照…"
                    },
                ));
            }
        }
        card = card.child(section_subtitle(p, "诊断日志")).child(
            row_frame(p, false)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(SharedString::from(
                            self.log_dir.to_string_lossy().into_owned(),
                        )),
                )
                .child(
                    widgets::button(p, "settings-log-refresh", "刷新", ButtonKind::Ghost).on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_log_files(cx)),
                    ),
                )
                .child(
                    widgets::button(
                        p,
                        "settings-log-open-dir",
                        "打开目录",
                        ButtonKind::Secondary,
                    )
                    .on_click(cx.listener(
                        |this, _: &ClickEvent, _window, cx| {
                            this.open_log_path(this.log_dir.clone(), cx)
                        },
                    )),
                ),
        );
        if self.log_files.is_empty() {
            card = card.child(empty_row(
                p,
                "日志目录暂无文件；可用 ORBIT_LOG_DIR 重定向（日志落 app_log.log，崩溃现场落 crash.log）。",
            ));
        } else {
            let mut logs = div().flex().flex_col();
            for file in &self.log_files {
                let path = file.path.clone();
                logs = logs.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .px(px(SPACE_LG))
                        .py(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.ink)
                                .child(SharedString::from(file.name.clone())),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(SharedString::from(format_time_ms(file.modified_ms))),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(SharedString::from(format_bytes(file.size as i64))),
                        )
                        .child(
                            widgets::button(
                                p,
                                format!("settings-log-open-{}", file.name),
                                "打开",
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.open_log_path(path.clone(), cx)
                                },
                            )),
                        ),
                );
            }
            card = card.child(logs);
        }
        if let Some(message) = &self.section_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// DEV-only 测试数据播种区：300 / 1,200 / 5,000 三档 + 清除。
    ///
    /// release 构建整段不编译；core 的 `dev_seed_api` 幂等（按 uuid 前缀先清
    /// 上一批，不碰手工数据），入口只此一处。
    #[cfg(debug_assertions)]
    fn dev_seed_section(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        const SCALES: [(i64, &str); 3] = [(300, "300"), (1_200, "1,200"), (5_000, "5,000")];
        let mut block = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .pt(px(SPACE_MD))
            .border_t_1()
            .border_color(p.stroke)
            .child(section_subtitle(p, "测试数据（仅开发构建）"))
            .child(
                div()
                    .px(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("一键写入覆盖列表/看板/日历/统计/回收站的示例项目、标签、任务、子任务、提醒、评论与关联；生成前先清上一批，不碰手工数据。"),
            );
        let mut scales = div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .px(px(SPACE_LG));
        for (tasks, label) in SCALES {
            let selected = self.dev_seed_tasks == tasks;
            let kind = if selected {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            };
            let mut button = widgets::button(p, format!("dev-seed-scale-{tasks}"), label, kind);
            if self.dev_seed_busy {
                button = button.opacity(0.55);
            } else {
                button = button.on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.dev_seed_tasks = tasks;
                    cx.notify();
                }));
            }
            scales = scales.child(button);
        }
        block = block.child(scales);
        let actions = div()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .px(px(SPACE_LG));
        if self.dev_seed_busy {
            return block.child(
                actions
                    .child(
                        widgets::button(p, "dev-seed-run", "生成中…", ButtonKind::Primary)
                            .opacity(0.55),
                    )
                    .child(
                        widgets::button(p, "dev-seed-clear", "清除示例数据", ButtonKind::Secondary)
                            .opacity(0.55),
                    ),
            );
        }
        if let Some((confirm_clear, step)) = self.dev_seed_confirm {
            let action = if confirm_clear {
                crate::logic::DevSeedAction::Clear
            } else {
                crate::logic::DevSeedAction::Seed
            };
            let copy = crate::logic::dev_seed_confirm_copy(action, step, self.dev_seed_tasks);
            let hold = self.dev_seed_hold_remaining();
            let confirm_label = if hold > 0 {
                format!("请阅读后果（{hold}s）")
            } else {
                copy.confirm_label.to_string()
            };
            let confirm_button = if hold > 0 {
                widgets::button(
                    p,
                    "dev-seed-confirm",
                    confirm_label,
                    ButtonKind::DangerGhost,
                )
                .opacity(0.55)
            } else {
                widgets::button(
                    p,
                    "dev-seed-confirm",
                    confirm_label,
                    ButtonKind::DangerGhost,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if step < 2 {
                        this.dev_seed_confirm = Some((confirm_clear, 2));
                        this.arm_dev_seed_hold(cx);
                        cx.notify();
                    } else {
                        this.dev_seed_confirm = None;
                        this.dev_seed_hold_started = None;
                        this.run_dev_seed(confirm_clear, cx);
                    }
                }))
            };
            return block.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_SM))
                    .px(px(SPACE_LG))
                    .child(
                        div()
                            .text_size(crate::theme::font(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(SharedString::from(copy.title)),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(SharedString::from(copy.description)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button(p, "dev-seed-cancel", "取消", ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.dev_seed_confirm = None;
                                        this.dev_seed_hold_started = None;
                                        cx.notify();
                                    })),
                            )
                            .child(confirm_button),
                    ),
            );
        }
        block.child(
            actions
                .child(
                    widgets::button(p, "dev-seed-run", "生成示例数据", ButtonKind::Primary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.dev_seed_confirm = Some((false, 1));
                            this.arm_dev_seed_hold(cx);
                            cx.notify();
                        })),
                )
                .child(
                    widgets::button(p, "dev-seed-clear", "清除示例数据", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.dev_seed_confirm = Some((true, 1));
                            this.arm_dev_seed_hold(cx);
                            cx.notify();
                        })),
                ),
        )
    }

    /// 测试数据确认剩余冷静秒数（0 = 可确认）。
    #[cfg(debug_assertions)]
    fn dev_seed_hold_remaining(&self) -> u64 {
        self.dev_seed_hold_started
            .map(|started| DEV_SEED_HOLD_SECS.saturating_sub(started.elapsed().as_secs()))
            .unwrap_or(0)
    }

    /// 开启当前确认步的 3s 冷静期并驱动每秒重绘（Tauri DangerousConfirmDialog 同口径）。
    #[cfg(debug_assertions)]
    fn arm_dev_seed_hold(&mut self, cx: &mut Context<Self>) {
        self.dev_seed_hold_started = Some(std::time::Instant::now());
        cx.spawn(async move |this, cx| {
            for _ in 0..(DEV_SEED_HOLD_SECS * 4) {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        cx.notify();
                        this.dev_seed_confirm.is_some() && this.dev_seed_hold_remaining() > 0
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    /// DEV-only 播种/清除（`clear = true` 只清）。大档位在后台事务里跑，
    /// 完成后发 `DataChanged` 让宿主重载快照。
    #[cfg(debug_assertions)]
    fn run_dev_seed(&mut self, clear: bool, cx: &mut Context<Self>) {
        if self.dev_seed_busy {
            return;
        }
        self.dev_seed_confirm = None;
        self.dev_seed_hold_started = None;
        let Some(pool) = self.pool.clone() else {
            self.section_message = Some("数据库尚未就绪".into());
            cx.notify();
            return;
        };
        let tasks = self.dev_seed_tasks;
        self.dev_seed_busy = true;
        self.section_message = Some(if clear {
            "正在清除示例数据…".into()
        } else {
            format!("正在写入 {tasks} 条示例任务…（大档位需要一段时间）")
        });
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    use orbit_core::api::dev_seed_api;
                    if clear {
                        dev_seed_api::clear_demo_data(&pool)
                            .await
                            .map(|result| (result.removed.total(), result.elapsed_ms))
                            .map_err(|error| error.to_string())
                    } else {
                        let plan = dev_seed_api::DevSeedPlan { tasks };
                        dev_seed_api::seed_demo_data(&pool, &plan)
                            .await
                            .map(|result| (result.created.total(), result.elapsed_ms))
                            .map_err(|error| error.to_string())
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.dev_seed_busy = false;
                match result {
                    Ok((rows, elapsed_ms)) => {
                        this.section_message = Some(if clear {
                            format!("已清除 {rows} 行示例数据（用时 {elapsed_ms} ms）")
                        } else {
                            format!("已写入 {rows} 行示例数据（用时 {elapsed_ms} ms）")
                        });
                        cx.emit(SettingsEvent::DataChanged);
                    }
                    Err(error) => {
                        this.section_message = Some(format!(
                            "{}失败：{error}",
                            if clear {
                                "清除测试数据"
                            } else {
                                "生成测试数据"
                            }
                        ));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 自定义主题区（F22）：卡片网格 + 新增/编辑/删除（删除走行内确认）。
    fn custom_themes_section(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let themes = self.settings.custom_themes.clone();
        let current = self.settings.current_custom_theme_id.clone();
        const THEME_ACCENTS: [(&str, &str); 7] = [
            ("蓝", "#0067C0"),
            ("青", "#0A8F8F"),
            ("绿", "#2E9E5B"),
            ("橙", "#D97706"),
            ("红", "#C42B1C"),
            ("紫", "#7C4DFF"),
            ("粉", "#D6336C"),
        ];

        let mut section = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_MD))
            .pt(px(SPACE_MD))
            .border_t_1()
            .border_color(p.stroke)
            .child(section_subtitle(p, "自定义主题"));
        let mut grid = div().flex().flex_wrap().gap(px(SPACE_MD)).px(px(SPACE_LG));
        for theme in &themes {
            let selected = current.as_deref() == Some(theme.id.as_str());
            let accent: Hsla = settings::parse_hex_color(&theme.accent)
                .map(|value| Hsla::from(rgb(value)))
                .unwrap_or(p.accent);
            let base: Hsla = if theme.mode == "light" {
                Hsla::from(rgb(0xFAFAFA))
            } else {
                Hsla::from(rgb(0x18181B))
            };
            let id_for_apply = theme.id.clone();
            let id_for_edit = theme.id.clone();
            let id_for_delete = theme.id.clone();
            let mut card = div()
                .id(SharedString::from(format!("theme-card-{}", theme.id)))
                .w(px(168.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(8.))
                .rounded(px(theme::RADIUS_MD))
                .border_1()
                .border_color(if selected { p.accent } else { p.stroke })
                .bg(if selected { p.accent_soft() } else { p.control })
                .cursor_pointer()
                .hover(move |style| style.border_color(p.muted))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.apply_custom_theme(&id_for_apply, window, cx)
                }))
                .child(
                    div()
                        .flex()
                        .h(px(28.))
                        .rounded(px(theme::RADIUS_SM))
                        .overflow_hidden()
                        .child(div().flex_1().bg(accent))
                        .child(div().flex_1().bg(base)),
                )
                .child(
                    div().flex().items_center().justify_between().child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(if selected { p.accent } else { p.ink })
                            .child(theme.name.clone()),
                    ),
                );
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        widgets::icon_button(
                            p,
                            SharedString::from(format!("theme-edit-{}", id_for_edit)),
                            "icons/pencil.svg",
                            20.,
                            false,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_theme_editor(Some(id_for_edit.clone()), window, cx);
                            },
                        )),
                    )
                    .child(
                        widgets::icon_button(
                            p,
                            SharedString::from(format!("theme-delete-{}", id_for_delete)),
                            icons::TRASH,
                            20.,
                            false,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.confirm_delete_theme = Some(id_for_delete.clone());
                                cx.notify();
                            },
                        )),
                    ),
            );
            grid = grid.child(card);
        }
        grid = grid.child(
            div()
                .id("theme-add")
                .w(px(168.))
                .h(px(88.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(theme::RADIUS_MD))
                .border_1()
                .border_color(p.stroke)
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover).text_color(p.ink))
                .child("+ 添加自定义")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_theme_editor(None, window, cx)
                })),
        );
        section = section.child(grid);

        if let Some(id) = self.confirm_delete_theme.clone() {
            let name = themes
                .iter()
                .find(|theme| theme.id == id)
                .map(|theme| theme.name.clone())
                .unwrap_or_default();
            section = section.child(
                row_frame(p, false)
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.danger)
                            .child(SharedString::from(format!(
                                "删除自定义主题「{name}」？删除后不可恢复。"
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(SPACE_MD))
                            .child(
                                widgets::button(
                                    p,
                                    "theme-delete-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_delete_theme = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "theme-delete-confirm",
                                    "删除",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.delete_custom_theme(&id, cx)
                                    },
                                )),
                            ),
                    ),
            );
        }

        if let Some(draft) = self.theme_editor.as_ref() {
            let name_input = draft.name.clone();
            let accent_input = draft.accent_input.clone();
            let accent = draft.accent.clone();
            let mode: &'static str = if draft.mode == "light" {
                "light"
            } else {
                "dark"
            };
            let editing = draft.editing_id.is_some();
            let mut editor = div()
                .flex()
                .flex_col()
                .gap(px(SPACE_MD))
                .mx(px(SPACE_LG))
                .p(px(SPACE_MD))
                .rounded(px(theme::RADIUS_MD))
                .border_1()
                .border_color(p.accent)
                .bg(p.control)
                .child(
                    row_frame(p, false).child(label_cell(p, "主题名称")).child(
                        crate::ui::field::field(
                            p,
                            crate::ui::field::input(&name_input)
                                .appearance(false)
                                .bordered(false),
                            crate::ui::field::FieldKind::Boxed,
                            name_input.read(cx).focus_handle(cx).is_focused(window),
                        )
                        .flex_1()
                        .min_w_0(),
                    ),
                )
                .child(segmented_row(
                    p,
                    "基底",
                    "theme-editor-mode",
                    &[("dark", "深色"), ("light", "浅色")],
                    mode,
                    |value, _, cx| {
                        Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if let Some(draft) = this.theme_editor.as_mut() {
                                draft.mode = value.to_string();
                            }
                            cx.notify();
                        }))
                    },
                    false,
                    window,
                    cx,
                ))
                .child(
                    row_frame(p, false).child(label_cell(p, "强调色")).child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_SM))
                            .children(THEME_ACCENTS.iter().map(|(label, hex)| {
                                let hex = *hex;
                                let value = settings::parse_hex_color(hex).unwrap_or(0x0067C0);
                                let selected = accent.eq_ignore_ascii_case(hex);
                                let color: Hsla = rgb(value).into();
                                div()
                                    .id(SharedString::from(format!(
                                        "theme-editor-accent-{value:06x}"
                                    )))
                                    .size(px(22.))
                                    .rounded(px(theme::RADIUS_PILL))
                                    .bg(color)
                                    .border_2()
                                    .border_color(if selected { p.ink } else { p.stroke })
                                    .cursor_pointer()
                                    .hover(move |style| style.border_color(p.muted))
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            if let Some(draft) = this.theme_editor.as_mut() {
                                                draft.accent = hex.to_string();
                                            }
                                            let input = this
                                                .theme_editor
                                                .as_ref()
                                                .map(|draft| draft.accent_input.clone());
                                            if let Some(input) = input {
                                                input.update(cx, |state, cx| {
                                                    state.set_value(hex, window, cx)
                                                });
                                            }
                                            cx.notify();
                                        },
                                    ))
                                    .when(selected, |dot| {
                                        dot.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .size_full()
                                                .text_size(crate::theme::font(FONT_TINY))
                                                .text_color(if *label == "橙" || *label == "青" {
                                                    rgb(0x1b1c22)
                                                } else {
                                                    rgb(0xffffff)
                                                })
                                                .child("✓"),
                                        )
                                    })
                            })),
                    ),
                )
                .child(
                    row_frame(p, false).child(label_cell(p, "HEX")).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .px(px(SPACE_SM))
                            .rounded(px(theme::RADIUS_SM))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.card())
                            .child(
                                div().flex().items_center().h_full().child(
                                    crate::ui::field::input(&accent_input)
                                        .appearance(false)
                                        .bordered(false),
                                ),
                            ),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            widgets::button(
                                p,
                                "theme-editor-cancel",
                                "取消",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.theme_editor = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            widgets::button(
                                p,
                                "theme-editor-save",
                                if editing {
                                    "保存修改"
                                } else {
                                    "添加主题"
                                },
                                ButtonKind::Primary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    this.save_theme_editor(window, cx)
                                },
                            )),
                        ),
                );
            editor = editor.child(card_footer(
                p,
                "自定义主题 = 单一强调色 + 明暗基底，保存后立即应用；手动改主题模式或强调色会退出该主题。",
            ));
            section = section.child(editor);
        }

        section.into_any_element()
    }

    /// 主题预设区：默认（Apple 基底）+ 5 套预设（黑曜石/深海/暮光/翡翠夜/日光）。
    fn palette_presets_section(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let active = theme::preset_info(&self.settings.color_palette);
        let custom_active =
            self.settings.current_custom_theme_id.is_some() || self.settings.accent_color.is_some();
        let current_label = if let Some(preset) = active {
            preset.label.to_string()
        } else if custom_active {
            "自定义".to_string()
        } else {
            "默认".to_string()
        };
        let mut chips = div()
            .flex()
            .flex_wrap()
            .gap(px(SPACE_SM))
            .px(px(SPACE_LG))
            .pb(px(SPACE_MD));
        let system_selected = active.is_none() && !custom_active;
        chips = chips.child(Self::palette_chip(
            p,
            "system",
            "默认",
            p.muted,
            system_selected,
            cx,
        ));
        for preset in theme::PALETTE_PRESETS.iter() {
            let selected = active.is_some_and(|row| row.id == preset.id);
            chips = chips.child(Self::palette_chip(
                p,
                preset.id,
                preset.label,
                Hsla::from(rgb(preset.accent)),
                selected,
                cx,
            ));
        }
        div()
            .flex()
            .flex_col()
            .pt(px(SPACE_MD))
            .border_t_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .pb(px(SPACE_SM))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child("主题预设"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("预设固定明暗基底与强调色；切模式或选强调色会回到默认"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(current_label),
                    ),
            )
            .child(chips)
            .into_any_element()
    }

    /// 主题预设胶囊：色点 + 名称；选中描边/文字取强调色。
    fn palette_chip(
        p: &Palette,
        id: &'static str,
        label: &'static str,
        swatch: Hsla,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(SharedString::from(format!("settings-preset-{id}")))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(theme::RADIUS_PILL))
            .border_1()
            .border_color(if selected { p.accent } else { p.stroke })
            .bg(if selected {
                p.accent_soft()
            } else {
                p.hover.opacity(0.0)
            })
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover))
            .child(
                div()
                    .size(px(12.))
                    .rounded(px(theme::RADIUS_PILL))
                    .bg(swatch),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if selected { p.accent } else { p.ink })
                    .child(label),
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.choose_palette_preset(id, window, cx)
            }))
            .into_any_element()
    }

    /// 外观分区：主题模式 / 字号 / 字重 / 强调色（真实读写）。
    fn appearance_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let preset_active = theme::preset_info(&self.settings.color_palette);
        let mode = if let Some(preset) = preset_active {
            if preset.dark { "dark" } else { "light" }
        } else {
            match self.settings.theme_mode.as_str() {
                "dark" => "dark",
                "light" => "light",
                _ => "system",
            }
        };
        let size = self.settings.font_size_level.min(4) as u8;
        let weight = weight_option(self.settings.font_weight_level);
        let settings_path = settings::settings_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "（无法定位设置文件）".to_string());
        let current_accent = self.settings.accent_color.clone();
        // C12：系统强调色仅在未选自选强调色/自定义主题时生效（禁用态说明原因）。
        // 截图钩子 ORBIT_START_ACCENT_LOCKED=1 只影响展示，不改用户设置。
        let accent_locked = accent_locked_hook()
            || current_accent.is_some()
            || self.settings.current_custom_theme_id.is_some()
            || preset_active.is_some();
        let follow_system = self.settings.follow_system_accent;
        let follow_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(SPACE_MD))
            .px(px(SPACE_LG))
            .py(px(10.))
            .border_t_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .w(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(widgets::icon("icons/palette.svg", 16., p.muted)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child("跟随系统强调色"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(if accent_locked {
                                        "已选择主题预设/自选强调色/自定义主题，系统强调色不生效"
                                    } else {
                                        "取 Windows 个性化强调色（Argus 同口径）"
                                    }),
                            ),
                    ),
            )
            .child(
                orbit_toggle_with(
                    p,
                    "settings-follow-system-accent",
                    follow_system,
                    accent_locked,
                    "跟随系统强调色",
                    window,
                    cx,
                )
                .when(!accent_locked, |row| {
                    row.on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.choose_follow_system_accent(!this.settings.follow_system_accent, cx)
                    }))
                }),
            );

        let accent_row = {
            /// 强调色预设（R11 外观自定义；None 行 = 恢复亮暗默认蓝）。
            const PRESETS: [(&str, &str); 7] = [
                ("蓝", "#0067C0"),
                ("青", "#0A8F8F"),
                ("绿", "#2E9E5B"),
                ("橙", "#D97706"),
                ("红", "#C42B1C"),
                ("紫", "#7C4DFF"),
                ("粉", "#D6336C"),
            ];
            let default_selected = current_accent.is_none();
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .px(px(SPACE_LG))
                .py(px(10.))
                .border_t_1()
                .border_color(p.stroke)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .w(px(20.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(widgets::icon("icons/palette.svg", 16., p.muted)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_SM))
                                        .text_color(p.ink)
                                        .child("强调色"),
                                )
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(p.muted)
                                        .child("按钮、选中态与图表的主色"),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("settings-accent-default")
                        .h(px(24.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(theme::RADIUS_MD))
                        .border_1()
                        .border_color(if default_selected { p.accent } else { p.stroke })
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(if default_selected { p.accent } else { p.muted })
                        .cursor_pointer()
                        .hover(move |style| style.bg(p.hover))
                        .child("默认")
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.choose_accent(None, cx)
                        })),
                );
            for (label, hex) in PRESETS {
                let value = settings::parse_hex_color(hex).unwrap_or(0x0067C0);
                let selected = current_accent.as_deref() == Some(hex);
                let color: Hsla = rgb(value).into();
                row = row.child(
                    div()
                        .id(SharedString::from(format!("settings-accent-{value:06x}")))
                        .size(px(22.))
                        .rounded(px(theme::RADIUS_PILL))
                        .bg(color)
                        .border_2()
                        .border_color(if selected { p.ink } else { p.stroke })
                        .cursor_pointer()
                        .hover(move |style| style.border_color(p.muted))
                        .child(if selected {
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size_full()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(if label == "橙" || label == "青" {
                                    rgb(0x1b1c22)
                                } else {
                                    rgb(0xffffff)
                                })
                                .child("✓")
                        } else {
                            div()
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.choose_accent(Some(hex), cx)
                        })),
                );
            }
            row
        };

        widgets::card(p)
            .child(card_header(
                p,
                "外观",
                "主题模式、字号与字重会立即写入本机设置文件，并通过事件通知宿主刷新。",
            ))
            .child(segmented_row(
                p,
                "主题模式",
                "settings-theme-mode",
                &THEME_MODES,
                mode,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose_theme_mode(value, window, cx)
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(segmented_row(
                p,
                "字号",
                "settings-font-size",
                &FONT_SIZES,
                size,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_font_size(value, cx)
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(segmented_row_weighted(
                p,
                "字重",
                "settings-font-weight",
                &FONT_WEIGHTS,
                &FONT_WEIGHT_VALUES,
                weight,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_font_weight(value, cx)
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(segmented_row(
                p,
                "界面密度",
                "settings-density",
                &DENSITY_MODES,
                self.settings.density,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_density(value, cx)
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(segmented_row(
                p,
                "减弱动态效果",
                "settings-reduce-motion",
                &REDUCE_MOTION_MODES,
                self.settings.reduce_motion,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_reduce_motion(value, cx)
                    }))
                },
                false,
                window,
                cx,
            ))
            .child(self.font_family_row(p, window, cx))
            .child(accent_row)
            .child(follow_row)
            .child(self.palette_presets_section(p, cx))
            .child(self.custom_themes_section(p, window, cx))
            .child(card_footer(p, format!("设置文件：{settings_path}")))
            .into_any_element()
    }

    /// 数据分区：只读信息 + 打开数据目录。
    /// 未引用附件清单：全选行 + 逐项（名称/大小/本地缓存徽标/移除）。
    fn unused_attachments_block(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(rows) = self.unused_attachments.as_ref() else {
            return div().into_any_element();
        };
        if rows.is_empty() {
            return div().into_any_element();
        }
        let all_selected = self.unused_all_selected();
        let total_bytes: i64 = rows.iter().map(|row| row.size_bytes).sum();
        let mut list = div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(6.))
                    .child(
                        widgets::checkbox_sized(p, all_selected, p.accent, 18.)
                            .id("settings-unused-check-all")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                let next = !this.unused_all_selected();
                                this.select_all_unused(next, cx);
                            })),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(SharedString::from(format!(
                                "全选 {} 项 · 共 {}",
                                rows.len(),
                                format_bytes(total_bytes)
                            ))),
                    ),
            );
        for row in rows {
            let hash_for_toggle = row.hash.clone();
            let hash_for_remove = row.hash.clone();
            let selected = self.unused_selected.contains(&row.hash);
            let cached = row.is_local_cached != 0;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(6.))
                    .child(
                        widgets::checkbox_sized(p, selected, p.accent, 18.)
                            .id(format!("settings-unused-check-{}", row.hash))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.toggle_unused_selection(&hash_for_toggle, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child(SharedString::from(row.original_name.clone())),
                    )
                    .when(cached, |line| {
                        line.child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child("本地缓存"),
                        )
                    })
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(SharedString::from(format_bytes(row.size_bytes))),
                    )
                    .child(
                        widgets::button(
                            p,
                            format!("settings-unused-remove-{}", row.hash),
                            "移除",
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.request_clean_unused(vec![hash_for_remove.clone()], cx);
                            },
                        )),
                    ),
            );
        }
        list.into_any_element()
    }

    /// 云端孤儿附件清单：全选行 + 逐项（名称/形态/体积/时间/本地缓存徽标）。
    fn cloud_unused_block(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(scan) = self.cloud_unused.as_ref() else {
            return div().into_any_element();
        };
        if scan.items.is_empty() {
            return div().into_any_element();
        }
        let items: Vec<(String, u64)> = scan
            .items
            .iter()
            .map(|item| {
                (
                    item.hash.clone(),
                    crate::logic::cloud_item_bytes(item.cipher_bytes, item.size_bytes),
                )
            })
            .collect();
        let (count, bytes, all_selected) =
            crate::logic::cloud_selection_summary(&items, &self.cloud_unused_selected);
        let age_days = (scan.min_age_secs.max(0) + 86_399) / 86_400;
        let mut list = div()
            .flex()
            .flex_col()
            .id("settings-cloud-unused-list")
            .max_h(px(320.))
            .track_scroll(&self.cloud_unused_scroll)
            .overflow_y_scroll()
            .border_t_1()
            .border_color(p.stroke)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(6.))
                    .child(
                        widgets::checkbox_sized(p, all_selected, p.accent, 18.)
                            .id("settings-cloud-unused-check-all")
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.select_all_cloud_unused(cx);
                            })),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(SharedString::from(format!(
                                "全选 {} 项 · 已选 {count} 项 · 共 {} · 仅含 {} 天前的对象",
                                items.len(),
                                format_bytes(bytes.min(i64::MAX as u64) as i64),
                                age_days.max(1)
                            ))),
                    ),
            );
        for item in &scan.items {
            let hash_for_toggle = item.hash.clone();
            let hash_for_remove = item.hash.clone();
            let selected = self.cloud_unused_selected.contains(&item.hash);
            let label = crate::logic::cloud_attachment_label(&item.original_name, &item.hash);
            let kind = crate::logic::cloud_kind_label(&item.kind);
            let bytes = crate::logic::cloud_item_bytes(item.cipher_bytes, item.size_bytes);
            let modified = crate::logic::cloud_last_modified_label(item.last_modified);
            let cached = item.is_local_cached != 0;
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(6.))
                    .child(
                        widgets::checkbox_sized(p, selected, p.accent, 18.)
                            .id(format!("settings-cloud-unused-check-{}", item.hash))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.toggle_cloud_unused_selection(&hash_for_toggle, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child(SharedString::from(label)),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(SharedString::from(kind)),
                    )
                    .when(cached, |line| {
                        line.child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child("本地缓存"),
                        )
                    })
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(SharedString::from(format!(
                                "{} · {modified}",
                                format_bytes(bytes.min(i64::MAX as u64) as i64)
                            ))),
                    )
                    .child(
                        widgets::button(
                            p,
                            format!("settings-cloud-unused-remove-{}", item.hash),
                            "移除",
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                this.request_clean_cloud_unused(vec![hash_for_remove.clone()], cx);
                            },
                        )),
                    ),
            );
        }
        crate::ui::scrollbar::scrolled(
            &self.cloud_unused_scroll,
            crate::ui::smooth_scroll::glide_key("settings-cloud-unused"),
            p.dark,
            cx.entity().entity_id(),
            "settings-cloud-unused-scrollbar",
            list,
        )
        .into_any_element()
    }

    fn data_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dir = self.data_dir.to_string_lossy().into_owned();
        let settings_file = settings::settings_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "（无法定位设置文件）".to_string());
        let stats = self.stats;
        let stats_value = format!(
            "{} 个任务 · {} 个项目 · {} 个标签",
            stats.tasks, stats.projects, stats.labels
        );
        let unused_count = self.unused_attachments.as_ref().map(|rows| rows.len());
        let unused_selected = self.unused_selected.len();
        let unused_pending = self
            .pending_unused
            .as_ref()
            .map_or(0, |hashes| hashes.len());
        let cloud_count = self.cloud_unused.as_ref().map(|scan| scan.items.len());
        let cloud_selected = self.cloud_unused_selected.len();
        let cloud_pending = self
            .pending_clean_cloud
            .as_ref()
            .map_or(0, |hashes| hashes.len());

        widgets::card(p)
            .child(card_header(
                p,
                "数据",
                "本地数据目录、数据库规模与回收站策略；全部数据只保存在这台机器上。",
            ))
            .child(
                row_frame(p, false).child(label_cell(p, "数据目录")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(SharedString::from(dir)),
                        )
                        .child(
                            widgets::button_with_icon(
                                p,
                                "settings-open-data-dir",
                                "打开",
                                "icons/folder-open.svg",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| this.open_data_dir(cx),
                            )),
                        ),
                ),
            )
            .child(info_row(
                p,
                "数据库",
                SharedString::from(stats_value),
                false,
            ))
            .child(info_row(
                p,
                "回收站",
                SharedString::from(if self.trash_retention == 0 {
                    "永久保留（core 侧 TTL 关闭）".to_string()
                } else {
                    format!("{} 天后自动清理（core 侧 TTL）", self.trash_retention)
                }),
                false,
            ))
            .child(
                row_frame(p, false).child(label_cell(p, "开机自启")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("静默驻留托盘（--hidden）"),
                        )
                        .child({
                            let current = crate::autostart::is_enabled();
                            let next = !current;
                            orbit_toggle(p, "settings-autostart", current, "开机自启", window, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    match crate::autostart::set_enabled(next) {
                                        Ok(()) => {
                                            this.section_message = Some(if next {
                                                "已开启开机自启".into()
                                            } else {
                                                "已关闭开机自启".into()
                                            });
                                        }
                                        Err(error) => {
                                            this.section_message =
                                                Some(format!("设置开机自启失败：{error}"));
                                        }
                                    }
                                    cx.notify();
                                }))
                        }),
                ),
            )
            // 平台能力透明化：非 Windows 的单实例/托盘/关机提醒/热键/强调色
            // 存在能力差异，不能静默降级（P0-3 验收项）。差异清单是 5 行正文，
            // 不能塞进 68px 行里（会溢到相邻行），单独作为整宽 body 块。
            .child(
                row_frame(p, false).child(label_cell(p, "平台能力")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_end()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("跨平台差异见下"),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .px(px(SPACE_XL))
                    .pb(px(SPACE_MD))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("单实例：三平台（Windows 命名互斥量 / Linux·macOS Unix socket）")
                    .child(
                        "关闭到托盘：Windows 为真隐藏；macOS/Linux 退化为最小化（Dock/任务栏仍保留）",
                    )
                    .child("关机提醒：Windows 走系统计划通知；macOS/Linux 仅在应用运行时提醒")
                    .child(crate::hotkey::platform_support_note())
                    .child("跟随系统强调色：仅 Windows（WinRT UISettings）"),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "附件缓存")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(match unused_count {
                                    Some(0) => "没有未引用附件".to_string(),
                                    Some(count) => format!("{count} 个未引用附件"),
                                    None => "尚未扫描".to_string(),
                                }),
                        )
                        .when(self.confirm_clean_unused, |row| {
                            row.child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(SharedString::from(if self.confirm_hold_remaining() > 0 {
                                        format!(
                                            "确认删除 {unused_pending} 项？请阅读后果（{}s）",
                                            self.confirm_hold_remaining()
                                        )
                                    } else {
                                        format!("确认删除 {unused_pending} 项？")
                                    })),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "settings-unused-cancel",
                                    "取消",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.pending_unused = None;
                                        this.confirm_clean_unused = false;
                                        this.confirm_hold_started = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "settings-unused-confirm",
                                    "确认删除",
                                    ButtonKind::DangerGhost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        if this.confirm_hold_remaining() == 0 {
                                            this.confirm_hold_started = None;
                                            this.clean_unused_attachments(cx);
                                        }
                                    },
                                )),
                            )
                        })
                        .when(!self.confirm_clean_unused, |row| {
                            row.child(
                                widgets::button(
                                    p,
                                    "settings-unused-scan",
                                    "扫描",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.scan_unused_attachments(cx)
                                    },
                                )),
                            )
                            .when(
                                unused_count.is_some_and(|count| count > 0),
                                |row| {
                                    row.child(
                                        widgets::button(
                                            p,
                                            "settings-unused-clean-selected",
                                            format!("删除选中（{unused_selected}）"),
                                            ButtonKind::DangerGhost,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                let hashes: Vec<String> =
                                                    this.unused_selected.iter().cloned().collect();
                                                this.request_clean_unused(hashes, cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        widgets::button(
                                            p,
                                            "settings-unused-clean",
                                            "全部删除",
                                            ButtonKind::DangerGhost,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                let hashes: Vec<String> = this
                                                    .unused_attachments
                                                    .as_ref()
                                                    .map(|rows| {
                                                        rows.iter()
                                                            .map(|row| row.hash.clone())
                                                            .collect()
                                                    })
                                                    .unwrap_or_default();
                                                this.request_clean_unused(hashes, cx)
                                            }),
                                        ),
                                    )
                                },
                            )
                        }),
                ),
            )
            .when(unused_count.is_some_and(|count| count > 0), |card| {
                card.child(self.unused_attachments_block(p, cx))
            })
            .child(
                row_frame(p, false).child(label_cell(p, "明文导出")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("导出全部业务表（不含附件内容）"),
                        )
                        .child(
                            widgets::button(
                                p,
                                "export-plaintext-json",
                                "JSON",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.pending_plaintext_export = Some(false);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            widgets::button(
                                p,
                                "export-plaintext-csv",
                                "CSV",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.pending_plaintext_export = Some(true);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("含已删除"),
                        )
                        .child({
                            let current = !self.export_exclude_deleted;
                            let next = !current;
                            orbit_toggle(
                                p,
                                "export-include-deleted",
                                current,
                                "含已删除",
                                window,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.export_exclude_deleted = !next;
                                    cx.notify();
                                },
                            ))
                        }),
                ),
            )
            .when_some(self.pending_plaintext_export, |card, csv| {
                card.child(
                    row_frame(p, false).child(label_cell(p, "明文风险")).child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.danger)
                                    .child(if csv {
                                        "CSV 为未加密明文，包含全部任务内容"
                                    } else {
                                        "JSON 为未加密明文，包含全部任务内容"
                                    }),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "plaintext-export-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.pending_plaintext_export = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "plaintext-export-confirm",
                                    "确认导出",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.pending_plaintext_export = None;
                                    this.export_plaintext(csv, cx);
                                })),
                            ),
                    ),
                )
            })
            .child(
                row_frame(p, false).child(label_cell(p, "日历导出")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("ICS VTODO，可导入系统日历"),
                        )
                        .child(
                            widgets::button(p, "export-ics", "ICS", ButtonKind::Secondary)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.export_ics(cx)
                                })),
                        ),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "CSV 导入")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child({
                            let limits = orbit_core::api::csv_import_api::import_limits();
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(format!(
                                    "先预览再写入；支持 Orbit / Todoist / TickTick · 单文件上限 {} MB / {} 行",
                                    limits.max_bytes / (1024 * 1024),
                                    limits.max_rows
                                ))
                        })
                        .child(
                            widgets::button(
                                p,
                                "csv-import-pick",
                                "选择文件",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| this.pick_csv_file(cx),
                            )),
                        ),
                ),
            )
            .child(
                row_frame(p, false)
                    .child(label_cell(p, "数据库维护"))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("附件 GC / 日志 TTL / ANALYZE / VACUUM"),
                            )
                            .when(self.confirm_maintenance, |row| {
                                row.child(
                                    widgets::button(
                                        p,
                                        "maintenance-cancel",
                                        "取消",
                                        ButtonKind::Ghost,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_maintenance = false;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "maintenance-confirm",
                                        "确认维护",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.run_maintenance(cx)
                                        },
                                    )),
                                )
                            })
                            .when(!self.confirm_maintenance, |row| {
                                row.child(
                                    widgets::button(
                                        p,
                                        "maintenance-run",
                                        "立即维护",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_maintenance = true;
                                            cx.notify();
                                        },
                                    )),
                                )
                            }),
                    ),
            )
            .child(
                row_frame(p, false)
                    .child(label_cell(p, "云端孤儿附件"))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(match cloud_count {
                                        Some(count) => format!(
                                            "发现 {count} 个未引用对象（已选 {cloud_selected}）"
                                        ),
                                        None if self.cloud_unused_busy => "扫描中…".to_string(),
                                        None => "尚未扫描".to_string(),
                                    }),
                            )
                            .when(cloud_pending > 0, |row| {
                                row.child(
                                    div()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(p.danger)
                                        .child(SharedString::from(if self.confirm_hold_remaining() > 0 {
                                            format!(
                                                "确认删除 {cloud_pending} 项？请阅读后果（{}s）",
                                                self.confirm_hold_remaining()
                                            )
                                        } else {
                                            format!("确认删除 {cloud_pending} 项？")
                                        })),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "cloud-unused-cancel",
                                        "取消",
                                        ButtonKind::Ghost,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.pending_clean_cloud = None;
                                            this.confirm_hold_started = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "cloud-unused-confirm",
                                        "确认删除",
                                        ButtonKind::DangerGhost,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            if this.confirm_hold_remaining() == 0 {
                                                this.confirm_hold_started = None;
                                                this.clean_cloud_unused(cx);
                                            }
                                        },
                                    )),
                                )
                            })
                            .when(cloud_pending == 0, |row| {
                                row.child(
                                    widgets::button(
                                        p,
                                        "cloud-unused-scan",
                                        "扫描",
                                        ButtonKind::Ghost,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.scan_cloud_unused(cx)
                                        },
                                    )),
                                )
                                .when(cloud_selected > 0, |row| {
                                    row.child(
                                        widgets::button(
                                            p,
                                            "cloud-unused-clean-selected",
                                            format!("删除选中（{cloud_selected}）"),
                                            ButtonKind::DangerGhost,
                                        )
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, _window, cx| {
                                                let hashes: Vec<String> =
                                                    this.cloud_unused_selected
                                                        .iter()
                                                        .cloned()
                                                        .collect();
                                                this.request_clean_cloud_unused(hashes, cx)
                                            },
                                        )),
                                    )
                                })
                                .when(
                                    cloud_count.is_some_and(|count| count > 0),
                                    |row| {
                                        row.child(
                                            widgets::button(
                                                p,
                                                "cloud-unused-clean",
                                                "全部删除",
                                                ButtonKind::DangerGhost,
                                            )
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, _window, cx| {
                                                    let hashes: Vec<String> = this
                                                        .cloud_unused
                                                        .as_ref()
                                                        .map(|scan| {
                                                            scan.items
                                                                .iter()
                                                                .map(|item| item.hash.clone())
                                                                .collect()
                                                        })
                                                        .unwrap_or_default();
                                                    this.request_clean_cloud_unused(hashes, cx)
                                                },
                                            )),
                                        )
                                    },
                                )
                            }),
                    ),
            )
            .when(cloud_count.is_some_and(|count| count > 0), |card| {
                card.child(self.cloud_unused_block(p, cx))
            })
            .child(info_row(
                p,
                "设置文件",
                SharedString::from(settings_file),
                true,
            ))
            .child(card_footer(
                p,
                "明文导出与 CSV 导入只读写本机数据库；云端孤儿附件扫描需同步密码已解锁。",
            ))
            .when_some(self.section_message.clone(), |card, message| {
                card.child(message_line(p, &message))
            })
            .into_any_element()
    }

    /// 待办分区：视图 / 排序 / 隐藏已完成（真实读写）。
    fn todo_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = match self.settings.view_mode.as_str() {
            "kanban" => "kanban",
            "calendar" => "calendar",
            "table" => "table",
            "matrix" => "matrix",
            _ => "list",
        };
        let sort = match self.settings.sort_key.as_str() {
            "due" => "due",
            "start" => "start",
            "priority" => "priority",
            "title" => "title",
            "created" => "created",
            _ => "manual",
        };
        let hide = if self.settings.hide_done {
            "hide"
        } else {
            "show"
        };
        let retention = match self.trash_retention {
            7 => "7",
            90 => "90",
            0 => "0",
            _ => "30",
        };
        let preview_delay = match self.settings.desc_preview_delay_ms {
            300 => "300",
            500 => "500",
            1500 => "1500",
            3000 => "3000",
            _ => "800",
        };
        let constant_interval = match self.settings.constant_interval_ms {
            60_000 => "60000",
            600_000 => "600000",
            900_000 => "900000",
            1_800_000 => "1800000",
            3_600_000 => "3600000",
            _ => "300000",
        };

        widgets::card(p)
            .child(card_header(
                p,
                "待办",
                "默认视图、排序、完成态过滤与提醒节奏；都会立即保存到本机。",
            ))
            .child(segmented_row(
                p,
                "默认视图",
                "settings-view-mode",
                &VIEW_MODES,
                view,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_view_mode(value, cx)
                    }))
                },
                false,
             window, cx))
            .child(segmented_row(
                p,
                "排序方式",
                "settings-sort",
                &SORT_KEYS,
                sort,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_sort_key(value, cx)
                    }))
                },
                false,
             window, cx))
            .child(segmented_row(
                p,
                "已完成",
                "settings-hide-done",
                &HIDE_DONE_MODES,
                hide,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_hide_done(value == "hide", cx)
                    }))
                },
                false,
             window, cx))
            .child(segmented_row(
                p,
                "回收站保留",
                "settings-trash-retention",
                &TRASH_RETENTION_OPTIONS,
                retention,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_trash_retention(value.parse().unwrap_or(30), cx)
                    }))
                },
                false,
             window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "描述预览")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("详情描述悬浮预览"),
                        )
                        .child({
                            let current = self.settings.desc_preview_enabled;
                            let next = !current;
                            orbit_toggle(
                                p,
                                "settings-desc-preview",
                                current,
                                "详情描述悬浮预览",
                                window,
                                cx,
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.settings.desc_preview_enabled = next;
                                this.persist(cx);
                                cx.emit(SettingsEvent::TodoPrefsChanged);
                            }))
                        }),
                ),
            )
            .child(segmented_row(
                p,
                "预览延迟",
                "settings-desc-delay",
                &DESC_PREVIEW_DELAYS,
                preview_delay,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.settings.desc_preview_delay_ms = value.parse().unwrap_or(800);
                        this.persist(cx);
                        cx.emit(SettingsEvent::TodoPrefsChanged);
                    }))
                },
                false,
             window, cx))
            .child(segmented_row(
                p,
                "持续提醒",
                "settings-constant-interval",
                &CONSTANT_INTERVALS,
                constant_interval,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.settings.constant_interval_ms = value.parse().unwrap_or(300_000);
                        this.persist(cx);
                        cx.emit(SettingsEvent::TodoPrefsChanged);
                    }))
                },
                false,
             window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "每日摘要")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("每天推送今日截止 / 逾期 / 已完成摘要"),
                        )
                        .child({
                            let current = self.digest_enabled;
                            let next = !current;
                            orbit_toggle(
                                p,
                                "settings-digest-enabled",
                                current,
                                "每日摘要",
                                window,
                                cx,
                            )
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.digest_enabled = next;
                                this.save_digest_prefs(cx);
                            }))
                        }),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "摘要时刻")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .w(px(96.))
                                .h(px(32.))
                                .px(px(SPACE_SM))
                                .rounded(px(theme::RADIUS_SM))
                                .border_1()
                                .border_color(p.stroke)
                                .bg(p.control)
                                .child(
                                    div().flex().items_center().h_full().child(
                                        crate::ui::field::input(&self.digest_time)
                                            .appearance(false)
                                            .bordered(false),
                                    ),
                                ),
                        )
                        .child(
                            widgets::button(
                                p,
                                "settings-digest-save",
                                "保存",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| this.save_digest_prefs(cx),
                            )),
                        ),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "今日摘要预览")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(match &self.digest_preview {
                            Some(summary) => format!(
                                "今日截止 {} · 逾期 {} · 已完成 {}",
                                summary.due_today, summary.overdue, summary.done_today
                            ),
                            None => "进入分区后计算…".to_string(),
                        }),
                ),
            )
            .child(card_footer(
                p,
                "回收站保留与每日摘要存 core cfg_kv（本机设置，不随云同步）；预览与提醒节奏存本机 settings.json。",
            ))
            .into_any_element()
    }

    /// 安全分区：未设置 → 首次启用加密；已设置 → 修改 / 清除主密码。
    ///
    /// 首次启用与清除都会把数据库整体迁移（明文↔SQLCipher），完成后必须重启；
    /// 当前连接池在迁移尾部已关闭，页面只保留只读快照，写操作会失败——这是
    /// 刻意让用户感知「需要重启」而不是静默半死。
    fn security_card(
        &mut self,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let has = service::master_auth_has(&self.data_dir);
        let status = if has {
            "已设置主密码：启动时需解锁；忘记密码无法恢复数据。"
        } else {
            "当前为明文库（未设置主密码）：数据仍只保存在本机。"
        };
        let mut card = widgets::card(p).child(card_header(p, "安全", status));
        card = card.child(
            row_frame(p, false).child(label_cell(p, "主密码")).child(
                div()
                    .flex_1()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(if has { p.ink } else { p.muted })
                    .child(if has { "已启用" } else { "未启用" }),
            ),
        );

        if has {
            card = card
                .child(self.input_row(p, "当前密码", &self.old_password, false, window, cx))
                .child(self.input_row(p, "新密码", &self.new_password, false, window, cx))
                .child(self.input_row(p, "确认新密码", &self.confirm_password, false, window, cx))
                .child(
                    row_frame(p, false).child(label_cell(p, "修改")).child(
                        div().flex_1().flex().justify_end().child(
                            widgets::button(
                                p,
                                "security-change",
                                "修改主密码",
                                ButtonKind::Primary,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| this.change_password(cx),
                            )),
                        ),
                    ),
                )
                .child(
                    row_frame(p, false)
                        .child(label_cell(p, "清除主密码"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .w(px(180.))
                                        .h(px(32.))
                                        .px(px(SPACE_SM))
                                        .rounded(px(theme::RADIUS_SM))
                                        .border_1()
                                        .border_color(p.stroke)
                                        .bg(p.control)
                                        .child(
                                            div().flex().items_center().h_full().child(
                                                crate::ui::field::input(&self.clear_password)
                                                    .appearance(false)
                                                    .bordered(false),
                                            ),
                                        ),
                                )
                                .when(self.confirm_clear_password, |row| {
                                    row.child(
                                        widgets::button(
                                            p,
                                            "security-clear-cancel",
                                            "取消",
                                            ButtonKind::Ghost,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.confirm_clear_password = false;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        widgets::button(
                                            p,
                                            "security-clear-confirm",
                                            "确认清除",
                                            ButtonKind::Danger,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.clear_master_password(cx)
                                            }),
                                        ),
                                    )
                                })
                                .when(!self.confirm_clear_password, |row| {
                                    row.child(
                                        widgets::button(
                                            p,
                                            "security-clear",
                                            "清除",
                                            ButtonKind::DangerGhost,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                this.confirm_clear_password = true;
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                }),
                        ),
                );
        } else {
            card = card
                .child(self.input_row(p, "新密码", &self.new_password, false, window, cx))
                .child(self.input_row(p, "确认新密码", &self.confirm_password, false, window, cx))
                .child(
                    row_frame(p, false).child(label_cell(p, "启用加密")).child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("明文库将迁移为 SQLCipher 加密库"),
                            )
                            .when(self.confirm_setup_password, |row| {
                                row.child(
                                    widgets::button(
                                        p,
                                        "security-setup-cancel",
                                        "取消",
                                        ButtonKind::Ghost,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_setup_password = false;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "security-setup-confirm",
                                        "确认启用",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.setup_master_password(cx)
                                        },
                                    )),
                                )
                            })
                            .when(!self.confirm_setup_password, |row| {
                                row.child(
                                    widgets::button(
                                        p,
                                        "security-setup",
                                        "启用加密",
                                        ButtonKind::Primary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_setup_password = true;
                                            cx.notify();
                                        },
                                    )),
                                )
                            }),
                    ),
                );
        }

        card = card.child(card_footer(
            p,
            "主密码同时用于 SQLCipher 数据库解锁；修改密码不重加密，启用/清除会整体迁移并要求重启。",
        ));
        if let Some(message) = &self.security_message {
            card = card.child(message_line(p, message));
        }
        if self.security_restart_required {
            card = card.child(
                row_frame(p, false).child(label_cell(p, "重启生效")).child(
                    div().flex().flex_1().items_center().justify_end().child(
                        widgets::button(p, "security-restart", "立即重启", ButtonKind::Primary)
                            .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                Self::relaunch_app();
                                cx.quit();
                            })),
                    ),
                ),
            );
        }
        card.into_any_element()
    }

    /// 破坏性确认剩余冷静秒数（0 = 可执行）。
    fn confirm_hold_remaining(&self) -> u64 {
        self.confirm_hold_started
            .map(|started| CONFIRM_HOLD_SECS.saturating_sub(started.elapsed().as_secs()))
            .unwrap_or(0)
    }

    /// 开启破坏性确认冷静期：确认钮禁用并驱动每秒重绘。
    fn arm_confirm_hold(&mut self, cx: &mut Context<Self>) {
        self.confirm_hold_started = Some(std::time::Instant::now());
        cx.spawn(async move |this, cx| {
            for _ in 0..(CONFIRM_HOLD_SECS * 4) {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        cx.notify();
                        this.confirm_hold_started
                            .is_some_and(|started| started.elapsed().as_secs() < CONFIRM_HOLD_SECS)
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    fn restore_hold_remaining(&self) -> u64 {
        self.restore_hold_started
            .map(|started| CONFIRM_HOLD_SECS.saturating_sub(started.elapsed().as_secs()))
            .unwrap_or(0)
    }

    /// 恢复两段确认的第一段：进入 5 秒冷静期并驱动每秒重绘。
    fn arm_restore_hold(&mut self, cx: &mut Context<Self>) {
        self.restore_armed = true;
        self.restore_hold_started = Some(std::time::Instant::now());
        cx.spawn(async move |this, cx| {
            for _ in 0..(CONFIRM_HOLD_SECS * 4) {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        cx.notify();
                        this.restore_hold_started
                            .is_some_and(|started| started.elapsed().as_secs() < CONFIRM_HOLD_SECS)
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    /// 同步分区：配置表单 + 同步密码 + 立即同步。
    fn sync_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (has_password, unlocked) = self.sync_status;
        let status = if !has_password {
            "未设置同步密码：云端数据使用密码派生的 Data Key 加密。"
        } else if unlocked {
            "同步密码已解锁：可立即同步与导出备份。"
        } else {
            "已设置同步密码但未解锁：请先输入密码解锁。"
        };
        let current = self.engine_choice.as_str();
        let hold_remaining = self.confirm_hold_remaining();
        let record_hint = self
            .record
            .as_ref()
            .map(|record| {
                format!(
                    "当前配置：{} · {} · {}{}",
                    record.protocol.to_uppercase(),
                    record.endpoint,
                    record.path,
                    record
                        .last_synced_at
                        .map(|at| format!(" · 上次同步 {at}"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_else(|| "尚未保存同步配置".to_string());

        let mut card = widgets::card(p).child(card_header(p, "同步", status));
        // 同步账本（`sync_state.json` 只读诊断）：折叠卡，展开才读取。
        let ledger_open = self.sync_ledger_open;
        card = card.child(
            row_frame(p, false)
                .id("sync-ledger-toggle")
                .cursor_pointer()
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_sync_ledger(cx)),
                )
                .child(label_cell(p, "同步账本"))
                .child(widgets::glyph(
                    if ledger_open {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    14.,
                )),
        );
        if ledger_open {
            if self.sync_ledger_failed {
                card = card.child(
                    row_frame(p, false)
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("读取失败"),
                        )
                        .child(
                            widgets::button(p, "sync-ledger-retry", "重试", ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.load_sync_ledger(cx)
                                })),
                        ),
                );
            } else if let Some(state) = self.sync_ledger.clone() {
                card = card
                    .child(info_row(
                        p,
                        "上次同步",
                        SharedString::from(format_time_ms(state.last_synced_at)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "推送水位线",
                        SharedString::from(format_clock_ms(state.last_pushed_clock_ms)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "拉取水位线",
                        SharedString::from(format_clock_ms(state.last_synced_clock_ms)),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "远端清单",
                        SharedString::from(if state.manifest_epoch > 0 {
                            format!("epoch {}", state.manifest_epoch)
                        } else {
                            "未建立".to_string()
                        }),
                        false,
                    ))
                    .child(info_row(
                        p,
                        "本机设备",
                        SharedString::from(if state.device_id.is_empty() {
                            "—".to_string()
                        } else {
                            state.device_id.clone()
                        }),
                        false,
                    ))
                    .child(section_subtitle(p, "远端数据桶"))
                    .child(ledger_bucket_block(p, &state.remote_tables))
                    .child(section_subtitle(p, "远端墓碑桶"))
                    .child(ledger_tombstone_block(p, &state.remote_tombstones))
                    .child(card_footer(
                        p,
                        "指纹 = 桶内数据（按 uuid 排序、排除时间戳与自增 id）的 sha256 前 8 位；两台设备同一桶指纹相同即该桶内容一致。",
                    ));
            } else {
                card = card.child(empty_row(p, "正在读取同步账本…"));
            }
        }
        card = card
            .child(
                row_frame(p, false).child(label_cell(p, "同步密码")).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .child(
                            crate::ui::field::field(
                                p,
                                crate::ui::field::input(&self.sync_password)
                                    .appearance(false)
                                    .bordered(false),
                                crate::ui::field::FieldKind::Boxed,
                                self.sync_password.read(cx).focus_handle(cx).is_focused(window),
                            )
                            .flex_1()
                            .min_w_0(),
                        )
                        .child(
                            widgets::button(
                                p,
                                "sync-unlock",
                                if has_password {
                                    "解锁"
                                } else {
                                    "设置密码"
                                },
                                ButtonKind::Primary,
                            )
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.unlock_sync(cx)
                                }),
                            ),
                        )
                        .when(unlocked, |row| {
                            row.child(
                                widgets::button(p, "sync-lock", "锁定", ButtonKind::Ghost)
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| this.lock_sync(cx),
                                    )),
                            )
                        })
                        // Tauri「忘记此设备的同步密码缓存」与解锁态无关：
                        // 只清钥匙串缓存，当前会话仍可继续同步。
                        .when(self.confirm_forget_cache, |row| {
                            row.child(
                                widgets::button(
                                    p,
                                    "sync-forget-cache-cancel",
                                    "取消",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_forget_cache = false;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "sync-forget-cache-confirm",
                                    "确认清除",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.forget_sync_cache(cx)
                                    },
                                )),
                            )
                        })
                        .when(has_password && !self.confirm_forget_cache, |row| {
                            row.child(
                                widgets::button(
                                    p,
                                    "sync-forget-cache",
                                    "忘记密码缓存",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_forget_cache = true;
                                        this.sync_message = Some(
                                            "将清除系统钥匙串缓存：下次启动需手动输入同步密码；当前会话仍保持解锁。"
                                                .into(),
                                        );
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                ),
            )
            // 首次设置需要二次确认（Tauri 设置同步密码同口径）；解锁路径不显示。
            .when(!has_password, |card| {
                card.child(self.input_row(
                    p,
                    "确认密码",
                    &self.sync_confirm_password,
                    false,
                    window,
                    cx,
                ))
            })
            .child(
                row_frame(p, false).child(label_cell(p, "修改同步密码")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .child(
                            widgets::button(
                                p,
                                "sync-change-toggle",
                                if self.sync_change_open {
                                    "收起"
                                } else {
                                    "修改…"
                                },
                                ButtonKind::Ghost,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.sync_change_open = !this.sync_change_open;
                                    cx.notify();
                                },
                            )),
                        ),
                ),
            )
            .when(self.sync_change_open, |card| {
                card.child(self.input_row(p, "当前密码", &self.sync_old_password, false, window, cx))
                    .child(self.input_row(p, "新密码", &self.sync_new_password, false, window, cx))
                    .child(
                        row_frame(p, false).child(label_cell(p, "确认")).child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_TINY))
                                        .text_color(p.muted)
                                        .child(if self.crypto_version.as_deref()
                                            == Some("v2")
                                        {
                                            "v2 改密会全量重传云端，失败自动回滚"
                                        } else {
                                            "v1 改密只重包装，云端无需重传"
                                        }),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "sync-change-confirm",
                                        if self.confirm_sync_change && self.confirm_hold_remaining() > 0 {
                                            format!("请阅读后果（{}s）", self.confirm_hold_remaining())
                                        } else {
                                            "确认修改".to_string()
                                        },
                                        ButtonKind::Primary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            if !this.confirm_sync_change {
                                                this.confirm_sync_change = true;
                                                this.arm_confirm_hold(cx);
                                                cx.notify();
                                            } else if this.confirm_hold_remaining() == 0 {
                                                this.confirm_sync_change = false;
                                                this.confirm_hold_started = None;
                                                this.change_sync_password(cx);
                                            }
                                        },
                                    )),
                                ),
                        ),
                    )
            })
            .child(segmented_row(
                p,
                "协议",
                "settings-sync-engine",
                &[("webdav", "WebDAV"), ("s3", "S3 / OSS")],
                if current == "s3" { "s3" } else { "webdav" },
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.engine_choice = value.to_string();
                        cx.notify();
                    }))
                },
                false,
             window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "密钥方案")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(match self.crypto_version.as_deref() {
                                    Some("v2") => "v2 · 密码确定性派生",
                                    Some("v1") => "v1 · 随机 Data Key（建议升级）",
                                    _ => "未设置同步密码",
                                }),
                        )
                        .when(self.crypto_version.as_deref() == Some("v1"), |row| {
                            row.child(
                                widgets::button(
                                    p,
                                    "sync-upgrade",
                                    "升级到 v2",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_upgrade = true;
                                        this.arm_confirm_hold(cx);
                                        this.sync_message = Some(
                                            "升级会改用密码确定性派生并全量重加密云端；请先确认同步密码已填。"
                                                .into(),
                                        );
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "密钥包")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("换机 / 忘记云端密码时导出或导入"),
                        )
                        .child(
                            widgets::button(p, "sync-bundle-export", "导出", ButtonKind::Secondary)
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.export_crypto_bundle(cx)
                                    },
                                )),
                        )
                        .child(
                            widgets::button(p, "sync-bundle-import", "导入", ButtonKind::Secondary)
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.pick_crypto_bundle(window, cx)
                                    },
                                )),
                        )
                        .child(
                            widgets::button(p, "sync-recovery-open", "恢复", ButtonKind::Ghost)
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, window, cx| {
                                        this.open_recovery(window, cx)
                                    },
                                )),
                        ),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "云端重加密")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("以本机 Data Key 覆盖云端（云端独有数据会丢失）"),
                        )
                        .child(
                            widgets::button(
                                p,
                                "sync-rekey",
                                "以本机为准",
                                ButtonKind::DangerGhost,
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _window, cx| {
                                    this.confirm_rekey = true;
                                    this.arm_confirm_hold(cx);
                                    cx.notify();
                                },
                            )),
                        ),
                ),
            )
            .when(self.confirm_upgrade, |card| {
                card.child(
                    row_frame(p, false)
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.danger)
                                .child("确认升级到 v2？升级后会全量重加密云端，其他设备的旧密文将被覆盖。"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        "sync-upgrade-cancel",
                                        "取消",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_upgrade = false;
                                            this.confirm_hold_started = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(if hold_remaining > 0 {
                                    // 冷静期：禁用确认，显示剩余秒数（Tauri 同口径）。
                                    widgets::button(
                                        p,
                                        "sync-upgrade-hold",
                                        format!("请阅读后果（{hold_remaining}s）"),
                                        ButtonKind::Secondary,
                                    )
                                    .opacity(0.6)
                                } else {
                                    widgets::button(
                                        p,
                                        "sync-upgrade-confirm",
                                        "确认升级",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.upgrade_crypto_v2(cx)
                                        },
                                    ))
                                }),
                        ),
                )
            })
            .when(self.confirm_rekey, |card| {
                card.child(
                    row_frame(p, false)
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.danger)
                                .child("确认以本机为准重加密云端？本机没有的云端数据会永久丢失。"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        "sync-rekey-cancel",
                                        "取消",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.confirm_rekey = false;
                                            this.confirm_hold_started = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(if hold_remaining > 0 {
                                    widgets::button(
                                        p,
                                        "sync-rekey-hold",
                                        format!("请阅读后果（{hold_remaining}s）"),
                                        ButtonKind::Secondary,
                                    )
                                    .opacity(0.6)
                                } else {
                                    widgets::button(
                                        p,
                                        "sync-rekey-confirm",
                                        "确认重加密",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.rekey_cloud(cx)
                                        },
                                    ))
                                }),
                        ),
                )
            })
            .child(self.input_row(
                p,
                if current == "s3" { "Endpoint" } else { "服务器地址" },
                &self.endpoint_input,
                false,
                window,
                cx,
            ))
            .when(current == "s3", |card| {
                card.child(
                    self.input_row(p, "存储桶", &self.bucket_input, false, window, cx),
                )
                .child(self.input_row(p, "Region", &self.region_input, false, window, cx))
            })
            .child(self.input_row(
                p,
                if current == "s3" { "Access Key" } else { "用户名" },
                &self.username_input,
                false,
                window,
                cx,
            ))
            .child(self.input_row(
                p,
                if current == "s3" { "Secret Key" } else { "密码" },
                &self.password_input,
                false,
                window,
                cx,
            ))
            .child(self.input_row(p, "远端路径", &self.base_path_input, false, window, cx))
            .child(self.input_row(p, "间隔(分钟)", &self.interval_input, false, window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "自动同步")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(div().text_size(crate::theme::font(FONT_XS)).text_color(p.muted).child("按间隔后台同步"))
                        .child({
                            let current = self.auto_sync;
                            let next = !current;
                            orbit_toggle(p, "sync-auto", current, "自动同步", window, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.auto_sync = next;
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "随改同步")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(div().text_size(crate::theme::font(FONT_XS)).text_color(p.muted).child("本地改动后 5 秒内推送"))
                        .child({
                            let current = self.sync_on_change;
                            let next = !current;
                            orbit_toggle(p, "sync-on-change", current, "随改同步", window, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.sync_on_change = next;
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .child(
                row_frame(p, false).child(label_cell(p, "退出时同步")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(div().text_size(crate::theme::font(FONT_XS)).text_color(p.muted).child("退出应用前自动同步一次"))
                        .child({
                            let current = self.settings.sync_on_exit;
                            let next = !current;
                            orbit_toggle(p, "sync-on-exit", current, "退出时同步", window, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.settings.sync_on_exit = next;
                                    this.persist(cx);
                                }))
                        }),
                ),
            )
            .child(self.input_row(p, "超时(秒)", &self.timeout_input, false, window, cx))
            .child(
                row_frame(p, false).child(label_cell(p, "跳过 TLS 校验")).child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(SPACE_LG))
                        .child(div().text_size(crate::theme::font(FONT_XS)).text_color(p.muted).child("仅自签名证书时开启"))
                        .child({
                            let current = self.skip_tls_verify;
                            let next = !current;
                            orbit_toggle(p, "sync-skip-tls", current, "跳过 TLS 校验", window, cx)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.skip_tls_verify = next;
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .when(current == "s3", |card| {
                card.child(self.input_row(p, "会话令牌", &self.session_input, false, window, cx))
            })
            .child(
                row_frame(p, true).child(label_cell(p, "操作")).child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            widgets::button(p, "sync-test", "测试连接", ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.test_sync_connection(cx)
                                })),
                        )
                        .child(
                            widgets::button(p, "sync-save", "保存配置", ButtonKind::Secondary)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.save_sync(cx)
                                })),
                        )
                        .child(
                            widgets::button(p, "sync-run", "立即同步", ButtonKind::Primary)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.run_sync_now(window, cx)
                                })),
                        )
                        .child(
                            widgets::button(p, "sync-cancel", "取消同步", ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    if let Some(engine) = this.engine.as_ref() {
                                        service::sync_cancel(engine);
                                        this.sync_message =
                                            Some("已请求取消同步，将在下一检查点停止".into());
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(self.record.is_some(), |row| {
                            row.child(
                                widgets::button(
                                    p,
                                    "sync-disconnect",
                                    if self.confirm_disconnect {
                                        "取消断开"
                                    } else {
                                        "断开云同步"
                                    },
                                    ButtonKind::DangerGhost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_disconnect = !this.confirm_disconnect;
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                ),
            )
            .when(self.confirm_disconnect, |card| {
                card.child(
                    row_frame(p, false)
                        .child(label_cell(p, "确认断开"))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_TINY))
                                        .text_color(p.muted)
                                        .child("停止同步并清除本地账本；云端与本地数据保留"),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "sync-disconnect-confirm",
                                        "确认断开",
                                        ButtonKind::Danger,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.disconnect_sync(cx)
                                        },
                                    )),
                                ),
                        ),
                )
            })
            .child(card_footer(p, record_hint));

        // 同步历史（A20）：折叠卡头，展开后四档筛选 + 最近 50 条。
        let history_open = self.sync_history_open;
        card = card.child(
            row_frame(p, false)
                .id("sync-history-toggle")
                .cursor_pointer()
                .on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_sync_history(cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.ink)
                                .child("同步历史"),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child(if self.sync_history_loading {
                                    "读取中…".to_string()
                                } else {
                                    format!("最近 {} 条", self.sync_history.len())
                                }),
                        ),
                )
                .child(widgets::glyph(
                    if history_open {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    14.,
                )),
        );
        if history_open {
            card = card.child(segmented_row(
                p,
                "类型",
                "sync-history-scope",
                &SYNC_HISTORY_SCOPES,
                self.sync_history_scope,
                |value, _, cx| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_sync_history_scope(value, cx)
                    }))
                },
                false,
                window,
                cx,
            ));
            if self.sync_history.is_empty() {
                card = card.child(
                    row_frame(p, true).child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(if self.sync_history_loading {
                                "读取中…"
                            } else {
                                "暂无记录"
                            }),
                    ),
                );
            } else {
                let total = self.sync_history.len();
                for (index, row) in self.sync_history.iter().enumerate() {
                    let color = match row.status.as_str() {
                        "success" | "ok" => p.ok,
                        "failed" => p.danger,
                        "running" => p.accent,
                        _ => p.muted,
                    };
                    let time = chrono::DateTime::from_timestamp_millis(row.started_at)
                        .map(|dt| {
                            dt.with_timezone(&chrono::Local)
                                .format("%m-%d %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                    let kind = match row.sync_type.as_str() {
                        "incremental" => "完整同步",
                        "push_only" => "即时推送",
                        "pull_only" => "先拉后推",
                        other => other,
                    };
                    let elapsed = row
                        .finished_at
                        .filter(|finished| *finished > row.started_at)
                        .map(|finished| {
                            format!(" · {:.1}s", (finished - row.started_at) as f64 / 1000.)
                        })
                        .unwrap_or_default();
                    let error = row
                        .error_message
                        .as_deref()
                        .map(|message| format!(" · {message}"))
                        .unwrap_or_default();
                    card = card.child(
                        row_frame(p, index + 1 == total)
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_shrink_0()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(time),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(color)
                                    .child(SharedString::from(format!(
                                        "{kind}{elapsed} · ↑{} ↓{} · 冲突 {}{error}",
                                        row.pushed_count, row.pulled_count, row.conflict_count
                                    ))),
                            ),
                    );
                }
            }
        }
        if let Some(message) = &self.sync_message {
            card = card.child(message_line(p, message));
        }
        if let Some(warning) = &self.sync_warning {
            card = card.child(warning_line(p, warning));
        }
        card.into_any_element()
    }

    /// 备份分区：自动备份偏好 + 本地全量备份列表 + 导出/恢复。
    fn backup_card(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let schedule = self.backup_schedule_key();
        let mut card = widgets::card(p).child(card_header(
            p,
            "备份",
            "全量备份包含业务数据与附件清单；定时备份由宿主 60s 调度器执行，恢复会覆盖当前数据。",
        ));
        card = card.child(segmented_row(
            p,
            "自动备份",
            "backup-schedule",
            &BACKUP_SCHEDULES,
            schedule,
            |value, _, cx| {
                Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
                    if let Some(prefs) = &mut this.backup_prefs {
                        prefs.schedule_type = match value {
                            "hourly" => ScheduleType::Hourly,
                            "daily" => ScheduleType::Daily,
                            "weekly" => ScheduleType::Weekly,
                            "monthly" => ScheduleType::Monthly,
                            "yearly" => ScheduleType::Yearly,
                            _ => ScheduleType::Off,
                        };
                    }
                    this.save_backup_prefs(cx);
                }))
            },
            false,
            window,
            cx,
        ));
        card = card.child(
            row_frame(p, false).child(label_cell(p, "备份时刻")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .w(px(96.))
                            .h(px(32.))
                            .px(px(SPACE_SM))
                            .rounded(px(theme::RADIUS_SM))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .child(
                                div().flex().items_center().h_full().child(
                                    crate::ui::field::input(&self.backup_time)
                                        .appearance(false)
                                        .bordered(false),
                                ),
                            ),
                    )
                    .child(
                        widgets::button(p, "backup-time-save", "保存", ButtonKind::Secondary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.save_backup_prefs(cx)
                            })),
                    ),
            ),
        );
        // 调度粒度：hourly 分钟 / weekly 星期 / monthly·yearly 日 / yearly 月。
        // 此前只写 schedule_type+schedule_time，其余字段永远是 core 默认值。
        if let Some(prefs) = &self.backup_prefs {
            use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
            if prefs.schedule_type == ScheduleType::Hourly {
                card = card.child(
                    row_frame(p, false)
                        .child(label_cell(p, "每小时分钟"))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .w(px(96.))
                                        .h(px(32.))
                                        .px(px(SPACE_SM))
                                        .rounded(px(theme::RADIUS_SM))
                                        .border_1()
                                        .border_color(p.stroke)
                                        .bg(p.control)
                                        .child(
                                            div().flex().items_center().h_full().child(
                                                crate::ui::field::input(&self.backup_minute)
                                                    .appearance(false)
                                                    .bordered(false),
                                            ),
                                        ),
                                )
                                .child(
                                    widgets::button(
                                        p,
                                        "backup-minute-save",
                                        "保存",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, _window, cx| {
                                            this.save_backup_prefs(cx)
                                        },
                                    )),
                                ),
                        ),
                );
            }
            if prefs.schedule_type == ScheduleType::Weekly {
                card = card.child(segmented_row(
                    p,
                    "星期几",
                    "backup-weekday",
                    &BACKUP_WEEKDAYS,
                    self.backup_weekday as usize,
                    |value, _, cx| {
                        Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.backup_weekday = value as u32;
                            this.save_backup_prefs(cx);
                        }))
                    },
                    false,
                    window,
                    cx,
                ));
            }
            if matches!(
                prefs.schedule_type,
                ScheduleType::Monthly | ScheduleType::Yearly
            ) {
                card = card.child(
                    row_frame(p, false).child(label_cell(p, "每月日期")).child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(SPACE_MD))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("1-28"),
                            )
                            .child(
                                div()
                                    .w(px(96.))
                                    .h(px(32.))
                                    .px(px(SPACE_SM))
                                    .rounded(px(theme::RADIUS_SM))
                                    .border_1()
                                    .border_color(p.stroke)
                                    .bg(p.control)
                                    .child(
                                        div().flex().items_center().h_full().child(
                                            crate::ui::field::input(&self.backup_day)
                                                .appearance(false)
                                                .bordered(false),
                                        ),
                                    ),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "backup-day-save",
                                    "保存",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.save_backup_prefs(cx),
                                )),
                            ),
                    ),
                );
            }
            if prefs.schedule_type == ScheduleType::Yearly {
                card = card.child(segmented_row(
                    p,
                    "月份",
                    "backup-month",
                    &BACKUP_MONTHS,
                    self.backup_month as usize,
                    |value, _, cx| {
                        Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.backup_month = value as u32;
                            this.save_backup_prefs(cx);
                        }))
                    },
                    false,
                    window,
                    cx,
                ));
            }
        }
        card = card.child(
            row_frame(p, false).child(label_cell(p, "保留策略")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_LG))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("仅保留最新一份"),
                    )
                    .child({
                        let current = self
                            .backup_prefs
                            .as_ref()
                            .is_some_and(|prefs| prefs.keep_latest);
                        let next = !current;
                        orbit_toggle(
                            p,
                            "backup-keep-latest",
                            current,
                            "仅保留最新一份",
                            window,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                if let Some(prefs) = &mut this.backup_prefs {
                                    prefs.keep_latest = next;
                                }
                                this.save_backup_prefs(cx);
                            },
                        ))
                    }),
            ),
        );
        card = card.child(
            row_frame(p, false).child(label_cell(p, "副本")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_LG))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("本地"),
                    )
                    .child({
                        let current = self
                            .backup_prefs
                            .as_ref()
                            .is_some_and(|prefs| prefs.local_backup_enabled);
                        let next = !current;
                        orbit_toggle(p, "backup-local-enabled", current, "本地备份", window, cx)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                if let Some(prefs) = &mut this.backup_prefs {
                                    prefs.local_backup_enabled = next;
                                }
                                this.save_backup_prefs(cx);
                            }))
                    })
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("云端"),
                    )
                    .child({
                        let current = self
                            .backup_prefs
                            .as_ref()
                            .is_some_and(|prefs| prefs.cloud_backup_enabled);
                        let next = !current;
                        orbit_toggle(p, "backup-cloud-enabled", current, "云端备份", window, cx)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                if let Some(prefs) = &mut this.backup_prefs {
                                    prefs.cloud_backup_enabled = next;
                                }
                                this.save_backup_prefs(cx);
                            }))
                    }),
            ),
        );
        if let Some(prefs) = &self.backup_prefs {
            let next = if prefs.next_backup_at > 0 {
                chrono::DateTime::from_timestamp(prefs.next_backup_at, 0)
                    .map(|dt| {
                        dt.with_timezone(&chrono::Local)
                            .format("%m-%d %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default()
            } else {
                "未排期".to_string()
            };
            card = card.child(info_row(p, "下次备份", SharedString::from(next), false));
        }
        {
            let device = service::backup_device_id();
            let device = if device.len() > 8 {
                format!("{}…", &device[..8])
            } else {
                device
            };
            card = card.child(info_row(p, "设备", SharedString::from(device), false));
        }
        card = card.child(
            row_frame(p, false).child(label_cell(p, "立即备份")).child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(SPACE_MD))
                    .child(
                        widgets::button(p, "backup-export", "导出本地", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.export_backup(false, cx)
                            })),
                    )
                    .child(
                        widgets::button(
                            p,
                            "backup-export-cloud",
                            "导出并上传云端",
                            ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| this.export_backup(true, cx),
                        )),
                    )
                    .child(
                        widgets::button(p, "backup-import-file", "从文件导入…", ButtonKind::Ghost)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.pick_external_backup(cx)
                            })),
                    ),
            ),
        );
        if self.backups.is_empty() {
            card = card.child(
                row_frame(p, true).child(label_cell(p, "备份文件")).child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.muted)
                        .child(if self.backups_loaded {
                            div().child("还没有本地备份")
                        } else {
                            crate::ui::spinner::spinner_text(p, "加载中…")
                        }),
                ),
            );
        } else {
            let count = self.backups.len();
            for (index, entry) in self.backups.iter().enumerate() {
                let last = index + 1 == count;
                let size = format_bytes(entry.file_size as i64);
                let modified = chrono::DateTime::from_timestamp(entry.modified_at, 0)
                    .map(|dt| {
                        dt.with_timezone(&chrono::Local)
                            .format("%m-%d %H:%M")
                            .to_string()
                    })
                    .unwrap_or_default();
                let path = entry.file_path.clone();
                card = card.child(
                    row_frame(p, last)
                        .id(("backup-row", index))
                        .role(Role::ListItem)
                        .aria_label(SharedString::from(entry.filename.clone()))
                        .child(
                            div()
                                .w(px(LABEL_WIDTH))
                                .flex_shrink_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.ink)
                                .child(entry.filename.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(format!("{size} · {modified}")),
                        )
                        .child(
                            widgets::button(p, "backup-restore", "恢复", ButtonKind::Ghost)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.preview_local_backup(path.clone(), false, cx);
                                })),
                        ),
                );
            }
        }
        if self.record.is_some() {
            card = card.child(section_subtitle(p, "云端备份"));
            if self.cloud_backups.is_empty() {
                card = card.child(
                    row_frame(p, true).child(label_cell(p, "云端文件")).child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.muted)
                            .child(if self.cloud_backups_loaded {
                                "云端暂无备份"
                            } else {
                                "加载中…"
                            }),
                    ),
                );
            } else {
                let count = self.cloud_backups.len();
                for (index, entry) in self.cloud_backups.iter().enumerate() {
                    let last = index + 1 == count;
                    let size = format_bytes(entry.size_bytes as i64);
                    let modified = chrono::DateTime::from_timestamp(entry.modified_at, 0)
                        .map(|dt| {
                            dt.with_timezone(&chrono::Local)
                                .format("%m-%d %H:%M")
                                .to_string()
                        })
                        .unwrap_or_default();
                    let cloud_path = entry.cloud_path.clone();
                    let name = entry.name.clone();
                    card = card.child(
                        row_frame(p, last)
                            .id(("cloud-backup-row", index))
                            .role(Role::ListItem)
                            .aria_label(SharedString::from(name.clone()))
                            .child(
                                div()
                                    .w(px(LABEL_WIDTH))
                                    .flex_shrink_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child(entry.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(format!("{size} · {modified}")),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "backup-cloud-restore",
                                    "恢复",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.preview_cloud_backup(
                                            cloud_path.clone(),
                                            name.clone(),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    );
                }
            }
        }
        if let Some(pending) = self.pending_restore.as_ref() {
            let label = pending.label.clone();
            let manifest = &pending.preview.manifest;
            let samples = &pending.preview.sample_tasks;
            let stats = &pending.preview.task_stats;
            let schema_mismatch = pending.preview.schema_mismatch;
            // 全表计数（此前只显示任务/项目两项）：按名称排序压成一行，
            // 让用户知道这次恢复会覆盖哪些表。
            let mut counts: Vec<(String, usize)> = manifest
                .table_counts
                .iter()
                .filter(|(_, count)| **count > 0)
                .map(|(table, count)| (table.clone(), *count))
                .collect();
            counts.sort_by(|a, b| a.0.cmp(&b.0));
            let count_line = counts
                .iter()
                .map(|(table, count)| {
                    let label = match table.as_str() {
                        "todo_tasks" => "任务",
                        "todo_projects" => "项目",
                        "todo_labels" => "标签",
                        "todo_subtasks" => "子任务",
                        "todo_reminders" => "提醒",
                        "todo_comments" => "评论",
                        "todo_task_labels" => "任务标签",
                        "todo_task_relations" => "任务关联",
                        "todo_templates" => "模板",
                        "todo_saved_filters" => "筛选器",
                        other => other,
                    };
                    format!("{label} {count}")
                })
                .collect::<Vec<_>>()
                .join(" · ");
            let schema_note = if schema_mismatch {
                format!(
                    "schema 不一致（备份 {} / 当前 {}）：默认阻止导入，需单独确认。",
                    manifest.schema_version, pending.preview.current_schema_version
                )
            } else {
                String::new()
            };
            // 恢复前先确认备份来自哪台设备（与 Tauri backup-preview-body 同字段）。
            let source_device = {
                let id = manifest.device_id.trim();
                let short = if id.len() > 8 {
                    format!("{}…", &id[..8])
                } else {
                    id.to_string()
                };
                match manifest.device_name.as_deref().map(str::trim) {
                    Some(name) if !name.is_empty() => format!("{name}（{short}）"),
                    _ => short,
                }
            };
            let mut preview_body = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.danger)
                        .child(format!("确认用「{label}」覆盖当前数据？此操作不可撤销。")),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(format!(
                            "备份 v{} · 来源设备 {source_device} · {} · 任务 {}（存活 {} / 完成 {} / 回收站 {}）",
                            manifest.app_version,
                            manifest.created_at,
                            stats.total,
                            stats.alive,
                            stats.done,
                            stats.deleted
                        )),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(if count_line.is_empty() {
                            "备份内没有可恢复的数据表".to_string()
                        } else {
                            count_line
                        }),
                );
            if !samples.is_empty() {
                // Tauri `backup-preview-body`：前 10 条存活任务逐行预览（标题/项目/
                // 状态/优先级/截止），行内滚动限高。
                use chrono::Datelike as _;
                let mut list = div()
                    .id("backup-preview-samples")
                    .flex()
                    .flex_col()
                    .max_h(px(192.))
                    .track_scroll(&self.backup_samples_scroll)
                    .overflow_y_scroll()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.stroke);
                let mut shown = 0usize;
                for task in samples.iter().take(10) {
                    shown += 1;
                    let status = if task.done || task.status == "done" {
                        "已完成"
                    } else if task.status == "doing" {
                        "进行中"
                    } else {
                        "待办"
                    };
                    let priority = (task.priority > 0)
                        .then(|| crate::state::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize]);
                    let due = task
                        .due_date
                        .and_then(|ms| {
                            use chrono::TimeZone as _;
                            chrono::Local.timestamp_millis_opt(ms).single()
                        })
                        .map(|at| format!("{}/{}", at.month(), at.day()))
                        .unwrap_or_else(|| "无截止".to_string());
                    let mut title = div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.ink);
                    if task.done {
                        title = title.line_through().text_color(p.faint);
                    }
                    list = list.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(10.))
                            .py(px(6.))
                            .child(title.child(task.title.clone()))
                            .when_some(task.project.clone(), |row, project| {
                                row.child(
                                    div()
                                        .max_w(px(96.))
                                        .flex_shrink_0()
                                        .truncate()
                                        .text_size(crate::theme::font(FONT_TINY))
                                        .text_color(p.muted)
                                        .child(project),
                                )
                            })
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.muted)
                                    .child(status),
                            )
                            .when_some(priority, |row, priority| {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_size(crate::theme::font(FONT_TINY))
                                        .text_color(p.muted)
                                        .child(priority),
                                )
                            })
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.muted)
                                    .child(due),
                            ),
                    );
                }
                preview_body = preview_body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child(format!("前 {shown} 条任务预览")),
                        )
                        .child(crate::ui::scrollbar::scrolled(
                            &self.backup_samples_scroll,
                            crate::ui::smooth_scroll::glide_key("settings-backup-samples"),
                            p.dark,
                            cx.entity().entity_id(),
                            "backup-preview-scrollbar",
                            list,
                        )),
                );
            }
            if !schema_note.is_empty() {
                preview_body = preview_body.child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.danger)
                        .child(schema_note),
                );
            }
            let mut confirm_col = div().flex().flex_col().items_end().gap(px(SPACE_SM));
            if schema_mismatch {
                let ack = self.restore_schema_ack;
                confirm_col = confirm_col.child(
                    widgets::button(
                        p,
                        "backup-schema-ack",
                        if ack {
                            "✓ 我已知晓强制导入"
                        } else {
                            "我已知晓并强制导入"
                        },
                        if ack {
                            ButtonKind::Secondary
                        } else {
                            ButtonKind::Ghost
                        },
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.restore_schema_ack = !this.restore_schema_ack;
                            cx.notify();
                        },
                    )),
                );
            }
            let armed = self.restore_armed;
            let remaining = self.restore_hold_remaining();
            let ready = armed && remaining == 0;
            let confirm_label = if self.restoring {
                "恢复中…".to_string()
            } else if !armed {
                "确认恢复".to_string()
            } else if remaining > 0 {
                format!("再次确认（{remaining}s）")
            } else {
                "再次确认覆盖".to_string()
            };
            let disabled = self.restoring || (armed && remaining > 0);
            confirm_col = confirm_col
                .child(
                    widgets::button(p, "backup-cancel", "取消", ButtonKind::Secondary).on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.pending_restore = None;
                            this.restore_armed = false;
                            this.restore_hold_started = None;
                            this.restore_schema_ack = false;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    widgets::button(p, "backup-confirm", confirm_label, ButtonKind::Danger)
                        .when(disabled, |button| button.opacity(0.45))
                        .when(ready, |button| button.border_2().border_color(p.danger))
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.restore_pending(cx)
                        })),
                );
            card = card.child(row_frame(p, true).child(preview_body).child(confirm_col));
        }
        if let Some(message) = &self.sync_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 外观分区：字体家族输入行（空 = 系统默认；回车/应用生效，清除恢复默认）。
    fn font_family_row(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self
            .font_family_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        row_frame(p, false)
            .child(label_cell(p, "字体家族"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(
                        div().flex_1().min_w_0().child(crate::ui::field::field(
                            p,
                            crate::ui::field::input(&self.font_family_input)
                                .appearance(false)
                                .bordered(false)
                                .accessibility_id("settings-font-family-input")
                                .aria_label("字体家族"),
                            crate::ui::field::FieldKind::Boxed,
                            focused,
                        )),
                    )
                    .child(
                        widgets::button_small(
                            p,
                            "settings-font-family-apply",
                            "应用",
                            ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                let value =
                                    this.font_family_input.read(cx).value().trim().to_string();
                                this.apply_font_family((!value.is_empty()).then_some(value), cx);
                            },
                        )),
                    )
                    .child(
                        widgets::button_small(
                            p,
                            "settings-font-family-clear",
                            "清除",
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.font_family_input
                                    .update(cx, |state, cx| state.set_value("", window, cx));
                                this.apply_font_family(None, cx);
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    /// 一行文本输入（设置行高 44，输入框 32 居中）。
    fn input_row(
        &self,
        p: &Palette,
        label: &'static str,
        input: &Entity<InputState>,
        last: bool,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let focused = input.read(cx).focus_handle(cx).is_focused(window);
        row_frame(p, last)
            .child(label_cell(p, label))
            .child(
                div().flex_1().min_w_0().child(crate::ui::field::field(
                    p,
                    crate::ui::field::input(input)
                        .appearance(false)
                        .bordered(false),
                    crate::ui::field::FieldKind::Boxed,
                    focused,
                )),
            )
            .into_any_element()
    }
    /// 重启当前进程：先起一个 2s 后拉起同 exe 的助手，再退出自身。
    ///
    /// 主密码启用/清除后旧连接池已关闭，页面只剩只读快照；用户点「立即重启」
    /// 即可重新进入解锁页（与 Tauri relaunch 同语义）。延迟 2s 让单实例互斥量/
    /// 托盘先释放，避免新进程被判成「已有实例」而退出。
    fn relaunch_app() {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe = exe.display().to_string();
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("cmd")
                .args(["/C", &format!("timeout /t 2 >nul & start \"\" \"{exe}\"")])
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("sh")
                .args(["-c", &format!("sleep 2; open \"{exe}\"")])
                .spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("sh")
                .args(["-c", &format!("sleep 2; \"{exe}\" &")])
                .spawn();
        }
    }

    /// 关于分区：版本 / 渲染引擎 / 检查更新 + 更新日志（core `models::changelog`）。
    ///
    /// 检查更新只在用户点按钮时发一次请求（与移动端同口径：不轮询、不上报）。
    /// 更新日志与桌面 Tauri / 移动端的「关于」读同一份 core 数据源，壳层不维护日志常量。
    fn about_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut card = widgets::card(p)
            .child(card_header(
                p,
                "关于",
                "循迹（Orbit）本地优先任务管理：数据留在本机，无账号、无遥测。",
            ))
            .child(info_row(
                p,
                "应用",
                SharedString::from("循迹（Orbit）桌面壳 · GPUI"),
                false,
            ))
            .child(info_row(
                p,
                "版本",
                SharedString::from(format!("v{}", env!("CARGO_PKG_VERSION"))),
                false,
            ))
            .child(info_row(
                p,
                "渲染引擎",
                SharedString::from(crate::about_data::ENGINE_LABEL),
                false,
            ))
            .child(info_row(
                p,
                "数据",
                SharedString::from("全部本地存储 · 无账号 · 无遥测"),
                false,
            ))
            .child(
                row_frame(p, false).child(label_cell(p, "运行时")).child(
                    div().flex().flex_1().items_center().justify_end().child(
                        widgets::button(p, "settings-restart", "立即重启", ButtonKind::Secondary)
                            .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                Self::relaunch_app();
                                cx.quit();
                            })),
                    ),
                ),
            );

        // ── 检查更新 ──
        let status = if self.update_downloading {
            Some(("正在下载更新…", p.accent))
        } else if self.update_checking {
            Some(("正在检查…", p.muted))
        } else {
            match &self.update_check {
                None => None,
                Some(Ok(None)) => Some(("已是最新版本", p.ok)),
                Some(Ok(Some(_))) => Some((
                    // 文案是静态句 + 版本号；借 Box::leak 换 &'static str 不划算，
                    // 这里直接落到下面按钮行的动态 SharedString 分支。
                    "", p.accent,
                )),
                Some(Err(_)) => Some(("检查失败（可稍后重试）", p.danger)),
            }
        };
        let latest_newer = matches!(&self.update_check, Some(Ok(Some(_))));

        let mut row = row_frame(p, true).child(label_cell(p, "检查更新")).child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(SPACE_MD))
                .flex_1()
                .min_w_0(),
        );

        if let Some((text, color)) = status
            && !text.is_empty()
        {
            row = row.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(color)
                    .truncate()
                    .child(SharedString::from(text)),
            );
        }
        if let Some(checked_at) = self.update_checked_at {
            row = row.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("上次检查 {}", format_time_ms(checked_at))),
            );
        }
        if matches!(self.update_check, Some(Err(_))) {
            // 检查失败兜底：直接复制 Release 页链接，让用户改走浏览器下载。
            row = row.child(
                widgets::button(
                    p,
                    "about-update-copy-link",
                    "复制下载链接",
                    ButtonKind::Ghost,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                        "https://github.com/mecoren/orbit/releases/latest".to_string(),
                    ));
                    this.section_message = Some("已复制 Release 下载链接".into());
                    cx.notify();
                })),
            );
        }
        if latest_newer && let Some(Ok(Some(info))) = &self.update_check {
            row = row.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.accent)
                    .truncate()
                    .child(SharedString::from(format!(
                        "发现新版本 v{}",
                        info.version.trim_start_matches('v')
                    ))),
            );
            row = row.child(
                widgets::button_with_icon(
                    p,
                    "about-install-update",
                    if self.update_downloading {
                        "下载中"
                    } else {
                        "下载并安装"
                    },
                    "icons/download.svg",
                    ButtonKind::Primary,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.install_update(cx))),
            );
        }
        row = row.child(
            widgets::button_with_icon(
                p,
                "about-check-update",
                if self.update_checking {
                    "检查中"
                } else {
                    "检查更新"
                },
                icons::REFRESH,
                ButtonKind::Ghost,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.start_update_check(cx))),
        );
        card = card.child(row);

        // ── 更新日志（core 同源数据；点版本行展开要点）──
        card = card.child(section_subtitle(p, "更新日志"));
        let versions = orbit_core::api::changelog_api::changelog_versions();
        if versions.is_empty() {
            card = card.child(empty_row(p, "暂无更新日志"));
        }
        for (index, version) in versions.iter().enumerate() {
            let open = self.changelog_open == Some(index);
            let last = index + 1 == versions.len();
            let header = row_frame(p, last && !open)
                .id(("changelog", index))
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_SM))
                        .w(px(120.))
                        .flex_shrink_0()
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if open { p.accent } else { p.ink })
                                .child(SharedString::from(format!("v{}", version.version))),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(SharedString::from(version.date.clone())),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .truncate()
                        .child(SharedString::from(version.summary.clone())),
                )
                .child(widgets::icon(
                    if open {
                        "icons/chevron-up.svg"
                    } else {
                        "icons/chevron-down.svg"
                    },
                    ICON_SM,
                    p.faint,
                ))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.changelog_open = if this.changelog_open == Some(index) {
                        None
                    } else {
                        Some(index)
                    };
                    cx.notify();
                }));
            card = card.child(header);
            if open {
                let mut changes = div().flex().flex_col().gap(px(SPACE_XS)).py(px(SPACE_MD));
                for change in &version.changes {
                    changes = changes.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(SPACE_SM))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .mt(px(4.))
                                    .size(px(5.))
                                    .rounded(px(RADIUS_PILL))
                                    .bg(SettingsPage::category_color(p, change.category)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(SharedString::from(change.description.clone())),
                            ),
                    );
                }
                card = card.child(
                    div()
                        .w_full()
                        .px(px(SPACE_XL))
                        .pb(px(SPACE_MD))
                        .child(changes),
                );
            }
        }

        card.child(card_footer(
            p,
            "版本信息取自应用清单；更新日志与移动端同源，应用不上报任何遥测数据。",
        ))
        .into_any_element()
    }

    /// 变更分类徽标色（feature 强调蓝 / fix 绿 / refactor 琥珀 / chore 灰）。
    fn category_color(
        p: &Palette,
        category: orbit_core::models::changelog::ChangelogCategory,
    ) -> Hsla {
        use orbit_core::models::changelog::ChangelogCategory as C;
        match category {
            C::Feature => p.accent,
            C::Fix => p.ok,
            C::Refactor => Hsla::from(rgb(0xF59E0B)),
            C::Chore => p.faint,
        }
    }

    /// 启动一次「检查更新」：只在用户点击时发请求，结果留在本页。
    /// 与「下载并安装」共用 `updater::check_available`（`latest-gpui.json`），
    /// 避免检查读 Tauri 清单、安装读 GPUI 清单导致提示与结果打架。
    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        cx.notify();
        // 不 spawn 到 core runtime：`check_available` 是纯网络调用，
        // 直接用 GPUI 的 executor 更省一次跨 runtime 调度。
        cx.spawn(async move |this, cx| {
            let result = crate::updater::check_available().await;
            this.update(cx, |this, cx| {
                this.update_checking = false;
                this.update_check = Some(result);
                this.update_checked_at = Some(chrono::Local::now().timestamp_millis());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 下载并安装更新：拉清单 → 下载 → 验签 → 启动 NSIS `/UPDATE` → 退出进程。
    fn install_update(&mut self, cx: &mut Context<Self>) {
        if self.update_downloading {
            return;
        }
        self.update_downloading = true;
        self.section_message = Some("正在下载更新包…".into());
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let Some(update) = crate::updater::check_available().await? else {
                        return Err("当前已是最新版本".to_string());
                    };
                    let bytes = crate::updater::download_and_verify(&update).await?;
                    Ok::<(Vec<u8>, String), String>((bytes, update.version))
                })
                .await
                .unwrap_or_else(|error| Err(format!("更新任务失败：{error}")));
            this.update(cx, |this, cx| match result {
                Ok((bytes, version)) => {
                    this.section_message =
                        Some(format!("下载完成（v{version}），正在启动安装程序…"));
                    cx.notify();
                    // 直接把安装器拉起结果回传 UI：启动失败（临时目录不可写、
                    // NSIS 被策略拦截等）不再只进日志。成功拉起后本进程退出，
                    // 安装器 /UPDATE 等待旧进程退出并覆盖安装、再重启新版本。
                    match crate::updater::install_and_exit(&bytes, &version) {
                        Ok(()) => std::process::exit(0),
                        Err(error) => {
                            this.update_downloading = false;
                            this.section_message = Some(format!("更新安装失败：{error}"));
                            cx.notify();
                        }
                    }
                }
                Err(error) => {
                    this.update_downloading = false;
                    this.section_message = Some(format!("更新失败：{error}"));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// CSV 导入预览浮层：预设切换 + 统计 + 前 10 行标题 + 确认/取消。
    fn csv_import_overlay(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (_name, _) = self.csv_import_file.as_ref()?;
        let preview = self.csv_import_preview.as_ref();
        let preset = match self.csv_import_preset.as_str() {
            "todoist" => "todoist",
            "ticktick" => "ticktick",
            "ics" => "ics",
            _ => "orbit",
        };
        let file_name = self
            .csv_import_file
            .as_ref()
            .map(|(name, _)| name.clone())
            .unwrap_or_default();

        let mut card = div()
            .id("csv-import-card")
            .focus_trap("settings-csv-import-dialog", &self.overlay_focus)
            .w(px(620.))
            .max_h(px(620.))
            .p(px(SPACE_XXL))
            .flex()
            .flex_col()
            .gap(px(SPACE_MD))
            .rounded(px(theme::RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .track_scroll(&self.csv_import_scroll)
            .overflow_y_scroll()
            // 卡片内按下/点击不再冒泡到遮罩（空 listener 不会吞事件，点正文会误关弹层）。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("导入预览"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(SharedString::from(file_name)),
            )
            .when(self.csv_job.is_none(), |card| {
                let (items, handlers) = segment_items(
                    &CSV_PRESETS,
                    preset,
                    |value, _, cx| {
                        Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            if this.csv_import_preset != value {
                                this.csv_import_preset = value.to_string();
                                this.repreview_csv(cx);
                            }
                        }))
                    },
                    None,
                    cx,
                );
                card.child(crate::ui::segmented::segments(
                    p,
                    "csv-import-preset",
                    &items,
                    move |index, event, window, cx| {
                        if let Some(handler) = handlers.get(index) {
                            handler(event, window, cx);
                        }
                    },
                    window,
                    cx,
                ))
            });
        if let Some(job) = &self.csv_job {
            let processed = job.processed;
            let total = job.total.unwrap_or(0);
            let ratio = if total > 0 {
                processed as f32 / total as f32
            } else {
                0.
            };
            let state_text = if job.cancelled {
                "取消中：当前行写完后停止".to_string()
            } else if job.finished {
                "导入已结束".to_string()
            } else {
                format!("已处理 {processed} / {total} 行")
            };
            card = card
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(state_text)
                        .child(format!("{:.0}%", ratio * 100.)),
                )
                .child(widgets::progress(p, ratio));
        } else if self.csv_import_busy {
            card = card.child(
                div()
                    .py(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child("正在解析…"),
            );
        } else if let Some(preview) = preview {
            card = card.child(
                div()
                    .flex()
                    .gap(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(format!(
                        "待导入 {} · 跳过 {} · 失败 {}",
                        preview.stats.success, preview.stats.skipped, preview.stats.failed
                    )),
            );
            for row in preview.rows.iter().take(10) {
                let title = row.input.title.clone();
                let extra = row
                    .project_title
                    .clone()
                    .map(|project| format!(" · {project}"))
                    .unwrap_or_default();
                let skipped = row
                    .skip_reason
                    .clone()
                    .map(|reason| format!("（跳过：{reason}）"))
                    .unwrap_or_default();
                card = card.child(
                    row_frame(p, false)
                        .child(
                            div()
                                .w(px(42.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(format!("#{}", row.source_line)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(if row.skip_reason.is_some() {
                                    p.faint
                                } else {
                                    p.ink
                                })
                                .child(SharedString::from(format!("{title}{extra}{skipped}"))),
                        ),
                );
            }
            if preview.rows.len() > 10 {
                card = card.child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(format!(
                            "仅展示前 10 行（共 {} 行预览）",
                            preview.rows.len()
                        )),
                );
            }
        }
        let job_active = self.csv_job.as_ref().is_some_and(|job| !job.finished);
        card = card.child(
            div()
                .flex()
                .justify_end()
                .gap(px(SPACE_MD))
                .when(job_active, |row| {
                    row.child(
                        widgets::button(
                            p,
                            "csv-import-cancel-job",
                            "取消导入",
                            ButtonKind::DangerGhost,
                        )
                        .on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.cancel_csv_job(cx)
                            }),
                        ),
                    )
                })
                .when(!job_active, |row| {
                    row.child(
                        widgets::button(p, "csv-import-cancel", "关闭", ButtonKind::Secondary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.cancel_csv_import(cx)
                            })),
                    )
                    .child(
                        widgets::button(p, "csv-import-confirm", "确认导入", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                if !this.csv_import_busy {
                                    this.execute_csv_import(cx)
                                }
                            })),
                    )
                }),
        );

        Some(
            div()
                .id("csv-import-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .role(Role::Dialog)
                .aria_label("导入预览")
                .flex()
                .items_center()
                .justify_center()
                .bg(p.scrim)
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    if this.csv_job.as_ref().is_none_or(|job| job.finished) {
                        this.cancel_csv_import(cx)
                    }
                }))
                .child(crate::ui::scrollbar::scrolled(
                    &self.csv_import_scroll,
                    crate::ui::smooth_scroll::glide_key("settings-csv-import"),
                    p.dark,
                    cx.entity().entity_id(),
                    "csv-import-scrollbar",
                    card,
                ))
                .into_any_element(),
        )
    }

    /// KeyMismatch 恢复浮层：三条出路（输入云端密码 / 导入密钥包 / 以本机为准）。
    ///
    /// 返回 `None` 时不产生任何节点，避免空 div 参与设置页 flex 布局。
    fn recovery_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.recovery_open {
            return None;
        }
        let hold_remaining = self.confirm_hold_remaining();
        let mut card = div()
            .id("sync-recovery-card")
            .focus_trap("settings-sync-recovery-dialog", &self.overlay_focus)
            .w(px(520.))
            .max_h(px(560.))
            .p(px(SPACE_XXL))
            .flex()
            .flex_col()
            .gap(px(SPACE_MD))
            .rounded(px(theme::RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .track_scroll(&self.recovery_scroll)
            .overflow_y_scroll()
            // 同上：恢复弹层卡片按下/点击不得冒泡到遮罩关闭。
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("同步密钥不匹配"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(
                        "本机 Data Key 与云端密文不一致，重输同步密码无效。请选择一种恢复方式：",
                    ),
            );
        if let Some(message) = &self.recovery_message {
            card = card.child(
                div()
                    .px(px(SPACE_MD))
                    .py(px(SPACE_SM))
                    .rounded(px(theme::RADIUS_SM))
                    .bg(p.danger.opacity(0.08))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(message.clone()),
            );
        }
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_XXS))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child("1. 输入加密云端那台设备的同步密码"),
                )
                .child(
                    div()
                        .h(px(32.))
                        .px(px(SPACE_SM))
                        .rounded(px(theme::RADIUS_SM))
                        .border_1()
                        .border_color(p.stroke)
                        .bg(p.control)
                        .child(
                            div().flex().items_center().h_full().child(
                                crate::ui::field::input(&self.recovery_password)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                        ),
                )
                .child(
                    div().flex().justify_end().gap(px(SPACE_MD)).child(
                        widgets::button(
                            p,
                            "recovery-unlock",
                            if self.recovery_busy {
                                "解锁中…"
                            } else {
                                "解锁"
                            },
                            ButtonKind::Primary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                if !this.recovery_busy {
                                    this.recovery_unlock(cx)
                                }
                            },
                        )),
                    ),
                ),
        );
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE_XXS))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child("2. 导入另一台设备导出的密钥包"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(SPACE_MD))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(
                                    self.pending_bundle
                                        .as_ref()
                                        .map(|(name, _)| format!("已选：{name}"))
                                        .unwrap_or_else(|| "尚未选择密钥包".to_string()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(SPACE_MD))
                                .child(
                                    widgets::button(
                                        p,
                                        "recovery-bundle-pick",
                                        "选择文件",
                                        ButtonKind::Secondary,
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &ClickEvent, window, cx| {
                                            this.pick_crypto_bundle(window, cx)
                                        },
                                    )),
                                )
                                .when(self.pending_bundle.is_some(), |row| {
                                    row.child(
                                        widgets::button(
                                            p,
                                            "recovery-bundle-import",
                                            "导入并解锁",
                                            ButtonKind::Primary,
                                        )
                                        .on_click(
                                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                                if !this.recovery_busy {
                                                    this.import_crypto_bundle(false, cx)
                                                }
                                            }),
                                        ),
                                    )
                                }),
                        ),
                ),
        );
        if self.confirm_bundle_force {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.danger)
                            .child("本地已有不同的同步密钥；强制导入会切换本机 Data Key。"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(SPACE_MD))
                            .child(
                                widgets::button(
                                    p,
                                    "recovery-bundle-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_bundle_force = false;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "recovery-bundle-force",
                                    "强制导入",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.import_crypto_bundle(true, cx)
                                    },
                                )),
                            ),
                    ),
            );
        }
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("3. 以本机为准：放弃解不开的云端数据，全量重加密覆盖。"),
                )
                .child(
                    widgets::button(p, "recovery-rekey", "以本机为准", ButtonKind::DangerGhost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.confirm_rekey = true;
                            this.arm_confirm_hold(cx);
                            cx.notify();
                        })),
                ),
        );
        if self.confirm_rekey {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.danger)
                            .child("本机没有的云端数据会永久丢失。确认继续？"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(SPACE_MD))
                            .child(
                                widgets::button(
                                    p,
                                    "recovery-rekey-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.confirm_rekey = false;
                                        this.confirm_hold_started = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(if hold_remaining > 0 {
                                widgets::button(
                                    p,
                                    "recovery-rekey-hold",
                                    format!("请阅读后果（{hold_remaining}s）"),
                                    ButtonKind::Secondary,
                                )
                                .opacity(0.6)
                            } else {
                                widgets::button(
                                    p,
                                    "recovery-rekey-confirm",
                                    "确认覆盖",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        if !this.recovery_busy {
                                            this.rekey_cloud(cx)
                                        }
                                    },
                                ))
                            }),
                    ),
            );
        }
        card =
            card.child(div().flex().justify_end().child(
                widgets::button(p, "recovery-close", "关闭", ButtonKind::Ghost).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.close_recovery(cx)),
                ),
            ));

        Some(
            div()
                .id("sync-recovery-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .role(Role::Dialog)
                .aria_label("同步密钥不匹配")
                .flex()
                .items_center()
                .justify_center()
                .bg(p.scrim)
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    // 恢复操作在途时点遮罩不得关窗（避免隐藏进行中的上下文）。
                    if !this.recovery_busy {
                        this.close_recovery(cx);
                    }
                }))
                .child(crate::ui::scrollbar::scrolled(
                    &self.recovery_scroll,
                    crate::ui::smooth_scroll::glide_key("settings-sync-recovery"),
                    p.dark,
                    cx.entity().entity_id(),
                    "sync-recovery-scrollbar",
                    card,
                ))
                .into_any_element(),
        )
    }
}

impl EventEmitter<SettingsEvent> for SettingsPage {}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.startup_hooks_pending {
            self.startup_hooks_pending = false;
            if let Ok(query) = std::env::var("ORBIT_START_SETTINGS_SEARCH")
                && !query.is_empty()
            {
                self.section_search
                    .update(cx, |state, cx| state.set_value(&query, window, cx));
            }
            if let Ok(target) = std::env::var("ORBIT_START_SETTINGS_LOCATE")
                && let Some((section_index, title)) = target.split_once(':')
                && let Some(section) = section_index
                    .parse::<u8>()
                    .ok()
                    .and_then(|index| SettingsSection::ALL.get(index as usize).copied())
            {
                self.section = section;
                self.located = Some((title.to_string(), std::time::Instant::now()));
            }
        }
        // 激活同步配置回填连接字段（InputState 写入需要 Window）。
        if self.sync_prefill_pending {
            self.sync_prefill_pending = false;
            if let Some(record) = self.record.clone() {
                let path = if record.path.trim().is_empty() {
                    "orbit".to_string()
                } else {
                    record.path.clone()
                };
                let timeout = if record.timeout > 0 {
                    record.timeout.to_string()
                } else {
                    "30".to_string()
                };
                let fields = [
                    (&self.endpoint_input, record.endpoint),
                    (&self.bucket_input, record.bucket),
                    (&self.region_input, record.region),
                    (&self.username_input, record.device_id),
                    (&self.base_path_input, path),
                    (&self.interval_input, record.sync_interval.to_string()),
                    (&self.timeout_input, timeout),
                ];
                for (input, value) in fields {
                    input.update(cx, |state, cx| state.set_value(&value, window, cx));
                }
            }
        }
        // 每日摘要时刻由异步加载回填；InputState 写入需要 Window，放到渲染帧做一次。
        if let Some(text) = self.digest_prefill.take() {
            self.digest_time
                .update(cx, |state, cx| state.set_value(&text, window, cx));
        }
        if let Some(text) = self.backup_time_prefill.take() {
            self.backup_time
                .update(cx, |state, cx| state.set_value(&text, window, cx));
        }
        if let Some(text) = self.backup_day_prefill.take() {
            self.backup_day
                .update(cx, |state, cx| state.set_value(&text, window, cx));
        }
        if let Some(text) = self.backup_minute_prefill.take() {
            self.backup_minute
                .update(cx, |state, cx| state.set_value(&text, window, cx));
        }
        let palette = Palette::current(cx);
        // 定位高亮 1.8s 缓出：render 期续帧，过期即清空目标（Argus tick_settings）。
        if let Some((_, at)) = &self.located {
            if at.elapsed().as_secs_f32() >= LOCATED_DURATION_SECS {
                self.located = None;
            } else {
                window.request_animation_frame();
            }
        }
        let query = self.section_search.read(cx).value().trim().to_string();
        let located_target = self.located.as_ref().and_then(|(title, at)| {
            let tint = located_tint(at.elapsed().as_secs_f32());
            (tint > 0.001).then(|| (title.clone(), tint))
        });
        let _located_scope = LocatedScope::enter(
            located_target
                .as_ref()
                .map(|(title, tint)| (title.as_str(), *tint)),
        );
        let section_content = if query.is_empty() {
            self.render_section(&palette, window, cx)
        } else {
            self.search_results(&palette, cx)
        };
        let error_banner = self
            .error
            .as_ref()
            .map(|message| render_error_banner(&palette, message));
        let current = self.section;

        let nav = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(NAV_WIDTH))
            .h_full()
            .bg(palette.layer)
            .border_r_1()
            .border_color(palette.stroke)
            .p(px(SPACE_MD))
            .gap(px(SPACE_XXS))
            .child(
                div()
                    .px(px(SPACE_LG))
                    .pt(px(SPACE_MD))
                    .pb(px(SPACE_LG))
                    .text_size(crate::theme::font(SECTION_TITLE_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.ink)
                    .child("设置"),
            )
            .child(
                div()
                    .mx(px(SPACE_SM))
                    .mb(px(SPACE_SM))
                    .child(crate::ui::field::field(
                        &palette,
                        crate::ui::field::input(&self.section_search)
                            .appearance(false)
                            .bordered(false),
                        crate::ui::field::FieldKind::Boxed,
                        self.section_search
                            .read(cx)
                            .focus_handle(cx)
                            .is_focused(window),
                    )),
            )
            .children(SettingsSection::ALL.iter().map(|section| {
                let section = *section;
                let active = section == current;
                // 同步冲突未处理数徽标（进设置即预载，不必先点开分区）。
                let badge = (section == SettingsSection::SyncConflicts).then(|| {
                    self.conflicts
                        .iter()
                        .filter(|conflict| conflict.resolution == "unresolved")
                        .count()
                });
                nav_item(
                    &palette,
                    section,
                    active,
                    badge,
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.select_section(section, cx)
                    }),
                )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .px(px(SPACE_LG))
                    .py(px(SPACE_MD))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(palette.faint)
                    .child("改动自动保存 · 本地优先"),
            );

        let content = crate::ui::scrollbar::scrolled(
            &self.scroll,
            crate::ui::smooth_scroll::glide_key("settings"),
            palette.dark,
            cx.entity().entity_id(),
            "settings-scrollbar",
            div()
                .id("settings-scroll")
                .flex()
                .flex_col()
                .w_full()
                .h_full()
                .track_scroll(&self.scroll)
                .overflow_y_scroll()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .w_full()
                        .py(px(SPACE_XXL))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w_full()
                                .max_w(px(CONTENT_MAX_WIDTH))
                                .px(px(SPACE_XXL))
                                .gap(px(SPACE_XL))
                                .children(error_banner)
                                .child(section_content),
                        ),
                ),
        )
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0();

        div()
            .relative()
            .flex()
            .flex_row()
            .w_full()
            .h_full()
            .bg(palette.background)
            .child(nav)
            .child(content)
    }
}

/// 左侧导航项：44px 行高，选中态 accent 软底 + accent 文字 + 左侧无竖条（与移动端设置页同语言）。
/// 冲突表名 → 中文（未收录回落原始表名，不隐藏信息）。
fn conflict_table_label(table: &str) -> &str {
    match table {
        "todo_projects" => "项目",
        "todo_tasks" => "任务",
        "todo_subtasks" => "子任务",
        "todo_labels" => "标签",
        "todo_task_labels" => "任务标签",
        "todo_comments" => "评论",
        "todo_task_relations" => "任务关系",
        "todo_reminders" => "提醒",
        "todo_task_attachments" => "附件关联",
        "todo_saved_filters" => "筛选器",
        "todo_templates" => "任务模板",
        other => other,
    }
}

fn nav_item(
    p: &Palette,
    section: SettingsSection,
    active: bool,
    badge: Option<usize>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut item = div()
        .flex()
        .items_center()
        .gap(px(SPACE_LG))
        .h(px(ROW_HEIGHT))
        .px(px(SPACE_LG))
        .rounded(px(RADIUS_MENU))
        .cursor_pointer()
        .text_size(crate::theme::font(FONT_SM));
    if active {
        item = item
            .bg(p.accent_soft())
            .text_color(p.accent)
            .font_weight(FontWeight::MEDIUM);
    } else {
        item = item.text_color(p.ink);
    }
    let icon_color = if active { p.accent } else { p.muted };
    let hover_bg = if active { p.accent_soft() } else { p.hover };
    item.child(widgets::icon(section.icon(), ICON_MD, icon_color))
        .child(div().flex_1().min_w_0().truncate().child(section.label()))
        .when_some(badge.filter(|count| *count > 0), |item, count| {
            item.child(crate::ui::shell::status_badge(p, count.to_string(), true))
        })
        .id(section.id())
        .role(Role::Button)
        .aria_label(section.label())
        .hover(|style| style.bg(hover_bg))
        .on_click(on_click)
}

/// 分区卡标题块：18 semibold 标题 + 12 muted 描述。
/// 分段选择行：左标题 + 右分段控件。
///
/// 分段本体的卡面/胶囊/动效归共享原语 `ui::segmented`（Argus `.segmented` 口径），
/// 这里只做「选项值 ↔ 下标」的桥接；处理器在渲染期一次性生成后装箱，
/// 点击时按下标取用（`segments` 的回调需 `'static`，不能捕获 `&mut cx`）。
// 行内桥接参数天然多（标题/分组/选项/当前值/回调/尾行/窗口/上下文），
// 与 `oss_components::c` 同处理；拆 struct 只会让调用点更啰嗦。
#[allow(clippy::too_many_arguments)]
fn segmented_row<T: Copy + PartialEq + 'static>(
    p: &Palette,
    title: &'static str,
    group_id: &'static str,
    options: &[(T, &'static str)],
    current: T,
    on_select: impl Fn(T, usize, &mut Context<SettingsPage>) -> ClickFn,
    last: bool,
    window: &mut Window,
    cx: &mut Context<SettingsPage>,
) -> Div {
    let (items, handlers) = segment_items(options, current, on_select, None, cx);
    row_frame(p, last)
        .child(label_cell(p, title))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(crate::ui::segmented::segments(
                    p,
                    group_id,
                    &items,
                    move |index, event, window, cx| {
                        if let Some(handler) = handlers.get(index) {
                            handler(event, window, cx);
                        }
                    },
                    window,
                    cx,
                )),
        )
}

/// 带绝对字重预览的分段行（字重档位：每个标签按自身字重显示）。
#[allow(clippy::too_many_arguments)] // 与 segmented_row 同构 + 一组预览字重；拆结构体只会更绕。
fn segmented_row_weighted<T: Copy + PartialEq + 'static>(
    p: &Palette,
    title: &'static str,
    group_id: &'static str,
    options: &[(T, &'static str)],
    weights: &[f32],
    current: T,
    on_select: impl Fn(T, usize, &mut Context<SettingsPage>) -> ClickFn,
    last: bool,
    window: &mut Window,
    cx: &mut Context<SettingsPage>,
) -> Div {
    let (items, handlers) = segment_items(options, current, on_select, Some(weights), cx);
    row_frame(p, last)
        .child(label_cell(p, title))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(crate::ui::segmented::segments(
                    p,
                    group_id,
                    &items,
                    move |index, event, window, cx| {
                        if let Some(handler) = handlers.get(index) {
                            handler(event, window, cx);
                        }
                    },
                    window,
                    cx,
                )),
        )
}

/// 选项表 → 共享分段原语的 `SegmentItem` + 逐项点击处理器。
fn segment_items<T: Copy + PartialEq + 'static>(
    options: &[(T, &'static str)],
    current: T,
    on_select: impl Fn(T, usize, &mut Context<SettingsPage>) -> ClickFn,
    weights: Option<&[f32]>,
    cx: &mut Context<SettingsPage>,
) -> (
    Vec<crate::ui::segmented::SegmentItem>,
    std::rc::Rc<Vec<ClickFn>>,
) {
    let items = options
        .iter()
        .enumerate()
        .map(|(index, (value, label))| {
            let selected = *value == current;
            match weights.and_then(|weights| weights.get(index).copied()) {
                Some(weight) => {
                    crate::ui::segmented::SegmentItem::weighted(*label, selected, weight)
                }
                None => crate::ui::segmented::SegmentItem::text(*label, selected),
            }
        })
        .collect();
    let handlers = std::rc::Rc::new(
        options
            .iter()
            .enumerate()
            .map(|(index, (value, _))| on_select(*value, index, cx))
            .collect(),
    );
    (items, handlers)
}

/// 设置卡底部的操作结果/错误提示行。
/// 冲突 diff 的单列：标题 + 等宽载荷（超长截断到 4000 字符）。
fn conflict_payload_column(p: &Palette, title: &'static str, payload: &str) -> AnyElement {
    let text = if payload.chars().count() > 4000 {
        let head: String = payload.chars().take(4000).collect();
        format!("{head}\n…（已截断）")
    } else {
        payload.to_string()
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(SPACE_XS))
        .child(
            div()
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.faint)
                .child(title),
        )
        .child(
            div()
                .max_h(px(220.))
                .rounded(px(RADIUS))
                .border_1()
                .border_color(p.stroke)
                .bg(p.control)
                .p(px(SPACE_SM))
                .font_family(theme::fonts::mono())
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(p.ink)
                .child(text),
        )
        .into_any_element()
}

/// 冲突载荷字段级 diff：只比较两侧都存在的业务字段，跳过同步元数据。
///
/// 与 React `sync-conflict-section.tsx::diffFields` 同口径；GPUI 之前直接并排
/// 两列原始 JSON，用户无法一眼看出哪一列改了什么。
fn conflict_field_diff(loser: &str, winner: &str) -> Vec<(String, String, String)> {
    let (Ok(serde_json::Value::Object(loser)), Ok(serde_json::Value::Object(winner))) = (
        serde_json::from_str::<serde_json::Value>(loser),
        serde_json::from_str::<serde_json::Value>(winner),
    ) else {
        return Vec::new();
    };
    const SKIP: [&str; 9] = [
        "id",
        "uuid",
        "_table",
        "is_deleted",
        "deleted_at",
        "created_at",
        "updated_at",
        "version",
        "device_id",
    ];
    let mut rows = Vec::new();
    for (key, winner_value) in &winner {
        if SKIP.contains(&key.as_str()) {
            continue;
        }
        let Some(loser_value) = loser.get(key) else {
            continue;
        };
        if loser_value == winner_value {
            continue;
        }
        rows.push((
            conflict_field_label(key).to_string(),
            conflict_value_text(loser_value),
            conflict_value_text(winner_value),
        ));
    }
    rows
}

fn conflict_field_label(key: &str) -> &str {
    match key {
        "title" => "标题",
        "description" => "描述",
        "project_id" => "项目",
        "priority" => "优先级",
        "status" => "状态",
        "done" => "完成",
        "done_at" => "完成时间",
        "due_date" => "截止",
        "start_date" => "开始",
        "repeat_mode" => "重复模式",
        "repeat_interval" => "重复间隔",
        "percent_done" => "完成度",
        "is_favorite" => "收藏",
        "my_day_date" => "我的一天",
        "duration_minutes" => "时长",
        "position" => "排序位置",
        "name" => "名称",
        "color" => "颜色",
        "parent_id" => "父级",
        other => other,
    }
}

/// 字段值 → 单行预览（长文本截断，避免撑爆弹层）。
fn conflict_value_text(value: &serde_json::Value) -> String {
    let text = match value {
        serde_json::Value::Null => "∅".to_string(),
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if text.chars().count() > 80 {
        let head: String = text.chars().take(80).collect();
        format!("{head}…")
    } else {
        text
    }
}

/// 字节数 → 人类可读（备份列表用）。
/// 节假日逐日行：M月D日 + 休/班徽标 + 名称（Tauri `calendar-section` `<li>` 1:1）。
fn holiday_item_row(p: &Palette, item: &orbit_core::api::holiday_api::HolidayInfo) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .h(px(24.))
        .child(
            div()
                .w(px(56.))
                .flex_shrink_0()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(crate::logic::holiday_md_label(&item.date)),
        )
        .child(
            div()
                .size(px(16.))
                .flex_shrink_0()
                .rounded(px(3.))
                .bg(if item.is_holiday { p.accent } else { p.warn })
                .flex()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.on_accent)
                .child(if item.is_holiday { "休" } else { "班" }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.ink)
                .child(item.name.clone()),
        )
}

fn format_bytes(bytes: i64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    let value = bytes.max(0) as f64;
    if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{:.0} B", value)
    }
}

/// 毫秒时间戳 → 本地 `YYYY-MM-DD HH:MM`；0 视为「从未」。
fn format_time_ms(ms: i64) -> String {
    if ms <= 0 {
        return "从未".to_string();
    }
    use chrono::{Local, TimeZone};
    match Local.timestamp_millis_opt(ms).single() {
        Some(value) => value.format("%Y-%m-%d %H:%M").to_string(),
        None => "从未".to_string(),
    }
}

/// 逻辑时钟毫秒 → 「原值 · 本地时间」；0 视为未推进（该值不是上次同步时间）。
fn format_clock_ms(value: i64) -> String {
    if value <= 0 {
        "未推进".to_string()
    } else {
        format!("{value} · {}", format_time_ms(value))
    }
}

/// 同步账本：远端数据桶（表 → 桶号 → 指纹）。
///
/// 桶数量天然有界（同步白名单表数 × 当前桶数）；每表只展示前 8 个桶，
/// 其余记「+N」，避免 20k 任务库在设置页一次建出上百行。
fn ledger_bucket_block(
    p: &Palette,
    snapshot: &std::collections::BTreeMap<String, std::collections::BTreeMap<u32, String>>,
) -> Div {
    if snapshot.is_empty() {
        return empty_row(p, "暂无（尚未成功同步）");
    }
    let mut list = div().flex().flex_col();
    for (table, buckets) in snapshot {
        let entries = buckets
            .iter()
            .take(8)
            .map(|(key, fingerprint)| {
                format!("{key}:{}", fingerprint.chars().take(8).collect::<String>())
            })
            .collect::<Vec<_>>()
            .join("  ");
        let more = if buckets.len() > 8 {
            format!("  +{}", buckets.len() - 8)
        } else {
            String::new()
        };
        list = list.child(
            div()
                .flex()
                .items_baseline()
                .gap(px(SPACE_SM))
                .px(px(SPACE_LG))
                .py(px(3.))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.ink)
                        .child(table.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(format!("{} 桶", buckets.len())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(SharedString::from(format!("{entries}{more}"))),
                ),
        );
    }
    list
}

/// 同步账本：远端墓碑桶（表 → `YYYY-MM` → 指纹）。
fn ledger_tombstone_block(
    p: &Palette,
    snapshot: &std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
) -> Div {
    if snapshot.is_empty() {
        return empty_row(p, "暂无");
    }
    let mut list = div().flex().flex_col();
    for (table, buckets) in snapshot {
        let entries = buckets
            .iter()
            .take(8)
            .map(|(key, fingerprint)| {
                format!("{key}:{}", fingerprint.chars().take(8).collect::<String>())
            })
            .collect::<Vec<_>>()
            .join("  ");
        let more = if buckets.len() > 8 {
            format!("  +{}", buckets.len() - 8)
        } else {
            String::new()
        };
        list = list.child(
            div()
                .flex()
                .items_baseline()
                .gap(px(SPACE_SM))
                .px(px(SPACE_LG))
                .py(px(3.))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.ink)
                        .child(table.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.muted)
                        .child(format!("{} 桶", buckets.len())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(SharedString::from(format!("{entries}{more}"))),
                ),
        );
    }
    list
}

/// 通知类型 → 中文标签（core `kind` 取值见 notification_log_api 行注释）。
fn notification_kind_label(kind: &str) -> &'static str {
    match kind {
        "reminder_due" => "到期提醒",
        "snooze" => "贪睡",
        "complete" => "完成",
        "digest" => "每日摘要",
        "boot_skip" => "启动跳过",
        _ => "其他",
    }
}

/// 模板 payload JSON → 一行摘要（缺键即不展示，与套用语义一致）。
fn template_summary(payload: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return "（模板内容无法解析）".to_string();
    };
    let mut parts: Vec<String> = Vec::new();
    if let Some(title) = value.get("title").and_then(|v| v.as_str())
        && !title.is_empty()
    {
        parts.push(format!("标题：{title}"));
    }
    if let Some(priority) = value.get("priority").and_then(|v| v.as_i64()) {
        parts.push(format!("优先级 {priority}"));
    }
    if let Some(offset) = value.get("due_offset_days").and_then(|v| v.as_i64()) {
        parts.push(format!("截止偏移 {offset} 天"));
    }
    if let Some(subtasks) = value.get("subtasks").and_then(|v| v.as_array()) {
        parts.push(format!("{} 条子任务", subtasks.len()));
    }
    if parts.is_empty() {
        "（空模板）".to_string()
    } else {
        parts.join(" · ")
    }
}

/// 分区内的小标题（表格/列表前的分组说明）。
/// 快捷键分区：与 `?` 帮助面板共用 `logic::SHORTCUT_GROUPS`（Tauri 同一张表）。
fn shortcuts_card(p: &Palette) -> AnyElement {
    let mut card = widgets::card(p).child(card_header(
        p,
        "快捷键",
        "全局命令与列表导航键位一览；任意页面按 ? 可随时呼出速查面板。",
    ));
    for (title, items) in crate::logic::SHORTCUT_GROUPS {
        card = card.child(section_subtitle(p, title));
        for (key, action) in *items {
            card = card.child(
                row_frame(p, false)
                    .child(div().w(px(128.)).flex().child(widgets::kbd(p, *key)))
                    .child(
                        div()
                            .flex_1()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.ink)
                            .child(*action),
                    ),
            );
        }
    }
    card.child(card_footer(
        p,
        format!(
            "键位来源与 ? 帮助面板同一张表；改键需先改 logic::SHORTCUT_GROUPS。\n{}",
            crate::hotkey::platform_support_note()
        ),
    ))
    .into_any_element()
}

/// 占位卡：诚实说明「未接入」+ React 版已有条目清单。
fn placeholder_card(
    p: &Palette,
    title: &'static str,
    description: &'static str,
    lines: &[&'static str],
    react_entry: &'static str,
) -> AnyElement {
    let mut card = widgets::card(p).child(card_header_with_badge(p, title, description));
    for line in lines {
        card = card.child(note_line(p, line));
    }
    card.child(card_footer(p, react_entry)).into_any_element()
}

/// 占位卡正文条目：小圆点 + muted 文案。
fn note_line(p: &Palette, text: &'static str) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(SPACE_MD))
        .px(px(SPACE_XL))
        .py(px(SPACE_SM))
        .child(
            div()
                .mt(px(6.))
                .size(px(4.))
                .rounded(px(RADIUS_PILL))
                .bg(p.faint),
        )
        .child(
            div()
                .flex_1()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(text),
        )
}

/// 模板草稿 → payload JSON（只存有值字段；与 Tauri `draftToPayload` 同口径）。
///
/// 抽成纯函数便于单测：坏输入（非整数偏移）返回可读错误，避免把脏 payload
/// 写进 `todo_templates` 后被 core 白名单校验拒绝。
pub fn build_template_payload_json(
    title: &str,
    notes: &str,
    priority: i32,
    due_offset: &str,
    subtasks: &str,
) -> Result<String, String> {
    let mut payload = serde_json::Map::new();
    let title = title.trim();
    if !title.is_empty() {
        payload.insert("title".into(), serde_json::Value::String(title.to_string()));
    }
    let notes = notes.trim();
    if !notes.is_empty() {
        payload.insert("notes".into(), serde_json::Value::String(notes.to_string()));
    }
    if priority != 0 {
        payload.insert(
            "priority".into(),
            serde_json::Value::Number(priority.into()),
        );
    }
    let due_offset = due_offset.trim();
    if !due_offset.is_empty() {
        let days = due_offset
            .parse::<i64>()
            .map_err(|_| "截止偏移天数必须是整数".to_string())?;
        payload.insert("due_offset_days".into(), days.into());
    }
    let items: Vec<serde_json::Value> = subtasks
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::Value::String(line.to_string()))
        .collect();
    if !items.is_empty() {
        payload.insert("subtasks".into(), serde_json::Value::Array(items));
    }
    Ok(serde_json::Value::Object(payload).to_string())
}

/// 关于分区：版本 / 渲染引擎 / 数据与隐私 / 更新日志（固定文案）。
/// 顶部错误提示条（保存失败 / 打开目录失败）。
fn render_error_banner(p: &Palette, message: &str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(SPACE_MD))
        .w_full()
        .rounded(px(RADIUS_MENU))
        .border_1()
        .border_color(p.danger)
        .bg(p.danger.opacity(0.12))
        .px(px(SPACE_LG))
        .py(px(SPACE_MD))
        .child(widgets::icon("icons/triangle-alert.svg", ICON_MD, p.danger))
        .child(
            div()
                .flex_1()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.danger)
                .child(message.to_string()),
        )
        .into_any_element()
}

/// 把 settings.font_weight_level 限制到五档控件域（0..=4）。
fn weight_option(level: u32) -> u8 {
    level.min(4) as u8
}

/// 用系统文件管理器打开目录。
fn open_in_file_manager(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(path).spawn().map(|_| ())
}
