//! 主壳：Argus 视觉基线的 orbit 桌面壳。
//!
//! 结构照 Argus `layout.rs`：
//! ```text
//! ┌ 48 标题栏：品牌 184 | 居中搜索(≤480) | 动作钮 | 窗口按钮 32×32 圆角（Arke caption）
//! ├ 主体
//! │  ├ 侧导航 184（36 行 / accent_soft 选中 / 左 3px 条）
//! │  └ 右列
//! │     ├ 待办动作行 32（新建/模板/视图/详情/更多）
//! │     ├ 页面内容（flex_1, min_h_0）
//! │     └ 31 状态栏
//! └ 浮层（确认对话框 / 新项目 / 解锁门控）
//! ```
//!
//! 业务全部走 `service`（orbit-core 薄桥），本文件只管装配与交互。

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use gpui_kit::base::{ElementExt as _, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::api::{business_api, saved_filter_api};
use orbit_core::models::business::{
    TodoProject, TodoTask, TodoTaskLabelCreateInput, TodoTaskListItem, TodoTaskUpdateInput,
};
use sqlx::SqlitePool;

use crate::assets::APP_ICON;
use crate::date_utils;
use crate::kanban_group;
use crate::logic::{self, ListRow};
use crate::quick_add::{self, QuickInputContext};
use crate::service::{self, BootOutcome, CoreService, Snapshot};
use crate::settings;
use crate::state::{self, Prefs, QuickView, Selection, SortDir, SortKey, ViewMode};
use crate::theme::{self, Palette};
use crate::ui::menu::{MenuAnchor, MenuHost, MenuIconButton, MenuItem as OrbitMenuItem, MenuItems};
use crate::ui::motion;
use crate::ui::select::SelectHost;
use crate::ui::shell;
use crate::ui::splitter;
use crate::ui::tokens::*;
use crate::ui::tooltip::TooltipHost;
use crate::ui::widgets::{self, ButtonKind, icons};
use crate::views::command_palette::{Command, CommandEvent, CommandPalette, RecentTask};
use crate::views::create::CreateDrawer;
use crate::views::date_picker::{DatePicker, DatePickerEvent};
use crate::views::detail::DetailDrawer;
use crate::views::label_manager::{LabelManager, LabelManagerEvent};
use crate::views::plan_day::{PlanDayDialog, PlanDayEvent};
use crate::views::review::{ReviewCenter, ReviewEvent};
use crate::views::saved_filter::{ConditionsPreset, SavedFilterDialog, SavedFilterEvent};
use crate::views::search::{SearchEvent, SearchOverlay};
use crate::views::settings::{DataStats, SettingsEvent, SettingsPage};
use crate::views::stats::{StatsPage, SummaryStats};
use crate::views::table::TableView;
use crate::views::triage::{TriageDialog, TriageEvent};
use crate::views::weekly_review::{WeeklyReviewDialog, WeeklyReviewEvent};
use gpui_kit::base::FocusTrapElement as _;

mod kanban_view;

mod task_row;

mod todo_page;

mod detail_pane;

mod overlays;

mod about_view;

mod trash_view;

mod matrix_view;

mod calendar_view;

mod cards;

mod chrome;

mod menus;
mod navigation;
mod queries;
mod sidebar;
mod splitter_drag;
mod writes;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 状态筛选位：待处理 / 进行中 / 已完成（多选，位或）。
fn status_bit(value: u8) -> u8 {
    1 << value
}

/// 单个状态档位 → core `status` 串值（保存筛选器导入用）。
fn status_key(value: u8) -> &'static str {
    match value {
        0 => "pending",
        1 => "doing",
        _ => "done",
    }
}

/// 状态筛选位组合的中文名（0 = 不限）。
fn status_filter_label(mask: u8) -> String {
    if mask == 0 {
        return "不限".to_string();
    }
    (0..3u8)
        .filter(|value| mask & status_bit(*value) != 0)
        .map(status_label)
        .collect::<Vec<_>>()
        .join(" + ")
}

/// 批量 patch 的逆 patch：只对 patch 里出现的字段写回任务原值（None = 不动）。
fn invert_batch_patch(task: &TodoTaskListItem, patch: &TodoTaskUpdateInput) -> TodoTaskUpdateInput {
    let mut previous = service::empty_task_update();
    if patch.title.is_some() {
        previous.title = Some(task.title.clone());
    }
    if patch.description.is_some() {
        previous.description = Some(task.description.clone());
    }
    if patch.project_id.is_some() {
        previous.project_id = Some(task.project_id);
    }
    if patch.priority.is_some() {
        previous.priority = Some(task.priority);
    }
    if patch.status.is_some() {
        previous.status = Some(task.status.clone());
    }
    if patch.done.is_some() {
        previous.done = Some(task.done);
    }
    if patch.done_at.is_some() {
        previous.done_at = Some(task.done_at);
    }
    if patch.due_date.is_some() {
        previous.due_date = Some(task.due_date);
    }
    if patch.start_date.is_some() {
        previous.start_date = Some(task.start_date);
    }
    if patch.percent_done.is_some() {
        previous.percent_done = Some(task.percent_done);
    }
    if patch.is_favorite.is_some() {
        previous.is_favorite = Some(task.is_favorite);
    }
    if patch.my_day_date.is_some() {
        previous.my_day_date = Some(task.my_day_date);
    }
    if patch.duration_minutes.is_some() {
        previous.duration_minutes = Some(task.duration_minutes);
    }
    previous
}

/// 状态筛选档位的中文名。
fn status_label(status: u8) -> &'static str {
    match status {
        0 => "待处理",
        1 => "进行中",
        _ => "已完成",
    }
}
const DAY_MS: i64 = 86_400_000;

/// 快照装载覆盖的表（`service::load_snapshot` 的查询面）。
///
/// 事件泵只对这些表的变更做全量 reload；评论 `todo_comments`、活动日志
/// `todo_activity_log`、同步元数据等不影响快照，写它们不刷新主壳。
const SNAPSHOT_EVENT_TABLES: &[&str] = &[
    "todo_tasks",
    "todo_projects",
    "todo_labels",
    "todo_templates",
    "todo_task_labels",
    "todo_saved_filters",
    "todo_reminders",
    "todo_task_attachments",
    "todo_subtasks",
    "todo_task_relations",
    "holidays",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Todo,
    Stats,
    Trash,
    Settings,
    About,
}

/// 后台事件泵转交 UI 线程的请求（热键 / 托盘 / 提醒 / 单实例 / 同步恢复）。
///
/// 轮询在后台执行器按 200ms（窗口后台 2000ms）进行，仅命中请求时才经通道
/// 唤醒 UI 线程；此前循环直接跑在 UI 前台执行器，空闲态每 200ms 唤醒一次。
enum AppRequest {
    QuickAdd,
    ActivateWindow,
    OpenTask(i64),
    DueToast(orbit_core::api::todo_api::DueReminderRow),
    KeyMismatch,
    Quit,
}

/// 关于页四分类（与 Tauri `about-page.tsx` 同构：应用信息 / 更新日志 /
/// 开源许可 / 开源组件）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AboutTab {
    Info,
    Changelog,
    Licenses,
    Components,
}

impl AboutTab {
    const ALL: [AboutTab; 4] = [
        AboutTab::Info,
        AboutTab::Changelog,
        AboutTab::Licenses,
        AboutTab::Components,
    ];

    fn label(self) -> &'static str {
        match self {
            AboutTab::Info => "应用信息",
            AboutTab::Changelog => "更新日志",
            AboutTab::Licenses => "开源许可",
            AboutTab::Components => "开源组件",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            AboutTab::Info => icons::INFO,
            AboutTab::Changelog => "icons/scroll-text.svg",
            AboutTab::Licenses => "icons/book-open.svg",
            AboutTab::Components => "icons/code.svg",
        }
    }
}

/// 日历五档密度（月 / 周 / 时间轴 / 年 / 议程；对齐 React CalendarSubMode）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalendarSubMode {
    Month,
    Week,
    Timeline,
    Year,
    Agenda,
}

/// 日历滚轮尾随结算的目标视图（150ms 冷却内切档时仍结算到原视图）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum CalendarWheelTarget {
    Month,
    Week,
    Year,
}

impl CalendarSubMode {
    const ALL: [CalendarSubMode; 5] = [
        CalendarSubMode::Month,
        CalendarSubMode::Week,
        CalendarSubMode::Timeline,
        CalendarSubMode::Year,
        CalendarSubMode::Agenda,
    ];

    fn label(self) -> &'static str {
        match self {
            CalendarSubMode::Month => "月",
            CalendarSubMode::Week => "周",
            CalendarSubMode::Timeline => "时间",
            CalendarSubMode::Year => "年",
            CalendarSubMode::Agenda => "议程",
        }
    }
}

/// 日历日期口径（Tauri `CalendarDateField`）：按截止日期或开始日期分桶。
///
/// 逾期红标始终取 `due_date`（不受本口径影响），与 React 注释同口径。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalendarDateField {
    Due,
    Start,
}

impl CalendarDateField {
    fn key(self) -> &'static str {
        match self {
            CalendarDateField::Due => "due",
            CalendarDateField::Start => "start",
        }
    }

    /// 工具栏二档短标签（Tauri `CalendarDateFieldToggle`：开始 / 截止）。
    fn short_label(self) -> &'static str {
        match self {
            CalendarDateField::Due => "截止",
            CalendarDateField::Start => "开始",
        }
    }

    /// 空态/提示用全称（Tauri `calendarDateFieldLabel`：截止日期 / 开始日期）。
    fn full_label(self) -> &'static str {
        match self {
            CalendarDateField::Due => "截止日期",
            CalendarDateField::Start => "开始日期",
        }
    }

    fn from_key(key: &str) -> Self {
        if key == "start" {
            CalendarDateField::Start
        } else {
            CalendarDateField::Due
        }
    }
}

/// 日历分桶取哪个日期（月/周/年/议程/当日清单共用）。
fn calendar_task_date(task: &TodoTaskListItem, field: CalendarDateField) -> Option<i64> {
    match field {
        CalendarDateField::Due => task.due_date,
        CalendarDateField::Start => task.start_date,
    }
}

/// 日历任务圆点拖拽载荷（只带任务 id，落点由格子决定）。
#[derive(Clone)]
struct CalendarDrag {
    task_id: i64,
    title: String,
}

/// 拖拽浮层（GPUI 要求 Entity<impl Render>）。
struct CalendarDragPreview {
    title: String,
}

/// 列表行拖拽载荷（仅手动排序档启用；position 取中值写库）。
struct ListDrag {
    task_id: i64,
    title: String,
}

/// 侧栏项目拖拽载荷（横移量决定嵌套/提升/重排）。
struct ProjectDrag {
    project_id: i64,
    title: String,
}

/// 「未分组」虚拟项拖拽载荷（只参与项目序列重排，不改父）。
#[derive(Clone)]
struct UngroupedDrag;

/// 未分组拖拽悬停态：落点项目 + 指针在上/下半区。
#[derive(Clone, Copy, PartialEq, Eq)]
struct UngroupedDragHover {
    over_id: i64,
    above: bool,
}

/// 项目拖拽悬停态：落点行 + 当前意图 + 指针在上/下半区。
#[derive(Clone, Copy, PartialEq, Eq)]
struct ProjectDragHover {
    over_id: i64,
    kind: crate::project_tree::ProjectDropKind,
    above: bool,
}

/// 看板卡片拖拽载荷（跨列 = 按分组维度改写字段）。
/// 看板分桶缓存（P7）：键 = 视图任务 Rc（持有引用防地址复用）+ 分组档 + 今天日界。
struct KanbanCache {
    indices: std::rc::Rc<Vec<usize>>,
    group_by: kanban_group::GroupBy,
    today_zero: i64,
    buckets: HashMap<String, Vec<usize>>,
    /// 列定义（标签列依赖全量 task_label 扫描；随分桶一起缓存）。
    columns: std::rc::Rc<Vec<kanban_group::ColumnDef>>,
    /// 标签卡片 chip（id → 标题/染色；随分桶缓存，卡片渲染不再逐帧查标签表）。
    label_chips: HashMap<i64, (SharedString, Hsla)>,
}

/// 矩阵四象限缓存（P7）：键 = 视图任务 Rc + 今天日界；含格内行高。
struct MatrixCache {
    indices: std::rc::Rc<Vec<usize>>,
    today_end: i64,
    /// 四象限下标（Rc：render 每帧只克隆指针，不复制下标数组）。
    quadrants: [std::rc::Rc<Vec<usize>>; 4],
    sizes: [std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>; 4],
    /// 四象限内容总高（建缓存时一次算好，render 每帧不再遍历累加）。
    heights: [f32; 4],
}

/// 日历按日索引缓存（P2）：键 = 视图任务 Rc + 日期口径；月/周/年/议程共用。
struct CalendarIndex {
    indices: std::rc::Rc<Vec<usize>>,
    field: CalendarDateField,
    by_day: HashMap<String, Vec<usize>>,
}

/// 日历右栏派生缓存：键 = 任务 Rc（持有引用防地址复用）+ 档位 + 范围首日 + 口径 + 今天。
struct CalendarPanelCache {
    indices: std::rc::Rc<Vec<usize>>,
    sub_mode: CalendarSubMode,
    range_start: i64,
    field: CalendarDateField,
    today: i64,
    rows: std::rc::Rc<Vec<CalendarPanelRow>>,
    sizes: std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    total: usize,
    title: String,
    /// 右栏内容总高（建缓存时一次算好，render 每帧不再累加）。
    content_height: f32,
}

/// 日历右栏行模型：月份小节 / 日分组头 / 任务行（存任务下标，不克隆任务）。
enum CalendarPanelRow {
    Month(i64),
    Day {
        day: i64,
        count: usize,
    },
    Task {
        index: usize,
        time: Option<SharedString>,
    },
}

struct KanbanDrag {
    task_id: i64,
    title: String,
    group_by: kanban_group::GroupBy,
    /// 起拖卡片所在列的编组键（同列落点判定用）。
    column: String,
}

/// 时间轴块拖拽载荷：块体 = 移动（起点/换日），底部热区 = 改时长。
#[derive(Clone, Copy, PartialEq, Eq)]
enum TimelineDragKind {
    Move,
    Resize,
}

#[derive(Clone, Copy)]
struct TimelineDrag {
    task_id: i64,
    kind: TimelineDragKind,
}

/// 拖拽浮层（GPUI 要求 Entity<impl Render>）。
struct TimelineDragGhost;

/// 吸附后的落点预览（松手前不落库；只画目标列上的虚线块）。
#[derive(Clone, PartialEq)]
struct TimelinePreview {
    task_id: i64,
    day_index: i64,
    start_ms: i64,
    duration_min: i64,
    title: String,
    done: bool,
    color: Hsla,
}

impl Render for TimelineDragGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        div()
            .w(px(64.))
            .h(px(18.))
            .rounded(px(4.))
            .bg(p.accent.opacity(0.55))
    }
}

impl Render for CalendarDragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        div()
            .px(px(SPACE_SM))
            .py(px(2.))
            .rounded(px(crate::theme::radius_control()))
            .bg(p.accent)
            .text_color(p.on_accent)
            .text_size(crate::theme::font(FONT_XS))
            .child(self.title.clone())
    }
}

