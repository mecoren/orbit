//! 设置页（GPUI 壳）——左侧分区导航 + 右侧滚动内容区。
//!
//! 分区能力现状（诚实标注，不假冒）：
//! - **外观**：主题模式 / 字号 / 字重真实写入 `crate::settings::Settings` 并落盘，
//!   主题切换额外调 [`theme::apply`] 即时换肤，并通过 [`SettingsEvent`] 通知宿主。
//! - **待办**：视图模式 / 排序方式 / 隐藏已完成同样真实读写 settings。
//! - **数据**：只读展示数据目录、库统计（由宿主经 [`SettingsPage::set_stats`] 注入）
//!   与回收站策略；「打开数据目录」走系统文件管理器。
//! - **日历 / 安全 / 同步 / 快捷键 / 模板 / 通知 / 诊断**：占位卡，说明这些能力
//!   由 orbit-core 或 Tauri 壳承载、GPUI 壳尚未接入，并列出 Tauri/React 版已有条目。
//! - **关于**：版本、渲染引擎与「本地优先 / 无遥测」口径。
//!
//! 本组件不直连数据库、不发 IPC：`service` 句柄暂存供后续接线，统计由宿主注入。

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, EventEmitter, FontWeight, SharedString,
    Stateful, Window, WindowAppearance, div, px,
};
use orbit_core::full_sync_backup::backup_repository::BackupEntry;
use orbit_core::models::sync_config::{SyncConfigRecord, SyncConfigSaveInput};
use orbit_core::sync_crypto::SyncCryptoService;
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::service;
use crate::settings::{self, Settings};
use crate::theme::{self, Palette, PaletteId};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 页面内点击处理器的统一装箱类型（分段选择器需按「选项值」生成处理器）。
type ClickFn = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// 左栏宽度（任务规格：180px）。
const NAV_WIDTH: f32 = 180.0;
/// 右侧内容区最大宽度。
const CONTENT_MAX_WIDTH: f32 = 720.0;
/// 分区卡标题字号（任务规格 18；tokens 无 18 档）。
const SECTION_TITLE_SIZE: f32 = 18.0;
/// 设置行高（任务规格 44）。
const ROW_HEIGHT: f32 = 44.0;
/// 行标题列宽。
const LABEL_WIDTH: f32 = 132.0;
/// 分段选择器单段高度。
const SEGMENT_HEIGHT: f32 = 26.0;

/// 主题模式三档（值, 文案）。
const THEME_MODES: [(&str, &str); 3] =
    [("system", "跟随系统"), ("light", "浅色"), ("dark", "深色")];
/// 字号五档（settings.font_size_level 0..=4）。
const FONT_SIZES: [(u8, &str); 5] = [(0, "很小"), (1, "小"), (2, "标准"), (3, "大"), (4, "很大")];
/// 字重三档：0=细(300)、1=标准(400)、4=粗(700)，与 settings.font_weight_level 同一档位域。
const FONT_WEIGHTS: [(u8, &str); 3] = [(0, "细"), (1, "标准"), (4, "粗")];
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
    Notifications,
    Diagnostics,
    About,
}

