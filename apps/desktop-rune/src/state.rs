//! UI 状态：主题档、当前页面、侧栏/视图模式、首屏快照与列表行缓存。
//!
//! 业务数据经 `service` 异步装载，`poll` 消费 `Msg` 后重建行表；页面只读状态，
//! 写路径统一走 `State` 上的命令式方法（与 GPUI `OrbitApp` 同名动作对齐）。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU64, Ordering};

use chrono::{Datelike, Local, TimeZone, Timelike};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use rune::{TextEdit, Waker};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

use crate::logic::{self, ListQuery, ListRow, TaskRef};
use crate::service::{self, BootOutcome, Msg, Snapshot};
use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub fn cycle(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }

    pub fn resolve(self, system_dark: bool) -> bool {
        match self {
            ThemeMode::System => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        }
    }

    pub fn from_pref(raw: Option<&str>) -> Self {
        match raw {
            Some("light") => ThemeMode::Light,
            Some("dark") => ThemeMode::Dark,
            _ => ThemeMode::System,
        }
    }

    pub fn pref(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }
}

/// 应用内「减少动效」三态偏好（跟随系统 / 始终开启 / 始终关闭；R58）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReduceMotionPref {
    #[default]
    System,
    On,
    Off,
}

pub const REDUCE_MOTION_LABELS: [&str; 3] = ["跟随系统", "开启", "关闭"];

impl ReduceMotionPref {
    pub const ALL: [ReduceMotionPref; 3] = [
        ReduceMotionPref::System,
        ReduceMotionPref::On,
        ReduceMotionPref::Off,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::On => "on",
            Self::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        REDUCE_MOTION_LABELS[self.index()]
    }

    pub fn index(self) -> usize {
        match self {
            Self::System => 0,
            Self::On => 1,
            Self::Off => 2,
        }
    }

    pub fn from_key(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("on") => Self::On,
            Some("off") => Self::Off,
            _ => Self::System,
        }
    }

    pub fn resolve(self, system_reduced: bool) -> bool {
        match self {
            Self::System => system_reduced,
            Self::On => true,
            Self::Off => false,
        }
    }
}

/// 内容视图档（列表/看板/日历/表格/矩阵）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    List,
    Board,
    Calendar,
    Table,
    Matrix,
}

impl ViewMode {
    pub const ALL: [ViewMode; 5] = [
        ViewMode::List,
        ViewMode::Board,
        ViewMode::Calendar,
        ViewMode::Table,
        ViewMode::Matrix,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ViewMode::List => "list",
            ViewMode::Board => "board",
            ViewMode::Calendar => "calendar",
            ViewMode::Table => "table",
            ViewMode::Matrix => "matrix",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::List => "列表",
            ViewMode::Board => "看板",
            ViewMode::Calendar => "日历",
            ViewMode::Table => "表格",
            ViewMode::Matrix => "矩阵",
        }
    }
}

/// 看板分组维度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardGroup {
    Project,
    Label,
    Priority,
    Due,
    Status,
}

impl BoardGroup {
    pub fn label(self) -> &'static str {
        match self {
            BoardGroup::Project => "按项目",
            BoardGroup::Label => "按标签",
            BoardGroup::Priority => "按优先级",
            BoardGroup::Due => "按截止",
            BoardGroup::Status => "按状态",
        }
    }

    pub fn next(self) -> Self {
        match self {
            BoardGroup::Project => BoardGroup::Label,
            BoardGroup::Label => BoardGroup::Priority,
            BoardGroup::Priority => BoardGroup::Due,
            BoardGroup::Due => BoardGroup::Status,
            BoardGroup::Status => BoardGroup::Project,
        }
    }
}

/// 全局排序档（别名到 logic::SortKey：手动/截止/开始/优先级/标题/创建）。
pub type TableSort = crate::logic::SortKey;

/// 视图选项浮层键盘槽位数：布局 5 + 密度 3 + 隐藏已完成 1 + 显示详情 1。
pub const VIEW_OPTIONS_FOCUS_COUNT: usize = 10;

/// 表格五列默认宽（GPUI `Column::default_width`：项目 96 / 标签 104 / 开始 96 / 截止 96 / 时长 58）。
pub const TABLE_DEFAULT_WIDTHS: [f32; 5] = [120.0, 140.0, 120.0, 120.0, 52.0];
/// 表格五列最小宽（GPUI `Column::min_width`：项目/时长 48，其余 60）。
pub const TABLE_COL_MIN_WIDTHS: [f32; 5] = [48.0, 60.0, 60.0, 60.0, 48.0];
/// 表格列宽上限（GPUI `Column::max_width` 400）。
pub const TABLE_COL_MAX_WIDTH: f32 = 400.0;

/// 日历视图档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarMode {
    Month,
    Week,
    Timeline,
    Agenda,
    Year,
}

impl CalendarMode {
    pub const ALL: [CalendarMode; 5] = [
        CalendarMode::Month,
        CalendarMode::Week,
        CalendarMode::Timeline,
        CalendarMode::Agenda,
        CalendarMode::Year,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CalendarMode::Month => "月",
            CalendarMode::Week => "周",
            CalendarMode::Timeline => "时间轴",
            CalendarMode::Agenda => "议程",
            CalendarMode::Year => "年",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Todo,
    Stats,
    Trash,
    Settings,
    About,
}

/// 侧栏快捷视图（与 GPUI `QuickView` 同序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickView {
    MyDay,
    All,
    Undone,
    Done,
    Today,
    Planned,
    Week,
    Favorite,
}

impl QuickView {
    pub const ALL: [QuickView; 8] = [
        QuickView::MyDay,
        QuickView::All,
        QuickView::Undone,
        QuickView::Done,
        QuickView::Today,
        QuickView::Planned,
        QuickView::Week,
        QuickView::Favorite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            QuickView::MyDay => "我的一天",
            QuickView::All => "全部任务",
            QuickView::Undone => "未完成",
            QuickView::Done => "已完成",
            QuickView::Today => "今天",
            QuickView::Planned => "计划内",
            QuickView::Week => "近7天",
            QuickView::Favorite => "收藏",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            QuickView::MyDay => "my_day",
            QuickView::All => "all",
            QuickView::Undone => "undone",
            QuickView::Done => "done",
            QuickView::Today => "today",
            QuickView::Planned => "planned",
            QuickView::Week => "week",
            QuickView::Favorite => "favorite",
        }
    }

    /// 快捷视图八色索引（GPUI `QuickView::color` 同序）。
    pub fn color_index(self) -> usize {
        match self {
            QuickView::MyDay => 0,
            QuickView::All => 1,
            QuickView::Undone => 2,
            QuickView::Done => 3,
            QuickView::Today => 4,
            QuickView::Planned => 5,
            QuickView::Week => 6,
            QuickView::Favorite => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Boot {
    Checking,
    Unlock,
    Ready,
    Failed(String),
}

/// 标签管理弹层（列表 / 新建 / 改名 / 改色 / 删除）。
pub struct LabelEditor {
    pub open: bool,
    pub edit_id: Option<i64>,
    pub name: TextEdit,
    pub color: String,
    pub confirm_delete: Option<i64>,
    pub message: Option<String>,
}

impl Default for LabelEditor {
    fn default() -> Self {
        Self {
            open: false,
            edit_id: None,
            name: TextEdit::new(""),
            color: "#3B82F6".to_string(),
            confirm_delete: None,
            message: None,
        }
    }
}

/// 右键「设置提醒」独立弹层（列表/看板/日历等非详情场景；Tauri 同名 Dialog 同口径）。
pub struct QuickReminder {
    pub task_id: i64,
    pub title: String,
    pub input: TextEdit,
    pub error: Option<String>,
}

/// 右键「添加评论」独立弹层（失败保留草稿，不制造已保存假象）。
pub struct QuickComment {
    pub task_id: i64,
    pub title: String,
    pub input: TextEdit,
}

/// 保存筛选器编辑弹层（14 键条件 + 管理列表）。
pub struct FilterEditor {
    pub open: bool,
    pub edit_id: Option<i64>,
    pub name: TextEdit,
    /// 0 不限 / 1 待处理 / 2 进行中 / 3 已完成
    pub status: u8,
    /// -1 = 不限；0..=5 = 优先级下限
    pub priority: i32,
    /// 0 不限 / 1 7 天内 / 2 30 天内 / 3 仅逾期
    pub due_range: u8,
    pub favorite: bool,
    pub projects: HashSet<i64>,
    pub labels: HashSet<i64>,
    pub due_from: TextEdit,
    pub due_until: TextEdit,
    pub created_from: TextEdit,
    pub done_from: TextEdit,
    /// 行内二次确认删除的筛选器 id。
    pub confirm_delete: Option<i64>,
    /// 0 不限 / 1 有 / 2 无
    pub has_reminder: u8,
    pub has_attachment: u8,
    pub has_open_subtask: u8,
    pub message: Option<String>,
    /// 原条件 JSON 损坏：只读提示并禁止保存（避免空条件覆盖原设置）。
    pub broken: bool,
}

impl Default for FilterEditor {
    fn default() -> Self {
        Self {
            open: false,
            edit_id: None,
            name: TextEdit::new(""),
            status: 0,
            priority: -1,
            due_range: 0,
            favorite: false,
            projects: HashSet::new(),
            labels: HashSet::new(),
            due_from: TextEdit::new(""),
            due_until: TextEdit::new(""),
            created_from: TextEdit::new(""),
            done_from: TextEdit::new(""),
            confirm_delete: None,
            has_reminder: 0,
            has_attachment: 0,
            has_open_subtask: 0,
            message: None,
            broken: false,
        }
    }
}

/// 备份恢复来源（本地文件 / 云端对象）。
#[derive(Clone, Debug)]
pub enum RestoreSource {
    Local(PathBuf),
    Cloud(String),
}

/// 待确认的恢复（预览已解密诊断，确认前不写库）。
#[derive(Clone, Debug)]
pub struct PendingRestore {
    pub label: String,
    pub source: RestoreSource,
    pub preview: orbit_core::api::full_sync_backup_api::BackupPreview,
}

/// CSV / ICS 导入弹层：文件已读入内存（界面上限由 core `check_import_bytes` 把关），
/// 预设切换即重算预览；确认后启动 core 后台任务并轮询 processed/total。
pub struct CsvImportState {
    pub open: bool,
    pub file_name: String,
    pub content: String,
    /// orbit / todoist / ticktick / ics（与 core 预设键一致）。
    pub preset: String,
    pub preview: Option<orbit_core::api::csv_import_api::CsvImportPreview>,
    /// 导入完成后的统计（成功/跳过/失败/逐行说明）；弹层保留展示直到用户关闭。
    pub result: Option<orbit_core::api::csv_import_api::CsvImportStats>,
    pub busy: bool,
    pub error: Option<String>,
    /// 后台导入任务（processed / total 仅用于进度展示）。
    pub job_id: Option<String>,
    pub processed: usize,
    pub total: Option<usize>,
    /// 已请求取消（等 core 在检查点收尾）。
    pub cancelling: bool,
}

impl Default for CsvImportState {
    fn default() -> Self {
        Self {
            open: false,
            file_name: String::new(),
            content: String::new(),
            preset: "orbit".to_string(),
            preview: None,
            result: None,
            busy: false,
            error: None,
            job_id: None,
            processed: 0,
            total: None,
            cancelling: false,
        }
    }
}

/// 周回顾向导（逾期 → 无日期 → 停滞三步）。
#[derive(Default)]
pub struct WeeklyReviewState {
    pub open: bool,
    /// 0 逾期 / 1 无日期 / 2 停滞。
    pub step: u8,
    pub buckets: logic::WeeklyReviewBuckets,
    pub handled: HashSet<i64>,
    pub message: Option<String>,
    /// 从项目回顾中心发起时的项目（id + 标题）：清单只取该项目，走完标记已回顾。
    pub project: Option<(i64, String)>,
}

/// 「规划今天」预览：core 排程结果 + 勾选应用 + 排程偏好编辑。
#[derive(Default)]
pub struct PlanDayState {
    pub open: bool,
    pub loading: bool,
    pub plan: Option<orbit_core::api::day_planner_api::DayPlan>,
    /// 勾选要应用的槽位（task_id）。
    pub selected: HashSet<i64>,
    pub message: Option<String>,
    /// 排程偏好（工作时段/午休/粒度/默认时长/含逾期）；保存后重排。
    pub prefs: Option<orbit_core::api::day_planner_api::DayPlanPrefs>,
    pub work_start: TextEdit,
    pub work_end: TextEdit,
    pub lunch_start: TextEdit,
    pub lunch_end: TextEdit,
    /// 粒度档（15/30/60 分钟）与默认时长档（15/30/45/60 分钟）。
    pub granularity: u8,
    pub default_minutes: u8,
    pub include_overdue: bool,
}

/// 字段级撤销一条（Ctrl+Z）：记录任务字段的旧值，撤销时原样写回。
pub enum FieldUndo {
    Due {
        task_id: i64,
        previous: Option<i64>,
    },
    Start {
        task_id: i64,
        previous: Option<i64>,
    },
    Priority {
        task_id: i64,
        previous: i32,
    },
    Done {
        task_id: i64,
        previous_done: bool,
        previous_done_at: Option<i64>,
        /// 重复任务完成时推进生成的下一期实例 id：撤销时一并软删
        /// （完成消息返回后回填，Tauri `batch-actions` 同口径）。
        next_instance: Option<i64>,
    },
    Favorite {
        task_id: i64,
        previous: bool,
    },
    MyDay {
        task_id: i64,
        previous: Option<i64>,
    },
    /// 项目归属（详情/右键改项目，Tauri 撤销白名单含 project_id）。
    Project {
        task_id: i64,
        previous: Option<i64>,
    },
    /// 标题/描述（详情保存；Tauri 撤销白名单含 title/description）。
    Text {
        task_id: i64,
        previous_title: String,
        previous_description: Option<String>,
    },
    /// 批量动作（完成/改期/优先级/项目/标签/删除）：Ctrl+Z 一次撤销整批。
    Batch(BatchUndo),
}

/// 批量动作撤销载荷（旧值列表；写回走与批量动作同源的单任务命令）。
pub enum BatchUndo {
    Complete(Vec<BatchCompletion>),
    Favorite(Vec<(i64, bool)>),
    Due(Vec<(i64, Option<i64>)>),
    Priority(Vec<(i64, i32)>),
    Status(Vec<BatchStatusItem>),
    MyDay(Vec<(i64, Option<i64>)>),
    /// 规划今天：旧 (task_id, start_date, my_day_date)，撤销写回两个字段。
    PlanDay(Vec<(i64, Option<i64>, Option<i64>)>),
    /// 项目归属 + 位置（批量移动项目按 Tauri 追加到目标项目尾序，撤销需一并还原）。
    Project(Vec<(i64, Option<i64>, f64)>),
    /// 标签差异（added = 本批新增，removed = 本批移除；撤销反向操作）。
    Labels {
        added: Vec<(i64, i64)>,
        removed: Vec<(i64, i64)>,
    },
    Delete(Vec<i64>),
}

/// 批量状态流转撤销项（`移入进行中/移回待办` 前快照）。
pub struct BatchStatusItem {
    pub task_id: i64,
    pub previous_status: String,
    pub previous_done: bool,
    pub previous_done_at: Option<i64>,
}

/// 批量完成一条：旧完成态 + 重复任务推进生成的下一期 id（异步回填）。
pub struct BatchCompletion {
    pub task_id: i64,
    pub previous_done: bool,
    pub previous_done_at: Option<i64>,
    pub next_instance: Option<i64>,
}

/// 分诊字段动作的撤销记录（删除不进此栈，走 5 秒撤销提示通道）。
pub struct TriageUndo {
    pub task_id: i64,
    /// 动作发生时该卡在队列里的位置（撤销后原样插回）。
    pub position: usize,
    /// 该动作是否已把卡片移出队列（归属动作 = true，字段修正 = false）。
    pub removed: bool,
    pub kind: TriageUndoKind,
}

pub enum TriageUndoKind {
    Due(Option<i64>),
    Project(Option<i64>),
    Priority(i32),
}

/// 分诊：未分组任务逐条处置（指派项目 / 今天·明天 / 清日期 / 优先级 / 跳过 / 删除）。
#[derive(Default)]
pub struct TriageState {
    pub open: bool,
    /// 待处置任务 id（队首为当前展示项）。
    pub queue: Vec<i64>,
    pub handled: usize,
    pub skipped: usize,
    pub picking_project: bool,
    pub message: Option<String>,
    /// 字段/归属动作撤销栈（LIFO；跳过与删除不入栈）。
    pub undo: Vec<TriageUndo>,
}

/// 模板结构化编辑器（设置「模板」分区内联展开）。
pub struct TemplateEditor {
    pub open: bool,
    pub edit_id: Option<i64>,
    pub name: TextEdit,
    pub title: TextEdit,
    pub notes: TextEdit,
    pub priority: i32,
    pub due_offset: TextEdit,
    pub subtasks: TextEdit,
    pub confirm_delete: Option<i64>,
    pub message: Option<String>,
}

impl Default for TemplateEditor {
    fn default() -> Self {
        Self {
            open: false,
            edit_id: None,
            name: TextEdit::new(""),
            title: TextEdit::new(""),
            notes: TextEdit::new(""),
            priority: 0,
            due_offset: TextEdit::new(""),
            subtasks: TextEdit::new(""),
            confirm_delete: None,
            message: None,
        }
    }
}

/// 自动备份进行中标记（进程级，防重入；调度每 60s 一次）。
static AUTO_BACKUP_RUNNING: AtomicBool = AtomicBool::new(false);
/// 后台自动同步：失败退避（60s → 120s → … → 15min）与连续失败计数。
static AUTO_SYNC_RUNNING: AtomicBool = AtomicBool::new(false);
static NEXT_SYNC_ATTEMPT_MS: AtomicI64 = AtomicI64::new(0);
static SYNC_FAILURES: AtomicU8 = AtomicU8::new(0);

/// 轻提示类型（图标与颜色）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// 轻提示动作（R8-3）：提醒条可为「查看任务 / 推迟」提供就地处置。
#[derive(Clone, Debug)]
pub enum ToastAction {
    /// 打开任务详情。
    OpenTask(i64),
    /// 撤销刚发起的彻底删除（5s 撤销窗口内有效）。
    UndoPurge,
    /// 撤销刚发起的项目删除（5s 撤销窗口内有效）。
    UndoProjectDelete,
    /// 推迟提醒：删旧建新（沿用持续提醒属性），`minutes` 为推迟分钟数。
    SnoozeReminder {
        reminder: orbit_core::api::todo_api::DueReminderRow,
        minutes: i64,
    },
}

/// 快速添加合并结果（`qa_effective`）：NLP 显式 token 优先，chip 取消项已剔除。
/// 快速添加解析候选（项目/标签 id+标题）。
type QaCandidates = (Vec<(i64, String)>, Vec<(i64, String)>);

/// 快速添加 chip 的重复取消键（改规则后键变，chip 自动重现）。
fn repeat_dismiss_key(mode: i32, after: i64, weekdays: i32) -> String {
    format!("repeat:{mode}/{after}/{weekdays}")
}

struct QaEffective {
    due: Option<i64>,
    priority: i32,
    project_id: Option<i64>,
    project_name: Option<String>,
    labels: Vec<String>,
    reminder: Option<i64>,
    duration: Option<i64>,
    repeat: Option<crate::quick_input::ParsedRepeat>,
    /// 视图默认标记（我的一天/收藏）：无字段可显示，提交时静默附加。
    my_day: Option<i64>,
    favorite: bool,
}

/// 日期选择弹层写回目标（详情截止/开始、新建截止、快速添加、筛选器日期字段）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateTarget {
    DetailDue,
    DetailStart,
    CreateDue,
    CreateStart,
    /// 新建抽屉「提醒」自定义时刻。
    CreateReminder,
    QuickAdd,
    /// 快速添加工具条「提醒」自定义时刻。
    QaReminder,
    /// 右键「设置提醒」弹层的时间输入（回填 `quick_reminder.input`）。
    QuickReminder,
    /// 保存筛选器「截止起」（仅日期，`YYYY-MM-DD`）。
    FilterDueFrom,
    /// 保存筛选器「截止止（不含）」（仅日期）。
    FilterDueUntil,
    /// 保存筛选器「创建起」（仅日期）。
    FilterCreatedFrom,
    /// 保存筛选器「完成起」（仅日期）。
    FilterDoneFrom,
}

impl DateTarget {
    /// 仅日期目标（保存筛选器日期字段）：弹层隐藏时分步进，确认写回 `YYYY-MM-DD`。
    pub fn is_date_only(self) -> bool {
        matches!(
            self,
            Self::FilterDueFrom
                | Self::FilterDueUntil
                | Self::FilterCreatedFrom
                | Self::FilterDoneFrom
        )
    }
}

/// 日期选择器运行态（月历 6×7 + 时/分；GPUI `views/date_picker.rs` 同口径）。
#[derive(Clone, Debug)]
pub struct DatePickerState {
    pub open: bool,
    pub target: DateTarget,
    /// 当前显示月（本地月首零点毫秒）。
    pub month: i64,
    /// 选中日（本地零点毫秒）。
    pub day: i64,
    pub hour: u32,
    pub minute: u32,
    /// 可键入的时/分（两位文本；步进与键入共用同一权威档位）。
    pub hour_text: TextEdit,
    pub minute_text: TextEdit,
}

impl Default for DatePickerState {
    fn default() -> Self {
        let now = logic::now_ms();
        let day = logic::day_start(now);
        Self {
            open: false,
            target: DateTarget::DetailDue,
            month: logic::month_start_ms(day),
            day,
            hour: 18,
            minute: 0,
            hour_text: TextEdit::new("18"),
            minute_text: TextEdit::new("00"),
        }
    }
}

/// 彻底删除的 5s 撤销窗口（ADR 0005 延迟提交边界：窗口结束才物理 DELETE）。
#[derive(Clone, Debug)]
pub struct PendingPurge {
    pub ids: Vec<i64>,
    /// 撤销/重排代次：定时器只发代次，apply 校验后才提交。
    pub generation: u64,
}

/// 彻底删除撤销窗口（与 Tauri `trash-page.tsx` 的 5s 同口径）。
const PURGE_UNDO_SECONDS: f64 = 5.0;
/// 项目删除撤销窗口（与 Tauri `undoableDelete` 的 5s 同口径）。
const PROJECT_DELETE_UNDO_SECONDS: f64 = 5.1;
/// 普通轻提示默认停留（Argus `notify_toast` 5s；悬停暂停/离开延长由样机层处理）。
pub const TOAST_SECONDS: f64 = 5.0;

/// 轻提示条目（Argus 右下角 380 宽、最多 4 条、悬停暂停）。
#[derive(Clone, Debug)]
pub struct ToastEntry {
    pub id: u64,
    /// 可选标题（提醒条 = 任务标题；普通提示为空）。
    pub title: Option<String>,
    pub message: String,
    pub task_id: Option<i64>,
    pub kind: ToastKind,
    /// 动作按钮（文案, 动作）；提醒条 = 查看任务 + 三档推迟。
    pub actions: Vec<(String, ToastAction)>,
    pub until: f64,
    pub hovered: bool,
}

/// 时间轴块拖拽运行态：起点像素 + 原始时段 + 预览落点（15 分钟吸附）。
#[derive(Clone, Debug)]
pub struct TimelineDrag {
    pub task_id: i64,
    pub origin_x: f32,
    pub origin_y: f32,
    pub origin_start: i64,
    pub origin_duration: i64,
    pub preview_start: i64,
    pub preview_duration: i64,
    /// true = 拖块底边改时长；false = 拖块体改时段。
    pub resize: bool,
}

/// 议程拍平条目：日头或任务行（虚拟行索引域）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgendaEntry {
    Day(i64),
    Task(usize),
}

/// 日历月/周右栏聚合缓存：`(版本, from_ms, to_ms, 条目, 每个日头条数, 任务总数)`。
pub type CalendarRangeCache = (u64, i64, i64, Vec<AgendaEntry>, Vec<usize>, usize);

/// 不可逆操作的 5 秒冷静期确认（Tauri DangerousConfirmDialog 同口径）。
#[derive(Clone, Debug)]
pub struct DangerConfirm {
    /// 执行动作：`restore` / `rekey` / `upgrade` / `orphans` / `orphans-all` /
    /// `unused-attachments` / `trash-purge-all` / `trash-purge-expired`。
    pub kind: &'static str,
    pub title: String,
    pub message: String,
    pub confirm_label: &'static str,
    /// 强制冷静期秒数（默认 5s；回收站批量物理删除对齐 Tauri 3s 时停）。
    pub hold_seconds: f64,
    /// 弹层打开时刻（秒）；确认钮在 `hold_seconds` 倒计时走完前禁用。
    pub since: f64,
}

/// 普通二次确认（不断库的轻量动作：断开同步 / 明文导出风险告知），无 5s 冷静期。
#[derive(Clone, Debug)]
pub struct SimpleConfirm {
    /// 执行动作：`disconnect` / `plaintext-export` / `batch-delete` /
    /// `attachment-remove` / `subtask-delete`。
    pub kind: &'static str,
    pub title: &'static str,
    pub message: String,
    pub confirm_label: &'static str,
    /// 明文导出是否为 CSV（`plaintext-export` 动作使用）。
    pub aux: bool,
    /// 目标行 id（附件关联 / 子任务删除使用）。
    pub target: Option<i64>,
}

/// 时间轴缓存条目：(起始毫秒, 时长分钟, task_refs 下标)。
type TimelineCacheEntry = (i64, i64, usize);
/// 时间轴按本地日分桶缓存。
type TimelineDayBuckets = std::collections::HashMap<i64, Vec<TimelineCacheEntry>>;
/// 时间轴缓存：(rows_gen, anchor_ms, range_end, flat blocks, per-day buckets)。
type TimelineCache = (u64, i64, i64, Vec<TimelineCacheEntry>, TimelineDayBuckets);
/// 设置搜索命中缓存：(查询串, 动态目录代次, 命中列表 Rc)。
type SettingsSearchCache = Option<(
    String,
    u64,
    std::rc::Rc<Vec<crate::ui::settings::SettingHit>>,
)>;

/// 统计热力图缓存：(代际, 是否来自 stats 聚合, 起, 止, 日索引 → 完成数)。
type StatsHeatCache = (
    u64,
    bool,
    i64,
    i64,
    std::rc::Rc<std::collections::HashMap<i64, i64>>,
);

/// 统计项目分布兜底缓存：(行表代际, 项目 id → (总数, 已完成))。
type StatsProjectCache = (u64, std::rc::Rc<std::collections::HashMap<i64, (i64, i64)>>);
/// 统计近 7 天柱与今日完成缓存：(rows_gen, today_day, done[7], created[7], done_today)。
type StatsWeekCache = (u64, i64, [i64; 7], [i64; 7], i64);

/// 关联搜索索引条目：(任务 id, 小写标题, 原标题)。
type RelationEntry = (i64, std::sync::Arc<str>, std::sync::Arc<str>);

/// 快速添加 chips 缓存键：输入/工具选项/视图默认/取消代次/快照代次/今日口径任一变化即失效。
#[derive(Clone, PartialEq, Eq)]
struct QaChipsKey {
    text: String,
    quick: QuickView,
    due: Option<i64>,
    reminder: Option<i64>,
    priority: Option<i32>,
    project: Option<i64>,
    project_cleared: bool,
    default_project: Option<i64>,
    dismissed_gen: u64,
    snapshot_gen: u64,
    today: i64,
}

type QaChipsCache = std::cell::RefCell<Option<(QaChipsKey, std::rc::Rc<Vec<(String, String)>>)>>;
type LabelTaskIndexCache = std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, Vec<usize>>>)>>;

/// Logbook 完成摘要（活跃天数 / 最近完成时刻 / 当前可见数 / 快照完成总数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogbookSummary {
    pub active_days: usize,
    pub recent_done_at: Option<i64>,
    pub visible: usize,
    pub total_done: i64,
}

pub struct State {
    pub theme_mode: ThemeMode,
    /// 主题预设 id（R50：default + Tauri 5 套；与 custom_theme_id 互斥）。
    pub theme_preset: String,
    /// 自定义主题列表与当前激活项（强调色 + 基底亮暗）。
    pub custom_themes: Vec<crate::settings::CustomTheme>,
    pub custom_theme_id: Option<String>,
    /// 自定义主题编辑器。
    pub theme_editor_open: bool,
    pub theme_editor_id: Option<String>,
    pub theme_editor_name: TextEdit,
    pub theme_editor_accent: String,
    pub theme_editor_accent_input: TextEdit,
    pub theme_editor_dark: bool,
    pub theme_editor_confirm_delete: bool,
    /// 字号档位（0=小 … 4=超大；默认 1）与字重档位（0=细 … 4=粗体；默认 1）。
    pub font_scale_level: u8,
    pub font_weight_level: u8,
    /// 自定义字体族（空串 = 默认；与共享键 `font_family` 镜像）。
    pub font_family: String,
    /// 外观页字体族输入框（回车/「应用」提交，避免逐键写盘）。
    pub font_family_input: TextEdit,
    /// 界面密度档（紧凑/标准/宽松；R58 落盘 `rune_settings.json#density`）。
    pub density: theme::Density,
    /// 应用内减少动效三态覆盖（R58 落盘 `rune_settings.json#reduce_motion`）。
    pub reduce_motion_pref: ReduceMotionPref,
    pub page: Page,
    pub quick: QuickView,
    /// Logbook 时间范围档：0 全部 / 1 近 7 天 / 2 近 30 天 / 3 近 90 天。
    pub logbook_range: u8,
    /// Logbook 项目筛选（None = 全部项目）。
    pub logbook_project: Option<i64>,
    /// Logbook 摘要缓存（按 rows_gen 失效）。
    pub logbook_summary_cache: std::cell::RefCell<(u64, LogbookSummary)>,
    pub view_mode: ViewMode,
    /// 视图切换揭示方向（-1/0/+1）与起始时刻（`anim_t` 秒；弹簧方向滑入）。
    pub view_switch_dir: f32,
    pub view_switch_at: f64,
    /// 日历翻页揭示方向与起始时刻（`anim_t` 秒）。
    pub calendar_reveal_dir: f32,
    pub calendar_reveal_at: f64,
    /// 最近一次完成反馈（任务 id, `anim_t` 起始秒；220ms 浅底淡出 + 勾选弹跳）。
    pub recent_completion: Option<(i64, f64)>,
    /// 视图选项浮层（布局/密度/隐藏已完成/显示详情 + 键盘闭环）。
    pub view_options_open: bool,
    pub view_options_selected: usize,
    pub sidebar_collapsed: bool,
    /// 手动覆盖的侧栏折叠态（None = 未干预，按窄窗断点自动；R47）。
    pub sidebar_manual_collapsed: Option<bool>,
    /// 未分组在侧栏项目序列中的前驱项目 id（None = 最前；R47 拖拽排序持久化）。
    pub ungrouped_after: Option<i64>,
    /// 多选 Shift 区间锚点（最近一次非 Shift 勾选的任务 id）。
    pub multi_anchor: Option<i64>,
    /// 侧栏「已归档」项目组展开态（默认折叠，与 Tauri 侧栏一致）。
    pub archived_open: bool,
    /// 标题栏置顶（pin）：会话内生效，经 `WindowHandle::set_always_on_top`。
    pub window_pinned: bool,
    /// 侧栏宽度（拖拽 150–320；持久化到 rune_settings.json）。
    pub sidebar_width: f32,
    pub resize_origin: Option<(u8, f32)>,
    /// 详情面板宽度（拖拽 280–560；持久化到 rune_settings.json）。
    pub detail_width: f32,
    pub detail_resize_origin: Option<f32>,
    pub encrypted: bool,

    /// 标题栏全局搜索 / 卡头快速添加 / 解锁密码 / 详情标题与描述。
    pub search: TextEdit,
    pub search_open: bool,
    /// Ctrl+K 打开的空态浮层：清空关键字时仍保留卡片（GPUI/Tauri 搜索对话框口径）。
    pub search_forced: bool,
    pub search_results: Option<orbit_core::api::business_api::GlobalSearchResult>,
    /// 最近一次全局搜索失败信息（错误态与「无结果」区分展示）。
    pub search_error: Option<String>,
    pub search_selected: usize,
    pub search_generation: u64,
    /// 搜索 2.0 分类过滤（全部/任务/项目/评论/标签）。
    pub search_filter: SearchFilter,
    /// 跨会话最近搜索（清洗去重最多 8 条，落盘 `rune_settings.json`）。
    pub recent_searches: Vec<String>,
    /// 跨会话最近命令 id（清洗去重最多 5 条，落盘 `rune_settings.json`）。
    pub recent_commands: Vec<String>,
    /// 搜索防抖（150ms；输入停顿后才发起全量搜索，F15）。
    pub search_pending: Option<std::time::Instant>,
    /// 列表关键字重建防抖：输入停顿 120ms 后才 `rebuild_rows`（50k 不逐键重建）。
    pub keyword_pending: Option<std::time::Instant>,
    /// 单调动画秒（spinner 等连续动画的相位源；poll 每帧更新）。
    pub anim_t: f64,
    /// spinner 上次重绘时刻（60Hz 节流；`logic::spinner_frame_due`）。
    pub spinner_tick_at: f64,
    /// 图标一次性 hover 动效（控件键 → 播放起点；空 = 零动画开销）。
    // bounded: 512 条上限，超出清空（与 Argus `IconMotions` 同策略）
    pub icon_plays: std::collections::HashMap<String, crate::icon_motion::IconPlay>,
    /// 系统「减少动效」标志（`app::view` 每帧从 `Cx::is_reduced_motion` 同步；
    /// 为真时停播自定义图标微动效，Rune 自身动效由 runtime 即时落定）。
    pub reduced_motion: std::cell::Cell<bool>,
    /// 最近一帧窗口外层高度（时间轴等定高滚动区用；poll 更新）。
    pub viewport_h: f32,
    /// 最近一帧窗口外层宽度（Toast 宽度钳制用）。
    pub viewport_w: f32,
    /// 描述悬浮预览：开关 / 延迟档 / 停留起点 / 已展开 / 内容高度与描述区块矩形。
    pub desc_preview_enabled: bool,
    pub desc_preview_delay_ms: i64,
    pub desc_hover_since: Option<f64>,
    pub desc_preview_open: bool,
    pub desc_content_h: std::cell::Cell<f32>,
    pub desc_rect: std::cell::Cell<Option<[f32; 4]>>,
    /// 时间轴纵向偏移（自绘滚动：0..24h 网格高 - 视口高）。
    pub timeline_scroll: f32,
    /// 时间轴网格实测视口高（on_layout 回填；布局随窗口/字号自适应，取代魔法数扣高）。
    pub timeline_viewport_h: std::cell::Cell<f32>,
    /// 时间轴块拖拽（None = 未拖）。
    pub timeline_drag: Option<TimelineDrag>,
    /// 侧栏根与活动行的布局矩形（窗口坐标）：跨 section 单条指示条滑移用。
    pub sidebar_root_rect: std::cell::Cell<[f32; 4]>,
    pub sidebar_active_rect: std::cell::Cell<Option<[f32; 4]>>,
    /// 议程拍平缓存（日头 + 任务；按行表代际/日历月份失效）。
    pub agenda_cache: std::cell::RefCell<(u64, i32, Vec<AgendaEntry>)>,
    /// 日历月/周右栏聚合缓存（日头 + 任务 + 每个日头的任务数 + 任务总数；
    /// 按行表代际 + 范围 + 日期口径失效）。
    pub calendar_range_cache: std::cell::RefCell<CalendarRangeCache>,
    /// 日历按日分桶缓存（月/周/年/右栏共用；按行表代际 + 日期口径失效）。
    pub by_day_cache: std::cell::RefCell<(u64, u8, std::collections::HashMap<i64, Vec<usize>>)>,
    /// 统计近 7 天新建/完成柱 + 今日完成缓存（按行表代际 + 今日失效）。
    pub stats_week_cache: std::cell::RefCell<StatsWeekCache>,
    /// 统计首帧星期分布兜底缓存（按行表代际失效）。
    pub stats_weekday_cache: std::cell::RefCell<(u64, [i64; 7])>,
    /// 统计首帧热力图兜底缓存（stats 聚合未到时按快照 done_at 聚合）。
    /// 键为本地日零点毫秒；`Rc` 让每帧只做引用计数（371 格查找零字符串分配）。
    pub stats_heat_cache: std::cell::RefCell<StatsHeatCache>,
    /// 统计首帧项目分布兜底缓存（按行表代际；30/50k 全表扫描只跑一次）。
    pub stats_project_cache: std::cell::RefCell<StatsProjectCache>,
    /// 统计首帧优先级分布兜底缓存（按行表代际；每档 [done, pending]，含无优先级 0 档）。
    pub stats_priority_cache: std::cell::RefCell<(u64, [[i64; 2]; 6])>,
    /// stats 聚合代际：每次 `Msg::Stats` 成功自增，派生缓存据此失效。
    pub stats_gen: u64,
    /// 表格可见索引 Rc 缓存（按行表代际；渲染逐帧共享同一份切片）。
    pub table_indices_cache: std::cell::RefCell<(u64, std::rc::Rc<[usize]>)>,
    /// 四象限分桶缓存（按行表代际 + 今日边界）。
    pub matrix_cache: std::cell::RefCell<(u64, i64, [Vec<usize>; 4])>,
    /// 时间轴任务块缓存（按行表代际 + 时间窗；存 task_refs 下标）。
    pub timeline_cache: std::cell::RefCell<TimelineCache>,
    /// 统计「逾期」计数缓存（按行表代际 + 今日边界）。
    pub stats_overdue_cache: std::cell::RefCell<(u64, i64, i64)>,
    /// 虚拟列表可见行窗（0 = 清单 / 1 = 表格 / 2 = 回收站）：自绘拇指几何。
    pub list_visible: (usize, usize),
    pub table_visible: (usize, usize),
    pub trash_visible: (usize, usize),
    /// 自绘滚动拇指拖拽（索引, 起始偏移像素）。
    pub virtual_thumb_drag: Option<(u8, f32)>,
    pub quick_add: TextEdit,
    /// 每日容量预算输入（分钟；空/非法 = 未设，今日条只报已排量）。
    pub capacity_input: TextEdit,
    /// 快速添加工具条（日期/提醒/优先级/项目）：NLP 显式 token 优先于这里的值。
    pub qa_due: Option<i64>,
    pub qa_reminder: Option<i64>,
    pub qa_priority: Option<i32>,
    pub qa_project: Option<i64>,
    /// 用户显式选了「未分组」（project_filter 在项目视图时不再回落到当前项目）。
    pub qa_project_cleared: bool,
    /// 已取消的解析 chip（键带解析值，改词后自动重新出现）。
    pub qa_dismissed: HashSet<String>,
    /// 快速添加解析/候选缓存失效代次：取消 chip / 清空输入时递增。
    pub qa_dismissed_gen: u64,
    /// 快速添加 chips 单条缓存（同输入/选项中框零重复 NLP 解析与项目/标签扫描）。
    qa_chips_cache: QaChipsCache,
    /// 底部悬浮快速添加是否处于指针悬停（仅 hover 触发，离开待办页清零）。
    pub quick_add_hovered: bool,
    /// 快速添加输入框是否聚焦（TextInput `on_focus_change` 同步；提交/Esc 主动失焦）。
    pub quick_add_focused: bool,
    pub password: TextEdit,
    /// 完整新建抽屉：标题/描述/日期/优先级/项目/标签/重复/子任务 + 状态/开始/时长/提醒。
    pub create_open: bool,
    /// 关闭时草稿非空 → 弹「放弃草稿？」确认。
    pub create_discard: bool,
    /// 打开时视图默认预填的日期/时长快照（与当前值不同才算用户改动）。
    pub create_initial_due: String,
    pub create_initial_start: String,
    pub create_initial_duration: String,
    pub create_title: TextEdit,
    pub create_desc: TextEdit,
    pub create_due: TextEdit,
    pub create_priority: i32,
    pub create_project: Option<i64>,
    pub create_labels: HashSet<i64>,
    /// 新建抽屉内联新建标签输入（回车/按钮创建并自动勾选）。
    pub create_label_input: TextEdit,
    /// 新建抽屉重复草稿（与详情编辑器共用六档轴；落库经 `columns()` 收敛）。
    pub create_repeat: logic::RepeatDraft,
    /// 新建抽屉重复编辑器展开态。
    pub create_repeat_open: bool,
    pub create_subtasks: TextEdit,
    /// 状态档：0 待办 / 1 进行中 / 2 已完成（新建即完成是合法场景）。
    pub create_status: u8,
    /// 开始日期输入（YYYY-MM-DD[ HH:mm]；空 = 不设）。
    pub create_start: TextEdit,
    /// 预计时长（分钟；空/非法 = 不设）。
    pub create_duration: TextEdit,
    /// 我的一天标记（在「我的一天」视图新建时默认打上）。
    pub create_my_day: bool,
    /// 收藏标记（在「收藏」视图新建时默认打上）。
    pub create_favorite: bool,
    /// 单条提醒绝对时间（新建态一条足够；None = 不提醒）。
    pub create_reminder: Option<i64>,
    /// 提醒是否持续（未完成则按间隔重复）。
    pub create_reminder_constant: bool,
    /// 新建抽屉本次提醒的持续间隔（分钟；打开时从设置默认档取值，单次可改）。
    pub create_reminder_interval_min: i64,
    /// 侧栏项目树折叠与项目编辑器。
    pub collapsed_projects: HashSet<i64>,
    pub project_editor_open: bool,
    pub project_edit_id: Option<i64>,
    pub project_name: TextEdit,
    pub project_color: String,
    pub project_parent_uuid: Option<String>,
    /// 项目回顾周期（天；0 = 关闭，7/14/30 档）。
    pub project_review_interval: i64,
    pub project_confirm_delete: bool,
    /// 不可逆操作 5 秒冷静期弹层（None = 未开）。
    pub danger: Option<DangerConfirm>,
    /// 普通二次确认弹层（断开同步 / 明文导出）。
    pub simple_confirm: Option<SimpleConfirm>,
    /// 右键「设置提醒」弹层（跨视图，不依赖详情选中态）。
    pub quick_reminder: Option<QuickReminder>,
    /// 右键「添加评论」弹层。
    pub quick_comment: Option<QuickComment>,
    /// 详情页删除二次确认（Tauri AlertDialog 同口径；确认后走 5s 撤销）。
    pub detail_delete_open: bool,
    /// 评论删除二次确认（comment id）。
    pub comment_delete_confirm: Option<i64>,
    /// 提醒删除二次确认（reminder id）。
    pub reminder_delete_confirm: Option<i64>,
    /// 当前项目作用域（含全部后代；空集 = 未分组）。
    pub project_scope: Option<HashSet<i64>>,
    /// 项目回顾中心。
    pub review_open: bool,
    pub review_message: Option<String>,
    pub detail_title: TextEdit,
    pub detail_desc: TextEdit,
    /// 描述编辑态：false 时渲染 Markdown 预览，点击预览进入编辑。
    pub detail_desc_editing: bool,
    /// 详情面板的关联输入与按需装载结果。
    pub subtask_input: TextEdit,
    /// 新建子任务的目标父级（uuid + 显示名；None = 顶层）。
    pub subtask_parent_uuid: Option<String>,
    pub subtask_parent_label: String,
    /// 子任务行内重命名：编辑中的 id 与草稿（Enter 提交 / Esc 取消）。
    pub subtask_edit_id: Option<i64>,
    pub subtask_edit_input: TextEdit,
    pub comment_input: TextEdit,
    pub label_input: TextEdit,
    pub reminder_input: TextEdit,
    /// 提醒行内编辑（R8-6）：编辑中的提醒 id、时间草稿、持续提醒开关与间隔档。
    pub reminder_edit_id: Option<i64>,
    pub reminder_edit_input: TextEdit,
    pub reminder_constant: bool,
    pub reminder_interval_min: i64,
    /// 新建持续提醒默认间隔（分钟；设置页「待办」分区可改，只作初值）。
    pub constant_interval_default_min: i64,
    pub due_input: TextEdit,
    pub start_input: TextEdit,
    pub duration_input: TextEdit,
    /// 日期选择弹层（详情截止/开始、新建截止、快速添加共用）。
    pub date_picker: DatePickerState,
    pub detail_data: Option<service::DetailData>,
    pub detail_loading: bool,
    pub detail_project_open: bool,
    pub detail_labels_open: bool,
    /// 详情重复规则编辑器与关联任务搜索。
    pub detail_repeat_open: bool,
    /// 重复编辑器写回目标：0 详情 / 1 新建抽屉。
    pub repeat_target: u8,
    pub repeat_draft_mode: i32,
    pub repeat_draft_after: i64,
    pub repeat_draft_weekdays: i32,
    /// 重复结束条件（0 永不 / 1 按日期 / 2 按次数）、参数（日期 ms / 次数）。
    pub repeat_draft_end_type: i32,
    pub repeat_draft_end_param: i64,
    /// 按完成日推进（when done 语义）。
    pub repeat_draft_from_done: bool,
    /// 月重复模式（0 按日号 / 1 按第 N 个周X）与第 N（1-5 / 6=末）。
    pub repeat_draft_month_mode: i32,
    pub repeat_draft_nth_week: i32,
    /// 结束日期草稿（`YYYY-MM-DD`，end_type=1 时生效）。
    pub repeat_end_input: TextEdit,
    pub relation_input: TextEdit,
    /// 活动流当前条数上限（「加载更多」每次 +30）。
    pub detail_activity_limit: i64,
    /// 设置页数据与表单（同步/备份/安全/日历/通知）。
    pub settings_data: Option<service::SettingsData>,
    pub settings_loading: bool,
    /// 节假日范围更新弹层（起止年份 + 进度 + 取消；Tauri calendar-section 同口径）。
    pub holiday_range_open: bool,
    pub holiday_range_start: i64,
    pub holiday_range_end: i64,
    pub holiday_range_busy: bool,
    /// 范围进度 `(已结算年份, 总年份)`。
    pub holiday_range_progress: Option<(u32, u32)>,
    /// 云端孤儿附件扫描结果（诊断分区逐项勾选；删除带 epoch CAS）。
    pub cloud_orphans: Option<orbit_core::api::cloud_sync_api::CloudUnusedScanResult>,
    /// 云端孤儿附件逐项勾选集（扫描后默认为空；全选/逐项切换）。
    pub cloud_orphans_checked: HashSet<String>,
    /// 删除成功后的重扫通知：保留操作结果横幅，避免被「扫描完成」覆盖。
    pub cloud_orphans_rescan_notice: Option<(bool, String)>,
    pub cloud_orphans_busy: bool,
    /// 本地未使用附件（附件账本无任务引用；诊断分区扫描/确认删除）。
    pub unused_attachments: Option<Vec<orbit_core::api::asset_api::UnusedAttachmentView>>,
    /// 本地未使用附件逐项勾选集（扫描完成后默认全选；确认删除只删勾选项）。
    pub unused_attachments_checked: HashSet<String>,
    pub unused_attachments_busy: bool,
    /// DEV-only 测试数据：写入规模（默认 1,200）、忙态、两步确认 `(是否清除, 步骤 1|2)`。
    pub dev_seed_tasks: i64,
    pub dev_seed_busy: bool,
    pub dev_seed_confirm: Option<(bool, u8)>,
    pub settings_message: Option<(bool, String)>,
    /// 设置页搜索框（非空时内容列展示跨分区匹配结果；Argus `section_search` 同口径）。
    pub settings_query: TextEdit,
    /// 设置搜索命中缓存：`(查询串, 动态目录代次, 命中列表)`；避免搜索页每帧重建/排序动态目录与逐帧克隆。
    // bounded: 单条缓存（每次查询覆盖），清空搜索/切分区时清空
    pub settings_search_cache: std::cell::RefCell<SettingsSearchCache>,
    /// 动态设置目录来源代次（settings_data / log_overview 变更时自增）。
    pub settings_dynamic_gen: u64,
    /// 同步加密状态缓存：`(has_sync, unlocked, version_code)`；设置页渲染不再每帧锁 + 读盘。
    pub sync_crypto_cached: std::cell::Cell<Option<(bool, bool, u8)>>,
    /// 深链定位高亮：`(设置项标题, anim_t 起始秒)`，1.8 秒内从强调色缓出回卡片色。
    pub settings_located: Option<(String, f64)>,
    /// 设置条件块折叠动效（key → 过渡/实测高度；Argus `folding` 同口径）。
    // bounded: 固定设置条件块键集合（分区级 < 16 键），切分区时清空
    pub fold_animations:
        std::cell::RefCell<std::collections::HashMap<String, crate::ui::fold::FoldEntry>>,
    /// 字段级校验错误：`(设置项标题, 错误文案)`。仅当顶部提示仍是同一错误时展示在行内。
    pub settings_error: Option<(String, String)>,
    /// 关于页更新日志：展开的版本下标（新版本在前；默认只展开最新一条，可多开）。
    pub about_changelog_open: Vec<usize>,
    /// 关于页开源组件筛选/排序/详情（R52）：查询串、来源档、排序档、倒序、展开项。
    pub about_oss_query: TextEdit,
    pub about_oss_filter: u8,
    pub about_oss_sort: u8,
    pub about_oss_desc: bool,
    pub about_oss_detail: Option<String>,
    /// 明文导出是否排除软删墓碑行（默认 true；设置页开关）。
    pub export_exclude_deleted: bool,
    /// 摘要时刻输入（HH:mm，任意时刻；设置装载时同步为当前值）。
    pub digest_time_input: TextEdit,
    pub sync_protocol: u8,
    pub sync_endpoint: TextEdit,
    pub sync_bucket: TextEdit,
    pub sync_region: TextEdit,
    pub sync_user: TextEdit,
    pub sync_password: TextEdit,
    /// S3 STS 会话令牌（留空沿用已存值；WebDAV 忽略）。
    pub sync_session_token: TextEdit,
    pub sync_crypto_password: TextEdit,
    pub sync_path: TextEdit,
    pub sync_timeout: i64,
    pub sync_skip_tls: bool,
    pub sync_auto_sync: bool,
    /// 定时同步间隔（分钟；0 = 关）。
    pub sync_interval: i64,
    /// 数据变更后立即同步（与定时同步互补）。
    pub sync_on_change: bool,
    /// 改后即同步的防抖截止（anim_t 秒；None = 无待办）。
    pub sync_change_at: Option<f64>,
    /// 同步历史筛选（0 全部 / 1 增量 / 2 仅推 / 3 仅拉）。
    pub sync_history_scope: u8,
    /// 请求超时输入（秒，保存时解析，非法值回落 30）。
    pub sync_timeout_input: TextEdit,
    pub sync_upload_cloud: bool,
    /// 标题栏同步徽标（core 进度事件折叠）：进行中 / 阶段文案 / 百分比。
    pub sync_running: bool,
    /// 同步运行期 `DbChanged` 全量重载节流：3s 内只刷一次（远端拉取会持续写库），
    /// 同步结束再补一次最终重载（2026-12-15 性能审计）。
    pub sync_reload_at: Option<std::time::Instant>,
    pub sync_reload_pending: bool,
    pub sync_stage: String,
    pub sync_percent: u32,
    /// 同步密钥换密 / 恢复面板（密钥包导入、rekey、v1→v2 升级）。
    pub sync_old_password: TextEdit,
    pub sync_new_password: TextEdit,
    pub sync_rekey_confirm: bool,
    pub sync_upgrade_confirm: bool,
    pub sync_key_mismatch: bool,
    pub sync_bundle_pending: Option<(String, String)>,
    pub sync_bundle_password: TextEdit,
    pub sync_bundle_force: bool,
    pub sync_recovery_message: Option<String>,
    pub backup_path: TextEdit,
    pub master_old: TextEdit,
    pub master_new: TextEdit,
    pub master_confirm: TextEdit,
    pub label_editor: LabelEditor,
    pub filter_editor: FilterEditor,
    pub template_editor: TemplateEditor,
    /// 当前应用的保存筛选器（id / 名称 / 已解析条件）。
    pub active_filter: Option<(i64, String, logic::SavedFilterConditions)>,
    /// 设置「数据」/「冲突记录」分区的瞬态状态。
    pub cloud_backups_loading: bool,
    pub cloud_backups_error: Option<String>,
    /// CSV / ICS 导入弹层（文件内容、预设、预览与忙碌态）。
    pub csv_import: CsvImportState,
    /// 统计页 core 聚合（只读；年份 None/0 = 当前年）。
    pub stats_data: Option<orbit_core::api::stats_api::StatsAggregate>,
    /// 统计增量索引（与 `stats_data` 成对装载；本地任务写后按差量续期）。
    pub stats_index: Option<orbit_core::api::stats_api::StatsIndex>,
    pub stats_loading: bool,
    pub stats_year: i64,
    /// 周回顾 / 规划今天 / 分诊弹层。
    pub weekly_review: WeeklyReviewState,
    pub plan_day: PlanDayState,
    pub triage: TriageState,
    /// 设置「通知」分区：最近 50 条通知历史与清空确认。
    pub notifications: Vec<orbit_core::api::notification_log_api::NotificationLogRow>,
    pub notification_clear_confirm: bool,
    /// 设置「诊断」分区：日志目录概览（进入分区时按需装载）。
    pub log_overview: Option<service::LogOverview>,
    /// 设置「同步」分区：同步账本（`sync_state.json` 只读诊断）与读取错误。
    pub sync_ledger: Option<orbit_core::cloud_sync::state::SyncState>,
    pub sync_ledger_error: Option<String>,
    pub backup_time_input: TextEdit,
    pub pending_restore: Option<PendingRestore>,
    /// 上一份恢复预览：pending_restore 清空后仍供折叠收场渲染内容（不进业务判断）。
    pub pending_restore_last: Option<PendingRestore>,
    pub restore_confirming: bool,
    pub conflict_pending_only: bool,
    pub conflict_expanded: Option<i64>,
    pub conflict_confirm: Option<(i64, bool)>,
    pub conflict_clear_confirm: bool,
    pub calendar_week_start: u8,
    pub calendar_show_weeks: bool,
    pub calendar_lunar: bool,
    /// 日历日期口径（0 按截止 / 1 按开始）与右栏选中日（本地日首毫秒；None = 今天）。
    pub calendar_date_field: u8,
    pub calendar_selected_day: Option<i64>,
    /// 月格「+N 条」展开浮层日期（本地日首毫秒；None = 关闭）。
    pub calendar_day_popup: Option<i64>,
    /// 日历头部滚轮翻页累计位移与上次翻页时刻（18ms 阈值/180ms 冷却）。
    pub calendar_wheel_accum: f32,
    pub calendar_wheel_at: f64,
    /// 附件图片：解码缓存（内容哈希 → Image 句柄）、缩略图表、lightbox 预览。
    pub images: Option<std::sync::Arc<rune::ImageCache>>,
    /// 标题栏品牌图（与 Tauri/移动端同一枚图标，编译期嵌入）。
    pub brand_icon: Option<rune::Image>,
    // bounded: 48 张缩略图，超限整体清空（可见行下次重新解码）。
    pub attachment_thumbs: std::collections::HashMap<String, rune::Image>,
    /// 缩略图 FIFO 次序（满 48 逐出最旧，不再整体清空导致回滚闪烁）。
    pub attachment_thumbs_order: std::collections::VecDeque<String>,
    /// 解码失败集合的 FIFO 次序（满 128 逐出最旧）。
    pub attachment_failed_order: std::collections::VecDeque<String>,
    pub attachment_preview: Option<(String, String)>,
    /// 读取失败的图片附件（云端未落地/解码失败；不重试）。
    // bounded: 128 个失败哈希，超限清空重试。
    pub attachment_failed: std::collections::HashSet<String>,

    pub project_filter: Option<Option<i64>>,
    /// 启动待恢复的侧栏选中项（`settings.last_selection`；首个快照到达后校验并应用一次）。
    pub pending_restore_selection: Option<String>,
    pub hide_completed: bool,
    pub calendar_cell_w: f32,
    pub calendar_cell_h: f32,
    /// 周视图列宽（拖拽跨日吸附按真实列宽换算）。
    pub calendar_week_w: f32,
    pub calendar_month: i32,
    pub calendar_mode: CalendarMode,
    /// 时间轴跨度（1/3/7/14 天）。
    pub calendar_span: i64,
    pub calendar_week_offset: i32,
    pub calendar_year: i32,
    pub board_group: BoardGroup,
    pub multi_mode: bool,
    pub multi: std::collections::HashSet<i64>,
    /// 批量标签弹层：打开态、当前勾选、打开时交集（应用时按差异增删）。
    pub batch_labels_open: bool,
    pub batch_labels: HashSet<i64>,
    pub batch_labels_base: HashSet<i64>,
    pub drag_task: Option<i64>,
    pub drag_steps: i32,
    /// 侧栏项目拖拽（纵向重排 + 横向嵌套/提升）。
    pub drag_project: Option<i64>,
    pub drag_project_steps: i32,
    /// 右下角轻提示栈（最多 4 条；悬停暂停计时）。
    pub toasts: Vec<ToastEntry>,
    pub next_toast_id: u64,
    pub last_reminder_poll: f64,
    pub last_backup_check: f64,
    /// CSV 导入任务轮询节流（anim_t 秒）。
    pub last_csv_poll: f64,
    pub last_digest_day: Option<i64>,
    pub table_sort: TableSort,
    pub table_sort_desc: bool,
    /// 快捷筛选位集：1 待办 / 2 进行中 / 4 已完成，可连选；0 或三项全选 = 不过滤。
    pub status_filter: u8,
    pub priority_filter: Option<i32>,
    pub label_filter: Option<i64>,
    /// 表格列宽：截止 / 优先级 / 项目 / 标签 / 开始 / 时长。
    pub table_widths: [f32; 5],
    /// 表格列显隐：截止 / 优先级 / 项目 / 标签 / 开始 / 时长（true = 隐藏）。
    pub table_hidden: [bool; 5],
    pub table_resizing: Option<(u8, f32)>,
    pub settings_section: u8,
    /// 关于页四页签：0 应用信息 / 1 更新日志 / 2 开源许可 / 3 开源组件。
    pub about_tab: u8,
    /// 更新检查/下载状态（关于页「检查更新」；清单 `latest-rune.json`）。
    pub update_checking: bool,
    pub update_downloading: bool,
    pub update_available: Option<crate::updater::DesktopUpdate>,
    pub palette_open: bool,
    /// `?` 快捷键手册弹层。
    pub shortcut_help_open: bool,
    pub palette_query: TextEdit,
    /// 命令面板「最近任务」（按 `snapshot_gen` 缓存，最多 5 条；快照未变不重排 50k）。
    pub palette_recent: Vec<(i64, String)>,
    /// `palette_recent` 对应的快照代次。
    pub palette_recent_gen: u64,
    pub palette_selected: usize,
    /// 应用内浮层菜单请求（`App::in_window_popup_menus` 路由后由根视图渲染）。
    pub popup: Option<rune::PopupMenuRequest>,
    pub trash: Vec<orbit_core::models::business::TodoTask>,
    /// 回收站列表代次：每次装载/清理后递增，虚拟行据此刷新（仅 len/首项 会漏中段变化）。
    pub trash_gen: u64,
    /// 待提交的彻底删除（5s 撤销窗口；None = 无挂起）。
    pub pending_purge: Option<PendingPurge>,
    /// 待提交的项目删除（id, 截止秒；单槽位，撤销窗口内只摘行不落库）。
    pub pending_project_delete: Option<(i64, f64)>,
    /// 撤销代次：每次挂起/撤销递增，过期定时器按代次丢弃。
    pub purge_generation: u64,
    /// 回收站单行确认的待执行任务 id（恢复 / 彻底删除共用）。
    pub purge_confirm: Option<i64>,
    /// 回收站多选集合与 Shift 区间锚点（对齐 GPUI `trash_selected` / `trash_anchor`）。
    pub trash_selected: HashSet<i64>,
    pub trash_anchor: Option<i64>,
    pub last_deleted: Option<(i64, String)>,
    // bounded: 30 条 LIFO（字段级撤销，超出丢最旧）
    pub field_undo: Vec<FieldUndo>,
    pub collapsed: HashSet<String>,

    pub boot: Boot,
    /// 写路径序号：只有最后一次写的快照装载结果被采用，避免并发重载与旧覆盖新。
    write_gen: Arc<AtomicU64>,
    /// 全量重载单飞（尾随合并）。
    reload_in_flight: bool,
    reload_pending: bool,
    /// 退出前同步进行中（弹全屏遮罩，完成后自动关窗退出）。
    pub exit_sync: bool,
    pub snapshot: Option<Snapshot>,
    /// 快照代际：每次装入新快照递增，派生缓存（`base_refs`）据此失效。
    pub snapshot_gen: u64,
    /// 今日条聚合缓存（快照代际, 聚合）；逐帧全扫退化为快照变更时一次。
    pub today_load_cache: Option<(u64, logic::TodayLoad)>,
    /// 未过滤基线行（`Arc<str>` 标题/状态，克隆只做引用计数）。
    /// 基线行（按快照代际缓存；`Rc` 让无筛选路径零拷贝共享给 `task_refs`）。
    base_refs: std::rc::Rc<Vec<TaskRef>>,
    base_gen: u64,
    /// 上次建基线行时的快照指纹：测试/外部直接替换 `snapshot` 时也能失效缓存。
    base_key: (usize, i64, i64, i64),
    /// 标签反查索引：`(snapshot_gen, label_id → 升序 base_refs 下标)`；
    /// 列表标签筛选只克隆候选行，避免全表 `task_label_index` 查找。
    pub label_task_index_cache: LabelTaskIndexCache,
    /// 基线行的「今日」口径（跨日强制重建 due_text）。
    base_today: i64,
    /// 基线行增量刷新队列（本地单任务 patch / 乐观写只刷新变更行，不重建整表 TaskRef）。
    base_dirty_ids: Vec<i64>,
    /// 基线行失效标记（整快照装入 / 新增行 / 跨日 / 不可增量同步时置 true → 全量重建）。
    base_needs_full: bool,
    /// 乐观字段写（`task_mut`）前的计数事实队列；`rebuild_rows` 入口统一结算差量。
    count_dirty: Vec<(i64, logic::TaskCountFact)>,
    pub task_refs: std::rc::Rc<Vec<TaskRef>>,
    /// 关联任务搜索索引：按 `snapshot_gen` 缓存（id、小写标题、原标题）；输入清空
    /// 或详情关闭即释放，不在常驻内存里留全表小写副本（2026-12-15 性能审计）。
    pub relation_index: std::cell::RefCell<Option<(u64, Vec<RelationEntry>)>>,
    pub rows: Vec<ListRow>,
    /// 未应用分组折叠的基线行（rebuild_rows 写入；toggle_group 做 O(n) 快路径）。
    pub flat_rows: Vec<ListRow>,
    /// 行表代次：list/table 的 `virtual_rows_version` 用它跳过全行重键。
    pub rows_gen: u64,
    /// 键盘导航缓存：任务行 id 与其在 `rows` 中的位置（随 rebuild_rows 一遍生成，
    /// 避免每次 j/k 先 collect 全表再扫三趟）。
    pub row_ids: Vec<i64>,
    pub row_positions: Vec<usize>,
    /// 预过滤后的可见任务索引（rebuild_rows 一次算好，四视图共享）。
    pub visible_indices: Vec<usize>,
    /// 当前过滤后的可见任务数/完成数（头卡 O(1)，不逐帧扫 20k 行）。
    pub visible_tasks: usize,
    pub visible_done: usize,
    pub selected: Option<i64>,
    /// 键盘光标（列表/表格/看板的当前任务，j/k 与方向键移动）。
    pub cursor: Option<i64>,
    /// Shift 区间选择锚点（普通移动时清空）。
    pub cursor_anchor: Option<i64>,
    pub detail_open: bool,
    pub error: Option<String>,
    pub busy: bool,

    pub data_dir: PathBuf,
    pub rt: Option<Arc<Runtime>>,
    pub tx: Option<Sender<Msg>>,
    pub rx: Option<Receiver<Msg>>,
    pub waker: Option<Waker>,
    pub pool: Option<SqlitePool>,
    /// 最近一次全量 reload 的开始时刻（事件泵去重：快照已覆盖的写入不再重拉）。
    pub last_reload_started: Option<std::time::Instant>,
    /// db-change 订阅只建一次。
    pub event_pump_started: bool,
    /// 启动同步只投递一次。
    pub startup_sync_started: bool,
    /// 启动空闲轻维护只投递一次（Ready 后 15s）。
    pub idle_maintenance_started: bool,
    /// 窗口尺寸/布局落盘节流（3s，与 GPUI 同口径）。
    pub last_window_save: f64,
    pub saved_window_size: Option<(f32, f32)>,
    pub saved_layout_fingerprint: Option<u64>,
    /// 开机自启（Windows Run / Linux autostart；`--hidden` 启动）。
    pub autostart: bool,

    /// 8 套通用/菜单 Kit 缓存（亮暗 × 普通/高对比 × 不透明/Mica）；按当前帧解析结果索引。
    kits: Vec<rune_kit::Kit>,
    menu_kits: Vec<rune_kit::Kit>,
    /// 当前帧的系统高对比 / Mica 状态（`app::view` 每帧同步，用于选择 kit）。
    pub kit_contrast: std::cell::Cell<bool>,
    pub kit_backdrop: std::cell::Cell<bool>,
}

impl Default for State {
    fn default() -> Self {
        let (kits, menu_kits) = theme::build_kit_set(theme::DEFAULT_THEME_PRESET_ID, None);
        theme::set_density(theme::Density::Standard);
        Self {
            theme_mode: ThemeMode::System,
            theme_preset: theme::DEFAULT_THEME_PRESET_ID.to_string(),
            custom_themes: Vec::new(),
            custom_theme_id: None,
            theme_editor_open: false,
            theme_editor_id: None,
            theme_editor_name: TextEdit::new(""),
            theme_editor_accent: "#3b82f6".to_string(),
            theme_editor_accent_input: TextEdit::new("#3b82f6"),
            theme_editor_dark: false,
            theme_editor_confirm_delete: false,
            font_scale_level: 1,
            font_weight_level: 1,
            font_family: String::new(),
            font_family_input: TextEdit::new(""),
            density: theme::Density::Standard,
            reduce_motion_pref: ReduceMotionPref::System,
            page: Page::Todo,
            quick: QuickView::All,
            logbook_range: 0,
            logbook_project: None,
            logbook_summary_cache: std::cell::RefCell::new((u64::MAX, LogbookSummary::default())),
            view_mode: ViewMode::List,
            view_switch_dir: 0.0,
            view_switch_at: 0.0,
            calendar_reveal_dir: 0.0,
            calendar_reveal_at: 0.0,
            recent_completion: None,
            view_options_open: false,
            view_options_selected: 0,
            sidebar_collapsed: false,
            sidebar_manual_collapsed: None,
            ungrouped_after: None,
            multi_anchor: None,
            archived_open: false,
            window_pinned: false,
            sidebar_width: crate::ui::tokens::NAV_WIDTH,
            resize_origin: None,
            detail_width: crate::ui::tokens::DETAILS_WIDTH,
            detail_resize_origin: None,
            encrypted: false,
            search: TextEdit::new(""),
            search_open: false,
            search_forced: false,
            search_results: None,
            search_error: None,
            search_selected: 0,
            search_generation: 0,
            search_filter: SearchFilter::All,
            recent_searches: Vec::new(),
            recent_commands: Vec::new(),
            search_pending: None,
            keyword_pending: None,
            anim_t: 0.0,
            spinner_tick_at: 0.0,
            icon_plays: std::collections::HashMap::new(),
            reduced_motion: std::cell::Cell::new(false),
            viewport_h: 832.0,
            viewport_w: 1280.0,
            desc_preview_enabled: true,
            desc_preview_delay_ms: 800,
            desc_hover_since: None,
            desc_preview_open: false,
            desc_content_h: std::cell::Cell::new(0.0),
            desc_rect: std::cell::Cell::new(None),
            timeline_scroll: 0.0,
            timeline_viewport_h: std::cell::Cell::new(0.0),
            timeline_drag: None,
            sidebar_root_rect: std::cell::Cell::new([0.0; 4]),
            sidebar_active_rect: std::cell::Cell::new(None),
            agenda_cache: std::cell::RefCell::new((u64::MAX, i32::MIN, Vec::new())),
            calendar_range_cache: std::cell::RefCell::new((
                u64::MAX,
                i64::MIN,
                i64::MIN,
                Vec::new(),
                Vec::new(),
                0,
            )),
            by_day_cache: std::cell::RefCell::new((
                u64::MAX,
                u8::MAX,
                std::collections::HashMap::new(),
            )),
            stats_week_cache: std::cell::RefCell::new((u64::MAX, 0, [0; 7], [0; 7], 0)),
            stats_weekday_cache: std::cell::RefCell::new((u64::MAX, [0; 7])),
            stats_heat_cache: std::cell::RefCell::new((
                u64::MAX,
                false,
                0,
                0,
                std::rc::Rc::new(std::collections::HashMap::new()),
            )),
            stats_project_cache: std::cell::RefCell::new((
                u64::MAX,
                std::rc::Rc::new(std::collections::HashMap::new()),
            )),
            stats_priority_cache: std::cell::RefCell::new((u64::MAX, [[0; 2]; 6])),
            stats_gen: 0,
            table_indices_cache: std::cell::RefCell::new((u64::MAX, std::rc::Rc::from([]))),
            matrix_cache: std::cell::RefCell::new((
                u64::MAX,
                0,
                [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            )),
            timeline_cache: std::cell::RefCell::new((
                u64::MAX,
                0,
                0,
                Vec::new(),
                std::collections::HashMap::new(),
            )),
            stats_overdue_cache: std::cell::RefCell::new((u64::MAX, 0, 0)),
            list_visible: (0, 0),
            table_visible: (0, 0),
            trash_visible: (0, 0),
            virtual_thumb_drag: None,
            quick_add: TextEdit::new(""),
            capacity_input: TextEdit::new(""),
            qa_due: None,
            qa_reminder: None,
            qa_priority: None,
            qa_project: None,
            qa_project_cleared: false,
            qa_dismissed: HashSet::new(),
            qa_dismissed_gen: 0,
            qa_chips_cache: std::cell::RefCell::new(None),
            quick_add_hovered: false,
            quick_add_focused: false,
            password: TextEdit::new(""),
            create_open: false,
            create_discard: false,
            create_initial_due: String::new(),
            create_initial_start: String::new(),
            create_initial_duration: String::new(),
            create_title: TextEdit::new(""),
            create_desc: TextEdit::new(""),
            create_due: TextEdit::new(""),
            create_priority: 0,
            create_project: None,
            create_labels: HashSet::new(),
            create_label_input: TextEdit::new(""),
            create_repeat: logic::RepeatDraft::default(),
            create_repeat_open: false,
            create_subtasks: TextEdit::new(""),
            create_status: 0,
            create_start: TextEdit::new(""),
            create_duration: TextEdit::new(""),
            create_my_day: false,
            create_favorite: false,
            create_reminder: None,
            create_reminder_constant: false,
            create_reminder_interval_min: 5,
            collapsed_projects: HashSet::new(),
            project_editor_open: false,
            project_edit_id: None,
            project_name: TextEdit::new(""),
            project_color: "#3b82f6".to_string(),
            project_parent_uuid: None,
            project_review_interval: 0,
            project_confirm_delete: false,
            danger: None,
            simple_confirm: None,
            quick_reminder: None,
            quick_comment: None,
            detail_delete_open: false,
            comment_delete_confirm: None,
            reminder_delete_confirm: None,
            project_scope: None,
            review_open: false,
            review_message: None,
            detail_title: TextEdit::new(""),
            detail_desc: TextEdit::new(""),
            detail_desc_editing: false,
            subtask_input: TextEdit::new(""),
            subtask_parent_uuid: None,
            subtask_parent_label: String::new(),
            subtask_edit_id: None,
            subtask_edit_input: TextEdit::new(""),
            comment_input: TextEdit::new(""),
            label_input: TextEdit::new(""),
            reminder_input: TextEdit::new(""),
            reminder_edit_id: None,
            reminder_edit_input: TextEdit::new(""),
            reminder_constant: false,
            constant_interval_default_min: 5,
            reminder_interval_min: 5,
            due_input: TextEdit::new(""),
            start_input: TextEdit::new(""),
            duration_input: TextEdit::new(""),
            date_picker: DatePickerState::default(),
            detail_data: None,
            detail_loading: false,
            detail_project_open: false,
            detail_labels_open: false,
            detail_repeat_open: false,
            repeat_draft_mode: 0,
            repeat_draft_after: 1,
            repeat_draft_weekdays: 0,
            repeat_draft_end_type: 0,
            repeat_draft_end_param: 0,
            repeat_draft_from_done: false,
            repeat_draft_month_mode: 0,
            repeat_draft_nth_week: 0,
            repeat_target: 0,
            repeat_end_input: TextEdit::new(""),
            relation_input: TextEdit::new(""),
            detail_activity_limit: 30,
            settings_data: None,
            settings_loading: false,
            holiday_range_open: false,
            holiday_range_start: 0,
            holiday_range_end: 0,
            holiday_range_busy: false,
            holiday_range_progress: None,
            cloud_orphans: None,
            cloud_orphans_checked: HashSet::new(),
            cloud_orphans_rescan_notice: None,
            cloud_orphans_busy: false,
            unused_attachments: None,
            unused_attachments_checked: HashSet::new(),
            unused_attachments_busy: false,
            dev_seed_tasks: 1_200,
            dev_seed_busy: false,
            dev_seed_confirm: None,
            settings_message: None,
            settings_query: TextEdit::new(""),
            settings_search_cache: std::cell::RefCell::new(None),
            settings_dynamic_gen: 0,
            sync_crypto_cached: std::cell::Cell::new(None),
            settings_located: None,
            fold_animations: std::cell::RefCell::new(std::collections::HashMap::new()),
            settings_error: None,
            about_changelog_open: vec![0],
            about_oss_query: TextEdit::new(""),
            about_oss_filter: 0,
            about_oss_sort: 0,
            about_oss_desc: false,
            about_oss_detail: None,
            export_exclude_deleted: true,
            digest_time_input: TextEdit::new("09:00"),
            sync_protocol: 0,
            sync_endpoint: TextEdit::new(""),
            sync_bucket: TextEdit::new(""),
            sync_region: TextEdit::new(""),
            sync_user: TextEdit::new(""),
            sync_password: TextEdit::new(""),
            sync_session_token: TextEdit::new(""),
            sync_crypto_password: TextEdit::new(""),
            sync_path: TextEdit::new(""),
            sync_timeout: 30,
            sync_skip_tls: false,
            sync_auto_sync: false,
            sync_interval: 30,
            sync_on_change: false,
            sync_change_at: None,
            sync_history_scope: 0,
            sync_timeout_input: TextEdit::new("30"),
            sync_upload_cloud: false,
            sync_running: false,
            sync_reload_at: None,
            sync_reload_pending: false,
            sync_stage: String::new(),
            sync_percent: 0,
            sync_old_password: TextEdit::new(""),
            sync_new_password: TextEdit::new(""),
            sync_rekey_confirm: false,
            sync_upgrade_confirm: false,
            sync_key_mismatch: false,
            sync_bundle_pending: None,
            sync_bundle_password: TextEdit::new(""),
            sync_bundle_force: false,
            sync_recovery_message: None,
            backup_path: TextEdit::new(""),
            master_old: TextEdit::new(""),
            master_new: TextEdit::new(""),
            master_confirm: TextEdit::new(""),
            template_editor: TemplateEditor::default(),
            label_editor: LabelEditor::default(),
            filter_editor: FilterEditor::default(),
            active_filter: None,
            cloud_backups_loading: false,
            cloud_backups_error: None,
            csv_import: CsvImportState::default(),
            stats_data: None,
            stats_index: None,
            stats_loading: false,
            stats_year: 0,
            weekly_review: WeeklyReviewState::default(),
            plan_day: PlanDayState::default(),
            triage: TriageState::default(),
            notifications: Vec::new(),
            notification_clear_confirm: false,
            log_overview: None,
            sync_ledger: None,
            sync_ledger_error: None,
            backup_time_input: TextEdit::new(""),
            pending_restore: None,
            pending_restore_last: None,
            restore_confirming: false,
            conflict_pending_only: true,
            conflict_expanded: None,
            conflict_confirm: None,
            conflict_clear_confirm: false,
            calendar_week_start: 0,
            calendar_show_weeks: false,
            calendar_lunar: true,
            calendar_date_field: 0,
            calendar_selected_day: None,
            calendar_day_popup: None,
            calendar_wheel_accum: 0.0,
            calendar_wheel_at: 0.0,
            images: None,
            brand_icon: None,
            attachment_thumbs: std::collections::HashMap::new(),
            attachment_thumbs_order: std::collections::VecDeque::new(),
            attachment_preview: None,
            attachment_failed: std::collections::HashSet::new(),
            attachment_failed_order: std::collections::VecDeque::new(),
            project_filter: None,
            pending_restore_selection: None,
            hide_completed: false,
            calendar_cell_w: 96.0,
            calendar_cell_h: 90.0,
            calendar_week_w: 96.0,
            calendar_month: 0,
            calendar_mode: CalendarMode::Month,
            calendar_span: 7,
            calendar_week_offset: 0,
            calendar_year: 0,
            board_group: BoardGroup::Project,
            multi_mode: false,
            multi: HashSet::new(),
            batch_labels_open: false,
            batch_labels: HashSet::new(),
            batch_labels_base: HashSet::new(),
            drag_task: None,
            drag_steps: 0,
            drag_project: None,
            drag_project_steps: 0,
            toasts: Vec::new(),
            next_toast_id: 1,
            last_reminder_poll: 0.0,
            last_backup_check: 0.0,
            last_csv_poll: 0.0,
            last_digest_day: None,
            table_sort: TableSort::Manual,
            table_sort_desc: false,
            status_filter: 0,
            priority_filter: None,
            label_filter: None,
            table_widths: crate::state::TABLE_DEFAULT_WIDTHS,
            table_hidden: [false; 5],
            table_resizing: None,
            settings_section: 0,
            about_tab: 0,
            update_checking: false,
            update_downloading: false,
            update_available: None,
            palette_open: false,
            shortcut_help_open: false,
            palette_query: TextEdit::new(""),
            palette_recent: Vec::new(),
            palette_recent_gen: 0,
            palette_selected: 0,
            popup: None,
            trash: Vec::new(),
            trash_gen: 0,
            pending_purge: None,
            pending_project_delete: None,
            purge_generation: 0,
            purge_confirm: None,
            trash_selected: HashSet::new(),
            trash_anchor: None,
            last_deleted: None,
            field_undo: Vec::new(),
            collapsed: HashSet::new(),
            boot: Boot::Checking,
            write_gen: Arc::new(AtomicU64::new(0)),
            reload_in_flight: false,
            reload_pending: false,
            exit_sync: false,
            snapshot: None,
            snapshot_gen: 0,
            today_load_cache: None,
            base_refs: std::rc::Rc::new(Vec::new()),
            base_gen: u64::MAX,
            base_key: (0, 0, 0, 0),
            label_task_index_cache: std::cell::RefCell::new(None),
            base_today: 0,
            base_dirty_ids: Vec::new(),
            base_needs_full: true,
            count_dirty: Vec::new(),
            task_refs: std::rc::Rc::new(Vec::new()),
            relation_index: std::cell::RefCell::new(None),
            rows: Vec::new(),
            flat_rows: Vec::new(),
            rows_gen: 0,
            row_ids: Vec::new(),
            row_positions: Vec::new(),
            visible_indices: Vec::new(),
            visible_tasks: 0,
            visible_done: 0,
            selected: None,
            cursor: None,
            cursor_anchor: None,
            detail_open: false,
            error: None,
            busy: false,
            data_dir: PathBuf::new(),
            rt: None,
            tx: None,
            rx: None,
            waker: None,
            pool: None,
            last_reload_started: None,
            event_pump_started: false,
            startup_sync_started: false,
            idle_maintenance_started: false,
            last_window_save: 0.0,
            saved_window_size: None,
            saved_layout_fingerprint: None,
            autostart: false,
            kits,
            menu_kits,
            kit_contrast: std::cell::Cell::new(false),
            kit_backdrop: std::cell::Cell::new(false),
        }
    }
}

impl State {
    pub fn palette(&self, system_dark: bool) -> Palette {
        Palette::of(self.theme_mode.resolve(system_dark))
            .with_preset(&self.theme_preset)
            .with_accent(self.active_accent_hex())
    }

    /// 侧栏实际占宽：折叠成 rail 时为 52，否则为可拖拽宽度。
    /// 标题栏搜索居中与各视图可用宽都必须用这个值，而非底层 `sidebar_width`。
    pub fn sidebar_effective_width(&self) -> f32 {
        if self.sidebar_collapsed {
            crate::ui::tokens::NAV_RAIL_WIDTH
        } else {
            self.sidebar_width
        }
    }

    /// 窄窗详情覆盖：与 GPUI `details_overlay_mode` 同口径（内容宽不足 620 时覆盖）。
    pub fn detail_overlay_active(&self) -> bool {
        self.detail_open
            && crate::theme::details_overlay_mode(
                self.viewport_w,
                self.sidebar_effective_width(),
                self.detail_width,
            )
    }

    /// 当前生效的自定义主题（None = 预设亮/暗）。
    pub fn active_custom_theme(&self) -> Option<&crate::settings::CustomTheme> {
        let id = self.custom_theme_id.as_deref()?;
        self.custom_themes.iter().find(|theme| theme.id == id)
    }

    fn active_accent_hex(&self) -> Option<u32> {
        self.active_custom_theme()
            .and_then(|theme| theme::parse_hex_u32(&theme.accent))
    }

    /// 重建 8 套 kit（亮暗 × 高对比 × Mica，含主题预设/强调色/字号字重）。
    fn rebuild_kits(&mut self) {
        let accent = self.active_accent_hex();
        let preset = self.theme_preset.clone();
        let (kits, menu_kits) = theme::build_kit_set(&preset, accent);
        self.kits = kits;
        self.menu_kits = menu_kits;
    }

    /// 索引顺序与 `theme::build_kit_set` 一致：亮暗 × 高对比 × Mica。
    fn kit_index(&self, dark: bool) -> usize {
        ((dark as usize) << 2)
            | ((self.kit_contrast.get() as usize) << 1)
            | (self.kit_backdrop.get() as usize)
    }

    /// 应用外观主题预设（R50）：default 恢复跟随系统；固定预设切到其亮暗基底，
    /// 同时退出自定义主题（两者互斥）。
    pub fn apply_theme_preset(&mut self, id: &str) {
        let Some(preset) = theme::theme_preset(id) else {
            return;
        };
        self.theme_preset = preset.id.to_string();
        if preset.is_default() {
            self.theme_mode = ThemeMode::System;
        } else {
            self.theme_mode = if preset.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
        }
        self.custom_theme_id = None;
        self.rebuild_kits();
        save_prefs(self);
    }

    /// 切换亮暗模式（R50）：与 Tauri `setThemeMode` 同口径，回落到默认预设基线。
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        self.theme_preset = theme::DEFAULT_THEME_PRESET_ID.to_string();
        self.custom_theme_id = None;
        self.rebuild_kits();
        save_prefs(self);
    }

    /// 应用自定义主题：基底亮暗随主题、强调色覆盖、落盘。
    pub fn apply_custom_theme(&mut self, id: &str) {
        let Some(theme) = self.custom_themes.iter().find(|theme| theme.id == id) else {
            return;
        };
        self.theme_mode = if theme.dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        self.theme_preset = theme::DEFAULT_THEME_PRESET_ID.to_string();
        self.custom_theme_id = Some(id.to_string());
        self.rebuild_kits();
        save_prefs(self);
    }

    pub fn clear_custom_theme(&mut self) {
        if self.custom_theme_id.take().is_some() {
            self.rebuild_kits();
            save_prefs(self);
        }
    }

    pub fn open_theme_editor(&mut self, id: Option<String>, tx: &mut rune::Tx) {
        match id.as_deref().and_then(|id| {
            self.custom_themes
                .iter()
                .find(|theme| theme.id == id)
                .cloned()
        }) {
            Some(theme) => {
                self.theme_editor_id = Some(theme.id);
                self.theme_editor_name = TextEdit::new(theme.name);
                self.set_theme_editor_accent(&theme.accent);
                self.theme_editor_dark = theme.dark;
            }
            None => {
                self.theme_editor_id = None;
                self.theme_editor_name = TextEdit::new("");
                self.set_theme_editor_accent("#3b82f6");
                self.theme_editor_dark = self.theme_mode.resolve(false);
            }
        }
        self.theme_editor_open = true;
        self.theme_editor_confirm_delete = false;
        tx.focus("theme-name", false);
        tx.request_poll();
    }

    /// 选色板/任意色值统一入口：同步预览色值与输入框文本。
    pub fn set_theme_editor_accent(&mut self, hex: &str) {
        self.theme_editor_accent = hex.to_string();
        self.theme_editor_accent_input = TextEdit::new(hex.to_string());
    }

    /// 任意 HEX 色值输入（支持 #RRGGBB / RRGGBB）：仅在合法时更新预览，避免半截输入色值闪烁。
    pub fn apply_theme_editor_accent_input(&mut self) {
        let raw = self.theme_editor_accent_input.text.trim().to_string();
        let normalized = if raw.starts_with('#') {
            raw
        } else {
            format!("#{raw}")
        };
        if crate::theme::parse_hex_u32(&normalized).is_some() {
            self.theme_editor_accent = normalized;
        }
    }

    pub fn close_theme_editor(&mut self) {
        self.theme_editor_open = false;
        self.theme_editor_confirm_delete = false;
    }

    pub fn save_theme_editor(&mut self) {
        let name = self.theme_editor_name.text.trim().to_string();
        if name.is_empty() {
            return;
        }
        let accent = if self.theme_editor_accent.starts_with('#') {
            self.theme_editor_accent.clone()
        } else {
            format!("#{}", self.theme_editor_accent)
        };
        if crate::theme::parse_hex_u32(&accent).is_none() {
            return;
        }
        match self.theme_editor_id.clone() {
            Some(id) => {
                if let Some(theme) = self.custom_themes.iter_mut().find(|theme| theme.id == id) {
                    theme.name = name;
                    theme.accent = accent;
                    theme.dark = self.theme_editor_dark;
                }
            }
            None => {
                let id = format!(
                    "custom-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|duration| duration.as_millis())
                        .unwrap_or(0)
                );
                self.custom_themes.push(crate::settings::CustomTheme {
                    id: id.clone(),
                    name,
                    accent,
                    dark: self.theme_editor_dark,
                });
                self.custom_theme_id = Some(id);
                self.theme_preset = theme::DEFAULT_THEME_PRESET_ID.to_string();
                self.theme_mode = if self.theme_editor_dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
            }
        }
        self.theme_editor_open = false;
        self.theme_editor_confirm_delete = false;
        self.rebuild_kits();
        save_prefs(self);
    }

    pub fn delete_theme_editor(&mut self) {
        if !self.theme_editor_confirm_delete {
            self.theme_editor_confirm_delete = true;
            return;
        }
        if let Some(id) = self.theme_editor_id.take() {
            self.custom_themes.retain(|theme| theme.id != id);
            if self.custom_theme_id.as_deref() == Some(id.as_str()) {
                self.custom_theme_id = None;
            }
        }
        self.theme_editor_open = false;
        self.theme_editor_confirm_delete = false;
        self.rebuild_kits();
        save_prefs(self);
    }

    pub fn kit(&self, dark: bool) -> &rune_kit::Kit {
        &self.kits[self.kit_index(dark)]
    }

    /// 菜单专用 kit（GPUI 菜单规格：26 圆角卡 / 12 圆角行 / 15 号字）。
    pub fn menu_kit(&self, dark: bool) -> &rune_kit::Kit {
        &self.menu_kits[self.kit_index(dark)]
    }

    /// 环形 spinner 相位：系统减少动效时冻结起点，避免加载态持续旋转。
    pub fn spinner_phase(&self) -> f64 {
        if self.reduced_motion.get() {
            0.0
        } else {
            self.anim_t
        }
    }

    /// 当前视图标题（活跃筛选器 / 项目筛选 / 快捷视图）。
    pub fn view_title(&self) -> String {
        if let Some((_, name, _)) = &self.active_filter {
            return name.clone();
        }
        if let Some(project) = self.project_filter {
            return match project {
                Some(id) => self
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.projects.iter().find(|p| p.id == id))
                    .map(|p| p.title.clone())
                    .unwrap_or_else(|| "项目".to_string()),
                None => "未分组".to_string(),
            };
        }
        self.quick.label().to_string()
    }

    /// 标签反查索引表（按 snapshot_gen 缓存单份 Rc：同快照反复筛选共享）。
    fn label_task_index_map(&self, snapshot: &Snapshot) -> std::rc::Rc<HashMap<i64, Vec<usize>>> {
        {
            let cache = self.label_task_index_cache.borrow();
            if let Some((generation, map)) = &*cache
                && *generation == self.snapshot_gen
            {
                return map.clone();
            }
        }
        let task_ids: Vec<i64> = snapshot.tasks.iter().map(|task| task.id).collect();
        let map = std::rc::Rc::new(logic::build_label_task_index(
            &task_ids,
            &snapshot.task_label_index,
        ));
        *self.label_task_index_cache.borrow_mut() = Some((self.snapshot_gen, map.clone()));
        map
    }

    /// 当前标签反查索引缓存代次（None = 未建；测试/性能探针观测用）。
    pub fn label_cache_generation(&self) -> Option<u64> {
        let cache = self.label_task_index_cache.borrow();
        (*cache).as_ref().map(|(generation, _)| *generation)
    }

    /// Logbook 摘要（活跃完成天数 / 最近完成时刻 / 当前可见条数 / 快照完成总数）。
    /// 按 rows_gen 缓存：逐帧渲染只读缓存，50k 已完成库不重复扫行表。
    pub fn logbook_summary(&self) -> LogbookSummary {
        {
            let cache = self.logbook_summary_cache.borrow();
            if cache.0 == self.rows_gen {
                return cache.1.clone();
            }
        }
        let mut days = HashSet::new();
        let mut recent: Option<i64> = None;
        let mut visible = 0usize;
        for row in &self.rows {
            if let ListRow::Task(index) = row
                && let Some(task) = self.task_refs.get(*index)
            {
                visible += 1;
                if let Some(done_at) = task.done_at {
                    days.insert(logic::day_start(done_at));
                    recent = Some(recent.map_or(done_at, |current| current.max(done_at)));
                }
            }
        }
        let summary = LogbookSummary {
            active_days: days.len(),
            recent_done_at: recent,
            visible,
            total_done: self
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.done)
                .unwrap_or(0),
        };
        *self.logbook_summary_cache.borrow_mut() = (self.rows_gen, summary.clone());
        summary
    }

    pub fn set_logbook_range(&mut self, range: u8) {
        let range = range.min(3);
        if self.logbook_range == range {
            return;
        }
        self.logbook_range = range;
        if self.quick == QuickView::Done {
            self.rebuild_rows();
        }
    }

    pub fn set_logbook_project(&mut self, project: Option<i64>) {
        if self.logbook_project == project {
            return;
        }
        self.logbook_project = project;
        if self.quick == QuickView::Done {
            self.rebuild_rows();
        }
    }

    /// 清空列表状态/优先级/标签工具栏筛选（页头筛选胶囊 × 同入口）。
    pub fn clear_list_filters(&mut self) {
        self.status_filter = 0;
        self.priority_filter = None;
        self.label_filter = None;
        self.rebuild_rows();
        save_prefs(self);
    }

    pub fn reset_logbook_filters(&mut self) {
        if self.logbook_range == 0 && self.logbook_project.is_none() {
            return;
        }
        self.logbook_range = 0;
        self.logbook_project = None;
        if self.quick == QuickView::Done {
            self.rebuild_rows();
        }
    }

    /// Logbook 项目筛选菜单（全部项目 + 快照活跃项目）。
    pub fn open_logbook_project_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("logbook-project:all", "全部项目")
                .checked(self.logbook_project.is_none()),
        );
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                menu = menu.item(
                    rune::PopupItem::new(
                        format!("logbook-project:{}", project.id),
                        project.title.clone(),
                    )
                    .checked(self.logbook_project == Some(project.id)),
                );
            }
        }
        tx.popup_menu(
            menu,
            "logbook-project",
            |s: &mut State, picked, _| match picked {
                Some("logbook-project:all") => s.set_logbook_project(None),
                Some(id) => {
                    if let Some(project) = id
                        .strip_prefix("logbook-project:")
                        .and_then(|raw| raw.parse::<i64>().ok())
                    {
                        s.set_logbook_project(Some(project));
                    }
                }
                None => {}
            },
        );
    }

    /// 结算 `task_mut` 乐观字段写的计数/今日条差量（O(脏行数)）；计数缓存未初始化时全量兜底一次。
    fn flush_count_dirty(&mut self) {
        let Some(snapshot) = self.snapshot.as_mut() else {
            self.count_dirty.clear();
            return;
        };
        if !snapshot.counts_valid {
            snapshot.recompute_counts();
            self.count_dirty.clear();
            return;
        }
        if self.count_dirty.is_empty() {
            return;
        }
        let today_zero = logic::local_today_zero();
        let dirty = std::mem::take(&mut self.count_dirty);
        for (id, old_fact) in dirty {
            let Some(&index) = snapshot.task_by_id.get(&id) else {
                continue;
            };
            let Some(task) = snapshot.tasks.get(index) else {
                continue;
            };
            let new_fact = logic::TaskCountFact::of(task);
            let delta = logic::task_count_delta(Some(old_fact), Some(new_fact), today_zero);
            snapshot.apply_count_delta(&delta);
        }
    }

    pub fn rebuild_rows(&mut self) {
        self.flush_count_dirty();
        let keyword = self.search.text.trim().to_lowercase();
        // ≥2 字符关键词走内存倒排索引候选（懒构建；1 字符/空回落全量扫描）。
        let keyword_matches = if keyword.chars().count() >= 2 {
            self.snapshot
                .as_mut()
                .and_then(|snapshot| snapshot.search_matching_indices(&keyword))
        } else {
            None
        };
        let Some(snapshot) = &self.snapshot else {
            self.task_refs = std::rc::Rc::new(Vec::new());
            self.rows.clear();
            self.flat_rows.clear();
            self.visible_indices.clear();
            self.row_ids.clear();
            self.row_positions.clear();
            self.visible_tasks = 0;
            self.visible_done = 0;
            return;
        };
        // 基线行按快照代际缓存：过滤/排序只重排索引，不再逐键克隆标题/状态。
        // 指纹变化（含测试直接替换）也失效：长度 + 首尾 id + 总数，避免
        // 分配器复用地址时误判同一快照。
        let key = (
            snapshot.tasks.len(),
            snapshot.tasks.first().map(|t| t.id).unwrap_or(0),
            snapshot.tasks.last().map(|t| t.id).unwrap_or(0),
            snapshot.all,
        );
        if self.base_key != key {
            self.base_key = key;
            self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
            self.base_needs_full = true;
            self.base_dirty_ids.clear();
        }
        let today = logic::local_today_zero();
        if self.base_today != today {
            self.base_today = today;
            self.base_gen = u64::MAX;
            self.base_needs_full = true;
            self.base_dirty_ids.clear();
        }
        if self.base_gen != self.snapshot_gen {
            let now = logic::now_ms();
            let needs_full = self.base_needs_full || self.base_refs.len() != snapshot.tasks.len();
            if needs_full {
                self.base_refs =
                    std::rc::Rc::new(logic::build_task_refs(&snapshot.tasks, today, now));
                self.base_needs_full = false;
                self.base_dirty_ids.clear();
            } else {
                // 增量刷新：先释放 task_refs 对 base_refs 的共享引用，make_mut 原地更新。
                self.task_refs = std::rc::Rc::new(Vec::new());
                let dirty = std::mem::take(&mut self.base_dirty_ids);
                let mut fallback = false;
                {
                    let refs = std::rc::Rc::make_mut(&mut self.base_refs);
                    for id in dirty {
                        match snapshot
                            .task_by_id
                            .get(&id)
                            .and_then(|&idx| snapshot.tasks.get(idx).map(|task| (idx, task)))
                        {
                            Some((idx, task)) => {
                                if let Some(slot) = refs.get_mut(idx) {
                                    logic::refresh_task_ref(slot, idx, task, today, now);
                                } else {
                                    fallback = true;
                                    break;
                                }
                            }
                            None => {
                                fallback = true;
                                break;
                            }
                        }
                    }
                }
                if fallback {
                    self.base_refs =
                        std::rc::Rc::new(logic::build_task_refs(&snapshot.tasks, today, now));
                    self.base_dirty_ids.clear();
                }
            }
            self.base_gen = self.snapshot_gen;
        }
        let logbook_filtered = self.quick == QuickView::Done
            && (self.logbook_range != 0 || self.logbook_project.is_some());
        let narrowed = self.active_filter.is_some()
            || self.project_scope.is_some()
            || self.status_filter != 0
            || self.priority_filter.is_some()
            || self.label_filter.is_some()
            || logbook_filtered
            || keyword_matches.is_some();
        if narrowed {
            // 标签/关键词筛选走反查索引候选裁剪（O(K) 行拷贝 + 其余过滤 retain），
            // 不再整表克隆后逐行查 `task_label_index`/逐行包含匹配；候选保持原快照顺序。
            let label_index = self
                .label_filter
                .map(|label| (label, self.label_task_index_map(snapshot)));
            let keyword_set: Option<HashSet<usize>> = keyword_matches
                .as_ref()
                .map(|matches| matches.iter().copied().collect());
            let mut refs = if let Some((label, map)) = &label_index {
                let candidates = map.get(label).map(Vec::as_slice).unwrap_or(&[]);
                let base = &self.base_refs;
                candidates
                    .iter()
                    .filter(|index| keyword_set.as_ref().is_none_or(|set| set.contains(index)))
                    .filter_map(|index| base.get(*index).cloned())
                    .collect::<Vec<TaskRef>>()
            } else if let Some(matches) = &keyword_matches {
                matches
                    .iter()
                    .filter_map(|index| self.base_refs.get(*index).cloned())
                    .collect::<Vec<TaskRef>>()
            } else {
                self.base_refs.as_ref().clone()
            };
            // 保存筛选器在壳层内存应用（与 GPUI `matches_saved_filter` 同口径）：
            // 行索引仍落在 `task_refs` 自身，侧栏/状态栏计数不受影响。
            if let Some((_, _, conditions)) = &self.active_filter {
                refs.retain(|task| {
                    logic::matches_saved_filter(
                        task,
                        conditions,
                        today,
                        snapshot
                            .task_label_index
                            .get(&task.id)
                            .map(Vec::as_slice)
                            .unwrap_or(&[]),
                        snapshot.reminder_task_ids.contains(&task.id),
                        snapshot.attachment_task_ids.contains(&task.id),
                        snapshot.open_subtask_task_ids.contains(&task.id),
                    )
                });
            }
            // 项目作用域含全部后代；空集 = 未分组。
            if let Some(scope) = &self.project_scope {
                refs.retain(|task| match task.project {
                    Some(id) => scope.contains(&id),
                    None => scope.is_empty(),
                });
            }
            // 工具栏快捷筛选（状态/优先级/标签），与排序同域、不写库。
            if self.status_filter != 0 {
                refs.retain(|task| self.status_filter & logic::status_bit(task) != 0);
            }
            if let Some(priority) = self.priority_filter {
                refs.retain(|task| task.priority == priority);
            }
            // Logbook 2.0：完成时间范围 + 项目筛选（仅作用于已完成视图）。
            if logbook_filtered {
                if let Some(cutoff) = logbook_range_cutoff(today, self.logbook_range) {
                    refs.retain(|task| task.done_at.is_some_and(|done_at| done_at >= cutoff));
                }
                if let Some(project) = self.logbook_project {
                    refs.retain(|task| task.project == Some(project));
                }
            }
            // 预过滤后重建行索引域：`ListRow::Task` 指向 `task_refs` 位置，而 `TaskRef.idx`
            // 仍保留快照下标（表格/看板取整行数据）。此前两者混用，保存筛选器/项目作用域
            // 收窄任务集后行会指向错误任务。
            for (position, task) in refs.iter_mut().enumerate() {
                task.row_idx = position;
            }
            self.task_refs = std::rc::Rc::new(refs);
        } else {
            // 无收窄：直接共享基线行（50k 不再整表克隆；row_idx 已在 from_item 中就位）。
            self.task_refs = self.base_refs.clone();
        }
        self.keyword_pending = None;
        // 索引候选已精确命中（title/description 与全量扫描等价）：不再传关键词二次过滤；
        // 仅 1 字符/空关键词走原全量扫描口径。
        let use_scan_keyword = keyword_matches.is_none() && !keyword.is_empty();
        let description_hits = if use_scan_keyword {
            self.snapshot
                .as_ref()
                .map(|snapshot| logic::description_keyword_hits(&snapshot.tasks, &keyword))
                .unwrap_or_default()
        } else {
            Default::default()
        };
        let build_keyword = if keyword_matches.is_some() {
            ""
        } else {
            keyword.as_str()
        };
        let rows = logic::build_rows(
            self.task_refs.as_slice(),
            ListQuery {
                view: self.quick,
                today,
                now: logic::now_ms(),
                hide_completed: self.hide_completed,
                keyword: build_keyword,
                description_hits: use_scan_keyword.then_some(&description_hits),
                project: None,
                sort: self.table_sort,
                sort_desc: self.table_sort_desc,
            },
        );
        self.visible_indices.clear();
        {
            let mut seen = vec![false; self.task_refs.len()];
            for row in &rows {
                if let ListRow::Task(index) = row
                    && !seen[*index]
                {
                    seen[*index] = true;
                    self.visible_indices.push(*index);
                }
            }
        }
        self.flat_rows = rows;
        self.rows = logic::apply_collapsed_ref(&self.flat_rows, &self.collapsed);
        self.rows_gen = self.rows_gen.wrapping_add(1);
        self.sync_row_view();
        // 今日条聚合随最终快照代际刷新：install_snapshot 先推进代次，随后本函数
        // 还可能因基线指纹变化再推进一次——若在 install 时写缓存会永久差一代，
        // 导致每次提交都全表扫 50k。
        if self
            .today_load_cache
            .as_ref()
            .is_none_or(|(generation, _)| *generation != self.snapshot_gen)
            && let Some(snapshot) = &self.snapshot
        {
            // 今日条由快照增量维护（装载初始化 + 写路径差量），不再全表重扫。
            let load = snapshot.today_load.clone();
            self.today_load_cache = Some((self.snapshot_gen, load));
        }
    }

    /// 重新汇总当前可见行（折叠/展开/重建后共用）：行 id/位置用于键盘导航，
    /// 并清理落在已隐藏行上的光标。
    fn sync_row_view(&mut self) {
        self.visible_tasks = 0;
        self.visible_done = 0;
        self.row_ids.clear();
        self.row_positions.clear();
        for (pos, row) in self.rows.iter().enumerate() {
            if let ListRow::Task(index) = row {
                self.visible_tasks += 1;
                if self.task_refs.get(*index).is_some_and(|task| task.done) {
                    self.visible_done += 1;
                }
                if let Some(task) = self.task_refs.get(*index) {
                    self.row_ids.push(task.id);
                    self.row_positions.push(pos);
                }
            }
        }
        if let Some(id) = self.cursor
            && !self.row_ids.contains(&id)
        {
            self.cursor = None;
        }
    }

    pub fn visible_task_count(&self) -> usize {
        self.visible_tasks
    }

    /// 当前快捷视图/项目/关键字/隐藏已完成过滤后的任务索引（不应用分组折叠）。
    ///
    /// 看板/日历/四象限/表格共用；`rebuild_rows` 已算好缓存，读取 O(1)。
    pub fn visible_task_indices(&self) -> &[usize] {
        &self.visible_indices
    }

    /// 行内项目解析（O(1)，走快照 project_index；已归档项目回落链式检索）。
    pub fn project_of(&self, id: i64) -> Option<&orbit_core::models::business::TodoProject> {
        let snapshot = self.snapshot.as_ref()?;
        if let Some(index) = snapshot.project_index.get(&id) {
            return snapshot.projects.get(*index);
        }
        snapshot
            .archived_projects
            .iter()
            .find(|project| project.id == id)
    }

    /// 行内提醒徽标数据（未来最近/全过期最早；完成实例不警示）。
    pub fn display_reminder(&self, id: i64, now: i64, done: bool) -> Option<(i64, bool)> {
        let rows = self.snapshot.as_ref()?.task_reminders.get(&id)?;
        logic::display_reminder(rows, now, done)
    }

    /// 表格可见索引（Rc 缓存）：同一 rows_gen 内逐帧共享，不重复复制 50k。
    pub fn visible_task_indices_rc(&self) -> std::rc::Rc<[usize]> {
        if self.table_indices_cache.borrow().0 == self.rows_gen {
            return self.table_indices_cache.borrow().1.clone();
        }
        let fresh: std::rc::Rc<[usize]> = self.visible_indices.clone().into();
        *self.table_indices_cache.borrow_mut() = (self.rows_gen, fresh.clone());
        fresh
    }

    /// 四象限分桶（缓存：按 rows_gen + 今日边界失效）。
    pub fn matrix_buckets(&self, today_end: i64) -> std::cell::Ref<'_, [Vec<usize>; 4]> {
        let fresh = {
            let cache = self.matrix_cache.borrow();
            cache.0 == self.rows_gen && cache.1 == today_end
        };
        if !fresh {
            let mut buckets: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for &idx in &self.visible_indices {
                let task = &self.task_refs[idx];
                if task.done {
                    continue;
                }
                let urgent = task.due.is_some_and(|due| due < today_end);
                let important = task.priority >= 3;
                buckets[match (urgent, important) {
                    (true, true) => 0,
                    (false, true) => 1,
                    (true, false) => 2,
                    (false, false) => 3,
                }]
                .push(idx);
            }
            *self.matrix_cache.borrow_mut() = (self.rows_gen, today_end, buckets);
        }
        std::cell::Ref::map(self.matrix_cache.borrow(), |cache| &cache.2)
    }

    /// 时间轴任务块（缓存：按 rows_gen + 时间窗失效；存 task_refs 下标）。
    fn ensure_timeline_cache(&self, anchor_ms: i64, range_end: i64) {
        let fresh = {
            let cache = self.timeline_cache.borrow();
            cache.0 == self.rows_gen && cache.1 == anchor_ms && cache.2 == range_end
        };
        if fresh {
            return;
        }
        let mut blocks: Vec<TimelineCacheEntry> = Vec::new();
        let mut by_day: std::collections::HashMap<i64, Vec<TimelineCacheEntry>> =
            std::collections::HashMap::new();
        // 时间轴覆盖当前作用域/工具栏筛选后的任务集（不跟快捷视图收窄）。
        for (idx, task) in self.task_refs.iter().enumerate() {
            if task.done {
                continue;
            }
            let Some(anchor_ts) = task.start.or(task.due) else {
                continue;
            };
            if anchor_ts < anchor_ms || anchor_ts >= range_end {
                continue;
            }
            let dt = chrono::Local
                .timestamp_millis_opt(anchor_ts)
                .single()
                .unwrap_or_else(chrono::Local::now);
            use chrono::Timelike;
            if task.start.is_none() && dt.hour() == 0 && dt.minute() == 0 {
                continue; // 纯日期档不进时间轴（在月/周视图看）。
            }
            let duration = task.duration_minutes.unwrap_or(30).max(15);
            let entry = (anchor_ts, duration, idx);
            blocks.push(entry);
            by_day
                .entry(logic::day_start(anchor_ts))
                .or_default()
                .push(entry);
        }
        // 每日本地时区桶一次排好；渲染每帧只按天取桶，不再 D×B 全扫 + 逐天重排。
        for list in by_day.values_mut() {
            list.sort_by_key(|(start_ms, _, _)| *start_ms);
        }
        *self.timeline_cache.borrow_mut() = (self.rows_gen, anchor_ms, range_end, blocks, by_day);
    }

    pub fn timeline_blocks(
        &self,
        anchor_ms: i64,
        range_end: i64,
    ) -> std::cell::Ref<'_, Vec<TimelineCacheEntry>> {
        self.ensure_timeline_cache(anchor_ms, range_end);
        std::cell::Ref::map(self.timeline_cache.borrow(), |cache| &cache.3)
    }

    /// 单个本地日的任务块（按起点升序；拖拽预览走全量 flat 路径）。
    pub fn timeline_day_blocks(
        &self,
        anchor_ms: i64,
        range_end: i64,
        day_start: i64,
    ) -> Vec<TimelineCacheEntry> {
        self.ensure_timeline_cache(anchor_ms, range_end);
        self.timeline_cache
            .borrow()
            .4
            .get(&day_start)
            .cloned()
            .unwrap_or_default()
    }

    /// 统计「逾期未完成」计数（缓存：按 rows_gen + 今日边界）。
    pub fn overdue_count(&self, today_end: i64) -> i64 {
        let fresh = {
            let cache = self.stats_overdue_cache.borrow();
            cache.0 == self.rows_gen && cache.1 == today_end
        };
        if !fresh {
            let count = self
                .task_refs
                .iter()
                .filter(|task| !task.done && task.due.is_some_and(|due| due < today_end))
                .count() as i64;
            *self.stats_overdue_cache.borrow_mut() = (self.rows_gen, today_end, count);
        }
        self.stats_overdue_cache.borrow().2
    }

    /// 列表键盘导航：j/k/↑↓/Home/End/PgUp/PgDn 移动光标并滚动到可视区。
    pub fn move_cursor(&mut self, delta: i32, tx: &mut rune::Tx) {
        if self.row_ids.is_empty() {
            return;
        }
        let current = self
            .cursor
            .and_then(|id| self.row_ids.iter().position(|candidate| *candidate == id))
            .unwrap_or(0);
        // 首次按键：向下从第一行开始，向上从最后一行开始。
        let next = if self.cursor.is_none() {
            if delta >= 0 {
                0
            } else {
                self.row_ids.len() - 1
            }
        } else {
            (current as i32 + delta).clamp(0, self.row_ids.len() as i32 - 1) as usize
        };
        let id = self.row_ids[next];
        self.cursor = Some(id);
        self.selected = Some(id);
        // 行高固定 30：位置表随 rebuild_rows 一次算好，O(1) 取行序。
        let y =
            self.row_positions.get(next).copied().unwrap_or(next) as f32 * theme::list_row_height();
        tx.scroll_to_y_f64("list-scroll", (y - 120.0).max(0.0) as f64);
    }

    /// Shift + 方向键：从锚点按可见行序扩选（多选模式自动开启）。
    pub fn move_cursor_shift(&mut self, delta: i32, tx: &mut rune::Tx) {
        if self.cursor_anchor.is_none() {
            self.cursor_anchor = self.cursor;
        }
        let anchor = self.cursor_anchor.or(self.cursor);
        self.move_cursor(delta, tx);
        let anchor = anchor.or(self.cursor);
        self.cursor_anchor = anchor;
        let Some(anchor) = anchor else {
            return;
        };
        let Some(start) = self.row_ids.iter().position(|id| *id == anchor) else {
            return;
        };
        let Some(end) = self
            .cursor
            .and_then(|id| self.row_ids.iter().position(|candidate| *candidate == id))
        else {
            return;
        };
        let (low, high) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        self.multi_mode = true;
        self.multi.clear();
        self.multi_anchor = None;
        for id in &self.row_ids[low..=high] {
            self.multi.insert(*id);
        }
    }

    /// Enter/Space：多选模式切换选中，否则打开详情。
    pub fn activate_cursor(&mut self) {
        let Some(id) = self.cursor.or(self.selected) else {
            return;
        };
        if self.multi_mode {
            self.toggle_multi(id);
        } else {
            self.open_detail(id);
        }
    }

    pub fn toggle_cursor_multi(&mut self) {
        if let Some(id) = self.cursor.or(self.selected) {
            self.toggle_multi(id);
        }
    }

    pub fn completed_in_view(&self) -> usize {
        self.visible_done
    }

    pub fn set_quick(&mut self, quick: QuickView) {
        self.page = Page::Todo;
        self.quick = quick;
        self.project_filter = None;
        self.project_scope = None;
        self.active_filter = None;
        self.rebuild_rows();
        self.persist_selection();
    }

    /// 侧栏选中项的持久化键（`quick:<key>` / `project:<id>` / `ungrouped`）。
    pub fn selection_key(&self) -> String {
        match self.project_filter {
            Some(Some(id)) => format!("project:{id}"),
            Some(None) => "ungrouped".to_string(),
            None => format!("quick:{}", self.quick.key()),
        }
    }

    /// 记住当前侧栏选中项：退出后重启回到对应位置。
    fn persist_selection(&self) {
        save_prefs(self);
    }

    /// 写入项目视图字段（不重建行表；调用方按需 rebuild_rows）。
    fn apply_project_filter_fields(&mut self, project: Option<i64>) {
        self.page = Page::Todo;
        self.project_filter = Some(project);
        self.project_scope = Some(match project {
            None => HashSet::new(),
            Some(root) => {
                // 项目作用域含全部后代（parent_uuid 链）。
                let projects = self
                    .snapshot
                    .as_ref()
                    .map(|snap| snap.projects.clone())
                    .unwrap_or_default();
                let mut scope = HashSet::from([root]);
                loop {
                    let mut changed = false;
                    for item in &projects {
                        let Some(parent_uuid) = item.parent_uuid.as_deref() else {
                            continue;
                        };
                        let Some(parent_id) = projects
                            .iter()
                            .find(|candidate| candidate.uuid == parent_uuid)
                            .map(|candidate| candidate.id)
                        else {
                            continue;
                        };
                        if scope.contains(&parent_id) && scope.insert(item.id) {
                            changed = true;
                        }
                    }
                    if !changed {
                        break;
                    }
                }
                scope
            }
        });
        self.quick = QuickView::All;
        self.active_filter = None;
    }

    pub fn set_project(&mut self, project: Option<i64>) {
        self.apply_project_filter_fields(project);
        self.rebuild_rows();
        self.persist_selection();
    }

    /// 首个快照到达后恢复上次选中的项目/快捷视图；项目已删除/归档回落全部任务。
    fn restore_pending_selection(&mut self) {
        let Some(raw) = self.pending_restore_selection.take() else {
            return;
        };
        let raw = raw.trim();
        if let Some(key) = raw.strip_prefix("quick:") {
            if let Some(quick) = QuickView::ALL.iter().find(|quick| quick.key() == key) {
                self.page = Page::Todo;
                self.quick = *quick;
                self.project_filter = None;
                self.project_scope = None;
                self.active_filter = None;
            }
            return;
        }
        if raw == "ungrouped" {
            self.apply_project_filter_fields(None);
            return;
        }
        let Some(id) = raw
            .strip_prefix("project:")
            .and_then(|value| value.parse::<i64>().ok())
        else {
            return;
        };
        let exists = self
            .snapshot
            .as_ref()
            .is_some_and(|snap| snap.projects.iter().any(|project| project.id == id));
        if exists {
            self.apply_project_filter_fields(Some(id));
        } else {
            self.page = Page::Todo;
            self.quick = QuickView::All;
            self.project_filter = None;
            self.project_scope = None;
            self.active_filter = None;
            self.persist_selection();
        }
    }

    pub fn toggle_group(&mut self, key: &str) {
        // 完成日头（Logbook）不是可折叠分组：旧设置里残留的 done-* 键也不得折叠。
        if key.starts_with("done-") {
            return;
        }
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_string());
        }
        if self.snapshot.is_some() {
            // 快路径：只重做折叠过滤，不重跑 build_rows 过滤/排序与描述扫描。
            self.rows = logic::apply_collapsed_ref(&self.flat_rows, &self.collapsed);
            self.rows_gen = self.rows_gen.wrapping_add(1);
            self.sync_row_view();
        }
        save_prefs(self);
    }

    // ── 数据动作 ────────────────────────────────────────────────────────────

    fn spawn(&self, fut: impl std::future::Future<Output = Msg> + Send + 'static) {
        if let (Some(rt), Some(tx), Some(w)) = (&self.rt, &self.tx, &self.waker) {
            service::kick(rt, tx, w, fut);
        }
    }

    /// 托盘「退出」：已就绪时先同步云端（15s 超时放行），遮罩由 `exit_sync` 驱动。
    pub fn start_exit_sync(&mut self) {
        if self.exit_sync {
            return;
        }
        let (Some(pool), Boot::Ready) = (self.pool.clone(), &self.boot) else {
            self.finish_exit_sync(Err("库未就绪，直接退出".to_string()));
            return;
        };
        self.exit_sync = true;
        // 退出后轮询守护消失：把未来 24h 提醒排进系统 Toast 调度器（失败静默）。
        if let Some(rt) = &self.rt {
            crate::scheduled_toast::schedule_all_on_quit(rt.handle(), &pool);
        }
        let data_dir = self.data_dir.clone();
        self.spawn(async move {
            let result = async {
                match service::sync_config_record(&pool).await? {
                    None => Ok("未配置云同步，跳过".to_string()),
                    Some(record) => {
                        let engine = service::sync_engine(&pool, &data_dir)?;
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(15),
                            service::run_sync(&engine, &record, &data_dir),
                        )
                        .await
                        {
                            Ok(result) => result,
                            Err(_) => Err("退出前同步超时（15s），放行退出".to_string()),
                        }
                    }
                }
            }
            .await;
            Msg::ExitSyncDone(result)
        });
    }

    /// 退出前同步收尾：无论成败都放行关闭（失败只留日志，不把退出卡死）。
    fn finish_exit_sync(&mut self, result: Result<String, String>) {
        match &result {
            Ok(message) => log::info!("[exit-sync] {message}"),
            Err(error) => log::warn!("[exit-sync] {error}"),
        }
        self.exit_sync = false;
        crate::ALLOW_CLOSE.store(true, Ordering::SeqCst);
        if let Some(window) = crate::WINDOW.get() {
            window.close();
        }
    }

    /// 装入快照并推进代际（派生缓存由此失效）。
    fn install_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = Some(snapshot);
        // 首个快照到达后恢复上次选中的项目/快捷视图（项目已删/归档则回落全部任务）。
        self.restore_pending_selection();
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_needs_full = true;
        self.base_dirty_ids.clear();
        self.count_dirty.clear();
        // 整快照替换后旧统计聚合与索引失效（统计页打开时由消息入口补拉）。
        if self.stats_data.is_some() || self.stats_index.is_some() {
            self.stats_data = None;
            self.stats_index = None;
            self.stats_gen = self.stats_gen.wrapping_add(1);
        }
    }

    /// 项目域写路径（局部 patch）：写成功后只重载项目列表/归档/待回顾，不重拉全部任务。
    /// 与 `spawn_write` 共用写序号：并发写里只有最后一次能局部收敛，其余合并重载。
    fn spawn_write_projects<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 5.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    match service::load_project_patch(&pool).await {
                        Ok(patch) => Msg::ProjectsPatched(Box::new(patch)),
                        Err(e) => Msg::Error(e),
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 不改变首屏快照的写路径（回收站彻底删除等）：只释放忙态与自写事件覆盖窗。
    fn spawn_quiet_write<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    Msg::WriteFinished
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 单任务写路径（局部 patch）：写成功后只重载该任务详情包 → 局部更新快照任务行
    /// 与投影，不再整量 `load_snapshot`（收藏/我的一天/改期/优先级/项目/文本/完成
    /// 非重复任务/提醒/评论/单任务标签等不新增任务行也不派生下一期的写）。
    ///
    /// 与 `spawn_write` 共用写序号：并发写里只有最后一次能局部收敛，其余返回
    /// `ReloadNeeded` 触发一次合并整量 reload，避免旧写覆盖新值。
    fn spawn_task_patch<F>(&mut self, task_id: i64, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        // 改后即同步：写成功后 2s 静默窗到期再推一次（连续编辑合并成一次上传）。
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        let detail_active = self.detail_open && self.selected == Some(task_id);
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    match service::load_detail(&pool, task_id).await {
                        Ok(data) => {
                            if detail_active {
                                Msg::DetailPatched(Box::new(data))
                            } else {
                                Msg::TaskPatched(Box::new(data))
                            }
                        }
                        Err(e) => Msg::Error(e),
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 批量单任务写路径（局部 patch）：写成功后只重载这些任务的详情包 → 原地更新
    /// 快照行与投影（批量字段写/拖拽/周回顾顺延/排程等不新增任务行也不派生下一期的写）。
    ///
    /// 与 `spawn_write` 共用写序号：并发写里只有最后一次能局部收敛，其余返回
    /// `ReloadNeeded` 触发一次合并整量 reload，避免旧写覆盖新值。
    fn spawn_tasks_patch<F>(&mut self, task_ids: Vec<i64>, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let mut details = Vec::with_capacity(task_ids.len());
                    for id in task_ids {
                        match service::load_detail(&pool, id).await {
                            Ok(data) => details.push(data),
                            Err(e) => return Msg::Error(e),
                        }
                    }
                    Msg::TasksPatched(details)
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 完成任务写路径（局部 patch）：写成功后装载完成实例与可选下一期详情包，
    /// 状态层一次 patch + upsert 收敛快照（重复任务完成不再整量 reload）。
    fn spawn_task_complete<F>(&mut self, task_id: i64, toast_next: bool, fut: F)
    where
        F: std::future::Future<Output = Result<Option<i64>, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(next_id) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let detail = match service::load_detail(&pool, task_id).await {
                        Ok(data) => data,
                        Err(e) => return Msg::Error(e),
                    };
                    let next = match next_id {
                        Some(id) => match service::load_detail(&pool, id).await {
                            Ok(data) => Some(Box::new(data)),
                            Err(e) => return Msg::Error(e),
                        },
                        None => None,
                    };
                    let next_due = next
                        .as_ref()
                        .and_then(|data| data.detail.as_ref())
                        .and_then(|detail| detail.task.due_date);
                    Msg::TaskCompleted {
                        detail: Box::new(detail),
                        next,
                        next_due,
                        next_instance: next_id,
                        toast_next,
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 批量完成写路径（局部 patch）：写成功后装载全部完成实例与派生下一期详情包，
    /// 状态层合并收敛快照，不再整量 reload。
    fn spawn_batch_complete<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<Vec<(i64, Option<i64>)>, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(items) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let mut completed = Vec::with_capacity(items.len());
                    let mut created = Vec::new();
                    for (task_id, next) in &items {
                        match service::load_detail(&pool, *task_id).await {
                            Ok(data) => completed.push(data),
                            Err(e) => return Msg::Error(e),
                        }
                        if let Some(next_id) = next {
                            match service::load_detail(&pool, *next_id).await {
                                Ok(data) => created.push(data),
                                Err(e) => return Msg::Error(e),
                            }
                        }
                    }
                    Msg::BatchCompleted {
                        items,
                        completed,
                        created,
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 完成撤销写路径（局部 patch）：写成功后只装载恢复的任务详情并摘除派生下一期。
    fn spawn_completion_undo<F>(&mut self, restored_ids: Vec<i64>, removed_ids: Vec<i64>, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let mut restored = Vec::with_capacity(restored_ids.len());
                    for id in restored_ids {
                        match service::load_detail(&pool, id).await {
                            Ok(data) => restored.push(data),
                            Err(_) => return Msg::ReloadNeeded,
                        }
                    }
                    Msg::CompletionUndone {
                        restored,
                        removed: removed_ids,
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 新建多任务写路径（局部 patch）：写成功返回新任务 id 列表，装载详情包后
    /// 批量 upsert 回快照（完成态重复任务 = 完成实例 + 派生下一期）。
    fn spawn_tasks_create<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<Vec<i64>, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(ids) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let mut details = Vec::with_capacity(ids.len());
                    for id in ids {
                        match service::load_detail(&pool, id).await {
                            Ok(data) => details.push(data),
                            Err(e) => return Msg::Error(e),
                        }
                    }
                    Msg::TasksCreated(details)
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 新建任务写路径（局部 patch）：写成功返回新任务 id，只装载该任务详情包 →
    /// 插入快照任务行并重建 id 索引；并发写序号校验同 `spawn_task_patch`。
    fn spawn_task_create<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<i64, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(task_id) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    match service::load_detail(&pool, task_id).await {
                        Ok(data) => Msg::TaskCreated(Box::new(data)),
                        Err(e) => Msg::Error(e),
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 新建任务并可能新建项目/标签的局部 patch：写成功返回新任务 id，随后装载该任务
    /// 详情包，并按需重载项目/标签实体域；状态层一次性应用，不重拉全部任务。
    fn spawn_task_create_with_meta<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<i64, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(task_id) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let detail = match service::load_detail(&pool, task_id).await {
                        Ok(data) => data,
                        Err(e) => return Msg::Error(e),
                    };
                    let project_patch = match service::load_project_patch(&pool).await {
                        Ok(patch) => Some(Box::new(patch)),
                        Err(e) => return Msg::Error(e),
                    };
                    let labels = match service::load_labels(&pool).await {
                        Ok(labels) => Some(labels),
                        Err(e) => return Msg::Error(e),
                    };
                    Msg::TaskCreatedWithMeta {
                        detail: Box::new(detail),
                        project_patch,
                        labels,
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 删除/批量删除写路径（局部 patch）：写成功从快照摘除这些任务行并清理投影；
    /// 并发写非最后一次返回 `ReloadNeeded` 回落整量 reload。
    fn spawn_task_remove<F>(&mut self, ids: Vec<i64>, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    Msg::TasksRemoved(ids)
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 恢复/撤销删除写路径（局部 patch）：写成功后只装载该任务详情包并 upsert 回快照。
    fn spawn_task_restore<F>(&mut self, task_id: i64, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    match service::load_detail(&pool, task_id).await {
                        Ok(data) => Msg::TaskCreated(Box::new(data)),
                        Err(e) => Msg::Error(e),
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 批量恢复/批量撤销删除写路径（局部 patch）：写成功后只装载这些任务详情包并
    /// 批量 upsert 回快照；任一详情缺失由状态层回落整量 reload。
    fn spawn_tasks_restore<F>(&mut self, task_ids: Vec<i64>, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    if generation.load(Ordering::SeqCst) != seq {
                        return Msg::ReloadNeeded;
                    }
                    let mut details = Vec::with_capacity(task_ids.len());
                    for id in task_ids {
                        match service::load_detail(&pool, id).await {
                            Ok(data) => details.push(data),
                            Err(e) => return Msg::Error(e),
                        }
                    }
                    Msg::TasksCreated(details)
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 批量复制写路径：逐条复用 core 复制（字段/子任务克隆、完成态重置），全部
    /// 成功后一次装载详情包并 upsert 回快照；并发写序号校验同批量恢复。
    fn spawn_tasks_duplicate(&mut self, source_ids: Vec<i64>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.sync_on_change
            && self
                .settings_data
                .as_ref()
                .is_some_and(|data| data.sync_config.is_some())
        {
            self.sync_change_at = Some(self.anim_t + 2.0);
        }
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        let seq = self.write_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let generation = self.write_gen.clone();
        service::kick(&rt, &tx, &w, async move {
            let mut created = Vec::with_capacity(source_ids.len());
            for id in source_ids {
                match service::duplicate_task(&pool, id).await {
                    Ok(new_id) => created.push(new_id),
                    Err(e) => return Msg::Error(e),
                }
            }
            if generation.load(Ordering::SeqCst) != seq {
                return Msg::ReloadNeeded;
            }
            let mut details = Vec::with_capacity(created.len());
            for id in created {
                match service::load_detail(&pool, id).await {
                    Ok(data) => details.push(data),
                    Err(e) => return Msg::Error(e),
                }
            }
            Msg::TasksCreated(details)
        });
    }

    fn task(&self, id: i64) -> Option<&orbit_core::models::business::TodoTaskListItem> {
        let snapshot = self.snapshot.as_ref()?;
        snapshot
            .task_by_id
            .get(&id)
            .and_then(|index| snapshot.tasks.get(*index))
    }

    fn task_mut(&mut self, id: i64) -> Option<&mut orbit_core::models::business::TodoTaskListItem> {
        let index = *self.snapshot.as_ref()?.task_by_id.get(&id)?;
        let old_fact = logic::TaskCountFact::of(self.snapshot.as_ref()?.tasks.get(index)?);
        // 乐观字段写不改走 Snapshot patch：记录旧事实与脏行，rebuild_rows 入口按差量结算。
        self.count_dirty.push((id, old_fact));
        self.base_dirty_ids.push(id);
        // 原地改快照（乐观 patch）后基线行必须重建成新内容，且今日条/关联索引/
        // 命令面板最近任务等按 snapshot_gen 缓存的派生数据同步失效。
        self.base_gen = u64::MAX;
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.snapshot.as_mut()?.tasks.get_mut(index)
    }

    pub fn toggle_complete(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let done = self.task(id).map(|t| t.done != 0).unwrap_or(false);
        // 重复任务完成可能派生下一期新任务行（需整量快照）；非重复任务走局部 patch。
        let repeating = self.task(id).is_some_and(|t| t.repeat_mode != 0);
        let previous_done_at = self.task(id).and_then(|t| t.done_at);
        self.push_field_undo(FieldUndo::Done {
            task_id: id,
            previous_done: done,
            previous_done_at,
            next_instance: None,
        });
        if let Some(task) = self.task_mut(id) {
            task.done = if done { 0 } else { 1 };
            task.done_at = if done {
                None
            } else {
                Some(chrono::Local::now().timestamp_millis())
            };
        }
        if done {
            if self.recent_completion.is_some_and(|(cid, _)| cid == id) {
                self.recent_completion = None;
            }
        } else if !self.reduced_motion.get() {
            self.recent_completion = Some((id, self.anim_t));
        }
        self.rebuild_rows();
        if done {
            self.spawn_task_patch(id, async move { service::uncomplete(&pool, id).await });
        } else if repeating {
            self.spawn_task_complete(id, true, async move {
                service::complete_with_next(&pool, id)
                    .await
                    .map(|(_, next)| next)
            });
        } else {
            self.spawn_task_patch(id, async move { service::complete(&pool, id).await });
        }
    }

    pub fn toggle_favorite(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let next = self.task(id).map(|t| t.is_favorite == 0).unwrap_or(true);
        self.push_field_undo(FieldUndo::Favorite {
            task_id: id,
            previous: !next,
        });
        if let Some(task) = self.task_mut(id) {
            task.is_favorite = if next { 1 } else { 0 };
        }
        self.rebuild_rows();
        self.spawn_task_patch(
            id,
            async move { service::set_favorite(&pool, id, next).await },
        );
    }

    pub fn toggle_my_day(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let today = logic::local_today_zero();
        let previous = self.task(id).and_then(|t| t.my_day_date);
        let next = previous != Some(today);
        self.push_field_undo(FieldUndo::MyDay {
            task_id: id,
            previous,
        });
        if let Some(task) = self.task_mut(id) {
            task.my_day_date = if next { Some(today) } else { None };
        }
        self.rebuild_rows();
        self.spawn_task_patch(
            id,
            async move { service::set_my_day(&pool, id, next).await },
        );
    }

    pub fn delete_task(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(task) = self.task(id) {
            self.last_deleted = Some((id, task.title.clone()));
        }
        if self.selected == Some(id) {
            self.selected = None;
            self.detail_open = false;
        }
        self.spawn_task_remove(
            vec![id],
            async move { service::delete_task(&pool, id).await },
        );
    }

    /// 右键「设置提醒」：预填任务截止（未过）或一小时后，避让已过时刻。
    pub fn open_quick_reminder(&mut self, id: i64) {
        let Some(task) = self.task(id) else {
            return;
        };
        let now = logic::now_ms();
        let at = task
            .due_date
            .filter(|due| *due > now)
            .unwrap_or(now + 3_600_000);
        let title = task.title.clone();
        self.quick_reminder = Some(QuickReminder {
            task_id: id,
            title,
            input: TextEdit::new(logic::format_local_datetime(at)),
            error: None,
        });
    }

    pub fn close_quick_reminder(&mut self) {
        self.quick_reminder = None;
    }

    /// 保存「设置提醒」：格式/过期在弹层内报错（不关窗不留假成功态）。
    pub fn save_quick_reminder(&mut self) {
        let Some(editor) = &self.quick_reminder else {
            return;
        };
        let raw = editor.input.text.trim().to_string();
        let Some(remind_at) = logic::parse_local_datetime(&raw) else {
            self.set_quick_reminder_error(Some("时间格式不正确（YYYY-MM-DD HH:mm）".to_string()));
            return;
        };
        if remind_at <= logic::now_ms() {
            self.set_quick_reminder_error(Some("提醒时间已过，请选更晚的".to_string()));
            return;
        }
        let task_id = editor.task_id;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.quick_reminder = None;
        self.spawn_task_patch(task_id, async move {
            service::create_reminder(&pool, task_id, remind_at).await
        });
        self.push_toast("提醒已创建", None, ToastKind::Success);
    }

    fn set_quick_reminder_error(&mut self, error: Option<String>) {
        if let Some(editor) = self.quick_reminder.as_mut() {
            editor.error = error;
        }
    }

    /// 右键「添加评论」：空白草稿不提交；失败保留弹层。
    pub fn open_quick_comment(&mut self, id: i64) {
        let Some(task) = self.task(id) else {
            return;
        };
        let title = task.title.clone();
        self.quick_comment = Some(QuickComment {
            task_id: id,
            title,
            input: TextEdit::new(""),
        });
    }

    pub fn close_quick_comment(&mut self) {
        self.quick_comment = None;
    }

    pub fn save_quick_comment(&mut self) {
        let Some(editor) = &self.quick_comment else {
            return;
        };
        let content = editor.input.text.trim().to_string();
        if content.is_empty() {
            return;
        }
        let task_id = editor.task_id;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.quick_comment = None;
        self.spawn_task_patch(task_id, async move {
            service::create_comment(&pool, task_id, content).await
        });
        self.push_toast("评论已添加", None, ToastKind::Success);
    }

    /// 详情删除二次确认（Tauri AlertDialog 同口径；确认后 5s 内可撤销）。
    pub fn open_detail_delete(&mut self) {
        self.detail_delete_open = true;
    }

    pub fn close_detail_delete(&mut self) {
        self.detail_delete_open = false;
    }

    pub fn confirm_detail_delete(&mut self) {
        self.detail_delete_open = false;
        if let Some(id) = self.selected {
            self.delete_task(id);
        }
    }

    pub fn set_priority(&mut self, id: i64, priority: i32) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).map(|t| t.priority).unwrap_or(0);
        self.push_field_undo(FieldUndo::Priority {
            task_id: id,
            previous,
        });
        if let Some(task) = self.task_mut(id) {
            task.priority = priority;
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move {
            service::set_priority(&pool, id, priority).await
        });
    }

    pub fn set_due(&mut self, id: i64, due: Option<i64>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).and_then(|t| t.due_date);
        self.push_field_undo(FieldUndo::Due {
            task_id: id,
            previous,
        });
        if let Some(task) = self.task_mut(id) {
            task.due_date = due;
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move { service::set_due(&pool, id, due).await });
    }

    /// 设开始日期（日历「按开始」口径的拖拽/新建走此入口）。
    pub fn set_start(&mut self, id: i64, start: Option<i64>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).and_then(|t| t.start_date);
        self.push_field_undo(FieldUndo::Start {
            task_id: id,
            previous,
        });
        if let Some(task) = self.task_mut(id) {
            task.start_date = start;
        }
        self.rebuild_rows();
        self.spawn_task_patch(
            id,
            async move { service::set_start(&pool, id, start).await },
        );
    }

    /// 逾期分组「顺延」菜单：今天 / 明天两档（GPUI `group_rollover` 同口径）。
    pub fn open_rollover_menu(&mut self, tx: &mut rune::Tx) {
        let menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("rollover:today", "顺延到今天"))
            .item(rune::PopupItem::new("rollover:tomorrow", "顺延到明天"));
        tx.popup_menu(
            menu,
            "group-rollover",
            |s: &mut State, picked, _| match picked {
                Some("rollover:today") => s.rollover_overdue(true),
                Some("rollover:tomorrow") => s.rollover_overdue(false),
                _ => {}
            },
        );
    }

    /// 把当前列表「已逾期」分组内的任务截止时刻改到今/明 18:00（点选即执行，
    /// 不折叠分组）；本地行先 patch 再单飞 reload，写库逐条走 core。
    pub fn rollover_overdue(&mut self, today: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let ids = logic::overdue_group_ids(&self.rows, &self.task_refs);
        if ids.is_empty() {
            return;
        }
        let due = logic::due_at_local(if today { 0 } else { 1 }, 18);
        for id in &ids {
            if let Some(task) = self.task_mut(*id) {
                task.due_date = Some(due);
            }
        }
        self.rebuild_rows();
        let label = if today { "今天" } else { "明天" };
        self.push_toast(
            format!("已把 {} 条顺延到{}", ids.len(), label),
            None,
            ToastKind::Success,
        );
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                service::set_due(&pool, id, Some(due)).await?;
            }
            Ok(())
        });
    }

    /// 打开日期选择器；`initial` 为空时默认今天 18:00（GPUI `DatePicker::open`）。
    pub fn open_date_picker(&mut self, target: DateTarget, initial: Option<i64>) {
        let now = logic::now_ms();
        let day = initial
            .map(logic::day_start)
            .unwrap_or_else(|| logic::day_start(now));
        let (hour, minute) = initial
            .and_then(|ms| Local.timestamp_millis_opt(ms).single())
            .map(|dt| (dt.hour(), dt.minute()))
            .unwrap_or((18, 0));
        self.date_picker = DatePickerState {
            open: true,
            target,
            month: logic::month_start_ms(day),
            day,
            hour,
            minute,
            hour_text: TextEdit::new(format!("{hour:02}")),
            minute_text: TextEdit::new(format!("{minute:02}")),
        };
    }

    /// 时/分输入变更：合法值就地收敛到 0–23 / 0–59；空或非数字保持原档位。
    pub fn date_picker_hour_typed(&mut self) {
        let raw = self.date_picker.hour_text.text.trim().to_string();
        if let Ok(value) = raw.parse::<u32>() {
            self.date_picker.hour = value.min(23);
        }
    }

    pub fn date_picker_minute_typed(&mut self) {
        let raw = self.date_picker.minute_text.text.trim().to_string();
        if let Ok(value) = raw.parse::<u32>() {
            self.date_picker.minute = value.min(59);
        }
    }

    /// 提交/失焦时把输入规整为两位（非法输入回落到当前档位）。
    pub fn date_picker_sync_time_text(&mut self) {
        let hour = self.date_picker.hour;
        let minute = self.date_picker.minute;
        self.date_picker.hour_text = TextEdit::new(format!("{hour:02}"));
        self.date_picker.minute_text = TextEdit::new(format!("{minute:02}"));
    }

    pub fn date_picker_close(&mut self) {
        self.date_picker.open = false;
    }

    pub fn date_picker_shift_month(&mut self, delta: i32) {
        self.date_picker.month = logic::shift_month_ms(self.date_picker.month, delta);
    }

    pub fn date_picker_select(&mut self, day: i64) {
        self.date_picker.day = logic::day_start(day);
    }

    pub fn date_picker_today(&mut self) {
        let today = logic::day_start(logic::now_ms());
        self.date_picker.day = today;
        self.date_picker.month = logic::month_start_ms(today);
    }

    pub fn date_picker_hour(&mut self, delta: i32) {
        self.date_picker.hour = (self.date_picker.hour as i32 + delta).rem_euclid(24) as u32;
        self.date_picker.hour_text = TextEdit::new(format!("{:02}", self.date_picker.hour));
    }

    /// 分钟步进 15 分钟（GPUI 同档）。
    pub fn date_picker_minute(&mut self, delta: i32) {
        self.date_picker.minute = (self.date_picker.minute as i32 + delta).rem_euclid(60) as u32;
        self.date_picker.minute_text = TextEdit::new(format!("{:02}", self.date_picker.minute));
    }

    pub fn date_picker_confirm(&mut self) {
        let picker = self.date_picker.clone();
        let Some(value) = logic::picker_value(picker.day, picker.hour, picker.minute) else {
            self.date_picker.open = false;
            return;
        };
        self.date_picker.open = false;
        match picker.target {
            DateTarget::DetailDue => {
                if let Some(id) = self.selected {
                    self.set_due(id, Some(value));
                }
            }
            DateTarget::DetailStart => {
                self.start_input = TextEdit::new(logic::format_local_datetime(value));
                self.set_start_from_input();
            }
            DateTarget::CreateDue => {
                self.create_due = TextEdit::new(logic::format_local_datetime(value));
            }
            DateTarget::CreateStart => {
                self.create_start = TextEdit::new(logic::format_local_datetime(value));
            }
            DateTarget::CreateReminder => {
                self.create_reminder = Some(value);
            }
            DateTarget::QuickAdd => {
                self.qa_due = Some(value);
                self.qa_dismissed.remove(&format!("due:{value}"));
            }
            DateTarget::QaReminder => {
                self.qa_reminder = Some(value);
                self.qa_dismissed.remove(&format!("reminder:{value}"));
            }
            DateTarget::QuickReminder => {
                if let Some(editor) = self.quick_reminder.as_mut() {
                    editor.input = TextEdit::new(logic::format_local_datetime(value));
                    editor.error = None;
                }
            }
            DateTarget::FilterDueFrom
            | DateTarget::FilterDueUntil
            | DateTarget::FilterCreatedFrom
            | DateTarget::FilterDoneFrom => {
                self.set_filter_date(picker.target, Some(picker.day));
            }
        }
    }

    pub fn date_picker_clear(&mut self) {
        let target = self.date_picker.target;
        self.date_picker.open = false;
        match target {
            DateTarget::DetailDue => {
                if let Some(id) = self.selected {
                    self.set_due(id, None);
                }
            }
            DateTarget::DetailStart => {
                self.start_input = TextEdit::new("");
                self.set_start_from_input();
            }
            DateTarget::CreateDue => self.create_due = TextEdit::new(""),
            DateTarget::CreateStart => self.create_start = TextEdit::new(""),
            DateTarget::CreateReminder => self.create_reminder = None,
            DateTarget::QuickAdd => self.qa_due = None,
            DateTarget::QaReminder => self.qa_reminder = None,
            DateTarget::QuickReminder => {
                if let Some(editor) = self.quick_reminder.as_mut() {
                    editor.input = TextEdit::new("");
                }
            }
            DateTarget::FilterDueFrom
            | DateTarget::FilterDueUntil
            | DateTarget::FilterCreatedFrom
            | DateTarget::FilterDoneFrom => self.set_filter_date(target, None),
        }
    }

    /// 完整新建抽屉：所有视图共用（Ctrl+N / 动作行「新建」）。
    ///
    /// 视图默认（Tauri `openCreateForm` 同口径）：今日/近 7 天截止归一 18:00、
    /// 「我的一天」打当天标记、日历页取选中日为开始日期；其余留空。
    /// 快速添加快捷弹层（应用内菜单 / 日期选择器）是否打开：打开期间悬浮条不回收。
    pub fn quick_add_popup_open(&self) -> bool {
        self.popup.is_some()
            || (self.date_picker.open
                && matches!(
                    self.date_picker.target,
                    DateTarget::QuickAdd | DateTarget::QaReminder
                ))
    }

    /// 当前快加输入状态是否应展开为 400 宽输入条。
    pub fn quick_add_expanded(&self) -> bool {
        quick_add_floating_expanded(
            self.quick_add_hovered,
            !self.quick_add.text.trim().is_empty(),
            self.quick_add_focused,
            self.quick_add_popup_open(),
        )
    }

    /// 快速添加统一入口：待办页所有视图聚焦底部悬浮快加输入框；其余页面直接开新建抽屉。
    ///
    /// 命令面板 / 托盘 / 全局热键 / 页头「更多」共用。
    pub fn open_quick_add(&mut self, tx: &mut rune::Tx) {
        if self.page == Page::Todo {
            self.quick_add_focused = true;
            tx.focus("quick-add-input", false);
            tx.request_poll();
        } else {
            self.open_create(tx);
        }
    }

    pub fn open_create(&mut self, tx: &mut rune::Tx) {
        self.create_title = TextEdit::new("");
        self.create_desc = TextEdit::new("");
        self.create_due = TextEdit::new("");
        self.create_priority = 0;
        self.create_project = self.project_filter.flatten();
        self.create_labels.clear();
        self.create_label_input = TextEdit::new("");
        self.create_repeat = logic::RepeatDraft::default();
        self.create_repeat_open = false;
        self.create_subtasks = TextEdit::new("");
        self.create_status = 0;
        // 与 Tauri create drawer 同口径：开始日期默认今天（日历按开始口径/右键日期可改写）。
        self.create_start = TextEdit::new(logic::format_local_date(logic::local_today_zero()));
        self.create_duration = TextEdit::new("");
        self.create_my_day = false;
        self.create_favorite = false;
        self.create_reminder = None;
        self.create_reminder_constant = false;
        self.create_reminder_interval_min = self.constant_interval_default_min;
        if self.view_mode == ViewMode::Calendar {
            if let Some(day) = self.calendar_selected_day {
                self.create_start = TextEdit::new(logic::format_local_date(day));
            }
        } else {
            // 与 Tauri view-create-defaults 同口径：今天/计划内 18:00、近7天
            // 周五 18:00（周末→周日）、我的一天/收藏静默标记。
            let defaults = logic::view_create_defaults(self.quick, logic::local_today_zero());
            if let Some(due) = defaults.due {
                self.create_due = TextEdit::new(logic::format_local_datetime(due));
            }
            self.create_my_day = defaults.my_day.is_some();
            self.create_favorite = defaults.favorite;
        }
        self.create_initial_due = self.create_due.text.clone();
        self.create_initial_start = self.create_start.text.clone();
        self.create_initial_duration = self.create_duration.text.clone();
        self.create_open = true;
        self.create_discard = false;
        tx.focus("create-title", false);
        tx.request_poll();
    }

    /// 日历日期格右键新建（Tauri `openCreateFormOnDate` 同口径）：
    /// 预填字段跟随日历当前口径（按截止看 → 截止 18:00；按开始看 → 开始日期）。
    pub fn open_create_on_date(&mut self, day_ms: i64, tx: &mut rune::Tx) {
        self.calendar_selected_day = Some(day_ms);
        self.open_create(tx);
        let date = logic::format_local_date(day_ms);
        if self.calendar_date_field == 1 {
            self.create_start = TextEdit::new(date);
        } else {
            self.create_due = TextEdit::new(format!("{date} 18:00"));
        }
        self.create_initial_due = self.create_due.text.clone();
        self.create_initial_start = self.create_start.text.clone();
    }

    /// 关闭新建抽屉：有草稿时先弹「放弃草稿」确认（Tauri 同口径）。
    pub fn close_create(&mut self) {
        if self.create_dirty() {
            self.create_discard = true;
            return;
        }
        self.create_open = false;
        self.create_discard = false;
    }

    /// 草稿判脏：任一用户可填字段非默认即算（标题/描述/日期/优先级/标签/提醒/重复/子任务等）。
    pub fn create_dirty(&self) -> bool {
        !self.create_title.text.trim().is_empty()
            || !self.create_desc.text.trim().is_empty()
            || (self.create_due.text != self.create_initial_due
                && !self.create_due.text.trim().is_empty())
            || (self.create_start.text != self.create_initial_start
                && !self.create_start.text.trim().is_empty())
            || (self.create_duration.text != self.create_initial_duration
                && !self.create_duration.text.trim().is_empty())
            || !self.create_subtasks.text.trim().is_empty()
            || self.create_priority != 0
            || self.create_status != 0
            || self.create_repeat != logic::RepeatDraft::default()
            || self.create_my_day
            || self.create_reminder.is_some()
            || !self.create_labels.is_empty()
    }

    pub fn keep_create(&mut self) {
        self.create_discard = false;
    }

    pub fn discard_create(&mut self) {
        self.create_discard = false;
        self.create_open = false;
    }

    pub fn toggle_create_label(&mut self, id: i64) {
        if !self.create_labels.remove(&id) {
            self.create_labels.insert(id);
        }
    }

    /// 新建抽屉内联新建标签：空名忽略；同名标签直接选中；否则落库并以调色板色创建，
    /// 写成功后回填标签表并自动勾选（与详情内联新建同口径，不退出新建抽屉）。
    pub fn create_label_inline(&mut self) {
        let title = self.create_label_input.text.trim().to_string();
        if title.is_empty() {
            return;
        }
        self.create_label_input = TextEdit::new("");
        if let Some(existing) = self.snapshot.as_ref().and_then(|snap| {
            snap.labels
                .iter()
                .find(|label| label.title.eq_ignore_ascii_case(&title))
        }) {
            self.create_labels.insert(existing.id);
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        let palette = ["#3b82f6", "#f59e0b", "#ef4444", "#10b981", "#8b5cf6"];
        let index = self
            .snapshot
            .as_ref()
            .map(|snap| snap.labels.len())
            .unwrap_or(0)
            % palette.len();
        let color = palette[index].to_string();
        service::kick(&rt, &tx, &w, async move {
            let result = async {
                let id = service::create_label(&pool, title, Some(color)).await?;
                let labels = service::load_labels(&pool).await?;
                Ok((id, labels))
            }
            .await;
            Msg::InlineLabelDone(result)
        });
    }

    pub fn submit_create(&mut self) {
        let title = self.create_title.text.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let description = self.create_desc.text.trim().to_string();
        let due = logic::parse_local_datetime(self.create_due.text.trim());
        let start = logic::parse_local_datetime(self.create_start.text.trim());
        let duration = self
            .create_duration
            .text
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|minutes| *minutes > 0);
        let status = match self.create_status {
            1 => "doing",
            2 => "done",
            _ => "pending",
        };
        let done = self.create_status == 2;
        // 完成态由 core 完成引擎派生（重复任务要推进下一期、done_at/状态联动），
        // 不能在建单时直接写 done=1：先按 pending 建，再调 complete（Tauri 同口径）。
        let create_status = if done { "pending" } else { status };
        let my_day = self
            .create_my_day
            .then(|| logic::day_start(logic::local_today_zero()));
        let remind_at = self.create_reminder;
        let reminder_constant = self.create_reminder_constant;
        let reminder_interval_min = self.create_reminder_interval_min;
        // UI 六档 → core 五模式（工作日 = 每周 + 工作日掩码；月第 N 个周X 收窄单 bit）。
        let repeat = self.create_repeat.columns();
        let labels: Vec<i64> = self.create_labels.iter().copied().collect();
        let subtasks: Vec<String> = self
            .create_subtasks
            .text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        let input = orbit_core::models::business::TodoTaskCreateInput {
            title,
            description: (!description.is_empty()).then_some(description),
            project_id: self.create_project,
            priority: Some(self.create_priority.clamp(0, 5)),
            status: Some(create_status.to_string()),
            done: None,
            done_at: None,
            due_date: due,
            start_date: start,
            repeat_mode: Some(repeat.mode),
            repeat_after: Some(repeat.after),
            repeat_weekdays: Some(repeat.weekdays),
            repeat_end_type: Some(repeat.end_type),
            repeat_end_param: Some(repeat.end_param),
            repeat_from_done: Some(repeat.from_done),
            repeat_month_mode: Some(repeat.month_mode),
            repeat_nth_week: Some(repeat.nth_week),
            duration_minutes: duration,
            my_day_date: my_day,
            is_favorite: Some(i32::from(self.create_favorite)),
            ..Default::default()
        };
        self.create_open = false;
        self.create_title = TextEdit::new("");
        self.create_subtasks = TextEdit::new("");
        // 重复任务以完成态创建会由 core 派生下一期任务行，局部 patch 无法收敛，仍走整量 reload。
        if done && repeat.mode != 0 {
            self.spawn_tasks_create(async move {
                let id = service::create_task_input(&pool, input).await?;
                for label in labels {
                    service::toggle_task_label(&pool, id, label, false).await?;
                }
                for subtask in subtasks {
                    service::create_subtask(&pool, id, subtask).await?;
                }
                if let Some(at) = remind_at {
                    service::create_reminder_full(
                        &pool,
                        id,
                        at,
                        reminder_constant,
                        reminder_interval_min,
                    )
                    .await?;
                }
                let (_, next) = service::complete_with_next(&pool, id).await?;
                let mut ids = vec![id];
                if let Some(next_id) = next {
                    ids.push(next_id);
                }
                Ok(ids)
            });
        } else {
            self.spawn_task_create(async move {
                let id = service::create_task_input(&pool, input).await?;
                for label in labels {
                    service::toggle_task_label(&pool, id, label, false).await?;
                }
                for subtask in subtasks {
                    service::create_subtask(&pool, id, subtask).await?;
                }
                if let Some(at) = remind_at {
                    service::create_reminder_full(
                        &pool,
                        id,
                        at,
                        reminder_constant,
                        reminder_interval_min,
                    )
                    .await?;
                }
                if done {
                    service::complete(&pool, id).await?;
                }
                Ok(id)
            });
        }
    }

    /// 新建抽屉提醒档位：不提醒 / 相对截止（结束时、当天 09:00、前 1h·30m·15m）/
    /// 1 小时后 / 明天 9:00；持续提醒作为独立开关随行保留（与详情相对档同源）。
    pub fn open_create_reminder_menu(&mut self, tx: &mut rune::Tx) {
        let due = logic::parse_local_datetime(self.create_due.text.trim());
        let start = logic::parse_local_datetime(self.create_start.text.trim());
        let duration = self
            .create_duration
            .text
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|minutes| *minutes > 0);
        let now = logic::now_ms();
        let mut menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("reminder:none", "不提醒").checked(self.create_reminder.is_none()),
        );
        let mut added = false;
        for (label, time, at) in logic::reminder_presets(due, start, duration) {
            if at <= now {
                continue;
            }
            added = true;
            let text = match time {
                Some(time) => format!("{label} {time}"),
                None => label,
            };
            menu = menu.item(
                rune::PopupItem::new(format!("reminder:at:{at}"), text)
                    .checked(self.create_reminder == Some(at)),
            );
        }
        if added {
            menu = menu.separator();
        }
        let in_hour = now + 3_600_000;
        let tomorrow = logic::due_at_local(1, 9);
        menu = menu
            .item(
                rune::PopupItem::new("reminder:1h", "1 小时后")
                    .checked(self.create_reminder == Some(in_hour)),
            )
            .item(
                rune::PopupItem::new("reminder:tomorrow", "明天 9:00")
                    .checked(self.create_reminder == Some(tomorrow)),
            )
            .separator()
            .item(rune::PopupItem::new("reminder:pick", "选择日期和时间…"));
        tx.popup_menu(
            menu,
            "create-reminder",
            |s: &mut State, picked, _| match picked {
                Some("reminder:none") => s.create_reminder = None,
                Some("reminder:1h") => s.create_reminder = Some(logic::now_ms() + 3_600_000),
                Some("reminder:tomorrow") => s.create_reminder = Some(logic::due_at_local(1, 9)),
                Some("reminder:pick") => {
                    let initial = s
                        .create_reminder
                        .or_else(|| logic::parse_local_datetime(s.create_due.text.trim()));
                    s.open_date_picker(DateTarget::CreateReminder, initial);
                }
                Some(id) => {
                    if let Some(at) = id
                        .strip_prefix("reminder:at:")
                        .and_then(|value| value.parse::<i64>().ok())
                    {
                        s.create_reminder = Some(at);
                    }
                }
                None => {}
            },
        );
    }

    /// 新建抽屉的「项目」选择菜单（锚在按钮上，应用内浮层）。
    pub fn open_create_project_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("project:none", "未分组").checked(self.create_project.is_none()),
        );
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                menu = menu.item(
                    rune::PopupItem::new(format!("project:{}", project.id), project.title.clone())
                        .checked(self.create_project == Some(project.id)),
                );
            }
        }
        tx.popup_menu(
            menu,
            "create-project",
            |s: &mut State, picked, _| match picked {
                Some("project:none") => s.create_project = None,
                Some(id) => {
                    if let Some(id) = id.strip_prefix("project:")
                        && let Ok(id) = id.parse::<i64>()
                    {
                        s.create_project = Some(id);
                    }
                }
                None => {}
            },
        );
    }

    /// 项目编辑器（新建/改名/改色/归档/删除；侧栏右键与「+」入口）。
    pub fn open_project_editor(&mut self, id: Option<i64>, tx: &mut rune::Tx) {
        let existing = id.and_then(|id| {
            self.snapshot
                .as_ref()
                .and_then(|snap| {
                    snap.projects
                        .iter()
                        .chain(snap.archived_projects.iter())
                        .find(|project| project.id == id)
                })
                .cloned()
        });
        self.project_edit_id = id;
        self.project_editor_open = true;
        self.project_confirm_delete = false;
        match existing {
            Some(project) => {
                self.project_name = TextEdit::new(project.title);
                self.project_color = project.hex_color;
                self.project_parent_uuid = project.parent_uuid;
                self.project_review_interval = project.review_interval_days.unwrap_or(0);
            }
            None => {
                self.project_name = TextEdit::new("");
                self.project_color = "#3b82f6".to_string();
                self.project_review_interval = 0;
                // 新建子项目时默认挂到当前项目。
                self.project_parent_uuid = self.project_filter.flatten().and_then(|id| {
                    self.snapshot
                        .as_ref()
                        .and_then(|snap| snap.projects.iter().find(|p| p.id == id))
                        .map(|p| p.uuid.clone())
                });
            }
        }
        tx.focus("project-name", false);
        tx.request_poll();
    }

    pub fn close_project_editor(&mut self) {
        self.project_editor_open = false;
        self.project_confirm_delete = false;
    }

    pub fn toggle_project_collapse(&mut self, id: i64) {
        if !self.collapsed_projects.remove(&id) {
            self.collapsed_projects.insert(id);
        }
        save_prefs(self);
    }

    /// 侧栏拖拽：记录起点（0 = 侧栏）。
    pub fn begin_sidebar_resize(&mut self) {
        self.resize_origin = Some((0, self.sidebar_width));
    }

    pub fn apply_sidebar_resize(&mut self, dx: f32) {
        if let Some((0, origin)) = self.resize_origin {
            self.sidebar_width = crate::theme::clamp_nav_width(origin + dx);
        }
    }

    pub fn commit_sidebar_resize(&mut self) {
        if self.resize_origin.take().is_some() {
            let mut prefs = crate::settings::load(&self.data_dir);
            prefs.sidebar_width = Some(self.sidebar_width);
            crate::settings::save(&self.data_dir, &prefs);
        }
    }

    /// 标题栏置顶（pin）：Rune `WindowHandle::set_always_on_top`（会话内，不落盘）。
    pub fn toggle_window_pinned(&mut self) {
        self.window_pinned = !self.window_pinned;
        if let Some(window) = crate::WINDOW.get() {
            window.set_always_on_top(self.window_pinned);
        }
    }

    /// 详情面板拖拽：记录起点宽度（向右拖变窄，向左拖变宽）。
    pub fn begin_detail_resize(&mut self) {
        self.detail_resize_origin = Some(self.detail_width);
    }

    pub fn apply_detail_resize(&mut self, dx: f32) {
        if let Some(origin) = self.detail_resize_origin {
            // GPUI：详情面板不超过窗口 45%（280–640）。
            let cap = (self.viewport_w * crate::ui::tokens::DETAILS_WINDOW_SHARE).max(280.0);
            self.detail_width =
                crate::theme::clamp_details_width((origin - dx).min(cap), self.viewport_w);
        }
    }

    pub fn commit_detail_resize(&mut self) {
        if self.detail_resize_origin.take().is_some() {
            let mut prefs = crate::settings::load(&self.data_dir);
            prefs.detail_width = Some(self.detail_width);
            crate::settings::save(&self.data_dir, &prefs);
        }
    }

    pub fn save_project_editor(&mut self) {
        let title = self.project_name.text.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let color = self.project_color.clone();
        let parent = self.project_parent_uuid.clone();
        let review = self.project_review_interval;
        let edit = self.project_edit_id;
        self.project_editor_open = false;
        self.spawn_write_projects(async move {
            let review_days = review.max(0);
            match edit {
                Some(id) => {
                    service::update_project(
                        &pool,
                        id,
                        Some(title),
                        Some(color),
                        None,
                        Some(parent),
                    )
                    .await?;
                    service::set_project_review_interval(&pool, id, review_days).await
                }
                None => {
                    let id = service::create_project_input(
                        &pool,
                        orbit_core::models::business::TodoProjectCreateInput {
                            title,
                            description: None,
                            hex_color: Some(color),
                            sort_order: None,
                            parent_uuid: parent,
                        },
                    )
                    .await?;
                    service::set_project_review_interval(&pool, id, review_days).await
                }
            }
        });
    }

    pub fn delete_project_editor(&mut self) {
        let Some(id) = self.project_edit_id else {
            return;
        };
        // Tauri 同口径：项目下还有未完成任务时禁止删除（避免任务静默失去归属）。
        let undone = self
            .snapshot
            .as_ref()
            .and_then(|snap| snap.project_undone.get(&id).copied())
            .unwrap_or(0);
        if undone > 0 {
            self.project_confirm_delete = false;
            self.push_toast(
                format!("项目下还有 {undone} 条未完成任务，无法删除"),
                None,
                ToastKind::Info,
            );
            return;
        }
        if !self.project_confirm_delete {
            self.project_confirm_delete = true;
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let name = self.project_name.text.trim().to_string();
        // 单槽位：新的删除开始时立即提交上一笔（与彻底删除同口径）。
        if let Some((previous, _)) = self.pending_project_delete.take() {
            self.drop_project_undo_toasts();
            self.spawn_write_projects(
                async move { service::delete_project(&pool, previous).await },
            );
        }
        self.project_editor_open = false;
        self.project_confirm_delete = false;
        self.project_edit_id = None;
        if self.project_filter == Some(Some(id)) {
            self.project_filter = None;
            self.project_scope = None;
            self.persist_selection();
        }
        // 乐观摘行：窗口内只改 UI，DB 仍是原样；撤销走 reload 恢复。
        if let Some(snap) = &mut self.snapshot {
            snap.projects.retain(|project| project.id != id);
            snap.archived_projects.retain(|project| project.id != id);
            snap.project_undone.remove(&id);
        }
        self.pending_project_delete = Some((id, self.anim_t + PROJECT_DELETE_UNDO_SECONDS));
        self.push_toast_full(
            format!("已删除项目「{name}」"),
            None,
            ToastKind::Info,
            PROJECT_DELETE_UNDO_SECONDS,
            None,
            vec![("撤销".to_string(), ToastAction::UndoProjectDelete)],
        );
    }

    /// 项目删除撤销：窗口内取消挂起并局部重载项目域（DB 未删，行自然回来）。
    pub fn undo_project_delete(&mut self) {
        if self.pending_project_delete.take().is_none() {
            return;
        }
        self.drop_project_undo_toasts();
        self.spawn_write_projects(async { Ok(()) });
        self.push_toast("已撤销删除", None, ToastKind::Success);
    }

    fn drop_project_undo_toasts(&mut self) {
        self.toasts.retain(|toast| {
            !toast
                .actions
                .iter()
                .any(|(_, action)| matches!(action, ToastAction::UndoProjectDelete))
        });
    }

    /// 每帧推进项目删除截止：窗口结束才真正落库（撤销后槽位为空不再触发）。
    pub fn tick_pending_project_delete(&mut self) -> bool {
        let Some((id, deadline)) = self.pending_project_delete else {
            return false;
        };
        if self.anim_t < deadline {
            return true;
        }
        self.pending_project_delete = None;
        self.drop_project_undo_toasts();
        if let Some(pool) = self.pool.clone() {
            self.spawn_write_projects(async move { service::delete_project(&pool, id).await });
        }
        false
    }

    /// 项目行右键菜单：编辑 / 新建子项目 / 归档/取消归档 / 删除（含已归档项目）。
    pub fn open_project_menu(&mut self, id: i64, press: rune::PointerPress, tx: &mut rune::Tx) {
        let Some(project) = self
            .snapshot
            .as_ref()
            .and_then(|snap| {
                snap.projects
                    .iter()
                    .chain(snap.archived_projects.iter())
                    .find(|p| p.id == id)
            })
            .cloned()
        else {
            return;
        };
        let archived = project.is_archived != 0;
        let menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("edit", "编辑项目…"))
            .item(rune::PopupItem::new("child", "新建子项目…"))
            .separator()
            .item(rune::PopupItem::new(
                "archive",
                if archived {
                    "取消归档"
                } else {
                    "归档项目"
                },
            ))
            .separator()
            .item(rune::PopupItem::new("delete", "删除项目"));
        tx.popup_menu(menu, press, move |s: &mut State, picked, tx| {
            s.project_menu_pick(id, picked, tx);
        });
    }

    pub fn project_menu_pick(&mut self, id: i64, picked: Option<&str>, tx: &mut rune::Tx) {
        let Some(picked) = picked else {
            return;
        };
        let Some(project) = self
            .snapshot
            .as_ref()
            .and_then(|snap| {
                snap.projects
                    .iter()
                    .chain(snap.archived_projects.iter())
                    .find(|p| p.id == id)
            })
            .cloned()
        else {
            return;
        };
        let archived = project.is_archived != 0;
        match picked {
            "edit" => self.open_project_editor(Some(id), tx),
            "child" => {
                self.open_project_editor(None, tx);
                // 子项目父级必须是右键点中的项目，而不是碰巧选中的侧栏筛选。
                self.project_parent_uuid = Some(project.uuid);
            }
            "archive" => self.set_project_archived(id, !archived),
            "delete" => {
                // 先进入项目编辑器的二次确认态；不得单次点击直接删除。
                self.open_project_editor(Some(id), tx);
                self.delete_project_editor();
            }
            _ => {}
        }
    }

    /// 归档/取消归档项目（右侧菜单与已归档行按钮共用）；归档当前项目时退出项目视图。
    pub fn set_project_archived(&mut self, id: i64, archived: bool) {
        if archived && self.project_filter == Some(Some(id)) {
            self.project_filter = None;
            self.project_scope = None;
            self.page = Page::Todo;
            self.rebuild_rows();
            self.persist_selection();
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let next = i32::from(archived);
        self.spawn_write_projects(async move {
            service::update_project(&pool, id, None, None, Some(next), None).await
        });
    }

    /// 项目编辑器的父项目选择菜单。
    pub fn open_project_parent_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("parent:none", "顶层项目")
                .checked(self.project_parent_uuid.is_none()),
        );
        // 候选排除自身与全部后代（防成环），显示名带祖先路径；与 Tauri 同口径。
        let self_uuid = self.project_edit_id.and_then(|id| {
            self.snapshot
                .as_ref()?
                .projects
                .iter()
                .find(|project| project.id == id)
                .map(|project| project.uuid.clone())
        });
        if let Some(snapshot) = &self.snapshot {
            for (uuid, label) in
                logic::parent_folder_candidates(&snapshot.projects, self_uuid.as_deref())
            {
                menu = menu.item(
                    rune::PopupItem::new(format!("parent:{uuid}"), label)
                        .checked(self.project_parent_uuid.as_deref() == Some(uuid.as_str())),
                );
            }
        }
        tx.popup_menu(
            menu,
            "project-parent",
            |s: &mut State, picked, _| match picked {
                Some("parent:none") => s.project_parent_uuid = None,
                Some(value) => {
                    if let Some(uuid) = value.strip_prefix("parent:") {
                        s.project_parent_uuid = Some(uuid.to_string());
                    }
                }
                None => {}
            },
        );
    }

    /// 日历拖拽改期：保留原时刻；无日期任务落到目标日 18:00。
    pub fn reschedule_task(&mut self, id: i64, days: i64) {
        if days == 0 {
            return;
        }
        let due = self.task(id).and_then(|task| task.due_date);
        let next = match due {
            Some(value) => Some(value + days * 86_400_000),
            None => Some(
                logic::day_start(logic::local_today_zero() + days * 86_400_000) + 18 * 3_600_000,
            ),
        };
        self.set_due(id, next);
    }

    /// 日历拖拽改期（按当前日期口径）：按截止写 due，按开始写 start。
    pub fn reschedule_task_in_field(&mut self, id: i64, days: i64) {
        if self.calendar_date_field == 0 {
            self.reschedule_task(id, days);
            return;
        }
        if days == 0 {
            return;
        }
        let start = self.task(id).and_then(|task| task.start_date);
        let next = match start {
            Some(value) => Some(value + days * 86_400_000),
            None => Some(
                logic::day_start(logic::local_today_zero() + days * 86_400_000) + 9 * 3_600_000,
            ),
        };
        self.set_start(id, next);
    }

    /// 时间轴块按下：记录原始时段（15 分钟吸附的预览由 Move 更新）。
    pub fn begin_timeline_drag(&mut self, task_id: i64, resize: bool) {
        let Some(block) = self.task(task_id).and_then(logic::task_time_block) else {
            return;
        };
        self.timeline_drag = Some(TimelineDrag {
            task_id,
            origin_x: 0.0,
            origin_y: 0.0,
            origin_start: block.start_ms,
            origin_duration: block.duration_min,
            preview_start: block.start_ms,
            preview_duration: block.duration_min,
            resize,
        });
    }

    /// 时间轴块拖动：按指针位移换算预览落点（跨列夹在面板内）。
    #[allow(clippy::too_many_arguments)]
    pub fn update_timeline_drag(
        &mut self,
        dx: f32,
        dy: f32,
        anchor_ms: i64,
        day_count: i64,
        hour_px: f32,
        column_width: f32,
    ) {
        let Some(drag) = self.timeline_drag.as_ref() else {
            return;
        };
        let Some(block) = self.task(drag.task_id).and_then(logic::task_time_block) else {
            return;
        };
        let Some(from_index) = logic::block_day_index(&block, anchor_ms, day_count) else {
            return;
        };
        let (start, duration) = if drag.resize {
            (
                drag.origin_start,
                logic::resolve_timeslot_resize(drag.origin_duration, dy as f64, hour_px as f64),
            )
        } else {
            (
                logic::resolve_timeslot_move(
                    &block,
                    from_index,
                    day_count,
                    dx as f64,
                    dy as f64,
                    hour_px as f64,
                    column_width as f64,
                )
                .0,
                drag.origin_duration,
            )
        };
        if let Some(drag) = self.timeline_drag.as_mut() {
            drag.preview_start = start;
            drag.preview_duration = duration;
        }
    }

    /// 时间轴松手：折算写库字段（无变化只提示，不写库）。
    pub fn commit_timeline_drag(&mut self) {
        let Some(drag) = self.timeline_drag.take() else {
            return;
        };
        let Some(task) = self.task(drag.task_id).cloned() else {
            return;
        };
        let Some(patch) = logic::timeslot_patch(&task, drag.preview_start, drag.preview_duration)
        else {
            self.push_toast("时段没有变化", None, ToastKind::Info);
            return;
        };
        if let Some(task) = self.task_mut(drag.task_id) {
            if let Some(value) = patch.start_date {
                task.start_date = Some(value);
            }
            if let Some(value) = patch.due_date {
                task.due_date = Some(value);
            }
            if let Some(value) = patch.duration_minutes {
                task.duration_minutes = Some(value);
            }
        }
        self.rebuild_rows();
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let mut input = service::empty_task_update();
        input.start_date = patch.start_date.map(Some);
        input.due_date = patch.due_date.map(Some);
        input.duration_minutes = patch.duration_minutes.map(Some);
        let id = drag.task_id;
        let message = if patch.due_date.is_some() {
            "时段已调整（截止时刻同步）"
        } else {
            "时段已调整"
        };
        self.spawn_task_patch(
            id,
            async move { service::update_task(&pool, id, input).await },
        );
        self.push_toast(message, Some(id), ToastKind::Success);
    }

    /// 时间轴块预览（渲染时取；同任务未拖时返回原始时段）。
    pub fn timeline_preview(&self, task_id: i64) -> Option<(i64, i64)> {
        let drag = self
            .timeline_drag
            .as_ref()
            .filter(|d| d.task_id == task_id)?;
        Some((drag.preview_start, drag.preview_duration))
    }

    /// 虚拟列表滚动几何：(offset, max, viewport, thumb_h)，单位像素。
    pub fn virtual_scroll_metrics(
        &self,
        index: u8,
        total: usize,
        row_height: f32,
    ) -> (f32, f32, f32, f32) {
        let (start, end) = if index == 0 {
            self.list_visible
        } else if index == 1 {
            self.table_visible
        } else {
            self.trash_visible
        };
        let viewport = (end.saturating_sub(start) as f32 * row_height).max(0.0);
        let content = total as f32 * row_height;
        let max = (content - viewport).max(0.0);
        let offset = (start as f32 * row_height).clamp(0.0, max);
        let thumb = if content > 0.0 {
            (viewport / content * viewport)
                .max(17.0)
                .min(viewport.max(17.0))
        } else {
            0.0
        };
        (offset, max, viewport, thumb)
    }

    pub fn begin_virtual_thumb_drag(&mut self, index: u8, offset: f32) {
        self.virtual_thumb_drag = Some((index, offset));
    }

    /// 拖拽拇指：像素位移按轨道比例换算成滚动偏移，经 `scroll_to_y` 同帧落位。
    pub fn apply_virtual_thumb_drag(
        &mut self,
        index: u8,
        dy: f32,
        tx: &mut rune::Tx,
        scroll_key: &'static str,
        total: usize,
        row_height: f32,
    ) {
        let Some((drag_index, origin)) = self.virtual_thumb_drag else {
            return;
        };
        if drag_index != index {
            return;
        }
        let (_, max, viewport, thumb) = self.virtual_scroll_metrics(index, total, row_height);
        let travel = viewport - thumb;
        if travel <= 0.0 || max <= 0.0 {
            return;
        }
        let target = (origin + dy / travel * max).clamp(0.0, max);
        tx.scroll_to_y(scroll_key, target);
    }

    pub fn end_virtual_thumb_drag(&mut self) {
        self.virtual_thumb_drag = None;
    }

    /// 推入一条轻提示（默认停留 5s，超过 4 条淘汰最旧）。
    pub fn push_toast(
        &mut self,
        message: impl Into<String>,
        task_id: Option<i64>,
        kind: ToastKind,
    ) {
        self.push_toast_full(message, task_id, kind, TOAST_SECONDS, None, Vec::new());
    }

    /// 带标题/动作的轻提示（提醒条）：标题在上、正文在下，动作按钮在正文行尾。
    #[allow(clippy::too_many_arguments)] // 原语：正文/任务/类型/停留/标题/动作。
    pub fn push_toast_full(
        &mut self,
        message: impl Into<String>,
        task_id: Option<i64>,
        kind: ToastKind,
        seconds: f64,
        title: Option<String>,
        actions: Vec<(String, ToastAction)>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastEntry {
            id,
            title,
            message: message.into(),
            task_id,
            kind,
            actions,
            until: now_seconds() + seconds.max(0.1),
            hovered: false,
        });
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn remove_toast(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    /// 提醒条「推迟」：删旧建新（沿用持续提醒属性），成功后回一条普通提示。
    pub fn snooze_due_reminder(
        &mut self,
        reminder: orbit_core::api::todo_api::DueReminderRow,
        minutes: i64,
    ) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let input = orbit_core::models::business::TodoReminderCreateInput {
            task_id: reminder.task_id,
            remind_at: logic::snooze_target_ms(reminder.remind_at, logic::now_ms(), minutes),
            is_constant: reminder.is_constant,
            constant_interval_ms: reminder.constant_interval_ms,
        };
        let title = reminder.title.clone();
        self.spawn(async move {
            match service::snooze_reminder(&pool, reminder.id, input).await {
                Ok(_) => Msg::Toast(format!("已推迟：{title}"), ToastKind::Success),
                Err(_) => Msg::Toast("推迟失败，请稍后重试".to_string(), ToastKind::Error),
            }
        });
    }

    /// 回顾中心：打开/关闭与三个处置动作（全部走 core 语义化入口）。
    pub fn show_review(&mut self) {
        self.review_open = true;
        self.review_message = None;
    }

    pub fn open_review(&mut self, tx: &mut rune::Tx) {
        self.review_open = true;
        self.review_message = None;
        tx.focus("review-close", false);
        tx.request_poll();
    }

    pub fn close_review(&mut self) {
        self.review_open = false;
    }

    pub fn mark_project_reviewed(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write_projects(async move { service::mark_project_reviewed(&pool, id).await });
    }

    pub fn snooze_project_review(&mut self, id: i64, days: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write_projects(
            async move { service::snooze_project_review(&pool, id, days).await },
        );
    }

    /// 周期档循环：关闭 → 每周 → 双周 → 每月 → 每季度 → 关闭。
    pub fn cycle_project_review(&mut self, id: i64, current: Option<i64>) {
        let next = match current.unwrap_or(0) {
            0 => 7,
            7 => 14,
            14 => 30,
            30 => 90,
            _ => 0,
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write_projects(async move {
            service::set_project_review_interval(&pool, id, next).await
        });
    }

    // ── 统计 ────────────────────────────────────────────────────────────────

    /// 打开统计页并装载 core 聚合（year 0 = 当前年）。
    pub fn open_stats(&mut self) {
        self.page = Page::Stats;
        self.load_stats();
    }

    pub fn load_stats(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let year = if self.stats_year <= 0 {
            None
        } else {
            Some(self.stats_year)
        };
        self.stats_loading = true;
        self.spawn(async move {
            Msg::Stats(Box::new(
                service::stats_aggregate_with_index(&pool, year).await,
            ))
        });
    }

    pub fn set_stats_year(&mut self, year: i64) {
        self.stats_year = year;
        self.load_stats();
    }

    // ── 周回顾 / 规划今天 / 分诊 ────────────────────────────────────────────

    /// 打开周回顾向导：按当前快照归集逾期 / 无日期 / 停滞三组。
    pub fn open_weekly_review(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let buckets = logic::collect_weekly_review(&snapshot.tasks, logic::now_ms());
        self.weekly_review = WeeklyReviewState {
            open: true,
            step: 0,
            buckets,
            handled: HashSet::new(),
            message: None,
            project: None,
        };
    }

    /// 项目回顾：只归集该项目（含子项目）的任务，走完向导时标记 `review_last_at`。
    pub fn open_project_review(&mut self, project_id: i64, title: String) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let scope = self.project_scope_of(project_id);
        // 只传作用域内任务的引用，避免先把项目全部任务（可达 50k）深拷贝一份。
        let tasks = snapshot
            .tasks
            .iter()
            .filter(|task| task.project_id.is_some_and(|id| scope.contains(&id)));
        let buckets = logic::collect_weekly_review(tasks, logic::now_ms());
        self.weekly_review = WeeklyReviewState {
            open: true,
            step: 0,
            buckets,
            handled: HashSet::new(),
            message: None,
            project: Some((project_id, title)),
        };
    }

    /// 某项目及其全部后代的 id 集合（项目作用域同侧栏口径；父子关系走 uuid）。
    fn project_scope_of(&self, project_id: i64) -> HashSet<i64> {
        let mut scope = HashSet::from([project_id]);
        let Some(snapshot) = &self.snapshot else {
            return scope;
        };
        let parent_ids: HashMap<&str, i64> = snapshot
            .projects
            .iter()
            .map(|project| (project.uuid.as_str(), project.id))
            .collect();
        loop {
            let mut changed = false;
            for project in &snapshot.projects {
                if let Some(parent_uuid) = project.parent_uuid.as_deref()
                    && let Some(parent_id) = parent_ids.get(parent_uuid)
                    && scope.contains(parent_id)
                    && scope.insert(project.id)
                {
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        scope
    }

    /// 向导走完：项目回顾顺手标记已回顾（Tauri `onFinish` 同口径）。
    pub fn finish_weekly_review(&mut self) {
        let project = self.weekly_review.project.clone();
        self.close_weekly_review();
        if let Some((id, _)) = project {
            self.mark_project_reviewed(id);
        }
    }

    pub fn close_weekly_review(&mut self) {
        self.weekly_review = WeeklyReviewState::default();
    }

    pub fn weekly_review_step(&mut self, delta: i32) {
        self.weekly_review.step = (self.weekly_review.step as i32 + delta).clamp(0, 2) as u8;
        self.weekly_review.message = None;
    }

    /// 当前步骤下未处置的行（向导一次只处理未处置项）。
    ///
    /// `limit` 限制克隆行数：向导渲染只显示前 80 行，不必把整桶标题全部复制；
    /// 批量处置传 `None` 取全量 id。
    pub fn weekly_review_current(&self, limit: Option<usize>) -> Vec<(i64, String)> {
        let buckets = &self.weekly_review.buckets;
        let list = match self.weekly_review.step {
            0 => &buckets.overdue,
            1 => &buckets.undated,
            _ => &buckets.stalled,
        };
        let rows = list
            .iter()
            .filter(|(id, _)| !self.weekly_review.handled.contains(id));
        match limit {
            Some(limit) => rows.take(limit).cloned().collect(),
            None => rows.cloned().collect(),
        }
    }

    fn weekly_review_preset_due(preset: u8) -> i64 {
        match preset {
            0 => logic::due_at_local(0, 18),
            1 => logic::due_at_local(1, 18),
            _ => logic::next_monday_due(),
        }
    }

    /// 跳过当前条目：不改任务，只移出本轮向导（Tauri 周回顾「跳过」同口径）。
    pub fn weekly_review_skip(&mut self, id: i64) {
        self.weekly_review.handled.insert(id);
    }

    pub fn weekly_review_set_due(&mut self, id: i64, preset: u8) {
        let due = Self::weekly_review_preset_due(preset);
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.weekly_review.handled.insert(id);
        self.spawn_task_patch(
            id,
            async move { service::set_due(&pool, id, Some(due)).await },
        );
    }

    pub fn weekly_review_bulk(&mut self, preset: u8) {
        let ids: Vec<i64> = self
            .weekly_review_current(None)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let due = Self::weekly_review_preset_due(preset);
        let Some(pool) = self.pool.clone() else {
            return;
        };
        for id in &ids {
            self.weekly_review.handled.insert(*id);
        }
        let label = if preset == 2 {
            "下周一"
        } else if preset == 1 {
            "明天"
        } else {
            "今天"
        };
        self.weekly_review.message = Some(format!("已把 {} 条顺延到{label}", ids.len()));
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                service::set_due(&pool, id, Some(due)).await?;
            }
            Ok(())
        });
    }

    pub fn weekly_review_wake(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.weekly_review.handled.insert(id);
        self.spawn_task_patch(id, async move { service::touch_task(&pool, id).await });
    }

    pub fn open_plan_day(&mut self) {
        self.plan_day = PlanDayState {
            open: true,
            loading: true,
            ..PlanDayState::default()
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let now = logic::now_ms();
        // 偏好初值与排程预览并行装载；偏好先到也不影响预览。
        let prefs_pool = pool.clone();
        self.spawn(async move {
            match service::day_plan_prefs(&prefs_pool).await {
                Ok(prefs) => Msg::PlanPrefs(Box::new(prefs)),
                Err(error) => Msg::Error(error),
            }
        });
        self.spawn(async move {
            let result = async {
                let prefs = service::day_plan_prefs(&pool).await?;
                service::plan_day(&pool, &prefs, now).await
            }
            .await;
            Msg::PlanDay(Box::new(result))
        });
    }

    /// 偏好装载完成：填四个时间输入与三档选择（当前值不在档位内时取最近档）。
    fn apply_plan_prefs(&mut self, prefs: orbit_core::api::day_planner_api::DayPlanPrefs) {
        const GRANULARITY: [i64; 3] = [15, 30, 60];
        const DEFAULT_MINUTES: [i64; 4] = [15, 30, 45, 60];
        let nearest = |values: &[i64], value: i64| -> u8 {
            values
                .iter()
                .enumerate()
                .min_by_key(|(_, candidate)| (**candidate - value).abs())
                .map(|(index, _)| index as u8)
                .unwrap_or(1)
        };
        self.plan_day.work_start = TextEdit::new(logic::format_hhmm(prefs.work_start_minute));
        self.plan_day.work_end = TextEdit::new(logic::format_hhmm(prefs.work_end_minute));
        self.plan_day.lunch_start = TextEdit::new(logic::format_hhmm(prefs.lunch_start_minute));
        self.plan_day.lunch_end = TextEdit::new(logic::format_hhmm(prefs.lunch_end_minute));
        self.plan_day.granularity = nearest(&GRANULARITY, prefs.granularity_minutes);
        self.plan_day.default_minutes = nearest(&DEFAULT_MINUTES, prefs.default_task_minutes);
        self.plan_day.include_overdue = prefs.include_overdue;
        self.plan_day.prefs = Some(prefs);
    }

    /// 保存排程偏好并按新偏好重排：时间格式非法时就地提示，不落库。
    pub fn save_plan_prefs(&mut self) {
        const GRANULARITY: [i64; 3] = [15, 30, 60];
        const DEFAULT_MINUTES: [i64; 4] = [15, 30, 45, 60];
        let parse = |input: &TextEdit, label: &str| -> Result<i64, String> {
            logic::parse_hhmm(&input.text).ok_or_else(|| format!("{label}应为 HH:MM（如 09:00）"))
        };
        let parsed = (|| {
            Ok::<_, String>(orbit_core::api::day_planner_api::DayPlanPrefs {
                work_start_minute: parse(&self.plan_day.work_start, "工作开始")?,
                work_end_minute: parse(&self.plan_day.work_end, "工作结束")?,
                lunch_start_minute: parse(&self.plan_day.lunch_start, "午休开始")?,
                lunch_end_minute: parse(&self.plan_day.lunch_end, "午休结束")?,
                granularity_minutes: GRANULARITY[self.plan_day.granularity.min(2) as usize],
                default_task_minutes: DEFAULT_MINUTES
                    [self.plan_day.default_minutes.min(3) as usize],
                include_overdue: self.plan_day.include_overdue,
            })
        })();
        let prefs = match parsed {
            Ok(prefs) => prefs,
            Err(message) => {
                self.plan_day.message = Some(message);
                return;
            }
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.plan_day.loading = true;
        self.plan_day.message = None;
        let now = logic::now_ms();
        self.spawn(async move {
            let result = async {
                let saved = service::set_day_plan_prefs(&pool, &prefs).await?;
                service::plan_day(&pool, &saved, now).await
            }
            .await;
            Msg::PlanDay(Box::new(result))
        });
    }

    pub fn close_plan_day(&mut self) {
        self.plan_day = PlanDayState::default();
    }

    pub fn toggle_plan_slot(&mut self, task_id: i64) {
        if !self.plan_day.selected.remove(&task_id) {
            self.plan_day.selected.insert(task_id);
        }
    }

    /// 应用勾选的槽位：写 `my_day_date` + `start_date`（core 单事务）。
    pub fn apply_plan_day(&mut self) {
        let Some(plan) = self.plan_day.plan.clone() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let slots: Vec<orbit_core::api::day_planner_api::ApplySlotInput> = plan
            .slots
            .iter()
            .filter(|slot| self.plan_day.selected.contains(&slot.task_id))
            .map(|slot| orbit_core::api::day_planner_api::ApplySlotInput {
                task_id: slot.task_id,
                start_ms: slot.start_ms,
            })
            .collect();
        if slots.is_empty() {
            self.plan_day.message = Some("请至少勾选一个时段".to_string());
            return;
        }
        let count = slots.len();
        let task_ids: Vec<i64> = slots.iter().map(|slot| slot.task_id).collect();
        let previous: Vec<(i64, Option<i64>, Option<i64>)> = task_ids
            .iter()
            .filter_map(|id| {
                self.task(*id)
                    .map(|task| (*id, task.start_date, task.my_day_date))
            })
            .collect();
        if previous.len() == task_ids.len() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::PlanDay(previous)));
        }
        let day_start = plan.day_start_ms;
        self.plan_day.message = Some(format!("已应用 {count} 个排程（Ctrl+Z 撤销）"));
        self.spawn_tasks_patch(task_ids, async move {
            service::apply_day_plan(&pool, day_start, &slots).await?;
            Ok(())
        });
        self.push_toast(
            format!("已应用 {count} 个排程到「我的一天」"),
            None,
            ToastKind::Success,
        );
    }

    /// 打开分诊：候选 = 未分组、未完成、未删除的任务（快照顺序）。
    pub fn open_triage(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            return;
        };
        let queue: Vec<i64> = snapshot
            .tasks
            .iter()
            .filter(|task| task.project_id.is_none() && task.done == 0 && task.is_deleted == 0)
            .map(|task| task.id)
            .collect();
        self.triage = TriageState {
            open: true,
            queue,
            ..TriageState::default()
        };
    }

    pub fn close_triage(&mut self) {
        self.triage = TriageState::default();
    }

    pub fn triage_assign_project(&mut self, project_id: Option<i64>) {
        let Some(&id) = self.triage.queue.first() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).and_then(|task| task.project_id);
        self.triage.undo.push(TriageUndo {
            task_id: id,
            position: 0,
            removed: true,
            kind: TriageUndoKind::Project(previous),
        });
        self.triage.queue.remove(0);
        self.triage.handled += 1;
        self.triage.picking_project = false;
        self.spawn_task_patch(id, async move {
            service::set_project(&pool, id, project_id).await
        });
    }

    pub fn triage_due_today(&mut self) {
        self.triage_due_at(0);
    }

    pub fn triage_due_tomorrow(&mut self) {
        self.triage_due_at(1);
    }

    /// 排期（今天/明天，18:00 口径）：归属动作，出队；撤销时原样插回队首。
    fn triage_due_at(&mut self, day_offset: i64) {
        let Some(&id) = self.triage.queue.first() else {
            return;
        };
        let due = logic::due_at_local(day_offset, 18);
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).and_then(|task| task.due_date);
        self.triage.undo.push(TriageUndo {
            task_id: id,
            position: 0,
            removed: true,
            kind: TriageUndoKind::Due(previous),
        });
        self.triage.queue.remove(0);
        self.triage.handled += 1;
        self.spawn_task_patch(
            id,
            async move { service::set_due(&pool, id, Some(due)).await },
        );
    }

    /// 清日期：字段修正（不出队——去掉过期日期后仍需决定归属），可撤销。
    pub fn triage_clear_due(&mut self) {
        let Some(&id) = self.triage.queue.first() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous = self.task(id).and_then(|task| task.due_date);
        if previous.is_none() {
            self.triage.message = Some("该任务没有截止日期".to_string());
            return;
        }
        self.triage.undo.push(TriageUndo {
            task_id: id,
            position: 0,
            removed: false,
            kind: TriageUndoKind::Due(previous),
        });
        self.triage.message = Some("已清除截止日期".to_string());
        self.spawn_task_patch(id, async move { service::set_due(&pool, id, None).await });
    }

    /// 优先级循环（无 → 高 → 紧急 → 无）：字段修正，不出队，可撤销。
    pub fn triage_cycle_priority(&mut self) {
        let Some(&id) = self.triage.queue.first() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let current = self.task(id).map(|task| task.priority).unwrap_or(0);
        let next = match current {
            0 => 3,
            3 => 4,
            _ => 0,
        };
        self.triage.undo.push(TriageUndo {
            task_id: id,
            position: 0,
            removed: false,
            kind: TriageUndoKind::Priority(current),
        });
        self.triage.message = Some(format!(
            "优先级 → {}",
            logic::PRIORITY_LABELS[next as usize]
        ));
        self.spawn_task_patch(
            id,
            async move { service::set_priority(&pool, id, next).await },
        );
    }

    /// 撤销最近一次字段/归属动作：字段直接回滚，归属动作把卡片插回原位置并回退计数。
    /// 删除不走本栈（走底部 5 秒撤销提示，`last_deleted` 通道）。
    pub fn triage_undo(&mut self) {
        let Some(undo) = self.triage.undo.pop() else {
            self.triage.message = Some("没有可撤销的动作".to_string());
            return;
        };
        if undo.removed {
            let position = undo.position.min(self.triage.queue.len());
            self.triage.queue.insert(position, undo.task_id);
            self.triage.handled = self.triage.handled.saturating_sub(1);
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let id = undo.task_id;
        self.triage.message = Some("已撤销上一步".to_string());
        self.spawn_task_patch(id, async move {
            match undo.kind {
                TriageUndoKind::Due(value) => service::set_due(&pool, id, value).await,
                TriageUndoKind::Project(value) => service::set_project(&pool, id, value).await,
                TriageUndoKind::Priority(value) => service::set_priority(&pool, id, value).await,
            }
        });
    }

    pub fn triage_skip(&mut self) {
        if self.triage.queue.is_empty() {
            return;
        }
        self.triage.queue.remove(0);
        self.triage.skipped += 1;
    }

    pub fn triage_delete(&mut self) {
        let Some(&id) = self.triage.queue.first() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let title = self
            .task(id)
            .map(|task| task.title.to_string())
            .unwrap_or_default();
        self.triage.queue.remove(0);
        self.triage.handled += 1;
        // 删软删：底部撤销提示（与列表删除同通道），不进 Backspace 栈。
        self.last_deleted = Some((id, title));
        self.spawn_task_remove(
            vec![id],
            async move { service::delete_task(&pool, id).await },
        );
    }

    /// 快速添加解析候选（项目/标签 id + 标题；量级 ≤ 数百，逐键克隆可接受）。
    fn qa_candidates(&self) -> QaCandidates {
        match &self.snapshot {
            Some(snap) => (
                snap.projects
                    .iter()
                    .map(|project| (project.id, project.title.clone()))
                    .collect(),
                snap.labels
                    .iter()
                    .map(|label| (label.id, label.title.clone()))
                    .collect(),
            ),
            None => (Vec::new(), Vec::new()),
        }
    }

    /// 快速添加当前生效项目：工具条显式选择 > 项目视图默认归属当前项目 > 未分组。
    /// 与 Tauri `QuickAddBar` 的 `defaultProjectId = activeProjectId` 同口径；
    /// 显式点「未分组」后不再回落当前项目。
    pub fn qa_project_effective(&self) -> Option<i64> {
        if let Some(id) = self.qa_project {
            Some(id)
        } else if self.qa_project_cleared {
            None
        } else {
            self.project_filter.flatten()
        }
    }

    /// 快速添加：解析日期/优先级/项目，回车创建。
    /// 快速添加的合并结果：NLP 显式 token 优先于工具条选择；已取消的 chip 不参与提交。
    fn qa_effective(&self, parsed: &logic::QuickParse) -> QaEffective {
        // 视图默认（NLP 显式 > 工具条手选 > 本视图默认；提交瞬间重算不落昨天）。
        let view_defaults = logic::view_create_defaults(self.quick, logic::local_today_zero());
        let due = parsed
            .due
            .or(self.qa_due)
            .or(view_defaults.due)
            .filter(|due| !self.qa_dismissed.contains(&format!("due:{due}")));
        let mut priority = if parsed.priority > 0 {
            parsed.priority
        } else {
            self.qa_priority.unwrap_or(0)
        };
        if priority > 0 && self.qa_dismissed.contains(&format!("priority:{priority}")) {
            priority = 0;
        }
        // `#项目` 命中已有项目按 id（解析器已做精确→前缀匹配）；未命中保留标题，
        // 提交时内联新建。
        let parsed_project_id = parsed.project_id.or_else(|| {
            let name = parsed.project.as_ref()?;
            self.snapshot
                .as_ref()?
                .projects
                .iter()
                .find(|p| p.title.eq_ignore_ascii_case(name))
                .map(|p| p.id)
        });
        let (project_id, project_name) = match (parsed_project_id, &parsed.project) {
            (Some(id), _) => {
                if self.qa_dismissed.contains(&format!("project:{id}")) {
                    (None, None)
                } else {
                    (Some(id), parsed.project.clone())
                }
            }
            (None, Some(name)) => (None, Some(name.clone())),
            (None, None) => match self.qa_project_effective() {
                Some(id) if !self.qa_dismissed.contains(&format!("project:{id}")) => {
                    (Some(id), None)
                }
                _ => (None, None),
            },
        };
        let mut labels = parsed.labels.clone();
        if !labels.is_empty()
            && self
                .qa_dismissed
                .contains(&format!("label:{}", labels.join(",")))
        {
            labels.clear();
        }
        let reminder = self
            .qa_reminder
            .filter(|remind_at| !self.qa_dismissed.contains(&format!("reminder:{remind_at}")));
        let duration = parsed
            .duration_minutes
            .filter(|minutes| !self.qa_dismissed.contains(&format!("duration:{minutes}")));
        let repeat = parsed.repeat.filter(|rule| {
            !self
                .qa_dismissed
                .contains(&repeat_dismiss_key(rule.mode, rule.after, rule.weekdays))
        });
        QaEffective {
            due,
            priority,
            project_id,
            project_name,
            labels,
            reminder,
            duration,
            repeat,
            my_day: view_defaults.my_day,
            favorite: view_defaults.favorite,
        }
    }

    /// 快加解析 chips（按当前文本 + 工具条选择；已取消的不显示）。
    ///
    /// 每项 = `(取消键, 文案)`；点 chip 写入 `qa_dismissed`，改词后键变自动重现。
    /// 结果按输入/工具/快捷视图/取消代次/快照/今日口径单条缓存（Rc 复用），
    /// 逐帧渲染不重复 NLP 解析与项目/标签扫描。
    pub fn qa_chips(&self) -> std::rc::Rc<Vec<(String, String)>> {
        let today = logic::local_today_zero();
        let raw = self.quick_add.text.trim();
        let key = QaChipsKey {
            text: raw.to_string(),
            quick: self.quick,
            due: self.qa_due,
            reminder: self.qa_reminder,
            priority: self.qa_priority,
            project: self.qa_project,
            project_cleared: self.qa_project_cleared,
            default_project: self.qa_project_effective(),
            dismissed_gen: self.qa_dismissed_gen,
            snapshot_gen: self.snapshot_gen,
            today,
        };
        {
            let cache = self.qa_chips_cache.borrow();
            if let Some((cached_key, chips)) = &*cache
                && *cached_key == key
            {
                return chips.clone();
            }
        }
        let mut chips = Vec::new();
        if !raw.is_empty() {
            let (projects, labels) = self.qa_candidates();
            let parsed = logic::parse_quick_with(raw, today, &projects, &labels);
            let effective = self.qa_effective(&parsed);
            if let Some(due) = effective.due {
                chips.push((
                    format!("due:{due}"),
                    logic::due_label(Some(due), today, logic::now_ms()).0,
                ));
            }
            if effective.priority > 0 {
                chips.push((
                    format!("priority:{}", effective.priority),
                    logic::PRIORITY_LABELS[effective.priority.clamp(0, 5) as usize].to_string(),
                ));
            }
            if let Some(id) = effective.project_id {
                if let Some(project) = self
                    .snapshot
                    .as_ref()
                    .and_then(|snap| snap.projects.iter().find(|p| p.id == id))
                {
                    chips.push((format!("project:{id}"), project.title.clone()));
                }
            } else if let Some(name) = &effective.project_name {
                chips.push((format!("project-name:{name}"), name.clone()));
            }
            if !effective.labels.is_empty() {
                chips.push((
                    format!("label:{}", effective.labels.join(",")),
                    effective.labels.join("、"),
                ));
            }
            if let Some(minutes) = effective.duration {
                chips.push((
                    format!("duration:{minutes}"),
                    format!("时长 {}", logic::duration_label(Some(minutes))),
                ));
            }
            if let Some(rule) = effective.repeat {
                chips.push((
                    repeat_dismiss_key(rule.mode, rule.after, rule.weekdays),
                    logic::RepeatDraft::from_columns(
                        rule.mode,
                        rule.after,
                        rule.weekdays,
                        0,
                        0,
                        0,
                        0,
                        0,
                    )
                    .summary(),
                ));
            }
            if let Some(remind_at) = effective.reminder {
                let label = chrono::Local
                    .timestamp_millis_opt(remind_at)
                    .single()
                    .map(|time| time.format("%m-%d %H:%M").to_string())
                    .unwrap_or_default();
                chips.push((format!("reminder:{remind_at}"), format!("提醒 {label}")));
            }
        }
        let chips = std::rc::Rc::new(chips);
        *self.qa_chips_cache.borrow_mut() = Some((key, chips.clone()));
        chips
    }

    pub fn dismiss_qa_chip(&mut self, key: String) {
        self.qa_dismissed.insert(key);
        self.qa_dismissed_gen = self.qa_dismissed_gen.wrapping_add(1);
    }

    /// 日期工具菜单：今天/明天 18:00、下周、清除（自定义选择在 R7-3 接入）。
    pub fn open_qa_due_menu(&mut self, tx: &mut rune::Tx) {
        let today = logic::due_at_local(0, 18);
        let tomorrow = logic::due_at_local(1, 18);
        let next_week = logic::now_ms() + 7 * 86_400_000;
        let current = self.qa_due;
        let menu = rune::PopupMenu::new()
            .item(
                rune::PopupItem::new("qa-due:today", "今天 18:00").checked(current == Some(today)),
            )
            .item(
                rune::PopupItem::new("qa-due:tomorrow", "明天 18:00")
                    .checked(current == Some(tomorrow)),
            )
            .item(rune::PopupItem::new("qa-due:week", "下周").checked(current == Some(next_week)))
            .separator()
            .item(rune::PopupItem::new("qa-due:pick", "选择日期和时间…"))
            .item(rune::PopupItem::new("qa-due:clear", "清除日期").checked(current.is_none()));
        tx.popup_menu(menu, "qa-due", |s: &mut State, picked, _| {
            if picked == Some("qa-due:pick") {
                let initial = s.qa_due;
                s.open_date_picker(DateTarget::QuickAdd, initial);
                return;
            }
            let value = match picked {
                Some("qa-due:today") => Some(logic::due_at_local(0, 18)),
                Some("qa-due:tomorrow") => Some(logic::due_at_local(1, 18)),
                Some("qa-due:week") => Some(logic::now_ms() + 7 * 86_400_000),
                Some("qa-due:clear") => None,
                _ => return,
            };
            if let Some(due) = value {
                s.qa_dismissed.remove(&format!("due:{due}"));
            }
            s.qa_due = value;
        });
    }

    /// 提醒工具菜单：相对截止（结束时/当天 09:00/前 1h·30m·15m）+ 1 小时后 /
    /// 今晚 18:00 / 明早 09:00 / 不提醒（与 Tauri 相对提醒菜单同口径）。
    pub fn open_qa_reminder_menu(&mut self, tx: &mut rune::Tx) {
        let now = logic::now_ms();
        let hour = now + 3_600_000;
        let tonight = logic::due_at_local(0, 18);
        let tomorrow = logic::due_at_local(1, 9);
        let current = self.qa_reminder;
        let mut menu = rune::PopupMenu::new();
        let mut added = false;
        for (label, time, at) in logic::reminder_presets(self.qa_due, None, None) {
            if at <= now {
                continue;
            }
            added = true;
            let text = match time {
                Some(time) => format!("{label} {time}"),
                None => label,
            };
            menu = menu.item(
                rune::PopupItem::new(format!("qa-reminder:at:{at}"), text)
                    .checked(current == Some(at)),
            );
        }
        if added {
            menu = menu.separator();
        }
        let menu = menu
            .item(
                rune::PopupItem::new("qa-reminder:hour", "1 小时后").checked(current == Some(hour)),
            )
            .item(
                rune::PopupItem::new("qa-reminder:tonight", "今晚 18:00")
                    .checked(current == Some(tonight)),
            )
            .item(
                rune::PopupItem::new("qa-reminder:tomorrow", "明早 09:00")
                    .checked(current == Some(tomorrow)),
            )
            .separator()
            .item(rune::PopupItem::new("qa-reminder:pick", "选择日期和时间…"))
            .item(rune::PopupItem::new("qa-reminder:clear", "不提醒").checked(current.is_none()));
        tx.popup_menu(menu, "qa-reminder", |s: &mut State, picked, _| {
            if picked == Some("qa-reminder:pick") {
                let initial = s.qa_reminder;
                s.open_date_picker(DateTarget::QaReminder, initial);
                return;
            }
            let value = match picked {
                Some("qa-reminder:hour") => Some(logic::now_ms() + 3_600_000),
                Some("qa-reminder:tonight") => Some(logic::due_at_local(0, 18)),
                Some("qa-reminder:tomorrow") => Some(logic::due_at_local(1, 9)),
                Some("qa-reminder:clear") => None,
                Some(id) => id
                    .strip_prefix("qa-reminder:at:")
                    .and_then(|value| value.parse::<i64>().ok()),
                None => return,
            };
            if let Some(remind_at) = value {
                s.qa_dismissed.remove(&format!("reminder:{remind_at}"));
            }
            s.qa_reminder = value;
        });
    }

    pub fn open_qa_priority_menu(&mut self, tx: &mut rune::Tx) {
        let current = self.qa_priority.unwrap_or(0);
        let mut menu = rune::PopupMenu::new();
        for (level, label) in logic::PRIORITY_LABELS.iter().enumerate() {
            menu = menu.item(
                rune::PopupItem::new(format!("qa-priority:{level}"), *label)
                    .checked(current == level as i32),
            );
        }
        tx.popup_menu(menu, "qa-priority", |s: &mut State, picked, _| {
            let Some(level) = picked
                .and_then(|id| id.strip_prefix("qa-priority:"))
                .and_then(|level| level.parse::<i32>().ok())
            else {
                return;
            };
            let value = (level > 0).then_some(level);
            if level > 0 {
                s.qa_dismissed.remove(&format!("priority:{level}"));
            }
            s.qa_priority = value;
        });
    }

    pub fn open_qa_project_menu(&mut self, tx: &mut rune::Tx) {
        let current = self.qa_project_effective();
        let mut menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("qa-project:none", "未分组").checked(current.is_none()));
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                menu = menu.item(
                    rune::PopupItem::new(
                        format!("qa-project:{}", project.id),
                        project.title.clone(),
                    )
                    .checked(current == Some(project.id)),
                );
            }
        }
        tx.popup_menu(
            menu,
            "qa-project",
            |s: &mut State, picked, _| match picked {
                Some("qa-project:none") => {
                    s.qa_project = None;
                    s.qa_project_cleared = true;
                }
                Some(id) => {
                    if let Some(id) = id
                        .strip_prefix("qa-project:")
                        .and_then(|id| id.parse::<i64>().ok())
                    {
                        s.qa_dismissed.remove(&format!("project:{id}"));
                        s.qa_project = Some(id);
                        s.qa_project_cleared = false;
                    }
                }
                None => {}
            },
        );
    }

    /// 工具栏「排序与筛选」菜单：六档排序 + 方向 + 状态/优先级/标签快捷筛选。
    pub fn open_sort_filter_menu(&mut self, tx: &mut rune::Tx) {
        let mut sort_menu = rune::PopupMenu::new();
        for key in TableSort::ALL {
            sort_menu = sort_menu.item(
                rune::PopupItem::new(format!("sort:{}", key.label()), key.label())
                    .checked(self.table_sort == key),
            );
        }
        let dir_menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("dir:asc", "升序").checked(!self.table_sort_desc))
            .item(rune::PopupItem::new("dir:desc", "降序").checked(self.table_sort_desc));
        let status_menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("status:none", "全部").checked(self.status_filter == 0))
            .item(
                rune::PopupItem::new("status:open", "未完成").checked(self.status_filter & 3 == 3),
            )
            .item(
                rune::PopupItem::new("status:pending", "待办").checked(self.status_filter & 1 != 0),
            )
            .item(
                rune::PopupItem::new("status:doing", "进行中").checked(self.status_filter & 2 != 0),
            )
            .item(
                rune::PopupItem::new("status:done", "已完成").checked(self.status_filter & 4 != 0),
            );
        let mut priority_menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("priority:all", "全部").checked(self.priority_filter.is_none()),
        );
        for (level, label) in logic::PRIORITY_LABELS.iter().enumerate() {
            priority_menu = priority_menu.item(
                rune::PopupItem::new(format!("priority:{level}"), *label)
                    .checked(self.priority_filter == Some(level as i32)),
            );
        }
        let mut label_menu = rune::PopupMenu::new().item(
            rune::PopupItem::new("label:none", "全部标签").checked(self.label_filter.is_none()),
        );
        if let Some(snapshot) = &self.snapshot {
            for label in &snapshot.labels {
                label_menu = label_menu.item(
                    rune::PopupItem::new(format!("label:{}", label.id), label.title.clone())
                        .checked(self.label_filter == Some(label.id)),
                );
            }
        }
        let menu = rune::PopupMenu::new()
            .submenu("排序", sort_menu)
            .submenu("方向", dir_menu)
            .separator()
            .submenu("状态", status_menu)
            .submenu("优先级", priority_menu)
            .submenu("标签", label_menu)
            .separator()
            .item(rune::PopupItem::new("filters:reset", "清除筛选"));
        tx.popup_menu(menu, "sort-filter", |s: &mut State, picked, tx| {
            let Some(id) = picked else { return };
            if let Some(label) = id.strip_prefix("sort:")
                && let Some(key) = TableSort::ALL.into_iter().find(|key| key.label() == label)
            {
                s.table_sort = key;
            } else if id == "dir:asc" {
                s.table_sort_desc = false;
            } else if id == "dir:desc" {
                s.table_sort_desc = true;
            } else if let Some(status) = id.strip_prefix("status:") {
                // 状态档可连选：点击后原地重开同一菜单；三项全选归零（等同「全部」）。
                match status {
                    "none" => s.status_filter = 0,
                    "open" => s.status_filter ^= 3,
                    "pending" => s.status_filter ^= 1,
                    "doing" => s.status_filter ^= 2,
                    "done" => s.status_filter ^= 4,
                    _ => {}
                }
                if s.status_filter == 7 {
                    s.status_filter = 0;
                }
                s.rebuild_rows();
                return s.open_sort_filter_menu(tx);
            } else if let Some(priority) = id.strip_prefix("priority:") {
                s.priority_filter = priority.parse::<i32>().ok();
            } else if let Some(label) = id.strip_prefix("label:") {
                s.label_filter = label.parse::<i64>().ok();
            } else if id == "filters:reset" {
                s.table_sort = TableSort::Manual;
                s.table_sort_desc = false;
                s.status_filter = 0;
                s.priority_filter = None;
                s.label_filter = None;
            }
            s.rebuild_rows();
            save_prefs(s);
        });
    }

    /// 清空快速添加输入与工具/取消态（提交成功、Esc 取消共用）。
    fn clear_quick_add(&mut self) {
        self.quick_add.replace_text("");
        self.quick_add.anchor = 0;
        self.quick_add.focus = 0;
        self.quick_add.focused = false;
        self.quick_add_focused = false;
        self.qa_due = None;
        self.qa_reminder = None;
        self.qa_priority = None;
        self.qa_project = None;
        self.qa_project_cleared = false;
        self.qa_dismissed.clear();
        self.qa_dismissed_gen = self.qa_dismissed_gen.wrapping_add(1);
    }

    /// 提交并主动失焦：提交成功 / Enter 后空输入框随失焦回收（鼠标仍悬停则保持展开）。
    pub fn submit_quick_add_and_blur(&mut self, tx: &mut rune::Tx) {
        self.submit_quick_add();
        self.quick_add_focused = false;
        tx.blur();
        tx.request_poll();
    }

    /// Esc：清空输入与工具选项并失焦（悬浮条按 hover/输入/焦点/弹层重新判定）。
    pub fn cancel_quick_add(&mut self, tx: &mut rune::Tx) {
        self.clear_quick_add();
        tx.blur();
        tx.request_poll();
    }

    pub fn submit_quick_add(&mut self) {
        let raw = self.quick_add.text.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let today = logic::local_today_zero();
        let (projects, labels) = self.qa_candidates();
        let parsed = logic::parse_quick_with(&raw, today, &projects, &labels);
        let effective = self.qa_effective(&parsed);
        let title = if parsed.title.is_empty() {
            raw
        } else {
            parsed.title
        };
        self.clear_quick_add();
        // 未命中已有项目/标签时写路径会新建全局实体：随任务详情一起重载项目/标签域，
        // 仍然局部收敛，不重拉全部任务。
        let creates_entity = (effective.project_id.is_none()
            && effective
                .project_name
                .as_ref()
                .is_some_and(|name| !name.trim().is_empty()))
            || effective.labels.iter().any(|name| {
                !labels
                    .iter()
                    .any(|(_, title)| title.eq_ignore_ascii_case(name.trim()))
            });
        if creates_entity {
            self.spawn_task_create_with_meta(async move {
                let project_id = match effective.project_id {
                    Some(id) => Some(id),
                    None => match effective.project_name {
                        Some(name) if !name.trim().is_empty() => {
                            Some(service::create_project(&pool, name.trim().to_string()).await?)
                        }
                        _ => None,
                    },
                };
                let mut input = orbit_core::models::business::TodoTaskCreateInput {
                    title,
                    due_date: effective.due,
                    priority: Some(effective.priority.clamp(0, 5)),
                    project_id,
                    duration_minutes: effective.duration,
                    my_day_date: effective.my_day,
                    is_favorite: effective.favorite.then_some(1),
                    ..Default::default()
                };
                if let Some(rule) = effective.repeat {
                    let columns = logic::RepeatDraft::from_columns(
                        rule.mode,
                        rule.after,
                        rule.weekdays,
                        0,
                        0,
                        0,
                        0,
                        0,
                    )
                    .columns();
                    input.repeat_mode = Some(columns.mode);
                    input.repeat_after = Some(columns.after);
                    input.repeat_weekdays = Some(columns.weekdays);
                }
                let task_id = service::create_task_input(&pool, input).await?;
                for label in effective.labels {
                    let label_id = service::ensure_label(&pool, &label).await?;
                    service::toggle_task_label(&pool, task_id, label_id, false).await?;
                }
                if let Some(remind_at) = effective.reminder {
                    service::create_reminder(&pool, task_id, remind_at).await?;
                }
                Ok(task_id)
            });
        } else {
            self.spawn_task_create(async move {
                let mut input = orbit_core::models::business::TodoTaskCreateInput {
                    title,
                    due_date: effective.due,
                    priority: Some(effective.priority.clamp(0, 5)),
                    project_id: effective.project_id,
                    duration_minutes: effective.duration,
                    my_day_date: effective.my_day,
                    is_favorite: effective.favorite.then_some(1),
                    ..Default::default()
                };
                if let Some(rule) = effective.repeat {
                    let columns = logic::RepeatDraft::from_columns(
                        rule.mode,
                        rule.after,
                        rule.weekdays,
                        0,
                        0,
                        0,
                        0,
                        0,
                    )
                    .columns();
                    input.repeat_mode = Some(columns.mode);
                    input.repeat_after = Some(columns.after);
                    input.repeat_weekdays = Some(columns.weekdays);
                }
                let task_id = service::create_task_input(&pool, input).await?;
                for label in effective.labels {
                    let label_id = service::ensure_label(&pool, &label).await?;
                    service::toggle_task_label(&pool, task_id, label_id, false).await?;
                }
                if let Some(remind_at) = effective.reminder {
                    service::create_reminder(&pool, task_id, remind_at).await?;
                }
                Ok(task_id)
            });
        }
    }

    /// 撤销刚删除的任务（详情/列表删除后的底部提示条）。
    pub fn undo_delete(&mut self) {
        let Some((id, _)) = self.last_deleted.take() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_task_restore(id, async move { service::restore_task(&pool, id).await });
    }

    /// 记录一条字段级撤销（30 条 LIFO，超出丢最旧）。
    pub(crate) fn push_field_undo(&mut self, undo: FieldUndo) {
        self.field_undo.push(undo);
        if self.field_undo.len() > 30 {
            self.field_undo.remove(0);
        }
    }

    /// 字段级撤销（Ctrl+Z 优先于删除撤销）：弹栈并原样写回；返回是否有可撤销项。
    pub fn undo_field(&mut self) -> bool {
        let Some(pool) = self.pool.clone() else {
            return false;
        };
        let Some(undo) = self.field_undo.pop() else {
            return false;
        };
        match undo {
            FieldUndo::Due { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.due_date = previous;
                }
                self.spawn_task_patch(task_id, async move {
                    service::set_due(&pool, task_id, previous).await
                });
            }
            FieldUndo::Start { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.start_date = previous;
                }
                self.spawn_task_patch(task_id, async move {
                    service::set_start(&pool, task_id, previous).await
                });
            }
            FieldUndo::Priority { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.priority = previous;
                }
                self.spawn_task_patch(task_id, async move {
                    service::set_priority(&pool, task_id, previous).await
                });
            }
            FieldUndo::Done {
                task_id,
                previous_done,
                previous_done_at,
                next_instance,
            } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.done = i32::from(previous_done);
                    task.done_at = previous_done_at;
                }
                let restored_ids = vec![task_id];
                let removed_ids: Vec<i64> = next_instance.into_iter().collect();
                self.spawn_completion_undo(restored_ids, removed_ids, async move {
                    service::restore_completion(&pool, task_id, previous_done, previous_done_at)
                        .await?;
                    // 撤销「完成重复任务」时把推进生成的下一期一并软删，
                    // 否则撤销后列表里会多出一条本不该存在的实例。
                    if let Some(next_id) = next_instance {
                        orbit_core::api::business_api::delete_todo_task(&pool, next_id)
                            .await
                            .map_err(|e| e.to_string())?;
                    }
                    Ok(())
                });
            }
            FieldUndo::Favorite { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.is_favorite = i32::from(previous);
                }
                self.spawn_task_patch(task_id, async move {
                    service::set_favorite(&pool, task_id, previous).await
                });
            }
            FieldUndo::MyDay { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.my_day_date = previous;
                }
                let include = previous.is_some();
                self.spawn_task_patch(task_id, async move {
                    service::set_my_day(&pool, task_id, include).await
                });
            }
            FieldUndo::Project { task_id, previous } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.project_id = previous;
                }
                if let Some(data) = &mut self.detail_data
                    && let Some(detail) = &mut data.detail
                {
                    detail.task.project_id = previous;
                }
                self.spawn_task_patch(task_id, async move {
                    service::set_project(&pool, task_id, previous).await
                });
            }
            FieldUndo::Text {
                task_id,
                previous_title,
                previous_description,
            } => {
                if let Some(task) = self.task_mut(task_id) {
                    task.title = previous_title.clone();
                    task.description = previous_description.clone();
                }
                if let Some(data) = &mut self.detail_data
                    && let Some(detail) = &mut data.detail
                {
                    detail.task.title = previous_title.clone();
                    detail.task.description = previous_description.clone();
                }
                self.detail_title.replace_text(previous_title.clone());
                self.detail_desc
                    .replace_text(previous_description.clone().unwrap_or_default());
                self.spawn_task_patch(task_id, async move {
                    service::update_task_text(&pool, task_id, previous_title, previous_description)
                        .await
                });
            }
            FieldUndo::Batch(batch) => match batch {
                BatchUndo::Complete(items) => {
                    let restored_ids: Vec<i64> = items.iter().map(|item| item.task_id).collect();
                    let removed_ids: Vec<i64> =
                        items.iter().filter_map(|item| item.next_instance).collect();
                    self.spawn_completion_undo(restored_ids, removed_ids, async move {
                        for item in items {
                            service::restore_completion(
                                &pool,
                                item.task_id,
                                item.previous_done,
                                item.previous_done_at,
                            )
                            .await?;
                            if let Some(next_id) = item.next_instance {
                                orbit_core::api::business_api::delete_todo_task(&pool, next_id)
                                    .await
                                    .map_err(|e| e.to_string())?;
                            }
                        }
                        Ok(())
                    });
                }
                BatchUndo::Favorite(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous) in items {
                            service::set_favorite(&pool, id, previous).await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Due(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous) in items {
                            service::set_due(&pool, id, previous).await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Priority(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous) in items {
                            service::set_priority(&pool, id, previous).await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Status(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|item| item.task_id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for item in items {
                            service::restore_status(
                                &pool,
                                item.task_id,
                                item.previous_status,
                                item.previous_done,
                                item.previous_done_at,
                            )
                            .await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::MyDay(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous) in items {
                            service::restore_my_day(&pool, id, previous).await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::PlanDay(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous_start, previous_my_day) in items {
                            service::restore_plan_slot(&pool, id, previous_start, previous_my_day)
                                .await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Project(items) => {
                    let patch_ids: Vec<i64> = items.iter().map(|(id, _, _)| *id).collect();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (id, previous_project, previous_position) in items {
                            service::move_to_project(
                                &pool,
                                id,
                                previous_project,
                                previous_position,
                            )
                            .await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Labels { added, removed } => {
                    let mut patch_ids: Vec<i64> = added
                        .iter()
                        .chain(removed.iter())
                        .map(|(task_id, _)| *task_id)
                        .collect();
                    patch_ids.sort_unstable();
                    patch_ids.dedup();
                    self.spawn_tasks_patch(patch_ids, async move {
                        for (task_id, label_id) in added {
                            service::toggle_task_label(&pool, task_id, label_id, true).await?;
                        }
                        for (task_id, label_id) in removed {
                            service::toggle_task_label(&pool, task_id, label_id, false).await?;
                        }
                        Ok(())
                    });
                }
                BatchUndo::Delete(ids) => {
                    let restore_ids = ids.clone();
                    self.spawn_tasks_restore(restore_ids, async move {
                        for id in ids {
                            service::restore_task(&pool, id).await?;
                        }
                        Ok(())
                    });
                }
            },
        }
        self.rebuild_rows();
        self.push_toast("已撤销上一步", None, ToastKind::Info);
        true
    }

    pub fn restore_trash(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.purge_confirm = None;
        self.spawn_task_restore(id, async move { service::restore_task(&pool, id).await });
        self.open_trash();
    }

    /// 回收站单条恢复：先确认后执行（对齐 GPUI `ConfirmKind::RestoreTrash`）。
    pub fn ask_trash_restore(&mut self, id: i64) {
        let Some(title) = self
            .trash
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.title.clone())
        else {
            return;
        };
        self.purge_confirm = Some(id);
        self.open_danger(
            "trash-restore-one",
            "恢复任务",
            format!("恢复后「{title}」回到原列表与回收站之外的位置。确定恢复？"),
            "恢复",
            0.0,
        );
    }

    /// 回收站单条彻底删除：确认后进入 5s 撤销窗（对齐 GPUI `ConfirmKind::Purge`）。
    pub fn ask_trash_purge(&mut self, id: i64) {
        if !self.trash.iter().any(|task| task.id == id) {
            return;
        }
        self.purge_confirm = Some(id);
        self.open_danger(
            "trash-purge-one",
            "彻底删除任务",
            "任务及其子任务、评论、提醒将一并被清除，删除后 5 秒内可撤销。确定继续？",
            "彻底删除",
            0.0,
        );
    }

    /// 彻底删除：乐观摘行 + 5s 撤销窗；窗口结束才物理 DELETE。
    /// 与 Tauri `trash-page.tsx` 一致——撤销只能在提交前拦截。
    pub fn purge_trash(&mut self, id: i64) {
        let Some(title) = self
            .trash
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.title.clone())
        else {
            return;
        };
        self.flush_pending_purge();
        self.trash.retain(|task| task.id != id);
        self.trash_selected.remove(&id);
        if self.trash_anchor == Some(id) {
            self.trash_anchor = None;
        }
        self.trash_gen = self.trash_gen.wrapping_add(1);
        self.purge_confirm = None;
        self.arm_purge(vec![id], format!("已彻底删除「{title}」"));
    }

    /// 回收站 Shift 区间多选（对齐 GPUI `toggle_trash_selected`）：锚点到当前行整段置入选区。
    pub fn toggle_trash_selected_shift(&mut self, id: i64) {
        if let Some(anchor) = self.trash_anchor
            && let Some(from) = self.trash.iter().position(|task| task.id == anchor)
            && let Some(to) = self.trash.iter().position(|task| task.id == id)
        {
            let (start, end) = if from <= to { (from, to) } else { (to, from) };
            for task in &self.trash[start..=end] {
                self.trash_selected.insert(task.id);
            }
            return;
        }
        self.toggle_trash_selected(id);
    }

    /// 回收站多选切换并更新 Shift 锚点。
    pub fn toggle_trash_selected(&mut self, id: i64) {
        if !self.trash_selected.remove(&id) {
            self.trash_selected.insert(id);
        }
        self.trash_anchor = Some(id);
    }

    pub fn clear_trash_selected(&mut self) {
        self.trash_selected.clear();
        self.trash_anchor = None;
    }

    /// 恢复选中项：逐条恢复后由 `TasksCreated` 回填快照并刷新回收站。
    pub fn restore_trash_selected(&mut self) {
        if self.trash_selected.is_empty() {
            return;
        }
        let ids: Vec<i64> = self
            .trash
            .iter()
            .filter(|task| self.trash_selected.contains(&task.id))
            .map(|task| task.id)
            .collect();
        if ids.is_empty() {
            self.clear_trash_selected();
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.clear_trash_selected();
        self.purge_confirm = None;
        self.spawn_tasks_restore(ids.clone(), async move {
            for id in ids {
                service::restore_task(&pool, id).await?;
            }
            Ok(())
        });
    }

    /// 彻底删除选中项：整体进入 5s 撤销窗。
    pub fn purge_trash_selected(&mut self) {
        let ids: Vec<i64> = self
            .trash
            .iter()
            .filter(|task| self.trash_selected.contains(&task.id))
            .map(|task| task.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        self.flush_pending_purge();
        self.trash.retain(|task| !ids.contains(&task.id));
        self.clear_trash_selected();
        self.purge_confirm = None;
        self.trash_gen = self.trash_gen.wrapping_add(1);
        self.arm_purge(ids, format!("已彻底删除选中 {count} 项"));
    }

    /// 刷新回收站（对齐 GPUI `refresh_trash`：不改变首屏忙碌态）。
    pub fn refresh_trash(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn(async move {
            match service::load_trash(&pool).await {
                Ok(tasks) => Msg::TrashReloaded(tasks),
                Err(error) => Msg::Error(error),
            }
        });
    }

    /// 清空回收站：整批单笔延迟提交（逐条会互相 flush 落库）。
    pub fn purge_all_trash(&mut self) {
        if self.trash.is_empty() {
            return;
        }
        let count = self.trash.len();
        let ids: Vec<i64> = self.trash.iter().map(|task| task.id).collect();
        self.flush_pending_purge();
        self.trash.clear();
        self.clear_trash_selected();
        self.purge_confirm = None;
        self.trash_gen = self.trash_gen.wrapping_add(1);
        self.arm_purge(ids, format!("已清空回收站（{count} 条）"));
    }

    /// 立即清理过期墓碑（Tauri `trash_purge_expired` 同入口；永久保留档 core
    /// 自然跳过，删除尚未同步的墓碑按 guarded 保留并如实提示）。
    pub fn purge_expired_trash(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let (Some(rt), Some(tx), Some(waker)) =
            (self.rt.clone(), self.tx.clone(), self.waker.clone())
        {
            service::kick(&rt, &tx, &waker, async move {
                match service::purge_expired(&pool).await {
                    Ok(stats) => {
                        let message = if stats.purged == 0 {
                            if stats.guarded > 0 {
                                format!("没有可清理的过期任务（{} 条因未同步保留）", stats.guarded)
                            } else {
                                "没有可清理的过期任务".to_string()
                            }
                        } else if stats.guarded > 0 {
                            format!(
                                "已清理 {} 条过期任务（{} 条因未同步保留）",
                                stats.purged, stats.guarded
                            )
                        } else {
                            format!("已清理 {} 条过期任务", stats.purged)
                        };
                        match service::load_trash(&pool).await {
                            Ok(tasks) => Msg::TrashRefreshed { tasks, message },
                            Err(error) => Msg::Error(error),
                        }
                    }
                    Err(error) => Msg::Error(error),
                }
            });
        }
    }

    fn arm_purge(&mut self, ids: Vec<i64>, message: String) {
        self.purge_generation = self.purge_generation.wrapping_add(1);
        let generation = self.purge_generation;
        self.pending_purge = Some(PendingPurge { ids, generation });
        self.push_toast_full(
            message,
            None,
            ToastKind::Info,
            PURGE_UNDO_SECONDS,
            None,
            vec![("撤销".to_string(), ToastAction::UndoPurge)],
        );
        // 定时器只发代次：撤销/新一笔会让旧代次失效，apply 校验后才提交。
        if let (Some(rt), Some(tx), Some(waker)) =
            (self.rt.clone(), self.tx.clone(), self.waker.clone())
        {
            service::kick(&rt, &tx, &waker, async move {
                tokio::time::sleep(std::time::Duration::from_millis(
                    ((PURGE_UNDO_SECONDS + 0.1) * 1000.0) as u64,
                ))
                .await;
                Msg::PurgeDeadline(generation)
            });
        }
    }

    /// 立即提交上一笔（新的彻底删除/清空开始时调用，单槽位口径）。
    fn flush_pending_purge(&mut self) {
        if let Some(pending) = self.pending_purge.take() {
            self.commit_purge(pending.ids);
            self.drop_undo_toasts();
        }
    }

    fn commit_purge(&mut self, ids: Vec<i64>) {
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_quiet_write(async move { service::purge_ids(&pool, ids).await.map(|_| ()) });
    }

    fn drop_undo_toasts(&mut self) {
        self.toasts.retain(|toast| {
            !toast
                .actions
                .iter()
                .any(|(_, action)| matches!(action, ToastAction::UndoPurge))
        });
    }

    /// 撤销窗口内恢复：行从未物理删除，重载回收站即可原样回来。
    pub fn undo_pending_purge(&mut self) {
        let Some(pending) = self.pending_purge.take() else {
            return;
        };
        self.drop_undo_toasts();
        let count = pending.ids.len();
        self.push_toast(
            if count == 1 {
                "已恢复任务".to_string()
            } else {
                format!("已恢复 {count} 条任务")
            },
            None,
            ToastKind::Success,
        );
        self.open_trash();
    }

    /// 撤销窗口到期：代次匹配才提交（撤销/新一笔会让旧定时器失效）。
    pub fn purge_deadline(&mut self, generation: u64) {
        let matches = self
            .pending_purge
            .as_ref()
            .is_some_and(|pending| pending.generation == generation);
        if !matches {
            return;
        }
        if let Some(pending) = self.pending_purge.take() {
            self.commit_purge(pending.ids);
            self.drop_undo_toasts();
        }
    }

    pub fn open_detail(&mut self, id: i64) {
        let Some(task) = self.task(id) else {
            return;
        };
        let title = task.title.clone();
        let description = task.description.clone().unwrap_or_default();
        self.detail_title = TextEdit::new(title);
        self.detail_desc = TextEdit::new(description);
        self.detail_desc_editing = false;
        self.subtask_input = TextEdit::new("");
        self.subtask_parent_uuid = None;
        self.subtask_parent_label = String::new();
        self.comment_input = TextEdit::new("");
        self.label_input = TextEdit::new("");
        self.reminder_input = TextEdit::new("");
        self.due_input = TextEdit::new("");
        self.detail_data = None;
        self.detail_project_open = false;
        self.detail_labels_open = false;
        self.detail_repeat_open = false;
        self.relation_input = TextEdit::new("");
        self.detail_activity_limit = 30;
        self.selected = Some(id);
        self.detail_open = true;
        self.desc_hover_since = None;
        self.desc_preview_open = false;
        self.desc_content_h.set(0.0);
        self.load_detail(id);
    }

    /// 描述区块 hover 进出：进入记起点（防呆延迟后开预览），移出立即收起。
    pub fn set_desc_hover(&mut self, inside: bool) {
        if inside {
            if self.desc_hover_since.is_none() {
                self.desc_hover_since = Some(self.anim_t);
            }
        } else {
            self.desc_hover_since = None;
            self.desc_preview_open = false;
        }
    }

    /// 每帧推进：停留满延迟且内容确有溢出才开全量预览（对齐 Tauri 300–3000ms 档）。
    pub fn tick_desc_preview(&mut self) -> bool {
        let Some(since) = self.desc_hover_since else {
            return false;
        };
        if self.desc_preview_open || !self.desc_preview_enabled {
            return false;
        }
        let elapsed_ms = (self.anim_t - since) * 1000.0;
        if elapsed_ms >= self.desc_preview_delay_ms as f64 && self.desc_content_h.get() > 257.0 {
            self.desc_preview_open = true;
            return true;
        }
        elapsed_ms < self.desc_preview_delay_ms as f64
    }

    /// 详情装载结果应用：非编辑态同步描述文本（列表模型不带 description）。
    fn apply_detail_data(&mut self, data: service::DetailData) {
        if self.selected != Some(data.task_id) {
            return;
        }
        if !self.detail_desc_editing
            && let Some(detail) = &data.detail
        {
            let description = detail.task.description.clone().unwrap_or_default();
            if self.detail_desc.text != description {
                self.detail_desc = TextEdit::new(description);
            }
        }
        // 图片附件：进入详情时按需解码缩略图（内容寻址，跨任务复用）。
        let pending: Vec<String> = data
            .attachments
            .iter()
            .filter(|item| item.is_local_cached != 0 && item.mime_type.starts_with("image/"))
            .map(|item| item.hash.clone())
            .filter(|hash| {
                !self.attachment_thumbs.contains_key(hash) && !self.attachment_failed.contains(hash)
            })
            .collect();
        self.detail_data = Some(data);
        for hash in pending {
            self.load_attachment_thumb(hash);
        }
    }

    /// 读取并解一张附件缩略图（worker 解码完成经 waker 唤醒重绘）。
    fn load_attachment_thumb(&mut self, hash: String) {
        let (Some(cache), Some(pool)) = (self.images.clone(), self.pool.clone()) else {
            return;
        };
        let dir = self
            .data_dir
            .join("attachments")
            .to_string_lossy()
            .into_owned();
        self.spawn(async move {
            match orbit_core::api::asset_api::read_task_attachment(&pool, &dir, &hash).await {
                Ok(bytes) => Msg::AttachmentImage {
                    hash,
                    image: cache.load(bytes),
                },
                Err(_) => Msg::AttachmentImageFailed(hash),
            }
        });
    }

    /// 打开附件 lightbox（仅图片；名称用于顶栏标题）。
    pub fn open_attachment_preview(&mut self, hash: String, name: String) {
        self.attachment_preview = Some((hash, name));
    }

    pub fn close_attachment_preview(&mut self) {
        self.attachment_preview = None;
    }

    /// 装载当前详情（切换任务时丢弃旧结果由 apply 校验 task_id）。
    pub fn load_detail(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.detail_loading = true;
        let limit = self.detail_activity_limit;
        self.spawn(async move {
            match service::load_detail_with_activity(&pool, id, limit).await {
                Ok(data) => Msg::Detail(Box::new(data)),
                Err(e) => Msg::Error(e),
            }
        });
    }

    pub fn close_detail(&mut self) {
        self.detail_open = false;
        self.selected = None;
        self.detail_data = None;
        self.detail_project_open = false;
        self.detail_labels_open = false;
        self.detail_repeat_open = false;
        // 释放关联搜索的全表小写索引（料想只在详情打开时存在）。
        *self.relation_index.borrow_mut() = None;
    }

    // ── 详情关联写路径 ──────────────────────────────────────────────────────

    /// 详情写路径：成功后只重载详情包；`Msg::DetailPatched`
    /// 用 `Snapshot::patch_from_detail` 原地更新快照的任务行与只读投影，不再整量
    /// 重查首屏快照（100k 库下最贵的写后路径）。仅用于不会新增任务/全局实体的写：
    /// 新建标签走 `spawn_detail_write_with_labels`，子任务转独立任务与重复任务完成
    /// 派生下一期走多任务局部收敛通道。
    fn spawn_detail_write<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        // 覆盖标记：局部 patch 已直接收敛快照，随后 1s 内到达的 db-change 事件视为
        // 已覆盖，避免再触发一次整量 reload。
        self.last_reload_started = Some(std::time::Instant::now());
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => match service::load_detail(&pool, task_id).await {
                    Ok(data) => Msg::DetailPatched(Box::new(data)),
                    Err(e) => Msg::Error(e),
                },
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 详情写路径（局部 patch + 标签域重载）：写成功后重载详情包与标签表，用于
    /// 新建标签并挂到当前任务（全局标签表变化但任务行已在快照里）。
    fn spawn_detail_write_with_labels<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    let detail = match service::load_detail(&pool, task_id).await {
                        Ok(data) => data,
                        Err(e) => return Msg::Error(e),
                    };
                    let labels = match service::load_labels(&pool).await {
                        Ok(labels) => labels,
                        Err(e) => return Msg::Error(e),
                    };
                    Msg::DetailPatchedWithLabels {
                        data: Box::new(detail),
                        labels,
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    /// 统计页是否已装载增量索引（未装载时本地写不维护统计，零开销）。
    fn stats_loaded(&self) -> bool {
        self.stats_index.is_some() && self.stats_data.is_some()
    }

    fn stats_fact_of(
        item: &orbit_core::models::business::TodoTaskListItem,
    ) -> orbit_core::api::stats_api::StatsTaskFact {
        orbit_core::api::stats_api::StatsTaskFact::from_fields(
            item.done,
            item.done_at,
            item.project_id,
            item.priority,
        )
    }

    fn stats_facts_for_ids(
        &self,
        ids: &[i64],
    ) -> Vec<Option<orbit_core::api::stats_api::StatsTaskFact>> {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return vec![None; ids.len()];
        };
        ids.iter()
            .map(|id| {
                snapshot
                    .task_by_id
                    .get(id)
                    .and_then(|&index| snapshot.tasks.get(index))
                    .map(Self::stats_fact_of)
            })
            .collect()
    }

    fn begin_stats_tracking(
        &self,
        ids: &[i64],
    ) -> Option<Vec<Option<orbit_core::api::stats_api::StatsTaskFact>>> {
        self.stats_loaded().then(|| self.stats_facts_for_ids(ids))
    }

    fn finish_stats_tracking(
        &mut self,
        ids: &[i64],
        before: Option<Vec<Option<orbit_core::api::stats_api::StatsTaskFact>>>,
    ) {
        let Some(before) = before else {
            return;
        };
        let after = self.stats_facts_for_ids(ids);
        let changes = before.into_iter().zip(after).collect::<Vec<_>>();
        self.record_stats_changes(changes);
    }

    /// 本地任务写后按差量续期统计聚合；增量不支持（跨日/缺项目元数据/年份窗口）时
    /// 丢弃缓存并在统计页打开时自动重拉（与 GPUI `absorbe_local_changes` 同口径）。
    fn record_stats_changes(
        &mut self,
        changes: Vec<(
            Option<orbit_core::api::stats_api::StatsTaskFact>,
            Option<orbit_core::api::stats_api::StatsTaskFact>,
        )>,
    ) {
        if changes.is_empty() || !self.stats_loaded() {
            return;
        }
        let project_ids: Vec<i64> = changes
            .iter()
            .flat_map(|(old, new)| {
                [
                    old.and_then(|fact| fact.project_id),
                    new.and_then(|fact| fact.project_id),
                ]
            })
            .flatten()
            .collect();
        let mut projects: Vec<orbit_core::api::stats_api::StatsProjectFact> = Vec::new();
        if let Some(snapshot) = &self.snapshot {
            for id in project_ids {
                if projects.iter().any(|project| project.id == id) {
                    continue;
                }
                if let Some(project) = snapshot
                    .project_index
                    .get(&id)
                    .and_then(|&index| snapshot.projects.get(index))
                {
                    projects.push(orbit_core::api::stats_api::StatsProjectFact {
                        id: project.id,
                        uuid: project.uuid.clone(),
                        title: project.title.clone(),
                        hex_color: project.hex_color.clone(),
                    });
                }
            }
        }
        let now_ms = logic::now_ms();
        let mut ok = true;
        {
            let (Some(index), Some(aggregate)) =
                (self.stats_index.as_mut(), self.stats_data.as_mut())
            else {
                return;
            };
            for (old, new) in changes {
                let change = orbit_core::api::stats_api::StatsTaskChange {
                    old,
                    new,
                    projects: projects.clone(),
                    now_ms,
                };
                if !index.apply_task_change(aggregate, &change) {
                    ok = false;
                    break;
                }
            }
        }
        self.stats_gen = self.stats_gen.wrapping_add(1);
        if !ok {
            self.stats_index = None;
            self.stats_data = None;
            if self.page == Page::Stats {
                self.load_stats();
            }
        }
    }

    fn invalidate_stats(&mut self) {
        if self.stats_index.is_none() && self.stats_data.is_none() {
            return;
        }
        self.stats_index = None;
        self.stats_data = None;
        self.stats_gen = self.stats_gen.wrapping_add(1);
        if self.page == Page::Stats {
            self.load_stats();
        }
    }

    /// 用详情包局部 patch 快照；成功时推进快照代次（派生缓存失效）。
    /// 返回是否收敛。
    pub(crate) fn apply_detail_patch(&mut self, data: &service::DetailData) -> bool {
        let ids = [data.task_id];
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if !snapshot.patch_from_detail(data) {
            return false;
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_dirty_ids.push(data.task_id);
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 新建任务局部收敛：把详情任务行插入快照（或更新已存在行）并推进代际。
    pub(crate) fn apply_detail_upsert(&mut self, data: &service::DetailData) -> bool {
        let ids = [data.task_id];
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if !snapshot.upsert_from_detail(data) {
            return false;
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        // 新任务插到快照首位会推移所有基线下标：置全量重建标记。
        self.base_needs_full = true;
        self.base_dirty_ids.clear();
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 项目域局部收敛：替换项目/归档/待回顾并推进代际；快照未就绪返回 false。
    pub(crate) fn apply_project_patch(&mut self, patch: service::ProjectPatch) -> bool {
        let base_synced = self.snapshot.is_some()
            && self.base_gen == self.snapshot_gen
            && !self.base_needs_full
            && self.base_dirty_ids.is_empty()
            && self.count_dirty.is_empty();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        snapshot.apply_project_patch(patch);
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        // 项目实体不进 TaskRef（只存 project id）：基线行保持有效，不重扫任务表。
        if base_synced {
            self.base_gen = self.snapshot_gen;
        }
        // 项目名/色值变化影响统计分布：统计缓存失效并按需重拉。
        self.invalidate_stats();
        true
    }

    /// 批量单任务写局部收敛：先校验全部详情包，再逐个原地更新快照行与投影并只推进一次代际。
    pub(crate) fn apply_details_patch(&mut self, details: &[service::DetailData]) -> bool {
        let ids: Vec<i64> = details.iter().map(|data| data.task_id).collect();
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if !snapshot.patch_tasks_from_details(details) {
            return false;
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_dirty_ids
            .extend(details.iter().map(|data| data.task_id));
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 完成/撤销合并局部收敛：已有行 patch + 新建下一期 upsert。
    pub(crate) fn apply_details_patch_upsert(
        &mut self,
        patched: &[service::DetailData],
        upserted: &[service::DetailData],
    ) -> bool {
        let ids: Vec<i64> = patched
            .iter()
            .chain(upserted.iter())
            .map(|data| data.task_id)
            .collect();
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if !snapshot.patch_and_upsert_details(patched, upserted) {
            return false;
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_needs_full = true;
        self.base_dirty_ids.clear();
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 完成撤销合并局部收敛：恢复行 patch + 派生下一期摘除。
    pub(crate) fn apply_details_patch_remove(
        &mut self,
        patched: &[service::DetailData],
        removed: &[i64],
    ) -> bool {
        let ids: Vec<i64> = patched
            .iter()
            .map(|data| data.task_id)
            .chain(removed.iter().copied())
            .collect();
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if !snapshot.patch_and_remove_details(patched, removed) {
            return false;
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_needs_full = true;
        self.base_dirty_ids.clear();
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 批量恢复局部收敛：先校验全部详情包，再逐个 upsert 回快照并只推进一次代际。
    pub(crate) fn apply_details_upsert(&mut self, details: &[service::DetailData]) -> bool {
        let valid = details.iter().all(|data| {
            data.detail
                .as_ref()
                .is_some_and(|detail| detail.task.id == data.task_id && detail.task.is_deleted == 0)
        });
        if !valid {
            return false;
        }
        let ids: Vec<i64> = details.iter().map(|data| data.task_id).collect();
        let stats_before = self.begin_stats_tracking(&ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        for data in details {
            if !snapshot.upsert_from_detail(data) {
                return false;
            }
        }
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        self.base_needs_full = true;
        self.base_dirty_ids.clear();
        self.finish_stats_tracking(&ids, stats_before);
        true
    }

    /// 删除局部收敛：从快照摘除任务行并清理该任务投影（O(1) swap_remove，
    /// 基线行按同一下标序列同步，不整表重建）。
    pub(crate) fn apply_detail_remove(&mut self, ids: &[i64]) -> bool {
        let base_synced = self.snapshot.as_ref().is_some_and(|snapshot| {
            self.base_gen == self.snapshot_gen
                && !self.base_needs_full
                && self.base_dirty_ids.is_empty()
                && self.count_dirty.is_empty()
                && self.base_refs.len() == snapshot.tasks.len()
        });
        let stats_before = self.begin_stats_tracking(ids);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        let Some(removed_indices) = snapshot.remove_tasks_tracked(ids) else {
            return false;
        };
        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
        if base_synced {
            self.task_refs = std::rc::Rc::new(Vec::new());
            let mut synced = false;
            if let Some(refs) = std::rc::Rc::get_mut(&mut self.base_refs) {
                for idx in removed_indices {
                    if idx < refs.len() {
                        refs.swap_remove(idx);
                        if idx < refs.len() {
                            refs[idx].idx = idx;
                            refs[idx].row_idx = idx;
                        }
                    }
                }
                synced = true;
                self.base_gen = self.snapshot_gen;
                if let Some(snapshot) = &self.snapshot {
                    self.base_key = (
                        snapshot.tasks.len(),
                        snapshot.tasks.first().map(|t| t.id).unwrap_or(0),
                        snapshot.tasks.last().map(|t| t.id).unwrap_or(0),
                        snapshot.all,
                    );
                }
            }
            if !synced {
                self.base_needs_full = true;
            }
        } else {
            self.base_needs_full = true;
        }
        self.finish_stats_tracking(ids, stats_before);
        true
    }

    pub fn toggle_task_label(&mut self, label_id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let linked = self
            .detail_data
            .as_ref()
            .and_then(|d| d.detail.as_ref())
            .is_some_and(|d| d.labels.iter().any(|l| l.label.id == label_id));
        self.spawn_detail_write(async move {
            service::toggle_task_label(&pool, task_id, label_id, linked).await
        });
    }

    /// 详情「新建标签」：回车创建并立即挂到当前任务。
    pub fn create_and_attach_label(&mut self) {
        let title = self.label_input.text.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        self.label_input = TextEdit::new("");
        // 新建标签只新增全局标签表行，任务行已在快照里；随详情包一起重载标签表。
        self.spawn_detail_write_with_labels(async move {
            let palette = ["#3b82f6", "#f59e0b", "#ef4444", "#10b981", "#8b5cf6"];
            let color = palette[(task_id as usize) % palette.len()].to_string();
            let label_id = service::create_label(&pool, title, Some(color)).await?;
            service::toggle_task_label(&pool, task_id, label_id, false).await
        });
    }

    pub fn add_subtask(&mut self) {
        let title = self.subtask_input.text.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let parent = self.subtask_parent_uuid.clone();
        self.subtask_input = TextEdit::new("");
        self.spawn_detail_write(async move {
            service::create_subtask_under(&pool, task_id, title, parent).await
        });
    }

    /// 进入「添加到某子任务下」模式：清空输入并聚焦底部子任务输入。
    pub fn begin_subtask_child(&mut self, parent_uuid: String, title: &str, tx: &mut rune::Tx) {
        self.subtask_parent_uuid = Some(parent_uuid);
        self.subtask_parent_label = title.to_string();
        self.subtask_input = TextEdit::new("");
        tx.focus("subtask-add-input", false);
        tx.request_poll();
    }

    pub fn clear_subtask_parent(&mut self) {
        self.subtask_parent_uuid = None;
        self.subtask_parent_label = String::new();
    }

    /// 上移一级：挂到当前父的父下（父为顶层时 Some(None) 语义）。
    pub fn move_subtask_up(&mut self, id: i64, grandparent_uuid: Option<String>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move {
            service::set_subtask_parent(&pool, id, grandparent_uuid).await
        });
    }

    /// 子任务转为独立任务（core 建新任务 + 清子任务行）。
    pub fn promote_subtask(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        // 父任务详情（子任务摘除投影）+ 新建独立任务详情一次 upsert 局部收敛。
        self.spawn_tasks_create(async move {
            let new_id = service::promote_subtask(&pool, id).await?;
            Ok(vec![task_id, new_id])
        });
        self.push_toast("已转为独立任务", None, ToastKind::Success);
    }

    /// 子任务行「⋯」菜单：添加子级 / 上移一级 / 转为独立任务 / 删除。
    pub fn open_subtask_menu(
        &mut self,
        id: i64,
        parent_uuid: Option<String>,
        grandparent_uuid: Option<String>,
        title: String,
        tx: &mut rune::Tx,
    ) {
        let mut menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("subtask:child", "添加子级"))
            .item(rune::PopupItem::new("subtask:promote", "转为独立任务"));
        if parent_uuid.is_some() {
            menu = menu.item(rune::PopupItem::new("subtask:up", "上移一级"));
        }
        menu = menu.item(rune::PopupItem::new("subtask:delete", "删除"));
        tx.popup_menu(
            menu,
            format!("subtask-menu-{id}"),
            move |s: &mut State, picked, tx| match picked {
                Some("subtask:child") => {
                    if let Some(parent) = parent_uuid.clone() {
                        s.begin_subtask_child(parent, &title, tx);
                    }
                }
                Some("subtask:up") => s.move_subtask_up(id, grandparent_uuid.clone()),
                Some("subtask:promote") => s.promote_subtask(id),
                Some("subtask:delete") => s.ask_delete_subtask(id, &title),
                _ => {}
            },
        );
    }

    /// 子任务删除二次确认（R52：与附件移除一样先确认再写库）。
    pub fn ask_delete_subtask(&mut self, id: i64, title: &str) {
        let name = if title.trim().is_empty() {
            "该子任务".to_string()
        } else {
            format!("「{}」", title.trim())
        };
        self.simple_confirm = Some(SimpleConfirm {
            kind: "subtask-delete",
            title: "删除子任务",
            message: format!("确定删除子任务{name}吗？删除后不可恢复。"),
            confirm_label: "删除",
            aux: false,
            target: Some(id),
        });
    }

    pub fn toggle_subtask(&mut self, id: i64, done: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::toggle_subtask(&pool, id, done).await });
    }

    pub fn delete_subtask(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::delete_subtask(&pool, id).await });
    }

    /// 子任务行内重命名：进入编辑态（草稿预填当前标题）。
    pub fn begin_subtask_edit(&mut self, id: i64, title: &str) {
        self.subtask_edit_id = Some(id);
        self.subtask_edit_input = TextEdit::new(title);
    }

    pub fn cancel_subtask_edit(&mut self) {
        self.subtask_edit_id = None;
        self.subtask_edit_input = TextEdit::new("");
    }

    /// 提交重命名：空标题视为取消；成功后关编辑态并重载详情。
    pub fn commit_subtask_edit(&mut self) {
        let Some(id) = self.subtask_edit_id else {
            return;
        };
        let title = self.subtask_edit_input.text.trim().to_string();
        if title.is_empty() {
            self.cancel_subtask_edit();
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.subtask_edit_id = None;
        self.subtask_edit_input = TextEdit::new("");
        self.spawn_detail_write(async move { service::update_subtask(&pool, id, title).await });
    }

    pub fn add_comment(&mut self) {
        let content = self.comment_input.text.trim().to_string();
        if content.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        self.comment_input = TextEdit::new("");
        self.spawn_detail_write(
            async move { service::create_comment(&pool, task_id, content).await },
        );
    }

    pub fn delete_comment(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::delete_comment(&pool, id).await });
    }

    /// 评论删除二次确认（Tauri ConfirmPopover 同口径：先问再删）。
    pub fn open_comment_delete(&mut self, id: i64) {
        self.comment_delete_confirm = Some(id);
    }

    pub fn close_comment_delete(&mut self) {
        self.comment_delete_confirm = None;
    }

    pub fn confirm_comment_delete(&mut self) {
        if let Some(id) = self.comment_delete_confirm.take() {
            self.delete_comment(id);
        }
    }

    /// 提醒：输入 `YYYY-MM-DD HH:mm`，空则默认 1 小时后；非法输入显式报错不静默改写。
    pub fn add_reminder(&mut self) {
        let raw = self.reminder_input.text.trim().to_string();
        let remind_at = if raw.is_empty() {
            chrono::Local::now().timestamp_millis() + 3_600_000
        } else {
            match logic::parse_local_datetime(&raw) {
                Some(at) => at,
                None => {
                    self.push_toast(
                        "提醒时间格式不正确（YYYY-MM-DD HH:mm）",
                        None,
                        ToastKind::Error,
                    );
                    return;
                }
            }
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        self.reminder_input = TextEdit::new("");
        self.spawn_detail_write(async move {
            service::create_reminder(&pool, task_id, remind_at).await
        });
    }

    pub fn delete_reminder(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::delete_reminder(&pool, id).await });
    }

    /// 提醒删除二次确认（Tauri ConfirmPopover 同口径）。
    pub fn open_reminder_delete(&mut self, id: i64) {
        self.reminder_delete_confirm = Some(id);
    }

    pub fn close_reminder_delete(&mut self) {
        self.reminder_delete_confirm = None;
    }

    pub fn confirm_reminder_delete(&mut self) {
        if let Some(id) = self.reminder_delete_confirm.take() {
            self.delete_reminder(id);
        }
    }

    /// 详情日期：输入 `YYYY-MM-DD HH:mm`；空 = 清除。
    pub fn set_due_from_input(&mut self) {
        let raw = self.due_input.text.trim().to_string();
        let due = logic::parse_local_datetime(&raw);
        let Some(id) = self.selected else {
            return;
        };
        self.set_due(id, due);
        self.due_input = TextEdit::new("");
    }

    /// 重复档位循环：无 → 每天 → 每周 → 工作日 → 每月 → 每年。
    pub fn cycle_repeat(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let current = self
            .detail_data
            .as_ref()
            .and_then(|d| d.detail.as_ref())
            .map(|d| {
                (
                    d.task.repeat_mode,
                    d.task.repeat_after,
                    d.task.repeat_weekdays,
                )
            })
            .unwrap_or((0, 1, 0));
        let (mode, after, weekdays) = logic::next_repeat_preset(current);
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move {
            service::set_repeat(&pool, id, mode, after, weekdays, 0, 0, 0, 0, 0).await
        });
    }

    /// 提醒预设：直接按相对档位创建（1 小时后 / 今晚 18:00 / 明天 9:00 / 3 天后 9:00）。
    pub fn add_reminder_preset(&mut self, preset: u8) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let now = chrono::Local::now();
        let remind_at = match preset {
            0 => now.timestamp_millis() + 3_600_000,
            1 => logic::due_at_local(0, 18),
            2 => logic::due_at_local(1, 9),
            _ => logic::due_at_local(3, 9),
        };
        if remind_at <= now.timestamp_millis() {
            self.push_toast("提醒时间已过，请选更晚的档位", None, ToastKind::Error);
            return;
        }
        self.spawn_detail_write(async move {
            service::create_reminder(&pool, task_id, remind_at).await
        });
    }

    /// 按绝对时刻创建提醒（相对截止档：结束时/09:00/前 1h·30m·15m）。
    pub fn add_reminder_at(&mut self, remind_at: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        if remind_at <= logic::now_ms() {
            self.push_toast("提醒时间已过，请选更晚的档位", None, ToastKind::Error);
            return;
        }
        self.spawn_detail_write(async move {
            service::create_reminder(&pool, task_id, remind_at).await
        });
    }

    /// 打开提醒行内编辑：时间草稿 + 持续提醒开关/间隔（todo_reminders 行级字段）。
    pub fn open_reminder_editor(
        &mut self,
        id: i64,
        remind_at: i64,
        is_constant: bool,
        interval_min: i64,
    ) {
        self.reminder_edit_id = Some(id);
        self.reminder_edit_input = TextEdit::new(logic::format_local_datetime(remind_at));
        self.reminder_constant = is_constant;
        self.reminder_interval_min = interval_min.clamp(1, 60);
    }

    pub fn cancel_reminder_editor(&mut self) {
        self.reminder_edit_id = None;
    }

    pub fn set_reminder_constant(&mut self, value: bool) {
        self.reminder_constant = value;
    }

    pub fn set_reminder_interval(&mut self, minutes: i64) {
        self.reminder_interval_min = minutes.clamp(1, 60);
    }

    /// 保存提醒编辑：删旧建新（沿用/更新持续提醒属性）。
    pub fn save_reminder_editor(&mut self) {
        let Some(id) = self.reminder_edit_id else {
            return;
        };
        let (Some(pool), Some(task_id)) = (self.pool.clone(), self.selected) else {
            return;
        };
        let raw = self.reminder_edit_input.text.trim().to_string();
        let Some(remind_at) = logic::parse_local_datetime(&raw) else {
            self.push_toast(
                "提醒时间格式不正确（YYYY-MM-DD HH:mm）",
                None,
                ToastKind::Error,
            );
            return;
        };
        let is_constant = self.reminder_constant;
        let input = orbit_core::models::business::TodoReminderCreateInput {
            task_id,
            remind_at,
            is_constant: i32::from(is_constant),
            constant_interval_ms: orbit_core::models::business::clamp_constant_interval_ms(
                self.reminder_interval_min * 60_000,
            ),
        };
        self.reminder_edit_id = None;
        self.spawn_detail_write(async move {
            service::snooze_reminder(&pool, id, input).await.map(|_| ())
        });
    }

    // ── 重复规则结构化编辑 ──────────────────────────────────────────────────

    /// 点击「重复」属性：把当前规则装入草稿并就地展开编辑器。
    /// 详情重复编辑器打开/收起：按任务八列反推草稿（周档掩码恰为工作日时落「工作日」）。
    pub fn open_repeat_editor(&mut self) {
        if !self.detail_repeat_open {
            self.create_repeat_open = false; // 两个入口互斥，避免共用草稿串写
            let current = self
                .detail_data
                .as_ref()
                .and_then(|d| d.detail.as_ref())
                .map(|d| {
                    logic::RepeatDraft::from_columns(
                        d.task.repeat_mode,
                        d.task.repeat_after,
                        d.task.repeat_weekdays,
                        d.task.repeat_end_type,
                        d.task.repeat_end_param,
                        d.task.repeat_from_done,
                        d.task.repeat_month_mode,
                        d.task.repeat_nth_week,
                    )
                })
                .unwrap_or_default();
            self.apply_repeat_draft(current);
            self.repeat_target = 0;
        }
        self.detail_repeat_open = !self.detail_repeat_open;
    }

    /// 新建抽屉重复编辑器展开/收起（展开时把抽屉草稿载入共用编辑态）。
    pub fn toggle_create_repeat(&mut self) {
        if self.create_repeat_open {
            self.create_repeat_open = false;
            return;
        }
        self.apply_repeat_draft(self.create_repeat);
        self.detail_repeat_open = false; // 两个入口互斥，避免共用草稿串写
        self.repeat_target = 1;
        self.create_repeat_open = true;
    }

    /// 草稿载入编辑器工作字段（结束日期输入同步格式化）。
    fn apply_repeat_draft(&mut self, draft: logic::RepeatDraft) {
        self.repeat_draft_mode = draft.slot.clamp(0, 5);
        self.repeat_draft_after = draft.after.max(1);
        self.repeat_draft_weekdays = draft.weekdays;
        self.repeat_draft_end_type = draft.end_type.clamp(0, 2);
        self.repeat_draft_end_param = draft.end_param.max(0);
        self.repeat_draft_from_done = draft.from_done;
        self.repeat_draft_month_mode = draft.month_mode.clamp(0, 1);
        self.repeat_draft_nth_week = draft.nth_week.clamp(0, 6);
        self.repeat_end_input = TextEdit::new(
            if self.repeat_draft_end_type == 1 && self.repeat_draft_end_param > 0 {
                logic::format_local_date(self.repeat_draft_end_param)
            } else {
                String::new()
            },
        );
    }

    /// 编辑器收起（详情/新建按写回目标分流）。
    pub fn close_repeat_editor(&mut self) {
        if self.repeat_target == 1 {
            self.create_repeat_open = false;
        } else {
            self.detail_repeat_open = false;
        }
    }

    pub fn set_repeat_draft_mode(&mut self, mode: i32) {
        self.repeat_draft_mode = mode;
        if mode != 4 {
            self.repeat_draft_month_mode = 0;
        }
        if mode != 2 && mode != 3 {
            // 每周掩码只在「每周/工作日」生效；月第 N 个周X 复用单 bit，保存时再收窄。
        }
    }

    pub fn adjust_repeat_after(&mut self, delta: i64) {
        self.repeat_draft_after = (self.repeat_draft_after + delta).clamp(1, 365);
    }

    pub fn toggle_repeat_weekday(&mut self, weekday: i32) {
        if self.repeat_draft_mode == 4 && self.repeat_draft_month_mode == 1 {
            // 「每月第 N 个周X」只能选一个星期：点选即单选取代。
            self.repeat_draft_weekdays = 1 << weekday;
        } else {
            self.repeat_draft_weekdays ^= 1 << weekday;
        }
    }

    /// 结束条件档：0 永不 / 1 按日期 / 2 按次数（切档时补默认参数）。
    pub fn set_repeat_end_type(&mut self, end_type: i32) {
        self.repeat_draft_end_type = end_type.clamp(0, 2);
        match self.repeat_draft_end_type {
            1 if self.repeat_draft_end_param <= 0 => {
                let today = logic::day_start(logic::now_ms());
                self.repeat_draft_end_param = today + 30 * 86_400_000;
                self.repeat_end_input =
                    TextEdit::new(logic::format_local_date(self.repeat_draft_end_param));
            }
            2 if self.repeat_draft_end_param <= 0 => self.repeat_draft_end_param = 3,
            _ => {}
        }
    }

    pub fn adjust_repeat_end_param(&mut self, delta: i64) {
        self.repeat_draft_end_param = (self.repeat_draft_end_param + delta).clamp(1, 999);
    }

    pub fn toggle_repeat_from_done(&mut self) {
        self.repeat_draft_from_done = !self.repeat_draft_from_done;
    }

    pub fn set_repeat_month_mode(&mut self, mode: i32) {
        self.repeat_draft_month_mode = mode.clamp(0, 1);
        if self.repeat_draft_month_mode == 1 && self.repeat_draft_weekdays == 0 {
            self.repeat_draft_weekdays = 1; // 默认周一
        }
    }

    pub fn set_repeat_nth_week(&mut self, nth: i32) {
        self.repeat_draft_nth_week = nth.clamp(1, 6);
    }

    /// 保存重复草稿：新建目标写回抽屉草稿，详情目标一次性落库（八列收敛）。
    pub fn save_repeat_draft(&mut self) {
        let mut draft = logic::RepeatDraft {
            slot: self.repeat_draft_mode,
            after: self.repeat_draft_after.max(1),
            weekdays: self.repeat_draft_weekdays,
            end_type: self.repeat_draft_end_type,
            end_param: self.repeat_draft_end_param,
            from_done: self.repeat_draft_from_done,
            month_mode: self.repeat_draft_month_mode,
            nth_week: self.repeat_draft_nth_week,
        };
        // 日期型结束条件解析到当天末刻；解析失败回落「永不」。
        if draft.end_type == 1 {
            match logic::parse_local_date(self.repeat_end_input.text.trim()) {
                Some(day) => draft.end_param = day + 86_400_000 - 1,
                None => {
                    draft.end_type = 0;
                    draft.end_param = 0;
                }
            }
        }
        if draft.slot <= 0 {
            draft.end_type = 0;
            draft.end_param = 0;
        }
        if self.repeat_target == 1 {
            self.create_repeat = draft;
            self.create_repeat_open = false;
            return;
        }
        let Some(id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.detail_repeat_open = false;
        let columns = draft.columns();
        self.spawn_detail_write(async move {
            service::set_repeat(
                &pool,
                id,
                columns.mode,
                columns.after,
                columns.weekdays,
                columns.end_type,
                columns.end_param,
                columns.from_done,
                columns.month_mode,
                columns.nth_week,
            )
            .await
        });
    }

    // ── 详情关联任务 ────────────────────────────────────────────────────────

    /// 关联候选：标题包含输入的未删除任务（排除本任务，取前 8 条）。
    ///
    /// 走按 `snapshot_gen` 缓存的小写索引：首次搜索建一次（20k/50k 单遍），
    /// 之后逐键只做 `contains`，不再全表 `to_lowercase` 分配；输入清空即释放。
    pub fn relation_candidates(&self) -> Vec<(i64, String)> {
        let keyword = self.relation_input.text.trim().to_lowercase();
        if keyword.is_empty() {
            *self.relation_index.borrow_mut() = None;
            return Vec::new();
        }
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut cache = self.relation_index.borrow_mut();
        let stale = cache
            .as_ref()
            .is_none_or(|(generation, _)| *generation != self.snapshot_gen);
        if stale {
            let list = snapshot
                .tasks
                .iter()
                .filter(|task| task.is_deleted == 0)
                .map(|task| {
                    (
                        task.id,
                        std::sync::Arc::from(task.title.to_lowercase().as_str()),
                        std::sync::Arc::from(task.title.as_str()),
                    )
                })
                .collect();
            *cache = Some((self.snapshot_gen, list));
        }
        let current = self.selected;
        // 已有关联（双向）不再出现在候选里，避免重复点击制造重复关联行。
        let linked: HashSet<i64> = self
            .detail_data
            .as_ref()
            .map(|data| {
                data.relations
                    .iter()
                    .filter(|relation| relation.is_deleted == 0)
                    .filter_map(|relation| {
                        if Some(relation.task_id) == current {
                            Some(relation.other_task_id)
                        } else if Some(relation.other_task_id) == current {
                            Some(relation.task_id)
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some((_, list)) = cache.as_ref() else {
            return Vec::new();
        };
        list.iter()
            .filter(|(id, _, _)| Some(*id) != current && !linked.contains(id))
            .filter(|(_, lower, _)| lower.contains(&keyword))
            .take(8)
            .map(|(id, _, title)| (*id, title.to_string()))
            .collect()
    }

    pub fn add_relation(&mut self, other_id: i64) {
        let Some(task_id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.relation_input = TextEdit::new("");
        self.spawn_detail_write(
            async move { service::create_relation(&pool, task_id, other_id).await },
        );
    }

    pub fn remove_relation(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::delete_relation(&pool, id).await });
    }

    /// 活动流「加载更多」：每次 +30 条后重载详情。
    pub fn load_more_activity(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        self.detail_activity_limit = (self.detail_activity_limit + 30).min(300);
        self.load_detail(id);
    }

    /// 详情开始日期：`YYYY-MM-DD HH:mm`；空 = 清除。
    pub fn set_start_from_input(&mut self) {
        let raw = self.start_input.text.trim().to_string();
        let value = logic::parse_local_datetime(&raw);
        let Some(id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.start_input = TextEdit::new("");
        self.spawn_detail_write(async move {
            service::update_task(
                &pool,
                id,
                orbit_core::models::business::TodoTaskUpdateInput {
                    start_date: Some(value),
                    ..service::empty_task_update()
                },
            )
            .await
        });
    }

    /// 详情时长（分钟）；空/非法 = 清除。
    pub fn set_duration_from_input(&mut self) {
        let raw = self.duration_input.text.trim().to_string();
        let minutes = raw.parse::<i64>().ok().filter(|value| *value > 0);
        let Some(id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.duration_input = TextEdit::new("");
        self.spawn_detail_write(async move {
            service::update_task(
                &pool,
                id,
                orbit_core::models::business::TodoTaskUpdateInput {
                    duration_minutes: Some(minutes),
                    ..service::empty_task_update()
                },
            )
            .await
        });
    }

    /// 详情状态循环：未开始 → 进行中 → 已完成 → 未开始。
    pub fn cycle_status(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let current = self
            .detail_data
            .as_ref()
            .and_then(|data| data.detail.as_ref())
            .map(|detail| detail.task.status.clone())
            .unwrap_or_else(|| "pending".to_string());
        let next = match current.as_str() {
            "doing" => "done",
            "done" => "pending",
            _ => "doing",
        };
        let repeat = self
            .detail_data
            .as_ref()
            .and_then(|data| data.detail.as_ref())
            .is_some_and(|detail| detail.task.repeat_mode != 0);
        if next == "done" && repeat {
            // 重复任务完成：装载完成实例与派生下一期，局部 patch + upsert 收敛快照。
            self.spawn_task_complete(id, false, async move {
                service::complete_with_next(&pool, id)
                    .await
                    .map(|(_, next)| next)
            });
        } else {
            self.spawn_detail_write(async move {
                match next {
                    "done" => service::complete(&pool, id).await,
                    "pending" => {
                        service::uncomplete(&pool, id).await?;
                        service::set_status(&pool, id, "pending".to_string()).await
                    }
                    other => service::set_status(&pool, id, other.to_string()).await,
                }
            });
        }
    }

    pub fn set_task_project(&mut self, project_id: Option<i64>) {
        let Some(id) = self.selected else {
            return;
        };
        self.detail_project_open = false;
        self.set_project_for_task(id, project_id);
    }

    /// 复制任务（字段与子任务由 core 克隆，完成态重置）。
    pub fn duplicate_task(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_task_create(async move { service::duplicate_task(&pool, id).await });
    }

    pub fn add_attachments(&mut self, paths: &[std::path::PathBuf]) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let paths = paths.to_vec();
        self.spawn_detail_write(async move {
            for path in paths {
                if !path.is_file() {
                    continue;
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "附件".to_string());
                service::add_attachment_from_path(&pool, &data_dir, task_id, name, path).await?;
            }
            Ok(())
        });
    }

    /// 剪贴板图片粘贴：PNG 字节入库（文件名按毫秒命名，内容寻址幂等）。
    pub fn paste_attachment_png(&mut self, png: Vec<u8>) {
        if png.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let name = format!("pasted-{}.png", logic::now_ms());
        self.spawn_detail_write(async move {
            service::add_attachment_bytes(&pool, &data_dir, task_id, name, png).await
        });
    }

    /// 附件移除二次确认（R52：先确认再写库）。
    pub fn ask_remove_attachment(&mut self, link_id: i64) {
        self.simple_confirm = Some(SimpleConfirm {
            kind: "attachment-remove",
            title: "移除附件",
            message: "确定从当前任务移除该附件吗？无其他任务引用时，本地缓存会在维护时清理。"
                .to_string(),
            confirm_label: "移除",
            aux: false,
            target: Some(link_id),
        });
    }

    pub fn remove_attachment(&mut self, link_id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_detail_write(async move { service::remove_attachment(&pool, link_id).await });
    }

    /// 打开附件：先流式导出到数据目录 `preview/` 再交系统程序。
    pub fn open_attachment(&mut self, hash: String, name: String) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.join("preview");
        let _ = std::fs::create_dir_all(&dir);
        let target = dir.join(sanitize_file_name(&name));
        let Some(rt) = self.rt.clone() else {
            return;
        };
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let Some(w) = self.waker.clone() else {
            return;
        };
        let open_target = target.clone();
        service::kick(&rt, &tx, &w, async move {
            match service::export_attachment(&pool, &dir, &hash, &target).await {
                Ok(()) => {
                    let _ = rune::open_path(&open_target);
                    Msg::Reloading
                }
                Err(e) => Msg::Error(e),
            }
        });
    }

    fn set_project_for_task(&mut self, id: i64, project_id: Option<i64>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(previous) = self.task(id).map(|task| task.project_id) else {
            return;
        };
        if previous != project_id {
            self.push_field_undo(FieldUndo::Project {
                task_id: id,
                previous,
            });
        }
        if let Some(task) = self.task_mut(id) {
            task.project_id = project_id;
        }
        if let Some(data) = &mut self.detail_data
            && let Some(detail) = &mut data.detail
        {
            detail.task.project_id = project_id;
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move {
            service::set_project(&pool, id, project_id).await
        });
    }

    /// 详情头部/描述落库（标题空则回滚）。
    pub fn save_detail(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let title = self.detail_title.text.trim().to_string();
        let desc = self.detail_desc.text.trim().to_string();
        let original = self.task(id).cloned();
        let Some(original) = original else {
            return;
        };
        if title.is_empty() {
            self.detail_title.replace_text(original.title.clone());
            return;
        }
        if title == original.title && desc == original.description.clone().unwrap_or_default() {
            return;
        }
        // 文本字段进撤销白名单（Tauri task-detail-drawer 同口径）：先记旧值再写。
        self.push_field_undo(FieldUndo::Text {
            task_id: id,
            previous_title: original.title.clone(),
            previous_description: original.description.clone(),
        });
        if let Some(task) = self.task_mut(id) {
            task.title = title.clone();
            task.description = if desc.is_empty() {
                None
            } else {
                Some(desc.clone())
            };
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move {
            service::update_task_text(&pool, id, title, Some(desc).filter(|s| !s.is_empty())).await
        });
    }

    // ── 设置页数据动作 ──────────────────────────────────────────────────────

    // ── 全局搜索 ────────────────────────────────────────────────────────────

    /// 标题栏搜索变化：非空则打开结果面板并发起一次后台搜索。
    /// 输入变化：150ms 防抖后再发请求（面板立即展开，结果更新延后）。
    /// 搜索框输入：全局搜索走 150ms 防抖；列表行重建走 120ms 独立防抖
    /// （50k 下不逐键全量重建；清空时立即恢复全量）。
    pub fn search_edited(&mut self) {
        self.update_search();
        if self.search.text.trim().is_empty() {
            self.keyword_pending = None;
            self.rebuild_rows();
        } else {
            self.keyword_pending = Some(std::time::Instant::now());
        }
    }

    /// Ctrl+K：打开全局搜索浮层（空态也保留卡片，输入框获得焦点）。
    pub fn open_global_search(&mut self, tx: &mut rune::Tx) {
        self.search_forced = true;
        self.search_open = true;
        self.search_filter = SearchFilter::All;
        self.search_selected = 0;
        self.search_results = None;
        self.search_error = None;
        self.search_pending = None;
        tx.focus("search-overlay-input", false);
        tx.request_poll();
    }

    pub fn update_search(&mut self) {
        let keyword = self.search.text.trim().to_string();
        if keyword.is_empty() {
            if self.search_forced {
                // 强制打开的浮层清空关键字后保留卡片（GPUI/Tauri 的空态语义）。
                self.search_pending = None;
                self.search_open = true;
                self.search_results = None;
                self.search_error = None;
                self.search_filter = SearchFilter::All;
                self.search_selected = 0;
            } else {
                self.close_search();
            }
            return;
        }
        self.search_open = true;
        self.search_error = None;
        self.search_pending = Some(std::time::Instant::now());
    }

    /// 立即执行挂起的搜索（Enter / 防抖到期）。
    pub fn flush_search(&mut self) {
        let Some(_) = self.search_pending.take() else {
            return;
        };
        let keyword = self.search.text.trim().to_string();
        if keyword.is_empty() {
            self.close_search();
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.search_generation = self.search_generation.wrapping_add(1);
        let generation = self.search_generation;
        self.search_open = true;
        self.search_selected = 0;
        self.search_error = None;
        self.spawn(async move {
            match service::search_all(&pool, &keyword, 20).await {
                Ok(result) => Msg::Search {
                    generation,
                    result: Ok(Box::new(result)),
                },
                Err(error) => Msg::Search {
                    generation,
                    result: Err(error),
                },
            }
        });
    }

    pub fn search_hits(&self) -> Vec<SearchHit> {
        let Some(result) = &self.search_results else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        for task in &result.tasks {
            hits.push(SearchHit::Task(task.id));
        }
        for project in &result.projects {
            hits.push(SearchHit::Project(project.id));
        }
        for comment in &result.comments {
            hits.push(SearchHit::Comment(comment.task_id));
        }
        // 标签组：本地按快照标签名大小写不敏感匹配（与 GPUI 标签组同口径，最多 6 条）。
        let query = self.search.text.trim().to_lowercase();
        if !query.is_empty()
            && let Some(snapshot) = &self.snapshot
        {
            for label in snapshot
                .labels
                .iter()
                .filter(|label| {
                    label.is_deleted == 0 && label.title.to_lowercase().contains(&query)
                })
                .take(6)
            {
                hits.push(SearchHit::Label(label.id));
            }
        }
        hits
    }

    /// 当前分类过滤下的命中列表（保持分组原顺序）。
    pub fn filtered_search_hits(&self) -> Vec<SearchHit> {
        filter_search_hits(&self.search_hits(), self.search_filter)
    }

    pub fn set_search_filter(&mut self, filter: SearchFilter) {
        if self.search_filter != filter {
            self.search_filter = filter;
            self.search_selected = 0;
        }
    }

    /// 记录一次搜索词并落盘（空词不改历史；去重置顶、最多 8 条）。
    pub fn record_search(&mut self, keyword: &str) {
        let next = remember_search(&self.recent_searches, keyword);
        if next == self.recent_searches {
            return;
        }
        self.recent_searches = next;
        self.persist_recent_searches();
    }

    fn persist_recent_searches(&self) {
        if self.data_dir.as_os_str().is_empty() {
            return;
        }
        let mut prefs = crate::settings::load(&self.data_dir);
        if prefs.recent_searches.as_deref() != Some(self.recent_searches.as_slice()) {
            prefs.recent_searches = Some(self.recent_searches.clone());
            crate::settings::save(&self.data_dir, &prefs);
        }
    }

    pub fn clear_search_history(&mut self) {
        if self.recent_searches.is_empty() {
            return;
        }
        self.recent_searches.clear();
        self.search_selected = 0;
        self.persist_recent_searches();
    }

    /// 点击/选中最近搜索：回填输入框并立即重搜（复位分类过滤）。
    pub fn apply_search_history(&mut self, index: usize) {
        let Some(term) = self.recent_searches.get(index).cloned() else {
            return;
        };
        self.search.replace_text(&term);
        self.search.anchor = term.len();
        self.search.focus = term.len();
        self.search_filter = SearchFilter::All;
        self.search_selected = 0;
        self.search_results = None;
        self.search_error = None;
        self.search_pending = None;
        self.search_open = true;
        self.search_forced = true;
        if self.search.text.trim().is_empty() {
            return;
        }
        self.search_pending = Some(std::time::Instant::now());
        self.flush_search();
    }

    /// 把当前关键词的全部命中交给列表过滤（记录历史并关闭浮层）。
    pub fn show_all_search_in_list(&mut self) {
        let keyword = self.search.text.trim().to_string();
        if keyword.is_empty() {
            return;
        }
        self.record_search(&keyword);
        self.page = Page::Todo;
        self.quick = QuickView::All;
        self.view_mode = ViewMode::List;
        self.project_filter = None;
        self.project_scope = None;
        self.status_filter = 0;
        self.priority_filter = None;
        self.label_filter = None;
        self.keyword_pending = None;
        self.rebuild_rows();
        self.persist_selection();
        self.close_search();
    }

    /// 搜索任务行内勾选：同步完成态到结果行（保留浮层与过滤）。
    pub fn search_toggle_task(&mut self, id: i64) {
        let Some(done) = self
            .search_results
            .as_ref()
            .and_then(|result| result.tasks.iter().find(|task| task.id == id))
            .map(|task| task.done != 0)
        else {
            return;
        };
        if self.task(id).is_some() {
            self.toggle_complete(id);
        } else if let Some(pool) = self.pool.clone() {
            if done {
                self.spawn_task_patch(id, async move { service::uncomplete(&pool, id).await });
            } else {
                self.spawn_task_patch(id, async move { service::complete(&pool, id).await });
            }
        } else {
            return;
        }
        let next_done = self.task(id).map(|task| task.done != 0).unwrap_or(!done);
        if let Some(task) = self
            .search_results
            .as_mut()
            .and_then(|result| result.tasks.iter_mut().find(|task| task.id == id))
        {
            task.done = i32::from(next_done);
            task.status = if next_done { "done" } else { "pending" }.to_string();
        }
    }

    /// 搜索任务行内删除：软删（可撤销）并从结果中移除。
    pub fn search_delete_task(&mut self, id: i64) {
        if self.task(id).is_some() {
            self.delete_task(id);
        } else if let Some(pool) = self.pool.clone() {
            self.spawn_task_remove(
                vec![id],
                async move { service::delete_task(&pool, id).await },
            );
        } else {
            return;
        }
        if let Some(result) = self.search_results.as_mut() {
            result.tasks.retain(|task| task.id != id);
            result.comments.retain(|comment| comment.task_id != id);
        }
        let len = self.filtered_search_hits().len();
        if self.search_selected >= len {
            self.search_selected = len.saturating_sub(1);
        }
    }

    pub fn close_search(&mut self) {
        self.search_pending = None;
        self.search_open = false;
        self.search_forced = false;
        self.search_results = None;
        self.search_error = None;
        self.search_filter = SearchFilter::All;
        self.search_selected = 0;
    }

    pub fn move_search(&mut self, delta: i32) {
        let history_mode = self.search.text.trim().is_empty();
        let len = if history_mode {
            self.recent_searches.len()
        } else {
            self.filtered_search_hits().len()
        };
        if len == 0 {
            return;
        }
        self.search_selected =
            (self.search_selected as i32 + delta).rem_euclid(len as i32) as usize;
    }

    pub fn activate_search(&mut self) {
        if self.search.text.trim().is_empty() {
            self.apply_search_history(self.search_selected);
            return;
        }
        let hits = self.filtered_search_hits();
        let Some(hit) = hits
            .get(self.search_selected.min(hits.len().saturating_sub(1)))
            .cloned()
        else {
            return;
        };
        let keyword = self.search.text.trim().to_string();
        self.record_search(&keyword);
        match hit {
            SearchHit::Task(id) | SearchHit::Comment(id) => {
                self.page = Page::Todo;
                self.quick = QuickView::All;
                self.project_filter = None;
                self.project_scope = None;
                self.rebuild_rows();
                self.persist_selection();
                self.open_detail(id);
                self.close_search();
            }
            SearchHit::Project(id) => {
                self.set_project(Some(id));
                self.close_search();
            }
            SearchHit::Label(id) => {
                self.page = Page::Todo;
                self.quick = QuickView::All;
                self.view_mode = ViewMode::List;
                self.project_filter = None;
                self.project_scope = None;
                self.status_filter = 0;
                self.priority_filter = None;
                self.label_filter = Some(id);
                self.rebuild_rows();
                self.persist_selection();
                self.close_search();
            }
        }
    }

    pub fn open_settings(&mut self, section: u8) {
        self.page = Page::Settings;
        self.settings_section = section.min(12);
        self.settings_message = None;
        self.settings_query = TextEdit::new("");
        self.settings_search_cache.borrow_mut().take();
        self.settings_located = None;
        self.fold_animations.borrow_mut().clear();
        self.settings_error = None;
        self.refresh_sync_crypto_cache();
        self.load_settings();
        if self.settings_section == 1 {
            self.refresh_cloud_backups();
        }
        if self.settings_section == 10 {
            self.load_notifications();
        }
        if self.settings_section == 11 {
            self.load_log_overview();
        }
        if self.settings_section == 5 {
            self.load_sync_ledger();
        }
    }

    /// 刷新同步加密状态缓存（锁 + 读盘仅在此显式调用，不在渲染帧里做）。
    pub fn refresh_sync_crypto_cache(&mut self) {
        let (has, unlocked) = service::sync_crypto_status(&self.data_dir);
        let version = match service::sync_crypto_meta_version(&self.data_dir).as_deref() {
            Some("v1") => 1,
            Some("v2") => 2,
            _ => 0,
        };
        self.sync_crypto_cached.set(Some((has, unlocked, version)));
    }

    /// 深链定位设置项（Argus `locate_setting` 同口径）：切到分区、清空搜索，
    /// 并让目标行在 1.8 秒内从强调色缓出回卡片色；减少动效时直接落定不播高亮。
    pub fn locate_setting(&mut self, section: u8, title: &str) {
        self.open_settings(section);
        self.settings_located =
            (!self.reduced_motion.get()).then(|| (title.to_string(), self.anim_t));
    }

    /// 目标行的高亮强度（1 → 0 缓出）；未定位/已过期/减少动效返回 0。
    pub fn settings_located_tint(&self, title: &str) -> f32 {
        if self.reduced_motion.get() {
            return 0.0;
        }
        let Some((located, at)) = &self.settings_located else {
            return 0.0;
        };
        if located != title {
            return 0.0;
        }
        let elapsed = (self.anim_t - *at) as f32;
        if elapsed < 0.0 || elapsed >= 1.8 {
            return 0.0;
        }
        let t = (elapsed / 1.8).clamp(0.0, 1.0);
        // Argus `located_tint`：1 − ease_out(t)，起点满强度、终点归零。
        (1.0 - t).powi(3)
    }

    /// 定位高亮播放中续帧；走完 1.8 秒后清空条目。
    pub fn tick_settings_located(&mut self) -> bool {
        if self.reduced_motion.get() {
            self.settings_located = None;
            return false;
        }
        let Some((_, at)) = &self.settings_located else {
            return false;
        };
        if (self.anim_t - *at) as f32 >= 1.8 {
            self.settings_located = None;
            return false;
        }
        true
    }

    /// 设置条件块折叠动效续帧：离开设置页直接清空过渡态，避免失效条目
    /// 在 poll 中永久续帧；静止零请求。
    pub fn tick_folds(&mut self) -> bool {
        if self.page != Page::Settings {
            self.fold_animations.borrow_mut().clear();
            return false;
        }
        crate::ui::fold::fold_animating(&self.fold_animations.borrow(), self.anim_t)
    }

    /// 行内字段级错误：仅当顶部提示仍是同一错误时返回（提示被成功消息替换即消失）。
    pub fn settings_error_for(&self, title: &str) -> Option<&str> {
        let (field, message) = self.settings_error.as_ref()?;
        if field != title {
            return None;
        }
        match &self.settings_message {
            Some((false, banner)) if banner == message => Some(message.as_str()),
            _ => None,
        }
    }

    /// 校验失败：同时写顶部提示与字段级错误（Argus `card_error` 同语义）。
    pub fn set_settings_error(&mut self, field: Option<&str>, message: impl Into<String>) {
        let message = message.into();
        if let Some(field) = field {
            self.settings_error = Some((field.to_string(), message.clone()));
        } else {
            self.settings_error = None;
        }
        self.settings_message = Some((false, message));
    }

    /// 清空设置搜索框（结果页「清空搜索」与 Esc 共用）。
    pub fn clear_settings_search(&mut self) {
        self.settings_query = TextEdit::new("");
        self.settings_search_cache.borrow_mut().take();
    }

    /// 同步账本（`sync_state.json`）：进入同步分区与每次同步结束后重采。
    pub fn load_sync_ledger(&mut self) {
        let data_dir = self.data_dir.clone();
        self.spawn(async move {
            match service::sync_ledger(&data_dir) {
                Ok(state) => Msg::SyncLedger(Ok(Box::new(state))),
                Err(error) => Msg::SyncLedger(Err(error)),
            }
        });
    }

    /// 诊断分区日志概览（目录内容随运行变化，进入分区即重采）。
    pub fn load_log_overview(&mut self) {
        let data_dir = self.data_dir.clone();
        self.spawn(async move { Msg::Logs(Box::new(service::log_overview(&data_dir))) });
    }

    pub fn load_settings(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let history_scope = self.sync_history_scope_key();
        self.settings_loading = true;
        self.spawn(async move {
            match service::load_settings(&pool, &data_dir, history_scope).await {
                Ok(data) => Msg::Settings(Box::new(data)),
                Err(e) => Msg::Operation {
                    ok: false,
                    message: e,
                },
            }
        });
    }

    /// 同步历史四档（全部/增量/仅推/仅拉），供设置页分段控件与 core 查询共用。
    pub fn sync_history_scope_key(&self) -> &'static str {
        match self.sync_history_scope {
            1 => "incremental",
            2 => "push_only",
            3 => "pull_only",
            _ => "all",
        }
    }

    pub fn set_sync_history_scope(&mut self, index: usize) {
        self.sync_history_scope = index.min(3) as u8;
        self.load_settings();
    }

    // ── 关于页：更新检查 / 下载安装（Rune 独立清单 latest-rune.json） ────────

    /// 「检查更新」：只在用户点按时发一次请求（不轮询）。
    pub fn check_update(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_available = None;
        self.settings_message = Some((true, "正在检查更新…".to_string()));
        self.spawn(
            async move { Msg::UpdateChecked(Box::new(crate::updater::check_available().await)) },
        );
    }

    /// 「下载并安装」：下载 → 验签 → 写临时包 → 启动 `/UPDATE` → 退出本进程。
    pub fn install_update(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(update) = self.update_available.clone() else {
            // 未先检查：按「检查 → 下载」一把跑（按钮仍只在有更新时出现）。
            self.check_update();
            return;
        };
        self.update_downloading = true;
        self.settings_message = Some((true, format!("正在下载 v{} 更新包…", update.version)));
        self.spawn(async move {
            let result = crate::updater::download_and_verify(&update).await;
            Msg::UpdateDownloaded(Box::new(match result {
                Ok(bytes) => Ok((bytes, update.version)),
                Err(error) => Err(error),
            }))
        });
    }

    // ── 数据分区：云备份 / 自动备份调度 ─────────────────────────────────────

    pub fn refresh_cloud_backups(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if self
            .settings_data
            .as_ref()
            .is_none_or(|data| data.sync_config.is_none())
        {
            return;
        }
        self.cloud_backups_loading = true;
        self.spawn(async move {
            // 读取失败保留错误状态，不再伪装成「云端暂无备份」。
            Msg::CloudBackups(service::cloud_backup_list(&pool).await)
        });
    }

    /// 修改自动备份档位并立刻落盘（含下次触发时间）。
    pub fn set_backup_schedule(&mut self, kind: u8) {
        let Some(data) = self.settings_data.clone() else {
            return;
        };
        let mut prefs = data.backup_prefs.clone();
        use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
        prefs.schedule_type = match kind {
            1 => ScheduleType::Hourly,
            2 => ScheduleType::Daily,
            3 => ScheduleType::Weekly,
            4 => ScheduleType::Monthly,
            5 => ScheduleType::Yearly,
            _ => ScheduleType::Off,
        };
        if let Some((hour, minute)) =
            orbit_core::full_sync_backup::backup_prefs::BackupPrefs::parse_schedule_time(
                &self.backup_time_input.text,
            )
        {
            prefs.schedule_time = format!("{hour:02}:{minute:02}");
        }
        prefs.next_backup_at = orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(
            chrono::Local::now().timestamp(),
            &prefs,
        );
        self.persist_backup_prefs(prefs, "自动备份偏好已保存");
    }

    /// 保存「备份时刻」并重算下次触发。
    pub fn save_backup_time(&mut self) {
        let raw = self.backup_time_input.text.trim().to_string();
        let Some((hour, minute)) =
            orbit_core::full_sync_backup::backup_prefs::BackupPrefs::parse_schedule_time(&raw)
        else {
            self.set_settings_error(Some("备份时刻"), "自动备份时刻格式应为 HH:mm");
            return;
        };
        let Some(data) = self.settings_data.clone() else {
            return;
        };
        let mut prefs = data.backup_prefs.clone();
        prefs.schedule_time = format!("{hour:02}:{minute:02}");
        prefs.next_backup_at = orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(
            chrono::Local::now().timestamp(),
            &prefs,
        );
        self.persist_backup_prefs(prefs, "自动备份时刻已保存");
    }

    /// 保存自动备份的周期细项（0 分钟 / 1 星期 0=周日 / 2 月内日期 1-28 / 3 月份 1-12），
    /// 立即重算下次触发时间并落盘（与 Tauri 备份调度面板字段同口径）。
    pub fn set_backup_schedule_field(&mut self, field: u8, value: i64) {
        let Some(data) = self.settings_data.clone() else {
            return;
        };
        let mut prefs = data.backup_prefs.clone();
        match field {
            0 => prefs.schedule_minute = value.clamp(0, 59) as u32,
            1 => prefs.schedule_weekday = value.clamp(0, 6) as u32,
            2 => prefs.schedule_day_of_month = value.clamp(1, 28) as u32,
            3 => prefs.schedule_month = value.clamp(1, 12) as u32,
            _ => return,
        }
        prefs.next_backup_at = orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(
            chrono::Local::now().timestamp(),
            &prefs,
        );
        self.persist_backup_prefs(prefs, "自动备份偏好已保存");
    }

    pub fn set_backup_pref(&mut self, which: u8, value: bool) {
        let Some(data) = self.settings_data.clone() else {
            return;
        };
        let mut prefs = data.backup_prefs.clone();
        match which {
            0 => prefs.keep_latest = value,
            1 => prefs.local_backup_enabled = value,
            2 => prefs.cloud_backup_enabled = value,
            _ => {}
        }
        self.persist_backup_prefs(prefs, "备份偏好已保存");
    }

    fn persist_backup_prefs(
        &mut self,
        prefs: orbit_core::full_sync_backup::backup_prefs::BackupPrefs,
        message: &'static str,
    ) {
        let data_dir = self.data_dir.clone();
        // core `save_backup_prefs` 为 async（调度档校验 + 原子写一体）；完成后由
        // `Msg::BackupPrefsSaved` 回填设置数据与提示，不在 UI 线程阻塞。
        self.spawn(async move {
            match service::save_backup_prefs(&data_dir, &prefs).await {
                Ok(()) => Msg::BackupPrefsSaved {
                    ok: true,
                    message: message.to_string(),
                    prefs: Box::new(prefs),
                },
                Err(error) => Msg::BackupPrefsSaved {
                    ok: false,
                    message: error,
                    prefs: Box::new(prefs),
                },
            }
        });
    }

    /// 本地备份：先解密预览，确认后才覆盖。
    pub fn preview_local_backup(&mut self, path: PathBuf, label: String) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn(async move {
            match service::backup_peek_local(&pool, &data_dir, &path).await {
                Ok(preview) => Msg::RestorePreview(Box::new(PendingRestore {
                    label,
                    source: RestoreSource::Local(path),
                    preview,
                })),
                Err(error) => Msg::Operation {
                    ok: false,
                    message: error,
                },
            }
        });
    }

    /// 云端备份：先下载解密预览，确认后才覆盖。
    pub fn preview_cloud_backup(&mut self, cloud_path: String, label: String) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn(async move {
            match service::cloud_backup_peek(&pool, &data_dir, &cloud_path).await {
                Ok(preview) => Msg::RestorePreview(Box::new(PendingRestore {
                    label,
                    source: RestoreSource::Cloud(cloud_path),
                    preview,
                })),
                Err(error) => Msg::Operation {
                    ok: false,
                    message: error,
                },
            }
        });
    }

    /// 打开 5 秒冷静期确认（不可逆/覆盖类操作统一入口）。
    pub fn ask_danger(
        &mut self,
        kind: &'static str,
        title: impl Into<String>,
        message: impl Into<String>,
        confirm_label: &'static str,
    ) {
        self.open_danger(kind, title, message, confirm_label, 5.0);
    }

    fn open_danger(
        &mut self,
        kind: &'static str,
        title: impl Into<String>,
        message: impl Into<String>,
        confirm_label: &'static str,
        hold_seconds: f64,
    ) {
        self.danger = Some(DangerConfirm {
            kind,
            title: title.into(),
            message: message.into(),
            confirm_label,
            hold_seconds: hold_seconds.max(0.0),
            since: self.anim_t,
        });
    }

    /// 回收站「清空」：对齐 Tauri 3 秒时停确认（先读后果再确认；执行后仍保留 5s 撤销）。
    pub fn ask_trash_purge_all(&mut self) {
        let count = self.trash.len();
        if count == 0 {
            return;
        }
        self.open_danger(
            "trash-purge-all",
            "清空回收站",
            format!(
                "确定要清空回收站中的 {count} 个任务吗？任务及其子任务、评论、提醒将一并被清除。\
                 确认后仍保留 5 秒撤销窗口（提示条上点撤销可整批恢复）。"
            ),
            "清空回收站",
            3.0,
        );
    }

    /// 回收站数量/过期清理：对齐 GPUI 先检过期条目，没有则提示不弹确认。
    pub fn ask_trash_purge_expired(&mut self) {
        let retention = self
            .settings_data
            .as_ref()
            .map(|data| data.trash_retention_days)
            .unwrap_or(30);
        if retention > 0 {
            let cutoff = chrono::Local::now().timestamp_millis() - retention * 86_400_000;
            let has_expired = self
                .trash
                .iter()
                .any(|task| task.deleted_at.is_some_and(|at| at < cutoff));
            if !has_expired {
                self.push_toast("没有已过保留期的条目", None, ToastKind::Info);
                return;
            }
        }
        self.open_danger(
            "trash-purge-expired",
            "清理过期任务",
            format!(
                "将立即物理删除已超过 {retention} 天保留期的任务（删除尚未同步到云端的会跳过），\
                 该操作不可撤销。"
            ),
            "立即清理",
            3.0,
        );
    }

    pub fn ask_trash_restore_selected(&mut self) {
        let count = self.trash_selected.len();
        if count == 0 {
            return;
        }
        self.open_danger(
            "trash-restore-selected",
            "恢复所选任务",
            format!("{count} 个任务会回到列表。确定恢复？"),
            "恢复",
            0.0,
        );
    }

    pub fn ask_trash_purge_selected(&mut self) {
        if self.trash_selected.is_empty() {
            return;
        }
        self.open_danger(
            "trash-purge-selected",
            "彻底删除任务",
            "选中条目将被彻底删除，5 秒内可撤销。确定继续？",
            "彻底删除",
            3.0,
        );
    }

    pub fn cancel_danger(&mut self) {
        self.danger = None;
    }

    /// 冷静期剩余秒数（0 = 可确认）。
    pub fn danger_remaining(&self) -> i64 {
        let Some(danger) = &self.danger else {
            return 0;
        };
        (danger.hold_seconds - (self.anim_t - danger.since))
            .ceil()
            .max(0.0) as i64
    }

    /// 冷静期走完后执行；动作按 kind 分派到既有写路径。
    pub fn confirm_danger(&mut self) {
        // 双保险：即使 UI 的 disabled 被绕过，倒计时未满也不执行。
        if self.danger_remaining() > 0 {
            return;
        }
        let Some(danger) = self.danger.take() else {
            return;
        };
        match danger.kind {
            "restore" => self.confirm_restore(),
            "rekey" => {
                self.sync_rekey_confirm = false;
                self.rekey_cloud();
            }
            "upgrade" => {
                self.sync_upgrade_confirm = false;
                self.upgrade_sync_v2();
            }
            "orphans" => self.delete_selected_cloud_orphans(),
            "orphans-all" => self.delete_all_cloud_orphans(),
            "unused-attachments" => self.delete_unused_attachments_now(),
            "trash-purge-all" => self.purge_all_trash(),
            "trash-purge-expired" => self.purge_expired_trash(),
            "trash-restore-selected" => self.restore_trash_selected(),
            "trash-purge-selected" => self.purge_trash_selected(),
            "trash-restore-one" => {
                if let Some(id) = self.purge_confirm.take() {
                    self.restore_trash(id);
                }
            }
            "trash-purge-one" => {
                if let Some(id) = self.purge_confirm.take() {
                    self.purge_trash(id);
                }
            }
            _ => {}
        }
    }

    /// 确认恢复：本地/云端按来源分流；schema 不一致仅在此前已显式确认时忽略。
    pub fn confirm_restore(&mut self) {
        let Some(pending) = self.pending_restore.take() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let ignore_schema_mismatch = pending.preview.schema_mismatch;
        self.restore_confirming = true;
        self.spawn_settings_write(async move {
            let (ok, failed) = match pending.source {
                RestoreSource::Local(path) => {
                    service::backup_import(&pool, &data_dir, &path, ignore_schema_mismatch).await?
                }
                RestoreSource::Cloud(cloud_path) => {
                    service::cloud_backup_import(
                        &pool,
                        &data_dir,
                        &cloud_path,
                        ignore_schema_mismatch,
                    )
                    .await?
                }
            };
            Ok(format!("恢复完成：{ok} 张表成功，{failed} 张失败"))
        });
    }

    // ── 冲突记录 ────────────────────────────────────────────────────────────

    pub fn refresh_conflicts(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn(async move {
            match service::conflict_list(&pool, false).await {
                Ok(conflicts) => Msg::Conflicts(conflicts),
                Err(error) => Msg::Operation {
                    ok: false,
                    message: error,
                },
            }
        });
    }

    pub fn restore_conflict(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.conflict_confirm = None;
        self.spawn_settings_write(async move {
            service::conflict_restore(&pool, id).await?;
            Ok("已恢复为败方版本；下次同步以该版本为准".to_string())
        });
    }

    pub fn dismiss_conflict(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.conflict_confirm = None;
        self.spawn_settings_write(async move {
            service::conflict_dismiss(&pool, id).await?;
            Ok("已忽略该冲突记录".to_string())
        });
    }

    pub fn clear_conflicts(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.conflict_clear_confirm = false;
        self.spawn_settings_write(async move {
            let count = service::conflict_clear(&pool).await?;
            Ok(format!("已清空冲突记录（{count} 条）"))
        });
    }

    fn spawn_settings_write<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let history_scope = self.sync_history_scope_key();
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(message) => {
                    let data = service::load_settings(&pool, &data_dir, history_scope).await;
                    let snapshot = service::load_snapshot(&pool).await;
                    match (data, snapshot) {
                        (Ok(data), Ok(snapshot)) => Msg::SettingsAndSnapshot {
                            data: Box::new(data),
                            snapshot: Box::new(snapshot),
                            message,
                        },
                        (Err(e), _) | (_, Err(e)) => Msg::Operation {
                            ok: false,
                            message: e,
                        },
                    }
                }
                Err(e) => Msg::Operation {
                    ok: false,
                    message: e,
                },
            }
        });
    }

    fn spawn_operation<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let history_scope = self.sync_history_scope_key();
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(message) => {
                    match service::load_settings(&pool, &data_dir, history_scope).await {
                        Ok(data) => Msg::SettingsAndSnapshot {
                            data: Box::new(data),
                            snapshot: Box::new(
                                service::load_snapshot(&pool).await.unwrap_or_default(),
                            ),
                            message,
                        },
                        Err(e) => Msg::Operation {
                            ok: false,
                            message: e,
                        },
                    }
                }
                Err(e) => Msg::Operation {
                    ok: false,
                    message: e,
                },
            }
        });
    }

    pub fn save_sync_form(&mut self) {
        let protocol = if self.sync_protocol == 0 {
            "webdav".to_string()
        } else {
            "s3".to_string()
        };
        let endpoint = self.sync_endpoint.text.trim().to_string();
        if endpoint.is_empty() {
            self.set_settings_error(Some("服务器地址"), "请填写服务器地址");
            return;
        }
        let bucket = self.sync_bucket.text.trim().to_string();
        let region = self.sync_region.text.trim().to_string();
        let path = self.sync_path.text.trim().to_string();
        let username = self.sync_user.text.trim().to_string();
        let password = self.sync_password.text.clone();
        // S3 STS 会话令牌：留空沿用已存值（service 负责空值回填）。
        let session_token = self.sync_session_token.text.trim().to_string();
        // 超时输入非法时回落 30s；间隔取档位值（分钟，0 关）。
        let timeout = self
            .sync_timeout_input
            .text
            .trim()
            .parse::<i64>()
            .unwrap_or(30)
            .clamp(5, 300);
        self.sync_timeout = timeout;
        self.sync_timeout_input = TextEdit::new(timeout.to_string());
        let skip_tls = self.sync_skip_tls;
        let auto = self.sync_auto_sync;
        let interval = self.sync_interval.max(0);
        let on_change = self.sync_on_change;
        // 明文 HTTP 地址：与 Tauri/GPUI 同口径，保存成功后在设置区明确告警
        // （凭据与同步内容会走明文链路；不阻断保存，避免本地/内网自建场景被误伤）。
        let plain_http = endpoint.starts_with("http://");
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move {
            service::save_sync_form(
                &pool,
                protocol,
                endpoint,
                bucket,
                region,
                path,
                username,
                password,
                session_token,
                timeout,
                skip_tls,
                auto,
                interval,
                on_change,
            )
            .await?;
            Ok(if plain_http {
                "同步配置已保存；警告：服务器地址为明文 HTTP，同步内容与凭据可被链路窃听"
                    .to_string()
            } else {
                "同步配置已保存".to_string()
            })
        });
    }

    /// 首次设置 / 解锁同步密码（同一入口，按是否已设置分流）。
    pub fn submit_sync_crypto_password(&mut self) {
        let password = self.sync_crypto_password.text.clone();
        if password.is_empty() {
            self.set_settings_error(Some("同步密码"), "请填写同步密码");
            return;
        }
        let dir = self.data_dir.clone();
        let (has, _) = service::sync_crypto_status(&dir);
        self.sync_crypto_password = TextEdit::new("");
        self.spawn_operation(async move {
            if has {
                service::sync_crypto_unlock(&dir, &password)?;
                Ok("同步密钥已解锁".to_string())
            } else {
                service::sync_crypto_init(&dir, &password)?;
                Ok("同步密码已设置并解锁".to_string())
            }
        });
    }

    /// 锁定同步加密（Tauri `sync_crypto_lock`）：清内存 Data Key，保留钥匙串缓存。
    pub fn lock_sync_crypto(&mut self) {
        let dir = self.data_dir.clone();
        self.spawn_operation(async move {
            service::sync_crypto_lock(&dir);
            Ok("同步密钥已锁定（本机缓存保留）".to_string())
        });
    }

    /// 忘记本机同步密码缓存（Tauri `sync_crypto_forget_session`）。
    pub fn forget_sync_password(&mut self) {
        self.spawn_operation(async move {
            service::sync_crypto_forget_session();
            Ok("已忘记本机同步密码缓存".to_string())
        });
    }

    /// 同步密钥不匹配恢复入口：切到设置「同步」分区并展示恢复面板。
    pub(crate) fn handle_sync_key_mismatch(&mut self, message: String) {
        self.open_settings(5);
        self.sync_key_mismatch = true;
        self.sync_recovery_message = Some(message.clone());
        if message.contains("[local_meta_exists]") {
            self.sync_bundle_force = true;
        }
        self.settings_message = Some((false, message));
    }

    pub fn test_sync_connection(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let probe = service::ConnectionProbe {
            engine: if self.sync_protocol == 0 {
                "webdav"
            } else {
                "s3"
            }
            .to_string(),
            endpoint: self.sync_endpoint.text.trim().to_string(),
            bucket: self.sync_bucket.text.trim().to_string(),
            region: self.sync_region.text.trim().to_string(),
            username: self.sync_user.text.trim().to_string(),
            password: self.sync_password.text.clone(),
            timeout_secs: self.sync_timeout,
            skip_tls_verify: self.sync_skip_tls,
            session_token: self.sync_session_token.text.trim().to_string(),
        };
        self.spawn_operation(async move {
            let count = service::sync_test_connection(&pool, probe).await?;
            Ok(format!("连接成功：根目录 {count} 个文件"))
        });
    }

    pub fn run_sync_now(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(record) = self
            .settings_data
            .as_ref()
            .and_then(|d| d.sync_config.clone())
        else {
            self.settings_message = Some((false, "尚未配置云同步".to_string()));
            return;
        };
        let data_dir = self.data_dir.clone();
        service::reset_sync_progress();
        self.sync_running = true;
        self.sync_stage = "准备同步…".to_string();
        self.sync_percent = 0;
        self.spawn(async move {
            let result = async {
                let engine = service::sync_engine(&pool, &data_dir)?;
                service::run_sync(&engine, &record, &data_dir).await
            }
            .await;
            match result {
                Ok(message) => {
                    // 服务层已完成文案带「同步完成：」前缀，跳过/进行中文案不再二次加前缀。
                    let (message, kind) = if message.starts_with("已有同步") {
                        (message, crate::state::ToastKind::Info)
                    } else if message.starts_with("同步完成") {
                        (message, crate::state::ToastKind::Success)
                    } else {
                        (
                            format!("同步完成：{message}"),
                            crate::state::ToastKind::Success,
                        )
                    };
                    Msg::SyncFinished { message, kind }
                }
                Err(error) => {
                    let key_mismatch = error.contains("[key_mismatch]");
                    if key_mismatch {
                        Msg::SyncOutcome {
                            message: error,
                            key_mismatch,
                        }
                    } else if error.contains("[cancelled]") {
                        Msg::SyncFinished {
                            message: "同步已取消".to_string(),
                            kind: crate::state::ToastKind::Info,
                        }
                    } else {
                        Msg::SyncFinished {
                            message: format!("同步失败：{error}"),
                            kind: crate::state::ToastKind::Error,
                        }
                    }
                }
            }
        });
    }

    /// 改后即同步（仅推送）：与 Tauri `sync_on_change` 同口径，不拉取、不弹成功提示，
    /// 失败只留日志；密钥不匹配仍进恢复页。
    pub fn run_push_only_now(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(record) = self
            .settings_data
            .as_ref()
            .and_then(|d| d.sync_config.clone())
        else {
            return;
        };
        if record.sync_on_change == 0 || record.is_auto_sync == 0 {
            return;
        }
        let data_dir = self.data_dir.clone();
        service::reset_sync_progress();
        self.sync_running = true;
        self.sync_stage = "推送变更…".to_string();
        self.sync_percent = 0;
        self.spawn(async move {
            let result = async {
                let engine = service::sync_engine(&pool, &data_dir)?;
                service::run_push_only(&engine, &record, &data_dir).await
            }
            .await;
            match result {
                Ok(_) => Msg::PushOnlyDone(Ok(())),
                Err(error) if error.contains("[key_mismatch]") => Msg::SyncOutcome {
                    message: error,
                    key_mismatch: true,
                },
                Err(error) => Msg::PushOnlyDone(Err(error)),
            }
        });
    }

    /// 诊断「单向同步（排障）」：仅推送 / 先拉后推（Tauri `cloud_sync_push_only` /
    /// `cloud_sync_pull_then_push` 同口径；失败 toast/密钥不匹配进恢复页）。
    pub fn run_diag_sync(&mut self, pull_first: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(record) = self
            .settings_data
            .as_ref()
            .and_then(|d| d.sync_config.clone())
        else {
            self.settings_message = Some((false, "尚未配置云同步".to_string()));
            return;
        };
        let data_dir = self.data_dir.clone();
        service::reset_sync_progress();
        self.sync_running = true;
        self.sync_stage = if pull_first {
            "先拉后推…".to_string()
        } else {
            "仅推送…".to_string()
        };
        self.sync_percent = 0;
        self.spawn(async move {
            let result = async {
                let engine = service::sync_engine(&pool, &data_dir)?;
                if pull_first {
                    service::run_pull_then_push(&engine, &record, &data_dir).await
                } else {
                    service::run_push_only_manual(&engine, &record, &data_dir).await
                }
            }
            .await;
            match result {
                Ok(message) => {
                    let (message, kind) = if message.starts_with("已有同步") {
                        (message, crate::state::ToastKind::Info)
                    } else if message.starts_with("同步完成") || message.starts_with("诊断同步")
                    {
                        (message, crate::state::ToastKind::Success)
                    } else {
                        (
                            format!("诊断同步完成：{message}"),
                            crate::state::ToastKind::Success,
                        )
                    };
                    Msg::SyncFinished { message, kind }
                }
                Err(error) if error.contains("[key_mismatch]") => Msg::SyncOutcome {
                    message: error,
                    key_mismatch: true,
                },
                Err(error) => Msg::SyncFinished {
                    message: format!("诊断同步失败：{error}"),
                    kind: crate::state::ToastKind::Error,
                },
            }
        });
    }

    /// 取消进行中的同步：置取消令牌，core 在下一个检查点收尾（已传部分保留）。
    pub fn cancel_sync(&mut self) {
        if service::request_sync_cancel() {
            self.sync_stage = "正在取消…".to_string();
            self.push_toast("正在取消同步", None, ToastKind::Info);
        }
    }

    // ── 同步密钥恢复（换密 / 密钥包 / rekey / v1→v2） ─────────────────────────

    /// 云端孤儿附件：只读扫描（结果进诊断卡片，删除需再点一次确认）。
    pub fn scan_cloud_orphans(&mut self) {
        if self.cloud_orphans_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.cloud_orphans_busy = true;
        self.spawn(async move {
            Msg::CloudOrphans(Box::new(
                service::cloud_orphans_scan(&pool, &data_dir).await,
            ))
        });
    }

    /// 勾选/取消勾选单个云端孤儿附件。
    pub fn toggle_cloud_orphan(&mut self, hash: &str) {
        if !self.cloud_orphans_checked.remove(hash) {
            self.cloud_orphans_checked.insert(hash.to_string());
        }
    }

    /// 全选 / 取消全选当前扫描出的云端孤儿附件。
    pub fn toggle_all_cloud_orphans(&mut self) {
        let (_, _, all_selected) = self.cloud_orphans_selection();
        if all_selected {
            self.cloud_orphans_checked.clear();
            return;
        }
        if let Some(scan) = &self.cloud_orphans {
            self.cloud_orphans_checked = scan.items.iter().map(|item| item.hash.clone()).collect();
        }
    }

    /// 当前勾选汇总：`(已选数, 字节合计, 是否全选)`。
    pub fn cloud_orphans_selection(&self) -> (usize, u64, bool) {
        self.cloud_orphans
            .as_ref()
            .map(|scan| logic::cloud_selection_summary(&scan.items, &self.cloud_orphans_checked))
            .unwrap_or((0, 0, false))
    }

    /// 打开「删除已选云端孤儿」5 秒冷静期确认；未勾选时不打开。
    pub fn ask_delete_selected_cloud_orphans(&mut self) {
        let (count, bytes, _) = self.cloud_orphans_selection();
        if count == 0 {
            return;
        }
        let bytes_text = crate::views::settings::format_size(bytes as i64);
        self.ask_danger(
            "orphans",
            "永久删除云端附件",
            format!(
                "将从云端删除 {count} 个附件对象（合计 {bytes_text}），不可恢复。\
                 其他设备若仍持有本地副本，会在下次同步时自动重新上传；\
                 所有设备都没有本地副本的附件将永久丢失。"
            ),
            "删除",
        );
    }

    /// 打开「全部删除云端孤儿」5 秒冷静期确认。
    pub fn ask_delete_all_cloud_orphans(&mut self) {
        let Some(scan) = self.cloud_orphans.as_ref() else {
            return;
        };
        if scan.items.is_empty() {
            return;
        }
        let count = scan.items.len();
        let bytes: u64 = scan
            .items
            .iter()
            .map(|item| logic::cloud_item_bytes(item.cipher_bytes, item.size_bytes))
            .sum();
        let bytes_text = crate::views::settings::format_size(bytes as i64);
        self.ask_danger(
            "orphans-all",
            "永久删除云端附件",
            format!(
                "将从云端删除全部 {count} 个附件对象（合计 {bytes_text}），不可恢复。\
                 其他设备若仍持有本地副本，会在下次同步时自动重新上传；\
                 所有设备都没有本地副本的附件将永久丢失。"
            ),
            "删除",
        );
    }

    /// 删除勾选的云端孤儿附件（epoch CAS；成功后自动重扫）。
    pub fn delete_selected_cloud_orphans(&mut self) {
        self.delete_cloud_orphans_inner(false);
    }

    /// 删除本次扫描出的全部云端孤儿附件（epoch CAS；成功后自动重扫）。
    pub fn delete_all_cloud_orphans(&mut self) {
        self.delete_cloud_orphans_inner(true);
    }

    fn delete_cloud_orphans_inner(&mut self, all: bool) {
        let Some(scan) = self.cloud_orphans.as_ref() else {
            return;
        };
        if scan.items.is_empty() || self.cloud_orphans_busy {
            return;
        }
        let hashes = logic::cloud_delete_hashes(&scan.items, &self.cloud_orphans_checked, all);
        if hashes.is_empty() {
            return;
        }
        let epoch = scan.epoch;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.cloud_orphans_busy = true;
        self.spawn(async move {
            let result =
                service::cloud_orphans_delete(&pool, &data_dir, hashes.clone(), epoch).await;
            Msg::CloudOrphansDeleted(Box::new((hashes, result)))
        });
    }

    /// 本地未使用附件：只读扫描（诊断卡片，删除需二次确认）。
    pub fn scan_unused_attachments(&mut self) {
        if self.unused_attachments_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.unused_attachments_busy = true;
        self.unused_attachments_checked.clear();
        self.spawn(async move {
            Msg::UnusedAttachments(Box::new(service::list_unused_attachments(&pool).await))
        });
    }

    /// 勾选/取消勾选单个本地未使用附件。
    pub fn toggle_unused_attachment(&mut self, hash: &str) {
        if !self.unused_attachments_checked.remove(hash) {
            self.unused_attachments_checked.insert(hash.to_string());
        }
    }

    /// 全选当前扫描出的本地未使用附件。
    pub fn select_all_unused_attachments(&mut self) {
        if let Some(items) = &self.unused_attachments {
            self.unused_attachments_checked = items.iter().map(|item| item.hash.clone()).collect();
        }
    }

    /// 删除勾选的本地未使用附件（core 逐 hash 复验任务引用后删文件与账本行）。
    pub fn delete_unused_attachments_now(&mut self) {
        let Some(items) = self.unused_attachments.as_ref() else {
            return;
        };
        if items.is_empty() || self.unused_attachments_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        let hashes: Vec<String> = items
            .iter()
            .filter(|item| self.unused_attachments_checked.contains(&item.hash))
            .map(|item| item.hash.clone())
            .collect();
        if hashes.is_empty() {
            return;
        }
        let count = hashes.len();
        self.unused_attachments_busy = true;
        self.spawn(async move {
            Msg::UnusedAttachmentsDeleted(
                service::delete_unused_attachments(&pool, &data_dir, &hashes)
                    .await
                    .map(|_| count),
            )
        });
    }

    /// 设置 DEV-only 示例数据规模（夹取 1..=100_000）。
    pub fn set_dev_seed_tasks(&mut self, tasks: i64) {
        self.dev_seed_tasks = tasks.clamp(1, 100_000);
    }

    /// 打开两步确认（false = 生成示例数据，true = 清除示例数据）。
    pub fn ask_dev_seed(&mut self, clear: bool) {
        if self.dev_seed_busy {
            return;
        }
        self.dev_seed_confirm = Some((clear, 1));
    }

    pub fn cancel_dev_seed_confirm(&mut self) {
        self.dev_seed_confirm = None;
    }

    /// 推进两步确认：第 1 步 → 第 2 步，第 2 步确认后执行。
    pub fn confirm_dev_seed_step(&mut self) {
        let Some((clear, step)) = self.dev_seed_confirm else {
            return;
        };
        if step == 1 {
            self.dev_seed_confirm = Some((clear, 2));
            return;
        }
        self.dev_seed_confirm = None;
        self.run_dev_seed(clear);
    }

    /// DEV-only 播种/清除（大档位在后台事务里跑；完成后重载快照）。
    fn run_dev_seed(&mut self, clear: bool) {
        if self.dev_seed_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            self.settings_message = Some((false, "数据库尚未就绪".to_string()));
            return;
        };
        let tasks = self.dev_seed_tasks;
        self.dev_seed_busy = true;
        self.settings_message = Some((
            true,
            if clear {
                "正在清除示例数据…".to_string()
            } else {
                format!("正在写入 {tasks} 条示例任务…（大档位需要一段时间）")
            },
        ));
        self.spawn(async move {
            let result = if clear {
                service::dev_clear_demo(&pool)
                    .await
                    .map(|done| (done.removed.total(), done.elapsed_ms, 0))
            } else {
                service::dev_seed_demo(&pool, tasks)
                    .await
                    .map(|done| (done.created.total(), done.elapsed_ms, done.cleared.total()))
            };
            Msg::DevSeedDone { clear, result }
        });
    }

    /// 回收云端孤儿数据分桶（`tables/` 下清单未引用且早于 24h）。
    pub fn gc_cloud_orphan_chunks(&mut self) {
        if self.cloud_orphans_busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.cloud_orphans_busy = true;
        self.spawn(async move {
            let result = service::cloud_orphan_chunks_gc(&pool, &data_dir).await;
            Msg::Operation {
                ok: result.is_ok(),
                message: match result {
                    Ok(gc) => format!(
                        "已回收 {} 个孤儿数据分桶{}",
                        gc.deleted_buckets,
                        if gc.errors.is_empty() {
                            String::new()
                        } else {
                            format!("（{} 个对象失败）", gc.errors.len())
                        }
                    ),
                    Err(error) => error,
                },
            }
        });
    }

    pub fn open_sync_recovery(&mut self) {
        self.sync_key_mismatch = true;
        self.sync_recovery_message = None;
    }

    pub fn close_sync_recovery(&mut self) {
        self.sync_key_mismatch = false;
        self.sync_recovery_message = None;
        self.sync_bundle_pending = None;
        self.sync_bundle_force = false;
    }

    /// 导出密钥包（JSON，不含明文密码）：原生保存对话框。
    pub fn export_sync_bundle(&mut self, tx: &mut rune::Tx) {
        let dir = self.data_dir.clone();
        let name = format!(
            "orbit-crypto-bundle-{}.json",
            chrono::Local::now().format("%Y-%m-%d")
        );
        tx.save_file(
            rune::FileDialogOptions {
                title: "导出同步密钥包".into(),
                file_name: Some(name),
                filters: vec![("JSON".into(), vec!["json".into()])],
                ..Default::default()
            },
            move |s: &mut State, result, _| match result {
                Ok(Some(path)) => match service::sync_export_bundle_json(&dir) {
                    Ok(json) => {
                        if let Err(error) = std::fs::write(&path, json) {
                            s.fail_operation(format!("写入密钥包失败：{error}"));
                        } else {
                            s.settings_message =
                                Some((true, format!("密钥包已导出 → {}", path.display())));
                        }
                    }
                    Err(error) => s.fail_operation(error),
                },
                Ok(None) => {}
                Err(error) => s.fail_operation(format!("保存对话框不可用：{error}")),
            },
        );
    }

    /// 选择密钥包（JSON）：读入内存，等待输入同步密码后导入。
    pub fn pick_sync_bundle(&mut self, tx: &mut rune::Tx) {
        tx.open_file(
            rune::FileDialogOptions {
                title: "导入同步密钥包".into(),
                filters: vec![("JSON".into(), vec!["json".into()])],
                ..Default::default()
            },
            |s: &mut State, result, _| match result {
                Ok(Some(path)) => match std::fs::read_to_string(&path) {
                    Ok(json) => {
                        let name = path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "密钥包".to_string());
                        s.sync_bundle_pending = Some((name.clone(), json));
                        s.sync_bundle_force = false;
                        s.sync_recovery_message =
                            Some(format!("已选择「{name}」，输入同步密码后导入"));
                    }
                    Err(error) => {
                        s.sync_recovery_message = Some(format!("读取密钥包失败：{error}"));
                    }
                },
                Ok(None) => {}
                Err(error) => {
                    s.sync_recovery_message = Some(format!("打开文件失败：{error}"));
                }
            },
        );
    }

    /// 导入已选密钥包；本地元数据不一致时先提示「强制覆盖」，再次点击才带 force。
    pub fn import_sync_bundle(&mut self) {
        let Some((name, json)) = self.sync_bundle_pending.clone() else {
            self.sync_recovery_message = Some("请先选择密钥包".to_string());
            return;
        };
        let password = self.sync_bundle_password.text.clone();
        if password.is_empty() {
            self.sync_recovery_message = Some("请输入同步密码".to_string());
            return;
        }
        let dir = self.data_dir.clone();
        let force = self.sync_bundle_force;
        self.spawn(async move {
            match service::sync_import_bundle_json(&dir, &json, &password, force) {
                Ok(()) => Msg::SyncRecovered(format!("密钥包「{name}」已导入并解锁")),
                Err(error) => Msg::SyncOutcome {
                    message: error,
                    key_mismatch: true,
                },
            }
        });
    }

    /// 确认「以本机为准」：全量重加密云端（云端独有数据会被覆盖丢弃）。
    pub fn rekey_cloud(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(record) = self
            .settings_data
            .as_ref()
            .and_then(|d| d.sync_config.clone())
        else {
            self.sync_recovery_message = Some("请先保存同步配置".to_string());
            return;
        };
        let data_dir = self.data_dir.clone();
        self.sync_rekey_confirm = false;
        self.spawn_operation(async move {
            let engine = service::sync_engine(&pool, &data_dir)?;
            service::sync_rekey(&engine, &record, &data_dir).await
        });
    }

    /// v1 → v2 升级：校验密码后改为确定性派生，并紧接着全量重加密云端。
    pub fn upgrade_sync_v2(&mut self) {
        let password = self.sync_crypto_password.text.clone();
        if password.is_empty() {
            self.set_settings_error(Some("同步密码"), "请先填写同步密码");
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(record) = self
            .settings_data
            .as_ref()
            .and_then(|d| d.sync_config.clone())
        else {
            self.settings_message = Some((false, "升级后需要重传云端：尚未配置云同步".to_string()));
            return;
        };
        let data_dir = self.data_dir.clone();
        self.sync_upgrade_confirm = false;
        self.spawn_operation(async move {
            service::sync_upgrade_v2(&data_dir, &password)?;
            let engine = service::sync_engine(&pool, &data_dir)?;
            let summary = service::sync_rekey(&engine, &record, &data_dir).await?;
            Ok(format!("已升级到 v2 并重传云端。{summary}"))
        });
    }

    /// 修改同步密码（v1 只重包装；v2 改密 + 全量重传，失败自动回滚）。
    pub fn change_sync_password(&mut self) {
        let old = self.sync_old_password.text.clone();
        let new = self.sync_new_password.text.clone();
        if old.is_empty() || new.len() < 6 {
            let field = if old.is_empty() {
                "当前同步密码"
            } else {
                "新同步密码"
            };
            self.set_settings_error(Some(field), "请填写当前密码与至少 6 位的新密码");
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn_operation(async move {
            let engine = service::sync_engine(&pool, &data_dir)?;
            service::sync_change_password(&pool, &engine, &data_dir, &old, &new).await
        });
    }

    /// 断开同步二次确认：先提示核对影响，确认后才清本机配置。
    pub fn ask_disconnect_sync(&mut self) {
        self.simple_confirm = Some(SimpleConfirm {
            kind: "disconnect",
            title: "断开云同步",
            message: "将清除本机同步配置（云端数据与同步密钥保留）。之后可重新配置同账号继续同步。"
                .to_string(),
            confirm_label: "断开同步",
            aux: false,
            target: None,
        });
    }

    /// 明文导出二次确认：未加密隐私风险提示，确认后才弹保存对话框。
    pub fn ask_plaintext_export(&mut self, csv: bool) {
        self.simple_confirm = Some(SimpleConfirm {
            kind: "plaintext-export",
            title: if csv {
                "导出明文 CSV"
            } else {
                "导出明文 JSON"
            },
            message: "明文导出不加密、不脱敏，任何拿到文件的人都能读取全部任务数据；请妥善保管。"
                .to_string(),
            confirm_label: "继续导出",
            aux: csv,
            target: None,
        });
    }

    pub fn cancel_simple_confirm(&mut self) {
        self.simple_confirm = None;
    }

    pub fn confirm_simple(&mut self, tx: &mut rune::Tx) {
        let Some(confirm) = self.simple_confirm.take() else {
            return;
        };
        match confirm.kind {
            "disconnect" => self.disconnect_sync(),
            "plaintext-export" => self.export_plaintext(tx, confirm.aux),
            "batch-delete" => self.confirm_batch_delete(),
            "attachment-remove" => {
                if let Some(link_id) = confirm.target {
                    self.remove_attachment(link_id);
                }
            }
            "subtask-delete" => {
                if let Some(subtask_id) = confirm.target {
                    self.delete_subtask(subtask_id);
                }
            }
            _ => {}
        }
    }

    pub fn disconnect_sync(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn_settings_write(async move {
            service::sync_disconnect(&pool, &data_dir).await?;
            Ok("已断开云同步（云端数据保留）".to_string())
        });
    }

    pub fn export_backup(&mut self, upload_cloud: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn_settings_write(async move {
            let (path, size) = service::backup_export(&pool, &data_dir, upload_cloud).await?;
            Ok(format!("备份已导出：{path}（{}）", format_size(size)))
        });
    }

    /// 选择备份文件（原生打开对话框）：选中即走预览，确认后才覆盖。
    pub fn pick_backup_file(&mut self, tx: &mut rune::Tx) {
        tx.open_file(
            rune::FileDialogOptions {
                title: "选择备份文件".into(),
                filters: vec![(
                    "Orbit 备份".into(),
                    vec!["orfullsync".into(), "waitfullsync".into(), "orsync".into()],
                )],
                ..Default::default()
            },
            |s: &mut State, result, _| match result {
                Ok(Some(path)) => {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "备份文件".to_string());
                    s.backup_path = TextEdit::new(path.to_string_lossy().into_owned());
                    s.preview_local_backup(path, name);
                }
                Ok(None) => {}
                Err(error) => {
                    s.settings_message = Some((false, format!("打开文件失败：{error}")));
                }
            },
        );
    }

    pub fn import_backup(&mut self) {
        let path = self.backup_path.text.trim().to_string();
        if path.is_empty() {
            let field = if self.settings_section == 6 {
                "恢复备份"
            } else {
                "从路径恢复"
            };
            self.set_settings_error(Some(field), "请填写备份文件路径");
            return;
        }
        let label = std::path::Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "备份文件".to_string());
        // 手输路径也先解密预览，确认后才覆盖（与列表/云端恢复同口径）。
        self.preview_local_backup(std::path::PathBuf::from(path), label);
    }

    pub fn delete_backup(&mut self, path: String) {
        self.spawn_operation(async move {
            service::delete_backup(std::path::Path::new(&path)).await?;
            Ok("备份已删除".to_string())
        });
    }

    pub fn set_backup_auto(&mut self, enabled: bool) {
        let data_dir = self.data_dir.clone();
        let mut prefs = self
            .settings_data
            .as_ref()
            .map(|d| d.backup_prefs.clone())
            .unwrap_or_default();
        prefs.local_backup_enabled = enabled;
        self.spawn_operation(async move {
            service::save_backup_prefs(&data_dir, &prefs).await?;
            Ok(if enabled {
                "已开启同步前自动备份".to_string()
            } else {
                "已关闭同步前自动备份".to_string()
            })
        });
    }

    pub fn set_backup_keep_latest(&mut self, keep: bool) {
        let data_dir = self.data_dir.clone();
        let mut prefs = self
            .settings_data
            .as_ref()
            .map(|d| d.backup_prefs.clone())
            .unwrap_or_default();
        prefs.keep_latest = keep;
        self.spawn_operation(async move {
            service::save_backup_prefs(&data_dir, &prefs).await?;
            Ok(if keep {
                "已设为仅保留最新备份".to_string()
            } else {
                "已设为保留全部备份".to_string()
            })
        });
    }

    pub fn set_trash_retention(&mut self, days: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move {
            service::set_trash_retention_days(&pool, days).await?;
            Ok(format!("回收站保留已设为 {days} 天"))
        });
    }

    pub fn set_digest_prefs(&mut self, enabled: bool, hour: i64) {
        let minute = self
            .settings_data
            .as_ref()
            .map(|d| d.digest_minute)
            .unwrap_or(0);
        self.set_digest_time(enabled, hour, minute);
    }

    /// 任意 HH:mm 摘要时刻（core `digest_api` 收任意 0–23/0–59）。
    pub fn set_digest_time(&mut self, enabled: bool, hour: i64, minute: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (hour, minute) = (hour.clamp(0, 23), minute.clamp(0, 59));
        self.spawn_settings_write(async move {
            service::set_digest_prefs(&pool, enabled, hour, minute).await?;
            Ok("每日摘要设置已保存".to_string())
        });
    }

    /// 摘要时刻输入（HH:mm）提交：非法输入提示并保留原值。
    pub fn apply_digest_time_input(&mut self) {
        let raw = self.digest_time_input.text.trim().to_string();
        let Some((hour, minute)) = orbit_core::api::digest_api::parse_hhmm(&raw) else {
            self.set_settings_error(Some("摘要时间"), "时间格式应为 HH:mm");
            return;
        };
        let enabled = self
            .settings_data
            .as_ref()
            .map(|d| d.digest_enabled)
            .unwrap_or(false);
        self.set_digest_time(enabled, hour, minute);
    }

    pub fn set_holiday_auto(&mut self, enabled: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move {
            service::set_holiday_auto(&pool, enabled).await?;
            Ok(if enabled {
                "已开启节假日自动更新".to_string()
            } else {
                "已关闭节假日自动更新".to_string()
            })
        });
    }

    pub fn refresh_holidays(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_operation(async move { service::update_holidays(&pool).await });
    }

    /// 单年节假日更新（设置页日历缓存「更新该年」；成功后重载设置数据与快照）。
    pub fn refresh_holiday_year(&mut self, year: i32) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move { service::fetch_holiday_year(&pool, year).await });
    }

    /// 预取今年起三年节假日（「更新三年」；与 GPUI 日历同口径）。
    pub fn refresh_holidays_three_years(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let start = chrono::Datelike::year(&chrono::Local::now());
        self.spawn_operation(
            async move { service::fetch_holiday_range(&pool, start, start + 2).await },
        );
    }

    /// 打开节假日范围更新弹层（默认今年～次年；core 允许 2013～今年+1）。
    pub fn open_holiday_range(&mut self) {
        let year = chrono::Datelike::year(&chrono::Local::now());
        let max = orbit_core::api::holiday_api::holiday_fetch_year_max(year);
        self.holiday_range_start = i64::from(year.min(max));
        self.holiday_range_end = i64::from(max.min(year + 1));
        self.holiday_range_open = true;
        self.holiday_range_busy = false;
        self.holiday_range_progress = None;
    }

    pub fn close_holiday_range(&mut self) {
        self.holiday_range_open = false;
        self.holiday_range_progress = None;
    }

    /// 起止年份步进（夹到 core 允许范围；结束年份不早于开始年份）。
    pub fn shift_holiday_range_year(&mut self, start: bool, delta: i64) {
        let now_year = chrono::Datelike::year(&chrono::Local::now());
        let max = i64::from(orbit_core::api::holiday_api::holiday_fetch_year_max(
            now_year,
        ));
        const MIN_YEAR: i64 = 2013;
        if start {
            self.holiday_range_start = (self.holiday_range_start + delta).clamp(MIN_YEAR, max);
            if self.holiday_range_end < self.holiday_range_start {
                self.holiday_range_end = self.holiday_range_start;
            }
        } else {
            self.holiday_range_end =
                (self.holiday_range_end + delta).clamp(self.holiday_range_start.max(MIN_YEAR), max);
        }
    }

    /// 启动范围更新：先订阅 core 进度广播（转发 `Msg::HolidayProgress`），再跑补写。
    pub fn start_holiday_range(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(waker)) =
            (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        if self.holiday_range_busy || self.holiday_range_end < self.holiday_range_start {
            return;
        }
        let start = self.holiday_range_start as i32;
        let end = self.holiday_range_end as i32;
        let mut rx = orbit_core::api::holiday_api::subscribe_holiday_progress();
        self.holiday_range_busy = true;
        self.holiday_range_progress = Some((0, (end - start + 1) as u32));
        let tx_progress = tx.clone();
        let wake = waker.clone();
        rt.spawn(async move {
            while let Ok(progress) = rx.recv().await {
                let done = matches!(
                    progress,
                    orbit_core::api::holiday_api::HolidayProgress::Done { .. }
                );
                let _ = tx_progress.send(Msg::HolidayProgress(Box::new(progress)));
                wake();
                if done {
                    break;
                }
            }
        });
        self.spawn_operation(async move { service::fetch_holiday_range(&pool, start, end).await });
    }

    /// 取消当前范围更新（core 幂等置位；进行中的年份结束时提前收口）。
    pub fn cancel_holiday_range(&mut self) {
        orbit_core::api::holiday_api::cancel_holiday_range_fetch();
    }

    // ── 通知历史 ────────────────────────────────────────────────────────────

    /// 装载最近 50 条通知历史（设置「通知」分区）。
    pub fn load_notifications(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn(async move {
            match service::notification_list(&pool).await {
                Ok(rows) => Msg::NotificationLog(rows),
                Err(error) => Msg::Error(error),
            }
        });
    }

    /// 清空通知历史（行内二次确认后执行）。
    pub fn clear_notifications(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.notification_clear_confirm = false;
        self.spawn(async move {
            match service::notification_clear(&pool).await {
                Ok(count) => Msg::Operation {
                    ok: true,
                    message: format!("通知历史已清空：{count} 条"),
                },
                Err(error) => Msg::Operation {
                    ok: false,
                    message: error,
                },
            }
        });
    }

    // ── CSV / ICS 导入 ──────────────────────────────────────────────────────

    /// 选择导入文件（原生打开对话框）：读入内存、按扩展名选预设并预览。
    pub fn pick_csv_file(&mut self, tx: &mut rune::Tx) {
        tx.open_file(
            rune::FileDialogOptions {
                title: "选择导入文件".into(),
                filters: vec![("CSV / ICS".into(), vec!["csv".into(), "ics".into()])],
                ..Default::default()
            },
            |s: &mut State, result, _| match result {
                Ok(Some(path)) => s.open_csv_file(path),
                Ok(None) => {}
                Err(error) => {
                    s.settings_message = Some((false, format!("打开文件失败：{error}")));
                }
            },
        );
    }

    fn open_csv_file(&mut self, path: std::path::PathBuf) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "导入文件".to_string());
        let content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(error) => {
                self.settings_message = Some((false, format!("读取导入文件失败：{error}")));
                return;
            }
        };
        if let Err(error) = orbit_core::api::csv_import_api::check_import_bytes(content.len()) {
            self.settings_message = Some((false, format!("文件超过导入上限：{error}")));
            return;
        }
        let preset = if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            "ics"
        } else {
            "orbit"
        };
        self.csv_import = CsvImportState {
            open: true,
            file_name: name,
            content,
            preset: preset.to_string(),
            preview: None,
            result: None,
            busy: true,
            error: None,
            job_id: None,
            processed: 0,
            total: None,
            cancelling: false,
        };
        self.repreview_csv();
    }

    /// 按当前预设重新解析预览（不写库）。
    pub fn set_csv_preset(&mut self, preset: &str) {
        if self.csv_import.preset == preset {
            return;
        }
        self.csv_import.preset = preset.to_string();
        self.repreview_csv();
    }

    fn repreview_csv(&mut self) {
        let content = self.csv_import.content.clone();
        if content.is_empty() {
            return;
        }
        let preset = self.csv_import.preset.clone();
        self.csv_import.busy = true;
        self.csv_import.error = None;
        self.csv_import.result = None;
        self.spawn(async move {
            Msg::CsvPreview(Box::new(
                service::preview_csv_import(&content, &preset).await,
            ))
        });
    }

    /// 确认导入：写入真实库（事件泵随后重拉快照）；必须已有成功预览且待导入 > 0。
    pub fn execute_csv_import(&mut self) {
        if self.csv_import.busy || self.csv_import.result.is_some() {
            return;
        }
        let Some(preview) = self.csv_import.preview.as_ref() else {
            return;
        };
        if preview.preset != self.csv_import.preset || preview.stats.success == 0 {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let content = self.csv_import.content.clone();
        let preset = self.csv_import.preset.clone();
        if content.is_empty() {
            return;
        }
        match service::start_csv_import_job(pool, content, preset) {
            Ok(job_id) => {
                self.csv_import.busy = true;
                self.csv_import.error = None;
                self.csv_import.job_id = Some(job_id);
                self.csv_import.processed = 0;
                self.csv_import.total = None;
                self.csv_import.cancelling = false;
                self.last_csv_poll = 0.0;
            }
            Err(error) => {
                self.csv_import.busy = false;
                self.csv_import.error = Some(error);
            }
        }
    }

    /// 导入结果摘要（与 Tauri CSV 结果口径一致：含失败数与逐行说明入口）。
    fn csv_import_summary(stats: &orbit_core::api::csv_import_api::CsvImportStats) -> String {
        let mut message = format!(
            "导入完成：成功 {} 行，跳过 {} 行",
            stats.success, stats.skipped
        );
        if stats.failed > 0 {
            message.push_str(&format!("，失败 {} 行", stats.failed));
        }
        message
    }

    fn finish_csv_import(&mut self, stats: orbit_core::api::csv_import_api::CsvImportStats) {
        let message = Self::csv_import_summary(&stats);
        self.csv_import.busy = false;
        self.csv_import.job_id = None;
        self.csv_import.cancelling = false;
        self.csv_import.result = Some(stats);
        self.settings_message = Some((true, message.clone()));
        self.push_toast(message, None, ToastKind::Success);
        self.reload();
    }

    /// 导入进度轮询（poll 每 0.2s 调一次；任务结束由 Msg::CsvJobStatus 收口）。
    pub fn poll_csv_job(&mut self, t: f64) {
        let Some(job_id) = self.csv_import.job_id.clone() else {
            return;
        };
        if t - self.last_csv_poll < 0.2 {
            return;
        }
        self.last_csv_poll = t;
        self.spawn(
            async move { Msg::CsvJobStatus(Box::new(service::csv_import_job_status(&job_id))) },
        );
    }

    pub fn cancel_csv_import(&mut self) {
        let Some(job_id) = self.csv_import.job_id.clone() else {
            return;
        };
        service::csv_import_job_cancel(&job_id);
        self.csv_import.cancelling = true;
    }

    pub fn close_csv_import(&mut self) {
        if let Some(job_id) = self.csv_import.job_id.take() {
            service::csv_import_job_cancel(&job_id);
            service::csv_import_job_drop(&job_id);
        }
        self.csv_import = CsvImportState::default();
    }

    pub fn run_maintenance(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn_operation(async move {
            let result = service::db_maintenance(&pool, &data_dir).await?;
            Ok(format!(
                "维护完成：VACUUM 回收 {} 页，附件清理 {} 个，日志清理 {} 行",
                result.pages_reclaimed, result.attachments_cleaned, result.log_rows_pruned
            ))
        });
    }

    /// 编辑器写路径：成功后只重载设置实体域（标签/模板/保存筛选器）；结果回到对应弹层。
    fn spawn_editor_write<F>(&mut self, target: u8, success: &'static str, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        // 本次写自带实体域重载，1s 内的 db-change 视为已覆盖。
        self.last_reload_started = Some(std::time::Instant::now());
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => match service::load_meta_patch(&pool).await {
                    Ok(meta) => Msg::EditorDone {
                        target,
                        ok: true,
                        message: success.to_string(),
                        meta: Some(Box::new(meta)),
                    },
                    Err(e) => Msg::EditorDone {
                        target,
                        ok: false,
                        message: e,
                        meta: None,
                    },
                },
                Err(e) => Msg::EditorDone {
                    target,
                    ok: false,
                    message: e,
                    meta: None,
                },
            }
        });
    }

    // ── 标签管理 ────────────────────────────────────────────────────────────

    pub fn open_label_manager(&mut self) {
        self.label_editor = LabelEditor {
            open: true,
            ..LabelEditor::default()
        };
    }

    pub fn close_label_manager(&mut self) {
        self.label_editor = LabelEditor::default();
    }

    pub fn begin_label_edit(&mut self, id: i64) {
        let Some(label) = self
            .snapshot
            .as_ref()
            .and_then(|s| s.labels.iter().find(|l| l.id == id))
        else {
            return;
        };
        self.label_editor.edit_id = Some(id);
        self.label_editor.name = TextEdit::new(label.title.clone());
        self.label_editor.color = label.hex_color.to_uppercase();
        self.label_editor.confirm_delete = None;
        self.label_editor.message = None;
    }

    /// 取消标签行内编辑：清空编辑态与草稿（保留弹层打开）。
    pub fn cancel_label_edit(&mut self) {
        self.label_editor.edit_id = None;
        self.label_editor.name = TextEdit::new("");
        self.label_editor.confirm_delete = None;
        self.label_editor.message = None;
    }

    pub fn set_label_color(&mut self, color: &str) {
        self.label_editor.color = color.to_uppercase();
    }

    pub fn save_label(&mut self) {
        let title = self.label_editor.name.text.trim().to_string();
        if title.is_empty() {
            self.label_editor.message = Some("请输入标签名称".to_string());
            return;
        }
        let color = self.label_editor.color.clone();
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(id) = self.label_editor.edit_id {
            self.spawn_editor_write(1, "标签已保存", async move {
                service::update_label(&pool, id, title, Some(color)).await
            });
        } else {
            self.spawn_editor_write(1, "标签已创建", async move {
                service::create_label(&pool, title, Some(color))
                    .await
                    .map(|_| ())
            });
        }
        self.label_editor.name = TextEdit::new("");
        self.label_editor.edit_id = None;
    }

    pub fn delete_label(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.label_editor.confirm_delete = None;
        self.label_editor.message = None;
        self.spawn_editor_write(1, "标签已删除", async move {
            service::delete_label(&pool, id).await
        });
    }

    // ── 保存筛选器 ──────────────────────────────────────────────────────────

    pub fn open_filter_editor(&mut self) {
        self.filter_editor = FilterEditor {
            open: true,
            ..FilterEditor::default()
        };
    }

    /// 侧栏「已归档」项目组展开/折叠。
    pub fn toggle_archived_projects(&mut self) {
        self.archived_open = !self.archived_open;
    }

    /// 筛选器「截止范围」快捷档：选非「不限」档时清空自定义区间（互斥）。
    pub fn set_filter_due_range(&mut self, value: u8) {
        self.filter_editor.due_range = value;
        if value != 0 {
            self.filter_editor.due_from = TextEdit::new("");
            self.filter_editor.due_until = TextEdit::new("");
        }
    }

    /// 编辑「截止起」时若区间非空则清空快捷档（互斥）。
    pub fn filter_due_from(&mut self) -> &mut TextEdit {
        if !self.filter_editor.due_from.text.trim().is_empty()
            || !self.filter_editor.due_until.text.trim().is_empty()
        {
            self.filter_editor.due_range = 0;
        }
        &mut self.filter_editor.due_from
    }

    /// 编辑「截止止」时若区间非空则清空快捷档（互斥）。
    pub fn filter_due_until(&mut self) -> &mut TextEdit {
        if !self.filter_editor.due_from.text.trim().is_empty()
            || !self.filter_editor.due_until.text.trim().is_empty()
        {
            self.filter_editor.due_range = 0;
        }
        &mut self.filter_editor.due_until
    }

    /// 筛选器日期字段当前值的本地零点毫秒（空/非法 → None；弹层初值用）。
    pub fn filter_date_value(&self, target: DateTarget) -> Option<i64> {
        let raw = match target {
            DateTarget::FilterDueFrom => &self.filter_editor.due_from.text,
            DateTarget::FilterDueUntil => &self.filter_editor.due_until.text,
            DateTarget::FilterCreatedFrom => &self.filter_editor.created_from.text,
            DateTarget::FilterDoneFrom => &self.filter_editor.done_from.text,
            _ => return None,
        };
        logic::parse_local_date(raw)
    }

    /// 日期选择器写回筛选器日期字段（`None` = 清除）；截止区间与快捷档互斥。
    pub fn set_filter_date(&mut self, target: DateTarget, day: Option<i64>) {
        let text = day.map(logic::format_local_date).unwrap_or_default();
        self.filter_editor.message = None;
        match target {
            DateTarget::FilterDueFrom => {
                self.filter_editor.due_from = TextEdit::new(text);
                self.filter_due_from();
            }
            DateTarget::FilterDueUntil => {
                self.filter_editor.due_until = TextEdit::new(text);
                self.filter_due_until();
            }
            DateTarget::FilterCreatedFrom => self.filter_editor.created_from = TextEdit::new(text),
            DateTarget::FilterDoneFrom => self.filter_editor.done_from = TextEdit::new(text),
            _ => {}
        }
    }

    pub fn close_filter_editor(&mut self) {
        self.filter_editor = FilterEditor::default();
    }

    /// 编辑已有筛选器：把 JSON 条件回填到表单；损坏时保留只读提示并禁止保存。
    pub fn begin_filter_edit(&mut self, id: i64) {
        let Some(filter) = self
            .snapshot
            .as_ref()
            .and_then(|s| s.saved_filters.iter().find(|f| f.id == id))
        else {
            return;
        };
        self.filter_editor = FilterEditor {
            open: true,
            edit_id: Some(id),
            name: TextEdit::new(filter.name.clone()),
            ..FilterEditor::default()
        };
        match logic::parse_saved_filter_conditions(&filter.conditions) {
            Some(conditions) => self.apply_conditions_to_editor(&conditions),
            None => {
                self.filter_editor.broken = true;
                self.filter_editor.message = Some(
                    "条件 JSON 损坏；为避免用空条件覆盖原设置，已禁止保存，请删除后重新创建"
                        .to_string(),
                )
            }
        }
    }

    fn apply_conditions_to_editor(&mut self, conditions: &logic::SavedFilterConditions) {
        let editor = &mut self.filter_editor;
        editor.status = match conditions.status.as_deref() {
            Some("pending") => 1,
            Some("doing") => 2,
            Some("done") => 3,
            _ => 0,
        };
        editor.priority = conditions.priority_min.unwrap_or(-1);
        editor.due_range = if conditions.due_overdue == Some(true) {
            7
        } else {
            conditions
                .due_within_days
                .and_then(|days| FILTER_DUE_DAY_CHOICES.iter().position(|d| *d == days))
                .map(|index| index as u8 + 1)
                .unwrap_or(0)
        };
        editor.favorite = conditions.favorite_only == Some(true);
        editor.projects = conditions
            .project_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();
        editor.labels = conditions
            .label_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();
        editor.due_from = TextEdit::new(date_input_text(conditions.due_from));
        editor.due_until = TextEdit::new(date_input_text(conditions.due_until));
        editor.created_from = TextEdit::new(date_input_text(conditions.created_from));
        editor.done_from = TextEdit::new(date_input_text(conditions.done_from));
        editor.has_reminder = tri_state_from(conditions.has_reminder);
        editor.has_attachment = tri_state_from(conditions.has_attachment);
        editor.has_open_subtask = tri_state_from(conditions.has_open_subtask);
    }

    /// 把表单拼成 core 认的 14 键 JSON；日期非法时返回中文错误。
    fn editor_to_conditions(&self) -> Result<logic::SavedFilterConditions, String> {
        filter_editor_conditions(&self.filter_editor)
    }

    pub fn save_filter_editor(&mut self) {
        // 条件损坏的既有筛选器不允许保存（空条件会覆盖原设置）。
        if self.filter_editor.broken {
            self.filter_editor.message =
                Some("条件 JSON 损坏；保存会覆盖原设置，已禁止。请删除后重新创建".to_string());
            return;
        }
        let name = self.filter_editor.name.text.trim().to_string();
        if name.is_empty() {
            self.filter_editor.message = Some("请输入筛选器名称".to_string());
            return;
        }
        let conditions = match self.editor_to_conditions() {
            Ok(conditions) => conditions,
            Err(message) => {
                self.filter_editor.message = Some(message);
                return;
            }
        };
        let json = conditions_to_json(&conditions);
        let id = self.filter_editor.edit_id;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(id) = id {
            self.spawn_editor_write(2, "筛选器已保存", async move {
                service::update_saved_filter(&pool, id, name, json).await
            });
        } else {
            self.spawn_editor_write(2, "筛选器已创建", async move {
                service::create_saved_filter(&pool, name, json).await
            });
        }
        self.filter_editor.name = TextEdit::new("");
        self.filter_editor.edit_id = None;
    }

    pub fn delete_filter(&mut self, id: i64) {
        if self
            .active_filter
            .as_ref()
            .is_some_and(|(active, _, _)| *active == id)
        {
            self.active_filter = None;
        }
        if self.filter_editor.edit_id == Some(id) {
            self.filter_editor = FilterEditor::default();
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_editor_write(2, "筛选器已删除", async move {
            service::delete_saved_filter(&pool, id).await
        });
    }

    /// 应用保存筛选器：切到任务页「全部」并清空项目筛选（条件内自行包含项目维度）。
    pub fn apply_saved_filter(&mut self, id: i64) {
        let Some(filter) = self
            .snapshot
            .as_ref()
            .and_then(|s| s.saved_filters.iter().find(|f| f.id == id))
            .cloned()
        else {
            return;
        };
        match logic::parse_saved_filter_conditions(&filter.conditions) {
            Some(conditions) => {
                self.page = Page::Todo;
                self.quick = QuickView::All;
                self.project_filter = None;
                self.project_scope = None;
                self.active_filter = Some((id, filter.name.clone(), conditions));
                self.rebuild_rows();
                self.persist_selection();
                self.push_toast(
                    format!("已应用筛选器「{}」", filter.name),
                    None,
                    ToastKind::Info,
                );
            }
            None => {
                self.push_toast(
                    format!("筛选器「{}」的条件无法解析，请重新保存", filter.name),
                    None,
                    ToastKind::Error,
                );
            }
        }
    }

    pub fn clear_saved_filter(&mut self) {
        self.active_filter = None;
        self.rebuild_rows();
    }

    /// 从当前视图/项目筛选生成「另存为」预设（与 GPUI `ConditionsPreset` 同口径）。
    fn preset_filter_conditions(&self) -> logic::SavedFilterConditions {
        let mut conditions = logic::SavedFilterConditions::default();
        match self.quick {
            QuickView::Done => conditions.status = Some("done".to_string()),
            QuickView::Undone => conditions.status = Some("pending".to_string()),
            QuickView::Favorite => conditions.favorite_only = Some(true),
            _ => {}
        }
        if let Some(Some(project_id)) = self.project_filter {
            conditions.project_ids = Some(vec![project_id]);
        }
        conditions
    }

    // ── 模板编辑器 ──────────────────────────────────────────────────────────

    pub fn open_template_editor(&mut self, id: Option<i64>) {
        if let Some(id) = id {
            let Some(template) = self
                .snapshot
                .as_ref()
                .and_then(|s| s.templates.iter().find(|t| t.id == id))
                .cloned()
            else {
                return;
            };
            let value: serde_json::Value =
                serde_json::from_str(&template.payload).unwrap_or(serde_json::Value::Null);
            if !value.is_object() {
                self.settings_message = Some((
                    false,
                    "模板内容已损坏，为避免空白覆盖已禁止编辑；请删除后重建".to_string(),
                ));
                return;
            }
            let object = value.as_object().cloned().unwrap_or_default();
            let get_str = |key: &str| {
                object
                    .get(key)
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let subtasks = object
                .get("subtasks")
                .and_then(|value| value.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            self.template_editor = TemplateEditor {
                open: true,
                edit_id: Some(id),
                name: TextEdit::new(template.name),
                title: TextEdit::new(get_str("title")),
                notes: TextEdit::new(get_str("notes")),
                priority: object
                    .get("priority")
                    .and_then(|value| value.as_i64())
                    .unwrap_or(0)
                    .clamp(0, 5) as i32,
                due_offset: TextEdit::new(
                    object
                        .get("due_offset_days")
                        .and_then(|value| value.as_i64())
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                ),
                subtasks: TextEdit::new(subtasks),
                confirm_delete: None,
                message: None,
            };
        } else {
            self.template_editor = TemplateEditor {
                open: true,
                ..TemplateEditor::default()
            };
        }
    }

    pub fn close_template_editor(&mut self) {
        self.template_editor = TemplateEditor::default();
    }

    pub fn save_template_editor(&mut self) {
        let editor = &self.template_editor;
        let name = editor.name.text.trim().to_string();
        if name.is_empty() {
            self.template_editor.message = Some("模板名称不能为空".to_string());
            return;
        }
        let due_offset = editor.due_offset.text.trim().to_string();
        let due_offset = if due_offset.is_empty() {
            None
        } else {
            match due_offset.parse::<i64>() {
                Ok(value) => Some(value),
                Err(_) => {
                    self.template_editor.message = Some("截止偏移天数必须是整数".to_string());
                    return;
                }
            }
        };
        let mut object = serde_json::Map::new();
        let title = editor.title.text.trim().to_string();
        if !title.is_empty() {
            object.insert("title".into(), serde_json::json!(title));
        }
        let notes = editor.notes.text.trim().to_string();
        if !notes.is_empty() {
            object.insert("notes".into(), serde_json::json!(notes));
        }
        if editor.priority != 0 {
            object.insert("priority".into(), serde_json::json!(editor.priority));
        }
        if let Some(offset) = due_offset {
            object.insert("due_offset_days".into(), serde_json::json!(offset));
        }
        let subtasks: Vec<&str> = editor
            .subtasks
            .text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        if !subtasks.is_empty() {
            object.insert("subtasks".into(), serde_json::json!(subtasks));
        }
        let payload = serde_json::Value::Object(object).to_string();
        let id = editor.edit_id;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(id) = id {
            self.spawn_editor_write(3, "模板已保存", async move {
                service::update_template(&pool, id, name, payload)
                    .await
                    .map(|_| ())
            });
        } else {
            self.spawn_editor_write(3, "模板已创建", async move {
                service::create_template(&pool, name, payload)
                    .await
                    .map(|_| ())
            });
        }
        self.template_editor.open = false;
        self.template_editor.edit_id = None;
    }

    pub fn delete_template(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.template_editor.confirm_delete = None;
        self.spawn_editor_write(3, "模板已删除", async move {
            service::delete_template(&pool, id).await
        });
    }

    pub fn set_master_password(&mut self) {
        let password = self.master_new.text.clone();
        let confirm = self.master_confirm.text.clone();
        if password.len() < 8 {
            self.set_settings_error(Some("主密码"), "主密码至少 8 位");
            return;
        }
        if password != confirm {
            self.set_settings_error(Some("确认主密码"), "两次输入的主密码不一致");
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.clone();
        self.spawn(async move {
            if let Err(error) = service::setup_master_password(&pool, &dir, &password).await {
                return Msg::Error(error);
            }
            match service::boot_dir(dir).await {
                Ok(outcome) => Msg::Reboot(Box::new(outcome)),
                Err(error) => Msg::Error(error),
            }
        });
    }

    pub fn change_master_password(&mut self) {
        let old = self.master_old.text.clone();
        let new = self.master_new.text.clone();
        let confirm = self.master_confirm.text.clone();
        if new.len() < 8 || new != confirm {
            self.set_settings_error(Some("新密码"), "新密码至少 8 位且两次输入一致");
            return;
        }
        let dir = self.data_dir.clone();
        self.spawn_settings_write(async move {
            service::change_master_password(&dir, &old, &new)?;
            Ok("主密码已修改".to_string())
        });
    }

    pub fn clear_master_password(&mut self) {
        let password = self.master_old.text.clone();
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.clone();
        self.spawn(async move {
            if let Err(error) = service::clear_master_password(&pool, &dir, &password).await {
                return Msg::Error(error);
            }
            match service::boot_dir(dir).await {
                Ok(outcome) => Msg::Reboot(Box::new(outcome)),
                Err(error) => Msg::Error(error),
            }
        });
    }

    /// 明文导出（JSON / CSV）：原生保存对话框选路径，后台生成内容并写文件。
    pub fn export_plaintext(&mut self, tx: &mut rune::Tx, csv: bool) {
        if self.pool.is_none() {
            return;
        }
        let extension = if csv { "csv" } else { "json" };
        let default_name = format!(
            "orbit-export-{}.{extension}",
            chrono::Local::now().format("%Y-%m-%d")
        );
        tx.save_file(
            rune::FileDialogOptions {
                title: "导出明文数据".into(),
                file_name: Some(default_name),
                filters: vec![(extension.to_uppercase(), vec![extension.into()])],
                ..Default::default()
            },
            move |s: &mut State, result, _| match result {
                Ok(Some(path)) => {
                    let Some(pool) = s.pool.clone() else {
                        return;
                    };
                    let exclude_deleted = s.export_exclude_deleted;
                    s.spawn_operation(async move {
                        let result = service::export_plaintext(&pool, csv, exclude_deleted).await?;
                        std::fs::write(&path, &result.content)
                            .map_err(|error| format!("写入导出文件失败：{error}"))?;
                        let rows: usize = result.table_counts.values().sum();
                        Ok(format!(
                            "{} 已导出：{} 行 / {} 字节 → {}",
                            extension.to_uppercase(),
                            rows,
                            result.content.len(),
                            path.display()
                        ))
                    });
                }
                Ok(None) => {}
                Err(error) => s.fail_operation(format!("保存对话框不可用：{error}")),
            },
        );
    }

    /// ICS 导出（RFC 5545 VTODO）：原生保存对话框选路径。
    pub fn export_ics(&mut self, tx: &mut rune::Tx) {
        if self.pool.is_none() {
            return;
        }
        let default_name = format!("orbit-{}.ics", chrono::Local::now().format("%Y-%m-%d"));
        tx.save_file(
            rune::FileDialogOptions {
                title: "导出 ICS".into(),
                file_name: Some(default_name),
                filters: vec![("ICS".into(), vec!["ics".into()])],
                ..Default::default()
            },
            move |s: &mut State, result, _| match result {
                Ok(Some(path)) => {
                    let Some(pool) = s.pool.clone() else {
                        return;
                    };
                    s.spawn_operation(async move {
                        let (content, _suggested, bytes) = service::export_ics(&pool).await?;
                        std::fs::write(&path, &content)
                            .map_err(|error| format!("写入 ICS 文件失败：{error}"))?;
                        Ok(format!("ICS 已导出：{bytes} 字节 → {}", path.display()))
                    });
                }
                Ok(None) => {}
                Err(error) => s.fail_operation(format!("保存对话框不可用：{error}")),
            },
        );
    }

    /// 同步路径里的操作失败：状态栏不可见时也能看到结果。
    fn fail_operation(&mut self, message: String) {
        self.settings_message = Some((false, message));
    }

    /// 从模板新建任务（payload 的 title/notes/priority/due_offset_days/subtasks）。
    /// 套用模板：payload 预填新建抽屉（Tauri `openCreateFormFromTemplate` 同口径），
    /// 由用户确认后再建任务；不再跳过表单直接落库。
    pub fn apply_template(&mut self, template_id: i64, tx: &mut rune::Tx) {
        let Some(template) = self
            .snapshot
            .as_ref()
            .and_then(|s| s.templates.iter().find(|t| t.id == template_id))
            .cloned()
        else {
            return;
        };
        let payload: serde_json::Value =
            serde_json::from_str(&template.payload).unwrap_or(serde_json::Value::Null);
        let title = payload
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or(&template.name)
            .to_string();
        let notes = payload
            .get("notes")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let priority = payload
            .get("priority")
            .and_then(|v| v.as_i64())
            .unwrap_or(0) as i32;
        let due_offset = payload.get("due_offset_days").and_then(|v| v.as_i64());
        let subtasks: Vec<String> = payload
            .get("subtasks")
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        self.open_create(tx);
        self.create_title = TextEdit::new(title);
        self.create_desc = TextEdit::new(notes);
        self.create_priority = priority.clamp(0, 5);
        if let Some(days) = due_offset {
            let due =
                logic::day_start(logic::local_today_zero()) + days * 86_400_000 + 18 * 3_600_000;
            self.create_due = TextEdit::new(logic::format_local_datetime(due));
        }
        self.create_subtasks = TextEdit::new(subtasks.join("\n"));
    }

    /// 动作行「模板」：挑一个模板直接新建任务（无模板时给建模板入口）。
    pub fn open_templates_menu(&mut self, tx: &mut rune::Tx) {
        let templates = self
            .snapshot
            .as_ref()
            .map(|s| s.templates.clone())
            .unwrap_or_default();
        let mut menu = rune::PopupMenu::new();
        for template in &templates {
            menu = menu.item(rune::PopupItem::new(
                format!("tpl:{}", template.id),
                template.name.clone(),
            ));
        }
        if !templates.is_empty() {
            menu = menu.separator();
        }
        menu = menu.item(rune::PopupItem::new("new", "新建模板…"));
        if !templates.is_empty() {
            menu = menu.item(rune::PopupItem::new("manage", "管理模板…"));
        }
        tx.popup_menu(
            menu,
            "templates",
            |s: &mut State, picked, tx| match picked {
                Some("new") => {
                    s.page = Page::Settings;
                    s.settings_section = 8;
                    s.open_template_editor(None);
                }
                Some("manage") => {
                    s.page = Page::Settings;
                    s.settings_section = 8;
                }
                Some(id) => {
                    if let Some(id) = id.strip_prefix("tpl:")
                        && let Ok(id) = id.parse::<i64>()
                    {
                        s.apply_template(id, tx);
                    }
                }
                None => {}
            },
        );
    }

    /// 动作行「更多」：视图/隐藏已完成/多选与页面入口（锚在按钮下方）。
    pub fn open_page_menu(&mut self, tx: &mut rune::Tx) {
        let mut views = rune::PopupMenu::new();
        for mode in ViewMode::ALL {
            views = views.item(
                rune::PopupItem::new(format!("view:{}", mode.key()), mode.label())
                    .checked(self.view_mode == mode),
            );
        }
        let hide_disabled = matches!(self.quick, QuickView::Done | QuickView::Planned);
        let menu = rune::PopupMenu::new()
            .item(
                rune::PopupItem::new("new", "新建任务").key_equivalent(
                    "ctrl+n"
                        .parse()
                        .unwrap_or_else(|_| "ctrl+n".parse().expect("shortcut")),
                ),
            )
            .separator()
            .submenu("视图", views)
            .item(rune::PopupItem::new("view-options", "视图选项…"))
            .item(
                rune::PopupItem::new("hide-done", "隐藏已完成")
                    .checked(self.hide_completed)
                    .enabled(!hide_disabled),
            )
            .item(rune::PopupItem::new("new-project", "新建项目…"))
            .item(rune::PopupItem::new("review", "项目回顾…"))
            .item(rune::PopupItem::new("weekly", "周回顾…"))
            .item(rune::PopupItem::new("plan-day", "规划今天…"))
            .item(rune::PopupItem::new("triage", "分诊未分组任务…"))
            .item(
                rune::PopupItem::new("multi", "多选模式")
                    .checked(self.multi_mode)
                    .key_equivalent(
                        "ctrl+shift+m"
                            .parse()
                            .unwrap_or_else(|_| "ctrl+shift+m".parse().expect("shortcut")),
                    ),
            )
            .separator()
            .item(rune::PopupItem::new("stats", "统计"))
            .item(rune::PopupItem::new("trash", "回收站"))
            .item(rune::PopupItem::new("refresh", "刷新"))
            .item(rune::PopupItem::new("settings", "设置"))
            .item(rune::PopupItem::new("about", "关于"));
        tx.popup_menu(
            menu,
            "page-more",
            |s: &mut State, picked, tx| match picked {
                Some("new") => s.open_quick_add(tx),
                Some("view-options") => s.open_view_options(),
                Some("hide-done") => {
                    s.hide_completed = !s.hide_completed;
                    s.rebuild_rows();
                    save_prefs(s);
                }
                Some("new-project") => s.open_project_editor(None, tx),
                Some("review") => s.open_review(tx),
                Some("weekly") => s.open_weekly_review(),
                Some("plan-day") => s.open_plan_day(),
                Some("triage") => s.open_triage(),
                Some("multi") => {
                    s.multi_mode = !s.multi_mode;
                    s.multi.clear();
                    s.multi_anchor = None;
                }
                Some("stats") => s.open_stats(),
                Some("trash") => s.open_trash(),
                Some("refresh") => s.reload(),
                Some("settings") => s.page = Page::Settings,
                Some("about") => s.page = Page::About,
                Some(id) => {
                    if let Some(key) = id.strip_prefix("view:")
                        && let Some(mode) = ViewMode::ALL.iter().find(|m| m.key() == key)
                    {
                        s.set_view_mode(*mode);
                    }
                }
                None => {}
            },
        );
    }

    pub fn open_data_dir(&mut self) {
        let _ = rune::open_path(&self.data_dir);
    }

    pub fn open_log_dir(&mut self) {
        let dir = service::log_dir(&self.data_dir);
        let _ = std::fs::create_dir_all(&dir);
        let _ = rune::open_path(&dir);
    }

    // ── 多选批量 ────────────────────────────────────────────────────────────

    pub fn toggle_multi(&mut self, id: i64) {
        self.multi_anchor = Some(id);
        if !self.multi.remove(&id) {
            self.multi.insert(id);
        }
    }

    /// Shift+点击：以上次勾选为锚做可见行区间选择（Tauri `toggleSelect(id, shift)` 同口径，
    /// 区间替换当前多选集；无锚或锚不可见时退普通勾选）。
    pub fn toggle_multi_shift(&mut self, id: i64) {
        self.multi_mode = true;
        if let Some(anchor) = self.multi_anchor {
            let ids: Vec<i64> = self
                .rows
                .iter()
                .filter_map(|row| match row {
                    logic::ListRow::Task(index) => self.task_refs.get(*index).map(|task| task.id),
                    _ => None,
                })
                .collect();
            if let (Some(a), Some(b)) = (
                ids.iter().position(|candidate| *candidate == anchor),
                ids.iter().position(|candidate| *candidate == id),
            ) {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                self.multi = ids[lo..=hi].iter().copied().collect();
                return;
            }
        }
        self.toggle_multi(id);
    }

    pub fn clear_multi(&mut self) {
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        self.batch_labels_open = false;
    }

    /// 批量标签弹层：打开时取所选任务标签交集作为基线勾选。
    pub fn open_batch_labels(&mut self) {
        if self.multi.is_empty() {
            return;
        }
        let mut selected = self.multi.iter().copied();
        let mut base: Option<HashSet<i64>> = None;
        if let Some(snapshot) = &self.snapshot {
            for id in selected.by_ref() {
                let linked: HashSet<i64> = snapshot
                    .task_label_index
                    .get(&id)
                    .map(|labels| labels.iter().copied().collect())
                    .unwrap_or_default();
                base = Some(match base {
                    None => linked,
                    Some(current) => current.intersection(&linked).copied().collect(),
                });
            }
        }
        self.batch_labels = base.clone().unwrap_or_default();
        self.batch_labels_base = base.unwrap_or_default();
        self.batch_labels_open = true;
    }

    pub fn close_batch_labels(&mut self) {
        self.batch_labels_open = false;
    }

    pub fn toggle_batch_label(&mut self, id: i64) {
        if !self.batch_labels.remove(&id) {
            self.batch_labels.insert(id);
        }
    }

    /// 应用批量标签：按「基线交集 → 当前勾选」的差异逐任务增删。
    pub fn apply_batch_labels(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            self.batch_labels_open = false;
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let added: Vec<i64> = self
            .batch_labels
            .difference(&self.batch_labels_base)
            .copied()
            .collect();
        let removed: Vec<i64> = self
            .batch_labels_base
            .difference(&self.batch_labels)
            .copied()
            .collect();
        self.batch_labels_open = false;
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        if added.is_empty() && removed.is_empty() {
            return;
        }
        // 记录整批标签差异（撤销反向增删）。
        let added_pairs: Vec<(i64, i64)> = ids
            .iter()
            .flat_map(|id| added.iter().map(move |label| (*id, *label)))
            .collect();
        let removed_pairs: Vec<(i64, i64)> = ids
            .iter()
            .flat_map(|id| removed.iter().map(move |label| (*id, *label)))
            .collect();
        if !added_pairs.is_empty() || !removed_pairs.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Labels {
                added: added_pairs,
                removed: removed_pairs,
            }));
        }
        self.push_toast("已更新标签", None, ToastKind::Success);
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                for label_id in &added {
                    service::toggle_task_label(&pool, id, *label_id, false).await?;
                }
                for label_id in &removed {
                    service::toggle_task_label(&pool, id, *label_id, true).await?;
                }
            }
            Ok(())
        });
    }

    /// 多选集合是否全部已完成（批量条「完成/未完成」动态标签）。
    pub fn multi_all_done(&self) -> bool {
        !self.multi.is_empty()
            && self
                .multi
                .iter()
                .all(|id| self.task(*id).is_some_and(|task| task.done != 0))
    }

    /// 多选集合是否全部已收藏（批量条「收藏/取消收藏」动态标签）。
    pub fn multi_all_favorite(&self) -> bool {
        !self.multi.is_empty()
            && self
                .multi
                .iter()
                .all(|id| self.task(*id).is_some_and(|task| task.is_favorite != 0))
    }

    /// 多选集合是否全部在「我的一天」（批量条「我的一天/移出我的一天」动态标签）。
    pub fn multi_all_my_day(&self) -> bool {
        let today = logic::local_today_zero();
        !self.multi.is_empty()
            && self.multi.iter().all(|id| {
                self.task(*id)
                    .is_some_and(|task| task.my_day_date == Some(today))
            })
    }

    /// 多选 id 按当前可见行序输出（Tauri 批量动作按列表顺序处理；隐藏选中项按 id 兜底）。
    fn multi_ids_ordered(&self) -> Vec<i64> {
        let mut ids = Vec::new();
        for &idx in &self.visible_indices {
            if let Some(task) = self.task_refs.get(idx)
                && self.multi.contains(&task.id)
            {
                ids.push(task.id);
            }
        }
        let mut rest: Vec<i64> = self
            .multi
            .iter()
            .copied()
            .filter(|id| !ids.contains(id))
            .collect();
        rest.sort_unstable();
        ids.extend(rest);
        ids
    }

    /// 批量状态流转目标（批量条同源）：全已完成 → 移回待办；否则 → 移入进行中。
    pub fn batch_status_target(&self) -> &'static str {
        if self.multi_all_done() {
            "pending"
        } else {
            "doing"
        }
    }

    /// 批量状态流转（对齐 Tauri 批量条）：全已完成 → 移回待办；否则 → 移入进行中。
    /// `set_status` 对 pending/doing 均清完成态；撤销写回原 status/done/done_at。
    pub fn batch_toggle_status(&mut self) {
        let ids = self.multi_ids_ordered();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let target = self.batch_status_target();
        let previous: Vec<BatchStatusItem> = ids
            .iter()
            .filter_map(|id| {
                self.task(*id).map(|task| BatchStatusItem {
                    task_id: *id,
                    previous_status: task.status.clone(),
                    previous_done: task.done != 0,
                    previous_done_at: task.done_at,
                })
            })
            .collect();
        if !previous.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Status(previous)));
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        let target = target.to_string();
        self.spawn_tasks_patch(ids.clone(), async move {
            for id in ids {
                service::set_status(&pool, id, target.clone()).await?;
            }
            Ok(())
        });
    }

    pub fn batch_complete(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        // 记录旧完成态：Ctrl+Z 一次撤销整批；重复任务下一期由 Msg::BatchCompleted 回填。
        let items: Vec<BatchCompletion> = ids
            .iter()
            .filter_map(|id| {
                self.task(*id).map(|task| BatchCompletion {
                    task_id: *id,
                    previous_done: task.done != 0,
                    previous_done_at: task.done_at,
                    next_instance: None,
                })
            })
            .collect();
        if !items.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Complete(items)));
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        self.spawn_batch_complete(async move {
            let mut next_items = Vec::new();
            for id in ids {
                if let Ok((_, next_instance)) = service::complete_with_next(&pool, id).await {
                    next_items.push((id, next_instance));
                }
            }
            Ok(next_items)
        });
    }

    /// 批量移回待办：与 Tauri 列表工具条「移回待办」同语义，不派生重复下一期。
    pub fn batch_uncomplete(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let items: Vec<BatchCompletion> = ids
            .iter()
            .filter_map(|id| {
                self.task(*id).map(|task| BatchCompletion {
                    task_id: *id,
                    previous_done: task.done != 0,
                    previous_done_at: task.done_at,
                    next_instance: None,
                })
            })
            .collect();
        if !items.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Complete(items)));
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                service::restore_completion(&pool, id, false, None).await?;
            }
            Ok(())
        });
    }

    pub fn batch_favorite(&mut self, favorite: bool) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous: Vec<(i64, bool)> = ids
            .iter()
            .filter_map(|id| self.task(*id).map(|task| (*id, task.is_favorite != 0)))
            .collect();
        if !previous.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Favorite(previous)));
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                service::set_favorite(&pool, id, favorite).await?;
            }
            Ok(())
        });
    }

    /// 批量改期菜单（今天/明天/下周一/清除截止；保时刻，零点归 18:00）。
    pub fn open_batch_due_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new();
        for (id, label) in [
            ("batch-due:today", "今天"),
            ("batch-due:tomorrow", "明天"),
            ("batch-due:next_monday", "下周一"),
            ("batch-due:clear", "清除截止"),
        ] {
            menu = menu.item(rune::PopupItem::new(id, label));
        }
        tx.popup_menu(menu, "batch-due-btn", move |s: &mut State, picked, _| {
            if let Some(picked) = picked
                && let Some(preset) = picked.strip_prefix("batch-due:")
            {
                s.batch_set_due_preset(preset);
            }
        });
    }

    pub fn batch_set_due_preset(&mut self, preset: &str) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let today = logic::local_today_zero();
        let target = match preset {
            "today" => Some(today),
            "tomorrow" => Some(today + 86_400_000),
            "next_monday" => Some(logic::day_start(logic::next_monday_due())),
            "clear" => None,
            _ => return,
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        // 先按当前快照算好目标值（保原时刻/零点归 18:00），再清多选。
        let planned: Vec<(i64, Option<i64>)> = ids
            .iter()
            .map(|id| {
                let due = self.task(*id).and_then(|task| task.due_date);
                (*id, target.map(|day| logic::due_on_day(due, day)))
            })
            .collect();
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        if planned.is_empty() {
            return;
        }
        let previous: Vec<(i64, Option<i64>)> = ids
            .iter()
            .filter_map(|id| self.task(*id).map(|task| (*id, task.due_date)))
            .collect();
        if !previous.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Due(previous)));
        }
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for (id, due) in planned {
                service::set_due(&pool, id, due).await?;
            }
            Ok(())
        });
    }

    /// 批量复制：单次异步批处理（不逐条 reload），成功后清空多选并退出多选态。
    pub fn batch_duplicate(&mut self) {
        let ids = self.multi_ids_ordered();
        if ids.is_empty() || self.pool.is_none() {
            return;
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        self.spawn_tasks_duplicate(ids);
    }

    /// 批量删除：先弹确认（对齐 Tauri list/table 批量删除确认），确认后走 5s 撤销。
    pub fn batch_delete(&mut self) {
        let count = self.multi.len();
        if count == 0 {
            return;
        }
        self.simple_confirm = Some(SimpleConfirm {
            kind: "batch-delete",
            title: "删除任务",
            message: format!("确定要删除选中的 {count} 条任务吗？删除后 5 秒内可撤销。"),
            confirm_label: "删除",
            aux: false,
            target: None,
        });
    }

    fn confirm_batch_delete(&mut self) {
        let ids = self.multi_ids_ordered();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.push_field_undo(FieldUndo::Batch(BatchUndo::Delete(ids.clone())));
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        let remove_ids = ids.clone();
        self.spawn_task_remove(remove_ids, async move {
            for id in ids {
                service::delete_task(&pool, id).await?;
            }
            Ok(())
        });
    }

    pub fn batch_set_priority(&mut self, priority: i32) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous: Vec<(i64, i32)> = ids
            .iter()
            .filter_map(|id| self.task(*id).map(|task| (*id, task.priority)))
            .collect();
        if !previous.is_empty() {
            self.push_field_undo(FieldUndo::Batch(BatchUndo::Priority(previous)));
        }
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        let patch_ids = ids.clone();
        self.spawn_tasks_patch(patch_ids, async move {
            for id in ids {
                service::set_priority(&pool, id, priority).await?;
            }
            Ok(())
        });
    }

    pub fn batch_set_project(&mut self, project_id: Option<i64>) {
        let ids = self.multi_ids_ordered();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let previous: Vec<(i64, Option<i64>, f64)> = ids
            .iter()
            .filter_map(|id| {
                self.task(*id)
                    .map(|task| (*id, task.project_id, task.position))
            })
            .collect();
        if previous.len() != ids.len() {
            return;
        }
        let plan = self
            .snapshot
            .as_ref()
            .map(|snap| logic::plan_batch_project_positions(&ids, project_id, &snap.tasks))
            .unwrap_or_default();
        if plan.len() != ids.len() {
            return;
        }
        self.push_field_undo(FieldUndo::Batch(BatchUndo::Project(previous)));
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        self.spawn_tasks_patch(ids, async move {
            for (id, position) in plan {
                service::move_to_project(&pool, id, project_id, position).await?;
            }
            Ok(())
        });
    }

    /// 批量优先级菜单（多选头栏）。
    pub fn open_batch_priority_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new();
        for (value, label) in logic::PRIORITY_LABELS.iter().enumerate() {
            menu = menu.item(rune::PopupItem::new(
                format!("batch-priority:{value}"),
                if *label == "无" {
                    "无优先级"
                } else {
                    label
                },
            ));
        }
        tx.popup_menu(
            menu,
            "batch-priority-btn",
            move |s: &mut State, picked, _| {
                if let Some(picked) = picked
                    && let Some(raw) = picked.strip_prefix("batch-priority:")
                    && let Ok(priority) = raw.parse::<i32>()
                {
                    s.batch_set_priority(priority);
                }
            },
        );
    }

    /// 批量移动项目菜单（多选头栏）。
    pub fn open_batch_project_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu =
            rune::PopupMenu::new().item(rune::PopupItem::new("batch-project:none", "未分组"));
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                menu = menu.item(rune::PopupItem::new(
                    format!("batch-project:{}", project.id),
                    project.title.clone(),
                ));
            }
        }
        tx.popup_menu(
            menu,
            "batch-project-btn",
            move |s: &mut State, picked, _| {
                if let Some(picked) = picked
                    && let Some(raw) = picked.strip_prefix("batch-project:")
                {
                    let project_id = raw.parse::<i64>().ok();
                    s.batch_set_project(project_id);
                }
            },
        );
    }

    /// 批量「我的一天」：选中集合全部已在今天 → 移出，否则加入；记录原 my_day_date 供撤销。
    pub fn batch_my_day(&mut self) {
        let ids = self.multi_ids_ordered();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let join = !self.multi_all_my_day();
        let previous: Vec<(i64, Option<i64>)> = ids
            .iter()
            .filter_map(|id| self.task(*id).map(|task| (*id, task.my_day_date)))
            .collect();
        if previous.len() != ids.len() {
            return;
        }
        self.push_field_undo(FieldUndo::Batch(BatchUndo::MyDay(previous)));
        self.multi.clear();
        self.multi_anchor = None;
        self.multi_mode = false;
        self.spawn_tasks_patch(ids.clone(), async move {
            for id in ids {
                service::set_my_day(&pool, id, join).await?;
            }
            Ok(())
        });
    }

    // ── 右键菜单 ────────────────────────────────────────────────────────────

    /// 侧栏筛选器右键：应用 / 管理 / 另存 / 删除（与 GPUI 同文案）。
    pub fn open_filter_menu(&mut self, id: i64, press: rune::PointerPress, tx: &mut rune::Tx) {
        let Some(filter) = self
            .snapshot
            .as_ref()
            .and_then(|s| s.saved_filters.iter().find(|f| f.id == id))
            .cloned()
        else {
            return;
        };
        let menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("apply", "应用筛选器"))
            .item(rune::PopupItem::new("manage", "管理筛选器…"))
            .item(rune::PopupItem::new("save_as", "以该条件另存…"))
            .separator()
            .item(rune::PopupItem::new("delete", "删除筛选器"));
        tx.popup_menu(menu, press, move |s: &mut State, picked, _| match picked {
            Some("apply") => s.apply_saved_filter(id),
            Some("manage") => s.begin_filter_edit(id),
            Some("save_as") => {
                s.open_filter_editor();
                if let Some(conditions) = logic::parse_saved_filter_conditions(&filter.conditions) {
                    s.apply_conditions_to_editor(&conditions);
                }
                s.filter_editor.edit_id = None;
                s.filter_editor.name = TextEdit::new("");
            }
            Some("delete") => s.delete_filter(id),
            _ => {}
        });
    }

    pub fn open_task_menu(&mut self, id: i64, press: rune::PointerPress, tx: &mut rune::Tx) {
        let Some(menu) = self.task_menu(id) else {
            return;
        };
        tx.popup_menu(menu, press, move |s: &mut State, picked, tx| {
            s.task_menu_pick(id, picked, tx);
        });
    }

    /// 左键「更多」按钮：菜单锚定到对应按键（`more-{id}`），与右键同源条目。
    pub fn open_task_menu_keyed(&mut self, id: i64, anchor: String, tx: &mut rune::Tx) {
        let Some(menu) = self.task_menu(id) else {
            return;
        };
        tx.popup_menu(menu, anchor, move |s: &mut State, picked, tx| {
            s.task_menu_pick(id, picked, tx);
        });
    }

    fn task_menu(&self, id: i64) -> Option<rune::PopupMenu> {
        let task = self.task(id)?;
        let done = task.done != 0;
        let favorite = task.is_favorite != 0;
        let my_day = task.my_day_date == Some(logic::local_today_zero());
        let mut priority = rune::PopupMenu::new();
        for (value, label) in logic::PRIORITY_LABELS.iter().enumerate() {
            priority = priority.item(rune::PopupItem::new(
                format!("priority:{value}"),
                if *label == "无" {
                    "无优先级"
                } else {
                    label
                },
            ));
        }
        let mut due = rune::PopupMenu::new();
        for (key, label, timestamp) in logic::quick_due_time_options(logic::now_ms()) {
            let _ = key;
            due = due.item(rune::PopupItem::new(format!("due:at:{timestamp}"), label));
        }
        let due = due
            .separator()
            .item(rune::PopupItem::new("due:pick", "选择日期和时间…"))
            .item(rune::PopupItem::new("due:clear", "清除日期"));
        let mut labels = rune::PopupMenu::new();
        if let Some(snapshot) = &self.snapshot {
            let attached: Vec<i64> = snapshot
                .task_label_index
                .get(&id)
                .cloned()
                .unwrap_or_default();
            if snapshot.labels.is_empty() {
                labels = labels.item(rune::PopupItem::new("label:none", "暂无标签").enabled(false));
            }
            for label in &snapshot.labels {
                labels = labels.item(
                    rune::PopupItem::new(format!("label:{}", label.id), label.title.clone())
                        .checked(attached.contains(&label.id)),
                );
            }
        }
        let mut projects =
            rune::PopupMenu::new().item(rune::PopupItem::new("project:none", "未分组"));
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                projects = projects.item(rune::PopupItem::new(
                    format!("project:{}", project.id),
                    project.title.clone(),
                ));
            }
        }
        let menu = rune::PopupMenu::new()
            .item(rune::PopupItem::new("open", "打开详情"))
            .separator()
            .item(rune::PopupItem::new(
                "toggle",
                if done { "取消完成" } else { "完成" },
            ))
            .item(rune::PopupItem::new(
                "fav",
                if favorite { "取消收藏" } else { "收藏" },
            ))
            .item(rune::PopupItem::new(
                "myday",
                if my_day {
                    "移出我的一天"
                } else {
                    "加入我的一天"
                },
            ))
            .separator()
            .submenu("优先级", priority)
            .submenu("截止日期", due)
            .submenu("移动到项目", projects)
            .submenu("标签", labels)
            .separator()
            .item(rune::PopupItem::new("reminder", "设置提醒"))
            .item(rune::PopupItem::new("comment", "添加评论"))
            .separator()
            .item(rune::PopupItem::new("multi", "多选"))
            .item(rune::PopupItem::new("copy-title", "复制标题"))
            .item(rune::PopupItem::new("duplicate", "复制任务"))
            .item(rune::PopupItem::new("delete", "删除任务"));
        Some(menu)
    }

    pub fn task_menu_pick(&mut self, id: i64, picked: Option<&str>, tx: &mut rune::Tx) {
        let Some(picked) = picked else {
            return;
        };
        if picked == "open" {
            self.open_detail(id);
        } else if picked == "multi" {
            self.multi_mode = true;
            self.multi.insert(id);
        } else if picked == "reminder" {
            self.open_quick_reminder(id);
        } else if picked == "comment" {
            self.open_quick_comment(id);
        } else if let Some(label) = picked.strip_prefix("label:") {
            if let (Ok(label_id), Some(pool)) = (label.parse::<i64>(), self.pool.clone()) {
                let linked = self
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.task_label_index.get(&id))
                    .is_some_and(|labels| labels.contains(&label_id));
                self.spawn_task_patch(id, async move {
                    service::toggle_task_label(&pool, id, label_id, linked).await
                });
            }
        } else if picked == "due:pick" {
            let initial = self.task(id).and_then(|task| task.due_date);
            self.open_date_picker(DateTarget::DetailDue, initial);
        } else if picked == "toggle" {
            self.toggle_complete(id);
        } else if picked == "fav" {
            self.toggle_favorite(id);
        } else if picked == "myday" {
            self.toggle_my_day(id);
        } else if picked == "copy-title" {
            if let Some(task) = self.task(id) {
                tx.copy(task.title.to_string());
                self.push_toast("已复制标题", None, ToastKind::Success);
            }
        } else if picked == "duplicate" {
            self.duplicate_task(id);
        } else if picked == "delete" {
            self.delete_task(id);
        } else if let Some(value) = picked.strip_prefix("priority:") {
            if let Ok(priority) = value.parse::<i32>() {
                self.set_priority(id, priority.clamp(0, 5));
            }
        } else if let Some(value) = picked.strip_prefix("due:at:") {
            if let Ok(timestamp) = value.parse::<i64>() {
                self.set_due(id, Some(timestamp));
            }
        } else if picked == "due:clear" {
            self.set_due(id, None);
        } else if picked == "project:none" {
            self.set_project_for_task(id, None);
        } else if let Some(value) = picked.strip_prefix("project:")
            && let Ok(project) = value.parse::<i64>()
        {
            self.set_project_for_task(id, Some(project));
        }
    }

    pub fn drag_task_by(&mut self, id: i64, dy: f32) {
        self.drag_task = Some(id);
        self.drag_steps = (dy / theme::list_row_height()).round() as i32;
    }

    /// 把任务按可见顺序移动 `steps` 行并落库（位置 = 目标邻居中点）。
    pub fn commit_task_drag(&mut self, id: i64, steps: i32) {
        self.drag_task = None;
        self.drag_steps = 0;
        if steps == 0 {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let ordered: Vec<i64> = self
            .rows
            .iter()
            .filter_map(|row| match row {
                logic::ListRow::Task(idx) => self.task_refs.get(*idx).map(|t| t.id),
                _ => None,
            })
            .collect();
        let Some(current) = ordered.iter().position(|task| *task == id) else {
            return;
        };
        let target =
            (current as i32 + steps).clamp(0, ordered.len().saturating_sub(1) as i32) as usize;
        if target == current {
            return;
        }
        let position_of = |task_id: i64| {
            self.task_refs
                .iter()
                .find(|task| task.id == task_id)
                .map(|task| task.position)
                .unwrap_or(0.0)
        };
        let mut rest = ordered;
        rest.remove(current);
        let new_position = if rest.is_empty() {
            1.0
        } else if target == 0 {
            position_of(rest[0]) - 0.5
        } else if target >= rest.len() {
            position_of(*rest.last().unwrap()) + 0.5
        } else {
            (position_of(rest[target - 1]) + position_of(rest[target])) / 2.0
        };
        if let Some(task) = self
            .snapshot
            .as_mut()
            .and_then(|snap| snap.tasks.iter_mut().find(|task| task.id == id))
        {
            task.position = new_position;
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move {
            service::update_task_position(&pool, id, new_position).await
        });
    }

    /// 看板列「在列表中查看」出口（Tauri `onOpenColumnInList` 同口径：
    /// 优先级/状态列带上对应筛选，其余分组仅切列表）。
    pub fn open_board_column_in_list(&mut self, column_key: &str) {
        match self.board_group {
            BoardGroup::Priority => {
                if let Some(raw) = column_key.strip_prefix("priority:")
                    && let Ok(priority) = raw.parse::<i32>()
                {
                    self.priority_filter = Some(priority);
                }
            }
            BoardGroup::Status => {
                let bits = match column_key {
                    "status:pending" => 1,
                    "status:doing" => 2,
                    "status:done" => 4,
                    _ => 0,
                };
                if bits != 0 {
                    self.status_filter = bits;
                }
            }
            _ => {}
        }
        self.view_mode = ViewMode::List;
        self.rebuild_rows();
    }

    /// 看板同列拖拽排序（manual 档）：`ids` 为落点时列内卡序（含被拖卡），
    /// `target` 为移除被拖卡后的插入位；位置取邻卡中值（与列表拖拽同口径）。
    pub fn commit_board_reorder(&mut self, id: i64, ids: &[i64], target: usize) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let position_of = |task_id: i64| {
            self.task_refs
                .iter()
                .find(|task| task.id == task_id)
                .map(|task| task.position)
                .unwrap_or(0.0)
        };
        let mut rest: Vec<i64> = ids.iter().copied().filter(|task| *task != id).collect();
        if rest.is_empty() {
            return;
        }
        let target = target.min(rest.len());
        let new_position = if target == 0 {
            position_of(rest[0]) - 0.5
        } else if target >= rest.len() {
            position_of(*rest.last().unwrap()) + 0.5
        } else {
            (position_of(rest[target - 1]) + position_of(rest[target])) / 2.0
        };
        // 只在 manual 排序下改变可见顺序（其它排序由派生规则决定）。
        rest.clear();
        if let Some(task) = self
            .snapshot
            .as_mut()
            .and_then(|snap| snap.tasks.iter_mut().find(|task| task.id == id))
        {
            task.position = new_position;
        }
        self.rebuild_rows();
        self.spawn_task_patch(id, async move {
            service::update_task_position(&pool, id, new_position).await
        });
    }

    /// 标题栏折叠钮：手动覆盖窄窗自动折叠（R47，Tauri sidebar-collapsed 同口径）。
    pub fn toggle_sidebar_collapsed(&mut self) {
        let next = !self.sidebar_collapsed;
        self.sidebar_manual_collapsed = Some(next);
        self.sidebar_collapsed = next;
    }

    /// 未分组参与的项目拖拽：按可见序列重排（含未分组占位），未分组前驱落偏好，
    /// 项目按可见序列重新编号（Tauri `handleDragEnd` 同口径；不参与改父）。
    pub fn commit_sidebar_reorder(&mut self, seq: &[i64], active: i64, over: i64) {
        self.drag_project = None;
        self.drag_project_steps = 0;
        let Some((reordered, after)) = logic::plan_sidebar_reorder(seq, active, over) else {
            return;
        };
        self.ungrouped_after = after;
        save_prefs(self);
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let order: Vec<i64> = reordered
            .into_iter()
            .filter(|id| *id != logic::SIDEBAR_UNGROUPED_ID)
            .collect();
        self.spawn_write_projects(async move {
            for (index, project_id) in order.iter().enumerate() {
                service::update_project_layout(&pool, *project_id, Some((index + 1) as f64), None)
                    .await?;
            }
            Ok(())
        });
    }

    /// 侧栏项目拖拽：记录被拖 id 与纵向行数（行高 30 + gap 2）。
    pub fn drag_project_by(&mut self, id: i64, dy: f32) {
        self.drag_project = Some(id);
        self.drag_project_steps =
            (dy / (crate::ui::tokens::PROJECT_ROW_HEIGHT + 2.0)).round() as i32;
    }

    /// 项目拖拽落位：`plan_project_drop` 求全量 DFS 序与新父，再逐项写 sort_order。
    /// 横向位移 ≥ 48px = 嵌套、≤ -48px = 提升；失败也 reload 收敛真值。
    pub fn commit_project_drag(&mut self, id: i64, over_id: i64, delta_x: f32) {
        self.drag_project = None;
        self.drag_project_steps = 0;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(projects) = self.snapshot.as_ref().map(|snap| snap.projects.clone()) else {
            return;
        };
        let Some(plan) = logic::plan_project_drop(&projects, id, over_id, delta_x) else {
            return;
        };
        let nested = plan.kind != logic::ProjectDropKind::Reorder;
        let parent_uuid = plan.parent_uuid.clone();
        let order = plan.order.clone();
        self.spawn_write_projects(async move {
            for (index, project_id) in order.iter().enumerate() {
                let parent = if nested && *project_id == id {
                    Some(parent_uuid.clone())
                } else {
                    None
                };
                service::update_project_layout(
                    &pool,
                    *project_id,
                    Some((index + 1) as f64),
                    parent,
                )
                .await?;
            }
            Ok(())
        });
    }

    /// 看板跨列拖拽：把任务移入目标分组（按当前分组维度写回业务字段）。
    pub fn move_board_task(&mut self, id: i64, group: BoardGroup, target: &str) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        match group {
            BoardGroup::Project => {
                let value = target.strip_prefix("project:").unwrap_or("none");
                let project = (value != "none")
                    .then(|| value.parse::<i64>().ok())
                    .flatten();
                self.spawn_task_patch(
                    id,
                    async move { service::set_project(&pool, id, project).await },
                );
            }
            BoardGroup::Priority => {
                let value = target
                    .strip_prefix("priority:")
                    .and_then(|value| value.parse::<i32>().ok())
                    .unwrap_or(0)
                    .clamp(0, 5);
                self.spawn_task_patch(
                    id,
                    async move { service::set_priority(&pool, id, value).await },
                );
            }
            BoardGroup::Status => {
                let status = target.strip_prefix("status:").unwrap_or("pending");
                if status == "done" {
                    let repeat = self.task(id).is_some_and(|task| task.repeat_mode != 0);
                    if repeat {
                        self.spawn_task_complete(id, false, async move {
                            service::complete_with_next(&pool, id)
                                .await
                                .map(|(_, next)| next)
                        });
                    } else {
                        self.spawn_task_patch(
                            id,
                            async move { service::complete(&pool, id).await },
                        );
                    }
                } else {
                    let status = status.to_string();
                    self.spawn_task_patch(id, async move {
                        if status == "pending" {
                            service::uncomplete(&pool, id).await?;
                        }
                        service::set_status(&pool, id, status).await
                    });
                }
            }
            BoardGroup::Due => {
                let today = logic::local_today_zero();
                let due = match target.strip_prefix("due:").unwrap_or("none") {
                    "overdue" => Some(logic::day_start(today) - 86_400_000 + 18 * 3_600_000),
                    "today" => Some(today + 18 * 3_600_000),
                    "week" => Some(today + 3 * 86_400_000 + 18 * 3_600_000),
                    "later" => Some(today + 14 * 86_400_000 + 18 * 3_600_000),
                    _ => None,
                };
                self.spawn_task_patch(id, async move { service::set_due(&pool, id, due).await });
            }
            BoardGroup::Label => {
                let target = target.strip_prefix("label:").unwrap_or("none");
                let target = (target != "none")
                    .then(|| target.parse::<i64>().ok())
                    .flatten();
                let current = self
                    .snapshot
                    .as_ref()
                    .and_then(|snap| snap.task_primary_label(id));
                if current == target {
                    return;
                }
                self.spawn_task_patch(id, async move {
                    if let Some(old) = current {
                        service::toggle_task_label(&pool, id, old, true).await?;
                    }
                    if let Some(new) = target {
                        service::toggle_task_label(&pool, id, new, false).await?;
                    }
                    Ok(())
                });
            }
        }
    }

    /// 表格列显隐（项目/标签/开始/截止/时长至少保留一列；GPUI `Column::ALL` 同序）。
    pub fn toggle_table_column(&mut self, column: usize) {
        if column >= self.table_hidden.len() {
            return;
        }
        let visible = self.table_hidden.iter().filter(|hidden| !**hidden).count();
        if !self.table_hidden[column] && visible <= 1 {
            return;
        }
        self.table_hidden[column] = !self.table_hidden[column];
    }

    /// 表格排序菜单（GPUI `table-sort-select` 同口径）：六档排序 + 方向切换。
    pub fn open_table_sort_menu(&mut self, tx: &mut rune::Tx) {
        let mut menu = rune::PopupMenu::new();
        for key in TableSort::ALL {
            menu = menu.item(
                rune::PopupItem::new(format!("table-sort:{}", key.label()), key.label())
                    .checked(self.table_sort == key),
            );
        }
        menu = menu
            .separator()
            .item(rune::PopupItem::new("table-sort:dir-asc", "升序").checked(!self.table_sort_desc))
            .item(
                rune::PopupItem::new("table-sort:dir-desc", "降序").checked(self.table_sort_desc),
            );
        tx.popup_menu(menu, "table-sort-select", |s: &mut State, picked, _| {
            let Some(id) = picked else { return };
            let value = id.strip_prefix("table-sort:").unwrap_or(id);
            match value {
                "dir-asc" => s.table_sort_desc = false,
                "dir-desc" => s.table_sort_desc = true,
                label => {
                    if let Some(key) = TableSort::ALL.into_iter().find(|key| key.label() == label) {
                        if s.table_sort == key {
                            s.table_sort_desc = !s.table_sort_desc;
                        } else {
                            s.table_sort = key;
                            s.table_sort_desc = key == TableSort::Priority;
                        }
                    }
                }
            }
            s.rebuild_rows();
            save_prefs(s);
        });
    }

    /// 表格列显隐菜单（GPUI `table-columns` 同口径）：五列勾选。
    pub fn open_table_columns_menu(&mut self, tx: &mut rune::Tx) {
        const LABELS: [&str; 5] = ["项目", "标签", "开始", "截止", "时长"];
        let mut menu = rune::PopupMenu::new();
        for (index, label) in LABELS.iter().enumerate() {
            menu = menu.item(
                rune::PopupItem::new(format!("table-col:{index}"), *label)
                    .checked(!self.table_hidden[index]),
            );
        }
        tx.popup_menu(menu, "table-columns", |s: &mut State, picked, _| {
            if let Some(index) = picked
                .and_then(|id| id.strip_prefix("table-col:"))
                .and_then(|value| value.parse::<usize>().ok())
            {
                s.toggle_table_column(index);
                save_prefs(s);
            }
        });
    }

    pub fn begin_table_resize(&mut self, column: u8) {
        let width = self
            .table_widths
            .get(column as usize)
            .copied()
            .unwrap_or(96.0);
        self.table_resizing = Some((column, width));
    }

    pub fn apply_table_resize(&mut self, column: u8, dx: f32) {
        if let Some((active, origin)) = self.table_resizing
            && active == column
            && let Some(width) = self.table_widths.get_mut(column as usize)
        {
            let min = TABLE_COL_MIN_WIDTHS
                .get(column as usize)
                .copied()
                .unwrap_or(60.0);
            *width = (origin + dx).clamp(min, TABLE_COL_MAX_WIDTH);
        }
    }

    /// 布局指纹：3s tick 只在形态变化时写 rune_settings.json。
    fn layout_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.view_mode.key().hash(&mut hasher);
        self.quick.key().hash(&mut hasher);
        self.board_group.label().hash(&mut hasher);
        self.table_sort.label().hash(&mut hasher);
        self.table_sort_desc.hash(&mut hasher);
        self.table_widths
            .iter()
            .for_each(|width| width.to_bits().hash(&mut hasher));
        self.table_hidden.hash(&mut hasher);
        self.calendar_mode.label().hash(&mut hasher);
        self.calendar_span.hash(&mut hasher);
        self.autostart.hash(&mut hasher);
        self.detail_width.to_bits().hash(&mut hasher);
        hasher.finish()
    }

    /// 开机自启（Rune login item）：注册时带 `--hidden`，登录后直接收进托盘。
    pub fn set_autostart(&mut self, enabled: bool) {
        let options = rune::LoginItemOptions::new()
            .app_id("cn.wait.orbit")
            .display_name("循迹")
            .arg("--hidden");
        let result = if enabled {
            rune::login_item::enable_with(&options)
        } else {
            rune::login_item::disable_with(&options)
        };
        match result {
            Ok(status) => {
                let applied = matches!(
                    status,
                    rune::LoginItemStatus::Enabled | rune::LoginItemStatus::RequiresApproval
                );
                self.autostart = applied;
                self.settings_message = Some((
                    true,
                    format!(
                        "开机自启：{}",
                        if applied {
                            if matches!(status, rune::LoginItemStatus::RequiresApproval) {
                                "已注册，等待系统批准"
                            } else {
                                "已启用（登录后最小化到托盘）"
                            }
                        } else {
                            "已关闭"
                        }
                    ),
                ));
            }
            Err(error) => {
                self.autostart = false;
                self.set_settings_error(Some("开机自启"), format!("开机自启设置失败：{error}"));
            }
        }
    }

    pub fn set_calendar_span(&mut self, span: i64) {
        self.calendar_span = span.clamp(1, 14);
    }

    pub fn set_calendar_prefs(&mut self) {
        crate::settings::save(
            &self.data_dir,
            &crate::settings::Prefs {
                calendar_week_start: Some(self.calendar_week_start),
                calendar_show_weeks: Some(self.calendar_show_weeks),
                calendar_lunar: Some(self.calendar_lunar),
                calendar_date_field: Some(self.calendar_date_field),
                ..crate::settings::load(&self.data_dir)
            },
        );
        self.settings_message = Some((true, "日历偏好已保存".to_string()));
    }

    /// 日历「按截止 / 按开始」切换（0/1）并落盘。
    pub fn set_calendar_date_field(&mut self, field: u8) {
        self.calendar_date_field = field.min(1);
        self.set_calendar_prefs();
    }

    /// 持续提醒默认间隔（1–60 分钟；只作新建初值，本机设置不随云同步）。
    pub fn set_constant_interval_default(&mut self, minutes: i64) {
        self.constant_interval_default_min = minutes.clamp(1, 60);
        crate::settings::save(
            &self.data_dir,
            &crate::settings::Prefs {
                constant_interval_default_min: Some(self.constant_interval_default_min),
                ..crate::settings::load(&self.data_dir)
            },
        );
        self.settings_message = Some((
            true,
            format!(
                "持续提醒默认间隔已设为 {} 分钟",
                self.constant_interval_default_min
            ),
        ));
    }

    /// 字号档（0–4）：更新全局缩放并让虚拟行缓存/Kit 字体失效（行内文本样式重建）。
    pub fn set_font_scale_level(&mut self, level: usize) {
        self.font_scale_level = level.min(4) as u8;
        crate::theme::set_font_scale(
            crate::theme::FONT_SIZE_SCALES[self.font_scale_level as usize],
        );
        self.rebuild_kits();
        self.rows_gen = self.rows_gen.wrapping_add(1);
        save_prefs(self);
    }

    /// 字重档（0–4）：更新全局裸文字字重并让虚拟行缓存/Kit 字体失效。
    pub fn set_font_weight_level(&mut self, level: usize) {
        self.font_weight_level = level.min(4) as u8;
        crate::theme::set_font_weight_level(u32::from(self.font_weight_level));
        self.rebuild_kits();
        self.rows_gen = self.rows_gen.wrapping_add(1);
        save_prefs(self);
    }

    /// 应用外观页字体族输入（空串恢复系统默认）；落盘并镜像共享键。
    pub fn apply_font_family_input(&mut self) {
        let family = self.font_family_input.text.trim().to_string();
        self.apply_font_family_value(family);
    }

    /// 字体族下拉选择（GPUI `settings-font-family-select` 同入口）：系统默认 + 常见系统字体；
    /// 现有自定义值不在候选内时补一项，选中即应用并落盘。
    pub fn open_font_family_menu(&mut self, tx: &mut rune::Tx) {
        const COMMON: [&str; 10] = [
            "Inter",
            "SF Pro Text",
            "Segoe UI",
            "Microsoft YaHei UI",
            "PingFang SC",
            "HarmonyOS Sans SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "霞鹜文楷",
            "JetBrains Mono",
        ];
        let mut choices: Vec<String> = vec![String::new()];
        choices.extend(COMMON.iter().map(|name| (*name).to_string()));
        if !self.font_family.is_empty()
            && !choices
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&self.font_family))
        {
            choices.push(self.font_family.clone());
        }
        let mut menu = rune::PopupMenu::new();
        for (index, name) in choices.iter().enumerate() {
            let label = if name.is_empty() {
                "系统默认"
            } else {
                name.as_str()
            };
            let checked = if name.is_empty() {
                self.font_family.is_empty()
            } else {
                self.font_family.eq_ignore_ascii_case(name)
            };
            menu = menu.item(
                rune::PopupItem::new(format!("font-family:{index}"), label.to_string())
                    .checked(checked),
            );
        }
        tx.popup_menu(
            menu,
            "font-family-select",
            move |s: &mut State, picked, _| {
                let Some(family) = picked
                    .and_then(|id| id.strip_prefix("font-family:"))
                    .and_then(|value| value.parse::<usize>().ok())
                    .and_then(|index| choices.get(index).cloned())
                else {
                    return;
                };
                s.set_font_family_value(family);
            },
        );
    }

    /// 设置字体族（空串 = 系统默认）：全局生效、落盘并镜像共享键。
    pub fn set_font_family_value(&mut self, family: String) {
        self.font_family_input = TextEdit::new(family.clone());
        self.apply_font_family_value(family);
    }

    /// 清除自定义字体族并恢复默认 sans 槽。
    pub fn clear_font_family(&mut self) {
        self.font_family_input = TextEdit::new("");
        self.apply_font_family_value(String::new());
    }

    fn apply_font_family_value(&mut self, family: String) {
        self.font_family = family.trim().to_string();
        crate::theme::set_font_family(&self.font_family);
        self.rebuild_kits();
        self.rows_gen = self.rows_gen.wrapping_add(1);
        save_prefs(self);
        let message = if self.font_family.is_empty() {
            "已恢复系统默认字体族".to_string()
        } else {
            format!("字体族已设为 {}", self.font_family)
        };
        self.settings_message = Some((true, message));
    }

    /// 选中日历某天（右栏据此列任务；本地日首毫秒）。
    pub fn select_calendar_day(&mut self, day_ms: i64) {
        self.calendar_selected_day = Some(logic::day_start(day_ms));
    }

    pub fn close_calendar_day_popup(&mut self) {
        self.calendar_day_popup = None;
    }

    /// 年视图日期点击：切到该日期所在月并选中该日（Tauri year-overview 同口径）。
    pub fn jump_calendar_day(&mut self, day_ms: i64) {
        let day = logic::day_start(day_ms);
        let today = logic::local_today_zero();
        if let (Some(current), Some(target)) = (
            Local.timestamp_millis_opt(today).single(),
            Local.timestamp_millis_opt(day).single(),
        ) {
            self.calendar_month = (target.year() - current.year()) * 12 + target.month() as i32
                - current.month() as i32;
        }
        self.calendar_selected_day = Some(day);
        self.calendar_mode = CalendarMode::Month;
        self.calendar_day_popup = None;
    }

    /// 日历头部滚轮翻页（Tauri `wheel-nav.ts` 语义）：累计位移达 24 才翻一档，
    /// 180ms 冷却防止触控板惯性连跳；时间轴仍交内层纵向滚动。
    /// 日历前后翻页（月/周/年/议程）：更新偏移并记录方向感知揭示（180ms 弹簧）。
    pub fn calendar_nav(&mut self, dir: i32) {
        let dir = dir.signum();
        if dir == 0 {
            return;
        }
        match self.calendar_mode {
            CalendarMode::Month | CalendarMode::Agenda => self.calendar_month += dir,
            CalendarMode::Week | CalendarMode::Timeline => self.calendar_week_offset += dir,
            CalendarMode::Year => self.calendar_year += dir,
        }
        self.calendar_reveal_dir = dir as f32;
        self.calendar_reveal_at = self.anim_t;
    }

    pub fn calendar_wheel_step(&mut self, dy: f32) -> bool {
        if matches!(self.calendar_mode, CalendarMode::Timeline) {
            return false;
        }
        if self.anim_t - self.calendar_wheel_at < 0.18 {
            return true;
        }
        self.calendar_wheel_accum += dy;
        if self.calendar_wheel_accum.abs() < 24.0 {
            return true;
        }
        let dir = if self.calendar_wheel_accum > 0.0 {
            1
        } else {
            -1
        };
        self.calendar_wheel_accum = 0.0;
        self.calendar_wheel_at = self.anim_t;
        self.calendar_nav(dir);
        true
    }

    /// 右栏「新建任务」：打开新建抽屉并把日期预填到选中日 18:00。
    pub fn open_create_on_day(&mut self, day_ms: i64) {
        self.create_title = TextEdit::new("");
        self.create_desc = TextEdit::new("");
        self.create_due = TextEdit::new(logic::format_local_datetime(
            logic::day_start(day_ms) + 18 * 3_600_000,
        ));
        self.create_priority = 0;
        self.create_project = self.project_filter.flatten();
        self.create_labels.clear();
        self.create_label_input = TextEdit::new("");
        self.create_repeat = logic::RepeatDraft::default();
        self.create_repeat_open = false;
        self.create_subtasks = TextEdit::new("");
        self.create_open = true;
    }

    // ── 启动与消息 ──────────────────────────────────────────────────────────

    /// 订阅 core 的 db-change 广播，250ms 合并后重取快照（与 GPUI 事件泵同口径）。
    ///
    /// 本壳写路径通常已显式 reload；`Msg::DbChanged` 带事件到达时刻，若已有一次
    /// 快照重拉在该时刻之后开始，则跳过（避免一次写两次全量构建）。
    fn start_event_pump(&mut self) {
        if self.event_pump_started {
            return;
        }
        let (Some(rt), Some(tx), Some(waker)) =
            (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.event_pump_started = true;
        rt.spawn(async move {
            let mut rx = orbit_core::eventbus::EVENT_BUS.subscribe();
            loop {
                match rx.recv().await {
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        log::warn!("db-change 滞后 {skipped} 条，按全量刷新处理");
                        let _ = tx.send(Msg::DbChanged {
                            at: std::time::Instant::now(),
                            relevant: true,
                        });
                        waker();
                        continue;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
                let received_at = std::time::Instant::now();
                let mut tables: Vec<String> = Vec::new();
                if let Ok(ev) = rx.try_recv() {
                    tables.push(ev.table);
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                while let Ok(ev) = rx.try_recv() {
                    tables.push(ev.table);
                }
                // 提醒续排/通知/活动日志是后台管家的高频写，不改变任务/项目行；
                // 若对它们也拉 50k 全量快照，50k 逾期提醒库会持续 30–100% CPU。
                let relevant = db_change_relevant(&tables);
                let _ = tx.send(Msg::DbChanged {
                    at: received_at,
                    relevant,
                });
                waker();
            }
        });
    }

    /// 自动备份调度（60s tick，与 GPUI `scheduler.rs` 同口径）：
    /// 未解锁同步密钥时只顺延重试、不推进 `next_backup_at`；成功/失败后推进。
    fn tick_auto_backup(&mut self, now_secs: i64) {
        use orbit_core::full_sync_backup::backup_prefs::{self, ScheduleType};
        let Ok(mut prefs) = backup_prefs::load_prefs(&self.data_dir) else {
            return;
        };
        if prefs.schedule_type == ScheduleType::Off {
            return;
        }
        if prefs.next_backup_at == 0 {
            prefs.next_backup_at =
                orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(now_secs, &prefs);
            let _ = backup_prefs::save_prefs(&self.data_dir, &prefs);
            return;
        }
        if now_secs < prefs.next_backup_at || prefs.validate_schedule().is_err() {
            return;
        }
        if !service::sync_crypto_status(&self.data_dir).1 {
            return;
        }
        if AUTO_BACKUP_RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let (Some(pool), Some(rt)) = (self.pool.clone(), self.rt.clone()) else {
            AUTO_BACKUP_RUNNING.store(false, Ordering::SeqCst);
            return;
        };
        let data_dir = self.data_dir.clone();
        rt.spawn(async move {
            match service::backup_export_auto(&pool, &data_dir, &prefs).await {
                Ok((path, size)) => {
                    log::info!("auto backup ok: {path} ({size} bytes)");
                    let _ = orbit_core::api::full_sync_backup_api::update_scheduler_state_after_trigger(
                        &data_dir,
                        now_secs,
                    )
                    .await;
                }
                Err(error) => {
                    log::warn!("auto backup failed: {error}");
                    let mut prefs = prefs;
                    prefs.next_backup_at =
                        orbit_core::full_sync_backup::scheduler::calculate_next_backup_at(
                            now_secs, &prefs,
                        );
                    let _ = backup_prefs::save_prefs(&data_dir, &prefs);
                }
            }
            AUTO_BACKUP_RUNNING.store(false, Ordering::SeqCst);
        });
    }

    /// 后台自动同步 tick：失败按 60s→…→15min 退避，下次成功清零。
    fn tick_auto_sync(&mut self) {
        let now = chrono::Local::now().timestamp_millis();
        if NEXT_SYNC_ATTEMPT_MS.load(Ordering::Relaxed) > now {
            return;
        }
        let (Some(pool), Some(rt)) = (self.pool.clone(), self.rt.clone()) else {
            return;
        };
        if AUTO_SYNC_RUNNING.swap(true, Ordering::SeqCst) {
            return;
        }
        let data_dir = self.data_dir.clone();
        let tx = self.tx.clone();
        let waker = self.waker.clone();
        rt.spawn(async move {
            match service::auto_sync_once(&pool, &data_dir).await {
                Ok(()) => {
                    SYNC_FAILURES.store(0, Ordering::Relaxed);
                    NEXT_SYNC_ATTEMPT_MS.store(0, Ordering::Relaxed);
                }
                Err(error) => {
                    log::warn!("auto sync failed: {error}");
                    if let (Some(tx), Some(waker)) = (tx, waker) {
                        let _ = tx.send(Msg::Toast(
                            format!("自动同步失败：{error}"),
                            crate::state::ToastKind::Error,
                        ));
                        waker();
                    }
                    let failures = SYNC_FAILURES.load(Ordering::Relaxed).saturating_add(1);
                    SYNC_FAILURES.store(failures, Ordering::Relaxed);
                    let shift = (failures.saturating_sub(1) as u32).min(4);
                    let backoff = ((60_000_u64) << shift).min(15 * 60 * 1000) as i64;
                    NEXT_SYNC_ATTEMPT_MS.store(
                        chrono::Local::now().timestamp_millis() + backoff,
                        Ordering::Relaxed,
                    );
                }
            }
            AUTO_SYNC_RUNNING.store(false, Ordering::SeqCst);
        });
    }

    /// 60 秒管家：节假日自动更新 / 回收站 TTL / 日志 TTL / 每日摘要。
    fn tick_housekeeping(&mut self) {
        let (Some(pool), Some(rt)) = (self.pool.clone(), self.rt.clone()) else {
            return;
        };
        rt.spawn(async move {
            use orbit_core::api::{
                activity_log_api, digest_api, holiday_api, notification_log_api, trash_api,
            };
            if let Err(error) = holiday_api::auto_update_holidays(&pool).await {
                log::debug!("holiday auto update failed: {error}");
            }
            if let Err(error) = trash_api::maybe_purge_expired(&pool).await {
                log::warn!("trash TTL purge failed: {error}");
            }
            let _ = notification_log_api::prune_old(&pool, 30).await;
            let _ = activity_log_api::prune_old(&pool, 30).await;
            let now = chrono::Utc::now().timestamp_millis();
            if let Ok(Some(summary)) = digest_api::take_due_digest(&pool, now).await {
                let body = digest_api::summary_body(&summary);
                crate::notify::notify_digest(&body);
                let payload = format!(
                    r#"{{"due_today":{},"overdue":{},"done_today":{}}}"#,
                    summary.due_today, summary.overdue, summary.done_today
                );
                let _ = notification_log_api::log_notification(
                    &pool,
                    "digest",
                    None,
                    "每日摘要",
                    None,
                    &payload,
                )
                .await;
            }
        });
    }

    pub fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::UnlockRequired => self.boot = Boot::Unlock,
            Msg::Ready { pool, snapshot } | Msg::Unlocked { pool, snapshot } => {
                self.pool = Some(pool);
                self.install_snapshot(*snapshot);
                self.boot = Boot::Ready;
                self.busy = false;
                self.error = None;
                self.rebuild_rows();
                self.start_event_pump();
                if !self.startup_sync_started
                    && let (Some(rt), Some(pool)) = (self.rt.clone(), self.pool.clone())
                {
                    self.startup_sync_started = true;
                    service::start_startup_sync(&rt, pool, self.data_dir.clone());
                }
                if !self.idle_maintenance_started
                    && let (Some(rt), Some(pool)) = (self.rt.clone(), self.pool.clone())
                {
                    self.idle_maintenance_started = true;
                    service::start_idle_maintenance(&rt, pool, self.data_dir.clone());
                }
            }
            Msg::Snapshot(snapshot) => {
                self.install_snapshot(*snapshot);
                self.busy = false;
                self.reload_in_flight = false;
                self.rebuild_rows();
                if self.page == Page::Stats && self.stats_data.is_none() && !self.stats_loading {
                    self.load_stats();
                }
                if self.reload_pending {
                    self.reload_pending = false;
                    self.reload();
                }
            }
            Msg::ReloadNeeded => self.reload(),
            Msg::Detail(data) => {
                self.apply_detail_data(*data);
                self.detail_loading = false;
                self.busy = false;
            }
            Msg::DbChanged { at, relevant } => {
                // 自写事件抑制：写路径在同一批次里自带快照重拉（spawn_write 写完
                // 立即 load_snapshot），事件经 250ms 合并后才到；以 1s 窗口把这类
                // 自写事件视为已覆盖，避免「一次写 = 两次 50k 全量 reload」。
                let covered = self.last_reload_started.is_some_and(|started| {
                    started
                        .checked_add(std::time::Duration::from_secs(1))
                        .is_some_and(|window| window >= at)
                });
                if relevant && !covered {
                    if self.sync_running {
                        // 同步拉取期间远端持续写库：3s 窗口合并，结束补一次
                        // （否则 50k 库在数分钟同步里每秒一次全量装载 + 双份快照）。
                        let now = std::time::Instant::now();
                        let throttled = self.sync_reload_at.is_some_and(|at| now < at);
                        self.sync_reload_pending = true;
                        if !throttled {
                            self.sync_reload_at = Some(now + std::time::Duration::from_secs(3));
                            self.reload();
                        }
                    } else {
                        self.reload();
                    }
                } else if !relevant
                    && self.detail_open
                    && let Some(selected) = self.selected
                {
                    // 提醒续排/通知/活动日志不重拉 50k 快照，但详情打开时刷新详情包
                    // （系统通知/站内卡推迟或完成写库后，详情里的提醒/完成态立即收敛）。
                    self.load_detail(selected);
                }
            }
            Msg::Failed(error) => {
                self.boot = Boot::Failed(error.clone());
                self.error = Some(error);
                self.busy = false;
            }
            Msg::Error(error) => {
                self.push_toast(error.clone(), None, ToastKind::Error);
                self.error = Some(error);
                self.busy = false;
                // 失败的重载也要释放单飞闸门，否则后续 reload 永远排队。
                self.reload_in_flight = false;
                // 详情装载失败必须落下加载位：否则 poll 每帧都为 spinner 请求重跑，
                // 静止窗口退化成 60fps 整树重建（2026-12-14 审计定位）。
                self.detail_loading = false;
            }
            Msg::BatchCompleted {
                items,
                completed,
                created,
            } => {
                self.busy = false;
                self.error = None;
                // 回填批量完成撤销项的下一期 id（重复任务完成时推进生成）。
                for (task_id, next) in &items {
                    let Some(next_id) = *next else { continue };
                    for entry in self.field_undo.iter_mut().rev() {
                        if let FieldUndo::Batch(BatchUndo::Complete(list)) = entry
                            && let Some(item) =
                                list.iter_mut().find(|item| item.task_id == *task_id)
                        {
                            item.next_instance = Some(next_id);
                            break;
                        }
                    }
                }
                let patched = self.apply_details_patch_upsert(&completed, &created);
                if let Some(selected) = self.selected
                    && self.detail_open
                    && let Some(data) = completed.iter().find(|data| data.task_id == selected)
                {
                    self.apply_detail_data(data.clone());
                }
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    self.reload();
                }
            }
            Msg::TaskCompleted {
                detail,
                next,
                next_due,
                next_instance,
                toast_next,
            } => {
                self.busy = false;
                self.error = None;
                let detail = *detail;
                // 回填最近一条同任务 Done 撤销项的下一期 id（完成是异步的，
                // push 撤销时还不知道 id）。
                if let Some(next_id) = next_instance {
                    for entry in self.field_undo.iter_mut().rev() {
                        if let FieldUndo::Done {
                            task_id: undo_task,
                            next_instance: slot,
                            ..
                        } = entry
                            && *undo_task == detail.task_id
                        {
                            *slot = Some(next_id);
                            break;
                        }
                    }
                }
                let patched = match next.as_deref() {
                    Some(next_data) => self.apply_details_patch_upsert(
                        std::slice::from_ref(&detail),
                        std::slice::from_ref(next_data),
                    ),
                    None => self.apply_detail_patch(&detail),
                };
                if self.detail_open && self.selected == Some(detail.task_id) {
                    self.apply_detail_data(detail);
                }
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    self.reload();
                }
                if toast_next && let Some(due) = next_due {
                    self.push_toast(
                        format!("已生成下一期：{}", logic::format_local_datetime(due)),
                        None,
                        ToastKind::Success,
                    );
                }
            }
            Msg::CompletionUndone { restored, removed } => {
                self.busy = false;
                self.error = None;
                let patched = self.apply_details_patch_remove(&restored, &removed);
                if let Some(selected) = self.selected
                    && self.detail_open
                    && let Some(data) = restored.iter().find(|data| data.task_id == selected)
                {
                    self.apply_detail_data(data.clone());
                }
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    self.reload();
                }
            }
            Msg::Reloading => self.busy = true,
            Msg::InlineLabelDone(result) => match result {
                Ok((id, labels)) => {
                    if let Some(snapshot) = self.snapshot.as_mut() {
                        snapshot.apply_labels(labels);
                        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
                    }
                    self.create_labels.insert(id);
                    self.push_toast("标签已创建", None, ToastKind::Success);
                }
                Err(error) => self.push_toast(error, None, ToastKind::Error),
            },
            Msg::ExitSyncDone(result) => self.finish_exit_sync(result),
            Msg::Trash(tasks) => {
                self.trash = tasks;
                self.trash_gen = self.trash_gen.wrapping_add(1);
                self.purge_confirm = None;
                self.clear_trash_selected();
                self.busy = false;
            }
            Msg::TrashReloaded(tasks) => {
                self.trash = tasks;
                self.trash_gen = self.trash_gen.wrapping_add(1);
                let trash = &self.trash;
                self.trash_selected
                    .retain(|id| trash.iter().any(|task| task.id == *id));
                if let Some(anchor) = self.trash_anchor
                    && !trash.iter().any(|task| task.id == anchor)
                {
                    self.trash_anchor = None;
                }
            }
            Msg::TrashRefreshed { tasks, message } => {
                self.trash = tasks;
                self.trash_gen = self.trash_gen.wrapping_add(1);
                self.purge_confirm = None;
                self.clear_trash_selected();
                self.busy = false;
                self.push_toast(message, None, ToastKind::Success);
            }
            Msg::DetailPatched(data) => {
                let data = *data;
                let patched = self.apply_detail_patch(&data);
                self.apply_detail_data(data);
                self.detail_loading = false;
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或任务行不在快照里：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::DetailPatchedWithLabels { data, labels } => {
                let data = *data;
                let mut patched = self.apply_detail_patch(&data);
                if let Some(snapshot) = self.snapshot.as_mut() {
                    snapshot.apply_labels(labels);
                } else {
                    patched = false;
                }
                self.apply_detail_data(data);
                self.detail_loading = false;
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    self.reload();
                }
            }
            Msg::TaskPatched(data) => {
                let data = *data;
                let patched = self.apply_detail_patch(&data);
                // 响应到达时该任务详情恰好已打开：顺带刷新详情包（否则只动快照）。
                if self.detail_open && self.selected == Some(data.task_id) {
                    self.apply_detail_data(data);
                }
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    self.reload();
                }
            }
            Msg::TaskCreated(data) => {
                let data = *data;
                let patched = self.apply_detail_upsert(&data);
                self.busy = false;
                self.error = None;
                if self.page == Page::Trash {
                    self.refresh_trash();
                }
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或详情不完整：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::TasksRemoved(ids) => {
                let removed = self.apply_detail_remove(&ids);
                self.busy = false;
                self.error = None;
                if removed {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或任务行已不在快照：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::TasksCreated(details) => {
                let patched = self.apply_details_upsert(&details);
                if self.detail_open
                    && let Some(selected) = self.selected
                    && let Some(data) = details.iter().find(|data| data.task_id == selected)
                {
                    self.apply_detail_data(data.clone());
                }
                self.busy = false;
                self.error = None;
                if self.page == Page::Trash {
                    self.refresh_trash();
                }
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或任一详情不完整：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::TasksPatched(details) => {
                let patched = self.apply_details_patch(&details);
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或任一任务行缺失：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::ProjectsPatched(patch) => {
                let patched = self.apply_project_patch(*patch);
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::TaskCreatedWithMeta {
                detail,
                project_patch,
                labels,
            } => {
                let mut patched = true;
                if let Some(patch) = project_patch {
                    patched &= self.apply_project_patch(*patch);
                }
                if let Some(labels) = labels {
                    if let Some(snapshot) = self.snapshot.as_mut() {
                        snapshot.apply_labels(labels);
                    } else {
                        patched = false;
                    }
                }
                patched &= self.apply_detail_upsert(&detail);
                self.busy = false;
                self.error = None;
                if patched {
                    self.rebuild_rows();
                    if self.reload_pending {
                        self.reload_pending = false;
                        self.reload();
                    }
                } else {
                    // 快照未就绪或实体/详情不完整：回落整量 reload 收敛。
                    self.reload();
                }
            }
            Msg::WriteFinished => {
                self.busy = false;
                self.error = None;
                self.reload_in_flight = false;
                if self.reload_pending {
                    self.reload_pending = false;
                    self.reload();
                }
            }
            Msg::Settings(data) => {
                self.apply_settings_prefill(&data);
                self.settings_data = Some(*data);
                self.settings_dynamic_gen = self.settings_dynamic_gen.wrapping_add(1);
                self.settings_loading = false;
                self.busy = false;
                if self.settings_section == 1 {
                    self.refresh_cloud_backups();
                }
            }
            Msg::SettingsAndSnapshot {
                data,
                snapshot,
                message,
            } => {
                self.apply_settings_prefill(&data);
                self.settings_data = Some(*data);
                self.settings_dynamic_gen = self.settings_dynamic_gen.wrapping_add(1);
                self.install_snapshot(*snapshot);
                self.settings_loading = false;
                self.settings_message = Some((true, message));
                self.busy = false;
                self.restore_confirming = false;
                self.error = None;
                self.rebuild_rows();
                if self.settings_section == 1 {
                    self.refresh_cloud_backups();
                }
            }
            Msg::HolidayProgress(progress) => {
                use orbit_core::api::holiday_api::HolidayProgress;
                match *progress {
                    HolidayProgress::Starting { total } => {
                        self.holiday_range_progress = Some((0, total));
                        self.holiday_range_busy = true;
                    }
                    HolidayProgress::Year { done, total, .. } => {
                        self.holiday_range_progress = Some((done, total));
                    }
                    HolidayProgress::Done { .. } | HolidayProgress::Error { .. } => {
                        self.holiday_range_busy = false;
                    }
                }
            }
            Msg::Operation { ok, message } => {
                self.cloud_orphans_busy = false;
                self.settings_message = Some((ok, message));
                self.busy = false;
                self.restore_confirming = false;
                self.refresh_sync_crypto_cache();
                // 设置装载失败同样要落加载位（load_settings 的 Err 走本消息），
                // 否则设置页 spinner 会让 poll 永久续帧。
                self.settings_loading = false;
            }
            Msg::BackupPrefsSaved { ok, message, prefs } => {
                if ok {
                    if let Some(data) = &mut self.settings_data {
                        data.backup_prefs = *prefs;
                    }
                    self.settings_message = Some((true, message));
                } else {
                    self.settings_message = Some((false, message));
                }
            }
            Msg::Toast(message, kind) => {
                self.push_toast(message, None, kind);
            }
            Msg::SyncFinished { message, kind } => {
                self.sync_running = false;
                if message.starts_with("同步完成") {
                    SYNC_FAILURES.store(0, Ordering::Relaxed);
                    NEXT_SYNC_ATTEMPT_MS.store(0, Ordering::Relaxed);
                }
                self.push_toast(message.clone(), None, kind);
                // 对齐 Tauri sync-finished：完成提示落地后立刻刷新设置/账本/云备份，
                // 避免「上次同步」、历史与账本停在旧读数（服务层已完成拉取）。
                self.load_settings();
                self.load_sync_ledger();
                self.refresh_cloud_backups();
            }
            Msg::PushOnlyDone(result) => {
                // 后台仅推送：成功不打扰；失败提示并记日志（密钥不匹配已在 spawn 里转 SyncOutcome）。
                if let Err(error) = result
                    && !error.contains("[cancelled]")
                {
                    log::warn!("[sync-on-change] push 失败: {error}");
                    self.push_toast(
                        format!("同步失败：{error}"),
                        None,
                        crate::state::ToastKind::Error,
                    );
                }
                self.sync_running = false;
            }
            Msg::UpdateChecked(result) => {
                self.update_checking = false;
                match *result {
                    Ok(Some(update)) => {
                        let version = update.version.clone();
                        self.update_available = Some(update);
                        self.settings_message =
                            Some((true, format!("发现新版本 v{version}，可下载并安装")));
                    }
                    Ok(None) => {
                        self.update_available = None;
                        self.settings_message = Some((
                            true,
                            format!("已是最新版本（v{}）", crate::updater::CURRENT_VERSION),
                        ));
                    }
                    Err(error) => {
                        self.update_available = None;
                        self.settings_message = Some((false, format!("检查更新失败：{error}")));
                    }
                }
            }
            Msg::UpdateDownloaded(result) => {
                self.update_downloading = false;
                match *result {
                    Ok((bytes, version)) => {
                        self.settings_message =
                            Some((true, format!("下载完成（v{version}），正在启动安装程序…")));
                        // 先让 UI 画出提示帧，再写临时包 + 启动 `/UPDATE` 并退出。
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(800));
                            match crate::updater::install_and_exit(&bytes, &version) {
                                Ok(()) => std::process::exit(0),
                                Err(error) => log::error!("install update failed: {error}"),
                            }
                        });
                    }
                    Err(error) => {
                        self.settings_message = Some((false, format!("更新失败：{error}")));
                    }
                }
            }
            Msg::AttachmentImage { hash, image } => {
                if !self.attachment_thumbs.contains_key(&hash) {
                    self.attachment_thumbs_order.push_back(hash.clone());
                }
                self.attachment_thumbs.insert(hash, image);
                while self.attachment_thumbs.len() > 48 {
                    let Some(oldest) = self.attachment_thumbs_order.pop_front() else {
                        break;
                    };
                    self.attachment_thumbs.remove(&oldest);
                }
            }
            Msg::AttachmentImageFailed(hash) => {
                if !self.attachment_failed.contains(&hash) {
                    self.attachment_failed_order.push_back(hash.clone());
                }
                self.attachment_failed.insert(hash);
                while self.attachment_failed.len() > 128 {
                    let Some(oldest) = self.attachment_failed_order.pop_front() else {
                        break;
                    };
                    self.attachment_failed.remove(&oldest);
                }
            }
            Msg::CloudOrphans(result) => {
                self.cloud_orphans_busy = false;
                match *result {
                    Ok(scan) => {
                        let notice = self.cloud_orphans_rescan_notice.take().unwrap_or_else(|| {
                            (
                                true,
                                format!(
                                    "扫描完成：{} 个云端孤儿附件（仅 {} 天前的对象）",
                                    scan.items.len(),
                                    scan.min_age_secs / 86_400
                                ),
                            )
                        });
                        self.settings_message = Some(notice);
                        self.cloud_orphans = Some(scan);
                        self.cloud_orphans_checked.clear();
                    }
                    Err(error) => {
                        self.cloud_orphans = None;
                        self.cloud_orphans_checked.clear();
                        self.cloud_orphans_rescan_notice = None;
                        self.settings_message = Some((false, error));
                    }
                }
            }
            Msg::CloudOrphansDeleted(payload) => {
                self.cloud_orphans_busy = false;
                let (requested, result) = *payload;
                let count = requested.len();
                match result {
                    Ok(deleted) => {
                        let ok = deleted.errors.is_empty() && !deleted.stale_manifest;
                        let message = if deleted.stale_manifest {
                            "云端清单已变化，请重新扫描后再删除".to_string()
                        } else if deleted.deleted_assets == 0 && deleted.errors.is_empty() {
                            "没有可清理的云端附件（清单已刷新）".to_string()
                        } else {
                            let skipped = if deleted.skipped_referenced > 0 {
                                format!(
                                    " · {} 个仍被其他设备引用已跳过",
                                    deleted.skipped_referenced
                                )
                            } else {
                                String::new()
                            };
                            let error_tail = deleted
                                .errors
                                .first()
                                .map(|error| format!(" · {error}"))
                                .unwrap_or_default();
                            format!(
                                "已清理 {} 个云端附件（请求 {count} 个 · 删除 {} 个对象 · 账本 {} 行{}）{}",
                                deleted.deleted_assets,
                                deleted.deleted_objects,
                                deleted.local_rows_cleaned,
                                skipped,
                                error_tail
                            )
                        };
                        self.settings_message = Some((ok, message.clone()));
                        self.push_toast(
                            message.clone(),
                            None,
                            if deleted.deleted_assets > 0 && deleted.errors.is_empty() {
                                ToastKind::Success
                            } else {
                                ToastKind::Info
                            },
                        );
                        self.cloud_orphans = None;
                        self.cloud_orphans_checked.clear();
                        self.cloud_orphans_rescan_notice = Some((ok, message));
                        self.scan_cloud_orphans();
                    }
                    Err(error) => {
                        self.settings_message = Some((false, error));
                    }
                }
            }
            Msg::UnusedAttachments(result) => {
                self.unused_attachments_busy = false;
                match *result {
                    Ok(items) => {
                        let bytes: i64 = items.iter().map(|item| item.size_bytes).sum();
                        self.settings_message = Some((
                            true,
                            format!(
                                "扫描完成：{} 个本地未使用附件（{}）",
                                items.len(),
                                crate::views::settings::format_size(bytes)
                            ),
                        ));
                        self.unused_attachments = Some(items);
                        self.unused_attachments_checked = self
                            .unused_attachments
                            .as_ref()
                            .map(|items| items.iter().map(|item| item.hash.clone()).collect())
                            .unwrap_or_default();
                    }
                    Err(error) => {
                        self.unused_attachments = None;
                        self.unused_attachments_checked.clear();
                        self.settings_message = Some((false, error));
                    }
                }
            }
            Msg::UnusedAttachmentsDeleted(result) => {
                self.unused_attachments_busy = false;
                self.unused_attachments = None;
                self.unused_attachments_checked.clear();
                match result {
                    Ok(count) => {
                        self.settings_message =
                            Some((true, format!("已删除 {count} 个本地未使用附件")));
                        self.reload();
                    }
                    Err(error) => self.settings_message = Some((false, error)),
                }
            }
            Msg::DevSeedDone { clear, result } => {
                self.dev_seed_busy = false;
                match result {
                    Ok((rows, elapsed_ms, cleared_rows)) => {
                        let message = if clear {
                            format!("已清除 {rows} 行示例数据（用时 {elapsed_ms} ms）")
                        } else if cleared_rows > 0 {
                            format!(
                                "已写入 {rows} 行示例数据（用时 {elapsed_ms} ms，先清掉上一批 {cleared_rows} 行）"
                            )
                        } else {
                            format!("已写入 {rows} 行示例数据（用时 {elapsed_ms} ms）")
                        };
                        self.settings_message = Some((true, message));
                        self.reload();
                    }
                    Err(error) => {
                        self.settings_message = Some((
                            false,
                            format!(
                                "{}失败：{error}",
                                if clear {
                                    "清除测试数据"
                                } else {
                                    "生成测试数据"
                                }
                            ),
                        ));
                    }
                }
            }
            Msg::EditorDone {
                target,
                ok,
                message,
                meta,
            } => {
                if let Some(meta) = meta {
                    let applied = if let Some(snapshot) = self.snapshot.as_mut() {
                        snapshot.apply_meta_patch(*meta);
                        self.snapshot_gen = self.snapshot_gen.wrapping_add(1);
                        true
                    } else {
                        false
                    };
                    if applied {
                        self.rebuild_rows();
                    } else {
                        self.reload();
                    }
                } else if ok {
                    // 成功但未带实体域（不应发生）：回落整量 reload 收敛。
                    self.reload();
                }
                self.busy = false;
                match target {
                    1 => {
                        self.label_editor.message = Some(message);
                        if ok {
                            self.label_editor.edit_id = None;
                            self.label_editor.name = TextEdit::new("");
                        }
                    }
                    2 => {
                        if ok {
                            self.filter_editor = FilterEditor::default();
                            self.push_toast(message, None, ToastKind::Success);
                        } else {
                            self.filter_editor.message = Some(message);
                        }
                    }
                    3 => {
                        if ok {
                            self.template_editor = TemplateEditor::default();
                        } else {
                            self.template_editor.message = Some(message);
                            self.template_editor.open = true;
                        }
                    }
                    _ => {}
                }
            }
            Msg::Search { generation, result } => {
                if generation == self.search_generation {
                    match result {
                        Ok(result) => {
                            self.search_error = None;
                            self.search_results = Some(*result);
                            self.search_selected = 0;
                        }
                        Err(error) => {
                            self.search_results = None;
                            self.search_error = Some(error);
                            self.search_selected = 0;
                        }
                    }
                }
            }
            Msg::PurgeDeadline(generation) => self.purge_deadline(generation),
            Msg::Notifications(poll) => {
                if let (Some(rt), Some(pool)) = (self.rt.clone(), self.pool.clone()) {
                    let handle = rt.handle().clone();
                    for row in &poll.reminders {
                        crate::notify::notify_due(handle.clone(), pool.clone(), row.clone());
                    }
                }
                // 每条到期提醒各给一张站内提醒条（Tauri 逐条 emit 同口径；宿主按上限保留最近 4 张）。
                for reminder in &poll.reminders {
                    let actions = vec![
                        (
                            "查看任务".to_string(),
                            ToastAction::OpenTask(reminder.task_id),
                        ),
                        (
                            "推迟 10 分钟".to_string(),
                            ToastAction::SnoozeReminder {
                                reminder: reminder.clone(),
                                minutes: 10,
                            },
                        ),
                        (
                            "推迟 30 分钟".to_string(),
                            ToastAction::SnoozeReminder {
                                reminder: reminder.clone(),
                                minutes: 30,
                            },
                        ),
                        (
                            "推迟 1 小时".to_string(),
                            ToastAction::SnoozeReminder {
                                reminder: reminder.clone(),
                                minutes: 60,
                            },
                        ),
                    ];
                    self.push_toast_full(
                        logic::due_toast_text(reminder),
                        Some(reminder.task_id),
                        ToastKind::Info,
                        10.0,
                        Some(reminder.title.clone()),
                        actions,
                    );
                }
            }
            Msg::Conflicts(conflicts) => {
                if let Some(data) = &mut self.settings_data {
                    data.conflicts = conflicts;
                    self.settings_dynamic_gen = self.settings_dynamic_gen.wrapping_add(1);
                }
                self.busy = false;
            }
            Msg::CloudBackups(result) => {
                match result {
                    Ok(entries) => {
                        if let Some(data) = &mut self.settings_data {
                            data.cloud_backups = entries;
                            self.settings_dynamic_gen = self.settings_dynamic_gen.wrapping_add(1);
                        }
                        self.cloud_backups_error = None;
                    }
                    Err(error) => {
                        self.cloud_backups_error = Some(error);
                    }
                }
                self.cloud_backups_loading = false;
                self.busy = false;
            }
            Msg::RestorePreview(pending) => {
                self.pending_restore_last = Some((*pending).clone());
                self.pending_restore = Some(*pending);
                self.restore_confirming = false;
                self.busy = false;
            }
            Msg::NotificationLog(rows) => {
                self.notifications = rows;
            }
            Msg::Logs(logs) => {
                self.log_overview = Some(*logs);
                self.settings_dynamic_gen = self.settings_dynamic_gen.wrapping_add(1);
            }
            Msg::SyncLedger(result) => match result {
                Ok(state) => {
                    self.sync_ledger = Some(*state);
                    self.sync_ledger_error = None;
                }
                Err(error) => {
                    self.sync_ledger = None;
                    self.sync_ledger_error = Some(error);
                }
            },
            Msg::CsvPreview(result) => {
                self.csv_import.busy = false;
                match *result {
                    Ok(preview) => {
                        self.csv_import.error = None;
                        self.csv_import.preview = Some(preview);
                    }
                    Err(error) => {
                        self.csv_import.preview = None;
                        self.csv_import.error = Some(error);
                    }
                }
            }
            Msg::CsvImported(result) => {
                self.csv_import.busy = false;
                match *result {
                    Ok(stats) => self.finish_csv_import(stats),
                    Err(error) => {
                        self.csv_import.error = Some(error.clone());
                        self.settings_message = Some((false, error));
                    }
                }
            }
            Msg::CsvJobStatus(result) => {
                if let Some(job_id) = self.csv_import.job_id.clone() {
                    match *result {
                        Ok(status) => {
                            self.csv_import.processed = status.processed;
                            self.csv_import.total = status.total;
                            if status.finished {
                                self.csv_import.job_id = None;
                                service::csv_import_job_drop(&job_id);
                                self.csv_import.busy = false;
                                self.csv_import.cancelling = false;
                                if status.cancelled {
                                    self.push_toast("已取消导入", None, ToastKind::Info);
                                } else if let Some(error) = status.error {
                                    self.csv_import.error = Some(error.clone());
                                    self.settings_message = Some((false, error));
                                } else if let Some(stats) = status.stats {
                                    self.finish_csv_import(stats);
                                }
                            }
                        }
                        Err(error) => {
                            self.csv_import.job_id = None;
                            service::csv_import_job_drop(&job_id);
                            self.csv_import.busy = false;
                            self.csv_import.error = Some(error.clone());
                            self.settings_message = Some((false, error));
                        }
                    }
                }
            }
            Msg::SyncOutcome {
                message,
                key_mismatch,
            } => {
                self.busy = false;
                self.sync_running = false;
                if key_mismatch {
                    // 与 Tauri 同步状态钮同口径：密钥不匹配直接落到设置「同步」分区的
                    // 恢复面板（原实现只改 settings_section，用户停在待办页看不到）。
                    self.handle_sync_key_mismatch(message);
                } else {
                    self.settings_message = Some((false, message));
                    if self.page == Page::Settings {
                        self.load_sync_ledger();
                    }
                }
            }
            Msg::SyncRecovered(message) => {
                self.sync_key_mismatch = false;
                self.sync_recovery_message = None;
                self.sync_bundle_pending = None;
                self.sync_bundle_force = false;
                self.refresh_sync_crypto_cache();
                self.settings_message = Some((true, message));
                self.busy = false;
            }
            Msg::Stats(result) => {
                self.stats_loading = false;
                match *result {
                    Ok((data, index)) => {
                        self.stats_data = Some(data);
                        self.stats_index = Some(index);
                        self.stats_gen = self.stats_gen.wrapping_add(1);
                        self.busy = false;
                    }
                    Err(error) => {
                        self.stats_index = None;
                        self.error = Some(error);
                        self.busy = false;
                    }
                }
            }
            Msg::PlanDay(result) => {
                self.plan_day.loading = false;
                match *result {
                    Ok(plan) => {
                        self.plan_day.selected =
                            plan.slots.iter().map(|slot| slot.task_id).collect();
                        self.plan_day.plan = Some(plan);
                    }
                    Err(error) => self.plan_day.message = Some(error),
                }
                self.busy = false;
            }
            Msg::PlanPrefs(prefs) => {
                if self.plan_day.open {
                    self.apply_plan_prefs(*prefs);
                }
            }
            Msg::Reboot(outcome) => {
                // 主密码启用/清除会迁移库并关闭旧池：整进程内重新走 boot_dir。
                self.pool = None;
                self.snapshot = None;
                self.detail_data = None;
                self.settings_data = None;
                self.event_pump_started = false;
                self.startup_sync_started = false;
                self.last_reload_started = None;
                self.error = None;
                self.busy = false;
                match *outcome {
                    service::BootOutcome::UnlockRequired => {
                        self.boot = Boot::Unlock;
                    }
                    service::BootOutcome::Ready { pool, snapshot } => {
                        self.pool = Some(pool);
                        self.install_snapshot(*snapshot);
                        self.boot = Boot::Ready;
                        self.rebuild_rows();
                        self.start_event_pump();
                    }
                }
            }
        }
    }

    fn apply_settings_prefill(&mut self, data: &service::SettingsData) {
        if let Some(config) = &data.sync_config
            && self.sync_endpoint.text.is_empty()
        {
            self.sync_endpoint = TextEdit::new(config.endpoint.clone());
            self.sync_bucket = TextEdit::new(config.bucket.clone());
            self.sync_region = TextEdit::new(config.region.clone());
            self.sync_user = TextEdit::new(config.device_id.clone());
            // P2-27：不回显已保存的会话令牌（留空保存时 service 沿用旧值）。
            self.sync_session_token = TextEdit::new(String::new());
            self.sync_path = TextEdit::new(config.path.clone());
            self.sync_protocol = if config.protocol.eq_ignore_ascii_case("s3") {
                1
            } else {
                0
            };
            self.sync_timeout = config.timeout;
            self.sync_skip_tls = config.skip_tls_verify != 0;
            self.sync_auto_sync = config.is_auto_sync != 0;
            self.sync_interval = config.sync_interval.max(0);
            self.sync_on_change = config.sync_on_change != 0;
            self.sync_timeout_input = TextEdit::new(config.timeout.to_string());
        }
        if self.backup_time_input.text.is_empty() {
            self.backup_time_input = TextEdit::new(data.backup_prefs.schedule_time.clone());
        }
        // 摘要时刻：装载后保持输入框与当前档位一致（未聚焦时每次重载覆盖）。
        let digest_text = format!("{:02}:{:02}", data.digest_hour, data.digest_minute);
        if !self.digest_time_input.focused || self.digest_time_input.text.trim().is_empty() {
            self.digest_time_input = TextEdit::new(digest_text);
        }
    }

    /// 详情/附件导出用：去掉路径分隔符与 Windows 非法字符。
    pub fn preview_path_for(name: &str) -> String {
        sanitize_file_name(name)
    }

    /// 手动重载首屏（Ctrl+R / 刷新钮）。
    pub fn reload(&mut self) {
        if self.reload_in_flight {
            self.reload_pending = true;
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.reload_in_flight = true;
        self.busy = true;
        self.last_reload_started = Some(std::time::Instant::now());
        self.spawn(async move {
            match service::load_snapshot(&pool).await {
                Ok(snapshot) => Msg::Snapshot(Box::new(snapshot)),
                Err(e) => Msg::Error(e),
            }
        });
    }

    pub fn unlock(&mut self) {
        let password = self.password.text.clone();
        if password.is_empty() {
            return;
        }
        let dir = self.data_dir.clone();
        self.busy = true;
        self.error = None;
        self.spawn(async move {
            match service::unlock_dir(dir, password).await {
                Ok((pool, snapshot)) => Msg::Unlocked {
                    pool,
                    snapshot: Box::new(snapshot),
                },
                Err(e) => Msg::Failed(e),
            }
        });
    }
}

/// 命令面板条目（标签, 快捷键提示）。
/// 命令面板行：静态命令 / 最近任务（动态，打开面板时快照 5 条）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    Command(usize),
    Recent(i64),
}

/// 命令面板分组（顺序即展示顺序；第三列是组下标）。
pub const COMMAND_GROUPS: [&str; 4] = ["动作", "视图", "页面", "设置与导航"];

/// 快捷键手册单一数据源（`?` 弹层与设置「快捷键」分区共用；覆盖 Tauri
/// `SHORTCUT_GROUPS` 全部条目与 Rune 既有扩展键，避免两处手写漂移）。
pub const SHORTCUT_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "全局",
        &[
            ("Ctrl+P", "命令面板（搜索或跳转）"),
            ("Ctrl+N", "新建任务"),
            ("Ctrl+K", "全局搜索（任务 / 项目 / 评论）"),
            ("Ctrl+F", "聚焦列表搜索"),
            ("Ctrl+Z", "撤销最近的删除 / 清空等操作"),
            ("Ctrl+,", "打开设置"),
            ("Ctrl+R", "刷新当前数据"),
            ("Alt+Shift+O", "全局快速添加"),
            ("Ctrl+1..8", "快捷视图"),
            ("Ctrl+Tab", "切换主视图"),
            (
                "Ctrl+Shift+V",
                "视图选项（布局 / 密度 / 隐藏已完成 / 详情）",
            ),
            ("?", "打开本帮助面板"),
        ],
    ),
    (
        "任务列表",
        &[
            ("↑ / ↓ / j / k", "移动列表光标"),
            ("Shift+↑/↓", "区间多选"),
            ("PgUp / PgDn / Home / End", "翻页与首尾"),
            ("Enter / Space", "打开详情 / 勾选多选"),
            ("x", "选中 / 取消选中焦点行或卡片（批量操作）"),
            ("Shift+点击勾选框", "以上一次勾选为锚做区间多选"),
            ("Ctrl+Shift+M", "多选模式"),
            ("Delete", "删除（可撤销）"),
            ("Esc（多选中）", "退出多选（清空全部选中）"),
        ],
    ),
    (
        "任务详情",
        &[
            ("Ctrl+Enter", "评论输入框内直接提交"),
            ("Esc", "关闭详情抽屉 / 弹层"),
        ],
    ),
];

/// 命令面板单条命令元数据（id 稳定、最近命令记忆用；label 展示/模糊匹配；
/// keywords 英文/中文别名；shortcut 键帽；group 对应 COMMAND_GROUPS 下标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub keywords: &'static str,
    pub shortcut: &'static str,
    pub group: u8,
}

/// 静态命令表（动作 → 视图 → 页面 → 设置与导航；同组顺序即展示顺序）。
pub const COMMANDS: [CommandSpec; 46] = [
    CommandSpec {
        id: "new_task",
        label: "新建任务",
        keywords: "new task create 新建 任务",
        shortcut: "Ctrl+N",
        group: 0,
    },
    CommandSpec {
        id: "new_project",
        label: "新建项目",
        keywords: "new project create project 项目",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "label_manager",
        label: "标签管理",
        keywords: "label labels 标签",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "save_filter",
        label: "保存当前筛选器",
        keywords: "saved filter filters save 筛选 保存",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "manage_filters",
        label: "管理筛选器",
        keywords: "saved filter filters 筛选",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "new_template",
        label: "新建模板",
        keywords: "template new 模板",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "weekly_review",
        label: "周回顾",
        keywords: "weekly review 周 回顾",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "plan_day",
        label: "规划今天",
        keywords: "plan day schedule 规划 今天",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "triage",
        label: "分诊",
        keywords: "triage inbox 分诊 收件箱",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "sync_now",
        label: "立即云同步",
        keywords: "sync now cloud 同步 云",
        shortcut: "",
        group: 0,
    },
    CommandSpec {
        id: "quick_1",
        label: "我的一天",
        keywords: "my day quick 我的一天",
        shortcut: "Ctrl+1",
        group: 1,
    },
    CommandSpec {
        id: "quick_2",
        label: "全部任务",
        keywords: "all tasks quick 全部 任务",
        shortcut: "Ctrl+2",
        group: 1,
    },
    CommandSpec {
        id: "quick_3",
        label: "未完成",
        keywords: "undone open quick 未完成",
        shortcut: "Ctrl+3",
        group: 1,
    },
    CommandSpec {
        id: "quick_4",
        label: "已完成",
        keywords: "done logbook quick 已完成",
        shortcut: "Ctrl+4",
        group: 1,
    },
    CommandSpec {
        id: "quick_5",
        label: "今天",
        keywords: "today quick 今天",
        shortcut: "Ctrl+5",
        group: 1,
    },
    CommandSpec {
        id: "quick_6",
        label: "计划内",
        keywords: "planned quick 计划内",
        shortcut: "Ctrl+6",
        group: 1,
    },
    CommandSpec {
        id: "quick_7",
        label: "近7天",
        keywords: "week quick 近7天 一周",
        shortcut: "Ctrl+7",
        group: 1,
    },
    CommandSpec {
        id: "quick_8",
        label: "收藏",
        keywords: "favorite star quick 收藏",
        shortcut: "Ctrl+8",
        group: 1,
    },
    CommandSpec {
        id: "view_list",
        label: "切换到列表",
        keywords: "view list 列表 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "view_board",
        label: "切换到看板",
        keywords: "view kanban board 看板 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "view_calendar",
        label: "切换到日历",
        keywords: "view calendar 日历 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "view_table",
        label: "切换到表格",
        keywords: "view table 表格 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "view_matrix",
        label: "切换到四象限",
        keywords: "view matrix quadrant 四象限 矩阵 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "view_cycle",
        label: "切换视图（下一档）",
        keywords: "cycle next view 下一档 视图",
        shortcut: "",
        group: 1,
    },
    CommandSpec {
        id: "page_todo",
        label: "打开待办",
        keywords: "todo page 待办 页面",
        shortcut: "",
        group: 2,
    },
    CommandSpec {
        id: "stats",
        label: "统计",
        keywords: "stats statistics 统计",
        shortcut: "",
        group: 2,
    },
    CommandSpec {
        id: "trash",
        label: "回收站",
        keywords: "trash page 回收站",
        shortcut: "",
        group: 2,
    },
    CommandSpec {
        id: "settings",
        label: "设置",
        keywords: "settings page 设置",
        shortcut: "Ctrl+,",
        group: 2,
    },
    CommandSpec {
        id: "about",
        label: "关于",
        keywords: "about page 关于 更新 版本 检查更新 重启",
        shortcut: "",
        group: 2,
    },
    CommandSpec {
        id: "toggle_theme",
        label: "切换主题",
        keywords: "theme light dark system 主题 亮暗",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "toggle_pin",
        label: "切换窗口置顶",
        keywords: "pin always on top window 置顶 窗口",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "toggle_sidebar",
        label: "折叠 / 展开侧栏",
        keywords: "sidebar toggle 侧栏 折叠",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "toggle_details",
        label: "显示 / 隐藏详情面板",
        keywords: "details toggle panel 详情 面板",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "toggle_hide_done",
        label: "隐藏 / 显示已完成",
        keywords: "hide done completed 隐藏 已完成",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "focus_search",
        label: "聚焦搜索框",
        keywords: "search focus 搜索 聚焦",
        shortcut: "Ctrl+F",
        group: 3,
    },
    CommandSpec {
        id: "reload",
        label: "重新载入数据",
        keywords: "reload refresh 刷新 重载",
        shortcut: "Ctrl+R",
        group: 3,
    },
    CommandSpec {
        id: "cycle_density",
        label: "切换界面密度",
        keywords: "density compact standard spacious 密度 紧凑 标准 宽松",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_appearance",
        label: "外观与主题设置",
        keywords: "settings appearance theme font 外观 主题 字体",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_todo",
        label: "待办偏好设置",
        keywords: "settings todo preferences 待办 偏好",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_calendar",
        label: "日历设置",
        keywords: "settings calendar holiday 日历 节假日",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_security",
        label: "安全与主密码",
        keywords: "settings security master password 安全 主密码",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_sync",
        label: "打开同步设置",
        keywords: "settings sync webdav s3 oss 同步 云端",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_backup",
        label: "打开备份设置",
        keywords: "settings backup restore 备份 恢复",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "export_backup",
        label: "导出本地备份",
        keywords: "export backup 导出 备份",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_shortcuts",
        label: "快捷键帮助",
        keywords: "settings shortcuts keys 快捷键",
        shortcut: "",
        group: 3,
    },
    CommandSpec {
        id: "settings_diagnostics",
        label: "诊断工具",
        keywords: "settings diagnostics logs 诊断 日志",
        shortcut: "",
        group: 3,
    },
];

/// 最近命令保留上限（与 GPUI 命令面板同值）。
pub const MAX_RECENT_COMMANDS: usize = 5;

/// 清洗最近命令：未知 id 丢弃、去重、最多 5 条、统一写规范 id。
pub fn sanitize_recent_commands(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let trimmed = id.trim();
        let Some(spec) = COMMANDS.iter().find(|spec| spec.id == trimmed) else {
            continue;
        };
        if !out.iter().any(|existing| existing == spec.id) {
            out.push(spec.id.to_string());
            if out.len() >= MAX_RECENT_COMMANDS {
                break;
            }
        }
    }
    out
}

/// 记录一条最近命令：置顶、去重、截断，未知 id 丢弃。
pub fn remember_command(ids: &[String], id: &str) -> Vec<String> {
    let mut next = Vec::with_capacity(ids.len() + 1);
    next.push(id.to_string());
    next.extend(ids.iter().cloned());
    sanitize_recent_commands(&next)
}

impl State {
    /// 面板结果：最近任务置顶（最多 5 条）；命令空查询时最近使用优先再按表内
    /// 分组顺序，有关键词时按模糊评分降序（标签命中优先于关键词别名）。
    pub fn palette_rows(&self) -> Vec<PaletteHit> {
        let query = self.palette_query.text.trim();
        let lower = query.to_lowercase();
        let mut rows: Vec<PaletteHit> = self
            .palette_recent
            .iter()
            .filter(|(_, title)| query.is_empty() || title.to_lowercase().contains(&lower))
            .map(|(id, _)| PaletteHit::Recent(*id))
            .collect();
        let mut commands: Vec<usize> = Vec::new();
        if query.is_empty() {
            for id in &self.recent_commands {
                if let Some(idx) = COMMANDS.iter().position(|spec| spec.id == id)
                    && !commands.contains(&idx)
                {
                    commands.push(idx);
                }
            }
            for idx in 0..COMMANDS.len() {
                if !commands.contains(&idx) {
                    commands.push(idx);
                }
            }
        } else {
            let mut scored: Vec<(i32, usize)> = COMMANDS
                .iter()
                .enumerate()
                .filter_map(|(idx, spec)| {
                    logic::fuzzy_match(query, spec.label, spec.keywords)
                        .map(|matched| (matched.score, idx))
                })
                .collect();
            scored.sort_by_key(|(score, idx)| (std::cmp::Reverse(*score), *idx));
            commands = scored.into_iter().map(|(_, idx)| idx).collect();
        }
        rows.extend(commands.into_iter().map(PaletteHit::Command));
        rows
    }

    /// 记录最近使用命令并落盘（未知 id 丢弃、去重、最多 5 条）。
    pub fn record_command(&mut self, id: &str) {
        let next = remember_command(&self.recent_commands, id);
        if next == self.recent_commands {
            return;
        }
        self.recent_commands = next;
        self.persist_recent_commands();
    }

    fn persist_recent_commands(&self) {
        if self.data_dir.as_os_str().is_empty() {
            return;
        }
        let mut prefs = crate::settings::load(&self.data_dir);
        if prefs.recent_commands.as_deref() != Some(self.recent_commands.as_slice()) {
            prefs.recent_commands = Some(self.recent_commands.clone());
            crate::settings::save(&self.data_dir, &prefs);
        }
    }

    pub fn open_palette(&mut self, tx: &mut rune::Tx) {
        self.palette_open = true;
        self.palette_query = TextEdit::new("");
        self.palette_selected = 0;
        // 最近任务按快照代次缓存：同一快照内反复打开不再对 50k 全量排序。
        if self.palette_recent_gen != self.snapshot_gen {
            self.palette_recent = self
                .snapshot
                .as_ref()
                .map(|snapshot| logic::recent_tasks(&snapshot.tasks, 5))
                .unwrap_or_default();
            self.palette_recent_gen = self.snapshot_gen;
        }
        tx.focus("palette-input", false);
        tx.request_poll();
    }

    pub fn close_palette(&mut self) {
        self.palette_open = false;
        self.palette_query = TextEdit::new("");
        self.palette_selected = 0;
    }

    pub fn move_palette(&mut self, delta: i32) {
        let len = self.palette_rows().len();
        if len == 0 {
            return;
        }
        let next = (self.palette_selected as i32 + delta).rem_euclid(len as i32);
        self.palette_selected = next as usize;
    }

    pub fn run_selected_command(&mut self, tx: &mut rune::Tx) {
        let rows = self.palette_rows();
        if let Some(&hit) = rows.get(self.palette_selected.min(rows.len().saturating_sub(1))) {
            match hit {
                PaletteHit::Command(idx) => self.run_command(idx, tx),
                PaletteHit::Recent(id) => self.open_recent_from_palette(id),
            }
        }
        self.close_palette();
    }

    /// 命令面板最近任务：回待办页并打开详情（与 Tauri `setSelectedTaskId + go(/todo)` 同口径）。
    pub fn open_recent_from_palette(&mut self, id: i64) {
        self.page = Page::Todo;
        self.open_detail(id);
    }

    pub fn run_command(&mut self, idx: usize, tx: &mut rune::Tx) {
        let Some(spec) = COMMANDS.get(idx).copied() else {
            self.palette_open = false;
            return;
        };
        self.record_command(spec.id);
        match spec.id {
            "new_task" => self.open_quick_add(tx),
            "new_project" => self.open_project_editor(None, tx),
            "label_manager" => self.open_label_manager(),
            "save_filter" => {
                self.open_filter_editor();
                let preset = self.preset_filter_conditions();
                self.apply_conditions_to_editor(&preset);
            }
            "manage_filters" => self.open_filter_editor(),
            "new_template" => {
                self.open_settings(8);
                self.open_template_editor(None);
            }
            "weekly_review" => self.open_weekly_review(),
            "plan_day" => self.open_plan_day(),
            "triage" => self.open_triage(),
            "sync_now" => self.run_sync_now(),
            "quick_1" => self.set_quick(QuickView::ALL[0]),
            "quick_2" => self.set_quick(QuickView::ALL[1]),
            "quick_3" => self.set_quick(QuickView::ALL[2]),
            "quick_4" => self.set_quick(QuickView::ALL[3]),
            "quick_5" => self.set_quick(QuickView::ALL[4]),
            "quick_6" => self.set_quick(QuickView::ALL[5]),
            "quick_7" => self.set_quick(QuickView::ALL[6]),
            "quick_8" => self.set_quick(QuickView::ALL[7]),
            "view_list" => {
                self.page = Page::Todo;
                self.set_view_mode(ViewMode::List);
            }
            "view_board" => {
                self.page = Page::Todo;
                self.set_view_mode(ViewMode::Board);
            }
            "view_calendar" => {
                self.page = Page::Todo;
                self.set_view_mode(ViewMode::Calendar);
            }
            "view_table" => {
                self.page = Page::Todo;
                self.set_view_mode(ViewMode::Table);
            }
            "view_matrix" => {
                self.page = Page::Todo;
                self.set_view_mode(ViewMode::Matrix);
            }
            "view_cycle" => {
                self.page = Page::Todo;
                let index = ViewMode::ALL
                    .iter()
                    .position(|mode| *mode == self.view_mode)
                    .unwrap_or(0);
                self.set_view_mode(ViewMode::ALL[(index + 1) % ViewMode::ALL.len()]);
            }
            "page_todo" => self.page = Page::Todo,
            "stats" => self.open_stats(),
            "trash" => {
                self.page = Page::Trash;
                self.open_trash();
            }
            "settings" => self.page = Page::Settings,
            "about" => self.page = Page::About,
            "toggle_theme" => {
                let next = self.theme_mode.cycle();
                self.set_theme_mode(next);
            }
            "toggle_pin" => self.toggle_window_pinned(),
            "toggle_sidebar" => {
                self.toggle_sidebar_collapsed();
                save_prefs(self);
            }
            "toggle_details" => {
                if self.detail_open {
                    self.close_detail();
                } else {
                    self.detail_open = true;
                }
            }
            "toggle_hide_done" => {
                self.hide_completed = !self.hide_completed;
                self.rebuild_rows();
                save_prefs(self);
            }
            "focus_search" => {
                tx.focus("search-input", false);
                tx.request_poll();
            }
            "reload" => self.reload(),
            "cycle_density" => self.set_density(self.density.next()),
            "settings_appearance" => self.open_settings(0),
            "settings_todo" => self.open_settings(2),
            "settings_calendar" => self.open_settings(3),
            "settings_security" => self.open_settings(4),
            "settings_sync" => self.open_settings(5),
            "settings_backup" => self.open_settings(6),
            "export_backup" => self.export_backup(false),
            "settings_shortcuts" => self.open_settings(7),
            "settings_diagnostics" => self.open_settings(11),
            _ => {}
        }
        self.palette_open = false;
    }

    /// 打开视图选项浮层：焦点复位到当前布局档（键盘 Up/Down/Enter/Esc 闭环）。
    pub fn open_view_options(&mut self) {
        self.view_options_selected = ViewMode::ALL
            .iter()
            .position(|mode| *mode == self.view_mode)
            .unwrap_or(0);
        self.view_options_open = true;
    }

    pub fn close_view_options(&mut self) {
        self.view_options_open = false;
    }

    /// 浮层键盘上下移动（循环）；首尾 Home/End 由 on_key 直接落位。
    pub fn move_view_options(&mut self, delta: i32) {
        let count = VIEW_OPTIONS_FOCUS_COUNT as i32;
        let current = self.view_options_selected.min(VIEW_OPTIONS_FOCUS_COUNT - 1) as i32;
        self.view_options_selected = (current + delta).rem_euclid(count) as usize;
    }

    /// 激活视图选项浮层第 `index` 项：布局 0..=4（选后收起）→ 密度 5..=7（保持展开）→
    /// 隐藏已完成 8 → 显示详情面板 9（保持展开便于连调）；与鼠标点击同一状态路径。
    pub fn activate_view_option(&mut self, index: usize) {
        let index = index.min(VIEW_OPTIONS_FOCUS_COUNT - 1);
        self.view_options_selected = index;
        match index {
            0..=4 => {
                self.set_view_mode(ViewMode::ALL[index]);
                self.view_options_open = false;
            }
            5..=7 => self.set_density(theme::Density::ALL[index - 5]),
            8 => {
                self.hide_completed = !self.hide_completed;
                self.rebuild_rows();
                save_prefs(self);
            }
            9 => {
                if self.detail_open {
                    self.close_detail();
                } else {
                    self.detail_open = true;
                }
            }
            _ => {}
        }
    }

    pub fn activate_selected_view_option(&mut self) {
        let index = self.view_options_selected.min(VIEW_OPTIONS_FOCUS_COUNT - 1);
        self.activate_view_option(index);
    }

    /// 切换主视图并记录方向感知揭示（分段/命令/快捷键统一入口；同档 no-op）。
    pub fn set_view_mode(&mut self, mode: ViewMode) {
        if self.view_mode == mode {
            return;
        }
        let from = ViewMode::ALL
            .iter()
            .position(|item| *item == self.view_mode)
            .unwrap_or(0);
        let to = ViewMode::ALL
            .iter()
            .position(|item| *item == mode)
            .unwrap_or(0);
        self.view_switch_dir = theme::MotionDirection::from_ranks(from, to).sign();
        self.view_switch_at = self.anim_t;
        self.calendar_reveal_dir = 0.0;
        self.calendar_reveal_at = self.anim_t;
        self.view_mode = mode;
    }

    /// 视图切换揭示横移偏移（px；弹簧方向滑入；减弱动效/无方向/首帧为 0）。
    pub fn view_reveal_offset(&self) -> f32 {
        if self.reduced_motion.get() || self.view_switch_dir == 0.0 {
            return 0.0;
        }
        let elapsed = self.anim_t - self.view_switch_at;
        if !theme::reveal_running(elapsed, theme::REVEAL_SECS, self.view_switch_dir, false) {
            return 0.0;
        }
        let p = theme::spring_progress(theme::reveal_progress(elapsed, theme::REVEAL_SECS));
        let dir = if self.view_switch_dir > 0.0 {
            theme::MotionDirection::Forward
        } else {
            theme::MotionDirection::Backward
        };
        theme::spring_slide_offset(p, 12.0, dir)
    }

    /// 日历翻页揭示横移偏移（px；180ms 弹簧方向滑入，规则同视图揭示）。
    pub fn calendar_reveal_offset(&self) -> f32 {
        if self.reduced_motion.get() || self.calendar_reveal_dir == 0.0 {
            return 0.0;
        }
        let elapsed = self.anim_t - self.calendar_reveal_at;
        if !theme::reveal_running(
            elapsed,
            theme::CALENDAR_REVEAL_SECS,
            self.calendar_reveal_dir,
            false,
        ) {
            return 0.0;
        }
        let p =
            theme::spring_progress(theme::reveal_progress(elapsed, theme::CALENDAR_REVEAL_SECS));
        let dir = if self.calendar_reveal_dir > 0.0 {
            theme::MotionDirection::Forward
        } else {
            theme::MotionDirection::Backward
        };
        theme::spring_slide_offset(p, 12.0, dir)
    }

    /// 单条任务完成反馈浅底透明度（220ms 淡出；减弱动效/非该任务/过期返回 0）。
    pub fn completion_flash(&self, task_id: i64) -> f32 {
        if self.reduced_motion.get() {
            return 0.0;
        }
        let Some((id, since)) = self.recent_completion else {
            return 0.0;
        };
        if id != task_id {
            return 0.0;
        }
        let elapsed = self.anim_t - since;
        if elapsed < 0.0 || elapsed >= f64::from(theme::COMPLETION_FLASH_SECS) {
            return 0.0;
        }
        theme::flash_opacity(theme::reveal_progress(
            elapsed,
            theme::COMPLETION_FLASH_SECS,
        ))
    }

    /// 完成打勾弹跳缩放（1→约 1.13→1；非活动期恒 1）。
    pub fn completion_pop_scale(&self, task_id: i64) -> f32 {
        if self.reduced_motion.get() {
            return 1.0;
        }
        let Some((id, since)) = self.recent_completion else {
            return 1.0;
        };
        if id != task_id {
            return 1.0;
        }
        let elapsed = self.anim_t - since;
        if elapsed < 0.0 || elapsed >= f64::from(theme::COMPLETION_FLASH_SECS) {
            return 1.0;
        }
        theme::pop_scale(theme::reveal_progress(
            elapsed,
            theme::COMPLETION_FLASH_SECS,
        ))
    }

    /// 揭示/完成反馈是否有活跃动画（poll 续帧依据；减弱动效全部关闭）。
    pub fn reveal_animating(&self) -> bool {
        let reduced = self.reduced_motion.get();
        theme::reveal_running(
            self.anim_t - self.view_switch_at,
            theme::REVEAL_SECS,
            self.view_switch_dir,
            reduced,
        ) || theme::reveal_running(
            self.anim_t - self.calendar_reveal_at,
            theme::CALENDAR_REVEAL_SECS,
            self.calendar_reveal_dir,
            reduced,
        ) || self.recent_completion.is_some_and(|(_, since)| {
            !reduced
                && self.anim_t >= since
                && self.anim_t - since < f64::from(theme::COMPLETION_FLASH_SECS)
        })
    }

    /// 切换界面密度：更新全局度量、推进行表/回收站代次触发虚拟列表重测并落盘。
    pub fn set_density(&mut self, density: theme::Density) {
        if self.density == density {
            return;
        }
        self.density = density;
        theme::set_density(density);
        self.rows_gen = self.rows_gen.wrapping_add(1);
        self.trash_gen = self.trash_gen.wrapping_add(1);
        save_prefs(self);
    }

    /// 设置应用内减少动效三态偏好并落盘。
    pub fn set_reduce_motion_pref(&mut self, pref: ReduceMotionPref) {
        if self.reduce_motion_pref == pref {
            return;
        }
        self.reduce_motion_pref = pref;
        save_prefs(self);
    }

    /// 打开回收站并投递装载任务。
    pub fn open_trash(&mut self) {
        self.page = Page::Trash;
        // 每次进入回收站都撤防行内确认；批量清空确认走 3s 冷静期弹层。
        self.purge_confirm = None;
        self.clear_trash_selected();
        if self
            .danger
            .as_ref()
            .is_some_and(|danger| danger.kind.starts_with("trash-"))
        {
            self.danger = None;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(rt) = self.rt.clone() else {
            return;
        };
        let (Some(tx), Some(w)) = (self.tx.clone(), self.waker.clone()) else {
            return;
        };
        service::kick(&rt, &tx, &w, async move {
            match service::load_trash(&pool).await {
                Ok(tasks) => Msg::Trash(tasks),
                Err(e) => Msg::Error(e),
            }
        });
    }
}

/// Logbook 时间范围档标签（顺序与 `State::logbook_range` 一致）。
pub const LOGBOOK_RANGE_LABELS: [&str; 4] = ["全部", "7天", "30天", "90天"];

/// Logbook 时间范围截止时刻（本地日界；0 = 全部返回 None）。
pub fn logbook_range_cutoff(today_zero: i64, range: u8) -> Option<i64> {
    let days = match range {
        1 => 7,
        2 => 30,
        3 => 90,
        _ => return None,
    };
    Some(today_zero + 86_400_000 - days * 86_400_000)
}

/// 底部悬浮快速添加是否展开：悬停 / 有输入 / 聚焦 / 快捷弹层任一成立即展开，
/// 全不成立才允许回收（鼠标离开且空输入无焦点时收回 32×32 加号）。
pub fn quick_add_floating_expanded(
    hovered: bool,
    has_input: bool,
    focused: bool,
    popup_open: bool,
) -> bool {
    hovered || has_input || focused || popup_open
}

/// 宽度过渡值 → 展开进度（0 = 收起 32，1 = 展开 400）。
/// 退化区间（expanded <= collapsed）直接返回终态 1，避免除零。
pub fn quick_add_reveal_progress(width: f32, collapsed: f32, expanded: f32) -> f32 {
    if expanded <= collapsed {
        return 1.;
    }
    ((width - collapsed) / (expanded - collapsed)).clamp(0., 1.)
}

/// 键盘快捷键：命令面板 / 快速添加 / 全局搜索 / 视图切换 / Esc。
pub fn on_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    use rune::Key;
    if s.shortcut_help_open {
        if ev.key == Key::Escape || matches!(&ev.key, Key::Text(text) if text == "?") {
            s.shortcut_help_open = false;
        }
        return true;
    }
    if s.view_options_open {
        match ev.key {
            Key::Escape => {
                s.close_view_options();
                return true;
            }
            Key::Enter => {
                s.activate_selected_view_option();
                return true;
            }
            Key::Up => {
                s.move_view_options(-1);
                return true;
            }
            Key::Down => {
                s.move_view_options(1);
                return true;
            }
            Key::Home => {
                s.view_options_selected = 0;
                return true;
            }
            Key::End => {
                s.view_options_selected = VIEW_OPTIONS_FOCUS_COUNT - 1;
                return true;
            }
            _ => return false,
        }
    }
    if s.create_discard {
        if ev.key == Key::Escape {
            s.keep_create();
        }
        return true;
    }
    if s.danger.is_some() {
        if ev.key == Key::Escape {
            s.cancel_danger();
        }
        return true;
    }
    if s.theme_editor_open {
        if ev.key == Key::Escape {
            s.close_theme_editor();
        }
        return true;
    }
    // 其余模态/浮层同样先截断快捷键，防止 Enter/Delete/x/?/Ctrl+N 等穿透到底层列表。
    if s.holiday_range_open {
        if ev.key == Key::Escape {
            s.close_holiday_range();
        }
        return false;
    }
    if s.reminder_delete_confirm.is_some() {
        if ev.key == Key::Escape {
            s.close_reminder_delete();
            return true;
        }
        return false;
    }
    if s.comment_delete_confirm.is_some() {
        if ev.key == Key::Escape {
            s.close_comment_delete();
            return true;
        }
        return false;
    }
    if s.detail_delete_open {
        if ev.key == Key::Escape {
            s.close_detail_delete();
            return true;
        }
        return false;
    }
    if s.simple_confirm.is_some() {
        if ev.key == Key::Escape {
            s.cancel_simple_confirm();
            return true;
        }
        return false;
    }
    if s.date_picker.open {
        if ev.key == Key::Escape {
            s.date_picker_close();
            return true;
        }
        return false;
    }
    if s.quick_comment.is_some() {
        if ev.key == Key::Escape {
            s.close_quick_comment();
            return true;
        }
        return false;
    }
    if s.quick_reminder.is_some() {
        if ev.key == Key::Escape {
            s.close_quick_reminder();
            return true;
        }
        return false;
    }
    if s.csv_import.open {
        if ev.key == Key::Escape {
            s.close_csv_import();
            return true;
        }
        return false;
    }
    if s.plan_day.open {
        if ev.key == Key::Escape {
            s.close_plan_day();
            return true;
        }
        return false;
    }
    if s.weekly_review.open {
        if ev.key == Key::Escape {
            s.close_weekly_review();
            return true;
        }
        return false;
    }
    if s.attachment_preview.is_some() {
        if ev.key == Key::Escape {
            s.close_attachment_preview();
            return true;
        }
        return false;
    }
    if s.calendar_day_popup.is_some() {
        if ev.key == Key::Escape {
            s.close_calendar_day_popup();
            return true;
        }
        return false;
    }
    if s.batch_labels_open {
        if ev.key == Key::Escape {
            s.close_batch_labels();
            return true;
        }
        return false;
    }
    if s.label_editor.open {
        if ev.key == Key::Escape {
            s.close_label_manager();
            return true;
        }
        return false;
    }
    if s.filter_editor.open {
        if ev.key == Key::Escape {
            s.close_filter_editor();
            return true;
        }
        return false;
    }
    if s.create_open {
        if ev.key == Key::Escape {
            s.close_create();
            return true;
        }
        return false;
    }
    if s.project_editor_open {
        if ev.key == Key::Escape {
            s.close_project_editor();
            return true;
        }
        return false;
    }
    if s.review_open {
        if ev.key == Key::Escape {
            s.close_review();
            return true;
        }
        return false;
    }
    // 分诊弹层键盘流（Tauri `triage-dialog` 同口径）：Esc 关闭；数字 1–9 归项目；
    // T 今天 / M 明天 / N 清日期 / P 循环优先级 / S 或 Enter 跳过 / D·Delete 删除 /
    // Backspace 撤销最近一次字段动作。带修饰键的按键不抢。
    if s.triage.open {
        if ev.key == Key::Escape {
            s.close_triage();
            return true;
        }
        if !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd && !ev.mods.shift {
            if let Key::Text(text) = &ev.key {
                let lower = text.to_lowercase();
                match lower.as_str() {
                    "t" => {
                        s.triage_due_today();
                        return true;
                    }
                    "m" => {
                        s.triage_due_tomorrow();
                        return true;
                    }
                    "n" => {
                        s.triage_clear_due();
                        return true;
                    }
                    "p" => {
                        s.triage_cycle_priority();
                        return true;
                    }
                    "s" => {
                        s.triage_skip();
                        return true;
                    }
                    "d" => {
                        s.triage_delete();
                        return true;
                    }
                    _ => {}
                }
                if let Some(digit) = text.chars().next()
                    && text.chars().count() == 1
                    && digit.is_ascii_digit()
                {
                    let index = digit as usize - '1' as usize;
                    let project_id = s.snapshot.as_ref().and_then(|snapshot| {
                        snapshot
                            .projects
                            .iter()
                            .filter(|project| project.is_archived == 0)
                            .map(|project| project.id)
                            .nth(index)
                    });
                    if let Some(project_id) = project_id {
                        s.triage_assign_project(Some(project_id));
                    }
                    return true;
                }
            }
            match ev.key {
                Key::Enter => {
                    s.triage_skip();
                    return true;
                }
                Key::Backspace => {
                    s.triage_undo();
                    return true;
                }
                Key::Delete => {
                    s.triage_delete();
                    return true;
                }
                _ => {}
            }
        }
        return false;
    }
    // 菜单/命令面板/全局搜索打开时：全局快捷键、视图切换与列表导航全部截断；
    // 未处理的键返回 false 交给已聚焦的输入框/菜单自身（否则 `?`、Ctrl+N 等会穿透）。
    if s.popup.is_some() {
        return false;
    }
    if s.quick_add_focused && ev.key == Key::Escape {
        s.cancel_quick_add(tx);
        return true;
    }
    if s.palette_open {
        match ev.key {
            Key::Escape => {
                s.close_palette();
                return true;
            }
            Key::Enter => {
                s.run_selected_command(tx);
                return true;
            }
            Key::Up => {
                s.move_palette(-1);
                return true;
            }
            Key::Down => {
                s.move_palette(1);
                return true;
            }
            Key::Command('p') => {
                s.close_palette();
                return true;
            }
            _ => return false,
        }
    }
    if s.search_open {
        match ev.key {
            Key::Escape => {
                s.close_search();
                return true;
            }
            Key::Enter if ev.mods.ctrl => {
                s.show_all_search_in_list();
                return true;
            }
            Key::Enter => {
                s.flush_search();
                s.activate_search();
                return true;
            }
            Key::Command(c @ '1'..='5') => {
                let idx = (c as u8 - b'1') as usize;
                s.set_search_filter(SearchFilter::ALL[idx.min(4)]);
                return true;
            }
            Key::Up => {
                s.move_search(-1);
                return true;
            }
            Key::Down => {
                s.move_search(1);
                return true;
            }
            Key::Command('k') => {
                s.close_search();
                return true;
            }
            _ => return false,
        }
    }
    // 全局：`?` 打开快捷键手册；Ctrl+Tab 循环主视图。
    if let Key::Text(text) = &ev.key
        && text == "?"
    {
        s.shortcut_help_open = true;
        return true;
    }
    if ev.key == Key::Tab && ev.mods.ctrl {
        let current = ViewMode::ALL
            .iter()
            .position(|mode| *mode == s.view_mode)
            .unwrap_or(0);
        s.set_view_mode(ViewMode::ALL[(current + 1) % ViewMode::ALL.len()]);
        s.page = Page::Todo;
        return true;
    }
    // 列表键盘导航（输入框聚焦时文本键先被输入层消费，不会误触）。
    if s.page == Page::Todo && !s.detail_open {
        let plain = !ev.mods.cmd && !ev.mods.alt && !ev.mods.ctrl;
        let shift = ev.mods.shift;
        if !shift {
            s.cursor_anchor = None;
        }
        let move_by = |s: &mut State, delta: i32, tx: &mut rune::Tx| {
            if shift {
                s.move_cursor_shift(delta, tx);
            } else {
                s.move_cursor(delta, tx);
            }
        };
        match &ev.key {
            Key::Down => {
                move_by(s, 1, tx);
                return true;
            }
            Key::Up => {
                move_by(s, -1, tx);
                return true;
            }
            Key::PageDown => {
                move_by(s, 10, tx);
                return true;
            }
            Key::PageUp => {
                move_by(s, -10, tx);
                return true;
            }
            Key::Home => {
                move_by(s, -10_000, tx);
                return true;
            }
            Key::End => {
                move_by(s, 10_000, tx);
                return true;
            }
            Key::Text(text) if plain && text == "j" => {
                move_by(s, 1, tx);
                return true;
            }
            Key::Text(text) if plain && text == "k" => {
                move_by(s, -1, tx);
                return true;
            }
            Key::Text(text) if plain && text == "x" => {
                s.multi_mode = true;
                s.toggle_cursor_multi();
                return true;
            }
            Key::Text(text) if plain && text == " " => {
                // Tauri `list-keyboard.ts` 同口径：Enter/Space 激活当前行（普通态开详情，
                // 多选态切换选中），不是直接勾选完成。
                s.activate_cursor();
                return true;
            }
            Key::Enter => {
                s.activate_cursor();
                return true;
            }
            Key::Delete => {
                if let Some(id) = s.cursor.or(s.selected) {
                    s.delete_task(id);
                    return true;
                }
            }
            _ => {}
        }
    }
    match ev.key {
        // 口径对齐 GPUI/Tauri：Ctrl+P 命令面板，Ctrl+K 全局搜索。
        Key::Command('p') => {
            if s.palette_open {
                s.close_palette();
            } else {
                s.open_palette(tx);
            }
            true
        }
        Key::Command('k') => {
            s.open_global_search(tx);
            true
        }
        Key::Command('n') => {
            s.open_create(tx);
            true
        }
        Key::Command('f') => {
            tx.focus("search-input", false);
            tx.request_poll();
            true
        }
        Key::Command('z') => {
            if s.undo_field() {
                true
            } else if s.last_deleted.is_some() {
                s.undo_delete();
                true
            } else {
                false
            }
        }
        Key::Command(',') => {
            s.page = Page::Settings;
            true
        }
        Key::Command('r') => {
            s.reload();
            true
        }
        // 快捷键手册声明 Ctrl+Shift+M 多选模式：与工具栏多选钮同一状态口，退出时清选区。
        Key::Command('v') if ev.mods.shift => {
            s.open_view_options();
            true
        }
        Key::Command('m') if ev.mods.shift && s.page == Page::Todo => {
            s.multi_mode = !s.multi_mode;
            if !s.multi_mode {
                s.multi.clear();
                s.multi_anchor = None;
            }
            true
        }
        Key::Command(c @ '1'..='8') => {
            let idx = (c as u8 - b'1') as usize;
            s.set_quick(QuickView::ALL[idx.min(7)]);
            true
        }
        Key::Escape if s.page == Page::Settings && !s.settings_query.text.is_empty() => {
            s.clear_settings_search();
            true
        }
        Key::Escape if s.detail_open => {
            s.close_detail();
            true
        }
        Key::Escape if s.multi_mode && !s.multi.is_empty() => {
            s.multi.clear();
            s.multi_anchor = None;
            s.multi_mode = false;
            true
        }
        _ => false,
    }
}

/// 应用内菜单：接住 Rune 路由来的 popup 请求，由根视图用 `rune_kit::Menu` 渲染
/// （Argus 同源卡面/行高/动效，替代 Win32 原生菜单）。
pub fn receive_popup(s: &mut State, req: rune::PopupMenuRequest, tx: &mut rune::Tx) {
    s.popup = Some(req);
    tx.request_poll();
}

/// 启动装配：解析数据目录、建 runtime、投递 boot 任务。
pub fn setup(s: &mut State, waker: Waker) {
    let dir = service::resolve_data_dir();
    s.data_dir = dir.clone();
    s.refresh_sync_crypto_cache();
    // 标题栏同步提示要上次同步时间：启动预读账本（小 JSON，失败静默）。
    if let Ok(ledger) = service::sync_ledger(&dir) {
        s.sync_ledger = Some(ledger);
    }
    let prefs = crate::settings::load_synced(&dir);
    // 上次选中的项目/快捷视图：等首个快照到达后在 install_snapshot 里校验恢复。
    s.pending_restore_selection = prefs.last_selection.clone();
    s.theme_mode = ThemeMode::from_pref(prefs.theme_mode.as_deref());
    s.theme_preset = prefs
        .theme_preset
        .filter(|id| theme::theme_preset(id).is_some())
        .unwrap_or_else(|| theme::DEFAULT_THEME_PRESET_ID.to_string());
    s.custom_themes = prefs.custom_themes.unwrap_or_default();
    s.custom_theme_id = prefs
        .custom_theme_id
        .filter(|id| s.custom_themes.iter().any(|theme| &theme.id == id));
    if s.custom_theme_id.is_some() {
        s.theme_preset = theme::DEFAULT_THEME_PRESET_ID.to_string();
        if let Some(theme) = s
            .custom_theme_id
            .as_deref()
            .and_then(|id| s.custom_themes.iter().find(|theme| theme.id == id))
        {
            s.theme_mode = if theme.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
        }
    } else if let Some(preset) = theme::theme_preset(&s.theme_preset)
        && !preset.is_default()
    {
        s.theme_mode = if preset.dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
    }
    s.font_scale_level = prefs.font_scale_level.unwrap_or(1).min(4);
    s.font_weight_level = prefs.font_weight_level.unwrap_or(1).min(4);
    s.font_family = prefs.font_family.clone().unwrap_or_default();
    s.font_family_input = TextEdit::new(&s.font_family);
    s.density = theme::Density::from_key(prefs.density.as_deref());
    theme::set_density(s.density);
    s.reduce_motion_pref = ReduceMotionPref::from_key(prefs.reduce_motion.as_deref());
    s.recent_searches = sanitize_recent_searches(prefs.recent_searches.as_deref().unwrap_or(&[]));
    s.recent_commands = sanitize_recent_commands(prefs.recent_commands.as_deref().unwrap_or(&[]));
    crate::theme::set_font_scale(crate::theme::FONT_SIZE_SCALES[s.font_scale_level as usize]);
    crate::theme::set_font_weight_level(u32::from(s.font_weight_level));
    crate::theme::set_font_family(&s.font_family);
    // Kit 必须按已恢复的字号/字重与主题重建（R51 审计修复：此前先建 kit 后设字号）。
    s.rebuild_kits();
    // 与 Tauri `loadHideDone` 同口径：未存过 = 默认隐藏已完成（完成行在「已完成」
    // / Logbook 快捷视图查看）；存量设置文件里的显式 false 仍生效。
    s.hide_completed = prefs.hide_completed.unwrap_or(true);
    s.sidebar_manual_collapsed = prefs.sidebar_collapsed;
    s.ungrouped_after = prefs.sidebar_ungrouped_after;
    s.sidebar_collapsed =
        logic::resolve_sidebar_collapsed(s.sidebar_manual_collapsed, s.viewport_w);
    s.sidebar_width =
        crate::theme::clamp_nav_width(prefs.sidebar_width.unwrap_or(crate::ui::tokens::NAV_WIDTH));
    s.detail_width = crate::theme::resolve_details_width(
        prefs.detail_width.unwrap_or(0.0),
        s.viewport_w,
        s.sidebar_effective_width(),
    );
    s.calendar_week_start = prefs.calendar_week_start.unwrap_or(0);
    s.calendar_show_weeks = prefs.calendar_show_weeks.unwrap_or(false);
    s.calendar_lunar = prefs.calendar_lunar.unwrap_or(true);
    s.calendar_date_field = prefs.calendar_date_field.unwrap_or(0).min(1);
    s.desc_preview_enabled = prefs.desc_preview_enabled.unwrap_or(true);
    s.desc_preview_delay_ms = prefs.desc_preview_delay_ms.unwrap_or(800).clamp(0, 60_000);
    s.capacity_input = TextEdit::new(
        prefs
            .capacity_budget
            .filter(|minutes| *minutes > 0)
            .map(|minutes| minutes.to_string())
            .unwrap_or_default(),
    );
    s.constant_interval_default_min = prefs
        .constant_interval_default_min
        .unwrap_or(5)
        .clamp(1, 60);
    if let Some(key) = prefs.view_mode.as_deref()
        && let Some(mode) = ViewMode::ALL.iter().find(|mode| mode.key() == key)
    {
        s.view_mode = *mode;
    }
    if let Some(key) = prefs.quick_view.as_deref()
        && let Some(quick) = QuickView::ALL.iter().find(|quick| quick.key() == key)
    {
        s.quick = *quick;
    }
    if let Some(label) = prefs.board_group.as_deref()
        && let Some(group) = [
            BoardGroup::Project,
            BoardGroup::Label,
            BoardGroup::Priority,
            BoardGroup::Due,
            BoardGroup::Status,
        ]
        .into_iter()
        .find(|group| group.label() == label)
    {
        s.board_group = group;
    }
    if let Some(label) = prefs.table_sort.as_deref()
        && let Some(sort) = TableSort::ALL
            .into_iter()
            .find(|sort| sort.label() == label)
    {
        s.table_sort = sort;
    }
    s.table_sort_desc = prefs.table_sort_desc.unwrap_or(false);
    if let Some(groups) = prefs.collapsed_groups.as_ref() {
        s.collapsed = groups.iter().cloned().collect();
    }
    if let Some(projects) = prefs.collapsed_projects.as_ref() {
        s.collapsed_projects = projects.iter().copied().collect();
    }
    if let Some(widths) = prefs.table_widths.as_ref()
        && widths.len() == 5
    {
        for (index, (slot, width)) in s.table_widths.iter_mut().zip(widths.iter()).enumerate() {
            *slot = width.clamp(TABLE_COL_MIN_WIDTHS[index], TABLE_COL_MAX_WIDTH);
        }
    }
    if let Some(hidden) = prefs.table_hidden.as_ref()
        && hidden.len() == 5
        && hidden.iter().any(|hidden| !hidden)
    {
        for (slot, hide) in s.table_hidden.iter_mut().zip(hidden.iter()) {
            *slot = *hide;
        }
    }
    if let Some(label) = prefs.calendar_mode.as_deref()
        && let Some(mode) = CalendarMode::ALL.iter().find(|mode| mode.label() == label)
    {
        s.calendar_mode = *mode;
    }
    s.calendar_span = prefs.calendar_span.unwrap_or(7).clamp(1, 14);
    s.autostart = prefs
        .autostart
        .unwrap_or_else(|| matches!(rune::login_item_status(), rune::LoginItemStatus::Enabled));
    s.encrypted = orbit_core::db::lifecycle::has_master_auth(&dir);

    let (tx, rx) = std::sync::mpsc::channel();
    let rt = service::new_runtime();
    s.tx = Some(tx.clone());
    s.rx = Some(rx);
    s.waker = Some(waker.clone());
    s.rt = Some(rt.clone());
    // 附件图片解码缓存：worker 解码完成用同一 waker 唤醒 UI 重绘。
    s.images = Some(std::sync::Arc::new(rune::ImageCache::new(waker.clone())));
    // 品牌图与 Tauri/移动端同源（scripts/generate_icons.py 产出的桌面 app-icon.png）。
    s.brand_icon = s
        .images
        .as_ref()
        .map(|cache| cache.load(include_bytes!("../assets/app-icon.png").to_vec()));
    service::kick(&rt, &tx, &waker, async move {
        match service::boot_dir(dir).await {
            Ok(BootOutcome::UnlockRequired) => Msg::UnlockRequired,
            Ok(BootOutcome::Ready { pool, snapshot }) => Msg::Ready { pool, snapshot },
            Err(e) => Msg::Failed(e),
        }
    });
}

impl State {
    /// 启动一次图标动效（指针进入控件时；再次进入重新计时）。
    pub fn start_icon_play(&mut self, key: &str, motion: crate::icon_motion::Motion) {
        if self.reduced_motion.get() {
            return;
        }
        if self.icon_plays.len() > 512 && !self.icon_plays.contains_key(key) {
            self.icon_plays.clear();
        }
        self.icon_plays.insert(
            key.to_string(),
            crate::icon_motion::IconPlay {
                motion,
                since: self.anim_t,
            },
        );
    }

    /// 当前帧的图标姿态；没有播放在跑返回 None（按静止绘制，不建动画层）。
    pub fn icon_pose(&self, key: &str) -> Option<crate::icon_motion::Pose> {
        if self.reduced_motion.get() {
            return None;
        }
        let play = self.icon_plays.get(key)?;
        let t = play.motion.played(Some(play.since), self.anim_t)?;
        Some(play.motion.pose(t))
    }

    /// poll 用：还有播放在跑 → 续帧；已结束的条目顺手清掉。
    pub fn tick_icon_motions(&mut self) -> bool {
        if self.reduced_motion.get() {
            self.icon_plays.clear();
            return false;
        }
        if self.icon_plays.is_empty() {
            return false;
        }
        self.icon_plays
            .retain(|_, play| play.motion.played(Some(play.since), self.anim_t).is_some());
        !self.icon_plays.is_empty()
    }
}

/// 本批 db-change 是否必须触发首屏快照重拉。
///
/// `todo_reminders`（持续提醒顺延/重复提醒续排）、`notification_log` 与
/// `todo_activity_log` 是后台管家高频写；它们不改变任务/项目行，只影响铃铛/
/// 通知/详情活动态。若也拉 50k 全量
/// 快照，50k 逾期提醒库会持续 30–100% CPU（2026-12-14 探针定位）。
pub(crate) fn db_change_relevant(tables: &[String]) -> bool {
    tables.iter().any(|table| {
        !matches!(
            table.as_str(),
            "todo_reminders" | "notification_log" | "todo_activity_log"
        )
    })
}

/// 每帧消费后台消息；返回 true 时 Rune 会重新提交视图。
pub fn poll(s: &mut State, t: f64, tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    s.anim_t = t;
    if s.page != Page::Todo && s.quick_add_hovered {
        s.quick_add_hovered = false;
        changed = true;
    }
    // 图标 hover 动效：播放在跑时续帧，播完自动停（静止后零开销）。
    if s.tick_icon_motions() {
        tx.request_poll();
        changed = true;
    }
    // 视图/日历揭示与完成反馈：播放窗口内每帧续帧，结束后零开销。
    if s.reveal_animating() {
        tx.request_poll();
        changed = true;
    }
    // 设置定位高亮：1.8 秒缓出期间续帧，走完自动停。
    if s.tick_settings_located() {
        tx.request_poll();
        changed = true;
    }
    // 设置条件块折叠动效：过渡期续帧，收敛后静止。
    if s.tick_folds() {
        tx.request_poll();
        changed = true;
    }
    // 每帧一次 outer_size（此前查两次窗口系统）。
    if let Some(window) = crate::WINDOW.get()
        && let Some((width, height)) = window.outer_size()
    {
        s.viewport_w = width;
        s.viewport_h = height;
        let collapsed = logic::resolve_sidebar_collapsed(s.sidebar_manual_collapsed, s.viewport_w);
        if collapsed != s.sidebar_collapsed {
            s.sidebar_collapsed = collapsed;
            changed = true;
        }
    }
    // 描述悬浮预览：停留满延迟才开（防呆），期间每帧续 poll。
    if s.tick_desc_preview() {
        tx.request_poll();
        changed = true;
    }
    // 项目删除撤销窗口：未到期前每帧续 poll，到期后落库。
    if s.tick_pending_project_delete() {
        tx.request_poll();
        changed = true;
    }
    // 安静期弹层倒计时：未走完时每帧续 poll（按钮文案随剩余秒数刷新）。
    if s.danger.is_some() && s.danger_remaining() > 0 {
        tx.request_poll();
        changed = true;
    }
    // 标题栏同步徽标：core 进度事件折叠到单槽，每帧对比（进行中续 poll）。
    if let Some(progress) = service::sync_progress() {
        if s.sync_stage.as_str() != &*progress.text {
            s.sync_stage = progress.text.to_string();
            changed = true;
        }
        if s.sync_percent != progress.percent {
            s.sync_percent = progress.percent;
            changed = true;
        }
        if s.sync_running != progress.running {
            s.sync_running = progress.running;
            // 同步收口：补一次最终重载（运行期的事件被 3s 节流合并过）。
            if !progress.running {
                s.sync_reload_at = None;
                if s.sync_reload_pending {
                    s.sync_reload_pending = false;
                    s.reload();
                }
            }
            changed = true;
        }
        if progress.running {
            tx.request_poll();
        }
    }
    // 加载期连续动画（环形 spinner）：按 60Hz 重绘（高刷屏省 2/3 重绘），仍每帧续 poll；
    // 系统减少动效时冻结 spinner 相位并停止动画续帧，数据到达仍由异步消息唤醒。
    if (s.detail_loading || s.settings_loading || s.plan_day.loading || s.csv_import.busy)
        && !s.reduced_motion.get()
    {
        if logic::spinner_frame_due(s.spinner_tick_at, t) {
            s.spinner_tick_at = t;
            changed = true;
        }
        tx.request_poll();
    }
    // 列表关键字防抖：输入停顿 120ms 后才重建行表。
    if s.keyword_pending
        .is_some_and(|started| started.elapsed() >= std::time::Duration::from_millis(120))
    {
        s.keyword_pending = None;
        s.rebuild_rows();
        changed = true;
    } else if s.keyword_pending.is_some() {
        tx.request_poll();
    }
    // 搜索防抖：输入停顿 150ms 后发起查询。
    if s.search_pending.is_some() {
        if s.search_pending
            .is_some_and(|started| started.elapsed() >= std::time::Duration::from_millis(150))
        {
            s.flush_search();
        } else {
            tx.request_poll();
        }
    }
    if crate::QUICK_ADD_REQUEST.swap(false, Ordering::SeqCst) {
        s.open_quick_add(tx);
        changed = true;
    }
    if crate::EXIT_SYNC_REQUEST.swap(false, Ordering::SeqCst) {
        s.start_exit_sync();
        tx.request_poll();
        changed = true;
    }
    if s.exit_sync {
        tx.request_poll();
        changed = true;
    }
    if let Some(rx) = s.rx.take() {
        let toasts_before = s.toasts.len();
        while let Ok(msg) = rx.try_recv() {
            s.apply(msg);
            changed = true;
        }
        s.rx = Some(rx);
        // 后台消息带来的轻提示也要播 250ms 入场（非输入触发的提交默认即时）。
        if s.toasts.len() != toasts_before {
            tx.animated();
        }
    }
    // 窗口尺寸每 3 秒落盘一次（仅在变化时写；位置交给系统恢复）。
    if t - s.last_window_save >= 3.0 {
        s.last_window_save = t;
        if let Some(window) = crate::WINDOW.get()
            && let Some((raw_w, raw_h)) = window.outer_size()
        {
            let size = (raw_w.round(), raw_h.round());
            let fingerprint = s.layout_fingerprint();
            let size_changed =
                size.0 >= 900.0 && size.1 >= 600.0 && s.saved_window_size != Some(size);
            let layout_changed = s.saved_layout_fingerprint != Some(fingerprint);
            // 先算变化再读盘：无变化时不 load 设置文件（此前每 3 秒空读一次）。
            if size_changed || layout_changed {
                let mut prefs = crate::settings::load(&s.data_dir);
                if size_changed {
                    s.saved_window_size = Some(size);
                    prefs.window_width = Some(size.0);
                    prefs.window_height = Some(size.1);
                }
                if layout_changed {
                    s.saved_layout_fingerprint = Some(fingerprint);
                    prefs.view_mode = Some(s.view_mode.key().to_string());
                    prefs.quick_view = Some(s.quick.key().to_string());
                    prefs.board_group = Some(s.board_group.label().to_string());
                    prefs.table_sort = Some(s.table_sort.label().to_string());
                    prefs.table_sort_desc = Some(s.table_sort_desc);
                    prefs.collapsed_groups = Some({
                        let mut groups: Vec<String> = s.collapsed.iter().cloned().collect();
                        groups.sort();
                        groups
                    });
                    prefs.collapsed_projects = Some({
                        let mut projects: Vec<i64> = s.collapsed_projects.iter().copied().collect();
                        projects.sort_unstable();
                        projects
                    });
                    prefs.table_widths = Some(s.table_widths.to_vec());
                    prefs.table_hidden = Some(s.table_hidden.to_vec());
                    prefs.calendar_mode = Some(s.calendar_mode.label().to_string());
                    prefs.calendar_span = Some(s.calendar_span);
                    prefs.autostart = Some(s.autostart);
                    prefs.detail_width = Some(s.detail_width);
                }
                crate::settings::save_synced(&s.data_dir, &prefs);
            }
        }
    }
    // 系统通知正文点击：打开对应任务详情（只在已就绪时生效）。
    if let Some(task_id) = crate::notify::take_open_request()
        && s.boot == Boot::Ready
        && s.snapshot.is_some()
    {
        s.open_detail(task_id);
        changed = true;
    }
    // 轻提示到期清理（悬停中的不清理；系统时钟口径与 push_toast 一致）。
    // 到期是 poll 提交（非输入触发），显式 animated 让 167ms 退场按时播放。
    let now_toast = now_seconds();
    let toast_count = s.toasts.len();
    s.toasts
        .retain(|toast| toast.hovered || toast.until > now_toast);
    if s.toasts.len() != toast_count {
        tx.animated();
        changed = true;
    }
    if s.boot == Boot::Ready
        && let Some(pool) = s.pool.clone()
        && t - s.last_reminder_poll >= 20.0
    {
        s.last_reminder_poll = t;
        s.spawn(async move {
            match service::poll_notifications(&pool).await {
                Ok(poll) => Msg::Notifications(poll),
                Err(_) => Msg::Notifications(service::NotificationPoll::default()),
            }
        });
    }
    if s.boot == Boot::Ready && t - s.last_backup_check >= 60.0 {
        s.last_backup_check = t;
        let now_secs = chrono::Local::now().timestamp();
        s.tick_auto_backup(now_secs);
        s.tick_auto_sync();
        s.tick_housekeeping();
    }
    // 改后即同步：写成功后 2s 静默窗到期，且当前没有同步在跑时推一次。
    if s.boot == Boot::Ready
        && let Some(at) = s.sync_change_at
        && t >= at
    {
        s.sync_change_at = None;
        if !s.sync_running {
            // 与 Tauri `run_on_change_sync` 同口径：未设同步密码/未解锁时静默跳过，
            // 不做一次注定失败的推送（避免错误日志与锁竞争）。
            let (has, unlocked) = service::sync_crypto_status(&s.data_dir);
            if has && unlocked {
                s.run_push_only_now();
            }
            changed = true;
        } else {
            // P1-13：同步忙时补排一轮（5s 后再试），不直接丢弃本轮修改
            s.sync_change_at = Some(t + 5.0);
            changed = true;
        }
    }
    // CSV 导入任务：0.2s 节流轮询进度，结束由消息收口。
    if s.csv_import.job_id.is_some() {
        s.poll_csv_job(t);
    }
    // 跨本地零点：截止文案/今日口径重算一次（预计算后需主动失效）。
    if s.boot == Boot::Ready && s.snapshot.is_some() && s.base_today != logic::local_today_zero() {
        s.rebuild_rows();
        changed = true;
    }
    changed
}

fn tri_state_from(value: Option<bool>) -> u8 {
    match value {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    }
}

/// 保存筛选器「截止窗口」快捷档（与 Tauri `DUE_WINDOW_CHOICES` 同序）。
const FILTER_DUE_DAY_CHOICES: [i64; 6] = [1, 3, 7, 14, 30, 90];

/// 筛选器表单 → 条件；日期非法时返回中文错误（保存与摘要共用）。
fn filter_editor_conditions(editor: &FilterEditor) -> Result<logic::SavedFilterConditions, String> {
    let due_from = parse_filter_date("截止起", &editor.due_from.text)?;
    let due_until = parse_filter_date("截止止", &editor.due_until.text)?;
    let created_from = parse_filter_date("创建起", &editor.created_from.text)?;
    let done_from = parse_filter_date("完成起", &editor.done_from.text)?;
    let (due_within_days, due_overdue) = match editor.due_range {
        1..=6 => (
            FILTER_DUE_DAY_CHOICES
                .get(editor.due_range as usize - 1)
                .copied(),
            None,
        ),
        7 => (None, Some(true)),
        _ => (None, None),
    };
    // 截止区间（due_from/due_until）与快捷档（7/30 天、仅逾期）互斥：区间非空时快捷档让位。
    let (due_within_days, due_overdue) = if due_from.is_some() || due_until.is_some() {
        (None, None)
    } else {
        (due_within_days, due_overdue)
    };
    Ok(logic::SavedFilterConditions {
        status: match editor.status {
            1 => Some("pending".to_string()),
            2 => Some("doing".to_string()),
            3 => Some("done".to_string()),
            _ => None,
        },
        priority_min: (editor.priority >= 0).then_some(editor.priority),
        project_ids: (!editor.projects.is_empty())
            .then(|| editor.projects.iter().copied().collect()),
        label_ids: (!editor.labels.is_empty()).then(|| editor.labels.iter().copied().collect()),
        due_within_days,
        due_overdue,
        favorite_only: editor.favorite.then_some(true),
        due_from,
        due_until,
        created_from,
        done_from,
        has_reminder: tri_state_to(editor.has_reminder),
        has_attachment: tri_state_to(editor.has_attachment),
        has_open_subtask: tri_state_to(editor.has_open_subtask),
    })
}

impl FilterEditor {
    /// 当前表单的条件摘要（日期非法时返回 None，供弹层提示）。
    pub fn summary(&self) -> Option<String> {
        filter_editor_conditions(self)
            .ok()
            .map(|conditions| logic::saved_filter_summary(&conditions))
    }
}

fn tri_state_to(value: u8) -> Option<bool> {
    match value {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// 日期输入框展示：`YYYY-MM-DD` 本地日期；None 显示空串。
fn date_input_text(ms: Option<i64>) -> String {
    ms.and_then(|ms| {
        chrono::Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| dt.format("%Y-%m-%d").to_string())
    })
    .unwrap_or_default()
}

/// 解析筛选器日期输入（本地日零点，左闭右开区间用）。
fn parse_filter_date(label: &str, raw: &str) -> Result<Option<i64>, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let date = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| format!("{label}日期格式应为 YYYY-MM-DD"))?;
    let midnight = date.and_hms_opt(0, 0, 0).unwrap_or_default();
    chrono::Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| Some(dt.timestamp_millis()))
        .ok_or_else(|| format!("{label}日期无法换算到本地时区"))
}

/// 条件 → core 认的 JSON（只写已设置的键，缺键 = 不过滤）。
fn conditions_to_json(conditions: &logic::SavedFilterConditions) -> String {
    let mut map = serde_json::Map::new();
    if let Some(status) = &conditions.status {
        map.insert("status".into(), serde_json::json!(status));
    }
    if let Some(priority) = conditions.priority_min {
        map.insert("priority_min".into(), serde_json::json!(priority));
    }
    if let Some(ids) = &conditions.project_ids
        && !ids.is_empty()
    {
        map.insert("project_ids".into(), serde_json::json!(ids));
    }
    if let Some(ids) = &conditions.label_ids
        && !ids.is_empty()
    {
        map.insert("label_ids".into(), serde_json::json!(ids));
    }
    if let Some(days) = conditions.due_within_days {
        map.insert("due_within_days".into(), serde_json::json!(days));
    }
    if let Some(overdue) = conditions.due_overdue {
        map.insert("due_overdue".into(), serde_json::json!(overdue));
    }
    if let Some(favorite) = conditions.favorite_only {
        map.insert("favorite_only".into(), serde_json::json!(favorite));
    }
    if let Some(value) = conditions.due_from {
        map.insert("due_from".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.due_until {
        map.insert("due_until".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.created_from {
        map.insert("created_from".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.done_from {
        map.insert("done_from".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.has_reminder {
        map.insert("has_reminder".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.has_attachment {
        map.insert("has_attachment".into(), serde_json::json!(value));
    }
    if let Some(value) = conditions.has_open_subtask {
        map.insert("has_open_subtask".into(), serde_json::json!(value));
    }
    serde_json::Value::Object(map).to_string()
}

/// 当前本地时间（秒，浮点；toast 停留计时的兜底来源）。
pub fn now_seconds() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

/// 退出/换库前落盘壳层偏好。
pub fn save_prefs(s: &State) {
    if s.data_dir.as_os_str().is_empty() {
        return;
    }
    let mut prefs = crate::settings::load(&s.data_dir);
    prefs.theme_mode = Some(s.theme_mode.pref().to_string());
    prefs.theme_preset = Some(s.theme_preset.clone());
    prefs.font_scale_level = Some(s.font_scale_level);
    prefs.font_weight_level = Some(s.font_weight_level);
    prefs.density = Some(s.density.key().to_string());
    prefs.reduce_motion = Some(s.reduce_motion_pref.key().to_string());
    let family = s.font_family.trim();
    if !family.is_empty() {
        prefs.font_family = Some(family.to_string());
    } else if prefs.font_family.is_some() {
        // 用户显式清空：写空串镜像以清掉 Tauri/GPUI 侧自定义字体。
        prefs.font_family = Some(String::new());
    }
    prefs.hide_completed = Some(s.hide_completed);
    prefs.sidebar_collapsed = s.sidebar_manual_collapsed;
    prefs.sidebar_ungrouped_after = s.ungrouped_after;
    prefs.last_selection = Some(s.selection_key());
    prefs.capacity_budget = logic::parse_capacity_budget(&s.capacity_input.text);
    prefs.desc_preview_enabled = Some(s.desc_preview_enabled);
    prefs.desc_preview_delay_ms = Some(s.desc_preview_delay_ms);
    prefs.custom_themes = Some(s.custom_themes.clone());
    prefs.custom_theme_id = s.custom_theme_id.clone();
    prefs.table_sort_desc = Some(s.table_sort_desc);
    let mut groups: Vec<String> = s.collapsed.iter().cloned().collect();
    groups.sort();
    prefs.collapsed_groups = Some(groups);
    let mut projects: Vec<i64> = s.collapsed_projects.iter().copied().collect();
    projects.sort_unstable();
    prefs.collapsed_projects = Some(projects);
    crate::settings::save_synced(&s.data_dir, &prefs);
}

/// 文件名清洗（预览导出用；仅取最后一段并替换非法字符）。
pub fn sanitize_file_name(name: &str) -> String {
    let base = name
        .rsplit(['/', std::path::MAIN_SEPARATOR])
        .next()
        .unwrap_or(name)
        .trim();
    let out: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if out.is_empty() {
        "attachment".to_string()
    } else {
        out
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// 全局搜索命中（评论归并到所属任务；标签组由快照本地检索）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchHit {
    Task(i64),
    Project(i64),
    Comment(i64),
    Label(i64),
}

/// 搜索 2.0 结果分类（顺序 = 界面标签顺序 = 浮层内 Ctrl+1…5）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SearchFilter {
    #[default]
    All,
    Task,
    Project,
    Comment,
    Label,
}

impl SearchFilter {
    pub const ALL: [SearchFilter; 5] = [
        SearchFilter::All,
        SearchFilter::Task,
        SearchFilter::Project,
        SearchFilter::Comment,
        SearchFilter::Label,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Task => "任务",
            Self::Project => "项目",
            Self::Comment => "评论",
            Self::Label => "标签",
        }
    }

    pub fn matches(self, hit: SearchHit) -> bool {
        matches!(
            (self, hit),
            (Self::All, _)
                | (Self::Task, SearchHit::Task(_))
                | (Self::Project, SearchHit::Project(_))
                | (Self::Comment, SearchHit::Comment(_))
                | (Self::Label, SearchHit::Label(_))
        )
    }
}

/// 最近搜索保留上限（与 GPUI `MAX_RECENT_SEARCHES` 同值）。
pub const MAX_RECENT_SEARCHES: usize = 8;

/// 清洗最近搜索：去首尾空白、去空串、保序去重、截断到 8 条。
pub fn sanitize_recent_searches(terms: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for term in terms {
        let trimmed = term.trim();
        if trimmed.is_empty() || out.iter().any(|existing| existing == trimmed) {
            continue;
        }
        out.push(trimmed.to_string());
        if out.len() >= MAX_RECENT_SEARCHES {
            break;
        }
    }
    out
}

/// 记录一次搜索：当前关键词置顶、去重后截断（空关键词不改历史）。
pub fn remember_search(terms: &[String], query: &str) -> Vec<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return sanitize_recent_searches(terms);
    }
    let mut next: Vec<String> = Vec::with_capacity(terms.len() + 1);
    next.push(trimmed.to_string());
    next.extend(terms.iter().cloned());
    sanitize_recent_searches(&next)
}

/// 按分类过滤命中（保持原始分组顺序）。
pub fn filter_search_hits(hits: &[SearchHit], filter: SearchFilter) -> Vec<SearchHit> {
    hits.iter()
        .copied()
        .filter(|hit| filter.matches(*hit))
        .collect()
}

/// 某分类的命中条数（「全部」= 总数）。
pub fn search_filter_count(hits: &[SearchHit], filter: SearchFilter) -> usize {
    if filter == SearchFilter::All {
        hits.len()
    } else {
        hits.iter().filter(|hit| filter.matches(**hit)).count()
    }
}

#[cfg(test)]
mod state_cache_tests {
    use super::*;
    use orbit_core::models::business::TodoTaskListItem;

    fn today_task() -> TodoTaskListItem {
        TodoTaskListItem {
            id: 1,
            title: "今日缓存".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: Some(logic::local_today_zero() + 3_600_000),
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: 1.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: Some(90),
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    #[test]
    fn task_mut_bumps_generation_and_refreshes_today_load_cache() {
        let mut state = State {
            snapshot: Some(crate::service::Snapshot {
                tasks: vec![today_task()],
                task_by_id: [(1, 0)].into_iter().collect(),
                all: 1,
                undone: 1,
                ..Default::default()
            }),
            ..Default::default()
        };
        state.rebuild_rows();
        assert_eq!(state.today_load_cache.as_ref().unwrap().1.load_minutes, 90);
        let before = state.snapshot_gen;

        state.task_mut(1).expect("task").duration_minutes = Some(45);
        state.rebuild_rows();
        assert!(state.snapshot_gen > before, "乐观 patch 必须推进快照代际");
        assert_eq!(
            state.today_load_cache.as_ref().unwrap().1.load_minutes,
            45,
            "今日容量缓存应随乐观 patch 即时刷新"
        );
    }

    fn sample_task(id: i64, title: &str) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: title.to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    /// 乐观写后基线行按脏行增量刷新（不整表重建），删除按 swap_remove 下标同步。
    #[test]
    fn incremental_base_refs_and_remove_match_snapshot() {
        let mut state = State {
            snapshot: Some(crate::service::Snapshot {
                tasks: vec![today_task(), sample_task(2, "二"), sample_task(3, "三")],
                task_by_id: [(1, 0), (2, 1), (3, 2)].into_iter().collect(),
                all: 3,
                undone: 3,
                ..Default::default()
            }),
            ..Default::default()
        };
        state.rebuild_rows();
        assert_eq!(state.task_refs.len(), 3);
        state.task_mut(2).expect("task").done = 1;
        state.task_mut(2).expect("task").done_at = Some(logic::now_ms());
        state.rebuild_rows();
        let snapshot = state.snapshot.as_ref().unwrap();
        assert_eq!((snapshot.done, snapshot.undone), (1, 2));
        assert!(state.task_refs.iter().find(|row| row.id == 2).unwrap().done);

        // 摘除 id 1：swap_remove 把末行搬到 0 下标，基线行与快照顺序/下标保持一致。
        assert!(state.apply_detail_remove(&[1]));
        assert!(state.base_dirty_ids.is_empty());
        state.rebuild_rows();
        let snapshot = state.snapshot.as_ref().unwrap();
        assert_eq!(snapshot.tasks.len(), 2);
        assert_eq!(state.task_refs.len(), 2);
        assert_eq!((snapshot.done, snapshot.undone), (1, 1));
        for (pos, row) in state.task_refs.iter().enumerate() {
            assert_eq!(row.idx, pos);
            assert_eq!(row.row_idx, pos);
            assert_eq!(row.id, snapshot.tasks[pos].id);
        }
    }

    /// 方向感知揭示、日历翻页方向与完成反馈（含减弱动效门控）。
    #[test]
    fn motion_reveal_and_completion_feedback_primitives() {
        let mut state = State::default();
        state.reduced_motion.set(false);
        state.anim_t = 1.0;
        state.set_view_mode(ViewMode::Board);
        assert_eq!(state.view_switch_dir, 1.0);
        assert!(state.view_reveal_offset() > 0.0);
        assert!(state.reveal_animating());
        state.anim_t = 1.5;
        assert_eq!(state.view_reveal_offset(), 0.0);
        assert!(!state.reveal_animating());
        state.set_view_mode(ViewMode::List);
        assert_eq!(state.view_switch_dir, -1.0);

        state.calendar_mode = CalendarMode::Month;
        state.calendar_month = 0;
        state.anim_t = 2.0;
        state.calendar_nav(1);
        assert_eq!((state.calendar_month, state.calendar_reveal_dir), (1, 1.0));
        assert!(state.calendar_reveal_offset() > 0.0);
        state.anim_t = 2.5;
        assert_eq!(state.calendar_reveal_offset(), 0.0);

        state.recent_completion = Some((42, 3.0));
        state.anim_t = 3.05;
        assert!(state.completion_flash(42) > 0.0);
        assert!(state.completion_pop_scale(42) > 1.0);
        assert_eq!(state.completion_flash(7), 0.0);
        assert_eq!(state.completion_pop_scale(7), 1.0);
        state.reduced_motion.set(true);
        assert_eq!(state.completion_flash(42), 0.0);
        assert_eq!(state.completion_pop_scale(42), 1.0);
        assert_eq!(state.view_reveal_offset(), 0.0);
        assert!(!state.reveal_animating());
    }

    /// 视图选项浮层键盘闭环：上下循环/Home/End/激活（布局收起·密度与显示保持展开）。
    #[test]
    fn view_options_keyboard_closed_loop_primitives() {
        // 密度切换写全局 theme::Density：测试收尾必须还原，避免污染后续 UI 布局用例。
        let saved_density = theme::density();
        let mut state = State {
            view_mode: ViewMode::Table,
            ..Default::default()
        };
        state.open_view_options();
        assert!(state.view_options_open);
        assert_eq!(state.view_options_selected, 3, "打开时焦点落在当前布局档");
        state.move_view_options(1);
        assert_eq!(state.view_options_selected, 4);
        state.move_view_options(1);
        assert_eq!(state.view_options_selected, 5, "越过布局进入密度档");
        state.move_view_options(-6);
        assert_eq!(state.view_options_selected, 9, "循环到末尾显示详情");

        // 密度档保持展开
        state.activate_view_option(5);
        assert_eq!(state.density, theme::Density::Compact);
        assert!(state.view_options_open);
        assert_eq!(state.view_options_selected, 5);

        // 隐藏已完成保持展开
        state.activate_view_option(8);
        assert!(state.hide_completed);
        assert!(state.view_options_open);

        // 显示详情开关保持展开
        state.activate_view_option(9);
        assert!(state.detail_open);
        assert!(state.view_options_open);
        state.activate_view_option(9);
        assert!(!state.detail_open);
        assert!(state.view_options_open);

        // 布局档选后收起并推进方向揭示
        state.anim_t = 1.0;
        state.activate_view_option(1);
        assert_eq!(state.view_mode, ViewMode::Board);
        assert_eq!(state.view_options_selected, 1);
        assert!(!state.view_options_open);
        assert_eq!(
            state.view_switch_dir, -1.0,
            "Table(idx3) → Board(idx1) 为向后"
        );

        state.open_view_options();
        state.view_options_selected = 7;
        state.activate_selected_view_option();
        assert_eq!(state.density, theme::Density::Spacious);
        theme::set_density(saved_density);
    }
}