impl Page {
    const ALL: [Page; 5] = [
        Page::Todo,
        Page::Stats,
        Page::Trash,
        Page::Settings,
        Page::About,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Checking,
    Unlock,
    Ready,
    BootFailed,
}

/// 折叠侧栏（rail）常驻入口的动作。
#[derive(Clone, Copy)]
enum RailAction {
    Expand,
    Trash,
    Stats,
    Review,
}

/// 确认对话框的动作（删除任务 / 彻底删除回收站条目 / 清空回收站）。
#[derive(Debug, Clone, Copy)]
enum ConfirmKind {
    DeleteTask(i64),
    DeleteProject(i64),
    /// 批量删除当前多选集合。
    DeleteSelected,
    Purge(i64),
    PurgeAll,
    /// 清空回收站第二段（第一段只读后果，倒计时走完才可进入）。
    PurgeAllFinal,
    /// 批量彻底删除回收站选中集合。
    PurgeSelected,
    /// 清理已过保留期的回收站条目。
    PurgeExpired,
    /// 清理过期第二段。
    PurgeExpiredFinal,
    /// 恢复回收站单条（可逆操作：确认钮用主题色）。
    RestoreTrash(i64),
    /// 恢复回收站选中集合。
    RestoreTrashSelected,
}

#[derive(Debug, Clone)]
struct Confirm {
    title: &'static str,
    message: String,
    label: &'static str,
    kind: ConfirmKind,
    /// 强制冷静期（秒）：倒计时走完前确认钮禁用，强制阅读后果。
    hold_seconds: u8,
    /// 确认钮是否为破坏性红色（恢复等可逆操作走主题色）。
    danger: bool,
}

/// 项目编辑弹层状态（Tauri 项目编辑对话框同字段：名称 / 颜色 / 上级 / 回顾节奏）。
#[derive(Clone)]
struct EditProjectState {
    id: i64,
    hex_color: String,
    parent_uuid: Option<String>,
    review_days: i64,
    error: Option<String>,
    busy: bool,
}

/// 项目颜色预设（与 Tauri `PRESET_10` 逐字一致）。
const PROJECT_COLORS: [&str; 10] = logic::PROJECT_PRESET_COLORS;

/// 项目回顾节奏档（天；0 = 关闭）。五档与 Tauri `REVIEW_INTERVAL_PRESETS` 同集。
const REVIEW_CHOICES: [(i64, &str); 5] = [
    (0, "关闭"),
    (1, "每天"),
    (7, "每周"),
    (14, "每两周"),
    (30, "每月"),
];

#[derive(Default, Clone)]
struct StatsData {
    total: i64,
    /// 今日已完成条数（done_at 本地日 = 今天）。
    today_done: i64,
    /// 今日待办任务的预计时长合计（分钟）。
    today_planned_minutes: i64,
    undone: i64,
    done: i64,
    today: i64,
    week: i64,
    favorite: i64,
    overdue: i64,
    projects: i64,
    daily_created: Vec<(String, i64)>,
    daily_done: Vec<(String, i64)>,
    project_rows: Vec<(String, Hsla, i64, i64)>,
    priority_counts: [i64; 6],
}

/// 撤销条内容：列表软删（撤销 = 恢复）与回收站彻底删除（5 秒后才落库，
/// 撤销 = 取消提交）共用同一条单槽位窗口，对齐 Tauri `useUndoableDeleteAction`。
#[derive(Clone)]
enum UndoKind {
    RestoreTask {
        id: i64,
        title: String,
    },
    Purge {
        ids: Vec<i64>,
        all: bool,
        label: String,
    },
    /// 批量字段改动：撤销 = 把选中任务写回原字段值。
    BatchRestoreFields {
        patches: Vec<(i64, TodoTaskUpdateInput)>,
        label: String,
        /// 批量完成重复任务派生的下一期：撤销时一并软删（Tauri `clones` 同口径）。
        next_instances: Vec<i64>,
    },
    /// 批量软删：撤销 = 逐条恢复。
    BatchRestoreDeleted {
        ids: Vec<i64>,
    },
    /// 完成/取消完成：撤销 = 写回原 done/done_at；完成重复任务时生成的下一期一并软删。
    ToggleDone {
        id: i64,
        prev_done: i32,
        prev_done_at: Option<i64>,
        next_instance: Option<i64>,
    },
    /// 批量标签：撤销 = 恢复每个任务原来的挂载状态（true = 原来已挂）。
    BatchLabels {
        label_id: i64,
        label: String,
        restores: Vec<(i64, bool)>,
    },
}

#[derive(Clone)]
struct UndoEntry {
    kind: UndoKind,
    token: u64,
}

/// 撤销条退场窗：保留卡面文案快照做 120ms 右滑淡出；`seq` 防旧定时器误清。
#[derive(Clone)]
struct UndoExit {
    entry: UndoEntry,
    at: std::time::Instant,
    seq: u64,
}

/// 根级日期选择器本次要写回的目标（任务截止日期 / 任务提醒时间）。
#[derive(Clone, Copy)]
enum PickerTarget {
    TaskDue(i64),
    TaskReminder(i64),
    /// 快速添加自定义截止日期。
    QuickAddDue,
    /// 快速添加自定义提醒。
    QuickAddReminder,
    /// 新建抽屉自定义提醒。
    CreateReminder,
}

/// 标题栏同步徽标（Tauri `sync-status-button` 同口径）：
/// 成功后显示对勾并驻留 1.8s，失败红点常驻到下一次成功。
#[derive(Clone)]
enum SyncBadge {
    Success,
    Error(SharedString),
}

/// 列表查询签名（R90）：视图/筛选/排序/关键词任一变化都会把列表滚回顶部；
/// 数据刷新（完成/删除/同步）签名不变，保留当前滚动位置。
#[derive(Clone, PartialEq, Eq)]
struct ListQuerySig {
    selection: Selection,
    active_filter: Option<i64>,
    status_filter: u8,
    priority_filter: Option<i32>,
    label_filter: Option<i64>,
    logbook_range: logic::LogbookRange,
    logbook_project: logic::LogbookProject,
    sort_key: SortKey,
    sort_dir: SortDir,
    hide_done: bool,
    view_mode: ViewMode,
    keyword: String,
}

pub struct OrbitApp {
    dark: bool,
    theme_mode: String,
    /// 窗口置顶（标题栏第 4 钮；Argus `alwaysOnTop` 同语义，落盘 settings.json）。
    on_top: bool,
    /// 描述悬浮预览（本机偏好；设置页改动经 `TodoPrefsChanged` 即时生效）。
    desc_preview_enabled: bool,
    desc_preview_delay_ms: u64,
    /// 每日容量预算（分钟；None = 未设，只报今日已排量）。
    capacity_minutes: Option<i64>,
    /// 今日条里的容量预算输入（回车/失焦落盘）。
    capacity_input: Entity<InputState>,
    /// 日历右栏空态的「新建任务」请求（下一帧由 render 打开创建抽屉）。
    pending_calendar_create: Option<i64>,
    /// 列表/表格空态「新建任务」请求（下一帧由 render 打开创建抽屉）。
    pending_create: bool,
    /// 关于-开源组件筛选输入与排序方向（名称降序）。
    components_filter: Entity<InputState>,
    components_sort_desc: bool,
    /// 展开详情的开源组件（组件名；None = 全部收起）。
    components_expanded: Option<&'static str>,
    page: Page,
    /// 页面切换序号/方向：驱动 250ms 32px 滑入动画（0 = 不播）。
    page_seq: u64,
    page_dir: f32,
    /// 页面入场时钟：250ms 32px 滑入动画的起点（切页瞬间）。
    page_switched: std::time::Instant,
    /// 切页后尚未有「真正呈现」的帧：首帧 paint 回调置位 `page_presented`，
    /// 下一帧据此把入场时钟重锚到首帧呈现时刻（替代 vendor `is_layout_only`）。
    page_pending: bool,
    /// 本页首帧 paint 探针（零尺寸 canvas 的 paint 回调写入）。
    page_presented: std::rc::Rc<std::cell::Cell<bool>>,
    selection: Selection,
    /// Logbook（已完成视图）时间范围筛选（会话级）。
    logbook_range: logic::LogbookRange,
    /// Logbook 项目筛选（会话级）。
    logbook_project: logic::LogbookProject,
    phase: Phase,
    error: Option<SharedString>,
    service: CoreService,
    db: Option<SqlitePool>,
    snapshot: Option<Snapshot>,
    /// 快照代次：reload 换入新快照时自增，列表派生缓存据此失效。
    snapshot_rev: u64,
    /// 快照任务 id → 下标由 `Snapshot.task_by_id` 单点持有（移除重复 Arc 克隆，
    /// 本地增量补丁可 `Arc::make_mut` 原地维护）。
    preboot: Option<service::Preboot>,
    /// 下一条未完成任务的截止时间（逾期强制重算边界，P15）。
    next_overdue_ms: std::cell::Cell<Option<i64>>,
    /// 逾期代次计数（跨过截止时 +1，作为行缓存键）。
    overdue_gen: std::cell::Cell<u64>,
    /// 快照重拉单飞：在途时后续请求折叠为一次 pending（R14）。
    reload_inflight: bool,
    reload_pending: bool,
    /// 后台全量刷新失败原因（顶部错误条 + 重试；成功后清空）。
    reload_error: Option<SharedString>,
    /// 最近一次快照重拉开始时刻：事件泵据此判定「该写入是否已被快照覆盖」，
    /// 避免写路径显式 reload 与 db-change 事件各拉一整份快照（M2 双跑）。
    last_reload_started: Option<std::time::Instant>,
    /// 列表派生缓存。39k 任务库下每次重绘全量过滤+克隆+排序约 770ms
    /// （debug 实测），任何子视图重绘都会连带父视图重绘，不缓存会把
    /// 光标闪烁变成整核空转。键 = 快照代次 + 选中态 + 偏好 + 关键词 + 折叠集。
    rows_cache: std::cell::RefCell<Option<RowsCache>>,
    /// 项目 id →（标题, 染色）快照映射（按 snapshot_rev 缓存；任务行不再逐行重建）。
    project_map_cache: ProjectMapCache,
    /// 标签 id →（标题, 染色）快照映射（按 snapshot_rev 缓存；行内 O(1)）。
    label_map_cache: LabelMapCache,
    /// 命令面板「最近任务」补全池：snapshot_rev → 按 updated_at 前 5（一次线性扫描）。
    recent_pool_cache: RecentPoolCache,
    /// 保存筛选器条件解析缓存（snapshot_rev 键；JSON 只解析一次）。
    saved_filter_cache: SavedFilterCache,
    /// 侧栏项目树展平缓存（快照/折叠变化才重建）。
    sidebar_tree_cache: SidebarTreeCache,
    /// 项目根 → 自身+全部后代 id（snapshot_rev 键；侧栏每行查 O(1)）。
    project_scope_cache: ProjectScopeCache,
    /// 项目根 → 作用域任务快照下标候选（升序；snapshot_rev 键；投影按需懒算）。
    project_candidates_cache: ProjectCandidatesCache,
    /// 每个项目「含全部后代」的未完成数（N4：侧栏行 O(1) 查，快照代次失效）。
    #[allow(clippy::type_complexity)]
    project_undone_totals: std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, i64>>)>>,
    /// 时间轴按天分组（可见任务 Rc + 范围键；渲染帧零克隆）。
    timeline_cache: TimelineCache,
    /// Logbook 过滤下标单槽缓存（R89：同快照代次/日界/范围/项目 O(1) 命中）。
    logbook_filter_cache: std::cell::RefCell<logic::LogbookFilterCache>,
    /// 到期回顾项目 id 集：键 = (snapshot_rev, 今天零点)。
    review_due_cache: ReviewDueCache,
    /// 快速添加解析用的项目/标签引用（snapshot_rev 键，一次构建）。
    quick_refs_cache: QuickRefsCache,
    /// 快速添加 NLP 解析缓存：键 = (输入, snapshot_rev, 选中态, 分钟桶)。
    quick_parse_cache: QuickParseCache,
    /// 统计卡派生缓存：键 = (snapshot_rev, today_zero)；滚动时不再全量扫 20k。
    stats_cache: std::cell::RefCell<Option<(u64, i64, std::rc::Rc<StatsData>)>>,
    /// 统计逾期计数的下一条截止时刻（P13：只在此刻失效，不再按分钟桶重算）。
    stats_until: std::cell::Cell<Option<i64>>,
    /// 快捷视图计数缓存（MyDay/Planned 需扫全量）：键 = (snapshot_rev, today_zero)。
    quick_counts_cache: std::cell::RefCell<Option<(u64, i64, [i64; 8])>>,
    prefs: Prefs,
    keyword: String,
    search_focused: bool,
    /// 快速添加的手动弹层覆盖（NLP 显式值优先于它们）。
    qa_due: Option<i64>,
    qa_priority: Option<i32>,
    qa_project: Option<i64>,
    qa_reminder: Option<i64>,
    /// 快速添加预览 chips 的逐项取消集合（due/priority/project/label/duration/repeat/reminder）。
    qa_dismissed: HashSet<String>,
    /// 快速添加提交在途锁（防连按 Enter 重复建任务；Tauri `submitLock` 同口径）。
    quick_add_inflight: bool,
    /// 底部悬浮快速添加是否处于鼠标悬停态（驱动 32×32 加号 ↔ 400×32 输入框展开）。
    quick_add_hovered: bool,
    /// 快速添加自身工具栏菜单是否打开（只认自己的菜单，避免详情预览等其它菜单误导展开）。
    quick_add_menu_open: bool,
    selected_task: Option<i64>,
    /// C6：当前打开右键菜单的任务（表格行画 1px 描边，菜单关闭即清）。
    pub(crate) context_row: Option<i64>,
    details_open: bool,
    /// 详情面板宽度（Argus 可拖 248–520；默认 348，落盘 settings.json）。
    details_width: f32,
    /// 详情栏拖拽提交帧标记：`todo_surface` 据此把宽度过渡时长压成 0，
    /// 避免松手后再走 250ms 动画逐帧整页重排（渲染时用后即清）。
    details_snap: bool,
    /// 分隔条调宽预览视图（侧栏 / 详情栏共用）：拖拽期间只重绘它的预览线，
    /// 不 notify 宿主，侧栏 / Chrome / 详情等缓存子视图保持上帧 prepaint。
    resize_guide: Entity<splitter::ResizeGuide>,
    /// 详情分隔条键盘焦点（←/→/Home/End 调宽）。
    details_resize_focus: FocusHandle,
    /// 侧栏展开宽度（150–320；默认 184，落盘 settings.json）。
    sidebar_width: f32,
    /// 侧栏分隔条键盘焦点（←/→/Home/End 调宽）。
    sidebar_resize_focus: FocusHandle,
    /// 项目拖拽落点（悬停项目 id / 意图 / 上下半区）；None = 未拖拽。
    project_drag_hover: Option<ProjectDragHover>,
    /// 未分组虚拟项拖拽落点（悬停项目 id / 上下半区）。
    ungrouped_drag_hover: Option<UngroupedDragHover>,
    /// 项目拖拽起点指针 x（横移阈值判定用）。
    project_drag_origin_x: Option<f32>,
    /// 项目拖拽当前横移量（on_drop 时读取，避免依赖鼠标位置）。
    project_drag_delta_x: f32,
    show_new_project: bool,
    /// 侧栏行内新建项目在途守卫：Enter 与 Blur 同帧触发时只发一次创建。
    new_project_inflight: bool,
    collapsed: HashSet<String>,
    /// 侧栏项目树的折叠集合（项目本地 id）。与列表段头 `collapsed` 分开，
    /// 避免折叠项目把任务列表的派生缓存一起作废。
    collapsed_projects: HashSet<i64>,
    /// 侧栏「已归档」折叠区是否展开（默认收起，与 Tauri 同口径）。
    archived_open: bool,
    /// 项目编辑弹层（None = 关闭）。
    edit_project: Option<EditProjectState>,
    /// 待确认的「取消归档」（Tauri ConfirmPopover 同语义）；None = 无。
    pending_restore_project: Option<i64>,
    /// 工具栏筛选（与 Tauri `task-panel.tsx` 的 status/priority 筛选同语义）：
    /// 状态位掩码：bit0 待处理 / bit1 进行中 / bit2 已完成；0 = 不限（可多选）。
    status_filter: u8,
    /// 优先级筛选（0..=5；None = 不限）。
    priority_filter: Option<i32>,
    /// 标签筛选（标签 id；None = 不限）。来源：全局搜索的标签结果。
    label_filter: Option<i64>,
    /// 关于页当前分类。
    about_tab: AboutTab,
    /// 关于页更新日志展开的版本下标（新版本在前；默认只展开最新一条，可多开）。
    about_changelog_open: HashSet<usize>,
    /// 关于页：检查更新的最近一次结果（None = 尚未检查；不做自动轮询）。
    /// 与「下载并安装」同源：均读 GPUI 独立清单 `latest-gpui.json`，
    /// `Ok(None)` = 清单可达且已最新（Tauri 的 `latest.json` 不参与本壳）。
    update_check: Option<Result<Option<crate::updater::DesktopUpdate>, String>>,
    update_checking: bool,
    /// 最近一次检查更新时间（毫秒；None = 尚未检查）。
    update_checked_at: Option<i64>,
    /// 下载 / 安装更新进行中（禁用按钮，防重复触发）。
    update_downloading: bool,
    /// 下载 / 安装更新的最近一次文案（成功/失败）。
    update_message: Option<String>,
    trash: Vec<TodoTask>,
    trash_retention: i64,
    trash_loaded: bool,
    confirm: Option<Confirm>,
    /// 确认弹层正在播 167ms 退场（结束后才清空 confirm）。
    confirm_leaving: bool,
    /// 确认弹层焦点：打开时移到卡片，Enter 确认 / Esc 取消（键盘可用）。
    confirm_focus: FocusHandle,
    /// 确认弹层打开前的焦点（关闭后归还，P0-4 无障碍）。
    confirm_return_focus: Option<FocusHandle>,
    /// 评论/项目编辑等页内弹层的焦点陷阱容器（同一时刻只开一个）。
    overlay_focus: FocusHandle,
    confirm_was_open: bool,
    /// 确认弹层打开时刻（危险操作冷静期倒计时起点）。
    confirm_started: std::time::Instant,
    /// 确认弹层正文滚动句柄（打开时重置；长删除清单带滚动条）。
    confirm_scroll: ScrollHandle,
    /// 快捷键帮助面板（`?` 呼出）。
    help_open: bool,
    /// 帮助面板正文滚动句柄（打开时重置；条目多时带滚动条）。
    help_scroll: ScrollHandle,
    /// 帮助面板正在播 167ms 退场。
    help_leaving: bool,
    /// 评论弹层正在播 167ms 退场。
    comment_leaving: bool,
    /// 评论弹层上一帧是否打开（关闭后归还根焦点）。
    comment_was_open: bool,
    /// 项目编辑弹层正在播 167ms 退场。
    edit_project_leaving: bool,
    /// 项目编辑弹层上一帧是否打开（关闭后归还根焦点）。
    edit_project_was_open: bool,
    /// 根级对话框共享遮罩（167ms 双向/反向续播；四个根级对话框共用一条时钟）。
    scrim: std::rc::Rc<crate::ui::scrim::ScrimState>,
    /// 四个根级对话框各自的出入场时钟（A29-8：入场未播完即关闭时从当前姿态继续）。
    help_presence: crate::ui::presence::Presence,
    comment_presence: crate::ui::presence::Presence,
    edit_project_presence: crate::ui::presence::Presence,
    confirm_presence: crate::ui::presence::Presence,
    notice: Option<SharedString>,
    /// 搜索防抖代次：旧 timer 醒来发现代次已变就丢弃（避免每键全量重建）。
    search_seq: u64,
    /// 标题栏品牌块 / 动作组上一帧 bounds：搜索框按视口居中并钳在两者之间
    /// （X32-1；`on_prepaint` 每帧写入，下一帧生效）。
    toolbar_brand_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    toolbar_actions_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// Arke 视图选项浮层：是否展开、触发钮上一帧 bounds、入场动画序号、键盘焦点槽位。
    view_options_open: bool,
    view_options_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    view_options_seq: u64,
    view_options_focus: FocusHandle,
    view_options_focus_idx: usize,
    /// 浮层焦点环仅在键盘导航后显示（鼠标打开不抢焦点视觉，Arke 同口径）。
    view_options_keyboard: bool,
    /// 浮层正在播 120ms 退场淡出（Arke `EXIT` 档；结束后卸载）。
    view_options_leaving: bool,
    /// 右下角操作反馈（Argus Toast 栈；独立宿主，ticker 只重绘自身，P14）。
    toast_host: Entity<crate::ui::toast::ToastHost>,
    /// 验收探针：Toast 场景只推一次。
    toast_probed: bool,
    /// 验收探针：0 未开始 / 1 等下一帧 / 2 已发 Tab。
    focus_probe: u8,
    /// 验收探针：批量条 / 确认弹层各只开一次。
    batch_probed: bool,
    confirm_probed: bool,
    /// 截图辅助：`ORBIT_START_PROJECT_EDIT=1` 启动后打开首个项目的编辑弹层，只开一次。
    project_edit_probed: bool,
    /// 键盘光标行（j/k 移动；与详情选中态分开，避免每移一格都拉详情）。
    cursor: Option<i64>,
    /// 主列表虚拟滚动句柄：键盘移动时把选中行滚进视野。
    list_scroll: VirtualListScrollHandle,
    /// 上次同步列表时的查询签名（变化即把列表滚回顶部）。
    list_query_sig: Option<ListQuerySig>,
    /// 侧栏滚动句柄（自绘滚动条与「滚动时让位」共用）。
    sidebar_scroll: ScrollHandle,
    /// 日历议程虚拟滚动句柄。
    agenda_scroll: VirtualListScrollHandle,
    /// 回收站虚拟滚动句柄。
    trash_scroll: VirtualListScrollHandle,
    /// 看板板面横向滚动句柄（Argus 自绘横向滚动条 + 横向滚轮滑行）。
    kanban_scroll: ScrollHandle,
    /// 「关于」页滚动句柄（自绘滚动条 + 滑行）。
    about_scroll: ScrollHandle,
    /// 日历月视图滚动句柄。
    calendar_month_scroll: ScrollHandle,
    /// 日历周视图滚动句柄（承载滚轮翻周 + 低窗口兜底滚动）。
    calendar_week_scroll: ScrollHandle,
    /// 日历年视图滚动句柄（矮窗/大字号下 12 个月块保持可读，不再叠压）。
    calendar_year_scroll: ScrollHandle,
    /// 年视图当前帧是否处于滚动模式：为真时滚轮只滚年网格，不切年。
    calendar_year_scrollable: std::cell::Cell<bool>,
    /// 收起态侧栏图标轨道滚动句柄。
    rail_scroll: ScrollHandle,
    /// 四象限各格虚拟列表滚动句柄。
    matrix_scrolls: [VirtualListScrollHandle; 4],
    /// 多选行 id（x / Ctrl+点击 / Shift+点击区间）；批量工具条据此显隐。
    selected_ids: HashSet<i64>,
    /// 多选区间锚点（最近一次非 Shift 勾选/点击的行；Tauri anchorId 同口径）。
    selection_anchor: Option<i64>,
    /// 上次多选裁剪对应的可见索引集（Rc 身份比较，避免每帧重建 id 集）。
    selection_pruned_for: std::cell::RefCell<Option<std::rc::Rc<Vec<usize>>>>,
    /// 屏幕上可见的撤销条（5 秒后自动收起；历史项仍在 `undo_stack`）。
    undo_delete: Option<UndoEntry>,
    /// 撤销条退场窗快照（120ms 右滑淡出，与 Toast 退场同曲线；期间不可交互）。
    undo_exit: Option<UndoExit>,
    /// 撤销条退场代次：新撤销条 / 新退场都会作废旧清理定时器。
    undo_exit_seq: u64,
    /// 撤销历史（Tauri undo-stack 同口径：30 条 LIFO，软删/批量/顺延/排程共用）。
    undo_stack: logic::UndoStack<UndoEntry>,
    /// 自写事件抑制：乐观补丁写过的任务 id → 记录时刻。db-change 回来时
    /// 同一行的 Update 事件不再触发全量 reload（快照已是真值）；5s 窗口。
    self_events: std::cell::RefCell<HashMap<i64, std::time::Instant>>,
    undo_seq: u64,
    calendar_month: i64,
    calendar_day: Option<i64>,
    /// 日历密度档（月/周/时间轴/年/议程）。
    calendar_sub_mode: CalendarSubMode,
    /// 日历滚轮步进（月/周/年共用 24px 阈值 + 150ms 前后沿节流）。
    calendar_wheel: crate::ui::wheel::WheelPager,
    /// 冷却期尾随结算任务（存在时不再重复调度）。
    calendar_wheel_task: Option<Task<()>>,
    /// 尾随步数的目标视图。
    calendar_wheel_target: CalendarWheelTarget,
    /// 议程档自动定位已处理月份（Tauri `VirtualGroupedList scrollToToday` 一次性语义）。
    agenda_scrolled_month: std::cell::Cell<Option<i64>>,
    /// 日历日期口径（按截止/按开始）；持久化到 settings.json。
    calendar_date_field: CalendarDateField,
    /// 时间轴跨度（1/3/7/14 天，对标 React TIMELINE_SPANS）。
    calendar_span: i64,
    /// 时间轴纵向滚动位置（默认 07:00，切档复用）。
    timeline_scroll: ScrollHandle,
    /// 时间轴可视窗（px 正值，相对网格顶部）：刻度/网格/块按窗裁剪（P3）。
    ///
    /// `Rc<Cell>` 供 prepaint 监听在滚动时扩窗并请求重绘；滚动本身不重跑 render。
    timeline_window: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    /// 布局完成后补一次首屏定位（布局前 `set_offset` 会被按 `max_offset=0` 钳掉）。
    timeline_pending_scroll: std::cell::Cell<bool>,
    /// `ORBIT_START_TIMELINE_SCROLL` 验收钩子只消费一次。
    timeline_scroll_probe: std::cell::Cell<bool>,
    /// 装载期补帧重试次数（上限 8 帧，防止时间轴未挂载时空转）。
    timeline_scroll_retries: std::cell::Cell<u8>,
    /// 时间轴卡片已渲染的次数（补帧定位只在卡片真正上屏后调度）。
    timeline_rendered_gen: std::cell::Cell<u32>,
    /// 已为哪一代渲染调度过补帧定位（防止同一帧重复挂回调）。
    timeline_scroll_scheduled_gen: std::cell::Cell<u32>,
    /// 时间轴拖拽落点预览（松手清空）。
    timeline_preview: Option<TimelinePreview>,
    /// 时间轴拖拽起点（task_id, 指针坐标, 原始起点, 原始时长）。
    timeline_drag_origin: Option<(i64, Point<Pixels>, i64, i64)>,
    focus: FocusHandle,
    password: Entity<InputState>,
    search: Entity<InputState>,
    quick_add: Entity<InputState>,
    new_project: Entity<InputState>,
    /// 项目编辑弹层的名称输入框（常驻 Entity，打开时写值并聚焦）。
    edit_project_title: Entity<InputState>,
    detail_title: Entity<InputState>,
    detail_desc: Entity<TextareaState>,
    /// 全局搜索浮层（首次 Ctrl+K / 菜单打开时创建，关闭时清结果）。
    search_overlay: Option<Entity<SearchOverlay>>,
    stats_view: Entity<StatsPage>,
    settings_view: Entity<SettingsPage>,
    /// 348 内联详情面板（启动成功后才创建：需要可用 pool 与宿主弱引用）。
    detail_view: Option<Entity<DetailDrawer>>,
    /// 完整字段新建抽屉（Ctrl+N / 页签「新建」）。
    create_view: Option<Entity<CreateDrawer>>,
    /// 表格视图（虚拟滚动；数据由宿主 push）。
    table_view: Option<Entity<TableView>>,
    /// 侧栏缓存视图（见 `SidebarView`）：表格滚动 / 页面动画帧直接复用侧栏子树。
    sidebar_view: Option<Entity<sidebar::SidebarView>>,
    /// 壳层缓存视图（见 `ChromeView`）：待办页内容。
    todo_page_view: Option<Entity<chrome::ChromeView>>,
    /// 列表主体（虚拟列表 + 滚动条 + 滚轮滑行）独立缓存视图：滚动帧只重渲列表
    /// 子树，不再连带侧栏/工具条/卡片头/筛选条整页重建（与 `TableView` 同模式）。
    list_body_view: std::cell::OnceCell<Entity<chrome::ChromeView>>,
    /// 看板板面独立缓存视图：滚轮滑行帧只重渲板面，不再连带 OrbitApp 根视图、
    /// 工具条、今日条与待办页外壳逐帧重建。
    kanban_board_view: std::cell::OnceCell<Entity<chrome::ChromeView>>,
    /// 上帧同步给表格的右键行（`context_row` 描边）；表格是 `.cached` 子视图，
    /// 变化时由宿主显式失效，不再靠整树重绘顺带刷新。
    table_context_seen: std::cell::Cell<Option<i64>>,
    /// 表格行模型的数据代次（持有可见下标 Rc 防地址复用；选中态变化不触发 set_data，P6）。
    /// 只存下标不存任务副本：字段 patch 走行内 patch，不再重建整表任务克隆。
    table_indices: Option<std::rc::Rc<Vec<usize>>>,
    /// 表格行模型最近一次同步的（逾期代次, 今日日界）：跨过截止/跨日时补一次
    /// set_data，否则表格的逾期与我的一天标记会停在构建时刻（P2 审计）。
    table_synced: std::cell::Cell<(u64, i64)>,
    /// 看板卡片拖拽悬停落点：（目标卡 id，是否插在其上方）。
    kanban_drop_hint: Option<(i64, bool)>,
    /// 日历右栏分组清单轴点（虚拟列表位置独立于主列表）。
    calendar_panel_scroll: VirtualListScrollHandle,
    /// 已定位过的选中日（仅变更时滚动，避免用户翻动被拖回）。
    calendar_panel_scrolled_day: std::cell::Cell<Option<i64>>,
    /// 右栏分组清单缓存（避免每帧全量扫任务，P2）。
    calendar_panel_cache: std::cell::RefCell<Option<CalendarPanelCache>>,
    /// 议程档行模型缓存（键 = 任务 Rc + 月份 + 日期口径；含虚拟列表行高）。
    agenda_cache: std::cell::RefCell<Option<AgendaCache>>,
    /// 看板分桶缓存（P7：按视图任务 Rc + 分组档命中，不逐帧 O(N) 分桶）。
    kanban_cache: std::cell::RefCell<Option<KanbanCache>>,
    /// 看板列纵向滚动句柄（键 = 列 key；每帧按当前列定义剪枝）。
    // bounded: 上界 = 当前看板列定义数（每帧按 defs 剪枝淘汰）
    kanban_column_scrolls: std::cell::RefCell<HashMap<String, ScrollHandle>>,
    /// 矩阵四象限缓存（P7：按视图任务 Rc + 日界命中）。
    matrix_cache: std::cell::RefCell<Option<MatrixCache>>,
    /// 日历按日索引缓存（P2：月/周/年/议程共用，按 Rc + 日期口径失效）。
    calendar_index: std::cell::RefCell<Option<CalendarIndex>>,
    /// 年视图农历初一标记缓存（366 次农历换算只在年份变化时跑一次）。
    year_lunar_cache: YearLunarCache,
    /// 回收站渲染缓存代次（refresh/彻底删除后自增）。
    trash_gen: u64,
    /// 回收站行模型 + 行高（按代次缓存，渲染不再每帧克隆整表/建 sizes）。
    trash_cache: TrashCache,
    /// 待提交的项目删除（原记录、原索引、撤销序号；5 秒窗口，A9）。
    pending_project_delete: Option<(TodoProject, usize, u64)>,
    /// 待提交的标签删除（原记录、原索引、撤销序号；5 秒窗口，A9）。
    pending_label_delete: Option<(orbit_core::models::business::TodoLabel, usize, u64)>,
    /// 实体删除递增序号（撤销窗之间互斥）。
    delete_entity_seq: u64,
    /// 「规划今天」弹层（core day_planner 预览 + 勾选应用）。
    plan_day_view: Option<Entity<PlanDayDialog>>,
    /// 标签管理弹层。
    label_manager_view: Option<Entity<LabelManager>>,
    /// 保存筛选器弹层。
    saved_filter_view: Option<Entity<SavedFilterDialog>>,
    /// 当前生效的保存筛选器（id / 名称 / 解析后的条件；侧栏应用）。
    active_filter: Option<(i64, String, std::rc::Rc<logic::SavedFilterConditions>)>,
    /// 侧栏筛选器行内删除确认（None = 无）。
    filter_delete_confirm: Option<i64>,
    /// 行拖拽悬停位置（目标行 id, 是否落在上半区）；未拖拽 = None。
    drag_hover: Option<(i64, bool)>,
    /// R4 FLIP：拖拽落位后各任务行的滑行状态（Argus `Flips`，中断可续播）。
    flip: crate::ui::flip::Flips,
    /// FLIP 动画代次（作为 with_animation 的 key 一部分，重启同一行的动画）。
    flip_generation: std::cell::Cell<u64>,
    /// 视图模式切换代次（列表/表格/看板/日历/矩阵内容区揭示动画 key）。
    view_switch_seq: u64,
    /// 视图切换方向（目标视图在 `ViewMode::ALL` 中更靠后 = Forward）。
    view_switch_dir: motion::MotionDirection,
    /// 日历期间切换方向：0 = 初始/今天（沿用淡入落位），±1 = 前/后期间横向滑入。
    calendar_reveal_dir: f32,
    /// 日历密度档（月/周/时间轴/年/议程）切换代次：内容区播一次 `switch_reveal`
    /// 轻过渡（R74：原先子模式切换完全即时，分段钮在滑、内容却硬切）。
    calendar_mode_seq: u64,
    /// 最近一次完成的单条任务（id, 时刻, 递增序号）：用于完成行闪底与勾选弹跳。
    recent_completion: Option<(i64, std::time::Instant, u64)>,
    completion_seq: u64,
    /// drop 时的行 Y 快照；下一次 reload 落地后据此计算 FLIP 偏移。
    pending_flip: Option<HashMap<i64, f32>>,
    /// 项目行 FLIP：与任务行同原语、独立坐标系（侧栏树每行 30）。
    project_flip: crate::ui::flip::Flips,
    project_flip_generation: u64,
    pending_project_flip: Option<HashMap<i64, f32>>,
    /// 回收站多选集合与 Shift 区间锚点。
    trash_selected: HashSet<i64>,
    trash_anchor: Option<i64>,
    /// 几何探针只打印一次（`ORBIT_GEOMETRY_PROBE=1` 时）。
    geometry_probed: bool,
    /// `present-probe` 特性下收集 GPUI foreground journal 的平台呈现耗时。
    #[cfg(feature = "present-probe")]
    present_collector: Option<::gpui::profiler::journal::ForegroundJournalCollector>,
    /// 截图辅助：`ORBIT_START_MENU=more` 启动后打开页签「⋯」菜单，只开一次。
    menu_probed: bool,
    /// 截图辅助：`ORBIT_START_TASK_MENU=1` 启动后打开首条任务右键菜单（F3 档位）。
    task_menu_probed: bool,
    /// 截图辅助：`ORBIT_START_TOOLTIP=1` 启动后展示一次 Argus 提示浮层。
    tooltip_probed: bool,
    /// 根级日期/时间选择器（任务截止日期、任务提醒共用）。
    date_picker: Entity<DatePicker>,
    picker_target: Option<PickerTarget>,
    /// 右键「添加评论」的弹层：目标任务 + 多行输入。
    comment_target: Option<i64>,
    comment_input: Entity<TextareaState>,
    /// 评论保存在途守卫（退场窗内防重复提交；按钮同步显示在途态）。
    comment_saving: bool,
    /// 评论表单内联校验/保存错误（输入变化即清除）。
    comment_error: Option<SharedString>,
    /// 周回顾弹层。
    review_view: Option<Entity<ReviewCenter>>,
    /// 分诊弹层。
    triage_view: Option<Entity<TriageDialog>>,
    /// 任务级周回顾向导（逾期/无日期/停滞三步）。
    weekly_review_view: Option<Entity<WeeklyReviewDialog>>,
    /// 命令面板（Ctrl+K）。
    command_view: Option<Entity<CommandPalette>>,
    stats_loaded: bool,
    settings_loaded: bool,
    /// 根级 Argus 规格菜单宿主（独立 overlay，避免菜单 hover 重渲整页）。
    menu_host: Entity<MenuHost>,
    select_host: Entity<SelectHost>,
    /// 根级 Argus 规格提示宿主（500ms 延迟，独立 overlay）。
    tooltip_host: Entity<TooltipHost>,
    /// 是否已配置云同步（标题栏云朵指示；启动后异步读取）。
    sync_configured: bool,
    /// 上次同步完成时间（墙钟毫秒；标题栏 tooltip）。
    sync_last_at: Option<i64>,
    /// 自动同步下次预计时间（墙钟毫秒；未开启自动同步为 None）。
    sync_next_at: Option<i64>,
    /// 自动同步开关（tooltip 文案区分「未开启」）。
    sync_auto: bool,
    /// 自动同步间隔（分钟；成功后本地推算下次时间）。
    sync_interval_min: i64,
    /// 手动同步是否在途（标题栏按钮进入「同步中」态；完成后刷新）。
    syncing: bool,
    /// 手动同步当前阶段文案（core `SyncProgress::display_text`，标题栏 tooltip）；
    /// 首同步无账本时即「正在做全量比对…」，完成后清空。
    sync_progress_text: Option<SharedString>,
    /// 标题栏同步徽标：成功后 1.8s 对勾、失败红点常驻到下次成功。
    sync_badge: Option<SyncBadge>,
    /// 徽标代次：1.8s 自动清除只对最后一次成功生效。
    sync_badge_seq: u64,
    /// 退出流程已启动（退出前同步中；重复退出请求忽略）。
    quitting: bool,
    /// 本会话最近打开过的任务 id（命令面板「最近任务」，最多 5 条）。
    recent_task_ids: Vec<i64>,
    /// 本地库是否 SQLCipher 加密（缓存，避免状态栏每帧 stat 主密码文件）。
    encrypted: bool,
    _subs: Vec<Subscription>,
}