impl SettingsSection {
    /// 全部分区（导航顺序）。
    pub const ALL: [SettingsSection; 12] = [
        Self::Appearance,
        Self::Data,
        Self::Todo,
        Self::Calendar,
        Self::Security,
        Self::Sync,
        Self::Backup,
        Self::Shortcuts,
        Self::Templates,
        Self::Notifications,
        Self::Diagnostics,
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
            Self::Notifications => "通知",
            Self::Diagnostics => "诊断",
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
            Self::Notifications => "icons/bell.svg",
            Self::Diagnostics => "icons/stethoscope.svg",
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
            Self::Notifications => "settings-nav-notifications",
            Self::Diagnostics => "settings-nav-diagnostics",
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
    /// 字号档位改变（0..=4 对应 settings.font_size_level）。
    FontSizeChanged(u8),
    /// 字重档位改变（0..=4 对应 settings.font_weight_level）。
    FontWeightChanged(u8),
    /// 请求关闭设置页（宿主据此回退页面/关闭窗口）。
    Closed,
    /// 数据被整体替换（备份恢复）——宿主必须重载快照。
    DataChanged,
}

/// 设置页实体。
pub struct SettingsPage {
    /// core 运行时句柄：暂存，供后续接线数据统计与同步能力；本页不发起任何任务。
    service: Handle,
    /// 宿主传入的主题 id（bool：true = 深色），仅作记录，渲染以全局 Palette 为准。
    palette: PaletteId,
    /// 当前已载入的设置（外观/待办分区直接读写它并落盘）。
    settings: Settings,
    /// 当前选中的分区。
    section: SettingsSection,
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
    sync_message: Option<String>,
    /// 本地备份列表与恢复确认。
    backups: Vec<BackupEntry>,
    backups_loaded: bool,
    confirm_restore: Option<PathBuf>,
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
    old_password: Entity<InputState>,
    new_password: Entity<InputState>,
    confirm_password: Entity<InputState>,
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
        let sync_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("同步密码")
                .masked(true)
        });
        let old_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("当前主密码")
                .masked(true)
        });
        let new_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("新主密码（至少 8 位）")
                .masked(true)
        });
        let confirm_password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("再次输入新主密码")
                .masked(true)
        });
        Self {
            service: handle,
            palette,
            settings,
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
            backups: Vec::new(),
            backups_loaded: false,
            confirm_restore: None,
            engine_choice: "webdav".to_string(),
            endpoint_input,
            bucket_input,
            region_input,
            username_input,
            password_input,
            base_path_input,
            interval_input,
            sync_password,
            old_password,
            new_password,
            confirm_password,
        }
    }

    /// 宿主在启动成功后注入连接池与同步单例。
    pub fn set_pool(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.refresh_sync(cx);
    }

    /// 注入同步加密服务（同一进程单例）与引擎（「立即同步」用）。
    pub fn set_sync_crypto(
        &mut self,
        crypto: SyncCryptoService,
        engine: orbit_core::cloud_sync::engine::SyncEngine,
        cx: &mut Context<Self>,
    ) {
        self.sync_status = service::sync_crypto_status(&crypto);
        self.crypto = Some(crypto);
        self.engine = Some(engine);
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

    /// 当前分区。
    pub fn section(&self) -> SettingsSection {
        self.section
    }

    /// 切分区。
    fn select_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        if self.section != section {
            self.section = section;
            if matches!(section, SettingsSection::Sync | SettingsSection::Backup) {
                self.refresh_sync(cx);
                if section == SettingsSection::Backup {
                    self.load_backups(cx);
                }
            }
            cx.notify();
        }
    }

    /// 重新读取激活同步配置与加密状态。
    fn refresh_sync(&mut self, cx: &mut Context<Self>) {
        if let Some(crypto) = &self.crypto {
            self.sync_status = service::sync_crypto_status(crypto);
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move { service::sync_config_record(&pool).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match loaded {
                    Ok(record) => {
                        this.engine_choice = record
                            .as_ref()
                            .map(|record| record.protocol.clone())
                            .unwrap_or_else(|| "webdav".to_string());
                        this.record = record;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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
            path: pick(base_path, record.as_ref().map(|r| r.path.clone()))
                .trim_matches('/')
                .to_string(),
            device_id: pick(username, record.as_ref().map(|r| r.device_id.clone())),
            credential: password,
            encryption_key_id: String::new(),
            merge_strategy: "lww".to_string(),
            sync_mode: "two_way".to_string(),
            max_update_age_hours: 0,
            is_encrypted: 1,
            is_active: 1,
            is_auto_sync: record.as_ref().map(|r| r.is_auto_sync).unwrap_or(1),
            sync_interval: interval.clamp(0, 24 * 60),
            sync_on_change: record.as_ref().map(|r| r.sync_on_change).unwrap_or(0),
            concurrent_reqs: 8,
            timeout: record.as_ref().map(|r| r.timeout).unwrap_or(30),
            skip_tls_verify: record.as_ref().map(|r| r.skip_tls_verify).unwrap_or(0),
            session_token: String::new(),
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
        let engine = self.engine.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let password_for_engine = password.clone();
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

    /// 立即执行一次完整同步（需已解锁同步密码）。
    fn run_sync_now(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::run_sync(&engine, &record, &data_dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.sync_message = Some(match result {
                    Ok(message) => message,
                    Err(error) => error,
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 读取本地备份列表。
    fn load_backups(&mut self, cx: &mut Context<Self>) {
        let dir = self.data_dir.clone();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::backup_list(&dir).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(backups) => {
                        this.backups = backups;
                        this.backups_loaded = true;
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 立即导出全量备份到本地 backups/。
    fn export_backup(&mut self, cx: &mut Context<Self>) {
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
        self.sync_message = Some("备份中…".into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::backup_export(&pool, &dir, &crypto, false).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok((path, size)) => {
                        this.sync_message = Some(format!("备份完成：{}（{size} 字节）", path));
                        this.load_backups(cx);
                    }
                    Err(error) => this.sync_message = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 从指定备份文件全量恢复（会覆盖当前数据）。
    fn restore_backup(&mut self, path: PathBuf, cx: &mut Context<Self>) {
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
        self.confirm_restore = None;
        self.sync_message = Some("恢复中…".into());
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::backup_import(&pool, &crypto, &path, true).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok((success, errors)) => {
                        this.sync_message =
                            Some(format!("恢复完成：成功 {success} 张表，失败 {errors}"));
                        cx.emit(SettingsEvent::DataChanged);
                    }
                    Err(error) => this.sync_message = Some(error),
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
        if new.len() < 8 {
            self.sync_message = Some("新密码至少 8 位".into());
            cx.notify();
            return;
        }
        if new != confirm {
            self.sync_message = Some("两次输入的新密码不一致".into());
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
                this.sync_message = Some(match result {
                    Ok(()) => "主密码已修改，下次启动使用新密码".into(),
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
    fn persist(&mut self, cx: &mut Context<Self>) {
        self.error = settings::save(&self.settings)
            .err()
            .map(|err| format!("保存设置失败：{err}"));
        cx.notify();
    }

    /// 用系统文件管理器打开数据目录。
    fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        self.error = open_in_file_manager(&self.data_dir)
            .err()
            .map(|err| format!("打开数据目录失败：{err}"));
        cx.notify();
    }

    /// 内容区按分区分发渲染。
    fn render_section(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        match self.section {
            SettingsSection::Appearance => self.appearance_card(p, cx),
            SettingsSection::Data => self.data_card(p, cx),
            SettingsSection::Todo => self.todo_card(p, cx),
            SettingsSection::Calendar => placeholder_card(
                p,
                "日历",
                "任务日期的语义底座（节假日 / 农历 / 休班）由 orbit-core 提供，本壳尚未接入。",
                &[
                    "节假日自动检测与手动更新、按年份拉取均未接入本壳。",
                    "GPUI 壳的日历视图目前只做月历排布，不读取 core 的节假日数据。",
                ],
                "React 版入口：设置 → 日历",
            ),
            SettingsSection::Security => self.security_card(p, cx),
            SettingsSection::Sync => self.sync_card(p, cx),
            SettingsSection::Backup => self.backup_card(p, cx),
            SettingsSection::Shortcuts => placeholder_card(
                p,
                "快捷键",
                "快捷键目前硬编码在各视图里，尚未抽成可配置表。",
                &[
                    "Tauri/React 版有「全局 / 任务列表 / 任务详情」三组只读清单。",
                    "本壳暂不提供录制、冲突检测与恢复默认。",
                ],
                "React 版入口：设置 → 快捷键",
            ),
            SettingsSection::Templates => placeholder_card(
                p,
                "模板",
                "任务模板存于 orbit-core 的 todo_templates 表，本壳尚未接入。",
                &[
                    "模板列表、新建与编辑（优先级 / 截止偏移 / 子任务）均未接入。",
                    "核心数据结构已具备，接入时只需转发 core 命令。",
                ],
                "React 版入口：设置 → 任务模板",
            ),
            SettingsSection::Notifications => placeholder_card(
                p,
                "通知",
                "提醒到期与通知历史由 core 日志表和 Tauri 通知插件承载。",
                &[
                    "通知历史按类型筛选 / 清空、系统通知权限均未接入本壳。",
                    "桌面托盘的提醒通道复用 Tauri 版逻辑，不在本壳内。",
                ],
                "React 版入口：设置 → 通知历史",
            ),
            SettingsSection::Diagnostics => placeholder_card(
                p,
                "诊断",
                "诊断信息（表行数 / 库体积 / 墓碑 / 附件缓存 / 日志目录）尚未在本壳暴露。",
                &[
                    "本壳不提供诊断面板与日志文件列表，排障请用 Tauri 版。",
                    "「无遥测」是产品口径：应用不上报任何使用数据，诊断信息只留在本机。",
                ],
                "React 版入口：设置 → 诊断",
            ),
            SettingsSection::About => about_card(p),
        }
    }

    /// 外观分区：主题模式 / 字号 / 字重（真实读写）。
    fn appearance_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mode = match self.settings.theme_mode.as_str() {
            "dark" => "dark",
            "light" => "light",
            _ => "system",
        };
        let size = self.settings.font_size_level.min(4) as u8;
        let weight = weight_option(self.settings.font_weight_level);
        let settings_path = settings::settings_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "（无法定位设置文件）".to_string());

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
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose_theme_mode(value, window, cx)
                    }))
                },
                false,
            ))
            .child(segmented_row(
                p,
                "字号",
                "settings-font-size",
                &FONT_SIZES,
                size,
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_font_size(value, cx)
                    }))
                },
                false,
            ))
            .child(segmented_row(
                p,
                "字重",
                "settings-font-weight",
                &FONT_WEIGHTS,
                weight,
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_font_weight(value, cx)
                    }))
                },
                true,
            ))
            .child(card_footer(p, format!("设置文件：{settings_path}")))
            .into_any_element()
    }

    /// 数据分区：只读信息 + 打开数据目录。
    fn data_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let dir = self.data_dir.to_string_lossy().into_owned();
        let settings_file = settings::settings_path()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "（无法定位设置文件）".to_string());
        let stats = self.stats;
        let stats_value = format!(
            "{} 个任务 · {} 个项目 · {} 个标签",
            stats.tasks, stats.projects, stats.labels
        );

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
                                .text_size(px(FONT_XS))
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
                SharedString::from("30 天后自动清理（core 侧 TTL）"),
                false,
            ))
            .child(info_row(
                p,
                "设置文件",
                SharedString::from(settings_file),
                true,
            ))
            .child(card_footer(
                p,
                "统计由宿主调用 set_stats 注入；本页不直接访问数据库，也不发起 IPC。",
            ))
            .into_any_element()
    }

    /// 待办分区：视图 / 排序 / 隐藏已完成（真实读写）。
    fn todo_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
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

        widgets::card(p)
            .child(card_header(
                p,
                "待办",
                "默认视图、排序与「隐藏已完成」会立即保存，供待办视图下次打开时复用。",
            ))
            .child(segmented_row(
                p,
                "默认视图",
                "settings-view-mode",
                &VIEW_MODES,
                view,
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_view_mode(value, cx)
                    }))
                },
                false,
            ))
            .child(segmented_row(
                p,
                "排序方式",
                "settings-sort",
                &SORT_KEYS,
                sort,
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.choose_sort_key(value, cx)
                    }))
                },
                false,
            ))
            .child(segmented_row(
                p,
                "已完成",
                "settings-hide-done",
                &HIDE_DONE_MODES,
                hide,
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_hide_done(value == "hide", cx)
                    }))
                },
                true,
            ))
            .child(card_footer(
                p,
                "这些字段与 Tauri 版共用同一份设置语义；GPUI 主视图当前仍只渲染列表，其余视图的渲染接入后再消费视图模式。",
            ))
            .into_any_element()
    }

    /// 安全分区：主密码状态与修改（与 Tauri 壳共用 `master_auth.json`）。
    fn security_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let has = service::master_auth_has(&self.data_dir);
        let status = if has {
            "已设置主密码：启动时需解锁；忘记密码无法恢复数据。"
        } else {
            "当前为明文库（未设置主密码）：数据仍只保存在本机。"
        };
        let mut card = widgets::card(p).child(card_header(p, "安全", status));
        card = card.child(
            row_frame(p, true).child(label_cell(p, "主密码")).child(
                div()
                    .flex_1()
                    .text_size(px(FONT_SM))
                    .text_color(if has { p.ink } else { p.muted })
                    .child(if has { "已启用" } else { "未启用" }),
            ),
        );
        if has {
            card = card
                .child(self.input_row(p, "当前密码", &self.old_password, false))
                .child(self.input_row(p, "新密码", &self.new_password, false))
                .child(self.input_row(p, "确认新密码", &self.confirm_password, false))
                .child(
                    row_frame(p, true).child(label_cell(p, "修改")).child(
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
                );
        }
        card = card.child(card_footer(
            p,
            "主密码同时用于 SQLCipher 数据库解锁；修改后下次启动使用新密码，数据无需重加密。",
        ));
        if let Some(message) = &self.sync_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 同步分区：配置表单 + 同步密码 + 立即同步。
    fn sync_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let (has_password, unlocked) = self.sync_status;
        let status = if !has_password {
            "未设置同步密码：云端数据使用密码派生的 Data Key 加密。"
        } else if unlocked {
            "同步密码已解锁：可立即同步与导出备份。"
        } else {
            "已设置同步密码但未解锁：请先输入密码解锁。"
        };
        let current = self.engine_choice.as_str();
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
                            div()
                                .flex_1()
                                .min_w_0()
                                .h(px(32.))
                                .px(px(SPACE_SM))
                                .rounded(px(theme::RADIUS_SM))
                                .border_1()
                                .border_color(p.stroke)
                                .bg(p.control)
                                .child(
                                    div().flex().items_center().h_full().child(
                                        Input::new(&self.sync_password)
                                            .appearance(false)
                                            .bordered(false),
                                    ),
                                ),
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
                        ),
                ),
            )
            .child(segmented_row(
                p,
                "协议",
                "settings-sync-engine",
                &[("webdav", "WebDAV"), ("s3", "S3 / OSS")],
                if current == "s3" { "s3" } else { "webdav" },
                |value, _| {
                    Box::new(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.engine_choice = value.to_string();
                        cx.notify();
                    }))
                },
                false,
            ))
            .child(self.input_row(p, "服务器", &self.endpoint_input, false))
            .child(self.input_row(p, "存储桶", &self.bucket_input, false))
            .child(self.input_row(p, "区域", &self.region_input, false))
            .child(self.input_row(p, "用户名", &self.username_input, false))
            .child(self.input_row(p, "密码", &self.password_input, false))
            .child(self.input_row(p, "根路径", &self.base_path_input, false))
            .child(self.input_row(p, "间隔(分钟)", &self.interval_input, false))
            .child(
                row_frame(p, true).child(label_cell(p, "操作")).child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_end()
                        .gap(px(SPACE_MD))
                        .child(
                            widgets::button(p, "sync-save", "保存配置", ButtonKind::Secondary)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.save_sync(cx)
                                })),
                        )
                        .child(
                            widgets::button(p, "sync-run", "立即同步", ButtonKind::Primary)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.run_sync_now(cx)
                                })),
                        ),
                ),
            )
            .child(card_footer(p, record_hint));
        if let Some(message) = &self.sync_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 备份分区：本地全量备份列表 + 导出/恢复。
    fn backup_card(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut card = widgets::card(p).child(card_header(
            p,
            "备份",
            "全量备份包含业务数据与附件清单；恢复会覆盖当前数据，请谨慎操作。",
        ));
        card = card.child(row_frame(p, false).child(label_cell(p, "立即备份")).child(
            div().flex_1().flex().justify_end().child(
                widgets::button(p, "backup-export", "导出全量备份", ButtonKind::Primary).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.export_backup(cx)),
                ),
            ),
        ));
        if self.backups.is_empty() {
            card = card.child(
                row_frame(p, true).child(label_cell(p, "备份文件")).child(
                    div()
                        .flex_1()
                        .text_size(px(FONT_SM))
                        .text_color(p.muted)
                        .child(if self.backups_loaded {
                            "还没有本地备份"
                        } else {
                            "加载中…"
                        }),
                ),
            );
        } else {
            let count = self.backups.len();
            for (index, entry) in self.backups.clone().into_iter().enumerate() {
                let last = index + 1 == count;
                let size = format_bytes(entry.file_size);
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
                        .child(
                            div()
                                .w(px(LABEL_WIDTH))
                                .flex_shrink_0()
                                .truncate()
                                .text_size(px(FONT_SM))
                                .text_color(p.ink)
                                .child(entry.filename.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(FONT_XS))
                                .text_color(p.muted)
                                .child(format!("{size} · {modified}")),
                        )
                        .child(
                            widgets::button(p, "backup-restore", "恢复", ButtonKind::Ghost)
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.confirm_restore = Some(path.clone());
                                    cx.notify();
                                })),
                        ),
                );
            }
        }
        if let Some(path) = self.confirm_restore.clone() {
            let file = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            card = card.child(
                row_frame(p, true)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(FONT_SM))
                            .text_color(p.danger)
                            .child(format!("确认用「{file}」覆盖当前数据？此操作不可撤销。")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(SPACE_MD))
                            .child(
                                widgets::button(p, "backup-cancel", "取消", ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.confirm_restore = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    "backup-confirm",
                                    "确认恢复",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        if let Some(path) = this.confirm_restore.clone() {
                                            this.restore_backup(path, cx)
                                        }
                                    },
                                )),
                            ),
                    ),
            );
        }
        if let Some(message) = &self.sync_message {
            card = card.child(message_line(p, message));
        }
        card.into_any_element()
    }

    /// 一行文本输入（设置行高 44，输入框 32 居中）。
    fn input_row(
        &self,
        p: &Palette,
        label: &'static str,
        input: &Entity<InputState>,
        last: bool,
    ) -> AnyElement {
        row_frame(p, last)
            .child(label_cell(p, label))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .px(px(SPACE_SM))
                    .rounded(px(theme::RADIUS_SM))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.control)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h_full()
                            .child(Input::new(input).appearance(false).bordered(false)),
                    ),
            )
            .into_any_element()
    }
}