/// 议程（日历密度档）虚拟列表行：日头 30 / 任务行 44。
///
/// R15：月议程不再一次构建全量 Element，只渲染可见窗口；行数据在进入
/// 虚拟列表前扁平化（日期分组、排序仍在构建时完成）。任务行只存缓存
/// 下标 + 行尾时刻，元信息（标签/提醒/描述/逾期）在渲染时按快照借用。
enum AgendaRow {
    Header {
        /// 该日零点毫秒（日期头文案 / 休班徽标按日键查快照 holidays）。
        day: i64,
        count: usize,
    },
    Task {
        /// 任务在缓存 `tasks` 中的下标（行渲染借用全量字段，不复制）。
        task_index: usize,
        time: String,
    },
}

/// 议程档派生缓存：键 = 任务 Rc + 月份 + 日期口径（含行高与总数）。
struct AgendaCache {
    indices: std::rc::Rc<Vec<usize>>,
    month: i64,
    field: CalendarDateField,
    rows: std::rc::Rc<Vec<AgendaRow>>,
    sizes: std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    total: usize,
    /// 列表内容总高（滚动条 content；构建时一次算好）。
    content_height: f32,
}

/// 项目映射缓存：snapshot_rev + 共享映射（任务行/日历行 O(1) 查询）。
type ProjectMapCache =
    std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, (SharedString, Hsla)>>)>>;
/// 时间轴按天分组缓存：键 =（可见任务下标 Rc 身份, 范围首日, 天数）。
///
/// 时间轴档每帧都会重绘；分组只存快照下标 + 时段块，渲染时按快照借任务，
/// 不再克隆任务本体。
type TimelineCache = std::cell::RefCell<
    Option<(
        std::rc::Rc<Vec<usize>>,
        i64,
        i64,
        std::rc::Rc<HashMap<i64, Vec<(usize, logic::TaskTimeBlock)>>>,
    )>,
>;

/// 标签映射缓存：snapshot_rev + 共享映射（行内标签 O(1)，不再逐行线性扫标签表）。
type LabelMapCache =
    std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, (SharedString, Hsla)>>)>>;

/// 保存筛选器缓存条目：条件解析后共享一份 Rc，侧栏逐行克隆不再深拷贝条件。
type SavedFilterEntry = (
    i64,
    String,
    Option<std::rc::Rc<logic::SavedFilterConditions>>,
);

/// 侧栏/快速添加/统计的派生缓存类型（键 + 共享只读数据）。
type SavedFilterCache = std::cell::RefCell<Option<(u64, std::rc::Rc<Vec<SavedFilterEntry>>)>>;
type ProjectScopeCache =
    std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, std::rc::Rc<HashSet<i64>>>>)>>;
type ProjectCandidatesCache =
    std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, std::rc::Rc<Vec<usize>>>>)>>;
type ReviewDueCache = std::cell::RefCell<Option<(u64, i64, std::rc::Rc<HashSet<i64>>)>>;
type QuickRefsCache = std::cell::RefCell<
    Option<(
        u64,
        std::rc::Rc<(Vec<quick_add::ProjectRef>, Vec<quick_add::LabelRef>)>,
    )>,
>;
type QuickParseCache = std::cell::RefCell<
    Option<(
        String,
        u64,
        Selection,
        i64,
        std::rc::Rc<quick_add::ParsedQuickInput>,
    )>,
>;
type YearLunarCache = std::cell::RefCell<Option<(i32, std::rc::Rc<HashMap<String, bool>>)>>;
/// 侧栏项目树展平行：(project, depth, has_children, expanded)；键 = 快照 + 折叠集。
type SidebarTreeCache = std::cell::RefCell<
    Option<(
        u64,
        HashSet<i64>,
        std::rc::Rc<Vec<(TodoProject, usize, bool, bool)>>,
    )>,
>;
type TrashCache = std::cell::RefCell<
    Option<(
        u64,
        std::rc::Rc<Vec<orbit_core::models::business::TodoTask>>,
        std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    )>,
>;

/// 命令面板最近任务补全池：snapshot_rev +（id, 标题）前 5。
type RecentPoolCache = std::cell::RefCell<Option<(u64, Vec<(i64, String)>)>>;

/// 键盘/批量导航索引（随行缓存一次构建）：任务 id → 任务序号 / 行号。
///
/// 此前 j/k、Home/End、Shift 区间与批量撤销快照都各做一次全表 `find`，
/// 5 万任务下每次按键 O(N) 并克隆整份 id Vec（P1/P10）。
struct NavIndex {
    ids: Vec<i64>,
    order: std::collections::HashMap<i64, usize>,
    row: std::collections::HashMap<i64, usize>,
}

/// 列表派生缓存项（见 `OrbitApp::rows_cache`）。
struct RowsCache {
    snapshot_rev: u64,
    selection: Selection,
    logbook_range: logic::LogbookRange,
    logbook_project: logic::LogbookProject,
    /// 只影响行构建的偏好子集（hide_done / sort_key / 方向 / 视图模式）：侧栏宽、
    /// 表格列宽、看板分组等变化不再连带重跑 50k 过滤+排序。`view_mode` 纳入是因为
    /// 普通列表双行行高（`list_row_height`）与表格/Logbook（`row_height`）不同，
    /// 切视图必须让行高数组 `sizes` 随之失效。
    rows_key: (bool, SortKey, SortDir, ViewMode),
    keyword: String,
    collapsed: HashSet<String>,
    today_zero: i64,
    /// 逾期代次：仅在跨过下一条截止时间时自增（P15；取代每分钟强制重算）。
    overdue_gen: u64,
    /// 当前生效的保存筛选器（id + 条件；None = 无）。
    active_filter: Option<(i64, std::rc::Rc<logic::SavedFilterConditions>)>,
    status_filter: u8,
    priority_filter: Option<i32>,
    label_filter: Option<i64>,
    rows: std::rc::Rc<Vec<ListRow>>,
    /// 可见任务在快照 `tasks` 里的有序下标（行模型与全部视图共用；任务本体不复制）。
    indices: std::rc::Rc<Vec<usize>>,
    /// 行高数组（v_virtual_list 需要 Rc<Vec<Size>>；随行缓存一次构建）。
    sizes: std::rc::Rc<Vec<Size<Pixels>>>,
    /// 列表内容总高（滚动条 content 与虚拟列表共用；不再每帧求和）。
    content_height: f32,
    /// 任务行计数与已完成数（卡片头每帧读取，不再折叠全量行）。
    task_count: i64,
    done_count: i64,
    /// Logbook 摘要（仅 Done 视图构建行缓存时计算一次；筛选条每帧 O(1) 读取）。
    logbook_summary: logic::LogbookSummary,
    /// 导航索引（首次键盘/批量操作时构建，随本缓存换代回收）。
    nav: std::cell::RefCell<Option<std::rc::Rc<NavIndex>>>,
}

/// 验收/截图环境变量（`ORBIT_START_*` / `ORBIT_GEOMETRY_PROBE`）启动时读一次。
///
/// 这些闸门位于 `render` 首帧分支：生产环境变量缺失时闸门恒成立，若每帧直接
/// `std::env::var` 等于每帧 7–8 次加锁 + 分配（18x P15）。
struct ProbeEnv {
    geometry: bool,
    toast: bool,
    focus: bool,
    batch: bool,
    confirm: bool,
    project_edit: bool,
    task_menu: bool,
    menu_more: bool,
    tooltip: bool,
    #[cfg(feature = "present-probe")]
    frame_trace: bool,
}

fn probe_env() -> &'static ProbeEnv {
    static PROBE_ENV: std::sync::OnceLock<ProbeEnv> = std::sync::OnceLock::new();
    PROBE_ENV.get_or_init(|| ProbeEnv {
        geometry: std::env::var_os("ORBIT_GEOMETRY_PROBE").is_some(),
        toast: std::env::var("ORBIT_START_TOAST").is_ok_and(|value| value == "1"),
        focus: std::env::var("ORBIT_START_FOCUS").is_ok_and(|value| value == "1"),
        batch: std::env::var("ORBIT_START_BATCH").is_ok_and(|value| value == "1"),
        confirm: std::env::var("ORBIT_START_CONFIRM").is_ok_and(|value| value == "1"),
        project_edit: std::env::var("ORBIT_START_PROJECT_EDIT").is_ok_and(|value| value == "1"),
        task_menu: std::env::var("ORBIT_START_TASK_MENU").is_ok_and(|value| value == "1"),
        menu_more: std::env::var("ORBIT_START_MENU").is_ok_and(|value| value == "more"),
        tooltip: std::env::var_os("ORBIT_START_TOOLTIP").is_some(),
        #[cfg(feature = "present-probe")]
        frame_trace: std::env::var_os("ORBIT_FRAME_TRACE").is_some(),
    })
}