impl EventEmitter<SettingsEvent> for SettingsPage {}

impl Render for SettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::current(cx);
        let section_content = self.render_section(&palette, cx);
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
                    .text_size(px(SECTION_TITLE_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.ink)
                    .child("设置"),
            )
            .children(SettingsSection::ALL.iter().map(|section| {
                let section = *section;
                let active = section == current;
                nav_item(
                    &palette,
                    section,
                    active,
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
                    .text_size(px(FONT_TINY))
                    .text_color(palette.faint)
                    .child("改动自动保存 · 本地优先"),
            );

        let content = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .id("settings-scroll")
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
            );

        div()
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
fn nav_item(
    p: &Palette,
    section: SettingsSection,
    active: bool,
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
        .text_size(px(FONT_SM));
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
        .id(section.id())
        .hover(|style| style.bg(hover_bg))
        .on_click(on_click)
}

/// 分区卡标题块：18 semibold 标题 + 12 muted 描述。
fn card_header(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .text_size(px(SECTION_TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(title),
        )
        .child(
            div()
                .text_size(px(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
}

/// 分区卡标题块（带「未接入」状态胶囊）。
fn card_header_with_badge(p: &Palette, title: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(SPACE_XL))
        .pt(px(SPACE_XL))
        .pb(px(SPACE_LG))
        .gap(px(SPACE_XS))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(px(SECTION_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(widgets::pill("未接入", p.warn.opacity(0.16), p.warn)),
        )
        .child(
            div()
                .text_size(px(FONT_XS))
                .text_color(p.muted)
                .child(description),
        )
}

/// 卡脚注：分隔线 + 11px faint 说明。
fn card_footer(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .border_t_1()
        .border_color(p.stroke)
        .px(px(SPACE_XL))
        .py(px(SPACE_LG))
        .text_size(px(FONT_TINY))
        .text_color(p.faint)
        .child(text.into())
}

/// 44px 行容器（最后一行不画分隔线）。
fn row_frame(p: &Palette, last: bool) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XL))
        .h(px(ROW_HEIGHT))
        .px(px(SPACE_XL));
    if !last {
        row = row.border_b_1().border_color(p.stroke);
    }
    row
}

/// 行标题列（固定 132px）。
fn label_cell(p: &Palette, title: &'static str) -> Div {
    div()
        .w(px(LABEL_WIDTH))
        .flex_shrink_0()
        .text_size(px(FONT_SM))
        .text_color(p.ink)
        .child(title)
}

/// 只读信息行：左标题 + 右值（值过长省略）。
fn info_row(p: &Palette, title: &'static str, value: SharedString, last: bool) -> Div {
    row_frame(p, last).child(label_cell(p, title)).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .justify_end()
            .text_size(px(FONT_XS))
            .text_color(p.muted)
            .truncate()
            .child(value),
    )
}

/// 分段选择行：左标题 + 右分段控件。
fn segmented_row<T: Copy + PartialEq + 'static>(
    p: &Palette,
    title: &'static str,
    group_id: &'static str,
    options: &[(T, &'static str)],
    current: T,
    on_select: impl Fn(T, usize) -> ClickFn,
    last: bool,
) -> Div {
    row_frame(p, last).child(label_cell(p, title)).child(
        div()
            .flex_1()
            .flex()
            .justify_end()
            .child(segmented(p, group_id, options, current, on_select)),
    )
}

/// 分段选择器：accent 实底表示当前档，其余档 hover 变灰。
fn segmented<T: Copy + PartialEq + 'static>(
    p: &Palette,
    group_id: &'static str,
    options: &[(T, &'static str)],
    current: T,
    on_select: impl Fn(T, usize) -> ClickFn,
) -> Div {
    let mut group = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XXS))
        .p(px(SPACE_XXS))
        .rounded(px(RADIUS_MENU))
        .border_1()
        .border_color(p.control_edge)
        .bg(p.background);
    for (index, (value, label)) in options.iter().enumerate() {
        let active = *value == current;
        let mut segment = div()
            .flex()
            .items_center()
            .justify_center()
            .h(px(SEGMENT_HEIGHT))
            .px(px(SPACE_LG))
            .rounded(px(RADIUS))
            .text_size(px(FONT_XS))
            .child(*label);
        if active {
            segment = segment
                .bg(p.accent)
                .text_color(p.on_accent)
                .font_weight(FontWeight::MEDIUM);
        } else {
            segment = segment.text_color(p.muted);
        }
        let element_id = ElementId::Name(SharedString::from(format!("{group_id}-{index}")));
        let segment = segment.id(element_id);
        let segment = if active {
            segment
        } else {
            segment.hover(|style| style.bg(p.hover))
        };
        group = group.child(segment.on_click(on_select(*value, index)));
    }
    group
}

/// 设置卡底部的操作结果/错误提示行。
fn message_line(p: &Palette, message: &str) -> Div {
    div()
        .px(px(SPACE_LG))
        .pb(px(SPACE_MD))
        .text_size(px(FONT_XS))
        .text_color(p.muted)
        .child(message.to_string())
}

/// 字节数 → 人类可读（备份列表用）。
fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.;
    const MB: f64 = KB * 1024.;
    let value = bytes as f64;
    if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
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
                .text_size(px(FONT_XS))
                .text_color(p.muted)
                .child(text),
        )
}

/// 关于分区：版本 / 渲染引擎 / 数据与隐私 / 更新日志（固定文案）。
fn about_card(p: &Palette) -> AnyElement {
    widgets::card(p)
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
            SharedString::from("GPUI 0.11 · gpui-pre 0.3.14 · GPUI Kit 0.11"),
            false,
        ))
        .child(info_row(
            p,
            "数据",
            SharedString::from("全部本地存储 · 无账号 · 无遥测"),
            false,
        ))
        .child(info_row(
            p,
            "更新日志",
            SharedString::from("由 Tauri 版提供（GPUI 壳未接入）"),
            true,
        ))
        .child(card_footer(
            p,
            "构建信息取自 Cargo.toml；应用不上报任何遥测数据，也不访问网络。",
        ))
        .into_any_element()
}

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
                .text_size(px(FONT_XS))
                .text_color(p.danger)
                .child(message.to_string()),
        )
        .into_any_element()
}

/// 把 settings.font_weight_level 映射到三档控件值（0 细 / 1 标准 / 4 粗）。
fn weight_option(level: u32) -> u8 {
    match level {
        0 => 0,
        4 => 4,
        _ => 1,
    }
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