impl OrbitApp {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        service: CoreService,
        preboot: Option<service::Preboot>,
    ) -> Self {
        let settings = settings::load();
        theme::set_reduced_motion_override(settings.reduce_motion);
        let density = match std::env::var("ORBIT_START_DENSITY").ok().as_deref() {
            Some("compact") => theme::Density::Compact,
            Some("spacious") => theme::Density::Spacious,
            Some("standard") => theme::Density::Standard,
            _ => settings.density,
        };
        theme::set_density(density);
        // 主题只由主题模式决定：浅色用飞书色板，深色用 Linear 色板。
        let dark = settings::initial_dark_for(&settings).unwrap_or_else(|| {
            matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
        });
        // 截图/验收辅助：ORBIT_START_FONT_SIZE=0..4 直接以指定字号档启动（高 DPI 矩阵）。
        let font_level = std::env::var("ORBIT_START_FONT_SIZE")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(settings.font_size_level)
            .min(4);
        theme::set_font_scale(crate::settings::Settings::font_scale_for_level(font_level));
        // 截图辅助：ORBIT_START_FONT_WEIGHT=0..4 直接以指定字重启动（60 号证据图）。
        let weight_level = std::env::var("ORBIT_START_FONT_WEIGHT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(settings.font_weight_level);
        theme::set_font_weight_level(weight_level);
        theme::set_font_family(settings.font_family.as_deref());
        theme::apply(dark, Some(window), cx);

        let mut prefs = Prefs::from_settings(&settings);
        // 截图/验收辅助：ORBIT_START_VIEW=kanban 直接以指定视图启动
        // （与 ORBIT_START_PAGE / ORBIT_OPAQUE_WINDOW 同族，只读环境变量）。
        if let Ok(view) = std::env::var("ORBIT_START_VIEW") {
            prefs.view_mode = ViewMode::from_key(&view);
        }
        // 截图/验收辅助：ORBIT_START_TABLE_LAYOUT=1 以「自定义列宽 + 隐藏标签列 +
        // 时长列前置」的表格启动（A3 列布局证据）。
        if std::env::var_os("ORBIT_START_TABLE_LAYOUT").is_some() {
            prefs.table_column_widths = Some(vec![140., 80., 70., 92., 60.]);
            prefs.table_column_order = Some(vec![
                "duration".into(),
                "project".into(),
                "start".into(),
                "due".into(),
                "labels".into(),
            ]);
            prefs.table_hidden_columns = Some(vec!["labels".into()]);
        }
        // 截图/验收辅助：ORBIT_START_CAL_MODE=week/timeline/year/agenda 指定日历密度档。
        let calendar_sub_mode = match std::env::var("ORBIT_START_CAL_MODE").as_deref() {
            Ok("week") => CalendarSubMode::Week,
            Ok("timeline") => CalendarSubMode::Timeline,
            Ok("year") => CalendarSubMode::Year,
            Ok("agenda") => CalendarSubMode::Agenda,
            _ => CalendarSubMode::Month,
        };
        // 截图/验收辅助：文档中的新入口直接以目标态启动。
        let about_tab = match std::env::var("ORBIT_START_ABOUT_TAB").as_deref() {
            Ok("changelog") => AboutTab::Changelog,
            Ok("licenses") => AboutTab::Licenses,
            Ok("components") => AboutTab::Components,
            _ => AboutTab::Info,
        };
        let selection = match std::env::var("ORBIT_START_QUICK_VIEW").as_deref() {
            Ok("done") => Selection::QuickView(QuickView::Done),
            // 退出前选中的项目/快捷视图/未分组：重启后回到对应位置（无记录回落全部任务）。
            _ => Selection::from_key(&prefs.last_selection).unwrap_or_default(),
        };
        let archived_open = std::env::var_os("ORBIT_START_ARCHIVED_OPEN").is_some();
        let focus = cx.focus_handle();
        let confirm_focus = cx.focus_handle();
        let overlay_focus = cx.focus_handle();
        let view_options_focus = cx.focus_handle();
        let details_resize_focus = cx.focus_handle();
        let sidebar_resize_focus = cx.focus_handle();
        let resize_guide = cx.new(|_| splitter::ResizeGuide::new());
        let sidebar_width = prefs
            .sidebar_width
            .map(theme::clamp_nav_width)
            .unwrap_or(theme::NAV_WIDTH);
        let details_width_initial = {
            let viewport_width = f32::from(window.viewport_size().width);
            let nav_effective = if prefs.sidebar_collapsed.unwrap_or(viewport_width < 1024.) {
                theme::NAV_RAIL
            } else {
                sidebar_width
            };
            theme::resolve_details_width(settings.details_width, viewport_width, nav_effective)
        };

        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入主密码…")
                .masked(true)
        });
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索任务名称、项目或标签"));
        let quick_add = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("添加任务…支持「明天下午3点 每天 30分钟 #项目 @标签 !3」")
        });
        let new_project = cx.new(|cx| InputState::new(window, cx).placeholder("新项目名称…"));
        let edit_project_title = cx.new(|cx| InputState::new(window, cx).placeholder("项目名称…"));
        let detail_title = cx.new(|cx| InputState::new(window, cx).placeholder("任务标题…"));
        let detail_desc = cx.new(|cx| TextareaState::new(window, cx).placeholder("补充描述…"));
        let date_picker = cx.new(|cx| DatePicker::new(window, cx));
        let timeline_scroll = ScrollHandle::new();
        // A16：时间轴首屏滚到「含今天 → 当前时刻前 1.5h；否则第 7 小时」。
        let startup_hour = {
            let now = Local::now();
            now.hour() as f64 + f64::from(now.minute()) / 60.
        };
        let startup_hours = logic::timeline_initial_offset_hours(
            startup_hour,
            calendar_sub_mode == CalendarSubMode::Timeline,
        );
        // P3：首帧按启动时刻估算可视窗；布局完成后由补帧定位/监听校正。
        let timeline_window =
            std::rc::Rc::new(std::cell::Cell::new(logic::timeline_visible_window(
                startup_hours as f32 * logic::HOUR_PX,
                (f32::from(window.viewport_size().height) - 260.).max(320.),
                24. * logic::HOUR_PX,
                logic::TIMELINE_WINDOW_BUFFER_PX,
            )));
        let comment_input = cx.new(|cx| TextareaState::new(window, cx).placeholder("写点什么…"));
        let capacity_input = cx.new(|cx| InputState::new(window, cx).placeholder("480"));
        if let Some(minutes) = settings.capacity_minutes {
            capacity_input.update(cx, |state, cx| {
                state.set_value(minutes.to_string(), window, cx)
            });
        }

        let stats_view = cx.new(|cx| StatsPage::new(service.handle(), dark, cx));
        let settings_view = cx.new(|cx| SettingsPage::new(service.handle(), dark, window, cx));
        let menu_host = cx.new(|cx| MenuHost::new(window, cx));
        cx.set_global(crate::ui::menu::MenuHostGlobal(menu_host.clone()));
        let select_host = cx.new(|_| SelectHost::new());
        cx.set_global(crate::ui::select::SelectHostGlobal(select_host.clone()));
        let tooltip_host = cx.new(|_| TooltipHost::new());
        cx.set_global(crate::ui::tooltip::TooltipHostGlobal(tooltip_host.clone()));

        let encrypted = service::master_auth_has(&service.data_dir);
        // 截图/验收钩子 `ORBIT_THEME=dark|light` 必须同时覆盖 theme_mode：
        // 否则窗口外观观察者（theme_mode == "system"）在启动后立刻按系统亮暗
        // 覆写回去，dark/light 场景实际都渲染成系统主题（E2E 截图实测）。
        let forced_theme = match std::env::var("ORBIT_THEME").as_deref() {
            Ok("dark") => Some("dark"),
            Ok("light") => Some("light"),
            _ => None,
        };
        let mut this = Self {
            dark,
            theme_mode: forced_theme
                .map(str::to_string)
                .unwrap_or_else(|| settings.theme_mode.clone()),
            on_top: settings.always_on_top,
            desc_preview_enabled: settings.desc_preview_enabled,
            desc_preview_delay_ms: u64::from(settings.desc_preview_delay_ms),
            capacity_minutes: settings.capacity_minutes,
            capacity_input,
            pending_calendar_create: None,
            pending_create: false,
            components_filter: cx.new(|cx| InputState::new(window, cx).placeholder("筛选组件…")),
            components_sort_desc: false,
            // 截图/验收辅助：ORBIT_START_COMPONENT_DETAIL=1 展开首个开源组件详情。
            components_expanded: std::env::var_os("ORBIT_START_COMPONENT_DETAIL")
                .map(|_| "gpui-kit"),
            page: std::env::var("ORBIT_START_PAGE")
                .ok()
                .and_then(|value| match value.as_str() {
                    "stats" => Some(Page::Stats),
                    "trash" => Some(Page::Trash),
                    "settings" => Some(Page::Settings),
                    "about" => Some(Page::About),
                    "todo" => Some(Page::Todo),
                    _ => None,
                })
                .unwrap_or(Page::Todo),
            page_seq: 0,
            page_dir: 1.,
            page_switched: std::time::Instant::now(),
            page_pending: false,
            page_presented: std::rc::Rc::new(std::cell::Cell::new(false)),
            selection,
            logbook_range: logic::LogbookRange::All,
            logbook_project: logic::LogbookProject::All,
            phase: Phase::Checking,
            error: None,
            service,
            db: None,
            snapshot: None,
            snapshot_rev: 0,
            preboot,
            next_overdue_ms: std::cell::Cell::new(None),
            overdue_gen: std::cell::Cell::new(0),
            reload_inflight: false,
            reload_pending: false,
            reload_error: None,
            last_reload_started: None,
            rows_cache: std::cell::RefCell::new(None),
            project_map_cache: std::cell::RefCell::new(None),
            label_map_cache: std::cell::RefCell::new(None),
            recent_pool_cache: std::cell::RefCell::new(None),
            saved_filter_cache: std::cell::RefCell::new(None),
            sidebar_tree_cache: std::cell::RefCell::new(None),
            project_scope_cache: std::cell::RefCell::new(None),
            project_candidates_cache: std::cell::RefCell::new(None),
            project_undone_totals: std::cell::RefCell::new(None),
            timeline_cache: std::cell::RefCell::new(None),
            logbook_filter_cache: std::cell::RefCell::new(logic::LogbookFilterCache::default()),
            review_due_cache: std::cell::RefCell::new(None),
            quick_refs_cache: std::cell::RefCell::new(None),
            quick_parse_cache: std::cell::RefCell::new(None),
            stats_cache: std::cell::RefCell::new(None),
            stats_until: std::cell::Cell::new(None),
            quick_counts_cache: std::cell::RefCell::new(None),
            prefs,
            keyword: String::new(),
            search_focused: false,
            qa_due: None,
            qa_priority: None,
            qa_project: None,
            qa_reminder: None,
            qa_dismissed: HashSet::new(),
            quick_add_inflight: false,
            quick_add_hovered: false,
            quick_add_menu_open: false,
            selected_task: None,
            context_row: None,
            // 任务预览块默认隐藏：点击任务才展开，再次点击同一任务收回。
            details_open: false,
            details_width: details_width_initial,
            details_snap: false,
            resize_guide,
            details_resize_focus,
            sidebar_width,
            sidebar_resize_focus,
            project_drag_hover: None,
            ungrouped_drag_hover: None,
            project_drag_origin_x: None,
            project_drag_delta_x: 0.,
            show_new_project: false,
            new_project_inflight: false,
            collapsed: settings.collapsed_sections.iter().cloned().collect(),
            collapsed_projects: settings.collapsed_projects.iter().copied().collect(),
            archived_open,
            edit_project: None,
            pending_restore_project: None,
            status_filter: 0,
            priority_filter: None,
            label_filter: None,
            about_tab,
            about_changelog_open: HashSet::from([0]),
            update_check: None,
            update_checking: false,
            update_checked_at: None,
            update_downloading: false,
            update_message: None,
            trash: Vec::new(),
            trash_retention: 0,
            trash_loaded: false,
            confirm: None,
            confirm_leaving: false,
            confirm_focus,
            confirm_return_focus: None,
            overlay_focus,
            confirm_was_open: false,
            confirm_started: std::time::Instant::now(),
            confirm_scroll: ScrollHandle::new(),
            help_open: false,
            help_scroll: ScrollHandle::new(),
            help_leaving: false,
            comment_leaving: false,
            comment_was_open: false,
            edit_project_leaving: false,
            edit_project_was_open: false,
            scrim: std::rc::Rc::new(crate::ui::scrim::ScrimState::default()),
            help_presence: crate::ui::presence::Presence::default(),
            comment_presence: crate::ui::presence::Presence::default(),
            edit_project_presence: crate::ui::presence::Presence::default(),
            confirm_presence: crate::ui::presence::Presence::default(),
            notice: None,
            search_seq: 0,
            toolbar_brand_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            toolbar_actions_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            view_options_open: std::env::var_os("ORBIT_START_VIEW_OPTIONS").is_some(),
            view_options_bounds: std::rc::Rc::new(std::cell::Cell::new(None)),
            view_options_seq: 1,
            view_options_focus,
            view_options_focus_idx: 0,
            view_options_keyboard: false,
            view_options_leaving: false,
            toast_host: cx.new(|_| crate::ui::toast::ToastHost::new()),
            toast_probed: false,
            focus_probe: 0,
            batch_probed: false,
            confirm_probed: false,
            project_edit_probed: false,
            cursor: None,
            list_scroll: VirtualListScrollHandle::new(),
            list_query_sig: None,
            sidebar_scroll: ScrollHandle::new(),
            agenda_scroll: VirtualListScrollHandle::new(),
            trash_scroll: VirtualListScrollHandle::new(),
            kanban_scroll: ScrollHandle::new(),
            about_scroll: ScrollHandle::new(),
            calendar_month_scroll: ScrollHandle::new(),
            calendar_week_scroll: ScrollHandle::new(),
            calendar_year_scroll: ScrollHandle::new(),
            calendar_year_scrollable: std::cell::Cell::new(false),
            rail_scroll: ScrollHandle::new(),
            matrix_scrolls: std::array::from_fn(|_| VirtualListScrollHandle::new()),
            selected_ids: HashSet::new(),
            selection_anchor: None,
            selection_pruned_for: std::cell::RefCell::new(None),
            undo_delete: None,
            undo_exit: None,
            undo_exit_seq: 0,
            undo_stack: logic::UndoStack::new(30),
            self_events: std::cell::RefCell::new(HashMap::new()),
            undo_seq: 0,
            calendar_month: month_start(date_utils::start_of_day(Local::now().timestamp_millis())),
            calendar_day: Some(date_utils::start_of_day(Local::now().timestamp_millis())),
            calendar_sub_mode,
            calendar_wheel: crate::ui::wheel::WheelPager::default(),
            calendar_wheel_task: None,
            calendar_wheel_target: CalendarWheelTarget::Month,
            agenda_scrolled_month: std::cell::Cell::new(None),
            calendar_date_field: CalendarDateField::from_key(&settings.calendar_date_field),
            calendar_span: 7,
            timeline_scroll,
            timeline_window,
            timeline_pending_scroll: std::cell::Cell::new(true),
            timeline_scroll_probe: std::cell::Cell::new(false),
            timeline_scroll_retries: std::cell::Cell::new(0),
            timeline_rendered_gen: std::cell::Cell::new(0),
            timeline_scroll_scheduled_gen: std::cell::Cell::new(0),
            timeline_preview: None,
            timeline_drag_origin: None,
            focus,
            password,
            search,
            quick_add,
            new_project,
            edit_project_title,
            detail_title,
            detail_desc,
            search_overlay: None,
            stats_view,
            settings_view,
            detail_view: None,
            create_view: None,
            table_view: None,
            sidebar_view: None,
            todo_page_view: None,
            list_body_view: std::cell::OnceCell::new(),
            kanban_board_view: std::cell::OnceCell::new(),
            table_context_seen: std::cell::Cell::new(None),
            table_indices: None,
            table_synced: std::cell::Cell::new((0, 0)),
            kanban_drop_hint: None,
            calendar_panel_scroll: VirtualListScrollHandle::new(),
            calendar_panel_scrolled_day: std::cell::Cell::new(None),
            calendar_panel_cache: std::cell::RefCell::new(None),
            agenda_cache: std::cell::RefCell::new(None),
            kanban_cache: std::cell::RefCell::new(None),
            kanban_column_scrolls: std::cell::RefCell::new(HashMap::new()),
            matrix_cache: std::cell::RefCell::new(None),
            calendar_index: std::cell::RefCell::new(None),
            year_lunar_cache: std::cell::RefCell::new(None),
            trash_gen: 0,
            trash_cache: std::cell::RefCell::new(None),
            pending_project_delete: None,
            pending_label_delete: None,
            delete_entity_seq: 0,
            plan_day_view: None,
            label_manager_view: None,
            saved_filter_view: None,
            active_filter: None,
            filter_delete_confirm: None,
            drag_hover: None,
            flip: crate::ui::flip::Flips::default(),
            flip_generation: std::cell::Cell::new(0),
            view_switch_seq: 0,
            view_switch_dir: motion::MotionDirection::Forward,
            calendar_reveal_dir: 0.,
            calendar_mode_seq: 0,
            recent_completion: None,
            completion_seq: 0,
            pending_flip: None,
            project_flip: crate::ui::flip::Flips::default(),
            project_flip_generation: 0,
            pending_project_flip: None,
            trash_selected: HashSet::new(),
            trash_anchor: None,
            geometry_probed: false,
            #[cfg(feature = "present-probe")]
            present_collector: std::env::var_os("ORBIT_FRAME_TRACE")
                .map(|_| cx.foreground_journal().collector()),
            menu_probed: false,
            task_menu_probed: false,
            tooltip_probed: false,
            date_picker,
            picker_target: None,
            comment_target: None,
            comment_input,
            comment_saving: false,
            comment_error: None,
            review_view: None,
            triage_view: None,
            weekly_review_view: None,
            command_view: None,
            stats_loaded: false,
            settings_loaded: false,
            sync_configured: false,
            sync_last_at: None,
            sync_next_at: None,
            sync_auto: false,
            sync_interval_min: 0,
            syncing: false,
            sync_progress_text: None,
            sync_badge: None,
            sync_badge_seq: 0,
            quitting: false,
            recent_task_ids: Vec::new(),
            tooltip_host,
            encrypted,
            menu_host,
            select_host,
            _subs: Vec::new(),
        };

        // R84：根级输入（快速添加 / 列表关键词 / 评论 / 编辑项目 / 新建项目 / 详情内联标题与描述等）
        // 处于 IME 组合态时，Esc 只取消候选（unmark），不得触发快速添加重置、清空关键词或
        // 关闭所在弹层/详情。
        let ime_weak = cx.weak_entity();
        let ime_escape = cx.intercept_keystrokes(move |event, window, cx| {
            if event.keystroke.key != "escape" {
                return;
            }
            let consumed = ime_weak
                .update(cx, |this, cx| {
                    let mut hit =
                        crate::ui::field::cancel_input_composition(&this.quick_add, window, cx);
                    hit |= crate::ui::field::cancel_input_composition(&this.search, window, cx);
                    hit |= crate::ui::field::cancel_textarea_composition(
                        &this.comment_input,
                        window,
                        cx,
                    );
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.edit_project_title,
                        window,
                        cx,
                    );
                    hit |=
                        crate::ui::field::cancel_input_composition(&this.new_project, window, cx);
                    hit |=
                        crate::ui::field::cancel_input_composition(&this.detail_title, window, cx);
                    hit |= crate::ui::field::cancel_textarea_composition(
                        &this.detail_desc,
                        window,
                        cx,
                    );
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.capacity_input,
                        window,
                        cx,
                    );
                    hit |= crate::ui::field::cancel_input_composition(
                        &this.components_filter,
                        window,
                        cx,
                    );
                    hit |= crate::ui::field::cancel_input_composition(&this.password, window, cx);
                    hit
                })
                .unwrap_or(false);
            if consumed {
                cx.stop_propagation();
            }
        });
        this._subs.push(ime_escape);

        this._subs.push(cx.subscribe_in(
            &this.comment_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && this.comment_error.take().is_some() {
                    cx.notify();
                }
            },
        ));

        // 每日容量预算：回车或失焦解析（空 = 清除预算）并落盘。
        this._subs.push(cx.subscribe_in(
            &this.capacity_input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                // IME 组合期间的回车属于候选提交，不能当成本地提交动作。
                if matches!(event, InputEvent::PressEnter { .. }) && input.read(cx).is_composing() {
                    return;
                }
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.commit_capacity(window, cx);
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.search,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    // 150ms 防抖：输入过程只更新文本框；旧 timer 按代次丢弃。
                    this.search_seq += 1;
                    let seq = this.search_seq;
                    let value = this.search.read(cx).value().to_string();
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(150))
                            .await;
                        this.update(cx, |this, cx| {
                            if this.search_seq != seq {
                                return;
                            }
                            this.keyword = value;
                            // 关键词也是查询条件：签名变化时 sync_views 把列表滚回顶部；
                            // 表格是独立 Entity，只有它可见时才需要推数据。
                            this.sync_views(cx);
                            cx.notify();
                        })
                        .ok();
                    })
                    .detach();
                }
                InputEvent::Focus => {
                    this.search_focused = true;
                    cx.notify();
                }
                InputEvent::Blur => {
                    this.search_focused = false;
                    cx.notify();
                }
                _ => {}
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.quick_add,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    if !input.read(cx).is_composing() {
                        this.submit_quick_add(window, cx);
                    }
                } else if let InputEvent::Change = event {
                    this.qa_dismissed.clear();
                    cx.notify();
                } else if matches!(event, InputEvent::Focus | InputEvent::Blur) {
                    // 悬浮快速添加的展开判定包含焦点态：聚焦/失焦都要重算一次。
                    cx.notify();
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.password,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. })
                    && !input.read(cx).is_composing()
                {
                    this.attempt_unlock(window, cx);
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.detail_title,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { shift: false, .. })
                    && !input.read(cx).is_composing()
                {
                    this.save_detail(window, cx);
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.edit_project_title,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if let InputEvent::Change = event {
                    // R85：开始修正名称即收起过期校验红条（与新建抽屉同口径）。
                    let cleared = this
                        .edit_project
                        .as_mut()
                        .is_some_and(|edit| edit.error.take().is_some());
                    // 实时 50 字符上限（Tauri 编辑项目 maxLength=50）：超限即钳回。
                    let value = input.read(cx).value().to_string();
                    if value.chars().count() > logic::PROJECT_TITLE_MAX_CHARS {
                        let clamped = logic::clamp_chars(&value, logic::PROJECT_TITLE_MAX_CHARS);
                        input.update(cx, |state, cx| state.set_value(clamped, window, cx));
                    }
                    if cleared {
                        cx.notify();
                    }
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.new_project,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                // Enter / 失焦都提交（Tauri 新建项目同口径；空标题直接忽略）。
                // 组合输入期间的回车只提交候选，不建项目。
                InputEvent::PressEnter { shift: false, .. } if !input.read(cx).is_composing() => {
                    this.create_project(window, cx);
                }
                InputEvent::Blur => {
                    this.create_project(window, cx);
                }
                _ => {}
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.date_picker,
            window,
            |this, _, event: &DatePickerEvent, _window, cx| match event {
                DatePickerEvent::Picked(value) => this.apply_picked_date(*value, cx),
                DatePickerEvent::Closed => {
                    this.picker_target = None;
                    cx.notify();
                }
            },
        ));

        // 全局热键 Alt+Shift+O：热键线程只置请求标记（跨线程安全），
        // 主线程轮询后聚焦快速添加栏（与 Tauri 壳同语义）。
        // 窗口在后台时降频到 2s，避免隐藏期间仍按 5Hz 唤醒 UI（18y P16）；
        // 每轮心跳落盘由 single_instance 内部按 5s 节流。
        let window_active = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            window.is_window_active(),
        ));
        this._subs.push({
            let window_active = window_active.clone();
            cx.observe_window_activation(window, move |_this, window, _cx| {
                window_active.store(
                    window.is_window_active(),
                    std::sync::atomic::Ordering::Relaxed,
                );
            })
        });
        // 首实例心跳仍在 UI 线程每 5s 落盘：保持「UI 主循环停摆 = 心跳停走」
        // 的看门狗语义（频率 0.2Hz，空转成本可忽略）。
        cx.spawn(async move |_this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(5))
                    .await;
                crate::single_instance::heartbeat();
            }
        })
        .detach();
        // 后台事件泵：热键/托盘/提醒/单实例/同步恢复请求在独立 OS 线程按 200ms
        // （窗口后台 2000ms）轮询，仅命中请求时才经无界通道唤醒 UI 线程；
        // 用 `std::thread::sleep` 而非 GPUI 后台定时器（空转不创建调度任务）。
        let (request_tx, mut request_rx) = tokio::sync::mpsc::unbounded_channel::<AppRequest>();
        std::thread::Builder::new()
            .name("orbit-requests".into())
            .spawn(move || {
                loop {
                    let wait = if window_active.load(std::sync::atomic::Ordering::Relaxed) {
                        200
                    } else {
                        2000
                    };
                    std::thread::sleep(std::time::Duration::from_millis(wait));
                    if crate::hotkey::take_request() {
                        let _ = request_tx.send(AppRequest::QuickAdd);
                    }
                    // 非 Windows 的第二个实例经 Unix socket 置位；Windows 侧
                    // 由第二进程直接 SetForegroundWindow，这里恒为 false。
                    if crate::single_instance::take_activate_request() {
                        let _ = request_tx.send(AppRequest::ActivateWindow);
                    }
                    if crate::tray::take_quick_create_request() {
                        // Tauri 托盘「快速添加」聚焦列表行内快加条（`tray.rs`），
                        // 不打开完整新建抽屉；与全局快捷键同一落点。
                        let _ = request_tx.send(AppRequest::QuickAdd);
                    }
                    if let Some(task_id) = crate::reminder::take_open_task_request() {
                        let _ = request_tx.send(AppRequest::OpenTask(task_id));
                    }
                    if let Some(row) = crate::reminder::take_due_toast() {
                        let _ = request_tx.send(AppRequest::DueToast(row));
                    }
                    if crate::scheduler::take_key_mismatch() {
                        let _ = request_tx.send(AppRequest::KeyMismatch);
                    }
                    if crate::tray::take_quit_request() {
                        let _ = request_tx.send(AppRequest::Quit);
                    }
                }
            })
            .ok();
        cx.spawn_in(window, async move |this, cx| {
            while let Some(request) = request_rx.recv().await {
                this.update_in(cx, |this, window, cx| match request {
                    AppRequest::QuickAdd => this.focus_quick_add(window, cx),
                    AppRequest::ActivateWindow => {
                        window.activate_window();
                        cx.notify();
                    }
                    AppRequest::OpenTask(task_id) => this.reveal_task(task_id, window, cx),
                    AppRequest::DueToast(row) => this.show_due_toast(row, window, cx),
                    AppRequest::KeyMismatch => {
                        // 后台同步命中 KeyMismatch：直接落到设置-同步并展开恢复浮层
                        // （Tauri `sync-status-button.tsx` 自动跳转恢复页同语义）。
                        this.switch_page(Page::Settings, cx);
                        this.ensure_settings(cx);
                        let view = this.settings_view.clone();
                        view.update(cx, |page, cx| page.show_sync_recovery(window, cx));
                        this.push_toast(
                            "云同步密钥不匹配：请选择恢复方式",
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                        cx.notify();
                    }
                    AppRequest::Quit => this.request_quit(cx),
                })
                .ok();
            }
        })
        .detach();

        this._subs.push(cx.subscribe_in(
            &this.settings_view,
            window,
            |this, _, event: &SettingsEvent, window, cx| match event {
                SettingsEvent::ThemeModeChanged(mode) => {
                    let mode = match mode.as_str() {
                        "light" => "light",
                        "dark" => "dark",
                        _ => "system",
                    };
                    this.set_theme_mode(mode, window, cx);
                }
                SettingsEvent::FontSizeChanged(level) => {
                    // 设置页走 300ms 去抖写盘，这里按事件携带的档位直接换算，
                    // 不能读文件（可能尚未落盘）。
                    let scale = match level {
                        0 => 12. / 13.,
                        2 => 14. / 13.,
                        3 => 15. / 13.,
                        4 => 16. / 13.,
                        _ => 1.,
                    };
                    theme::set_font_scale(scale);
                    // 重建主题令牌（默认字号/typography）后再刷新页面。
                    theme::apply(this.dark, Some(window), cx);
                    this.settings_view.update(cx, |page, cx| page.refresh(cx));
                    cx.notify();
                }
                SettingsEvent::FontWeightChanged(level) => {
                    theme::set_font_weight_level(u32::from(*level));
                    theme::apply(this.dark, Some(window), cx);
                    this.settings_view.update(cx, |page, cx| page.refresh(cx));
                    cx.notify();
                }
                SettingsEvent::FontFamilyChanged(family) => {
                    theme::set_font_family(family.as_deref());
                    theme::apply(this.dark, Some(window), cx);
                    this.settings_view.update(cx, |page, cx| page.refresh(cx));
                    cx.notify();
                }
                SettingsEvent::ReduceMotionChanged(value) => {
                    theme::set_reduced_motion_override(*value);
                    cx.set_reduce_motion(theme::reduced_motion());
                    cx.notify();
                }
                SettingsEvent::DensityChanged(density) => {
                    theme::set_density(*density);
                    *this.rows_cache.borrow_mut() = None;
                    this.release_task_view_caches();
                    this.sync_views(cx);
                    cx.notify();
                }
                SettingsEvent::DataChanged => {
                    this.encrypted = service::master_auth_has(&this.service.data_dir);
                    this.reload(cx);
                    this.trash_loaded = false;
                }
                SettingsEvent::TodoPrefsChanged => {
                    let prefs = crate::settings::load();
                    this.desc_preview_enabled = prefs.desc_preview_enabled;
                    this.desc_preview_delay_ms = u64::from(prefs.desc_preview_delay_ms);
                    let minutes = logic::default_constant_interval_min(prefs.constant_interval_ms);
                    if let Some(view) = this.create_view.clone() {
                        view.update(cx, |view, cx| {
                            view.apply_constant_interval_default(minutes, cx)
                        });
                    }
                    if let Some(view) = this.detail_view.clone() {
                        let enabled = this.desc_preview_enabled;
                        let delay_ms = this.desc_preview_delay_ms;
                        view.update(cx, |view, cx| {
                            view.apply_constant_interval_default(minutes, cx);
                            view.set_desc_preview(enabled, delay_ms, cx);
                        });
                    }
                    cx.notify();
                }
                SettingsEvent::Closed => {
                    this.refresh_sync_configured(cx);
                    cx.notify();
                }
            },
        ));

        // 系统主题实时跟随：仅在「跟随系统」档生效，显式亮/暗不被系统切换覆盖。
        // 以往只在启动与手动切换时读 window.appearance()，系统切换后必须重启
        // 才生效（P2 打磨项）。
        this._subs
            .push(cx.observe_window_appearance(window, |this, window, cx| {
                // 高对比度档位随系统设置变化时即时换调色板；窗口背景（Opaque/Mica）
                // 在创建时固定，需重启才切换。
                let high_contrast = theme::system_high_contrast();
                if high_contrast != theme::high_contrast() {
                    theme::set_high_contrast(high_contrast);
                    let dark = this.dark;
                    theme::apply(dark, Some(window), cx);
                    this.stats_view.update(cx, |page, cx| {
                        page.set_palette(dark);
                        cx.notify();
                    });
                    cx.notify();
                }
                if this.theme_mode != "system" {
                    return;
                }
                let dark = matches!(
                    window.appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                );
                if dark == this.dark {
                    return;
                }
                this.dark = dark;
                theme::apply(dark, Some(window), cx);
                this.stats_view.update(cx, |page, cx| {
                    page.set_palette(dark);
                    cx.notify();
                });
                cx.notify();
            }));

        // 置顶是窗口级状态，启动即恢复（Argus frontend.rs 启动路径同口径）。
        crate::window_pin::apply(window, this.on_top);
        this
    }

    // ───────────────────────────── 启动 / 解锁 / 刷新 ─────────────────────────────

    pub fn start_boot(&mut self, cx: &mut Context<Self>) {
        self.phase = Phase::Checking;
        self.error = None;
        cx.notify();
        crate::startup_trace("boot_spawn");

        let dir = self.service.data_dir.clone();
        let handle = self.service.handle();
        let preboot = self.preboot.take();
        cx.spawn(async move |this, cx| {
            let result = if let Some(preboot) = preboot {
                match preboot.rx.await {
                    Ok(result) => result,
                    Err(_) => handle
                        .spawn(service::boot_dir(dir))
                        .await
                        .unwrap_or_else(|error| Err(format!("启动任务失败：{error}"))),
                }
            } else {
                handle
                    .spawn(service::boot_dir(dir))
                    .await
                    .unwrap_or_else(|error| Err(format!("启动任务失败：{error}")))
            };
            this.update_in(cx, |this, window, cx| this.apply_boot(result, window, cx))
                .ok();
        })
        .detach();
    }

    fn apply_boot(
        &mut self,
        result: Result<BootOutcome, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::startup_trace("apply_boot_enter");
        match result {
            Ok(BootOutcome::UnlockRequired) => {
                self.phase = Phase::Unlock;
                let handle = self.password.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            Ok(BootOutcome::Ready { pool, snapshot }) => {
                // 上次退出排进 Windows 调度器的计划提醒先清空：运行中由轮询
                // 通道接管，同一提醒不能双弹。WinRT 初始化阻塞，投后台线程。
                crate::scheduled_toast::clear_schedule_on_startup_async();
                // 提醒轮询守护：数据库就绪后启动（幂等；DB 未就绪时不能起，
                // 否则首轮会把「历史遗留跳过」误当成已处理）。
                crate::reminder::start(self.service.handle(), pool.clone());
                self.db = Some(pool.clone());
                self.service.pool = Some(pool.clone());
                // 后台调度器（节假日/回收站 TTL/摘要/定时备份/定时同步）
                // 与「修改后立即同步」监听：引擎/加密服务用进程内单例。
                let deps = crate::scheduler::Deps {
                    pool: pool.clone(),
                    data_dir: self.service.data_dir.clone(),
                    crypto: self.service.sync_crypto(),
                    engine: self.service.sync_engine().ok(),
                };
                crate::scheduler::start(self.service.handle(), deps.clone());
                // 启动 15s 后的空闲维护（Tauri `spawn_idle_maintenance` 同口径）：
                // WAL checkpoint / 附件 GC / 日志 TTL，不跑 VACUUM；失败只告警。
                {
                    let handle = self.service.handle();
                    let maintenance_pool = pool.clone();
                    let maintenance_dir = self.service.data_dir.clone();
                    handle.spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                        match service::db_maintenance_routine(&maintenance_pool, &maintenance_dir)
                            .await
                        {
                            Ok(result) => log::info!(
                                "[maintenance] idle: attachments_cleaned={} log_rows_pruned={}",
                                result.attachments_cleaned,
                                result.log_rows_pruned
                            ),
                            Err(error) => log::warn!("[maintenance] idle failed: {error}"),
                        }
                    });
                }
                // 启动静默恢复会话：用钥匙串缓存的同步密码解锁后，再跑启动同步，
                // 否则 startup_sync 会因未解锁直接跳过（Tauri sync_crypto_restore_session 同口径）。
                {
                    let restore_handle = self.service.handle();
                    let launch = restore_handle.clone();
                    let deps = deps.clone();
                    launch.spawn(async move {
                        if deps.crypto.has_sync_password()
                            && !deps.crypto.is_unlocked()
                            && let Some(password) = crate::keystore::read_cached_sync_password()
                        {
                            match crate::service::sync_crypto_unlock(&deps.crypto, &password) {
                                Ok(()) => {
                                    if let Some(engine) = deps.engine.as_ref() {
                                        engine.set_sync_password(password);
                                    }
                                }
                                Err(error) => {
                                    log::warn!(
                                        "[sync-crypto] 会话恢复失败（缓存密码可能已失效）: {error}"
                                    );
                                    crate::keystore::clear_cached_sync_password();
                                }
                            }
                        }
                        crate::scheduler::startup_sync(restore_handle, deps);
                    });
                }
                crate::scheduler::start_on_change_watcher(self.service.handle(), deps);
                crate::views::date_picker::set_holidays(&snapshot.holidays);
                // 首屏装载即携带索引与逾期边界（与 reload 同口径；漏拷会让首次
                // 勾选/编辑的乐观 patch 失效并触发整表 reload）。
                self.next_overdue_ms.set(snapshot.next_overdue_ms);
                self.snapshot = Some(snapshot);
                self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
                self.phase = Phase::Ready;
                crate::startup_trace("phase_ready");
                // 恢复的选中项目可能已被删除/归档：先校验再建视图。
                self.validate_selection();
                self.ensure_task_views(window, cx);
                // 首屏即把数据推给独立视图（表格虚拟列表）；漏这一步时
                // 以表格视图启动会看到「暂无任务」，直到下一次 sync_views。
                self.sync_views(cx);
                let sync_pool = pool.clone();
                self.start_event_pump(pool, cx);
                let sync_handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let record = sync_handle
                        .spawn(async move { service::sync_config_record(&sync_pool).await })
                        .await
                        .ok()
                        .and_then(|result| result.ok())
                        .flatten();
                    this.update(cx, |this, cx| this.apply_sync_record(record, cx))
                        .ok();
                })
                .detach();
                // `ORBIT_START_PAGE` 直达非待办页时，补一次与点击页签相同的懒加载
                // （否则回收站保留天数/统计页首屏停留在默认值）。
                match self.page {
                    Page::Trash => self.refresh_trash(cx),
                    Page::Stats => self.ensure_stats(cx),
                    Page::Settings => self.ensure_settings(cx),
                    _ => {}
                }
                // 截图/验收辅助：ORBIT_START_DRAWER=create 启动即打开新建抽屉
                // （与 ORBIT_START_PAGE 同族；只读环境变量，生产无感）。
                if std::env::var("ORBIT_START_DRAWER").as_deref() == Ok("create") {
                    self.open_create(window, cx);
                }
                // ORBIT_START_DETAIL=1 启动即打开首条任务的详情面板（验收辅助）。
                if std::env::var("ORBIT_START_DETAIL").as_deref() == Ok("1")
                    && let Some(first) = self
                        .snapshot
                        .as_ref()
                        .and_then(|snapshot| snapshot.tasks.first().map(|task| task.id))
                {
                    self.select_task(first, window, cx);
                }
                // ORBIT_START_PALETTE=1 启动即打开命令面板（验收辅助；
                // 与详情钩子配合可抓到「最近任务」组）。
                if std::env::var("ORBIT_START_PALETTE").as_deref() == Ok("1") {
                    self.ensure_task_views(window, cx);
                    self.open_command_palette(window, cx);
                }
            }
            Err(error) => {
                self.phase = Phase::BootFailed;
                self.error = Some(error.into());
            }
        }
        cx.notify();
    }

    fn attempt_unlock(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let password = self.password.read(cx).value().to_string();
        if password.is_empty() {
            self.error = Some("请输入主密码".into());
            cx.notify();
            return;
        }

        self.phase = Phase::Checking;
        self.error = None;
        cx.notify();

        let dir = self.service.data_dir.clone();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(service::unlock_dir(dir, password))
                .await
                .unwrap_or_else(|error| Err(format!("解锁任务失败：{error}")));
            this.update_in(cx, |this, window, cx| {
                this.password
                    .update(cx, |state, cx| state.set_value("", window, cx));
                let result = result.map(|(pool, snapshot)| BootOutcome::Ready { pool, snapshot });
                this.apply_boot(result, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// 订阅 core 的 db-change 广播，合并 250ms 后重取快照。
    ///
    /// M2 去重：写路径通常已在写完成后显式 `reload` 一次；事件泵若再拉一整份
    /// 20k 快照就是纯浪费。记录批次里最后一个事件到达的时刻，若已有一次
    /// 快照重拉在该时刻之后开始（说明它已看到这次写入），本次事件直接跳过。
    fn start_event_pump(&mut self, _pool: SqlitePool, cx: &mut Context<Self>) {
        let mut receiver = orbit_core::eventbus::EVENT_BUS.subscribe();
        cx.spawn(async move |this, cx| {
            loop {
                if receiver.recv().await.is_err() {
                    break;
                }
                let mut received_at = std::time::Instant::now();
                // GPUI 前台执行器没有 Tokio reactor：`tokio::time::sleep` 会在
                // 「there is no reactor running」处 panic（E2E 首屏快速添加实测
                // 进程 abort）；改用 GPUI 自己的定时器。
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(250))
                    .await;
                let mut events = Vec::new();
                while let Ok(event) = receiver.try_recv() {
                    events.push(event);
                    received_at = std::time::Instant::now();
                }
                this.update(cx, move |this, cx| {
                    let covered = this
                        .last_reload_started
                        .is_some_and(|started| started >= received_at);
                    if covered {
                        return;
                    }
                    // 乐观写自己的 todo_tasks Update 事件不触发全量 reload：
                    // 快照已被同一笔补丁写到真值，避免一次写两次重建派生缓存。
                    let mut needs_reload = false;
                    {
                        let now = std::time::Instant::now();
                        let mut pending = this.self_events.borrow_mut();
                        pending.retain(|_, at| {
                            now.saturating_duration_since(*at) < std::time::Duration::from_secs(5)
                        });
                        for event in &events {
                            // 只有快照装载覆盖的表才需要全量 reload（React
                            // react-query 按表 key 定向失效同口径）；评论与活动
                            // 日志只影响详情/历史区块，不参与快照，写它们不应
                            // 触发 50k 快照重拉。
                            if !SNAPSHOT_EVENT_TABLES.contains(&event.table.as_str()) {
                                continue;
                            }
                            if event.table == "todo_tasks"
                                && event.op == orbit_core::eventbus::events::DbOp::Update
                                && pending.remove(&event.record_id).is_some()
                            {
                                continue;
                            }
                            needs_reload = true;
                        }
                        // 没有任何事件（异常空批）：保守 reload。
                        if events.is_empty() {
                            needs_reload = true;
                        }
                    }
                    if needs_reload {
                        this.reload(cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    // === 视图层（views/*）接线入口 =====================================
    // 独立视图实体通过 WeakEntity<OrbitApp> 回调这些入口；实现一律转调内部
    // 私有方法，保持视图与壳层状态解耦（避免视图直接读写 app 字段）。

    /// 数据写路径成功后刷新快照（等价于 db-change 触发的 reload）。
    pub fn request_reload(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
    }

    /// 关闭瞬态弹层后把键盘焦点归还根节点（恢复根级快捷键）。
    ///
    /// 调用方在弹层自身 `close()` 的 update 内调用；此时不可再读取该弹层
    /// 实体（`page_overlay_open` 会 `read` 正在更新的 CreateDrawer 并 panic），
    /// 因此这里无条件聚焦根节点，由调用方保证没有其它浮层。
    pub fn restore_root_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// 勾选/取消勾选任务（表格、看板、矩阵视图共用）。
    pub fn toggle_task_public(&mut self, id: i64, done: bool, cx: &mut Context<Self>) {
        self.toggle_task(id, done, cx);
    }

    /// 星标收藏切换。
    pub fn set_favorite_public(&mut self, id: i64, value: bool, cx: &mut Context<Self>) {
        self.set_favorite(id, value, cx);
    }

    /// 我的一天加入/移出（表格行尾快捷钮）。
    pub fn toggle_my_day_public(&mut self, id: i64, in_my_day: bool, cx: &mut Context<Self>) {
        self.toggle_my_day(id, in_my_day, cx);
    }

    /// 打开右侧详情面板（Argus 348px 内联面板，与标题栏/行点击同一入口）。
    pub fn open_detail(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.select_task(id, window, cx);
    }

    /// 归还根键盘焦点（弹层/输入框收起后恢复全局快捷键；Tauri 焦点归还同口径）。
    pub fn focus_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// 视图数据同步：把当前筛选后的任务与项目集推给独立视图实体
    /// （表格虚拟列表 / 看板）；快捷视图、搜索、排序变化后都需调用。
    /// 查询条件变化（切快捷视图/项目/筛选器/筛选/排序/隐藏已完成/视图档/关键词）
    /// 时把主列表、表格、看板与四象限滚回顶部：虚拟列表只按内容高度夹取旧偏移，
    /// 短列表会直接停在中底部。数据刷新（完成/删除/同步）签名不变，不打断当前滚动位置。
    fn reset_list_scroll_on_query_change(&mut self, cx: &mut Context<Self>) {
        let sig = ListQuerySig {
            selection: self.selection,
            active_filter: self.active_filter.as_ref().map(|(id, _, _)| *id),
            status_filter: self.status_filter,
            priority_filter: self.priority_filter,
            label_filter: self.label_filter,
            logbook_range: self.logbook_range,
            logbook_project: self.logbook_project,
            sort_key: self.prefs.sort_key,
            sort_dir: self.prefs.effective_sort_dir(),
            hide_done: self.prefs.hide_done,
            view_mode: self.prefs.view_mode,
            keyword: self.keyword.clone(),
        };
        if let Some(previous) = &self.list_query_sig
            && *previous != sig
        {
            self.list_scroll.set_offset(point(px(0.), px(0.)));
            self.kanban_scroll.set_offset(point(px(0.), px(0.)));
            for handle in self.kanban_column_scrolls.borrow().values() {
                handle.set_offset(point(px(0.), px(0.)));
            }
            for handle in &self.matrix_scrolls {
                handle.set_offset(point(px(0.), px(0.)));
            }
            if let Some(view) = self.table_view.clone() {
                view.update(cx, |view, cx| view.reset_scroll(cx));
            }
        }
        self.list_query_sig = Some(sig);
    }

    pub fn sync_views(&mut self, cx: &mut Context<Self>) {
        self.reset_list_scroll_on_query_change(cx);
        // 表格数据只在表格视图可见时构建（列表/看板/日历不需要这份 20k 行模型）。
        if self.prefs.view_mode == ViewMode::Table
            && let Some(view) = self.table_view.clone()
        {
            // 先校验行缓存（key/rev 变化时重建），拿到的可见下标 Rc 作为表格数据代次。
            // 字段 patch 不换下标 Rc，sync_views 只同步选中态，不重建 50k 行模型。
            let _ = self.visible_rows();
            let indices = self.visible_indices_shared();
            let sort_key = self.prefs.sort_key;
            let sort_dir = self.prefs.effective_sort_dir();
            // 跨过逾期边界/跨本地日时也要重建：TableRow 缓存 overdue/提醒已触发/
            // 我的一天等时间派生字段，仅 Rc 判重会让表格停在旧样式。
            let time_synced = (
                self.overdue_gen.get(),
                date_utils::start_of_day(self.now_ms()),
            );
            let refresh_data = !self
                .table_indices
                .as_ref()
                .is_some_and(|cached| std::rc::Rc::ptr_eq(cached, &indices))
                || self.table_synced.get() != time_synced;
            let synced_indices = if refresh_data {
                self.table_indices = Some(indices.clone());
                self.table_synced.set(time_synced);
                Some(indices)
            } else {
                None
            };
            if let Some(snapshot) = self.snapshot.as_ref() {
                let projects = if refresh_data {
                    snapshot.projects.clone()
                } else {
                    Vec::new()
                };
                view.update(cx, |view, cx| {
                    view.set_sort(sort_key, sort_dir, cx);
                    if let Some(indices) = &synced_indices {
                        view.set_data_from_indices(
                            &snapshot.tasks,
                            indices,
                            projects,
                            &snapshot.labels,
                            &snapshot.task_label_index,
                            &snapshot.task_reminders,
                            cx,
                        );
                    }
                    view.set_selection(&self.selected_ids, self.cursor, cx);
                });
            }
        }
    }

    /// 统计页首次进入或数据变更后拉取聚合。
    fn ensure_stats(&mut self, cx: &mut Context<Self>) {
        if self.stats_loaded {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        self.stats_loaded = true;
        // 待办页顶部摘要卡已移到统计页：进入统计页时把快照派生的
        // 今日/逾期/收藏等指标一并注入（core 聚合不含这些列表态语义）。
        let stats = self.stats();
        let summary = SummaryStats {
            today: stats.today,
            done_today: stats
                .daily_done
                .last()
                .map(|(_, count)| *count)
                .unwrap_or(0),
            overdue: stats.overdue,
            total: stats.total,
            undone: stats.undone,
            projects: stats.projects,
            done: stats.done,
            week: stats.week,
            favorite: stats.favorite,
            daily_created: stats.daily_created.clone(),
            daily_done: stats.daily_done.clone(),
        };
        self.stats_view.update(cx, |page, cx| {
            page.set_summary(summary, cx);
            page.set_data_rev(self.snapshot_rev);
            page.refresh(pool, cx);
        });
    }

    /// 设置页首次进入时注入库统计并重新载入磁盘设置。
    fn ensure_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings_loaded {
            return;
        }
        self.settings_loaded = true;
        let (tasks, projects, labels) = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                (
                    snapshot.tasks.len() as i64,
                    snapshot.projects.len() as i64,
                    snapshot.labels.len() as i64,
                )
            })
            .unwrap_or((0, 0, 0));
        self.settings_view.update(cx, |page, cx| {
            page.set_stats(
                DataStats {
                    tasks,
                    projects,
                    labels,
                },
                cx,
            );
            page.refresh(cx);
            if let Some(pool) = self.db.clone() {
                page.set_pool(pool, cx);
                let engine = self.service.sync_engine();
                if let Ok(engine) = engine {
                    page.set_sync_crypto(self.service.sync_crypto(), engine, cx);
                }
            }
        });
    }

    /// 详情实体按需创建（首次选中任务时；启动首帧不再付 InputState 构造）。
    fn ensure_detail_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.detail_view.is_some() {
            return;
        }
        let handle = self.service.handle();
        let weak = cx.entity().downgrade();
        let view = cx.new(|cx| DetailDrawer::new(handle, weak, self.dark, window, cx));
        let enabled = self.desc_preview_enabled;
        let delay_ms = self.desc_preview_delay_ms;
        view.update(cx, |drawer, cx| {
            drawer.set_inline(true, cx);
            drawer.set_desc_preview(enabled, delay_ms, cx);
        });
        self.detail_view = Some(view);
    }

    /// 新建抽屉按需创建（首次点「新建」时）。
    fn ensure_create_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.create_view.is_some() {
            return;
        }
        let handle = self.service.handle();
        let weak = cx.entity().downgrade();
        let view = cx.new(|cx| CreateDrawer::new(handle, weak, self.dark, window, cx));
        self.create_view = Some(view);
    }

    /// 启动成功后只创建表格视图（虚拟滚动；数据由宿主 push）。
    ///
    /// 弹层实体不再随启动批量创建：命令面板/分诊/回顾/筛选器/标签/规划今天各自在
    /// 首次打开时由 `ensure_*` 建，关闭时清空业务数据（P-P2-25）。
    fn ensure_task_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.table_view.is_some() {
            return;
        }
        let weak = cx.entity().downgrade();
        let widths = self.prefs.table_column_widths.clone();
        let order = self.prefs.table_column_order.clone();
        let hidden = self.prefs.table_hidden_columns.clone();
        let view = cx.new(|cx| TableView::new(weak, self.dark, window, cx));
        view.update(cx, |view, cx| {
            view.set_layout(widths.as_deref(), order.as_deref(), hidden.as_deref(), cx)
        });
        self.table_view = Some(view);
    }

    /// 命令面板按需创建（首次 Ctrl+K / 命令入口）。
    fn ensure_command_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<CommandPalette> {
        if let Some(view) = self.command_view.clone() {
            return view;
        }
        let view = cx.new(|cx| CommandPalette::new(window, cx));
        let sub = view.update(cx, |palette, cx| palette.install_input_subscription(cx));
        self._subs.push(sub);
        let exec = cx.subscribe_in(
            &view,
            window,
            |this, _palette, event: &CommandEvent, window, cx| {
                match event {
                    CommandEvent::Execute(command) => this.execute_command(*command, window, cx),
                    CommandEvent::OpenTask(id) => this.reveal_task(*id, window, cx),
                    CommandEvent::Closed => {
                        // 关闭命令面板后把键盘焦点还给根节点：面板打开期间焦点在
                        // 内部输入框，Esc 关闭若不归还，根级快捷键（Ctrl+, / Ctrl+N
                        // / Ctrl+Tab 等）全部失效（E2E 到屏实测）。
                        if this.confirm.is_none() && !this.page_overlay_open(cx) {
                            window.focus(&this.focus, cx);
                        }
                    }
                }
                cx.notify();
            },
        );
        self._subs.push(exec);
        self.command_view = Some(view.clone());
        view
    }

    /// 分诊弹层按需创建（首次打开分诊时）。
    fn ensure_triage_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TriageDialog> {
        if let Some(view) = self.triage_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| TriageDialog::new(handle, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _view, event: &TriageEvent, window, cx| match event {
                TriageEvent::Changed => this.reload(cx),
                // 分诊删除与列表删除同口径：软删已落库，挂 5 秒撤销条（撤销 = 恢复）。
                TriageEvent::Deleted { id, title } => this.arm_undo(*id, title.clone(), cx),
                TriageEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
            },
        );
        self._subs.push(sub);
        self.triage_view = Some(view.clone());
        view
    }

    /// 项目回顾弹层按需创建（首次打开回顾中心时）。
    fn ensure_review_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ReviewCenter> {
        if let Some(view) = self.review_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| ReviewCenter::new(handle, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _view, event: &ReviewEvent, window, cx| match event {
                ReviewEvent::Changed => this.reload(cx),
                ReviewEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
                ReviewEvent::StartReview { id, title } => {
                    this.open_weekly_review_for_project(*id, title.clone(), window, cx)
                }
            },
        );
        self._subs.push(sub);
        self.review_view = Some(view.clone());
        view
    }

    /// 周回顾向导按需创建（首次打开周回顾时）。
    fn ensure_weekly_review_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<WeeklyReviewDialog> {
        if let Some(view) = self.weekly_review_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| WeeklyReviewDialog::new(handle, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _view, event: &WeeklyReviewEvent, window, cx| match event {
                WeeklyReviewEvent::Changed => this.reload(cx),
                WeeklyReviewEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
            },
        );
        self._subs.push(sub);
        self.weekly_review_view = Some(view.clone());
        view
    }

    /// 保存筛选器弹层按需创建（首次打开时）。
    fn ensure_saved_filter_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SavedFilterDialog> {
        if let Some(view) = self.saved_filter_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| SavedFilterDialog::new(handle, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _dialog, event: &SavedFilterEvent, window, cx| match event {
                SavedFilterEvent::Changed => this.reload(cx),
                SavedFilterEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
            },
        );
        self._subs.push(sub);
        self.saved_filter_view = Some(view.clone());
        view
    }

    /// 标签管理弹层按需创建（首次打开时）。
    fn ensure_label_manager_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<LabelManager> {
        if let Some(view) = self.label_manager_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| LabelManager::new(handle, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _mgr, event: &LabelManagerEvent, window, cx| match event {
                LabelManagerEvent::Changed => this.reload(cx),
                LabelManagerEvent::DeleteRequested { label, index } => {
                    this.request_label_delete(label.clone(), *index, cx)
                }
                LabelManagerEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
            },
        );
        self._subs.push(sub);
        self.label_manager_view = Some(view.clone());
        view
    }

    /// 规划今天弹层按需创建（首次打开时）。
    fn ensure_plan_day_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PlanDayDialog> {
        if let Some(view) = self.plan_day_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| PlanDayDialog::new(handle, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _dialog, event: &PlanDayEvent, window, cx| match event {
                PlanDayEvent::Applied(rows) => {
                    this.notice = Some(format!("已应用 {} 个排程槽位", rows.len()).into());
                    if !rows.is_empty() {
                        let patches: Vec<(i64, TodoTaskUpdateInput)> = rows
                            .iter()
                            .map(|row| {
                                (
                                    row.task_id,
                                    TodoTaskUpdateInput {
                                        my_day_date: Some(row.prev_my_day_date),
                                        start_date: Some(row.prev_start_date),
                                        ..service::empty_task_update()
                                    },
                                )
                            })
                            .collect();
                        this.arm_undo_entry(
                            UndoKind::BatchRestoreFields {
                                patches,
                                label: "应用排程".to_string(),
                                next_instances: Vec::new(),
                            },
                            cx,
                        );
                    }
                    this.reload(cx);
                }
                PlanDayEvent::Closed => {
                    this.restore_root_focus_if_free(window, cx);
                    cx.notify();
                }
            },
        );
        self._subs.push(sub);
        self.plan_day_view = Some(view.clone());
        view
    }

    /// 全局搜索浮层按需创建（首次 Ctrl+K）；订阅与其他弹层同口径只注册一次。
    fn ensure_search_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SearchOverlay> {
        if let Some(view) = self.search_overlay.clone() {
            return view;
        }
        let view = cx.new(|cx| SearchOverlay::new(self.service.handle(), self.dark, window, cx));
        let sub =
            cx.subscribe_in(
                &view,
                window,
                |this, _, event: &SearchEvent, window, cx| match event {
                    SearchEvent::OpenTask(id) => this.reveal_task(*id, window, cx),
                    SearchEvent::OpenProject(id) => {
                        this.selection = Selection::Project(*id);
                        this.remember_selection();
                        this.active_filter = None;
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = None;
                        this.page = Page::Todo;
                        this.dismiss_details(cx);
                        this.sync_views(cx);
                        cx.notify();
                    }
                    SearchEvent::OpenLabel(id) => {
                        // 标签结果落到列表的标签筛选；选中态回到「全部任务」，
                        // 与 Tauri 全局搜索选中标签后的落点同语义。
                        this.selection = Selection::QuickView(QuickView::All);
                        this.remember_selection();
                        this.active_filter = None;
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = Some(*id);
                        this.page = Page::Todo;
                        this.dismiss_details(cx);
                        this.sync_views(cx);
                        cx.notify();
                    }
                    SearchEvent::ToggleTask(id) => {
                        let done = this
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| snapshot.task(*id))
                            .is_some_and(|task| task.done != 0);
                        this.toggle_task(*id, done, cx);
                        if let Some(view) = this.search_overlay.clone() {
                            view.update(cx, |overlay, cx| overlay.refresh(cx));
                        }
                    }
                    SearchEvent::DeleteTask(id) => {
                        this.delete_task(*id, cx);
                        if let Some(view) = this.search_overlay.clone() {
                            view.update(cx, |overlay, cx| overlay.refresh(cx));
                        }
                    }
                    SearchEvent::ShowAll(keyword) => {
                        // 「在列表中查看全部」：回落全部任务列表 + 写回关键词过滤
                        // （与列表页头搜索框同一份 `keyword` 状态，搜索索引/投影自动生效）。
                        this.page = Page::Todo;
                        this.selection = Selection::QuickView(QuickView::All);
                        this.remember_selection();
                        this.active_filter = None;
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = None;
                        this.keyword = keyword.clone();
                        this.search.update(cx, |state, cx| {
                            state.set_value(keyword.as_str(), window, cx);
                        });
                        this.prefs.view_mode = ViewMode::List;
                        this.prefs.save();
                        this.dismiss_details(cx);
                        *this.rows_cache.borrow_mut() = None;
                        this.release_task_view_caches();
                        this.sync_views(cx);
                        cx.notify();
                    }
                    SearchEvent::Closed => {
                        // 同命令面板：关闭全局搜索后归还根焦点，避免全局快捷键失联。
                        if this.confirm.is_none() && !this.page_overlay_open(cx) {
                            window.focus(&this.focus, cx);
                        }
                        cx.notify();
                    }
                },
            );
        self._subs.push(sub);
        self.search_overlay = Some(view.clone());
        view
    }

    /// 执行命令面板选中项：全部转调壳层既有方法。
    /// 切换到设置页并直达指定分区（命令面板「设置分区」命令共用）。
    fn open_settings_section(
        &mut self,
        section: crate::views::settings::SettingsSection,
        cx: &mut Context<Self>,
    ) {
        if self.page != Page::Settings {
            self.switch_page(Page::Settings, cx);
        }
        self.settings_view
            .update(cx, |page, cx| page.open_section(section, cx));
        cx.notify();
    }

    fn execute_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::NewTask => self.open_create(window, cx),
            Command::NewProject => {
                self.switch_page(Page::Todo, cx);
                self.show_new_project = true;
                let handle = self.new_project.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            Command::PlanDay => {
                let now = self.now_ms();
                self.open_plan_day(now, window, cx)
            }
            Command::LabelManager => self.open_label_manager(window, cx),
            Command::SavedFilter => self.open_saved_filter(window, cx),
            Command::WeeklyReview => self.open_weekly_review(window, cx),
            Command::ReviewCenter => self.open_review(window, cx),
            Command::Triage => self.open_triage(window, cx),
            Command::SyncNow => self.sync_now(cx),
            Command::ViewList => self.set_view_mode(ViewMode::List, cx),
            Command::ViewTable => self.set_view_mode(ViewMode::Table, cx),
            Command::ViewKanban => self.set_view_mode(ViewMode::Kanban, cx),
            Command::ViewCalendar => self.set_view_mode(ViewMode::Calendar, cx),
            Command::ViewMatrix => self.set_view_mode(ViewMode::Matrix, cx),
            Command::ViewLogbook => self.open_logbook(cx),
            Command::QuickViewMyDay => self.select_quick_view(QuickView::MyDay, cx),
            Command::QuickViewToday => self.select_quick_view(QuickView::Today, cx),
            Command::QuickViewWeek => self.select_quick_view(QuickView::Week, cx),
            Command::QuickViewPlanned => self.select_quick_view(QuickView::Planned, cx),
            Command::QuickViewAll => self.select_quick_view(QuickView::All, cx),
            Command::QuickViewUndone => self.select_quick_view(QuickView::Undone, cx),
            Command::QuickViewDone => self.select_quick_view(QuickView::Done, cx),
            Command::QuickViewFavorite => self.select_quick_view(QuickView::Favorite, cx),
            Command::PageTodo => self.switch_page(Page::Todo, cx),
            Command::PageStats => self.switch_page(Page::Stats, cx),
            Command::PageTrash => self.switch_page(Page::Trash, cx),
            Command::PageSettings => self.switch_page(Page::Settings, cx),
            Command::PageAbout => self.switch_page(Page::About, cx),
            Command::ToggleTheme => self.toggle_theme(window, cx),
            Command::ToggleOnTop => self.toggle_on_top(window, cx),
            Command::ToggleSidebar => self.toggle_sidebar(cx),
            Command::ToggleDetails => {
                self.details_open = !self.details_open;
            }
            Command::ToggleHideDone => self.toggle_hide_done(cx),
            Command::ClearFilters => self.clear_list_filters(cx),
            Command::CycleDensity => self.cycle_density(cx),
            Command::ToggleReduceMotion => self.toggle_reduce_motion(cx),
            Command::ToggleHelp => self.toggle_help(window, cx),
            Command::FocusSearch => {
                let handle = self.search.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            Command::Reload => self.reload(cx),
            Command::SettingsAppearance => {
                self.open_settings_section(crate::views::settings::SettingsSection::Appearance, cx);
            }
            Command::SettingsTodo => {
                self.open_settings_section(crate::views::settings::SettingsSection::Todo, cx);
            }
            Command::SettingsCalendar => {
                self.open_settings_section(crate::views::settings::SettingsSection::Calendar, cx);
            }
            Command::SettingsSecurity => {
                self.open_settings_section(crate::views::settings::SettingsSection::Security, cx);
            }
            Command::SettingsSync => {
                self.open_settings_section(crate::views::settings::SettingsSection::Sync, cx);
            }
            Command::SettingsBackup => {
                self.open_settings_section(crate::views::settings::SettingsSection::Backup, cx);
            }
            Command::SettingsShortcuts => {
                self.open_settings_section(crate::views::settings::SettingsSection::Shortcuts, cx);
            }
            Command::SettingsTemplates => {
                self.open_settings_section(crate::views::settings::SettingsSection::Templates, cx);
            }
            Command::SettingsSyncConflicts => {
                self.open_settings_section(
                    crate::views::settings::SettingsSection::SyncConflicts,
                    cx,
                );
            }
            Command::SettingsDiagnostics => {
                self.open_settings_section(
                    crate::views::settings::SettingsSection::Diagnostics,
                    cx,
                );
            }
        }
        cx.notify();
    }

    /// 打开命令面板。
    fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.ensure_command_view(window, cx);
        let tasks = self.recent_tasks();
        let recent_commands = crate::settings::load().recent_commands;
        view.update(cx, |palette, cx| {
            palette.set_recent_tasks(tasks, cx);
            palette.set_recent_commands(&recent_commands, cx);
            palette.open(window, cx);
        });
        cx.notify();
    }

    /// 打开全局搜索浮层（Ctrl+K；任务/项目/标签三组结果）。
    fn open_global_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_search_overlay(window, cx);
        view.update(cx, |overlay, cx| overlay.open(pool, window, cx));
        cx.notify();
    }

    /// 打开分诊弹层。
    fn open_triage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_triage_view(window, cx);
        view.update(cx, |triage, cx| triage.open(pool, cx));
        cx.notify();
    }

    /// 打开任务级「周回顾」向导（逾期/无日期/停滞三步）。
    fn open_weekly_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_weekly_review_view(window, cx);
        // P1 审计：按快照直接归集三组子集，弹层不再复制 50k 全量任务。
        let buckets = self
            .snapshot
            .as_ref()
            .map(|snapshot| logic::collect_weekly_review(&snapshot.tasks, self.now_ms()))
            .unwrap_or_default();
        view.update(cx, |dialog, cx| {
            dialog.set_pool(pool);
            dialog.open(buckets, window, cx);
        });
        cx.notify();
    }

    /// 打开项目级回顾中心弹层。
    fn open_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_review_view(window, cx);
        view.update(cx, |review, cx| review.open(pool, cx));
        cx.notify();
    }

    /// 项目回顾的「开始回顾」：周回顾向导按该项目（含子项目）任务子集运行。
    fn open_weekly_review_for_project(
        &mut self,
        project_id: i64,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.ensure_weekly_review_view(window, cx);
        if let Some(pool) = self.db.clone() {
            view.update(cx, |dialog, _cx| dialog.set_pool(pool));
        }
        let scope = self.project_scope_ids(project_id);
        let tasks: Vec<orbit_core::models::business::TodoTaskListItem> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .tasks
                    .iter()
                    .filter(|task| {
                        task.project_id
                            .is_some_and(|project| scope.contains(&project))
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let buckets = logic::collect_weekly_review(&tasks, self.now_ms());
        view.update(cx, |dialog, cx| {
            dialog.open_for_project(
                project_id,
                format!("项目回顾 · {title}"),
                buckets,
                window,
                cx,
            )
        });
        cx.notify();
    }

    /// 打开「保存筛选器」弹层：把当前列表条件带进去。
    fn open_saved_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_saved_filter_view(window, cx);
        // 当前视图里用户可见的条件：项目/标签/状态/优先级筛选一并带进保存弹层。
        let single_status = if self.status_filter.count_ones() == 1 {
            (0..3u8)
                .find(|value| self.status_filter & status_bit(*value) != 0)
                .map(status_key)
        } else {
            None
        };
        let preset = ConditionsPreset {
            status: single_status.map(ToString::to_string),
            priority_min: self.priority_filter,
            due_overdue: None,
            favorite_only: matches!(self.selection, Selection::QuickView(QuickView::Favorite))
                .then_some(true),
            project_ids: match self.selection {
                Selection::Project(id) => vec![id],
                _ => Vec::new(),
            },
            label_ids: self.label_filter.into_iter().collect(),
            ..Default::default()
        };
        view.update(cx, |dialog, cx| dialog.open(pool, preset, window, cx));
        cx.notify();
    }

    /// 以某个已保存筛选器的条件打开弹层（侧栏「另存预填」）。
    fn open_saved_filter_with_conditions(
        &mut self,
        conditions: logic::SavedFilterConditions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_saved_filter_view(window, cx);
        let preset = ConditionsPreset {
            status: conditions.status.clone(),
            priority_min: conditions.priority_min,
            due_within_days: conditions
                .due_within_days
                .map(|days| days.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32),
            due_overdue: conditions.due_overdue,
            favorite_only: conditions.favorite_only,
            project_ids: conditions.project_ids.clone().unwrap_or_default(),
            label_ids: conditions.label_ids.clone().unwrap_or_default(),
        };
        view.update(cx, |dialog, cx| dialog.open(pool, preset, window, cx));
        cx.notify();
    }

    /// 记住侧栏选中项（项目/快捷视图/未分组）：退出后重启回到对应位置。
    pub(super) fn remember_selection(&mut self) {
        let key = self.selection.key();
        if self.prefs.last_selection != key {
            self.prefs.last_selection = key;
            self.prefs.save();
        }
    }

    /// 快照就绪后校验恢复的选中项目：已删除/归档则回落「全部任务」并清掉旧记录。
    pub(super) fn validate_selection(&mut self) {
        let Selection::Project(id) = self.selection else {
            return;
        };
        let exists = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.project(id).is_some());
        if !exists {
            self.selection = Selection::QuickView(QuickView::All);
            self.remember_selection();
        }
    }

    /// 应用保存筛选器（侧栏行点击 / 右键菜单共用）。
    fn apply_saved_filter(
        &mut self,
        id: i64,
        name: String,
        conditions: std::rc::Rc<logic::SavedFilterConditions>,
        cx: &mut Context<Self>,
    ) {
        self.active_filter = Some((id, name, conditions));
        self.selection = Selection::QuickView(QuickView::All);
        self.remember_selection();
        self.page = Page::Todo;
        self.dismiss_details(cx);
        self.filter_delete_confirm = None;
        self.sync_views(cx);
        cx.notify();
    }

    /// 删除保存筛选器（软删）；若删的是当前生效项则清空筛选。
    fn delete_saved_filter(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        self.filter_delete_confirm = None;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    saved_filter_api::delete_saved_filter(&pool, id)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if this
                            .active_filter
                            .as_ref()
                            .is_some_and(|(active, _, _)| *active == id)
                        {
                            this.active_filter = None;
                        }
                        this.notice = Some("已删除筛选器".into());
                        this.reload(cx);
                    }
                    Err(error) => this.notice = Some(format!("删除筛选器失败：{error}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开标签管理弹层。
    fn open_label_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 撤销窗内重新打开标签管理：先落库待删项，弹层加载的才是库内真值。
        self.flush_pending_label_delete(cx);
        let view = self.ensure_label_manager_view(window, cx);
        view.update(cx, |manager, cx| manager.open(pool, window, cx));
        cx.notify();
    }

    /// A9：立即提交待删标签（撤销窗被下一次删除/重新打开打断时使用）。
    fn flush_pending_label_delete(&mut self, cx: &mut Context<Self>) {
        let Some((label, _, _)) = self.pending_label_delete.take() else {
            return;
        };
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let _ = handle
                .spawn(async move { service::delete_label(&pool, label.id).await })
                .await;
            this.update(cx, |this, cx| {
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开「规划今天」弹层（需要已解锁的连接池）。
    fn open_plan_day(&mut self, now_ms: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_plan_day_view(window, cx);
        view.update(cx, |dialog, cx| dialog.open(pool, now_ms, window, cx));
        cx.notify();
    }

    /// 全局热键 Alt+Shift+O：切到待办页并聚焦快速添加栏。
    ///
    /// 窗口激活由热键线程直接调 `SetForegroundWindow` 完成；本方法只负责
    /// 界面内的落点（与 React `use-global-quick-add` 一致）。
    pub fn focus_quick_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.phase != Phase::Ready {
            return;
        }
        if self.page != Page::Todo {
            self.page = Page::Todo;
        }
        // 聚焦后由 Focus 事件 + 展开判定把底部悬浮框展开；不再维护 Logbook 专用开关。
        let handle = self.quick_add.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 详情面板关闭时由 DetailDrawer 回调，清掉宿主选中态。
    pub fn clear_detail_selection(&mut self, cx: &mut Context<Self>) {
        // 详情组件正在自行关闭（Esc/关闭钮/详情内删除）：这里只清宿主态并收回预览块，
        // 不再反向 update 详情组件，避免同一实体双重借用。
        self.selected_task = None;
        self.details_open = false;
        cx.notify();
    }

    /// 打开完整字段新建抽屉（Ctrl+N 与页签「新建」共用）。
    pub(crate) fn open_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_create_prefilled(None, window, cx);
    }

    /// 从模板新建：payload 解析后预填草稿（解析失败按空白草稿打开，不阻断入口）。
    fn open_create_with_template(
        &mut self,
        template_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preset = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.templates.iter().find(|t| t.id == template_id))
            .and_then(|template| logic::parse_template_payload(&template.payload));
        self.open_create_prefilled(preset, window, cx);
    }

    fn open_create_prefilled(
        &mut self,
        preset: Option<logic::TemplatePayload>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_create_with_dates(None, None, preset, window, cx);
    }

    /// 日历右键新建：日期口径跟随「按截止 / 按开始」档（Tauri `openCreateFormOnDate`）。
    fn open_create_on_date(&mut self, day: i64, window: &mut Window, cx: &mut Context<Self>) {
        let day = date_utils::start_of_day(day);
        let (due, start) = match self.calendar_date_field {
            CalendarDateField::Due => (Some(day), None),
            CalendarDateField::Start => (None, Some(day)),
        };
        self.open_create_with_dates(due, start, None, window, cx);
    }

    /// 打开新建抽屉并注入日期默认值（模板/日历右键/视图默认共用）。
    fn open_create_with_dates(
        &mut self,
        default_due: Option<i64>,
        default_start: Option<i64>,
        preset: Option<logic::TemplatePayload>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        self.ensure_create_view(window, cx);
        let Some(view) = self.create_view.clone() else {
            return;
        };
        let (projects, labels) = self
            .snapshot
            .as_ref()
            .map(|snapshot| (snapshot.projects.clone(), snapshot.labels.clone()))
            .unwrap_or_default();
        let default_project = match self.selection {
            Selection::Project(id) => Some(id),
            _ => None,
        };
        // 视图默认：显式日期（日历右键）优先，其余按当前快捷视图补（Tauri 同序）。
        let (view_due, view_my_day, view_favorite) = self.view_create_defaults();
        let default_due = default_due.or(view_due);
        view.update(cx, |drawer, cx| {
            drawer.open(
                pool,
                projects,
                labels,
                default_project,
                default_due,
                default_start,
                view_my_day,
                view_favorite,
                preset,
                window,
                cx,
            )
        });
        cx.notify();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 单飞：在途重拉不再叠加（否则连点刷新会起 N 个 20k 快照任务）。
        if self.reload_inflight {
            self.reload_pending = true;
            return;
        }
        self.reload_inflight = true;
        // 全量快照会覆盖一切乐观补丁：自写事件抑制表随之清空。
        self.self_events.borrow_mut().clear();
        self.last_reload_started = Some(std::time::Instant::now());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::load_snapshot(&pool).await })
                .await;
            this.update(cx, |this, cx| {
                this.reload_inflight = false;
                let pending = std::mem::take(&mut this.reload_pending);
                if let Err(error) = &result {
                    this.reload_error = Some(format!("刷新失败：{error}").into());
                } else if let Ok(Err(error)) = &result {
                    this.reload_error = Some(format!("刷新失败：{error}").into());
                } else if let Ok(Ok(snapshot)) = result {
                    this.reload_error = None;
                    // 索引与逾期边界已随后台装载建好（UI 线程零扫描）。
                    this.next_overdue_ms.set(snapshot.next_overdue_ms);
                    this.snapshot = Some(snapshot);
                    // A9：待删项目在撤销窗内不被 reload 拉回。
                    if let Some((pending, _, _)) = &this.pending_project_delete
                        && let Some(snapshot) = this.snapshot.as_mut()
                    {
                        snapshot.projects.retain(|project| project.id != pending.id);
                        snapshot
                            .archived_projects
                            .retain(|project| project.id != pending.id);
                    }
                    // A9：待删标签同样保持隐藏（含任务上的关联投影）。
                    if let Some((pending, _, _)) = &this.pending_label_delete
                        && let Some(snapshot) = this.snapshot.as_mut()
                    {
                        snapshot.remove_label_local(pending.id);
                    }
                    this.snapshot_rev = this.snapshot_rev.wrapping_add(1);
                    this.validate_selection();
                    // 释放所有持有旧任务 Rc 的派生缓存，避免下次乐观 patch 因
                    // 强引用仍 >1 而整表深拷贝，也避免旧快照被缓存长期钉住。
                    this.release_task_view_caches();
                    this.stats_loaded = false;
                    this.settings_loaded = false;
                    {
                        let view = this.settings_view.clone();
                        view.update(cx, |view, cx| {
                            view.invalidate();
                            cx.notify();
                        });
                    }
                    this.stats_view
                        .update(cx, |view, cx| view.invalidate_cache(cx));
                    // R4 FLIP：拖拽落位后的新排序已落地，按新旧 Y 差启动归位动画。
                    this.prepare_flip();
                    this.prepare_project_flip();
                    this.sync_views(cx);
                    if this.page == Page::Stats {
                        this.ensure_stats(cx);
                    }
                }
                cx.notify();
                // 在途期间的请求合并成一次尾随重拉（真值以最后一次为准）。
                if pending {
                    this.reload(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn refresh_trash(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let tasks = service::load_trash(&pool).await;
                    let days = service::trash_retention_days(&pool).await;
                    (tasks, days)
                })
                .await;
            if let Ok((Ok(tasks), Ok(days))) = result {
                this.update(cx, |this, cx| {
                    this.trash = tasks;
                    this.trash_retention = days;
                    this.trash_loaded = true;
                    this.trash_gen = this.trash_gen.wrapping_add(1);
                    *this.trash_cache.borrow_mut() = None;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    // ───────────────────────────── 写操作 ─────────────────────────────

    /// 推入一条 Argus Toast（最多 4 条；超出让最旧一条播 167ms 退场，不硬丢）。
    fn push_toast(
        &mut self,
        text: impl Into<SharedString>,
        kind: crate::ui::toast::ToastKind,
        cx: &mut Context<Self>,
    ) {
        self.push_toast_entry(crate::ui::toast::ToastEntry::new(0, text, kind), cx);
    }

    /// 推入带标题/动作的 Toast（提醒到期等）。
    fn push_toast_entry(&mut self, entry: crate::ui::toast::ToastEntry, cx: &mut Context<Self>) {
        self.toast_host.update(cx, |host, cx| host.push(entry, cx));
    }

    /// 到期提醒站内卡（窗口可见时；系统通知之外的交互补充，Tauri 同语义）。
    fn show_due_toast(
        &mut self,
        row: orbit_core::api::todo_api::DueReminderRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !window.is_visible() {
            return;
        }
        let entity = cx.entity().downgrade();
        let mut entry = crate::ui::toast::ToastEntry::new(
            0,
            crate::reminder::due_toast_text(&row),
            crate::ui::toast::ToastKind::Info,
        )
        .title(row.title.clone())
        .dwell(10_000);
        let view = entity.clone();
        let task_id = row.task_id;
        entry = entry.action(crate::ui::toast::ToastActionItem::new(
            "查看任务",
            move |window, cx| {
                view.update(cx, |this, cx| this.reveal_task(task_id, window, cx))
                    .ok();
            },
        ));
        for (label, minutes) in [
            ("推迟 10 分钟", 10i64),
            ("推迟 30 分钟", 30),
            ("推迟 1 小时", 60),
        ] {
            let view = entity.clone();
            let row = row.clone();
            entry = entry.action(crate::ui::toast::ToastActionItem::new(
                label,
                move |_window, cx| {
                    view.update(cx, |this, cx| {
                        this.snooze_due_reminder(row.clone(), minutes, cx)
                    })
                    .ok();
                },
            ));
        }
        self.push_toast_entry(entry, cx);
    }

    /// 站内提醒「推迟」：删旧建新，成功后回一条普通 Toast。
    fn snooze_due_reminder(
        &mut self,
        row: orbit_core::api::todo_api::DueReminderRow,
        minutes: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        let input = orbit_core::models::business::TodoReminderCreateInput {
            task_id: row.task_id,
            remind_at: logic::snooze_remind_at(row.remind_at, minutes, self.now_ms()),
            is_constant: row.is_constant,
            constant_interval_ms: row.constant_interval_ms,
        };
        let title = row.title.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::snooze_reminder(&pool, row.id, input).await })
                .await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(_)) => this.push_toast(
                        format!("已推迟：{title}"),
                        crate::ui::toast::ToastKind::Success,
                        cx,
                    ),
                    _ => this.push_toast(
                        "推迟失败，请稍后重试",
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    ),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 压入撤销历史（30 条 LIFO，超出丢最旧；Tauri undo-stack 同口径）。
    fn push_undo_stack(&mut self, entry: UndoEntry) {
        // bounded: `logic::UndoStack` 固定 30 条，push 时丢最旧。
        self.undo_stack.push(entry);
    }

    /// 详情单字段编辑只进撤销栈（Ctrl+Z），不弹底部撤销条。
    ///
    /// Tauri `task-detail-drawer.tsx` 的 `pushUndo({label:"编辑任务"})` 同口径：
    /// 字段编辑是高频动作，逐次弹条会盖住列表且 5 秒即过期；撤销历史保留到
    /// 栈顶被新动作覆盖为止。`before` 只含本次 patch 涉及的字段。
    pub fn push_field_edit_undo(&mut self, id: i64, before: TodoTaskUpdateInput) {
        self.undo_seq += 1;
        let token = self.undo_seq;
        self.push_undo_stack(UndoEntry {
            kind: UndoKind::BatchRestoreFields {
                patches: vec![(id, before)],
                label: "编辑任务".into(),
                next_instances: Vec::new(),
            },
            token,
        });
    }

    /// 当前视图新建默认值（截止 / 我的一天 / 收藏）；纯逻辑在 `state::quick_view_create_defaults`。
    fn view_create_defaults(&self) -> (Option<i64>, Option<i64>, bool) {
        match self.selection {
            Selection::QuickView(view) => state::quick_view_create_defaults(view, self.now_ms()),
            _ => (None, None, false),
        }
    }

    /// 快速添加预览 chips（解析结果 + 手动弹层 + 视图默认）。
    ///
    /// 每枚 chip 的 × 只把对应字段加入 `qa_dismissed`（提交时按 None/空处理），
    /// 不重写输入框文本；继续输入会清空取消集合（重新按当前文本解析）。
    fn quick_add_chips(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.quick_add.read(cx).value().trim().is_empty() {
            return None;
        }
        let raw = self.quick_add.read(cx).value().to_string();
        let snapshot = self.snapshot.as_ref()?;
        // 项目/标签引用按快照代次缓存；解析结果按 (文本, 快照, 选中态, 分钟桶) 缓存。
        // 提交路径仍会重新解析（这里的缓存只服务 chips 预览）。
        let refs = {
            let cached = self.quick_refs_cache.borrow().clone();
            match cached {
                Some((rev, refs)) if rev == self.snapshot_rev => refs,
                _ => {
                    let projects = snapshot
                        .projects
                        .iter()
                        .map(|project| quick_add::ProjectRef {
                            id: project.id,
                            title: project.title.clone(),
                        })
                        .collect();
                    let labels = snapshot
                        .labels
                        .iter()
                        .map(|label| quick_add::LabelRef {
                            id: label.id,
                            title: label.title.clone(),
                        })
                        .collect();
                    let refs = std::rc::Rc::new((projects, labels));
                    *self.quick_refs_cache.borrow_mut() = Some((self.snapshot_rev, refs.clone()));
                    refs
                }
            }
        };
        let now_ms = self.now_ms();
        let minute_bucket = now_ms / 60_000;
        let cached = self.quick_parse_cache.borrow().clone();
        let parsed = match cached {
            Some((cached_raw, rev, selection, bucket, parsed))
                if cached_raw == raw
                    && rev == self.snapshot_rev
                    && selection == self.selection
                    && bucket == minute_bucket =>
            {
                parsed
            }
            _ => {
                let parsed = std::rc::Rc::new(quick_add::parse_quick_input(
                    &raw,
                    &QuickInputContext {
                        projects: &refs.0,
                        labels: &refs.1,
                        now_ms,
                    },
                ));
                *self.quick_parse_cache.borrow_mut() = Some((
                    raw.clone(),
                    self.snapshot_rev,
                    self.selection,
                    minute_bucket,
                    parsed.clone(),
                ));
                parsed
            }
        };
        let (view_due, _, _) = self.view_create_defaults();
        // A22：chip 的取消键带解析值（改词后自动重新出现，不再按字段永久隐藏）。
        let mut chips: Vec<(String, String)> = Vec::new();
        if let Some((raw_due, due)) = state::resolve_quick_add_due(
            self.selection.quick_view(),
            parsed.due_date,
            parsed.due_has_time,
            self.qa_due,
            view_due,
            &self.qa_dismissed,
        ) {
            chips.push((
                format!("due:{raw_due}"),
                date_utils::format_due_label(due, self.now_ms()),
            ));
        }
        let priority = if parsed.priority > 0 {
            Some(parsed.priority)
        } else {
            self.qa_priority
        };
        if let Some(priority) = priority {
            let key = format!("priority:{priority}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((
                    key,
                    crate::state::PRIORITY_LABELS[priority.clamp(0, 5) as usize].to_string(),
                ));
            }
        }
        if let Some(project_id) = parsed.project_id.or(self.qa_project)
            && let Some(project) = snapshot.project(project_id)
        {
            let key = format!("project:{project_id}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((key, project.title.clone()));
            }
        }
        let label_map = self.label_map_shared();
        for label_id in &parsed.label_ids {
            let key = format!("label:{label_id}");
            if self.qa_dismissed.contains(&key) {
                continue;
            }
            if let Some((title, _)) = label_map.get(label_id) {
                chips.push((key, title.to_string()));
            }
        }
        if let Some(minutes) = parsed.duration_minutes {
            let key = format!("duration:{minutes}");
            if !self.qa_dismissed.contains(&key) {
                let label = if minutes >= 60 && minutes % 60 == 0 {
                    format!("{} 小时", minutes / 60)
                } else {
                    format!("{minutes} 分钟")
                };
                chips.push((key, label));
            }
        }
        if let Some(repeat) = parsed.repeat {
            let key = format!(
                "repeat:{}:{}:{}",
                repeat.mode, repeat.after, repeat.weekdays
            );
            if !self.qa_dismissed.contains(&key) {
                chips.push((
                    key,
                    logic::repeat_label(logic::RepeatLabelInput {
                        mode: repeat.mode,
                        after: repeat.after as i64,
                        weekdays: repeat.weekdays,
                        ..Default::default()
                    }),
                ));
            }
        }
        if let Some(remind_at) = self.qa_reminder
            && let Some(dt) = Local.timestamp_millis_opt(remind_at).single()
        {
            let key = format!("reminder:{remind_at}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((key, format!("提醒 {}", dt.format("%m-%d %H:%M"))));
            }
        }
        if chips.is_empty() {
            return None;
        }
        let mut row = div().flex().items_center().gap(px(4.)).h(px(22.));
        let chip_hover = p.accent.opacity(0.18);
        for (key, label) in chips {
            let aria = SharedString::from(format!("取消：{label}"));
            let chip_id = SharedString::from(format!("qa-chip-{key}"));
            let dismiss_click = key.clone();
            let dismiss_key = key;
            row = row.child(
                div()
                    .id(chip_id)
                    .role(Role::Button)
                    .aria_label(aria)
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(crate::theme::radius_chip()))
                    .bg(p.accent_soft())
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.accent)
                    .cursor_pointer()
                    .hover(move |style| style.bg(chip_hover))
                    .focus_visible(move |style| style.bg(p.accent.opacity(0.2)))
                    .child(label)
                    .child(widgets::icon(icons::X, 10., p.accent))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.qa_dismissed.insert(dismiss_click.clone());
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            this.qa_dismissed.insert(dismiss_key.clone());
                            cx.notify();
                        }
                    })),
            );
        }
        Some(row.into_any_element())
    }

    /// 重置快速添加：清空输入与快捷选项（创建成功与 Esc 同口径）。
    fn reset_quick_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quick_add
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.qa_due = None;
        self.qa_priority = None;
        self.qa_project = None;
        self.qa_reminder = None;
        self.qa_dismissed.clear();
        self.quick_add_menu_open = false;
        // 提交成功 / Esc 重置后输入已空：主动失焦，底部悬浮框才会回收为 32×32 加号
        // （鼠标仍悬停时由 hover 判定保持展开）。不主动失焦会残留隐藏的键盘焦点。
        if self.quick_add.read(cx).focus_handle(cx).is_focused(window) {
            window.blur(cx);
        }
        cx.notify();
    }

    fn submit_quick_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quick_add_inflight {
            return;
        }
        let raw = self.quick_add.read(cx).value().to_string();
        let raw = raw.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let projects: Vec<quick_add::ProjectRef> = snapshot
            .projects
            .iter()
            .map(|project| quick_add::ProjectRef {
                id: project.id,
                title: project.title.clone(),
            })
            .collect();
        let labels: Vec<quick_add::LabelRef> = snapshot
            .labels
            .iter()
            .map(|label| quick_add::LabelRef {
                id: label.id,
                title: label.title.clone(),
            })
            .collect();
        let ctx_input = QuickInputContext {
            projects: &projects,
            labels: &labels,
            now_ms: Local::now().timestamp_millis(),
        };
        let parsed = quick_add::parse_quick_input(&raw, &ctx_input);
        if parsed.title.trim().is_empty() {
            self.notice = Some("任务标题不能为空".into());
            cx.notify();
            return;
        }
        // 注入优先级：NLP 显式值 > 手动弹层 > 当前视图默认（Tauri
        // `view-create-defaults.ts` 同口径；避免新建后立刻从当前视图消失）。
        let (view_due, view_my_day, view_favorite) = self.view_create_defaults();
        let dismissed = self.qa_dismissed.clone();
        let fallback_project = match self.selection {
            Selection::Project(id) => Some(id),
            _ => None,
        };
        let project_value = parsed.project_id.or(self.qa_project).or(fallback_project);
        let project_id = match project_value {
            Some(id) if !dismissed.contains(&format!("project:{id}")) => Some(id),
            _ => None,
        };
        let due_date = state::resolve_quick_add_due(
            self.selection.quick_view(),
            parsed.due_date,
            parsed.due_has_time,
            self.qa_due,
            view_due,
            &dismissed,
        )
        .map(|(_, due)| due);
        let priority_value = if parsed.priority > 0 {
            parsed.priority
        } else {
            self.qa_priority.unwrap_or(0)
        };
        let priority =
            if priority_value > 0 && dismissed.contains(&format!("priority:{priority_value}")) {
                0
            } else {
                priority_value
            };
        let reminder_at = match self.qa_reminder {
            Some(ms) if !dismissed.contains(&format!("reminder:{ms}")) => Some(ms),
            _ => None,
        };
        let repeat_value = parsed
            .repeat
            .map(|repeat| (repeat.mode, repeat.after, repeat.weekdays));
        let repeat = match repeat_value {
            Some((mode, after, weekdays))
                if !dismissed.contains(&format!("repeat:{mode}:{after}:{weekdays}")) =>
            {
                Some((mode, after, weekdays))
            }
            _ => None,
        };
        let duration_minutes = match parsed.duration_minutes {
            Some(minutes) if !dismissed.contains(&format!("duration:{minutes}")) => Some(minutes),
            _ => None,
        };
        let label_ids: Vec<i64> = parsed
            .label_ids
            .iter()
            .copied()
            .filter(|id| !dismissed.contains(&format!("label:{id}")))
            .collect();

        self.quick_add_inflight = true;
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let task = service::create_task_full(
                        &pool,
                        parsed.title.clone(),
                        project_id,
                        due_date,
                        None,
                        if priority > 0 { Some(priority) } else { None },
                        duration_minutes,
                        repeat,
                        view_my_day,
                        view_favorite,
                    )
                    .await?;
                    let task_id = task.id;
                    // 标签挂载：单个失败不阻断任务本身（Tauri 同口径）；成功的同步进本地投影。
                    let mut attached_labels = Vec::new();
                    for label_id in label_ids {
                        match service::attach_label(&pool, task_id, label_id).await {
                            Ok(()) => attached_labels.push(label_id),
                            Err(error) => log::warn!("quick add attach label failed: {error}"),
                        }
                    }
                    // 提醒为独立实体：任务已创建成功，失败不回滚、不保留草稿（否则重试会重复建任务）。
                    let mut reminder_failed = false;
                    let mut reminder = None;
                    if let Some(remind_at) = reminder_at {
                        match orbit_core::api::business_api::create_todo_reminder(
                            &pool,
                            &orbit_core::models::business::TodoReminderCreateInput {
                                task_id,
                                remind_at,
                                is_constant: 0,
                                constant_interval_ms: 5 * 60_000,
                            },
                        )
                        .await
                        {
                            Ok(row) => reminder = Some((row.id, remind_at)),
                            Err(error) => {
                                log::warn!("quick add reminder failed: {error}");
                                reminder_failed = true;
                            }
                        }
                    }
                    Ok::<
                        (
                            orbit_core::models::business::TodoTask,
                            bool,
                            Vec<i64>,
                            Option<(i64, i64)>,
                        ),
                        String,
                    >((task, reminder_failed, attached_labels, reminder))
                })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok((task, reminder_failed, attached_labels, reminder)) => {
                    this.update_in(cx, |this, window, cx| {
                        this.quick_add_inflight = false;
                        this.reset_quick_add(window, cx);
                        this.notice = Some("已添加任务".into());
                        if reminder_failed {
                            this.push_toast(
                                "任务已创建，但提醒设置失败".to_string(),
                                crate::ui::toast::ToastKind::Error,
                                cx,
                            );
                        }
                        // 本地插入快照（计数/下标/标签/提醒一次补齐），不再整快照 reload。
                        let item = service::task_list_item(&task);
                        this.apply_local_task_created(item, &attached_labels, reminder, cx);
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.quick_add_inflight = false;
                        this.notice = Some(format!("创建失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
        let _ = window;
    }

    /// 右键「选择日期…」：打开根级日期选择器，结果经 `apply_picked_date` 写回。
    fn open_due_picker(&mut self, id: i64, current: Option<i64>, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::TaskDue(id));
        self.date_picker
            .update(cx, |picker, cx| picker.open(current, "截止日期", cx));
        cx.notify();
    }

    /// 手动同步一次：读配置 → `run_sync`；失败按网络/其他分类给 Toast。
    pub(crate) fn sync_now(&mut self, cx: &mut Context<Self>) {
        if self.syncing {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let Ok(engine) = self.service.sync_engine() else {
            self.push_toast(
                "同步引擎不可用".to_string(),
                crate::ui::toast::ToastKind::Error,
                cx,
            );
            return;
        };
        let data_dir = self.service.data_dir.clone();
        let handle = self.service.handle();
        self.syncing = true;
        self.sync_badge = None;
        self.sync_progress_text = None;
        // 丢弃上一轮残留进度（如未被轮询消费的 Done），避免新一次同步首 tick
        // 把旧终态显示成当前阶段。
        while service::take_sync_progress().is_some() {}
        cx.notify();
        // R2：同步期间轮询 core 进度，标题栏 tooltip 显示当前阶段；首同步
        // （无账本）会先到 `Starting { full_compare: true }`，文案直接取 core
        // `display_text`，与设置页/移动端同句。
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        if let Some(progress) = service::take_sync_progress() {
                            this.sync_progress_text = Some(progress.display_text().into());
                            cx.notify();
                        }
                        this.syncing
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
                .spawn(async move {
                    let record = service::sync_config_record(&pool)
                        .await?
                        .ok_or_else(|| "尚未配置云同步".to_string())?;
                    service::run_sync(&engine, &record, &data_dir).await
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                this.syncing = false;
                this.sync_progress_text = None;
                match result {
                    Ok(summary) => {
                        // 成功：对勾驻留 1.8s（代次保证只清最后一次成功）。
                        this.sync_badge = Some(SyncBadge::Success);
                        this.sync_badge_seq += 1;
                        let seq = this.sync_badge_seq;
                        cx.spawn(async move |this, cx| {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(1800))
                                .await;
                            this.update(cx, |this, cx| {
                                if this.sync_badge_seq == seq {
                                    this.sync_badge = None;
                                    cx.notify();
                                }
                            })
                            .ok();
                        })
                        .detach();
                        this.push_toast(summary, crate::ui::toast::ToastKind::Success, cx);
                        this.refresh_sync_configured(cx);
                        this.reload(cx);
                    }
                    Err(error) => {
                        let offline = error.contains("network")
                            || error.contains("timeout")
                            || error.contains("dns")
                            || error.contains("connect");
                        let message = if offline {
                            format!("当前离线或网络异常：{error}")
                        } else {
                            format!("同步失败：{error}")
                        };
                        // 失败红点常驻到下一次成功（toast 会消失，徽标兜底）。
                        this.sync_badge = Some(SyncBadge::Error(message.clone().into()));
                        this.push_toast(message, crate::ui::toast::ToastKind::Error, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 退出前同步（R10）：设置开启且已配置云同步时先同步一次（12s 上限），
    /// 完成后置 ALLOW_CLOSE 并退出；未配置/关闭/已在同步则直接退出。
    fn request_quit(&mut self, cx: &mut Context<Self>) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        let settings = settings::load();
        let want_sync = settings.sync_on_exit && self.sync_configured && !self.syncing;
        // 退出前排程未来 24h 提醒：进程结束后由 Windows 计划 Toast 到点弹出
        // （与 Tauri scheduled_toast 同口径；启动时清残留防双弹）。
        let quit_pool = self.db.clone();
        let quit_handle = self.service.handle();
        let schedule = move || {
            if let Some(pool) = quit_pool.as_ref() {
                crate::scheduled_toast::schedule_all_on_quit(&quit_handle, pool);
            }
        };
        let finish = |cx: &mut Context<Self>| {
            settings::flush_pending();
            crate::tray::ALLOW_CLOSE.store(true, std::sync::atomic::Ordering::SeqCst);
            cx.quit();
        };
        let Some(pool) = self.db.clone() else {
            finish(cx);
            return;
        };
        let Ok(engine) = self.service.sync_engine() else {
            schedule();
            finish(cx);
            return;
        };
        if !want_sync {
            schedule();
            finish(cx);
            return;
        }
        let data_dir = self.service.data_dir.clone();
        let handle = self.service.handle();
        self.notice = Some("正在同步，完成后自动退出…".into());
        cx.notify();
        cx.spawn(async move |_this, cx| {
            // 超时必须放进 Tokio handle 的任务内：GPUI 前台执行器没有 Tokio
            // reactor，外层直接 await `tokio::time::timeout` 会在退出前同步时
            // panic「there is no reactor running」。
            let result = handle
                .spawn(async move {
                    match tokio::time::timeout(std::time::Duration::from_secs(12), async {
                        let record = service::sync_config_record(&pool)
                            .await?
                            .ok_or_else(|| "尚未配置云同步".to_string())?;
                        service::run_sync(&engine, &record, &data_dir).await
                    })
                    .await
                    {
                        Ok(result) => result,
                        Err(_) => Err("退出前同步超时（12s）".to_string()),
                    }
                })
                .await
                .unwrap_or_else(|error| Err(format!("退出前同步任务失败：{error}")));
            match result {
                Ok(summary) => log::info!("退出前同步完成：{summary}"),
                Err(error) => log::warn!("退出前同步失败，直接退出：{error}"),
            }
            cx.update(|cx| {
                schedule();
                settings::flush_pending();
                crate::tray::ALLOW_CLOSE.store(true, std::sync::atomic::Ordering::SeqCst);
                cx.quit();
            });
        })
        .detach();
    }

    /// 用激活同步配置刷新标题栏状态（配置有无 / 上次 / 下次 / 自动间隔）。
    fn apply_sync_record(
        &mut self,
        record: Option<orbit_core::models::sync_config::SyncConfigRecord>,
        cx: &mut Context<Self>,
    ) {
        let configured = record.is_some();
        let previous = (
            self.sync_configured,
            self.sync_last_at,
            self.sync_next_at,
            self.sync_auto,
            self.sync_interval_min,
        );
        let (last, next, auto, interval) = record
            .as_ref()
            .map(|record| {
                let last = record.last_synced_at.filter(|at| *at > 0);
                let auto = record.is_auto_sync != 0 && record.sync_interval > 0;
                let next = logic::next_sync_at(last, record.sync_interval, auto);
                (last, next, auto, record.sync_interval)
            })
            .unwrap_or((None, None, false, 0));
        self.sync_configured = configured;
        self.sync_last_at = last;
        self.sync_next_at = next;
        self.sync_auto = auto;
        self.sync_interval_min = interval;
        if previous
            != (
                self.sync_configured,
                self.sync_last_at,
                self.sync_next_at,
                self.sync_auto,
                self.sync_interval_min,
            )
        {
            cx.notify();
        }
    }

    fn refresh_sync_configured(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let record = handle
                .spawn(async move { service::sync_config_record(&pool).await })
                .await
                .ok()
                .and_then(|result| result.ok())
                .flatten();
            this.update(cx, |this, cx| this.apply_sync_record(record, cx))
                .ok();
        })
        .detach();
    }

    /// 快速添加：自定义截止日期（全月历 + 时分）。
    fn open_quick_add_due_picker(&mut self, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::QuickAddDue);
        self.date_picker
            .update(cx, |picker, cx| picker.open(self.qa_due, "截止日期", cx));
        cx.notify();
    }

    /// 快速添加：自定义提醒时刻。
    fn open_quick_add_reminder_picker(&mut self, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::QuickAddReminder);
        self.date_picker.update(cx, |picker, cx| {
            picker.open(self.qa_reminder, "提醒时间", cx)
        });
        cx.notify();
    }

    /// 新建抽屉：自定义提醒时刻（结果回写草稿）。
    pub fn open_create_reminder_picker(&mut self, current: Option<i64>, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::CreateReminder);
        self.date_picker
            .update(cx, |picker, cx| picker.open(current, "提醒时间", cx));
        cx.notify();
    }

    fn open_reminder_picker(&mut self, id: i64, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::TaskReminder(id));
        let now = self.now_ms();
        self.date_picker
            .update(cx, |picker, cx| picker.open(Some(now), "提醒时间", cx));
        cx.notify();
    }

    /// 右键「添加评论」：打开多行输入弹层。
    fn open_comment(&mut self, task_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.comment_target = Some(task_id);
        self.comment_leaving = false;
        self.comment_saving = false;
        self.comment_error = None;
        self.comment_presence.open();
        self.comment_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let handle = self.comment_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn close_comment(&mut self, cx: &mut Context<Self>) {
        if self.comment_target.is_none() || self.comment_leaving {
            return;
        }
        self.comment_leaving = true;
        self.comment_presence.begin_leave();
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            this.update(cx, |this, cx| {
                // 退场窗内被重新打开时 presence 已复位，旧定时器不得关掉新弹层。
                if this.comment_leaving && this.comment_presence.is_leaving() {
                    this.comment_target = None;
                    this.comment_leaving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 打开快捷键帮助面板（`?` 与命令面板共用）：复位滚动、播放入场并接管焦点。
    pub(super) fn open_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.help_open = true;
        self.help_scroll = ScrollHandle::new();
        self.help_presence.open();
        // 与 Argus Dialog surface 同口径：打开即把焦点移入卡面，
        // 配合卡上的 focus_trap 圈定 Tab；Esc 根层兜底关闭。
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    /// 关闭快捷键帮助：先播退场再卸载（与确认弹层同口径）。
    fn close_help(&mut self, cx: &mut Context<Self>) {
        if !self.help_open || self.help_leaving {
            return;
        }
        self.help_leaving = true;
        self.help_presence.begin_leave();
        crate::ui::smooth_scroll::cancel(crate::ui::smooth_scroll::glide_key("help"));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            this.update(cx, |this, cx| {
                if this.help_leaving && this.help_presence.is_leaving() {
                    this.help_open = false;
                    this.help_leaving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 关闭项目编辑弹层：先播退场再卸载（保存成功也走这里）。
    fn close_project_edit(&mut self, cx: &mut Context<Self>) {
        if self.edit_project.is_none() || self.edit_project_leaving {
            return;
        }
        self.edit_project_leaving = true;
        self.edit_project_presence.begin_leave();
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(100))
                .await;
            this.update(cx, |this, cx| {
                if this.edit_project_leaving && this.edit_project_presence.is_leaving() {
                    this.edit_project = None;
                    this.edit_project_leaving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    // ───────────────────────────── 偏好 ─────────────────────────────

    // ───────────────────────────── 派生数据 ─────────────────────────────

    // ───────────────────────────── 渲染：壳层 ─────────────────────────────

    // ───────────────────────────── 渲染：页面分发 ─────────────────────────────

    // ───────────────────────────── 渲染：任务表 ─────────────────────────────

    /// 逾期一键顺延（Tauri `rolloverOverdueTasks`）：有具体时刻保留时分，
    /// 零点按 18:00 落；目标 = 今天/明天。
    fn rollover_overdue(&mut self, to_today: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let now = self.now_ms();
        let today_zero = date_utils::start_of_day(now);
        let visible = self.visible_indices_shared();
        let snapshot_tasks = self.snapshot_tasks();
        let ids: Vec<(i64, i64)> = visible
            .iter()
            .filter_map(|index| snapshot_tasks.get(*index))
            .filter(|task| task.done == 0 && task.due_date.is_some_and(|due| due < now))
            .filter_map(|task| task.due_date.map(|due| (task.id, due)))
            .collect();
        if ids.is_empty() {
            self.push_toast("没有逾期任务可顺延", crate::ui::toast::ToastKind::Info, cx);
            return;
        }
        let target_zero = if to_today {
            today_zero
        } else {
            date_utils::add_days(today_zero, 1)
        };
        // 顺延可撤销（Tauri batch-actions 入撤销栈）：按 id 记录原截止时刻。
        let undo_patches: Vec<(i64, TodoTaskUpdateInput)> = ids
            .iter()
            .map(|(id, due)| {
                (
                    *id,
                    TodoTaskUpdateInput {
                        due_date: Some(Some(*due)),
                        ..service::empty_task_update()
                    },
                )
            })
            .collect();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    // 逐条容错：失败不阻断后续，撤销只记成功改动的行（Tauri batch-actions 同口径）。
                    let total = ids.len();
                    let mut failed = 0usize;
                    let mut changed: Vec<i64> = Vec::new();
                    for (id, due) in ids {
                        let target = logic::rollover_due(due, target_zero);
                        match service::set_task_due(&pool, id, Some(target)).await {
                            Ok(()) => changed.push(id),
                            Err(error) => {
                                failed += 1;
                                log::warn!("rollover overdue task {id} failed: {error}");
                            }
                        }
                    }
                    let changed_set: HashSet<i64> = changed.iter().copied().collect();
                    let undo_patches: Vec<(i64, TodoTaskUpdateInput)> = undo_patches
                        .into_iter()
                        .filter(|(id, _)| changed_set.contains(id))
                        .collect();
                    (total, failed, changed.len(), undo_patches)
                })
                .await;
            this.update(cx, move |this, cx| {
                let Ok((total, failed, changed, undo_patches)) = result else {
                    this.push_toast(
                        "顺延失败，请稍后重试".to_string(),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                    cx.notify();
                    return;
                };
                if failed > 0 {
                    this.push_toast(
                        format!("顺延逾期：{total} 条中 {failed} 条失败"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                }
                if changed > 0 {
                    this.push_toast(
                        format!(
                            "已顺延 {changed} 条逾期任务到{}",
                            if to_today { "今天" } else { "明天" }
                        ),
                        crate::ui::toast::ToastKind::Success,
                        cx,
                    );
                    this.reload(cx);
                    this.arm_undo_entry(
                        UndoKind::BatchRestoreFields {
                            patches: undo_patches,
                            label: "顺延".to_string(),
                            next_instances: Vec::new(),
                        },
                        cx,
                    );
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // ───────────────────────────── 渲染：看板 / 日历 / 矩阵 ─────────────────────────────

    /// 每列最多渲染的卡片数（React 看板 `BOARD_PAGE_LIMIT = 60`）。
    const KANBAN_PAGE_LIMIT: usize = 60;

    /// 日历卡片导航头（标题 + 计数 + 上/今天/下；密度条与外观动作在外层工具栏）。
    #[allow(clippy::too_many_arguments)]
    fn calendar_nav_header<P, T, N>(
        &self,
        p: &Palette,
        title: String,
        count: usize,
        prev: P,
        today: T,
        next: N,
        _cx: &mut Context<Self>,
    ) -> AnyElement
    where
        P: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        T: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        N: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(widgets::count_pill(p, count.to_string()))
            .child(div().flex_1())
            .child(
                widgets::icon_button(p, "cal-prev", "icons/chevron-left.svg", 28., false)
                    .on_click(prev),
            )
            .child(widgets::button(p, "cal-today", "今天", ButtonKind::Ghost).on_click(today))
            .child(
                widgets::icon_button(p, "cal-next", "icons/chevron-right.svg", 28., false)
                    .on_click(next),
            )
            .into_any_element()
    }

    // ───────────────────────────── 渲染：详情面板 ─────────────────────────────

    // ───────────────────────────── 渲染：统计 ─────────────────────────────

    // ───────────────────────────── 渲染：回收站 ─────────────────────────────

    // ───────────────────────────── 渲染：设置 / 关于 ─────────────────────────────

    // ───────────────────────────── 渲染：门控与浮层 ─────────────────────────────
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableLayout {
    List,
    Table,
}

impl Render for OrbitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "present-probe")]
        let frame_start = std::time::Instant::now();
        // 日历右栏空态的「新建任务」：下一帧打开创建抽屉（render 才有 window）。
        if let Some(day) = self.pending_calendar_create.take() {
            self.open_create_on_date(day, window, cx);
        }
        if self.pending_create {
            self.pending_create = false;
            self.open_create(window, cx);
        }
        // 减少动效：Argus 全局闸门。GPUI 用该开关自动跳过 AnimationExt 动画；
        // 自定义 motion::duration 也读同一开关（系统动画关闭/标记文件）。
        cx.set_reduce_motion(theme::reduced_motion());
        // 多选集合随可见任务收敛：切项目/快捷视图/筛选/搜索后把已离场的 id 摘掉，
        // 否则批量工具条计数虚高且普通点击会被「有选中」劫持打不开详情（Tauri 同口径）。
        if !self.selected_ids.is_empty() {
            let indices = self.visible_indices_shared();
            let unchanged = self
                .selection_pruned_for
                .borrow()
                .as_ref()
                .is_some_and(|prev| std::rc::Rc::ptr_eq(prev, &indices));
            if !unchanged {
                // 选中集通常远小于可见集：只在可见下标里筛出仍存活的选中 id
                // （HashSet 容量 = 选中数），不为 10 万行整表建 HashSet。
                if let Some(snapshot) = self.snapshot.as_ref() {
                    let mut live: HashSet<i64> = HashSet::with_capacity(self.selected_ids.len());
                    for &index in indices.iter() {
                        if let Some(task) = snapshot.tasks.get(index)
                            && self.selected_ids.contains(&task.id)
                        {
                            live.insert(task.id);
                        }
                    }
                    self.selected_ids.retain(|id| live.contains(id));
                } else {
                    self.selected_ids.clear();
                }
                *self.selection_pruned_for.borrow_mut() = Some(indices);
                if self.selected_ids.is_empty() {
                    self.selection_anchor = None;
                }
            }
        }
        let probes = probe_env();
        crate::startup_trace_once("first_render");
        // 几何探针（只读、生产无感）：`ORBIT_GEOMETRY_PROBE=1` 时打印窗口与
        // 关键规格常量，供验收脚本比对 Argus 基线（标题栏 48 / 页签 32 / 行 36）。
        if !self.geometry_probed && probes.geometry {
            self.geometry_probed = true;
            let bounds = window.bounds();
            let first_frame_ms = crate::PROCESS_START
                .get()
                .map(|start| start.elapsed().as_millis())
                .unwrap_or(0);
            log::info!(
                target: "orbit::geometry",
                "window={}x{} first_frame_ms={} titlebar={} tabs={} nav={} details={} row={} group_header={} table_header={} scale={}",
                bounds.size.width,
                bounds.size.height,
                first_frame_ms,
                theme::TOOLBAR_HEIGHT,
                theme::TAB_BAR_HEIGHT,
                theme::NAV_WIDTH,
                theme::DETAILS_WIDTH,
                theme::row_height(),
                theme::group_header_height(),
                TABLE_HEADER_HEIGHT,
                window.scale_factor(),
            );
        }
        // 历史 `notice = Some(…)` 统一转成右下 Toast：文案归类 + 下一帧出现，
        // 不再常驻状态栏（旧文案不会自动消失，读起来像当前状态）。
        // 确认弹层打开：焦点交给卡片（Enter 确认 / Esc 取消），关闭后归还根。
        if self.confirm.is_some() != self.confirm_was_open {
            self.confirm_was_open = self.confirm.is_some();
            if self.confirm.is_some() {
                self.confirm_started = std::time::Instant::now();
                self.confirm_scroll = ScrollHandle::new();
                self.confirm_presence.open();
                // P0-4：记录打开前的焦点，关闭后归还触发钮/行。两段确认复用同一次
                // 打开的触发点，第二段不得把已卸载的 confirm_focus 覆盖进去。
                if self.confirm_return_focus.is_none() {
                    self.confirm_return_focus = window.focused(cx);
                }
                let handle = self.confirm_focus.clone();
                window.on_next_frame(move |window, cx| {
                    window.focus(&handle, cx);
                });
                // 危险操作冷静期：「请阅读后果（Ns）」按秒走字即可；1s tick
                // 而非 250ms，避免弹层期间整树 4 倍重绘（P14 剩余项）。
                if let Some(hold) = self.confirm.as_ref().map(|confirm| confirm.hold_seconds)
                    && hold > 0
                {
                    let ticks = u32::from(hold);
                    cx.spawn(async move |this, cx| {
                        for _ in 0..ticks {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(1000))
                                .await;
                            if this
                                .update(cx, |this, cx| {
                                    if this.confirm.is_some() {
                                        cx.notify();
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .unwrap_or(false)
                            {
                                continue;
                            }
                            break;
                        }
                    })
                    .detach();
                }
            } else if let Some(handle) = self.confirm_return_focus.take() {
                // 关闭后把焦点还给打开前的触发钮/行（焦点陷阱退出路径）。
                window.on_next_frame(move |window, cx| {
                    window.focus(&handle, cx);
                });
            }
        }
        // 评论/项目编辑关闭后归还根焦点：否则焦点落在已卸载输入框上，全局快捷键失联。
        if self.comment_target.is_some() != self.comment_was_open {
            self.comment_was_open = self.comment_target.is_some();
            if !self.comment_was_open {
                self.restore_root_focus_if_free(window, cx);
            }
        }
        if self.edit_project.is_some() != self.edit_project_was_open {
            self.edit_project_was_open = self.edit_project.is_some();
            if !self.edit_project_was_open {
                self.restore_root_focus_if_free(window, cx);
            }
        }
        if let Some(text) = self.notice.take() {
            let kind = crate::ui::toast::classify(&text);
            self.push_toast(text, kind, cx);
        }
        if self.phase == Phase::Ready {
            // 验收探针：Toast 栈（成功 + 错误两条，亮/暗各采一张）。
            if !self.toast_probed && probes.toast {
                self.toast_probed = true;
                self.push_toast(
                    "已复制任务到「示例项目」",
                    crate::ui::toast::ToastKind::Success,
                    cx,
                );
                self.push_toast(
                    "云同步失败：网络不可达",
                    crate::ui::toast::ToastKind::Error,
                    cx,
                );
            }
            // 验收探针：下一帧发一次真实 Tab，键盘焦点环才会按输入模态显示。
            if self.focus_probe == 0 && probes.focus {
                self.focus_probe = 1;
                window.on_next_frame(|window, cx| {
                    let keystroke = Keystroke::parse("tab").expect("tab 是合法键位");
                    // 第一下离开默认聚焦的搜索框，第二下落在一个按钮上。
                    window.dispatch_keystroke(keystroke.clone(), cx);
                    window.dispatch_keystroke(keystroke, cx);
                });
                cx.notify();
            }
            // 验收探针：批量工具条（选中前 3 条）与 Argus 确认弹层各采一张。
            if !self.batch_probed && probes.batch {
                self.batch_probed = true;
                let visible = self.visible_indices_shared();
                self.selected_ids = visible
                    .iter()
                    .filter_map(|index| self.snapshot_tasks().get(*index))
                    .take(3)
                    .map(|task| task.id)
                    .collect();
                cx.notify();
            }
            if !self.project_edit_probed && probes.project_edit {
                let project = self
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.projects.first().cloned());
                if let Some(project) = project {
                    self.project_edit_probed = true;
                    self.open_project_edit(&project, window, cx);
                }
            }
            if !self.confirm_probed && probes.confirm {
                self.confirm_probed = true;
                let first = self
                    .visible_indices_shared()
                    .first()
                    .copied()
                    .and_then(|index| self.snapshot_tasks().get(index))
                    .map(|task| (task.id, task.title.clone()));
                if let Some((task_id, task_title)) = first {
                    self.confirm = Some(Confirm {
                        title: "删除任务",
                        message: format!(
                            "「{task_title}」会移入回收站，可在回收站恢复。确定删除？"
                        ),
                        label: "删除",
                        kind: ConfirmKind::DeleteTask(task_id),
                        hold_seconds: 0,
                        danger: true,
                    });
                    cx.notify();
                }
            }
        }
        if !self.task_menu_probed && self.phase == Phase::Ready && probes.task_menu {
            self.task_menu_probed = true;
            let first_id = self
                .visible_indices_shared()
                .first()
                .copied()
                .and_then(|index| self.snapshot_tasks().get(index))
                .map(|task| task.id);
            if let Some(task_id) = first_id {
                self.open_task_menu(
                    task_id,
                    MenuAnchor::Point(point(px(420.), px(220.))),
                    window,
                    cx,
                );
            }
        }
        if !self.menu_probed && self.phase == Phase::Ready && probes.menu_more {
            self.menu_probed = true;
            let p = Palette::current(cx);
            let items = self.page_more_items(&p, cx.entity().downgrade());
            let bounds = window.bounds();
            let anchor = point(bounds.size.width - px(180.), px(72.));
            let host = self.menu_host.clone();
            host.update(cx, |host, cx| {
                host.open(MenuAnchor::Point(anchor), items, window, cx)
            });
        }
        if !self.tooltip_probed && self.phase == Phase::Ready && probes.tooltip {
            self.tooltip_probed = true;
            let anchor = Bounds::new(point(px(560.), px(24.)), size(px(120.), px(32.)));
            let host = self.tooltip_host.clone();
            host.update(cx, |host, cx| {
                host.show(SharedString::from("Argus 规格提示浮层"), anchor, cx)
            });
        }
        let p = Palette::current(cx);
        let shell_body: AnyElement = match self.phase {
            Phase::Checking => self.checking_view(cx),
            Phase::Unlock => self.unlock_view(cx),
            Phase::BootFailed => self.boot_failed_view(cx),
            Phase::Ready => {
                // A21：窄窗（<1024）默认收起为 rail；用户手动设置过则以其为准。
                let collapsed = self
                    .prefs
                    .sidebar_collapsed
                    .unwrap_or(window.viewport_size().width < px(1024.));
                let sidebar: AnyElement = if collapsed {
                    self.sidebar_rail(cx)
                } else {
                    let app_entity = cx.entity();
                    let view = self
                        .sidebar_view
                        .get_or_insert_with(|| {
                            cx.new(|cx| sidebar::SidebarView::new(app_entity, cx))
                        })
                        .clone();
                    view.cached(gpui::StyleRefinement::default().size_full())
                        .into_any_element()
                };
                // A8：展开态右缘 8px 热区可拖宽（双击复位默认宽）；拖拽期间只画
                // 预览线（ui::splitter），松手一次性落位，避免逐帧整页重排。
                let target = if collapsed {
                    theme::NAV_RAIL
                } else {
                    self.sidebar_width
                };
                let mut sidebar_box = div().relative().flex_shrink_0().h_full().overflow_hidden();
                sidebar_box = sidebar_box.child(sidebar);
                if !collapsed {
                    let resizing = self
                        .split_preview(cx)
                        .is_some_and(|preview| preview.side == splitter::SplitSide::Sidebar);
                    let app_weak = cx.entity().downgrade();
                    let resize_focus = self.sidebar_resize_focus.clone();
                    sidebar_box = sidebar_box.child(
                        div()
                            .id("sidebar-resize")
                            .group("sidebar-splitter")
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            // Argus layout.rs 170-210：8px 热区 + 2×32 握把，握把平时
                            // 隐藏，hover/drag 时才显示；焦点只服务键盘调宽，不参与显示
                            // （松手后焦点残留会让握把一直亮着），热区本身不整条染色。
                            .w(px(8.))
                            .track_focus(&self.sidebar_resize_focus)
                            .tab_index(0)
                            .role(Role::Splitter)
                            .aria_label("侧栏宽度")
                            .focus_visible(move |style| style.shadow(motion::focus_ring(p.accent)))
                            .cursor(CursorStyle::ResizeLeftRight)
                            .child(
                                div()
                                    .absolute()
                                    .top(relative(0.5))
                                    .mt(px(-16.))
                                    .left(px(3.))
                                    .w(px(2.))
                                    .h(px(32.))
                                    .rounded(px(1.))
                                    .bg(if resizing { p.accent } else { p.stroke_strong })
                                    .when(!resizing, |grip| {
                                        grip.opacity(0.).group_hover("sidebar-splitter", |style| {
                                            style.opacity(1.)
                                        })
                                    }),
                            )
                            // 拖拽跟踪挂全局鼠标监听（见 ui::splitter）：握把只有 8px
                            // 宽，按命中盒派发 move 会在指针略快时丢事件。
                            .child(splitter::drag_surface(
                                resize_focus,
                                move |pointer, window, cx| {
                                    let Some(app) = app_weak.upgrade() else {
                                        return;
                                    };
                                    app.update(cx, |this, cx| {
                                        this.on_split_pointer(
                                            splitter::SplitSide::Sidebar,
                                            pointer,
                                            window,
                                            cx,
                                        )
                                    });
                                },
                            ))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                                let next = match event.keystroke.key.as_str() {
                                    "left" => Some(this.sidebar_width - theme::NAV_KEY_STEP),
                                    "right" => Some(this.sidebar_width + theme::NAV_KEY_STEP),
                                    "home" => Some(theme::NAV_MIN_WIDTH),
                                    "end" => Some(theme::NAV_MAX_WIDTH),
                                    _ => None,
                                };
                                let Some(next) = next else {
                                    return;
                                };
                                this.sidebar_width = theme::clamp_nav_width(next);
                                this.prefs.sidebar_width = Some(this.sidebar_width);
                                this.prefs.save();
                                cx.notify();
                                cx.stop_propagation();
                            })),
                    );
                }
                // Argus 侧栏宽度即时生效（无宽度补间），指示条自己滑动。
                let sidebar: AnyElement = sidebar_box.w(px(target)).into_any_element();
                let content: AnyElement = match self.page {
                    Page::Todo => {
                        // 待办页内容挂到缓存视图：侧栏滚动帧与表格滚动帧不再重建整页骨架，
                        // 表格自身（TodoPage 的后代）通知时只重渲 TodoPage + TableView。
                        let app_entity = cx.entity();
                        let view = self
                            .todo_page_view
                            .get_or_insert_with(|| {
                                cx.new(|cx| {
                                    chrome::ChromeView::new(
                                        chrome::ChromeKind::TodoPage,
                                        app_entity,
                                        cx,
                                    )
                                })
                            })
                            .clone();
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .child(view.cached(gpui::StyleRefinement::default().size_full()))
                            .into_any_element()
                    }
                    Page::Stats => {
                        self.ensure_stats(cx);
                        self.stats_view.clone().into_any_element()
                    }
                    Page::Trash => self.trash_page(cx),
                    Page::Settings => {
                        self.ensure_settings(cx);
                        self.settings_view.clone().into_any_element()
                    }
                    Page::About => self.about_page(cx),
                };
                // Argus 页面入场：250ms、侧导航 24px 纵向滑动、无淡入；位移只搬
                // 绘制不改布局。官方 gpui 无 layout-only 帧探针：切页后先把首帧
                // 保持在满位移，零尺寸 canvas 的 paint 回调确认「真正呈现」后，
                // 下一帧把时钟重锚到呈现时刻（A34-2 等价实现）。
                let total = motion::duration(motion::SLOW).as_secs_f32();
                if self.page_pending && self.page_presented.replace(false) {
                    self.page_pending = false;
                    self.page_switched = std::time::Instant::now();
                }
                let content: AnyElement = if self.page_seq == 0 {
                    content
                } else if total <= 0. {
                    // 减少动效：直接落位，不等首帧探针。
                    self.page_pending = false;
                    content
                } else {
                    let pending = self.page_pending;
                    let elapsed = if pending {
                        0.
                    } else {
                        self.page_switched.elapsed().as_secs_f32()
                    };
                    let progress = (elapsed / total).min(1.);
                    if !pending && progress < 1. {
                        window.request_animation_frame();
                    }
                    let direction = self.page_dir;
                    // Argus widgets.rs 1843：入场位移先吸到整设备像素，逐帧只搬绘制。
                    let scale = window.scale_factor();
                    let shift =
                        (1. - motion::ease_enter()(progress)) * theme::PAGE_ENTER_SHIFT * direction;
                    let shift = (shift * scale).round() / scale;
                    // 包装层必须延续 paper 的 flex 列布局与 flex_1/min_h_0 高度链：
                    // 非 flex 的 size_full() 块级容器会让子页 flex_1 失效，切过页
                    // （page_seq > 0）后待办列表与详情栏塌成卡头高度（列表空白、
                    // 详情占位图标上溢盖住视图切换分段控件）。
                    let mut wrapper = div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .w_full()
                        .child(content);
                    if pending {
                        let presented = self.page_presented.clone();
                        // 零尺寸探针：布局阶段 frame（layout-only）不跑 paint，
                        // 只有真正呈现的一帧才置位并请求下一帧开始入场。
                        wrapper = wrapper.child(
                            canvas(
                                |_, _, _| {},
                                move |_, _, window, _| {
                                    presented.set(true);
                                    window.request_animation_frame();
                                },
                            )
                            .absolute()
                            .size_0(),
                        );
                    }
                    // 官方 GPUI 无绘制期变换：相对定位的 top 偏移做页面推移，
                    // 布局位置不变（vendor paint_transform 退出构建链）。
                    wrapper.top(px(shift)).into_any_element()
                };
                let mut paper = div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .mr(theme::paper_gap())
                    .mb(theme::paper_gap())
                    .rounded(px(theme::paper_radius()))
                    // 与右侧预览栏/新建抽屉同口径：Arke 浮卡描边。
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .shadow(motion::paper_shadow(p.dark))
                    .overflow_hidden();
                // 待办页保留 44px 面板工具行；其他页面直接接内容（各自维护页头）。
                // 动作行含 `WindowControlArea::Drag` 空白命中区，必须随根视图每帧绘制，
                // 不能挂到 `.cached` 视图（缓存复用帧不重放 window_control_hitboxes）。
                if self.page == Page::Todo {
                    paper = paper.child(self.page_bar(window, cx));
                }
                // 底部状态栏已撤（计数与侧栏重复、版本走左下「关于」），内容直接铺满纸面底部。
                paper = paper.child(content);
                // 待办页：任务预览是独立卡片块，与任务列表纸面并排（窄窗右缘覆盖）；
                // 其余页面保持单纸面。
                let main: AnyElement = if self.page == Page::Todo {
                    self.todo_surface(paper, &p, window, cx)
                } else {
                    paper.into_any_element()
                };
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(sidebar)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(main),
                    )
                    .into_any_element()
            }
        };

        // 根级对话框共享遮罩（A29-15）：任一面板仍活跃 → 向满格续播；全部
        // 退场 → 从当前不透明度反向；最后一个面板移除后继续画完 167ms 尾巴。
        let any_active = (self.help_open && !self.help_leaving)
            || (self.comment_target.is_some() && !self.comment_leaving)
            || (self.confirm.is_some() && !self.confirm_leaving)
            || (self.edit_project.is_some() && !self.edit_project_leaving);
        let any_panel = self.help_open
            || self.comment_target.is_some()
            || self.confirm.is_some()
            || self.edit_project.is_some();
        let scrim_now = std::time::Instant::now();
        if any_active {
            self.scrim.show(scrim_now);
        } else if any_panel {
            self.scrim.start_exit(scrim_now);
        } else {
            self.scrim.remove_panel(scrim_now, false);
        }

        let confirm = if self.phase == Phase::Ready {
            self.confirm_overlay(&p, window, cx)
        } else {
            div().into_any_element()
        };

        let mut root_children: Vec<AnyElement> = Vec::new();
        if self.phase == Phase::Ready {
            // 标题栏含原生 WindowControlArea（拖动空白区 + 窗控三键）：官方 gpui 0.3.0
            // 缓存视图复用帧时不重放 window_control_hitboxes，只能随根视图每帧绘制，
            // 否则缓存帧会丢拖动与三键系统命中。
            root_children.push(self.toolbar(window, cx).into_any_element());
        }
        root_children.push(shell_body);
        // 调宽预览线（拖拽期间才渲染）：只通知本视图重绘，不唤醒宿主观察者链。
        root_children.push(self.resize_guide.clone().into_any_element());
        if self.phase == Phase::Ready
            && let Some(options) = self.view_options_overlay(&p, window, cx)
        {
            root_children.push(options);
        }
        // 遮罩位于页面之上、全部对话框之下（Argus 单一共享 Scrim 层同口径）。
        root_children.push(crate::ui::scrim::scrim_layer(&self.scrim, &p, window));
        root_children.push(confirm);
        root_children.push(self.project_edit_overlay(&p, cx));
        if self.phase == Phase::Ready
            && self.page == Page::Settings
            && let Some(overlay) = self
                .settings_view
                .update(cx, |page, cx| page.root_overlay(window, cx))
        {
            root_children.push(overlay);
        }
        if self.phase == Phase::Ready {
            if let Some(search) = self.search_overlay.clone() {
                root_children.push(search.into_any_element());
            }
            if let Some(create) = self.create_view.clone() {
                root_children.push(create.into_any_element());
            }
            if let Some(plan) = self.plan_day_view.clone() {
                root_children.push(plan.into_any_element());
            }
            if let Some(labels) = self.label_manager_view.clone() {
                root_children.push(labels.into_any_element());
            }
            if let Some(filters) = self.saved_filter_view.clone() {
                root_children.push(filters.into_any_element());
            }
            if let Some(review) = self.review_view.clone() {
                root_children.push(review.into_any_element());
            }
            if let Some(triage) = self.triage_view.clone() {
                root_children.push(triage.into_any_element());
            }
            if let Some(weekly) = self.weekly_review_view.clone() {
                root_children.push(weekly.into_any_element());
            }
            if let Some(command) = self.command_view.clone() {
                root_children.push(command.into_any_element());
            }
            // 撤销条（右下 20/40、380 宽）：在场走上移淡入，收起进入 120ms 退场窗
            // （右滑淡出，与 Toast 退场同曲线），窗内残影为纯静态卡面、不拦点击。
            if let Some(undo) = self.undo_delete.as_ref() {
                root_children.push(
                    div()
                        .absolute()
                        .right(px(20.))
                        .bottom(px(40.))
                        .w(px(380.))
                        .child(self.undo_bar(&p, undo, true, cx))
                        .into_any_element(),
                );
            } else if let Some(exit) = self.undo_exit.as_ref() {
                let elapsed_ms = exit.at.elapsed().as_secs_f32() * 1000.;
                let pose = crate::ui::toast::toast_exit_pose(elapsed_ms, theme::reduced_motion());
                if !pose.done {
                    window.request_animation_frame();
                    root_children.push(
                        div()
                            .absolute()
                            .right(px(20.))
                            .bottom(px(40.))
                            .w(px(380.))
                            .child(
                                div()
                                    .relative()
                                    .left(px(pose.offset_x))
                                    .opacity(pose.opacity)
                                    .child(self.undo_bar(&p, &exit.entry, false, cx)),
                            )
                            .into_any_element(),
                    );
                }
            }
            root_children.push(self.toast_layer(&p, window, cx));
            root_children.push(self.shortcut_help_overlay(&p, cx));
            root_children.push(self.date_picker.clone().into_any_element());
            // 详情日期选择器挂根层：全窗遮罩 + 不被 348px 详情卡 overflow 裁切。
            if let Some(view) = self.detail_view.clone() {
                root_children.push(view.read(cx).date_picker_overlay().into_any_element());
                // 详情描述悬浮预览同样挂根层：浮层落在描述区左侧（Tauri
                // Popover 同口径），不受详情卡 overflow_hidden 裁切。
                if let Some(preview) =
                    view.update(cx, |drawer, cx| drawer.render_desc_preview(window, cx))
                {
                    root_children.push(preview);
                }
            }
            // 保存筛选器日期选择器挂根层：全窗遮罩，不被 520 弹层滚动区裁切。
            if let Some(view) = self.saved_filter_view.clone() {
                root_children.push(view.read(cx).date_picker_overlay().into_any_element());
            }
            root_children.push(self.comment_overlay(&p, cx));
            root_children.push(self.tooltip_host.clone().into_any_element());
            // 菜单最后挂：独立 overlay，盖住页面与对话框。
            root_children.push(self.menu_host.clone().into_any_element());
            // listbox 不属菜单：与菜单宿主分离，挂在最上层（Argus 同层级）。
            root_children.push(self.select_host.clone().into_any_element());
            // 退出前同步：阻塞遮罩盖住页面与全部弹层（Tauri `sync-exit-start` 同语义）。
            if self.quitting {
                root_children.push(
                    div()
                        .id("quit-sync-mask")
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(p.scrim)
                        .occlude()
                        .role(Role::Dialog)
                        .aria_label("正在同步并退出")
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(SPACE_MD))
                                .rounded(px(crate::theme::radius_card()))
                                .border_1()
                                .border_color(p.stroke_strong)
                                .bg(p.flyout)
                                .p(px(SPACE_XXL))
                                .child(crate::ui::spinner::spinner(&p, 24.))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_SM))
                                        .text_color(p.ink)
                                        .child("正在同步，完成后自动退出…"),
                                )
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .text_color(p.muted)
                                        .child("退出前同步最多等待 12 秒"),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }

        let root = div()
            .id("orbit-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .text_color(p.ink)
            .font(theme::fonts::ui_font())
            .text_size(crate::theme::font(FONT_SM))
            // 飞书规范正文行高 15/24 = 1.6。
            .line_height(relative(theme::line_height()))
            .track_focus(&self.focus)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, window, cx| {
                    // 分隔条调宽的松手收尾由 ui::splitter 的全局监听负责（不依赖命中盒）。
                    if let Some(view) = this.table_view.clone() {
                        view.update(cx, |view, cx| view.end_column_resize(cx));
                    }
                    // 拖拽落点外松手兜底：松手当帧先让 on_drop 消费落点，下一帧
                    // 再清残留的插入线/时间轴预览（docs/46 F6 登记项）。延迟到
                    // 下一帧可避免与 on_drop 的先后顺序不确定导致吃掉落点。
                    let weak = cx.entity().downgrade();
                    window.on_next_frame(move |_window, cx| {
                        weak.update(cx, |this, cx| {
                            let mut changed = false;
                            if this.drag_hover.take().is_some() {
                                changed = true;
                            }
                            if this.project_drag_hover.take().is_some() {
                                changed = true;
                            }
                            if this.ungrouped_drag_hover.take().is_some() {
                                changed = true;
                            }
                            if this.timeline_preview.take().is_some() {
                                changed = true;
                            }
                            if this.timeline_drag_origin.take().is_some() {
                                changed = true;
                            }
                            if changed {
                                cx.notify();
                            }
                        })
                        .ok();
                    });
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let modifiers = &event.keystroke.modifiers;
                // 退出前同步期间整窗阻塞：不再执行全局快捷键或列表导航。
                if this.quitting {
                    return;
                }
                // 视图选项浮层打开时独占键盘：Esc 先收起，Tab/方向键在 10 个
                // 控件间循环，Enter/Space 激活当前槽位；其余快捷键不穿透。
                if this.view_options_open {
                    match key {
                        "escape" => {
                            this.close_view_options(window, cx);
                            cx.stop_propagation();
                        }
                        "tab" => {
                            let delta = if modifiers.shift { -1 } else { 1 };
                            this.view_options_focus_idx =
                                logic::view_options_focus_step(this.view_options_focus_idx, delta);
                            this.view_options_keyboard = true;
                            cx.notify();
                            cx.stop_propagation();
                        }
                        "down" | "right" => {
                            this.view_options_focus_idx =
                                logic::view_options_focus_step(this.view_options_focus_idx, 1);
                            this.view_options_keyboard = true;
                            cx.notify();
                            cx.stop_propagation();
                        }
                        "up" | "left" => {
                            this.view_options_focus_idx =
                                logic::view_options_focus_step(this.view_options_focus_idx, -1);
                            this.view_options_keyboard = true;
                            cx.notify();
                            cx.stop_propagation();
                        }
                        "home" => {
                            this.view_options_focus_idx = 0;
                            this.view_options_keyboard = true;
                            cx.notify();
                            cx.stop_propagation();
                        }
                        "end" => {
                            this.view_options_focus_idx = logic::VIEW_OPTIONS_FOCUS_COUNT - 1;
                            this.view_options_keyboard = true;
                            cx.notify();
                            cx.stop_propagation();
                        }
                        "enter" | "space" => {
                            let index = this.view_options_focus_idx;
                            this.activate_view_option(index, window, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                    return;
                }
                // 设置页全窗模态（同步恢复 / CSV 导入）独占键盘：只响应 Esc 关闭，
                // 阻断全局快捷键/列表导航，避免弹层上叠出新建抽屉或切页。
                if this.page == Page::Settings && this.settings_view.read(cx).overlay_open() {
                    if key == "escape" {
                        this.settings_view
                            .update(cx, |page, cx| page.dismiss_overlay(cx));
                        cx.stop_propagation();
                    }
                    return;
                }
                // 菜单/确认弹层独占键盘：根层不再执行全局快捷键或列表导航，
                // 否则菜单开着按 Ctrl+N/P/F 会叠出抽屉。
                if this.confirm.is_some()
                    || this.menu_host.read(cx).is_open()
                    || this.select_host.read(cx).is_open()
                {
                    return;
                }
                // 页内瞬态弹层（帮助/搜索/命令面板/日期选择/各业务抽屉）独占前台：
                // 只放行 Esc 给统一下面的关闭链，其余全局快捷键/列表导航一律不触发，
                // 防止弹层上再叠新建抽屉、切页或二次搜索。
                if this.page_overlay_open(cx) && key != "escape" {
                    return;
                }
                // Shift+F10 / 菜单键：对当前光标行唤起任务菜单（Tauri 同键位）。
                if this.phase == Phase::Ready
                    && this.page == Page::Todo
                    && ((key == "f10" && modifiers.shift) || key == "menu")
                {
                    let target = this.cursor.or(this.selected_task).or_else(|| {
                        let snapshot = this.snapshot.as_ref()?;
                        this.visible_rows().iter().find_map(|row| match row {
                            ListRow::Task(task_index) => {
                                snapshot.tasks.get(*task_index).map(|task| task.id)
                            }
                            _ => None,
                        })
                    });
                    if let Some(id) = target {
                        this.open_task_menu(
                            id,
                            MenuAnchor::Point(window.mouse_position()),
                            window,
                            cx,
                        );
                        cx.stop_propagation();
                        return;
                    }
                }
                // 页内弹层 Esc 必须在列表导航之前关闭（R59 UI 审计：否则待办页
                // 根焦点按 Esc 会被 keyboard_act 先清选区，弹层永远关不掉）。
                if key == "escape" && this.dismiss_page_overlay_on_escape(window, cx) {
                    cx.stop_propagation();
                    return;
                }
                // 列表键盘导航（j/k/↑↓/Enter/Space/x/Delete）；焦点在文本输入时让位。
                if this.phase == Phase::Ready
                    && this.page == Page::Todo
                    && !modifiers.control
                    && !modifiers.alt
                    && this.keyboard_nav_ok(window, cx)
                    && this.keyboard_nav_key(key, modifiers.shift, window, cx)
                {
                    cx.stop_propagation();
                    return;
                }
                if modifiers.control && key == "p" {
                    this.open_command_palette(window, cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "k" {
                    this.open_global_search(window, cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "z" {
                    // 字段级撤销：焦点在文本输入时交给 InputState 的 undo 绑定，
                    // 根层不拦截；否则才撤销「上一次删除」。
                    if this.text_field_focused(window, cx) {
                        return;
                    }
                    this.undo_last_delete(cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "f" {
                    let handle = this.search.read(cx).focus_handle(cx);
                    window.focus(&handle, cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "n" {
                    this.open_create(window, cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "r" {
                    this.reload(cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "," {
                    this.switch_page(Page::Settings, cx);
                    cx.stop_propagation();
                } else if modifiers.control && key == "tab" {
                    // Argus/Ctrl+Tab：循环切页（Shift 反向）。
                    let len = Page::ALL.len();
                    let current = Page::ALL
                        .iter()
                        .position(|page| *page == this.page)
                        .unwrap_or(0);
                    let next = if modifiers.shift {
                        (current + len - 1) % len
                    } else {
                        (current + 1) % len
                    };
                    this.switch_page(Page::ALL[next], cx);
                    cx.stop_propagation();
                } else if modifiers.control
                    && !modifiers.shift
                    && !modifiers.alt
                    && let Some(index) = crate::logic::page_shortcut_index(key)
                {
                    // Ctrl+1..9 直达页签（Ctrl+0 不匹配，避免 u8 下溢 panic）。
                    if let Some(page) = Page::ALL.get(index).copied() {
                        this.switch_page(page, cx);
                        cx.stop_propagation();
                    }
                } else if (key == "?" || (key == "/" && modifiers.shift))
                    && !modifiers.control
                    && !modifiers.alt
                {
                    // 文本输入里 `?` 是正常字符（Tauri title-bar 同豁免）。
                    if this.text_field_focused(window, cx) {
                        return;
                    }
                    if this.help_open {
                        this.close_help(cx);
                    } else {
                        this.open_help(window, cx);
                    }
                    cx.stop_propagation();
                } else if key == "escape" {
                    // 弹层关闭已由上面的 dismiss_page_overlay_on_escape 统一处理；
                    // 此处仅兜底焦点在输入框时的快速添加重置 / 列表关键词清空。
                    if this.quick_add.read(cx).focus_handle(cx).is_focused(window) {
                        this.reset_quick_add(window, cx);
                    } else if !this.keyword.is_empty() {
                        this.keyword.clear();
                        this.search
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        this.sync_views(cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
            }))
            .children(root_children);
        #[cfg(feature = "present-probe")]
        if probe_env().frame_trace
            && let Some(collector) = self.present_collector.as_mut()
        {
            use ::gpui::profiler::journal::{
                ForegroundEvent, ForegroundJournalEntry, IntervalBoundary,
            };
            use std::fmt::Write as _;
            // 探针单帧合并为一条日志：逐条 log::info 写盘会把渲染期测成 1ms+。
            let mut line = String::with_capacity(512);
            for entry in collector.collect_unseen().entries {
                match entry {
                    ForegroundJournalEntry::Boundary(IntervalBoundary::Presented(presented)) => {
                        let present_us = presented.presentation.present_duration().as_micros();
                        let frame_us = presented
                            .dirty_to_present_duration()
                            .map(|duration| duration.as_micros())
                            .unwrap_or(0);
                        let phases = presented.frame.phases;
                        let _ = write!(
                            line,
                            "present_us={present_us} frame_us={frame_us} rl_us={} pp_us={} pt_us={} draw_us={} ",
                            phases.request_layout.as_micros(),
                            phases.prepaint.as_micros(),
                            phases.paint.as_micros(),
                            presented.frame.draw_duration().as_micros(),
                        );
                    }
                    ForegroundJournalEntry::Event(ForegroundEvent::View(view)) => {
                        let _ = write!(
                            line,
                            "view={} phase={} self_us={} span_us={} ",
                            view.name,
                            view.phase.as_str(),
                            view.self_duration.as_micros(),
                            view.end.saturating_duration_since(view.start).as_micros(),
                        );
                    }
                    _ => {}
                }
            }
            let render_us = frame_start.elapsed().as_micros();
            let _ = write!(line, "render_us={render_us}");
            log::info!(target: "orbit::frame", "{line}");
        }
        root
    }
}

// ───────────────────────────── 纯函数 ─────────────────────────────

fn project_color(hex: &str) -> Hsla {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return Hsla::from(rgb(crate::theme::todo_accent_hex()));
    }
    u32::from_str_radix(value, 16)
        .map(|value| Hsla::from(rgb(value)))
        .unwrap_or_else(|_| Hsla::from(rgb(crate::theme::todo_accent_hex())))
}

fn priority_label(level: i32) -> &'static str {
    match level.clamp(0, 5) {
        0 => "无",
        1 => "低",
        2 => "中",
        3 => "高",
        4 => "紧急",
        _ => "最高",
    }
}

fn format_weekday(label: &str) -> String {
    // 兼容 `date_utils::format_day_label_at` 的「M月D日」输出：图表只显示星期。
    label.to_string()
}

fn month_start(ms: i64) -> i64 {
    let dt = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now)
        .date_naive();
    let first = NaiveDate::from_ymd_opt(dt.year(), dt.month(), 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
    Local
        .from_local_datetime(&first.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .map(|value| value.timestamp_millis())
        .unwrap_or(ms)
}

fn shift_month(ms: i64, delta: i32) -> i64 {
    let dt = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now)
        .date_naive();
    let mut year = dt.year();
    let mut month = dt.month() as i32 + delta;
    while month > 12 {
        month -= 12;
        year += 1;
    }
    while month < 1 {
        month += 12;
        year -= 1;
    }
    let first = NaiveDate::from_ymd_opt(year, month as u32, 1)
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
    Local
        .from_local_datetime(&first.and_hms_opt(0, 0, 0).unwrap())
        .single()
        .map(|value| value.timestamp_millis())
        .unwrap_or(ms)
}

/// 用系统默认浏览器打开 URL（关于·开源组件详情「打开主页」）。
fn open_url_with_shell(url: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt as _;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let operation: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let target: Vec<u16> = std::ffi::OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priority_labels_cover_all_levels() {
        assert_eq!(priority_label(0), "无");
        assert_eq!(priority_label(3), "高");
        assert_eq!(priority_label(5), "最高");
        assert_eq!(priority_label(9), "最高");
    }

    #[test]
    fn month_grid_helpers_are_monotonic() {
        let ms = month_start(1_700_000_000_000);
        let next = shift_month(ms, 1);
        assert!(next > ms);
        let back = shift_month(next, -1);
        assert_eq!(month_start(back), month_start(ms));
    }

    #[test]
    fn project_color_falls_back_to_accent() {
        let color = project_color("#3B82F6");
        let _ = color;
        let fallback = project_color("bogus");
        let accent = Hsla::from(rgb(crate::theme::todo_accent_hex()));
        assert_eq!(fallback, accent);
    }
}
