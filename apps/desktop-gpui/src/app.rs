//! 主壳：Argus 视觉基线的 orbit 桌面壳。
//!
//! 结构照 Argus `layout.rs`：
//! ```text
//! ┌ 48 标题栏：品牌 184 | 居中搜索(≤480) | 动作钮 | 窗口按钮 46×32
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
    TodoProject, TodoProjectUpdateInput, TodoTask, TodoTaskLabelCreateInput, TodoTaskListItem,
    TodoTaskUpdateInput,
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
use crate::theme::{self, Palette, mix};
use crate::ui::menu::{MenuAnchor, MenuHost, MenuIconButton, MenuItem as OrbitMenuItem, MenuItems};
use crate::ui::motion;
use crate::ui::select::SelectHost;
use crate::ui::shell;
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

/// 任务状态串 → 筛选位（脏值回落待处理，与看板分组口径一致）。
fn status_of(status: &str) -> u8 {
    match status {
        "doing" => status_bit(1),
        "done" => status_bit(2),
        _ => status_bit(0),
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
const FAVORITE_COLOR: u32 = 0xFACC15;
const DONE_COLOR: u32 = 0x22C55E;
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
            CalendarSubMode::Timeline => "时间轴",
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

    fn label(self) -> &'static str {
        match self {
            CalendarDateField::Due => "按截止",
            CalendarDateField::Start => "按开始",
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
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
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
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
    today_end: i64,
    /// 四象限下标（Rc：render 每帧只克隆指针，不复制下标数组）。
    quadrants: [std::rc::Rc<Vec<usize>>; 4],
    sizes: [std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>; 4],
}

/// 日历按日索引缓存（P2）：键 = 视图任务 Rc + 日期口径；月/周/年/议程共用。
struct CalendarIndex {
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
    field: CalendarDateField,
    by_day: HashMap<String, Vec<usize>>,
}

/// 日历右栏派生缓存：键 = 任务 Rc（持有引用防地址复用）+ 档位 + 范围首日 + 口径 + 今天。
struct CalendarPanelCache {
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
    sub_mode: CalendarSubMode,
    range_start: i64,
    field: CalendarDateField,
    today: i64,
    rows: std::rc::Rc<Vec<CalendarPanelRow>>,
    sizes: std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    total: usize,
    title: String,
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
            .rounded(px(theme::RADIUS_SM))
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
}

/// 项目颜色预设（与 Tauri `PRESET_10` 逐字一致）。
const PROJECT_COLORS: [&str; 10] = [
    "#EF4444", "#F59E0B", "#22C55E", "#3B82F6", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
    "#6366F1", "#6B7280",
];

/// 项目回顾节奏档（天；0 = 关闭）。
const REVIEW_CHOICES: [(i64, &str); 4] = [(0, "关闭"), (7, "每周"), (14, "每两周"), (30, "每月")];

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
}

#[derive(Clone)]
struct UndoEntry {
    kind: UndoKind,
    token: u64,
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

pub struct OrbitApp {
    dark: bool,
    theme_mode: String,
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
    selection: Selection,
    phase: Phase,
    error: Option<SharedString>,
    service: CoreService,
    db: Option<SqlitePool>,
    snapshot: Option<Snapshot>,
    /// 快照代次：reload 换入新快照时自增，列表派生缓存据此失效。
    snapshot_rev: u64,
    /// 快照任务 id → 下标（批量撤销/全选判定 O(1) 查表，P1）。
    /// 任务 id → 快照下标（随快照在后台构建，`Arc` 克隆零拷贝）。
    task_by_id: std::sync::Arc<std::collections::HashMap<i64, usize>>,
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
    /// 每个项目「含全部后代」的未完成数（N4：侧栏行 O(1) 查，快照代次失效）。
    project_undone_totals: std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, i64>>)>>,
    /// 时间轴按天分组（可见任务 Rc + 范围键；渲染帧零克隆）。
    timeline_cache: TimelineCache,
    /// 到期回顾项目 id 集：键 = (snapshot_rev, 今天 day index)。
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
    selected_task: Option<i64>,
    /// C6：当前打开右键菜单的任务（表格行画 1px 描边，菜单关闭即清）。
    pub(crate) context_row: Option<i64>,
    details_open: bool,
    /// 详情面板宽度（Argus 可拖 248–520；默认 348，落盘 settings.json）。
    details_width: f32,
    /// 详情面板拖拽起点：(按下时指针 x, 起始宽度)。
    details_drag: Option<(f32, f32)>,
    /// 详情分隔条键盘焦点（←/→/Home/End 调宽）。
    details_resize_focus: FocusHandle,
    /// 侧栏展开宽度（150–320；默认 184，落盘 settings.json）。
    sidebar_width: f32,
    /// 侧栏拖拽起点：(按下时指针 x, 起始宽度)。
    sidebar_drag: Option<(f32, f32)>,
    /// 侧栏分隔条键盘焦点（←/→/Home/End 调宽）。
    sidebar_resize_focus: FocusHandle,
    /// 项目拖拽落点（悬停项目 id / 意图 / 上下半区）；None = 未拖拽。
    project_drag_hover: Option<ProjectDragHover>,
    /// 项目拖拽起点指针 x（横移阈值判定用）。
    project_drag_origin_x: Option<f32>,
    /// 项目拖拽当前横移量（on_drop 时读取，避免依赖鼠标位置）。
    project_drag_delta_x: f32,
    show_new_project: bool,
    collapsed: HashSet<String>,
    /// 侧栏项目树的折叠集合（项目本地 id）。与列表段头 `collapsed` 分开，
    /// 避免折叠项目把任务列表的派生缓存一起作废。
    collapsed_projects: HashSet<i64>,
    /// 侧栏「已归档」折叠区是否展开（默认收起，与 Tauri 同口径）。
    archived_open: bool,
    /// 项目编辑弹层（None = 关闭）。
    edit_project: Option<EditProjectState>,
    /// 工具栏筛选（与 Tauri `task-panel.tsx` 的 status/priority 筛选同语义）：
    /// 状态位掩码：bit0 待处理 / bit1 进行中 / bit2 已完成；0 = 不限（可多选）。
    status_filter: u8,
    /// 优先级筛选（0..=5；None = 不限）。
    priority_filter: Option<i32>,
    /// 标签筛选（标签 id；None = 不限）。来源：全局搜索的标签结果。
    label_filter: Option<i64>,
    /// 关于页当前分类。
    about_tab: AboutTab,
    trash: Vec<TodoTask>,
    trash_retention: i64,
    trash_loaded: bool,
    confirm: Option<Confirm>,
    /// 确认弹层正在播 167ms 退场（结束后才清空 confirm）。
    confirm_leaving: bool,
    /// 确认弹层焦点：打开时移到卡片，Enter 确认 / Esc 取消（键盘可用）。
    confirm_focus: FocusHandle,
    confirm_was_open: bool,
    /// 确认弹层打开时刻（危险操作冷静期倒计时起点）。
    confirm_started: std::time::Instant,
    /// 快捷键帮助面板（`?` 呼出）。
    help_open: bool,
    notice: Option<SharedString>,
    /// 搜索防抖代次：旧 timer 醒来发现代次已变就丢弃（避免每键全量重建）。
    search_seq: u64,
    /// 右下角操作反馈（Argus Toast 栈；独立宿主，ticker 只重绘自身，P14）。
    toast_host: Entity<crate::ui::toast::ToastHost>,
    /// 验收探针：Toast 场景只推一次。
    toast_probed: bool,
    /// 验收探针：0 未开始 / 1 等下一帧 / 2 已发 Tab。
    focus_probe: u8,
    /// 验收探针：批量条 / 确认弹层各只开一次。
    batch_probed: bool,
    confirm_probed: bool,
    /// 键盘光标行（j/k 移动；与详情选中态分开，避免每移一格都拉详情）。
    cursor: Option<i64>,
    /// 主列表虚拟滚动句柄：键盘移动时把选中行滚进视野。
    list_scroll: VirtualListScrollHandle,
    /// 日历议程虚拟滚动句柄。
    agenda_scroll: VirtualListScrollHandle,
    /// 回收站虚拟滚动句柄。
    trash_scroll: VirtualListScrollHandle,
    /// 多选行 id（x / Ctrl+点击 / Shift+点击区间）；批量工具条据此显隐。
    selected_ids: HashSet<i64>,
    /// 屏幕上可见的撤销条（5 秒后自动收起；历史项仍在 `undo_stack`）。
    undo_delete: Option<UndoEntry>,
    /// 撤销历史（Tauri undo-stack 同口径：30 条 LIFO，软删/批量/顺延/排程共用）。
    undo_stack: std::collections::VecDeque<UndoEntry>,
    /// 自写事件抑制：乐观补丁写过的任务 id → 记录时刻。db-change 回来时
    /// 同一行的 Update 事件不再触发全量 reload（快照已是真值）；5s 窗口。
    self_events: std::cell::RefCell<HashMap<i64, std::time::Instant>>,
    undo_seq: u64,
    calendar_month: i64,
    calendar_day: Option<i64>,
    /// 日历密度档（月/周/时间轴/年/议程）。
    calendar_sub_mode: CalendarSubMode,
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
    /// 表格行模型的数据代次（持有 tasks Rc 防地址复用；选中态变化不触发 set_data，P6）。
    table_data: Option<std::rc::Rc<Vec<TodoTaskListItem>>>,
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
    flip_generation: u64,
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
    /// 手动同步是否在途（标题栏按钮进入「同步中」态；完成后刷新）。
    syncing: bool,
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
        label: String,
        count: usize,
        today: bool,
    },
    Task {
        /// 任务在缓存 `tasks` 中的下标（行渲染借用全量字段，不复制）。
        task_index: usize,
        time: String,
    },
}

/// 议程档派生缓存：键 = 任务 Rc + 月份 + 日期口径（含行高与总数）。
struct AgendaCache {
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
    month: i64,
    field: CalendarDateField,
    rows: std::rc::Rc<Vec<AgendaRow>>,
    sizes: std::rc::Rc<Vec<gpui_kit::Size<gpui_kit::Pixels>>>,
    total: usize,
    /// 列表内容总高（滚动条 content；构建时一次算好）。
    content_height: f32,
}

/// 项目映射缓存：snapshot_rev + 共享映射（任务行/日历行 O(1) 查询）。
type ProjectMapCache = std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, (String, Hsla)>>)>>;
/// 时间轴按天分组缓存：键 =（可见任务 Rc 身份, 范围首日, 天数）。
///
/// 时间轴档每帧都会重绘；先前实现每帧遍历全部可见任务并 `task.clone()` 入
/// by_day，再逐日整表 clone（50k 库滚动时 p95 被这条路径抬高）。按引用身份
/// 缓存后，仅在行模型或范围变化时重建一次。
type TimelineCache = std::cell::RefCell<
    Option<(
        std::rc::Rc<Vec<TodoTaskListItem>>,
        i64,
        i64,
        std::rc::Rc<HashMap<i64, Vec<(TodoTaskListItem, logic::TaskTimeBlock)>>>,
    )>,
>;

/// 标签映射缓存：snapshot_rev + 共享映射（行内标签 O(1)，不再逐行线性扫标签表）。
type LabelMapCache = std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, (String, Hsla)>>)>>;

/// 侧栏/快速添加/统计的派生缓存类型（键 + 共享只读数据）。
type SavedFilterCache = std::cell::RefCell<
    Option<(
        u64,
        std::rc::Rc<Vec<(i64, String, Option<logic::SavedFilterConditions>)>>,
    )>,
>;
type ProjectScopeCache =
    std::cell::RefCell<Option<(u64, std::rc::Rc<HashMap<i64, std::rc::Rc<HashSet<i64>>>>)>>;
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
    /// 只影响行构建的偏好子集（hide_done / sort_key / 方向）：侧栏宽、
    /// 表格列宽、看板分组等变化不再连带重跑 50k 过滤+排序。
    rows_key: (bool, SortKey, SortDir),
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
    /// 行模型引用的可见任务（唯一副本；列表行与各视图投影共用同一份）。
    tasks: std::rc::Rc<Vec<TodoTaskListItem>>,
    /// 行高数组（v_virtual_list 需要 Rc<Vec<Size>>；随行缓存一次构建）。
    sizes: std::rc::Rc<Vec<Size<Pixels>>>,
    /// 列表内容总高（滚动条 content 与虚拟列表共用；不再每帧求和）。
    content_height: f32,
    /// 任务行计数与已完成数（卡片头每帧读取，不再折叠全量行）。
    task_count: i64,
    done_count: i64,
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
    task_menu: bool,
    menu_more: bool,
    tooltip: bool,
}

fn probe_env() -> &'static ProbeEnv {
    static PROBE_ENV: std::sync::OnceLock<ProbeEnv> = std::sync::OnceLock::new();
    PROBE_ENV.get_or_init(|| ProbeEnv {
        geometry: std::env::var_os("ORBIT_GEOMETRY_PROBE").is_some(),
        toast: std::env::var("ORBIT_START_TOAST").is_ok_and(|value| value == "1"),
        focus: std::env::var("ORBIT_START_FOCUS").is_ok_and(|value| value == "1"),
        batch: std::env::var("ORBIT_START_BATCH").is_ok_and(|value| value == "1"),
        confirm: std::env::var("ORBIT_START_CONFIRM").is_ok_and(|value| value == "1"),
        task_menu: std::env::var("ORBIT_START_TASK_MENU").is_ok_and(|value| value == "1"),
        menu_more: std::env::var("ORBIT_START_MENU").is_ok_and(|value| value == "more"),
        tooltip: std::env::var_os("ORBIT_START_TOOLTIP").is_some(),
    })
}

impl OrbitApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = settings::load();
        let dark = settings::initial_dark().unwrap_or_else(|| {
            matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
        });
        theme::set_font_scale(settings.font_scale());
        // 截图辅助：ORBIT_START_FONT_WEIGHT=0..4 直接以指定字重启动（60 号证据图）。
        let weight_level = std::env::var("ORBIT_START_FONT_WEIGHT")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(settings.font_weight_level);
        theme::set_font_weight_level(weight_level);
        theme::set_follow_system_accent(settings.follow_system_accent);
        theme::set_accent_override(
            settings
                .accent_color
                .as_deref()
                .and_then(settings::parse_hex_color),
        );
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
            _ => Selection::QuickView(QuickView::All),
        };
        let archived_open = std::env::var_os("ORBIT_START_ARCHIVED_OPEN").is_some();
        let focus = cx.focus_handle();
        let confirm_focus = cx.focus_handle();
        let details_resize_focus = cx.focus_handle();
        let sidebar_resize_focus = cx.focus_handle();
        let sidebar_width = prefs
            .sidebar_width
            .map(theme::clamp_nav_width)
            .unwrap_or(theme::NAV_WIDTH);

        let service = CoreService::new();
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("输入主密码…")
                .masked(true)
        });
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索任务名称、项目或标签"));
        let quick_add = cx.new(|cx| InputState::new(window, cx).placeholder("添加任务，回车创建…"));
        let new_project = cx.new(|cx| InputState::new(window, cx).placeholder("新项目名称…"));
        let edit_project_title = cx.new(|cx| InputState::new(window, cx).placeholder("项目名称…"));
        let detail_title = cx.new(|cx| InputState::new(window, cx).placeholder("任务标题…"));
        let detail_desc = cx.new(|cx| TextareaState::new(window, cx).placeholder("补充描述…"));
        let date_picker = cx.new(DatePicker::new);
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
        let select_host = cx.new(SelectHost::new);
        cx.set_global(crate::ui::select::SelectHostGlobal(select_host.clone()));
        let tooltip_host = cx.new(|_| TooltipHost::new());
        cx.set_global(crate::ui::tooltip::TooltipHostGlobal(tooltip_host.clone()));

        let encrypted = service::master_auth_has(&service.data_dir);
        let mut this = Self {
            dark,
            theme_mode: settings.theme_mode.clone(),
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
            selection,
            phase: Phase::Checking,
            error: None,
            service,
            db: None,
            snapshot: None,
            snapshot_rev: 0,
            task_by_id: std::sync::Arc::new(std::collections::HashMap::new()),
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
            project_undone_totals: std::cell::RefCell::new(None),
            timeline_cache: std::cell::RefCell::new(None),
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
            selected_task: None,
            context_row: None,
            details_open: true,
            details_width: theme::clamp_details_width(
                settings.details_width,
                f32::from(window.viewport_size().width),
            ),
            details_drag: None,
            details_resize_focus,
            sidebar_width,
            sidebar_drag: None,
            sidebar_resize_focus,
            project_drag_hover: None,
            project_drag_origin_x: None,
            project_drag_delta_x: 0.,
            show_new_project: false,
            collapsed: settings.collapsed_sections.iter().cloned().collect(),
            collapsed_projects: settings.collapsed_projects.iter().copied().collect(),
            archived_open,
            edit_project: None,
            status_filter: 0,
            priority_filter: None,
            label_filter: None,
            about_tab,
            trash: Vec::new(),
            trash_retention: 0,
            trash_loaded: false,
            confirm: None,
            confirm_leaving: false,
            confirm_focus,
            confirm_was_open: false,
            confirm_started: std::time::Instant::now(),
            help_open: false,
            notice: None,
            search_seq: 0,
            toast_host: cx.new(|_| crate::ui::toast::ToastHost::new()),
            toast_probed: false,
            focus_probe: 0,
            batch_probed: false,
            confirm_probed: false,
            cursor: None,
            list_scroll: VirtualListScrollHandle::new(),
            agenda_scroll: VirtualListScrollHandle::new(),
            trash_scroll: VirtualListScrollHandle::new(),
            selected_ids: HashSet::new(),
            undo_delete: None,
            undo_stack: std::collections::VecDeque::new(),
            self_events: std::cell::RefCell::new(HashMap::new()),
            undo_seq: 0,
            calendar_month: month_start(date_utils::start_of_day(Local::now().timestamp_millis())),
            calendar_day: Some(date_utils::start_of_day(Local::now().timestamp_millis())),
            calendar_sub_mode,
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
            table_data: None,
            table_synced: std::cell::Cell::new((0, 0)),
            kanban_drop_hint: None,
            calendar_panel_scroll: VirtualListScrollHandle::new(),
            calendar_panel_scrolled_day: std::cell::Cell::new(None),
            calendar_panel_cache: std::cell::RefCell::new(None),
            agenda_cache: std::cell::RefCell::new(None),
            kanban_cache: std::cell::RefCell::new(None),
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
            flip_generation: 0,
            pending_flip: None,
            project_flip: crate::ui::flip::Flips::default(),
            project_flip_generation: 0,
            pending_project_flip: None,
            trash_selected: HashSet::new(),
            trash_anchor: None,
            geometry_probed: false,
            menu_probed: false,
            task_menu_probed: false,
            tooltip_probed: false,
            date_picker,
            picker_target: None,
            comment_target: None,
            comment_input,
            review_view: None,
            triage_view: None,
            weekly_review_view: None,
            command_view: None,
            stats_loaded: false,
            settings_loaded: false,
            sync_configured: false,
            syncing: false,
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

        // 每日容量预算：回车或失焦解析（空 = 清除预算）并落盘。
        this._subs.push(cx.subscribe_in(
            &this.capacity_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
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
                            // 表格是独立 Entity，只有它可见时才需要推数据。
                            if this.prefs.view_mode == ViewMode::Table {
                                this.sync_views(cx);
                            }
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
            |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.submit_quick_add(window, cx);
                } else if let InputEvent::Change = event {
                    this.qa_dismissed.clear();
                    cx.notify();
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.password,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.attempt_unlock(window, cx);
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.detail_title,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.save_detail(window, cx);
                }
            },
        ));

        this._subs.push(cx.subscribe_in(
            &this.new_project,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                // Enter / 失焦都提交（Tauri 新建项目同口径；空标题直接忽略）。
                InputEvent::PressEnter { shift: false, .. } | InputEvent::Blur => {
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
        // 窗口在后台时降频到 1s，避免隐藏期间仍按 5Hz 唤醒 UI（18y P16）。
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
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let wait = if window_active.load(std::sync::atomic::Ordering::Relaxed) {
                    200
                } else {
                    1000
                };
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(wait))
                    .await;
                if crate::hotkey::take_request() {
                    this.update_in(cx, |this, window, cx| this.focus_quick_add(window, cx))
                        .ok();
                }
                if crate::tray::take_quick_create_request() {
                    this.update_in(cx, |this, window, cx| this.open_create(window, cx))
                        .ok();
                }
                if let Some(task_id) = crate::reminder::take_open_task_request() {
                    this.update_in(cx, |this, window, cx| this.reveal_task(task_id, window, cx))
                        .ok();
                }
                if let Some(row) = crate::reminder::take_due_toast() {
                    this.update_in(cx, |this, window, cx| this.show_due_toast(row, window, cx))
                        .ok();
                }
                if crate::scheduler::take_key_mismatch() {
                    this.update_in(cx, |this, window, cx| {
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
                    })
                    .ok();
                }
                if crate::tray::take_quit_request() {
                    this.update_in(cx, |this, _window, cx| this.request_quit(cx))
                        .ok();
                }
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
                SettingsEvent::AccentChanged(value) => {
                    theme::set_accent_override(
                        value.as_deref().and_then(settings::parse_hex_color),
                    );
                    theme::apply(this.dark, Some(window), cx);
                    cx.notify();
                }
                SettingsEvent::FollowSystemAccentChanged(follow) => {
                    theme::set_follow_system_accent(*follow);
                    theme::apply(this.dark, Some(window), cx);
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
                    cx.notify();
                }
                SettingsEvent::Closed => {
                    this.refresh_sync_configured(cx);
                    cx.notify();
                }
            },
        ));

        this
    }

    // ───────────────────────────── 启动 / 解锁 / 刷新 ─────────────────────────────

    pub fn start_boot(&mut self, cx: &mut Context<Self>) {
        self.phase = Phase::Checking;
        self.error = None;
        cx.notify();

        let dir = self.service.data_dir.clone();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(service::boot_dir(dir))
                .await
                .unwrap_or_else(|error| Err(format!("启动任务失败：{error}")));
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
                self.snapshot = Some(snapshot);
                self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
                self.phase = Phase::Ready;
                self.ensure_task_views(window, cx);
                // 首屏即把数据推给独立视图（表格虚拟列表）；漏这一步时
                // 以表格视图启动会看到「暂无任务」，直到下一次 sync_views。
                self.sync_views(cx);
                let sync_pool = pool.clone();
                self.start_event_pump(pool, cx);
                let sync_handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let configured = sync_handle
                        .spawn(async move { service::sync_config_record(&sync_pool).await })
                        .await
                        .ok()
                        .and_then(|result| result.ok())
                        .flatten()
                        .is_some();
                    this.update(cx, |this, cx| {
                        this.sync_configured = configured;
                        cx.notify();
                    })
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
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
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

    /// 打开根级 Argus 菜单（独立 overlay，不重渲整页）。
    pub fn open_menu_at(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<OrbitMenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self.menu_host.clone();
        host.update(cx, |host, cx| host.open(anchor, items, window, cx));
    }

    /// 打开菜单并在关闭时回调（C6：表格右键行描边随菜单关闭清除）。
    pub fn open_menu_at_with_close(
        &mut self,
        anchor: MenuAnchor,
        items: Vec<OrbitMenuItem>,
        on_close: crate::ui::menu::MenuClose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self.menu_host.clone();
        host.update(cx, |host, cx| {
            host.open_with_close(anchor, items, Some(on_close), window, cx)
        });
    }

    /// 数据写路径成功后刷新快照（等价于 db-change 触发的 reload）。
    pub fn request_reload(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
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

    /// 视图数据同步：把当前筛选后的任务与项目集推给独立视图实体
    /// （表格虚拟列表 / 看板）；快捷视图、搜索、排序变化后都需调用。
    pub fn sync_views(&mut self, cx: &mut Context<Self>) {
        // 表格数据只在表格视图可见时构建（列表/看板/日历不需要这份 20k 行模型）。
        if self.prefs.view_mode == ViewMode::Table
            && let Some(view) = self.table_view.clone()
        {
            let tasks = self.visible_tasks_shared();
            let sort_key = self.prefs.sort_key;
            let sort_dir = self.prefs.effective_sort_dir();
            // P6：选中态切换不重建 50k 行模型——行缓存未换代时 tasks 仍是同一
            // Rc，仅同步选中集合；数据/排序/筛选变化才 set_data。
            let refresh_data = !self
                .table_data
                .as_ref()
                .is_some_and(|cached| std::rc::Rc::ptr_eq(cached, &tasks));
            if refresh_data {
                self.table_data = Some(tasks.clone());
            }
            if let Some(snapshot) = self.snapshot.as_ref() {
                let projects = if refresh_data {
                    snapshot.projects.clone()
                } else {
                    Vec::new()
                };
                view.update(cx, |view, cx| {
                    view.set_sort(sort_key, sort_dir, cx);
                    if refresh_data {
                        view.set_data(
                            tasks.as_slice(),
                            projects,
                            &snapshot.labels,
                            &snapshot.task_label_index,
                            &snapshot.reminder_task_ids,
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
        view.update(cx, |drawer, cx| drawer.set_inline(true, cx));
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
                    CommandEvent::Closed => {}
                }
                cx.notify();
            },
        );
        self._subs.push(exec);
        self.command_view = Some(view.clone());
        view
    }

    /// 分诊弹层按需创建（首次打开分诊时）。
    fn ensure_triage_view(&mut self, cx: &mut Context<Self>) -> Entity<TriageDialog> {
        if let Some(view) = self.triage_view.clone() {
            return view;
        }
        let handle = self.service.handle();
        let view = cx.new(|cx| TriageDialog::new(handle, cx));
        let sub = cx.subscribe(&view, |this, _view, event: &TriageEvent, cx| match event {
            TriageEvent::Changed => this.reload(cx),
            TriageEvent::Closed => cx.notify(),
        });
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
                ReviewEvent::Closed => cx.notify(),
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
        let sub = cx.subscribe(
            &view,
            |this, _view, event: &WeeklyReviewEvent, cx| match event {
                WeeklyReviewEvent::Changed => this.reload(cx),
                WeeklyReviewEvent::Closed => cx.notify(),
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
        let sub = cx.subscribe(
            &view,
            |this, _dialog, event: &SavedFilterEvent, cx| match event {
                SavedFilterEvent::Changed => this.reload(cx),
                SavedFilterEvent::Closed => cx.notify(),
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
        let sub = cx.subscribe(
            &view,
            |this, _mgr, event: &LabelManagerEvent, cx| match event {
                LabelManagerEvent::Changed => this.reload(cx),
                LabelManagerEvent::DeleteRequested { label, index } => {
                    this.request_label_delete(label.clone(), *index, cx)
                }
                LabelManagerEvent::Closed => cx.notify(),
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
        let sub = cx.subscribe(
            &view,
            |this, _dialog, event: &PlanDayEvent, cx| match event {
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
                            },
                            cx,
                        );
                    }
                    this.reload(cx);
                }
                PlanDayEvent::Closed => cx.notify(),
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
                        this.active_filter = None;
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = None;
                        this.page = Page::Todo;
                        this.selected_task = None;
                        this.sync_views(cx);
                        cx.notify();
                    }
                    SearchEvent::OpenLabel(id) => {
                        // 标签结果落到列表的标签筛选；选中态回到「全部任务」，
                        // 与 Tauri 全局搜索选中标签后的落点同语义。
                        this.selection = Selection::QuickView(QuickView::All);
                        this.active_filter = None;
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = Some(*id);
                        this.page = Page::Todo;
                        this.selected_task = None;
                        this.sync_views(cx);
                        cx.notify();
                    }
                    SearchEvent::Closed => cx.notify(),
                },
            );
        self._subs.push(sub);
        self.search_overlay = Some(view.clone());
        view
    }

    /// 执行命令面板选中项：全部转调壳层既有方法。
    fn execute_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::NewTask => self.open_create(window, cx),
            Command::PlanDay => {
                let now = self.now_ms();
                self.open_plan_day(now, window, cx)
            }
            Command::LabelManager => self.open_label_manager(window, cx),
            Command::SavedFilter => self.open_saved_filter(window, cx),
            Command::WeeklyReview => self.open_weekly_review(window, cx),
            Command::Triage => self.open_triage(cx),
            Command::ViewList => self.set_view_mode(ViewMode::List, cx),
            Command::ViewTable => self.set_view_mode(ViewMode::Table, cx),
            Command::ViewKanban => self.set_view_mode(ViewMode::Kanban, cx),
            Command::ViewCalendar => self.set_view_mode(ViewMode::Calendar, cx),
            Command::ViewMatrix => self.set_view_mode(ViewMode::Matrix, cx),
            Command::PageTodo => self.switch_page(Page::Todo, cx),
            Command::PageStats => self.switch_page(Page::Stats, cx),
            Command::PageTrash => self.switch_page(Page::Trash, cx),
            Command::PageSettings => self.switch_page(Page::Settings, cx),
            Command::PageAbout => self.switch_page(Page::About, cx),
            Command::ToggleTheme => self.toggle_theme(window, cx),
            Command::ToggleSidebar => self.toggle_sidebar(cx),
            Command::ToggleDetails => {
                self.details_open = !self.details_open;
            }
            Command::ToggleHideDone => self.toggle_hide_done(cx),
            Command::FocusSearch => {
                let handle = self.search.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            Command::Reload => self.reload(cx),
        }
        cx.notify();
    }

    /// 打开命令面板。
    fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.ensure_command_view(window, cx);
        let tasks = self.recent_tasks();
        view.update(cx, |palette, cx| {
            palette.set_recent_tasks(tasks, cx);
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
    fn open_triage(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let view = self.ensure_triage_view(cx);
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
            dialog.open(buckets, cx);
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
            dialog.open_for_project(project_id, format!("项目回顾 · {title}"), buckets, cx)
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

    /// 应用保存筛选器（侧栏行点击 / 右键菜单共用）。
    fn apply_saved_filter(
        &mut self,
        id: i64,
        name: String,
        conditions: logic::SavedFilterConditions,
        cx: &mut Context<Self>,
    ) {
        self.active_filter = Some((id, name, std::rc::Rc::new(conditions)));
        self.selection = Selection::QuickView(QuickView::All);
        self.page = Page::Todo;
        self.selected_task = None;
        self.filter_delete_confirm = None;
        self.sync_views(cx);
        cx.notify();
    }

    /// 侧栏筛选器右键菜单：应用 / 管理 / 以该条件另存 / 删除（行内确认）。
    fn open_filter_menu(
        &mut self,
        id: i64,
        name: String,
        conditions: Option<logic::SavedFilterConditions>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entity = cx.entity().downgrade();
        let mut menu = MenuItems::default();
        if let Some(conditions) = conditions.clone() {
            let apply = entity.clone();
            let apply_name = name.clone();
            menu = menu.item(
                OrbitMenuItem::new("应用筛选器").on_click(move |_window, cx| {
                    let _ = apply.update(cx, |app, cx| {
                        app.apply_saved_filter(id, apply_name.clone(), conditions.clone(), cx)
                    });
                }),
            );
        }
        let manage = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("管理筛选器…").on_click(move |window, cx| {
                let _ = manage.update(cx, |app, cx| app.open_saved_filter(window, cx));
            }),
        );
        if let Some(conditions) = conditions {
            let save_as = entity.clone();
            menu = menu.item(
                OrbitMenuItem::new("以该条件另存…").on_click(move |window, cx| {
                    let _ = save_as.update(cx, |app, cx| {
                        app.open_saved_filter_with_conditions(conditions.clone(), window, cx)
                    });
                }),
            );
        }
        let remove = entity;
        menu = menu.item(
            OrbitMenuItem::new("删除筛选器")
                .danger()
                .on_click(move |_window, cx| {
                    let _ = remove.update(cx, |app, cx| {
                        app.filter_delete_confirm = Some(id);
                        cx.notify();
                    });
                }),
        );
        self.open_menu_at(MenuAnchor::Point(position), menu.into_vec(), window, cx);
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
        let handle = self.quick_add.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 详情面板关闭时由 DetailDrawer 回调，清掉宿主选中态。
    pub fn clear_detail_selection(&mut self, cx: &mut Context<Self>) {
        self.selected_task = None;
        cx.notify();
    }

    /// 打开完整字段新建抽屉（Ctrl+N 与页签「新建」共用）。
    fn open_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                    this.task_by_id = snapshot.task_by_id.clone();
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
                        snapshot.labels.retain(|label| label.id != pending.id);
                        for ids in snapshot.task_label_index.values_mut() {
                            ids.retain(|id| *id != pending.id);
                        }
                        snapshot
                            .task_primary_label
                            .retain(|_, id| *id != pending.id);
                    }
                    this.snapshot_rev = this.snapshot_rev.wrapping_add(1);
                    this.stats_loaded = false;
                    this.settings_loaded = false;
                    {
                        let view = this.settings_view.clone();
                        view.update(cx, |view, cx| {
                            view.invalidate();
                            cx.notify();
                        });
                    }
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

    fn toggle_task(&mut self, id: i64, done: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 撤销快照：当前 done 是旧值；取消完成要带回原 done_at。
        let prev_done_at = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.tasks.iter().find(|task| task.id == id))
            .and_then(|task| task.done_at);
        let prev_done = if done { 1 } else { 0 };
        // P4：先乐观翻转本行（完成器续排的下一期仍由 reload 带入）。
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            done: Some(if done { 0 } else { 1 }),
            done_at: Some(if done { None } else { Some(self.now_ms()) }),
            status: Some(if done { "pending" } else { "done" }.to_string()),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    if done {
                        service::uncomplete_task(&pool, id).await.map(|_| None)
                    } else {
                        service::complete_task(&pool, id)
                            .await
                            // 下一期 id 供撤销删除，due_date 供「已生成下一期」提示。
                            .map(|result| result.next_instance.map(|task| (task.id, task.due_date)))
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            let next_instance = match result {
                Ok(next_instance) => next_instance,
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("更新失败：{error}").into());
                        // 写库失败：回滚乐观 patch。
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            this.update(cx, |this, cx| {
                this.arm_undo_entry(
                    UndoKind::ToggleDone {
                        id,
                        prev_done,
                        prev_done_at,
                        next_instance: next_instance.map(|(next_id, _)| next_id),
                    },
                    cx,
                );
                // 重复任务完成会派生下一期，必须 reload 带入新行；普通任务
                // 已由乐观 patch 收敛，不再全量重载（P1 审计）。
                match next_instance {
                    Some((_, due)) => {
                        this.reload(cx);
                        // Tauri `task-actions.ts` 同口径：明确告知列表里多出的那条从哪来。
                        if let Some(due) = due
                            && let Some(dt) = Local.timestamp_millis_opt(due).single()
                        {
                            let weekday = ["一", "二", "三", "四", "五", "六", "日"]
                                [dt.weekday().num_days_from_monday() as usize];
                            this.push_toast(
                                format!(
                                    "已完成，已生成下一期：{}月{}日（周{}）",
                                    dt.month(),
                                    dt.day(),
                                    weekday
                                ),
                                crate::ui::toast::ToastKind::Success,
                                cx,
                            );
                        }
                    }
                    None => cx.notify(),
                }
            })
            .ok();
        })
        .detach();
    }

    fn set_favorite(&mut self, id: i64, value: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            is_favorite: Some(i32::from(value)),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_favorite(&pool, id, value).await })
                .await;
            if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                this.update(cx, |this, cx| {
                    this.notice = Some(format!("收藏失败：{error}").into());
                    // 回滚乐观 patch。
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
                return;
            }
            // 纯字段写：乐观 patch 即真值，成功后不再全量 reload（P1 审计）。
            this.update(cx, |_this, cx| cx.notify()).ok();
        })
        .detach();
    }

    fn delete_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let title = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.tasks.iter().find(|task| task.id == id))
            .map(|task| task.title.clone())
            .unwrap_or_else(|| "任务".to_string());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::delete_task(&pool, id).await })
                .await;
            if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                this.update(cx, |this, cx| {
                    this.notice = Some(format!("删除失败：{error}").into());
                    cx.notify();
                })
                .ok();
                return;
            }
            this.update(cx, |this, cx| {
                this.selected_task = None;
                this.cursor = None;
                this.notice = Some("已移入回收站".into());
                this.arm_undo(id, title, cx);
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 多选：切换单行（x / Ctrl+点击）。
    fn toggle_selected(&mut self, id: i64, cx: &mut Context<Self>) {
        if !self.selected_ids.remove(&id) {
            self.selected_ids.insert(id);
        }
        self.cursor = Some(id);
        cx.notify();
    }

    /// 多选切换（独立视图多选框调用；与列表 x/Ctrl+点击同语义）。
    pub fn toggle_selected_public(&mut self, id: i64, cx: &mut Context<Self>) {
        self.toggle_selected(id, cx);
        self.sync_views(cx);
    }

    /// 表格/其他视图行点击：与列表行同口径（Shift 区间、Ctrl 切换、普通点击开详情）。
    pub fn row_click(
        &mut self,
        id: i64,
        shift: bool,
        control: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if shift {
            self.select_range(id, cx);
        } else if control || !self.selected_ids.is_empty() {
            // 多选态下普通点击 = 切换勾选（Tauri task-list/table-view 同口径），
            // 不因误触退出多选并弹详情。
            self.toggle_selected(id, cx);
        } else {
            self.selected_ids.clear();
            self.select_task(id, window, cx);
        }
        // 表格行多选/光标由 TableView 自持，点击后同步一次（列表视图无额外成本）。
        self.sync_views(cx);
    }

    /// 多选：Shift+点击从上一次光标到当前行的区间。
    fn select_range(&mut self, id: i64, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        let anchor = self.cursor.unwrap_or(id);
        let (Some(a), Some(b)) = (nav.order.get(&anchor).copied(), nav.order.get(&id).copied())
        else {
            self.selected_ids.insert(id);
            self.cursor = Some(id);
            cx.notify();
            return;
        };
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        for value in &nav.ids[low..=high] {
            self.selected_ids.insert(*value);
        }
        self.cursor = Some(id);
        cx.notify();
    }

    /// 批量完成：一次 runtime 内循环写库，完成后只 reload 一次。
    fn complete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.drain().collect();
        if ids.is_empty() {
            return;
        }
        // 撤销 = 逐条移回待办（完成引擎可能续排重复任务，那些派生行不在此撤销范围）。
        let undo_patches: Vec<(i64, TodoTaskUpdateInput)> = ids
            .iter()
            .map(|id| {
                let mut previous = service::empty_task_update();
                previous.status = Some("pending".into());
                previous.done = Some(0);
                previous.done_at = Some(None);
                (*id, previous)
            })
            .collect();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for id in ids {
                        service::complete_task(&pool, id).await?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, |this, cx| {
                match result.unwrap_or_else(|error| Err(error.to_string())) {
                    Ok(()) => {
                        this.arm_undo_entry(
                            UndoKind::BatchRestoreFields {
                                patches: undo_patches,
                                label: "批量完成".into(),
                            },
                            cx,
                        );
                        this.notice = Some("已批量完成".into());
                        this.reload(cx);
                    }
                    Err(error) => this.notice = Some(format!("批量完成失败：{error}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn request_batch_delete(&mut self, cx: &mut Context<Self>) {
        let count = self.selected_ids.len();
        if count == 0 {
            return;
        }
        self.confirm = Some(Confirm {
            title: "删除所选任务",
            message: format!("{count} 个任务会移入回收站，可在回收站恢复。确定删除？"),
            label: "删除",
            kind: ConfirmKind::DeleteSelected,
            hold_seconds: 0,
            danger: true,
        });
        cx.notify();
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.drain().collect();
        let undo_ids = ids.clone();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for id in ids {
                        service::delete_task(&pool, id).await?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, |this, cx| {
                match result.unwrap_or_else(|error| Err(error.to_string())) {
                    Ok(()) => {
                        this.arm_undo_entry(UndoKind::BatchRestoreDeleted { ids: undo_ids }, cx);
                        this.notice = Some("已批量移入回收站".into());
                        this.reload(cx);
                    }
                    Err(error) => this.notice = Some(format!("批量删除失败：{error}").into()),
                }
                this.selected_task = None;
                this.cursor = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 键盘导航是否可用：焦点在文本输入里时让位给输入法/编辑。
    fn keyboard_nav_ok(&self, window: &Window, cx: &Context<Self>) -> bool {
        let Some(focused) = window.focused(cx) else {
            return true;
        };
        let inputs = [
            &self.password,
            &self.search,
            &self.quick_add,
            &self.new_project,
            &self.detail_title,
        ];
        if inputs
            .iter()
            .any(|input| input.read(cx).focus_handle(cx) == focused)
        {
            return false;
        }
        if self.detail_desc.read(cx).focus_handle(cx) == focused {
            return false;
        }
        true
    }

    /// 焦点是否在任一文本输入（含详情/新建内部输入）：Ctrl+Z 归字段级撤销，
    /// 根层不抢（否则会触发「撤销上一次删除」并吞掉输入框的 undo）。
    fn text_field_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        if !self.keyboard_nav_ok(window, cx) {
            return true;
        }
        if self
            .detail_view
            .as_ref()
            .is_some_and(|view| view.read(cx).has_text_focus(window, cx))
        {
            return true;
        }
        self.create_view
            .as_ref()
            .is_some_and(|view| view.read(cx).has_text_focus(window, cx))
    }

    /// j/k 光标在当前可见任务间移动（分组头不占光标位）。
    fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        if nav.ids.is_empty() {
            return;
        }
        let current = self
            .cursor
            .and_then(|cursor| nav.order.get(&cursor).copied());
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, nav.ids.len() as isize - 1) as usize,
            None if delta >= 0 => 0,
            None => nav.ids.len() - 1,
        };
        self.cursor = Some(nav.ids[next]);
        self.scroll_cursor_into_view();
        self.scroll_table_cursor(cx);
        cx.notify();
    }

    /// 键盘光标滚进视野（虚拟列表按行索引，含分组头行）。
    fn scroll_cursor_into_view(&self) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let nav = self.nav_index();
        if let Some(index) = nav.row.get(&cursor).copied() {
            self.list_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    /// 表格视图的光标滚动（列表滚动条归 `scroll_cursor_into_view`；
    /// 表格是独立虚拟列表实体，按自己的行索引定位）。
    fn scroll_table_cursor(&self, cx: &mut Context<Self>) {
        if self.prefs.view_mode == ViewMode::Table
            && let (Some(view), Some(cursor)) = (self.table_view.clone(), self.cursor)
        {
            view.update(cx, |view, _cx| view.scroll_to_task(cursor));
        }
    }

    /// Home / End：光标跳到可见任务首/末。
    fn cursor_to_edge(&mut self, end: bool, cx: &mut Context<Self>) {
        let nav = self.nav_index();
        let Some(id) = (if end { nav.ids.last() } else { nav.ids.first() }).copied() else {
            return;
        };
        self.cursor = Some(id);
        self.scroll_cursor_into_view();
        self.scroll_table_cursor(cx);
        cx.notify();
    }

    /// 键盘动作：Enter 打开详情 / Space·x 勾选 / Delete 删除（带 5 秒撤销）。
    fn keyboard_nav_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let moved = match key {
            "j" | "down" => {
                self.move_cursor(1, cx);
                true
            }
            "k" | "up" => {
                self.move_cursor(-1, cx);
                true
            }
            "pagedown" => {
                self.move_cursor(10, cx);
                true
            }
            "pageup" => {
                self.move_cursor(-10, cx);
                true
            }
            "home" => {
                self.cursor_to_edge(false, cx);
                true
            }
            "end" => {
                self.cursor_to_edge(true, cx);
                true
            }
            _ => self.keyboard_act(key, window, cx),
        };
        // Shift + 方向键 = 连选（每步把光标行并入多选）。
        if shift
            && moved
            && let Some(cursor) = self.cursor
        {
            self.selected_ids.insert(cursor);
            cx.notify();
        }
        moved
    }

    fn keyboard_act(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A8：Esc 清空多选不要求先有光标（看板首次点击可能只设选中）。
        if key == "escape" {
            self.cursor = None;
            self.selected_ids.clear();
            self.sync_views(cx);
            cx.notify();
            return true;
        }
        let Some(id) = self.cursor else {
            return false;
        };
        match key {
            "enter" | "space" => {
                // Tauri list-keyboard 同口径：Enter / Space 都打开详情，
                // 完成切换走勾选框或 x。
                self.select_task(id, window, cx);
                true
            }
            "x" => {
                self.toggle_selected(id, cx);
                true
            }
            "delete" | "backspace" => {
                if self.selected_ids.is_empty() {
                    self.delete_task(id, cx);
                } else {
                    self.request_batch_delete(cx);
                }
                true
            }
            "escape" => {
                // 已在函数入口处理（A8：无光标也可清空）。
                false
            }
            _ => false,
        }
    }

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
            remind_at: row.remind_at + minutes * 60_000,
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
        // bounded: 30 条历史（Tauri undo-stack 上限），超出丢最旧。
        while self.undo_stack.len() >= 30 {
            self.undo_stack.pop_back();
        }
        self.undo_stack.push_front(entry);
    }

    /// 挂 5 秒撤销条；token 防止旧计时器清掉新一条（历史仍留在撤销栈）。
    fn arm_undo(&mut self, id: i64, title: String, cx: &mut Context<Self>) {
        self.undo_seq += 1;
        let token = self.undo_seq;
        let entry = UndoEntry {
            kind: UndoKind::RestoreTask { id, title },
            token,
        };
        self.push_undo_stack(entry.clone());
        self.undo_delete = Some(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|undo| undo.token == token)
                {
                    this.undo_delete = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 回收站彻底删除：先乐观隐藏行并挂 5 秒撤销条，到期才真正物理删除
    /// （对齐 Tauri `useUndoableDeleteAction`）。多笔彻底删除各持自己的 5 秒
    /// 计时；撤销栈里的对应项被撤销后，计时器找不到 token 即跳过提交。
    fn arm_purge_undo(&mut self, ids: Vec<i64>, all: bool, label: String, cx: &mut Context<Self>) {
        if ids.is_empty() && !all {
            return;
        }
        self.trash.retain(|task| !ids.contains(&task.id));
        self.trash_gen = self.trash_gen.wrapping_add(1);
        *self.trash_cache.borrow_mut() = None;
        self.trash_selected.clear();
        self.undo_seq += 1;
        let token = self.undo_seq;
        let entry = UndoEntry {
            kind: UndoKind::Purge {
                ids: ids.clone(),
                all,
                label,
            },
            token,
        };
        self.push_undo_stack(entry.clone());
        self.undo_delete = Some(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                let found = this.undo_stack.iter().position(|item| item.token == token);
                if let Some(index) = found
                    && let Some(entry) = this.undo_stack.remove(index)
                    && let UndoKind::Purge { ids, all, .. } = entry.kind
                {
                    this.commit_purge(ids, all, cx);
                }
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|entry| entry.token == token)
                {
                    this.undo_delete = None;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 真正落库的彻底删除：批量逐条 `purge_task`，清空走 `purge_all_tasks`。
    fn commit_purge(&mut self, ids: Vec<i64>, all: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        if ids.is_empty() && !all {
            return;
        }
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = if all {
                handle
                    .spawn(async move { service::purge_all_tasks(&pool).await })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
                    .map(|count| format!("已清空回收站（{count} 条）"))
            } else {
                let total = ids.len();
                let mut failed = 0usize;
                for id in ids {
                    let result = handle
                        .spawn({
                            let pool = pool.clone();
                            async move { service::purge_task(&pool, id).await }
                        })
                        .await;
                    if !matches!(result, Ok(Ok(()))) {
                        failed += 1;
                    }
                }
                if failed == 0 {
                    Ok(format!("已彻底删除 {total} 项"))
                } else {
                    Err(format!("有 {failed} 条删除失败"))
                }
            };
            this.update(cx, |this, cx| {
                match result {
                    Ok(message) => this.notice = Some(message.into()),
                    Err(message) => this.notice = Some(message.into()),
                }
                this.refresh_trash(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 撤销删除：恢复软删任务并清掉撤销条。
    /// 归档 / 恢复项目（`is_archived=1` 后不进默认任务列表，侧栏折叠区可见）。
    fn archive_project(&mut self, id: i64, archived: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    service::update_project(
                        &pool,
                        id,
                        None,
                        None,
                        Some(if archived { 1 } else { 0 }),
                    )
                    .await
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.notice = Some(
                            if archived {
                                "项目已归档"
                            } else {
                                "项目已恢复"
                            }
                            .into(),
                        );
                        // 归档正在查看的项目：切到下一个项目，没有则回「全部」。
                        if archived && this.selection == Selection::Project(id) {
                            let next = this.snapshot.as_ref().and_then(|snapshot| {
                                snapshot
                                    .projects
                                    .iter()
                                    .find(|project| project.id != id)
                                    .map(|project| project.id)
                            });
                            this.selection = next
                                .map(Selection::Project)
                                .unwrap_or(Selection::QuickView(QuickView::All));
                            this.selected_task = None;
                            this.sync_views(cx);
                        }
                        this.reload(cx);
                    }
                    Err(error) => this.notice = Some(format!("归档项目失败：{error}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 打开项目编辑弹层：写回名称输入框并聚焦（Tauri 项目编辑对话框同字段）。
    fn open_project_edit(
        &mut self,
        project: &TodoProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_project = Some(EditProjectState {
            id: project.id,
            hex_color: project.hex_color.clone(),
            parent_uuid: project.parent_uuid.clone(),
            review_days: project.review_interval_days.unwrap_or(0),
            error: None,
        });
        self.edit_project_title.update(cx, |input, cx| {
            input.set_value(project.title.clone(), window, cx)
        });
        let handle = self.edit_project_title.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 保存项目编辑：名称/颜色/上级一次写回，回顾节奏走 review API。
    fn save_project_edit(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.edit_project.clone() else {
            return;
        };
        let Some(pool) = self.db.clone() else {
            return;
        };
        let title = self.edit_project_title.read(cx).value().trim().to_string();
        if title.is_empty() {
            if let Some(edit) = self.edit_project.as_mut() {
                edit.error = Some("项目名称不能为空".into());
            }
            cx.notify();
            return;
        }
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let project_id = state.id;
            let parent = state.parent_uuid.clone();
            let days = state.review_days;
            let result = handle
                .spawn(async move {
                    let input = TodoProjectUpdateInput {
                        title: Some(title),
                        hex_color: Some(state.hex_color),
                        parent_uuid: Some(parent),
                        ..Default::default()
                    };
                    business_api::update_todo_project(&pool, project_id, &input)
                        .await
                        .map_err(|error| error.to_string())?;
                    orbit_core::api::project_review_api::set_project_review_interval(
                        &pool,
                        project_id,
                        (days > 0).then_some(days),
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                    Ok::<(), String>(())
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.edit_project = None;
                    this.notice = Some("项目已更新".into());
                    this.reload(cx);
                }
                Err(error) => {
                    if let Some(edit) = this.edit_project.as_mut() {
                        edit.error = Some(error);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 删除项目前先查未完成任务数：有未完成任务时只提示、不进确认。
    ///
    /// 与 React 版「项目删除保护」同口径——确认区只告知无法删除，不给确认钮。
    fn request_delete_project(&mut self, id: i64, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let count = handle
                .spawn(async move { service::project_undone_count(&pool, id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match count {
                    Ok(0) => {
                        this.confirm = Some(Confirm {
                            title: "删除项目",
                            message: "项目会移入回收站，其下任务一并软删（保留 30 天）。".into(),
                            label: "删除",
                            kind: ConfirmKind::DeleteProject(id),
                            hold_seconds: 0,
                            danger: true,
                        });
                    }
                    Ok(count) => {
                        this.notice =
                            Some(format!("项目下还有 {count} 个未完成任务，无法删除").into());
                    }
                    Err(error) => {
                        this.notice = Some(format!("检查项目失败：{error}").into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 确认删除项目。
    /// A9：项目删除走 5 秒撤销窗——先本地移除 + Toast「撤销」，超时才落库。
    fn delete_project_confirmed(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 上一个待删项目立即落库（单槽只保留最新撤销窗）。
        if let Some((previous, _, _)) = self.pending_project_delete.take() {
            let handle = self.service.handle();
            let previous_pool = pool.clone();
            cx.spawn(async move |this, cx| {
                let _ = handle
                    .spawn(
                        async move { service::delete_project(&previous_pool, previous.id).await },
                    )
                    .await;
                this.update(cx, |this, cx| {
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        let Some(index) = snapshot
            .projects
            .iter()
            .position(|project| project.id == id)
        else {
            return;
        };
        let project = snapshot.projects.remove(index);
        snapshot.archived_projects.retain(|item| item.id != id);
        let name = project.title.clone();
        if self.selection == Selection::Project(id) {
            self.selection = Selection::QuickView(QuickView::All);
        }
        self.delete_entity_seq = self.delete_entity_seq.wrapping_add(1);
        let seq = self.delete_entity_seq;
        self.pending_project_delete = Some((project, index, seq));
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);

        let weak = cx.entity().downgrade();
        let entry = crate::ui::toast::ToastEntry::new(
            0,
            format!("已删除项目「{name}」"),
            crate::ui::toast::ToastKind::Info,
        )
        .action(crate::ui::toast::ToastActionItem::new(
            "撤销",
            move |_window, cx| {
                weak.update(cx, |this, cx| this.undo_project_delete(seq, cx))
                    .ok();
            },
        ));
        self.push_toast_entry(entry, cx);

        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if !this
                    .pending_project_delete
                    .as_ref()
                    .is_some_and(|(_, _, pending)| *pending == seq)
                {
                    return;
                }
                this.pending_project_delete = None;
                let handle = handle.clone();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::delete_project(&pool, id).await })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        if let Err(error) = result {
                            this.notice = Some(format!("删除项目失败：{error}").into());
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// A9：撤销项目删除（把本地移除的原记录按原索引放回，不触库）。
    fn undo_project_delete(&mut self, seq: u64, cx: &mut Context<Self>) {
        if !self
            .pending_project_delete
            .as_ref()
            .is_some_and(|(_, _, pending)| *pending == seq)
        {
            return;
        }
        let Some((project, index, _)) = self.pending_project_delete.take() else {
            return;
        };
        if let Some(snapshot) = self.snapshot.as_mut() {
            let at = index.min(snapshot.projects.len());
            snapshot.projects.insert(at, project);
        }
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);
        self.notice = Some("已恢复项目".into());
        cx.notify();
    }

    /// A9：标签删除走 5 秒撤销窗——弹层先摘行，宿主本地隐藏 + Toast「撤销」，超时才落库。
    fn request_label_delete(
        &mut self,
        label: orbit_core::models::business::TodoLabel,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        // 上一个待删标签立即落库（单槽只保留最新撤销窗）。
        if let Some((previous, _, _)) = self.pending_label_delete.take() {
            let handle = self.service.handle();
            let previous_pool = pool.clone();
            cx.spawn(async move |this, cx| {
                let _ = handle
                    .spawn(async move { service::delete_label(&previous_pool, previous.id).await })
                    .await;
                this.update(cx, |this, cx| {
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let label_id = label.id;
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot.labels.retain(|item| item.id != label_id);
            for ids in snapshot.task_label_index.values_mut() {
                ids.retain(|id| *id != label_id);
            }
            snapshot.task_primary_label.retain(|_, id| *id != label_id);
        }
        self.delete_entity_seq = self.delete_entity_seq.wrapping_add(1);
        let seq = self.delete_entity_seq;
        let title = label.title.clone();
        self.pending_label_delete = Some((label, index, seq));
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        self.sync_views(cx);

        let weak = cx.entity().downgrade();
        let entry = crate::ui::toast::ToastEntry::new(
            0,
            format!("已删除标签「{title}」"),
            crate::ui::toast::ToastKind::Info,
        )
        .action(crate::ui::toast::ToastActionItem::new(
            "撤销",
            move |_window, cx| {
                weak.update(cx, |this, cx| this.undo_label_delete(seq, cx))
                    .ok();
            },
        ));
        self.push_toast_entry(entry, cx);

        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if !this
                    .pending_label_delete
                    .as_ref()
                    .is_some_and(|(_, _, pending)| *pending == seq)
                {
                    return;
                }
                this.pending_label_delete = None;
                let handle = handle.clone();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::delete_label(&pool, label_id).await })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        if let Err(error) = result {
                            this.notice = Some(format!("删除标签失败：{error}").into());
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// A9：撤销标签删除（放回快照与弹层列表，不触库）。
    fn undo_label_delete(&mut self, seq: u64, cx: &mut Context<Self>) {
        if !self
            .pending_label_delete
            .as_ref()
            .is_some_and(|(_, _, pending)| *pending == seq)
        {
            return;
        }
        let Some((label, index, _)) = self.pending_label_delete.take() else {
            return;
        };
        if let Some(snapshot) = self.snapshot.as_mut() {
            let at = index.min(snapshot.labels.len());
            snapshot.labels.insert(at, label.clone());
        }
        if let Some(manager) = self.label_manager_view.clone() {
            manager.update(cx, |manager, cx| manager.restore_label(label, index, cx));
        }
        // 关联投影由 core 在 reload 时重建（DB 尚未删除）。
        self.reload(cx);
        self.notice = Some("已恢复标签".into());
        cx.notify();
    }

    fn undo_last_delete(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.undo_stack.pop_front() else {
            return;
        };
        if self
            .undo_delete
            .as_ref()
            .is_some_and(|undo| undo.token == entry.token)
        {
            self.undo_delete = None;
        }
        match entry.kind {
            UndoKind::RestoreTask { id, title } => {
                self.notice = Some(format!("已恢复「{title}」").into());
                self.restore_trash(id, cx);
            }
            UndoKind::Purge { label, .. } => {
                self.notice = Some(format!("已取消彻底删除 {label}").into());
                self.refresh_trash(cx);
            }
            UndoKind::BatchRestoreFields { patches, label } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            for (id, patch) in patches {
                                business_api::update_todo_task(&pool, id, &patch)
                                    .await
                                    .map_err(|error| error.to_string())?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => this.notice = Some(format!("已撤销{label}").into()),
                            Err(error) => this.notice = Some(format!("撤销失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            UndoKind::BatchRestoreDeleted { ids } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            for id in ids {
                                service::restore_task(&pool, id).await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => this.notice = Some("已恢复批量删除的任务".into()),
                            Err(error) => this.notice = Some(format!("恢复失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
            UndoKind::ToggleDone {
                id,
                prev_done,
                prev_done_at,
                next_instance,
            } => {
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move {
                            let input = TodoTaskUpdateInput {
                                done: Some(prev_done),
                                done_at: Some(prev_done_at),
                                status: Some(
                                    if prev_done == 1 { "done" } else { "pending" }.into(),
                                ),
                                ..service::empty_task_update()
                            };
                            business_api::update_todo_task(&pool, id, &input)
                                .await
                                .map_err(|error| error.to_string())?;
                            if let Some(next) = next_instance {
                                service::delete_task(&pool, next).await?;
                            }
                            Ok::<(), String>(())
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()));
                    this.update(cx, |this, cx| {
                        match result {
                            Ok(()) => {
                                this.notice = Some(
                                    if prev_done == 1 {
                                        "已撤销取消完成"
                                    } else {
                                        "已撤销完成"
                                    }
                                    .into(),
                                );
                            }
                            Err(error) => this.notice = Some(format!("撤销失败：{error}").into()),
                        }
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
                cx.notify();
            }
        }
        cx.notify();
    }

    /// 挂 5 秒撤销条（批量动作等新撤销类型的统一入口）。
    fn arm_undo_entry(&mut self, kind: UndoKind, cx: &mut Context<Self>) {
        self.undo_seq += 1;
        let token = self.undo_seq;
        // 字段级撤销超过 5s 再执行会覆盖后续编辑（完成态还会连带软删新实例），
        // 因此这两类只保留 5s 窗口；软删恢复类留在栈里。
        let expires = matches!(
            kind,
            UndoKind::ToggleDone { .. } | UndoKind::BatchRestoreFields { .. }
        );
        let entry = UndoEntry { kind, token };
        self.push_undo_stack(entry.clone());
        self.undo_delete = Some(entry);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(5))
                .await;
            this.update(cx, |this, cx| {
                if expires {
                    this.undo_stack.retain(|item| item.token != token);
                }
                if this
                    .undo_delete
                    .as_ref()
                    .is_some_and(|undo| undo.token == token)
                {
                    this.undo_delete = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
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
        let raw = self.quick_add.read(cx).value().to_string();
        if raw.trim().is_empty() {
            return None;
        }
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
        if let Some(due) = parsed.due_date.or(self.qa_due).or(view_due) {
            let key = format!("due:{due}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((key, date_utils::format_due_label(due, self.now_ms())));
            }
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
            && let Some(project) = snapshot.projects.iter().find(|p| p.id == project_id)
        {
            let key = format!("project:{project_id}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((key, project.title.clone()));
            }
        }
        if !parsed.label_ids.is_empty() {
            let key = format!(
                "label:{}",
                parsed
                    .label_ids
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            );
            let names: Vec<&str> = parsed
                .label_ids
                .iter()
                .filter_map(|id| {
                    snapshot
                        .labels
                        .iter()
                        .find(|label| label.id == *id)
                        .map(|label| label.title.as_str())
                })
                .collect();
            if !names.is_empty() && !self.qa_dismissed.contains(&key) {
                chips.push((key, names.join("、")));
            }
        }
        if let Some(minutes) = parsed.duration_minutes {
            let key = format!("duration:{minutes}");
            if !self.qa_dismissed.contains(&key) {
                chips.push((key, format!("{minutes} 分钟")));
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
        for (key, label) in chips {
            row = row.child(
                div()
                    .id(SharedString::from(format!("qa-chip-{key}")))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(4.))
                    .bg(p.accent_soft())
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.accent)
                    .cursor_pointer()
                    .child(label)
                    .child(widgets::icon(icons::X, 10., p.accent))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.qa_dismissed.insert(key.clone());
                        cx.notify();
                    })),
            );
        }
        Some(row.into_any_element())
    }

    fn submit_quick_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let due_value = parsed.due_date.or(self.qa_due).or(view_due);
        let due_date = match due_value {
            Some(due) if !dismissed.contains(&format!("due:{due}")) => Some(due),
            _ => None,
        };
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
        let label_dismissed_key = format!(
            "label:{}",
            parsed
                .label_ids
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        let label_ids = if dismissed.contains(&label_dismissed_key) {
            Vec::new()
        } else {
            parsed.label_ids.clone()
        };

        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let task_id = service::create_task_full(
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
                    for label_id in label_ids {
                        service::attach_label(&pool, task_id, label_id).await?;
                    }
                    if let Some(remind_at) = reminder_at {
                        orbit_core::api::business_api::create_todo_reminder(
                            &pool,
                            &orbit_core::models::business::TodoReminderCreateInput {
                                task_id,
                                remind_at,
                                is_constant: 0,
                                constant_interval_ms: 5 * 60_000,
                            },
                        )
                        .await
                        .map_err(|error| error.to_string())?;
                    }
                    Ok::<i64, String>(task_id)
                })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(_) => {
                    this.update_in(cx, |this, window, cx| {
                        this.quick_add
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        this.qa_due = None;
                        this.qa_priority = None;
                        this.qa_project = None;
                        this.qa_reminder = None;
                        this.qa_dismissed.clear();
                        this.notice = Some("已添加任务".into());
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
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

    fn create_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.new_project.read(cx).value().to_string();
        let title = title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_project(&pool, title).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update_in(cx, |this, window, cx| {
                        this.new_project
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        this.show_new_project = false;
                        this.notice = Some("已创建项目".into());
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("创建项目失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
        let _ = window;
    }

    /// 回收站 Shift 区间锚点 → 多选集合（同刻只允许一段区间）。
    fn toggle_trash_selected(&mut self, id: i64, shift: bool, cx: &mut Context<Self>) {
        if shift
            && let Some(anchor) = self.trash_anchor
            && let Some(from) = self.trash.iter().position(|task| task.id == anchor)
            && let Some(to) = self.trash.iter().position(|task| task.id == id)
        {
            let (start, end) = if from <= to { (from, to) } else { (to, from) };
            for task in &self.trash[start..=end] {
                self.trash_selected.insert(task.id);
            }
            cx.notify();
            return;
        }
        if !self.trash_selected.remove(&id) {
            self.trash_selected.insert(id);
        }
        self.trash_anchor = Some(id);
        cx.notify();
    }

    /// 已过保留期的回收站条目 id（保留期 0 = 永久保留，恒空）。
    fn expired_trash_ids(&self) -> Vec<i64> {
        if self.trash_retention <= 0 {
            return Vec::new();
        }
        let cutoff = self.now_ms() - self.trash_retention * DAY_MS;
        self.trash
            .iter()
            .filter(|task| task.deleted_at.is_some_and(|at| at < cutoff))
            .map(|task| task.id)
            .collect()
    }

    fn restore_many(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        if ids.is_empty() {
            return;
        }
        self.trash_selected.clear();
        cx.spawn(async move |this, cx| {
            let mut failed = 0usize;
            for id in ids {
                let result = handle
                    .spawn({
                        let pool = pool.clone();
                        async move { service::restore_task(&pool, id).await }
                    })
                    .await;
                if !matches!(result, Ok(Ok(()))) {
                    failed += 1;
                }
            }
            this.update(cx, |this, cx| {
                this.notice = if failed == 0 {
                    Some("已恢复选中任务".into())
                } else {
                    Some(format!("有 {failed} 条恢复失败").into())
                };
                this.refresh_trash(cx);
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 彻底删除选中项：延迟 5 秒提交，撤销条可取消（Tauri 批量删除同口径）。
    fn purge_many(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        let label = format!("{} 项", ids.len());
        self.arm_purge_undo(ids, false, label, cx);
    }

    fn restore_trash(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::restore_task(&pool, id).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some("已恢复任务".into());
                        this.refresh_trash(cx);
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("恢复失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 彻底删除单条：同样延迟 5 秒，撤销条可取消。
    fn purge_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let title = self
            .trash
            .iter()
            .find(|task| task.id == id)
            .map(|task| task.title.clone())
            .unwrap_or_else(|| format!("#{id}"));
        self.arm_purge_undo(vec![id], false, format!("「{title}」"), cx);
    }

    /// 清理全部回收站：ids 同时用于乐观隐藏，提交时走单条 SQL `purge_all_tasks`。
    fn purge_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<i64> = self.trash.iter().map(|task| task.id).collect();
        if ids.is_empty() {
            self.notice = Some("回收站已是空的".into());
            cx.notify();
            return;
        }
        let label = format!("全部 {} 项", ids.len());
        self.arm_purge_undo(ids, true, label, cx);
    }

    /// 清理过期项：id 集合取当下已过保留期的条目，更新设置页计数提示口径。
    fn purge_expired(&mut self, ids: Vec<i64>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            self.notice = Some("没有过期任务可清理".into());
            cx.notify();
            return;
        }
        let label = format!("{} 条过期任务", ids.len());
        self.arm_purge_undo(ids, false, label, cx);
    }

    fn set_my_day(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let today = service::local_today_zero();
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            my_day_date: Some(Some(today)),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(id, &optimistic, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_my_day(&pool, id, today).await })
                .await;
            this.update(cx, |this, cx| {
                let success = matches!(result, Ok(Ok(())));
                match result {
                    Ok(Ok(())) => {
                        this.notice = Some("已加入我的一天".into());
                    }
                    Ok(Err(error)) => {
                        // 回滚乐观 patch。
                        this.notice = Some(format!("加入失败：{error}").into());
                    }
                    Err(error) => {
                        this.notice = Some(format!("加入失败：{error}").into());
                    }
                }
                // 成功走乐观快照；失败 reload 回滚（P1 审计）。
                if !success {
                    this.reload(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clear_due(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::clear_due_date(&pool, id).await })
                .await;
            if let Ok(Ok(())) = result {
                this.update(cx, |this, cx| {
                    this.notice = Some("已清除截止日期".into());
                    this.reload(cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 选中任务：打开 348 内联详情面板；再次点击同一行取消选中。
    fn select_task(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_task == Some(id) {
            self.selected_task = None;
            cx.notify();
            return;
        }
        self.selected_task = Some(id);
        self.details_open = true;
        self.note_recent_task(id);
        self.ensure_detail_view(window, cx);
        if let (Some(pool), Some(view)) = (self.db.clone(), self.detail_view.clone()) {
            view.update(cx, |drawer, cx| drawer.open(pool, id, window, cx));
        }
        cx.notify();
    }

    /// 搜索命中：总是打开详情（不按 toggle 语义）。
    pub fn reveal_task(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Todo;
        self.selected_task = Some(id);
        self.details_open = true;
        self.note_recent_task(id);
        self.ensure_detail_view(window, cx);
        if let (Some(pool), Some(view)) = (self.db.clone(), self.detail_view.clone()) {
            view.update(cx, |drawer, cx| drawer.open(pool, id, window, cx));
        }
        cx.notify();
    }

    /// 记录最近打开的任务（命令面板「最近任务」组；去重、最多 5 条）。
    fn note_recent_task(&mut self, id: i64) {
        self.recent_task_ids.retain(|existing| *existing != id);
        self.recent_task_ids.insert(0, id);
        self.recent_task_ids.truncate(5);
    }

    /// 把最近任务 id 解析成标题（快照里已删除/不可见的任务跳过）。
    ///
    /// 会话内最近打开优先；不足 5 条时按 `updated_at` 降序补全（Tauri 命令面板
    /// 每次打开取全库最近 5 条同语义，首次启动也有内容）。
    fn recent_tasks(&self) -> Vec<RecentTask> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut out: Vec<RecentTask> = self
            .recent_task_ids
            .iter()
            .filter_map(|id| {
                self.task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .map(|task| RecentTask {
                        id: *id,
                        title: task.title.clone(),
                    })
            })
            .collect();
        if out.len() < 5 {
            // P1 审计：补全池按 snapshot_rev 缓存（一次线性取前 5），不再每次打开
            // 命令面板都对全表排序。
            let cached = self
                .recent_pool_cache
                .borrow()
                .as_ref()
                .filter(|(rev, _)| *rev == self.snapshot_rev)
                .map(|(_, pool)| pool.clone());
            let pool = if let Some(pool) = cached {
                pool
            } else {
                let mut top: Vec<(i64, i64, String)> = Vec::with_capacity(6);
                for task in &snapshot.tasks {
                    let position = top
                        .iter()
                        .position(|(_, updated, _)| task.updated_at > *updated)
                        .unwrap_or(top.len());
                    if position < 5 {
                        top.insert(position, (task.id, task.updated_at, task.title.clone()));
                        top.truncate(5);
                    }
                }
                let pool: Vec<(i64, String)> =
                    top.into_iter().map(|(id, _, title)| (id, title)).collect();
                *self.recent_pool_cache.borrow_mut() = Some((self.snapshot_rev, pool.clone()));
                pool
            };
            for (id, title) in pool {
                if out.len() >= 5 {
                    break;
                }
                if !self.recent_task_ids.contains(&id) && !out.iter().any(|recent| recent.id == id)
                {
                    out.push(RecentTask { id, title });
                }
            }
        }
        out
    }

    /// 保存标题/描述（Enter 或「保存」按钮触发）。
    fn save_detail(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected_task else {
            return;
        };
        let title = self.detail_title.read(cx).value().to_string();
        let title = title.trim().to_string();
        if title.is_empty() {
            self.notice = Some("任务标题不能为空".into());
            cx.notify();
            return;
        }
        let description = self.detail_desc.read(cx).value().to_string();
        let description = if description.trim().is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::Value::String(description)
        };
        let patch = serde_json::json!({ "title": title, "description": description });
        self.patch_task(id, patch, "已保存修改", cx);
    }

    /// 通用字段更新：写库后重载首屏快照。
    fn patch_task(
        &mut self,
        id: i64,
        patch: serde_json::Value,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let message: SharedString = message.into();
        let Some(pool) = self.db.clone() else {
            return;
        };
        // P4：JSON patch 先同步落到快照（解析失败就不做乐观更新，等写库报错）。
        if let Ok(input) = serde_json::from_value::<orbit_core::models::business::TodoTaskUpdateInput>(
            patch.clone(),
        ) {
            self.apply_task_update_optimistic(id, &input, cx);
        }
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::update_task_patch(&pool, id, patch).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(message);
                        // P1 审计：纯字段写以乐观快照为准，不再成功后全量 reload；
                        // 失败分支仍 reload 回滚。
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("更新失败：{error}").into());
                        // 回滚乐观 patch。
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 右键「设置提醒」相对档：直接写一条一次性提醒并刷新（detail 同路径）。
    fn set_reminder_at(&mut self, id: i64, remind_at: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_reminder(&pool, id, remind_at).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(_) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some("已设置提醒".into());
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("设置提醒失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 右键「选择日期…」：打开根级日期选择器，结果经 `apply_picked_date` 写回。
    fn open_due_picker(&mut self, id: i64, current: Option<i64>, cx: &mut Context<Self>) {
        self.picker_target = Some(PickerTarget::TaskDue(id));
        self.date_picker
            .update(cx, |picker, cx| picker.open(current, "截止日期", cx));
        cx.notify();
    }

    /// 右键「设置提醒」：同一选择器换标题，确认后写入一条一次性提醒。
    /// 云同步入口菜单：立即同步 / 取消 / 同步设置（未配置时直接进设置页）。
    fn open_sync_menu(&mut self, anchor: MenuAnchor, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sync_configured {
            self.open_sync_settings(cx);
            return;
        }
        let Some(engine) = self.service.sync_engine().ok() else {
            self.open_sync_settings(cx);
            return;
        };
        let mut menu = MenuItems::default();
        let entity = cx.entity().downgrade();
        if self.syncing {
            let cancel = engine.clone();
            menu = menu.item(
                OrbitMenuItem::new("取消同步").on_click(move |_window, _cx| {
                    service::sync_cancel(&cancel);
                }),
            );
        } else {
            let sync = entity.clone();
            menu = menu.item(OrbitMenuItem::new("立即同步").on_click(move |_window, cx| {
                let _ = sync.update(cx, |this, cx| this.sync_now(cx));
            }));
        }
        let settings_entity = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("同步设置…").on_click(move |_window, cx| {
                let _ = settings_entity.update(cx, |this, cx| this.open_sync_settings(cx));
            }),
        );
        self.open_menu_at(anchor, menu.into_vec(), window, cx);
    }

    fn open_sync_settings(&mut self, cx: &mut Context<Self>) {
        self.switch_page(Page::Settings, cx);
        self.ensure_settings(cx);
        let view = self.settings_view.clone();
        view.update(cx, |view, cx| view.open_sync_section(cx));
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
        cx.notify();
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
            let result = tokio::time::timeout(std::time::Duration::from_secs(12), async {
                handle
                    .spawn(async move {
                        let record = service::sync_config_record(&pool)
                            .await?
                            .ok_or_else(|| "尚未配置云同步".to_string())?;
                        service::run_sync(&engine, &record, &data_dir).await
                    })
                    .await
                    .map_err(|error| error.to_string())
                    .and_then(|result| result)
            })
            .await;
            match result {
                Ok(Ok(summary)) => log::info!("退出前同步完成：{summary}"),
                Ok(Err(error)) => log::warn!("退出前同步失败，直接退出：{error}"),
                Err(_) => log::warn!("退出前同步超时（12s），直接退出"),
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

    fn refresh_sync_configured(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let configured = handle
                .spawn(async move { service::sync_config_record(&pool).await })
                .await
                .ok()
                .and_then(|result| result.ok())
                .flatten()
                .is_some();
            this.update(cx, |this, cx| {
                if this.sync_configured != configured {
                    this.sync_configured = configured;
                    cx.notify();
                }
            })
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

    fn apply_picked_date(&mut self, value: Option<i64>, cx: &mut Context<Self>) {
        let Some(target) = self.picker_target.take() else {
            return;
        };
        match target {
            PickerTarget::TaskDue(id) => {
                if value.is_some() {
                    self.patch_task(
                        id,
                        serde_json::json!({ "due_date": value }),
                        "已更新截止日期",
                        cx,
                    );
                } else {
                    self.clear_due(id, cx);
                }
            }
            PickerTarget::QuickAddDue => {
                self.qa_due = value;
            }
            PickerTarget::QuickAddReminder => {
                self.qa_reminder = value;
            }
            PickerTarget::CreateReminder => {
                if let Some(view) = self.create_view.clone() {
                    view.update(cx, |view, cx| view.set_reminder_public(value, cx));
                }
            }
            PickerTarget::TaskReminder(id) => {
                let Some(remind_at) = value else {
                    return;
                };
                let Some(pool) = self.db.clone() else {
                    return;
                };
                let handle = self.service.handle();
                cx.spawn(async move |this, cx| {
                    let result = handle
                        .spawn(async move { service::create_reminder(&pool, id, remind_at).await })
                        .await;
                    match result.unwrap_or_else(|error| Err(error.to_string())) {
                        Ok(_) => {
                            this.update(cx, |this, cx| {
                                this.notice = Some("已设置提醒".into());
                                this.reload(cx);
                                cx.notify();
                            })
                            .ok();
                        }
                        Err(error) => {
                            this.update(cx, |this, cx| {
                                this.notice = Some(format!("设置提醒失败：{error}").into());
                                cx.notify();
                            })
                            .ok();
                        }
                    }
                })
                .detach();
            }
        }
    }

    /// 右键「复制任务」：core 克隆字段与子任务，完成态重置。
    fn duplicate_task(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let title = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.tasks.iter().find(|task| task.id == id))
            .map(|task| task.title.clone())
            .unwrap_or_else(|| "任务".to_string());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::duplicate_task(&pool, id).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(_) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("已复制为「{title}」").into());
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("复制失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn toggle_task_label(
        &mut self,
        task_id: i64,
        label_id: i64,
        linked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result =
                handle
                    .spawn(async move {
                        service::toggle_task_label(&pool, task_id, label_id, linked).await
                    })
                    .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(
                            if linked {
                                "已移除标签"
                            } else {
                                "已添加标签"
                            }
                            .into(),
                        );
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("标签更新失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 「我的一天」切换：已在今天则移出，否则加入。
    fn toggle_my_day(&mut self, id: i64, in_my_day: bool, cx: &mut Context<Self>) {
        if in_my_day {
            self.patch_task(
                id,
                serde_json::json!({ "my_day_date": null }),
                "已移出我的一天",
                cx,
            );
        } else {
            self.set_my_day(id, cx);
        }
    }

    /// 右键「添加评论」：打开多行输入弹层。
    fn open_comment(&mut self, task_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        self.comment_target = Some(task_id);
        self.comment_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let handle = self.comment_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn close_comment(&mut self, cx: &mut Context<Self>) {
        self.comment_target = None;
        cx.notify();
    }

    fn save_comment(&mut self, cx: &mut Context<Self>) {
        let Some(task_id) = self.comment_target else {
            return;
        };
        let content = self.comment_input.read(cx).value().trim().to_string();
        if content.is_empty() {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::create_comment(&pool, task_id, content).await })
                .await;
            match result.unwrap_or_else(|error| Err(error.to_string())) {
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.comment_target = None;
                        this.notice = Some("评论已添加".into());
                        this.reload(cx);
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.notice = Some(format!("评论保存失败：{error}").into());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 日历拖拽改期：保留原时分（零点/无截止归一到目标日 18:00），同日不动。
    fn drop_task_on_day(&mut self, task_id: i64, target_day: i64, cx: &mut Context<Self>) {
        let Some(task) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.tasks.iter().find(|task| task.id == task_id))
        else {
            return;
        };
        let Some(next) = logic::reschedule_due(task.due_date, target_day) else {
            return;
        };
        let message = format!("已改截止日期至 {}", date_utils::format_ymd(next));
        self.patch_task(
            task_id,
            serde_json::json!({ "due_date": next }),
            message,
            cx,
        );
    }

    /// 截止日期：相对今天偏移 offset_days 天（0=今天，1=明天）。
    fn set_due_offset(&mut self, id: i64, offset_days: i64, cx: &mut Context<Self>) {
        let due = date_utils::start_of_day(Local::now().timestamp_millis()) + offset_days * DAY_MS;
        self.set_due_ms(id, due, cx);
    }

    /// 直接写绝对毫秒截止（右键图标行的「一小时后/今晚/明天 09:00/下周一 09:00」）。
    fn set_due_ms(&mut self, id: i64, due: i64, cx: &mut Context<Self>) {
        self.patch_task(
            id,
            serde_json::json!({ "due_date": due }),
            "已更新截止日期",
            cx,
        );
    }

    // ───────────────────────────── 偏好 ─────────────────────────────

    fn set_theme_mode(&mut self, mode: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let dark = match mode {
            "dark" => true,
            "light" => false,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        self.theme_mode = mode.to_string();
        self.dark = dark;
        settings::save_theme_mode(mode);
        theme::apply(dark, Some(window), cx);
        self.stats_view.update(cx, |page, cx| {
            page.set_palette(dark);
            cx.notify();
        });
        cx.notify();
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Tauri color-theme 同口径：system → light → dark → system 三态循环。
        let mode = match self.theme_mode.as_str() {
            "system" => "light",
            "light" => "dark",
            _ => "system",
        };
        self.set_theme_mode(mode, window, cx);
    }

    /// 切页：所有入口（页签/侧栏/状态栏/快捷键/命令面板）统一走这里，
    /// 方向 + 序号驱动 250ms 入场；页签点击与侧栏/快捷键不再两种观感。
    fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        let old = Page::ALL
            .iter()
            .position(|candidate| *candidate == self.page)
            .unwrap_or(0) as f32;
        let new = Page::ALL
            .iter()
            .position(|candidate| *candidate == page)
            .unwrap_or(0) as f32;
        self.page_dir = if new >= old { 1. } else { -1. };
        self.page_seq += 1;
        let previous = self.page;
        self.page = page;
        if page == Page::Trash && !self.trash_loaded {
            self.refresh_trash(cx);
        }
        if page != Page::Todo {
            self.selected_task = None;
            // 离开待办页：关闭详情并释放附件缩略图/输入态（返回时按需重开）。
            if previous == Page::Todo
                && self.details_open
                && let Some(view) = self.detail_view.clone()
            {
                view.update(cx, |view, cx| view.close_silent(cx));
                self.details_open = false;
            }
        }
        // 离开统计/设置页：释放聚合与长列表（进入时懒加载重拉）。
        if previous == Page::Stats && page != Page::Stats {
            self.stats_loaded = false;
            let view = self.stats_view.clone();
            view.update(cx, |view, cx| view.clear(cx));
        }
        if previous == Page::Settings && page != Page::Settings {
            let view = self.settings_view.clone();
            view.update(cx, |view, _cx| view.release_lists());
        }
        cx.notify();
    }

    fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        self.prefs.view_mode = mode;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }

    /// 指定排序键（页签栏「⋯」菜单里的六档单选；与 React SortMenu 同语义）。
    fn set_sort_key(&mut self, key: SortKey, cx: &mut Context<Self>) {
        self.prefs.sort_key = key;
        self.prefs.sort_dir = None;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }

    fn toggle_sort_dir(&mut self, cx: &mut Context<Self>) {
        self.prefs.sort_dir = Some(self.prefs.effective_sort_dir().toggled());
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }

    /// 表头点列（表格视图）：同列再点切方向，换列走默认方向。
    pub fn set_sort_public(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = SortKey::from_key(key);
        if self.prefs.sort_key == key {
            self.toggle_sort_dir(cx);
        } else {
            self.set_sort_key(key, cx);
        }
    }

    /// 表格排序下拉：只换排序键，不改方向（与点击列头的「同列切方向」区分）。
    pub fn set_sort_key_public(&mut self, key: &str, cx: &mut Context<Self>) {
        self.set_sort_key(SortKey::from_key(key), cx);
    }

    /// 表格列布局（宽度/顺序/隐藏列）由表格视图回写；只落盘，页内视图已自更新。
    pub fn set_table_layout(
        &mut self,
        widths: Vec<f32>,
        order: Vec<String>,
        hidden: Vec<String>,
        _cx: &mut Context<Self>,
    ) {
        self.prefs.table_column_widths = Some(widths);
        self.prefs.table_column_order = Some(order);
        self.prefs.table_hidden_columns = Some(hidden);
        self.prefs.save();
    }

    fn toggle_hide_done(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.selection.quick_view(),
            Some(QuickView::Done) | Some(QuickView::Planned)
        ) {
            return;
        }
        self.prefs.hide_done = !self.prefs.hide_done;
        self.prefs.save();
        self.sync_views(cx);
        cx.notify();
    }

    /// 持久化列表分段/项目树折叠集合（本机视图态，300ms 去抖写盘）。
    fn persist_collapsible_state(&self) {
        let mut settings = settings::load();
        settings.collapsed_sections = self.collapsed.iter().cloned().collect();
        settings.collapsed_projects = self.collapsed_projects.iter().copied().collect();
        settings::save_debounced(&settings);
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let collapsed = self.prefs.sidebar_collapsed.unwrap_or(false);
        self.prefs.sidebar_collapsed = Some(!collapsed);
        self.prefs.save();
        // Argus `layout.rs:142-147`：侧栏宽度无过渡（即时切换），只有导航
        // 指示条自己滑动；内容在下一帧按新宽度重排。
        cx.notify();
    }

    /// 侧栏拖拽结束：吸附到 150–320 并落盘。
    fn end_sidebar_drag(&mut self, cx: &mut Context<Self>) {
        let Some((_, width)) = self.sidebar_drag.take() else {
            return;
        };
        self.sidebar_width = theme::clamp_nav_width(width);
        self.prefs.sidebar_width = Some(self.sidebar_width);
        self.prefs.save();
        cx.notify();
    }

    // ───────────────────────────── 派生数据 ─────────────────────────────

    fn now_ms(&self) -> i64 {
        Local::now().timestamp_millis()
    }

    fn project_map(&self) -> HashMap<i64, (String, Hsla)> {
        let mut map = HashMap::new();
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                map.insert(
                    project.id,
                    (project.title.clone(), project_color(&project.hex_color)),
                );
            }
        }
        map
    }

    /// 项目映射的共享副本：按 snapshot_rev 缓存，任务行/日历行按 id O(1) 取。
    fn project_map_shared(&self) -> std::rc::Rc<HashMap<i64, (String, Hsla)>> {
        let cached = self
            .project_map_cache
            .borrow()
            .as_ref()
            .filter(|(rev, _)| *rev == self.snapshot_rev)
            .map(|(_, map)| map.clone());
        if let Some(map) = cached {
            return map;
        }
        let map = std::rc::Rc::new(self.project_map());
        *self.project_map_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map
    }

    /// 标签 id →（标题, 染色）共享映射（snapshot_rev 键；行渲染 O(1)）。
    fn label_map_shared(&self) -> std::rc::Rc<HashMap<i64, (String, Hsla)>> {
        let cached = self
            .label_map_cache
            .borrow()
            .as_ref()
            .filter(|(rev, _)| *rev == self.snapshot_rev)
            .map(|(_, map)| map.clone());
        if let Some(map) = cached {
            return map;
        }
        let map: std::rc::Rc<HashMap<i64, (String, Hsla)>> = std::rc::Rc::new(
            self.snapshot
                .as_ref()
                .map(|snapshot| {
                    snapshot
                        .labels
                        .iter()
                        .map(|label| {
                            (
                                label.id,
                                (label.title.clone(), project_color(&label.hex_color)),
                            )
                        })
                        .collect::<HashMap<_, _>>()
                })
                .unwrap_or_default(),
        );
        *self.label_map_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map
    }

    fn selection_label(&self) -> String {
        if let Some((_, name, _)) = &self.active_filter {
            return name.clone();
        }
        match self.selection {
            Selection::QuickView(view) => view.label().to_string(),
            Selection::Project(id) => self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .projects
                        .iter()
                        .find(|project| project.id == id)
                        .map(|project| project.title.clone())
                })
                .unwrap_or_else(|| "项目".into()),
            Selection::Ungrouped => "未分组".into(),
        }
    }

    fn selection_color(&self) -> Hsla {
        if self.active_filter.is_some() {
            return Hsla::from(rgb(state::TODO_ACCENT));
        }
        match self.selection {
            Selection::QuickView(view) => Hsla::from(rgb(view.color())),
            Selection::Project(id) => self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .projects
                        .iter()
                        .find(|project| project.id == id)
                        .map(|project| project_color(&project.hex_color))
                })
                .unwrap_or_else(|| Hsla::from(rgb(state::TODO_ACCENT))),
            Selection::Ungrouped => Palette::of(false).muted,
        }
    }

    /// 侧栏八宫格计数。
    ///
    /// 六档直接取 core 的 overview 总数（`COUNT(*)`，与载入行数无关）；
    /// 「我的一天」「计划内」没有对应的 overview 查询，按已载入行数统计
    /// （50k 装载上限内准确，超出时低估——接入窗口化查询时一并下推）。
    fn quick_counts(&self) -> [i64; 8] {
        let Some(snapshot) = &self.snapshot else {
            return [0; 8];
        };
        let today_zero = date_utils::start_of_day(self.now_ms());
        if let Some((rev, day, counts)) = *self.quick_counts_cache.borrow()
            && rev == self.snapshot_rev
            && day == today_zero
        {
            return counts;
        }
        let mut counts = [0i64; 8];
        for (index, view) in QuickView::ALL.iter().enumerate() {
            counts[index] = match view {
                QuickView::All => snapshot.all,
                QuickView::Undone => snapshot.undone,
                QuickView::Done => snapshot.done,
                QuickView::Today => snapshot.today,
                QuickView::Week => snapshot.week,
                QuickView::Favorite => snapshot.favorite,
                QuickView::MyDay | QuickView::Planned => snapshot
                    .tasks
                    .iter()
                    .filter(|task| logic::matches_quick_view(task, *view, today_zero))
                    .count() as i64,
            };
        }
        *self.quick_counts_cache.borrow_mut() = Some((self.snapshot_rev, today_zero, counts));
        counts
    }

    /// 项目视图作用域：自身 + 全部后代项目 id（Tauri `projectIdsWithDescendants`）。
    fn project_scope_ids(&self, root: i64) -> std::rc::Rc<HashSet<i64>> {
        if let Some((rev, map)) = self.project_scope_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && let Some(scope) = map.get(&root)
        {
            return scope.clone();
        }
        // 全量作用域一次建好（snapshot_rev 键）：children 邻接表 + 每个根一次 DFS，
        // 取代旧实现「每行各建一次 uuid 映射 + 迭代闭包」的 O(P²)。
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(HashSet::from([root]));
        };
        let uuid_by_id: HashMap<&str, i64> = snapshot
            .projects
            .iter()
            .map(|project| (project.uuid.as_str(), project.id))
            .collect();
        let mut children: HashMap<i64, Vec<i64>> = HashMap::new();
        for project in &snapshot.projects {
            if let Some(parent) =
                crate::project_tree::normalize_parent_uuid(project.parent_uuid.as_deref())
                && let Some(parent_id) = uuid_by_id.get(parent.as_str())
            {
                children.entry(*parent_id).or_default().push(project.id);
            }
        }
        let mut map: HashMap<i64, std::rc::Rc<HashSet<i64>>> =
            HashMap::with_capacity(snapshot.projects.len());
        for project in &snapshot.projects {
            let mut ids: HashSet<i64> = HashSet::new();
            let mut stack = vec![project.id];
            while let Some(id) = stack.pop() {
                if !ids.insert(id) {
                    continue;
                }
                if let Some(next) = children.get(&id) {
                    stack.extend(next.iter().copied());
                }
            }
            map.insert(project.id, std::rc::Rc::new(ids));
        }
        let map = std::rc::Rc::new(map);
        *self.project_scope_cache.borrow_mut() = Some((self.snapshot_rev, map.clone()));
        map.get(&root)
            .cloned()
            .unwrap_or_else(|| std::rc::Rc::new(HashSet::from([root])))
    }

    /// 项目行计数：快照期一次算好「根 → 含全部后代 undone」，行内 O(1)。
    fn project_undone_total(&self, root: i64) -> i64 {
        let Some(snapshot) = &self.snapshot else {
            return 0;
        };
        let cached = {
            let cache = self.project_undone_totals.borrow();
            cache
                .as_ref()
                .filter(|(rev, _)| *rev == self.snapshot_rev)
                .map(|(_, map)| map.clone())
        };
        if let Some(map) = cached {
            return map.get(&root).copied().unwrap_or(0);
        }
        let mut totals = HashMap::with_capacity(snapshot.projects.len());
        for project in &snapshot.projects {
            let total = self
                .project_scope_ids(project.id)
                .iter()
                .filter_map(|id| snapshot.project_undone.get(id))
                .sum::<i64>();
            totals.insert(project.id, total);
        }
        let totals = std::rc::Rc::new(totals);
        *self.project_undone_totals.borrow_mut() = Some((self.snapshot_rev, totals.clone()));
        totals.get(&root).copied().unwrap_or(0)
    }

    /// 时间轴按天分组（键 = 可见任务 Rc 身份 + 范围首日 + 天数）。
    ///
    /// 分组内已按 `block.start_ms` 排序，渲染期逐日直接借用，不再 clone 整表。
    fn timeline_by_day(
        &self,
        tasks: &std::rc::Rc<Vec<TodoTaskListItem>>,
        range_anchor: i64,
        day_count: i64,
    ) -> std::rc::Rc<HashMap<i64, Vec<(TodoTaskListItem, logic::TaskTimeBlock)>>> {
        if let Some((cached_tasks, cached_anchor, cached_days, map)) =
            self.timeline_cache.borrow().as_ref()
            && std::rc::Rc::ptr_eq(cached_tasks, tasks)
            && *cached_anchor == range_anchor
            && *cached_days == day_count
        {
            return map.clone();
        }
        let mut map: HashMap<i64, Vec<(TodoTaskListItem, logic::TaskTimeBlock)>> = HashMap::new();
        for task in tasks.iter() {
            let Some(block) = logic::task_time_block(task) else {
                continue;
            };
            let Some(index) = logic::block_day_index(&block, range_anchor, day_count) else {
                continue;
            };
            map.entry(range_anchor + index * DAY_MS)
                .or_default()
                .push((task.clone(), block));
        }
        for blocks in map.values_mut() {
            blocks.sort_by_key(|(_, block)| block.start_ms);
        }
        let map = std::rc::Rc::new(map);
        *self.timeline_cache.borrow_mut() =
            Some((tasks.clone(), range_anchor, day_count, map.clone()));
        map
    }

    /// 行缓存相关偏好子集（见 [`RowsCache::rows_key`]）。
    fn rows_cache_key(&self) -> (bool, SortKey, SortDir) {
        (
            self.prefs.hide_done,
            self.prefs.sort_key,
            self.prefs.effective_sort_dir(),
        )
    }

    fn visible_rows(&self) -> std::rc::Rc<Vec<ListRow>> {
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(Vec::new());
        };
        let now_ms = self.now_ms();
        let today_zero = date_utils::start_of_day(now_ms);
        // P15：仅在跨过下一条截止时使派生列表失效，不再按分钟桶每分钟重算。
        if let Some(next) = self.next_overdue_ms.get()
            && now_ms >= next
        {
            self.next_overdue_ms
                .set(logic::next_overdue_boundary(&snapshot.tasks, now_ms));
            self.overdue_gen.set(self.overdue_gen.get().wrapping_add(1));
        }
        let overdue_gen = self.overdue_gen.get();
        let active_key = self
            .active_filter
            .as_ref()
            .map(|(id, _, conditions)| (*id, conditions.clone()));
        let mut cache = self.rows_cache.borrow_mut();
        if let Some(cached) = cache.as_ref()
            && cached.snapshot_rev == self.snapshot_rev
            && cached.selection == self.selection
            && cached.rows_key == self.rows_cache_key()
            && cached.keyword == self.keyword
            && cached.collapsed == self.collapsed
            && cached.today_zero == today_zero
            && cached.overdue_gen == overdue_gen
            && cached.active_filter.as_ref().map(|(id, _)| *id)
                == active_key.as_ref().map(|(id, _)| *id)
            && cached
                .active_filter
                .as_ref()
                .map(|(_, conditions)| std::rc::Rc::as_ptr(conditions))
                == active_key
                    .as_ref()
                    .map(|(_, conditions)| std::rc::Rc::as_ptr(conditions))
            && cached.status_filter == self.status_filter
            && cached.priority_filter == self.priority_filter
            && cached.label_filter == self.label_filter
        {
            return cached.rows.clone();
        }
        // P13：保存筛选器 → 工具栏筛选 → 项目作用域合成单次过滤，
        // 最坏情况只克隆一份任务表（旧实现每级各克隆一次，50k 下 4 份）。
        let has_toolbar_filters = self.status_filter != 0
            || self.priority_filter.is_some()
            || self.label_filter.is_some();
        let project_scope = match self.selection {
            Selection::Project(root) => Some(self.project_scope_ids(root)),
            _ => None,
        };
        let empty_labels: Vec<i64> = Vec::new();
        let conditions = self
            .active_filter
            .as_ref()
            .map(|(_, _, conditions)| conditions);
        let needs_prefilter =
            conditions.is_some() || has_toolbar_filters || project_scope.is_some();
        // N3：保存筛选/工具栏筛选/项目作用域谓词下推，和可见性/关键词合成一趟扫描。
        let prefilter = needs_prefilter.then(|| {
            |task: &TodoTaskListItem| -> bool {
                if let Some(conditions) = conditions
                    && !logic::matches_saved_filter(
                        task,
                        conditions,
                        today_zero,
                        snapshot
                            .task_label_index
                            .get(&task.id)
                            .map(Vec::as_slice)
                            .unwrap_or(empty_labels.as_slice()),
                        snapshot.reminder_task_ids.contains(&task.id),
                        snapshot.attachment_task_ids.contains(&task.id),
                        snapshot.open_subtask_task_ids.contains(&task.id),
                    )
                {
                    return false;
                }
                if has_toolbar_filters {
                    let status_ok = self.status_filter == 0
                        || self.status_filter & status_of(&task.status) != 0;
                    let priority_ok = self
                        .priority_filter
                        .is_none_or(|priority| task.priority == priority);
                    let label_ok = self.label_filter.is_none_or(|label_id| {
                        snapshot
                            .task_label_index
                            .get(&task.id)
                            .is_some_and(|ids| ids.contains(&label_id))
                    });
                    if !(status_ok && priority_ok && label_ok) {
                        return false;
                    }
                }
                if let Some(scope) = &project_scope
                    && !task
                        .project_id
                        .is_some_and(|project_id| scope.contains(&project_id))
                {
                    return false;
                }
                true
            }
        });
        let rows_selection = match self.selection {
            Selection::Project(_) => Selection::QuickView(QuickView::All),
            selection => selection,
        };
        let projection = logic::build_list_projection(
            &snapshot.tasks,
            rows_selection,
            &self.prefs,
            &self.keyword,
            &self.collapsed,
            prefilter
                .as_ref()
                .map(|accept| accept as &dyn Fn(&TodoTaskListItem) -> bool),
        );
        let rows = std::rc::Rc::new(projection.rows);
        // P5：行只存下标，任务数据在本缓存里只出现一次；列表行与
        // `visible_tasks_shared()` 的消费者（日历/看板/矩阵/表格）共用这一份。
        let task_list = std::rc::Rc::new(projection.tasks);
        let task_count = rows
            .iter()
            .filter(|row| matches!(row, ListRow::Task(_)))
            .count() as i64;
        let done_count = rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Task(index) if task_list[*index].done != 0 => Some(1i64),
                _ => None,
            })
            .sum();
        let sizes: std::rc::Rc<Vec<Size<Pixels>>> = std::rc::Rc::new(
            rows.iter()
                .map(|row| {
                    let height = match row {
                        ListRow::Header { .. } | ListRow::DoneDay { .. } => GROUP_HEADER_HEIGHT,
                        ListRow::Task(_) => ROW_HEIGHT,
                    };
                    size(px(1280.), px(height))
                })
                .collect(),
        );
        let content_height: f32 = sizes.iter().map(|size| f32::from(size.height)).sum();
        *cache = Some(RowsCache {
            snapshot_rev: self.snapshot_rev,
            selection: self.selection,
            rows_key: self.rows_cache_key(),
            keyword: self.keyword.clone(),
            collapsed: self.collapsed.clone(),
            today_zero,
            overdue_gen,
            active_filter: active_key,
            status_filter: self.status_filter,
            priority_filter: self.priority_filter,
            label_filter: self.label_filter,
            sizes,
            content_height,
            tasks: task_list,
            task_count,
            done_count,
            nav: std::cell::RefCell::new(None),
            rows: rows.clone(),
        });
        rows
    }

    /// 行缓存里的 (任务数, 已完成数)；未命中时先构建缓存。
    fn visible_row_counts(&self) -> (i64, i64) {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return (cache.task_count, cache.done_count);
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| (cache.task_count, cache.done_count))
            .unwrap_or_default()
    }

    /// 复用行缓存里的行高数组（不在每帧重算 14k Size）。
    fn visible_row_sizes(&self) -> std::rc::Rc<Vec<Size<Pixels>>> {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return cache.sizes.clone();
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.sizes.clone())
            .unwrap_or_default()
    }

    /// 列表内容总高（滚动条 content 口径；随行缓存一次求得，不再每帧求和）。
    fn visible_content_height(&self) -> f32 {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return cache.content_height;
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.content_height)
            .unwrap_or(0.)
    }

    /// 当前可见任务投影（Rc 缓存；非列表视图按引用迭代，不再每帧深拷贝）。
    /// 单行/小批量写路径的乐观 patch（P4）：先改快照让行立即重绘，写库成功后
    /// 的 reload 仍是真值收敛者（失败走 reload 回滚）。
    fn apply_task_updates_optimistic(
        &mut self,
        ids: &[i64],
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        if ids.is_empty() {
            return;
        }
        let now = self.now_ms();
        // P7：只有改变聚合口径的字段才重算计数/逾期边界；标题、描述、优先级、
        // 状态、位置等纯字段写在 50k 库上不再各自触发两趟全表扫描。
        let counts_dirty = input.done.is_some()
            || input.due_date.is_some()
            || input.project_id.is_some()
            || input.is_favorite.is_some();
        let boundary_dirty = input.done.is_some() || input.due_date.is_some();
        {
            let Some(snapshot) = self.snapshot.as_mut() else {
                return;
            };
            let mut changed = false;
            for id in ids {
                let Some(index) = self.task_by_id.get(id).copied() else {
                    continue;
                };
                let Some(task) = snapshot.tasks.get_mut(index) else {
                    continue;
                };
                if let Some(title) = &input.title {
                    task.title = title.clone();
                }
                if let Some(description) = &input.description {
                    task.description = description.clone();
                }
                if let Some(project_id) = input.project_id {
                    task.project_id = project_id;
                }
                if let Some(priority) = input.priority {
                    task.priority = priority.clamp(0, 5);
                }
                if let Some(status) = &input.status {
                    task.status = status.clone();
                }
                if let Some(done) = input.done {
                    task.done = done;
                }
                if let Some(done_at) = input.done_at {
                    task.done_at = done_at;
                }
                if let Some(due_date) = input.due_date {
                    task.due_date = due_date;
                }
                if let Some(start_date) = input.start_date {
                    task.start_date = start_date;
                }
                if let Some(repeat_mode) = input.repeat_mode {
                    task.repeat_mode = repeat_mode;
                }
                if let Some(percent_done) = input.percent_done {
                    task.percent_done = percent_done;
                }
                if let Some(position) = input.position {
                    task.position = position;
                }
                if let Some(is_favorite) = input.is_favorite {
                    task.is_favorite = is_favorite;
                }
                if let Some(my_day_date) = input.my_day_date {
                    task.my_day_date = my_day_date;
                }
                if let Some(duration_minutes) = input.duration_minutes {
                    task.duration_minutes = duration_minutes;
                }
                task.updated_at = now;
                changed = true;
            }
            if !changed {
                return;
            }
            if counts_dirty {
                snapshot.recompute_counts();
            }
            if boundary_dirty {
                self.next_overdue_ms
                    .set(logic::next_overdue_boundary(&snapshot.tasks, now));
            }
        }
        self.snapshot_rev = self.snapshot_rev.wrapping_add(1);
        {
            let now = std::time::Instant::now();
            let mut pending = self.self_events.borrow_mut();
            // bounded: 5s 时间窗 + 乐观写过的任务 id；reload 时整体清空。
            pending.retain(|_, at| {
                now.saturating_duration_since(*at) < std::time::Duration::from_secs(5)
            });
            for id in ids {
                pending.insert(*id, now);
            }
        }
        self.sync_views(cx);
        cx.notify();
    }

    /// 详情字段写成功后的主壳收敛：乐观 patch 快照并登记自写事件，
    /// 事件泵随即吞掉同批 `todo_tasks` Update，不再为一次字段写拉 50k 快照。
    pub fn apply_detail_write(
        &mut self,
        id: i64,
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        self.apply_task_update_optimistic(id, input, cx);
    }

    fn apply_task_update_optimistic(
        &mut self,
        id: i64,
        input: &orbit_core::models::business::TodoTaskUpdateInput,
        cx: &mut Context<Self>,
    ) {
        self.apply_task_updates_optimistic(&[id], input, cx);
    }

    /// 导航索引（id → 任务序号 / 行号；随行缓存构建一次）。
    fn nav_index(&self) -> std::rc::Rc<NavIndex> {
        let _ = self.visible_rows();
        let empty = || {
            std::rc::Rc::new(NavIndex {
                ids: Vec::new(),
                order: std::collections::HashMap::new(),
                row: std::collections::HashMap::new(),
            })
        };
        let cache = self.rows_cache.borrow();
        let Some(cache) = cache.as_ref() else {
            return empty();
        };
        if let Some(nav) = cache.nav.borrow().as_ref().cloned() {
            return nav;
        }
        let mut ids = Vec::new();
        let mut order = std::collections::HashMap::new();
        let mut row = std::collections::HashMap::new();
        for (index, item) in cache.rows.iter().enumerate() {
            if let ListRow::Task(task_index) = item {
                let task = &cache.tasks[*task_index];
                order.insert(task.id, ids.len());
                row.insert(task.id, index);
                ids.push(task.id);
            }
        }
        let nav = std::rc::Rc::new(NavIndex { ids, order, row });
        *cache.nav.borrow_mut() = Some(nav.clone());
        nav
    }

    fn visible_tasks_shared(&self) -> std::rc::Rc<Vec<TodoTaskListItem>> {
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            return cache.tasks.clone();
        }
        self.visible_rows();
        self.rows_cache
            .borrow()
            .as_ref()
            .map(|cache| cache.tasks.clone())
            .unwrap_or_else(|| std::rc::Rc::new(Vec::new()))
    }

    /// 兼容旧调用点（需要独有 Vec 时用；热路径改用 [`Self::visible_tasks_shared`]）。
    fn visible_tasks(&self) -> Vec<TodoTaskListItem> {
        self.visible_tasks_shared().as_ref().clone()
    }

    fn stats(&self) -> std::rc::Rc<StatsData> {
        let Some(snapshot) = &self.snapshot else {
            return std::rc::Rc::new(StatsData::default());
        };
        let today_zero = date_utils::start_of_day(self.now_ms());
        let now = self.now_ms();
        // P13：逾期计数只在下一条截止时刻失效；其余字段随日界/快照代次失效。
        if let Some(until) = self.stats_until.get()
            && now >= until
        {
            *self.stats_cache.borrow_mut() = None;
            self.stats_until.set(None);
        }
        if let Some((rev, day, stats)) = self.stats_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *day == today_zero
        {
            return stats.clone();
        }
        let mut stats = StatsData {
            total: snapshot.all,
            today_done: 0,
            today_planned_minutes: 0,
            undone: snapshot.undone,
            done: snapshot.done,
            today: snapshot.today,
            week: snapshot.week,
            favorite: snapshot.favorite,
            projects: snapshot.projects.len() as i64,
            ..Default::default()
        };
        let day_end = today_zero + DAY_MS;
        for task in &snapshot.tasks {
            if task.done == 0 && task.due_date.is_some_and(|due| due < now) {
                stats.overdue += 1;
            }
            // 今日已达成：按完成时刻落本地日界（Tauri `today-strip.tsx` 同口径）。
            if task.done != 0
                && task
                    .done_at
                    .is_some_and(|done_at| done_at >= today_zero && done_at < day_end)
            {
                stats.today_done += 1;
            }
            // 今日已排：未完成且 due 落今日窗口的预计时长合计（逾期不计，未设时长跳过）。
            if task.done == 0
                && task
                    .due_date
                    .is_some_and(|due| due >= today_zero && due < day_end)
            {
                stats.today_planned_minutes +=
                    task.duration_minutes.filter(|m| *m > 0).unwrap_or(0);
            }
            if task.priority >= 0 {
                let index = task.priority.clamp(0, 5) as usize;
                stats.priority_counts[index] += 1;
            }
        }
        // 近 7 天分桶并入同一派生周期（纯函数单遍扫描）。
        let (created_days, done_days) = logic::daily_activity(&snapshot.tasks, today_zero);
        for offset in (0..7).rev() {
            let day = today_zero - offset * DAY_MS;
            let label = date_utils::format_day_label_at(day, now);
            let index = (6 - offset) as usize;
            stats
                .daily_created
                .push((format_weekday(label.as_str()), created_days[index]));
            stats
                .daily_done
                .push((format_weekday(label.as_str()), done_days[index]));
        }
        let mut project_rows: Vec<(String, Hsla, i64, i64)> = Vec::new();
        for project in &snapshot.projects {
            // 未完成数直接取快照的单遍聚合（不再每项目扫全量 20k）。
            let unfinished = snapshot
                .project_undone
                .get(&project.id)
                .copied()
                .unwrap_or(0);
            if unfinished == 0 {
                continue;
            }
            project_rows.push((
                project.title.clone(),
                project_color(&project.hex_color),
                unfinished,
                0,
            ));
        }
        project_rows.sort_by_key(|row| std::cmp::Reverse(row.2));
        stats.project_rows = project_rows.into_iter().take(6).collect();
        self.stats_until
            .set(logic::next_overdue_boundary(&snapshot.tasks, now));
        // N5：命中与返回都只克隆 Rc，统计包每代次只构造一次。
        let stats = std::rc::Rc::new(stats);
        *self.stats_cache.borrow_mut() = Some((self.snapshot_rev, today_zero, stats.clone()));
        stats
    }

    // ───────────────────────────── 渲染：壳层 ─────────────────────────────

    fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let filled = !self.keyword.is_empty();
        let border = if filled {
            p.accent.opacity(0.55)
        } else {
            p.stroke
        };
        let bg = if filled {
            mix(p.control, p.accent, 0.09)
        } else if self.search_focused {
            p.layer_strong
        } else {
            p.control
        };
        // Argus 搜索框：30% 视口宽、上限 480；图标 10 内缩，文字 34 起。
        let width = (f32::from(window.viewport_size().width) * 0.3).clamp(280., 480.);

        let mut field = div()
            .relative()
            .flex()
            .items_center()
            .w(px(width))
            .h(px(32.))
            .rounded(px(RADIUS))
            .border_1()
            .border_color(border)
            .bg(bg)
            // Argus layout.rs 947-978：空闲未过滤时 hover 出 control_hover 面。
            .when(!self.search_focused && !filled, move |frame| {
                frame.hover(move |style| style.bg(p.control_hover))
            })
            .pl(px(10.))
            .pr(px(7.))
            .gap(px(8.))
            .child(widgets::icon(
                icons::SEARCH,
                16.,
                if filled { p.accent } else { p.muted },
            ))
            .child(
                div().flex_1().min_w_0().ml(px(0.)).child(
                    crate::ui::field::input(&self.search)
                        .appearance(false)
                        .bordered(false) // 清空钮（Argus `.cleanable(true)`）。
                        .cleanable(true),
                ),
            );
        if !filled && !self.search_focused {
            // Argus layout.rs 986-997：搜索框提示是单个 11px 键帽，不按 `+` 拆分。
            field = field.child(crate::ui::field::search_hint(&p, "Ctrl+F"));
        }
        // 聚焦 2px / 过滤 1px 强调底线；空闲画 1px control_edge（Argus 搜索框口径）。
        if self.search_focused {
            field = field.child(crate::ui::field::accent_edge(&p));
        } else if filled {
            field = field.child(
                div()
                    .absolute()
                    .left(px(1.))
                    .right(px(1.))
                    .bottom_0()
                    .h(px(1.))
                    .bg(p.accent),
            );
        } else {
            field = field.child(crate::ui::field::control_edge(&p));
        }

        let mut actions = div().flex().items_center().gap(px(2.)).pr(px(4.));
        {
            let entity = cx.entity();

            let sync = entity.clone();
            let sync_tip = if self.syncing {
                "正在同步…".to_string()
            } else {
                match &self.sync_badge {
                    Some(SyncBadge::Error(message)) => format!("同步失败：{message}"),
                    Some(SyncBadge::Success) => "上次同步成功".to_string(),
                    None if self.sync_configured => "云同步已配置".to_string(),
                    None => "云同步设置".to_string(),
                }
            };
            // 成功对勾（1.8s）替换云朵；失败红点常驻在云朵右上角（Tauri 同口径）。
            let success = !self.syncing && matches!(self.sync_badge, Some(SyncBadge::Success));
            let failed = !self.syncing && matches!(self.sync_badge, Some(SyncBadge::Error(_)));
            let glyph = if success {
                widgets::icons::CHECK
            } else {
                "icons/cloud.svg"
            };
            let color = if self.sync_configured || self.syncing || success {
                p.accent
            } else {
                p.muted
            };
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            let slot = trigger_bounds.clone();
            let button = widgets::toolbar_icon_button(&p, "tb-sync", glyph)
                .text_color(color)
                .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                .on_click(move |_, window, cx: &mut App| {
                    let anchor = crate::ui::menu::trigger_anchor(&trigger_bounds, window);
                    sync.update(cx, |this, cx| this.open_sync_menu(anchor, window, cx));
                });
            // 失败红点在按钮右上角（套一层相对容器，不动按钮内部布局）。
            let button = div().relative().child(button).when(failed, |wrap| {
                wrap.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(px(6.))
                        .rounded_full()
                        .bg(p.danger),
                )
            });
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-sync",
                sync_tip,
                button,
                cx,
            ));

            let reload = entity.clone();
            let button = widgets::toolbar_icon_button(&p, "tb-reload", icons::REFRESH).on_click(
                move |_, _window, cx: &mut App| {
                    reload.update(cx, |this, cx| this.reload(cx));
                },
            );
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-reload",
                "刷新数据",
                button,
                cx,
            ));

            let theme_toggle = entity.clone();
            let theme_tip = if self.dark {
                "切换浅色"
            } else {
                "切换深色"
            };
            let button = widgets::toolbar_icon_button(
                &p,
                "tb-theme",
                if self.dark { icons::SUN } else { icons::MOON },
            )
            .on_click(move |_, window, cx: &mut App| {
                theme_toggle.update(cx, |this, cx| this.toggle_theme(window, cx));
            });
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-theme",
                theme_tip,
                button,
                cx,
            ));

            let sidebar = entity;
            let button = widgets::toolbar_icon_button(&p, "tb-sidebar", icons::PANEL).on_click(
                move |_, _window, cx: &mut App| {
                    sidebar.update(cx, |this, cx| this.toggle_sidebar(cx));
                },
            );
            actions = actions.child(crate::ui::tooltip::trigger(
                "tip-tb-sidebar",
                "收起 / 展开侧栏",
                button,
                cx,
            ));
        }

        div()
            .id("toolbar")
            .relative()
            .flex()
            .items_center()
            .h(px(theme::TOOLBAR_HEIGHT))
            .w_full()
            // Argus layout.rs：标题栏无底部分隔线（内容自身留白分层）。
            .bg(p.background)
            // 拖拽区只标在品牌块与中部空白：整条 toolbar 若也挂 Drag，
            // 其命中框先于子级 caption 按钮注册，右上三键会被抢成拖动。
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(12.))
                    .w(px(theme::NAV_WIDTH))
                    .window_control_area(WindowControlArea::Drag)
                    .child(img(APP_ICON).size(px(24.)).flex_shrink_0())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("循迹"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .px(px(12.))
                    .child(field),
            )
            .child(actions)
            .child(widgets::v_divider(&p))
            .child(shell::caption_buttons(&p, window.is_maximized()))
    }

    fn page_bar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = Palette::current(cx);
        // 顶部页签已撤：统计/回收站移入左下角（与设置/关于同组），
        // 本行只保留待办页的动作工具（新建/模板/视图/详情/更多）。
        let mut trailing: Vec<AnyElement> = Vec::new();
        if self.page == Page::Todo {
            trailing.push(
                widgets::button_with_icon(&p, "new-task", "新建", icons::PLUS, ButtonKind::Primary)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_create(window, cx)
                        }),
                    )
                    .into_any_element(),
            );
            // 工具栏独立「模板」下拉（Tauri `task-panel.tsx` 同入口）。
            trailing.push({
                let trigger_bounds = crate::ui::menu::trigger_bounds();
                let slot = trigger_bounds.clone();
                widgets::button_with_icon(
                    &p,
                    "page-templates",
                    "模板",
                    "icons/layers.svg",
                    ButtonKind::Ghost,
                )
                .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let icon_color = p.muted;
                    let templates = this
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.templates.clone())
                        .unwrap_or_default();
                    let mut menu = MenuItems::default();
                    if templates.is_empty() {
                        menu = menu.item(OrbitMenuItem::new("暂无模板").disabled(true));
                    }
                    for template in templates {
                        let entity = cx.entity().downgrade();
                        let template_id = template.id;
                        menu = menu.item(
                            OrbitMenuItem::new(template.name.clone())
                                .icon("icons/layers.svg", icon_color)
                                .on_click(move |window, cx| {
                                    let _ = entity.update(cx, |this, cx| {
                                        this.open_create_with_template(template_id, window, cx);
                                    });
                                }),
                        );
                    }
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        menu.into_vec(),
                        window,
                        cx,
                    );
                }))
                .into_any_element()
            });
            // Argus 分段控件：五个视图是同一轨道里的选项，选中胶囊 250ms 滑动。
            let segments: Vec<crate::ui::segmented::SegmentItem> = ViewMode::ALL
                .into_iter()
                .map(|mode| {
                    crate::ui::segmented::SegmentItem::icon(
                        mode.icon(),
                        mode.label(),
                        self.prefs.view_mode == mode,
                    )
                })
                .collect();
            let views = cx.entity().downgrade();
            trailing.push(
                crate::ui::segmented::segments(
                    &p,
                    "view-modes",
                    &segments,
                    move |index, _: &ClickEvent, _window, cx| {
                        let mode = ViewMode::ALL[index];
                        views
                            .update(cx, |this, cx| this.set_view_mode(mode, cx))
                            .ok();
                    },
                    window,
                    cx,
                )
                .into_any_element(),
            );
            trailing.push(
                widgets::icon_button(&p, "details-toggle", icons::PANEL, 28., self.details_open)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.details_open = !this.details_open;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            trailing.push(widgets::v_divider(&p).into_any_element());
            trailing.push(self.page_overflow_menu(&p, cx));
        }

        let mut bar = div()
            .flex()
            .items_center()
            .h(px(theme::TAB_BAR_HEIGHT))
            // 与上方标题栏拉开一条间距（用户口径：工具按钮不要贴着顶栏）。
            .mt(px(6.))
            .mb(px(theme::TAB_BAR_GAP))
            .w_full()
            .pl(px(12.))
            .pr(px(12.))
            .bg(p.background)
            .child(
                div()
                    .flex_1()
                    .min_w(px(16.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            );
        if !trailing.is_empty() {
            bar = bar.child(div().flex().items_center().gap(px(2.)).children(trailing));
        }
        bar
    }

    /// 页签栏右侧「⋯」：低频动作收进 Argus 规格菜单。
    /// 菜单内容在点击时按当前状态重建；宿主是独立 overlay，不重渲整页。
    fn page_overflow_menu(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let entity = cx.entity().downgrade();
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        let slot = trigger_bounds.clone();
        let button = Button::new("page-more")
            .ghost()
            .compact()
            .rounded(px(theme::RADIUS))
            .icon(widgets::icon(icons::MORE, 16., p.ink))
            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let items = this.page_more_items(&p, entity.clone());
                let host = this.menu_host.clone();
                host.update(cx, |host, cx| {
                    host.open(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        items,
                        window,
                        cx,
                    )
                });
            }));
        crate::ui::tooltip::trigger("tip-page-more", "更多", button, cx).into_any_element()
    }

    /// 「⋯」菜单项（每次打开按当前筛选/排序/模板重建）。
    fn page_more_items(&self, p: &Palette, entity: WeakEntity<Self>) -> Vec<OrbitMenuItem> {
        let now = self.now_ms();
        let sort_key = self.prefs.sort_key;
        let hide_done = self.prefs.hide_done;
        let ascending = self.prefs.effective_sort_dir() == SortDir::Asc;
        let templates = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.templates.clone())
            .unwrap_or_default();
        let status_current = self.status_filter;
        let priority_current = self.priority_filter;
        let label_filter_name = self.snapshot.as_ref().and_then(|snapshot| {
            self.label_filter.and_then(|id| {
                snapshot
                    .labels
                    .iter()
                    .find(|label| label.id == id)
                    .map(|label| label.title.clone())
            })
        });

        let mut items = Vec::new();
        let triage = entity.clone();
        items.push(
            OrbitMenuItem::new("分诊收件箱")
                .icon(icons::INBOX, p.muted)
                .on_click(move |_window, cx| {
                    let _ = triage.update(cx, |this, cx| this.open_triage(cx));
                }),
        );
        let weekly = entity.clone();
        items.push(
            OrbitMenuItem::new("周回顾")
                .icon(icons::CLOCK, p.muted)
                .on_click(move |window, cx| {
                    let _ = weekly.update(cx, |this, cx| this.open_weekly_review(window, cx));
                }),
        );
        let review = entity.clone();
        items.push(
            OrbitMenuItem::new("项目回顾")
                .icon("icons/folder-sync.svg", p.muted)
                .on_click(move |window, cx| {
                    let _ = review.update(cx, |this, cx| this.open_review(window, cx));
                }),
        );
        let plan = entity.clone();
        items.push(
            OrbitMenuItem::new("规划今天")
                .icon(icons::CALENDAR_CLOCK, p.muted)
                .on_click(move |window, cx| {
                    let _ = plan.update(cx, |this, cx| {
                        this.open_plan_day(now, window, cx);
                    });
                }),
        );

        items.push(OrbitMenuItem::separator());
        let save_filter = entity.clone();
        items.push(
            OrbitMenuItem::new("保存当前筛选器")
                .icon(icons::FILTER, p.muted)
                .on_click(move |window, cx| {
                    let _ = save_filter.update(cx, |this, cx| {
                        this.open_saved_filter(window, cx);
                    });
                }),
        );
        for template in &templates {
            let template_entity = entity.clone();
            let template_id = template.id;
            let template_name = template.name.clone();
            items.push(
                OrbitMenuItem::new(format!("模板：{template_name}"))
                    .icon("icons/copy-plus.svg", p.muted)
                    .on_click(move |window, cx| {
                        let _ = template_entity.update(cx, |this, cx| {
                            this.open_create_with_template(template_id, window, cx);
                        });
                    }),
            );
        }
        if !templates.is_empty() {
            items.push(OrbitMenuItem::separator());
        }

        let labels = entity.clone();
        let label_count = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.labels.len())
            .unwrap_or(0);
        let mut label_item = OrbitMenuItem::new("标签管理").icon(icons::TAG, p.muted);
        if label_count > 0 {
            // B16：行尾 detail 第二列（Argus menus.rs 计数位）。
            label_item = label_item.detail(label_count.to_string());
        }
        items.push(label_item.on_click(move |window, cx| {
            let _ = labels.update(cx, |this, cx| {
                this.open_label_manager(window, cx);
            });
        }));
        items.push(OrbitMenuItem::separator());

        for key in SortKey::ALL {
            let sort = entity.clone();
            items.push(
                OrbitMenuItem::new(key.label())
                    .icon(icons::SORT, p.muted)
                    .checked(key == sort_key)
                    .on_click(move |_window, cx| {
                        let _ = sort.update(cx, |this, cx| this.set_sort_key(key, cx));
                    }),
            );
        }
        let direction = entity.clone();
        items.push(
            OrbitMenuItem::new(if ascending {
                "排序方向：升序 → 降序"
            } else {
                "排序方向：降序 → 升序"
            })
            .on_click(move |_window, cx| {
                let _ = direction.update(cx, |this, cx| this.toggle_sort_dir(cx));
            }),
        );

        let mut status_items = vec![
            OrbitMenuItem::new("不限")
                .checked(status_current == 0)
                .on_click({
                    let status = entity.clone();
                    move |_window, cx| {
                        let _ = status.update(cx, |this, cx| {
                            this.status_filter = 0;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }
                }),
        ];
        for value in 0..3u8 {
            let next = status_current ^ status_bit(value);
            let status = entity.clone();
            status_items.push(
                OrbitMenuItem::new(status_label(value))
                    .checked(status_current & status_bit(value) != 0)
                    .on_click(move |_window, cx| {
                        let _ = status.update(cx, |this, cx| {
                            this.status_filter = next;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }),
            );
        }
        items.push(
            OrbitMenuItem::new(format!("状态筛选：{}", status_filter_label(status_current)))
                .icon(icons::FILTER, p.muted)
                .children(status_items),
        );
        // 优先级筛选取值六档 + 不限：单选子菜单（Tauri 侧同口径），不再循环切换。
        let priority_text = match priority_current {
            Some(priority) => format!(
                "优先级筛选：{}",
                state::PRIORITY_LABELS
                    .get(priority as usize)
                    .copied()
                    .unwrap_or("无")
            ),
            None => "优先级筛选：不限".to_string(),
        };
        let mut priority_items = vec![
            OrbitMenuItem::new("不限")
                .checked(priority_current.is_none())
                .on_click({
                    let priority = entity.clone();
                    move |_window, cx| {
                        let _ = priority.update(cx, |this, cx| {
                            this.priority_filter = None;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }
                }),
        ];
        for value in 0..6i32 {
            let label = state::PRIORITY_LABELS
                .get(value as usize)
                .copied()
                .unwrap_or("无");
            let priority = entity.clone();
            priority_items.push(
                OrbitMenuItem::new(label)
                    .checked(priority_current == Some(value))
                    .on_click(move |_window, cx| {
                        let _ = priority.update(cx, |this, cx| {
                            this.priority_filter = Some(value);
                            this.sync_views(cx);
                            cx.notify();
                        });
                    }),
            );
        }
        items.push(
            OrbitMenuItem::new(priority_text)
                .icon(icons::FILTER, p.muted)
                .children(priority_items),
        );
        if let Some(label_name) = label_filter_name {
            let label = entity.clone();
            items.push(
                OrbitMenuItem::new(format!("清除标签筛选：{label_name}")).on_click(
                    move |_window, cx| {
                        let _ = label.update(cx, |this, cx| {
                            this.label_filter = None;
                            this.sync_views(cx);
                            cx.notify();
                        });
                    },
                ),
            );
        }
        items.push(OrbitMenuItem::separator());
        let hidden = entity;
        // Tauri `hideDoneDisabled`：完成历史/计划内按定义就带已完成语义，开关禁用。
        let hide_done_disabled = matches!(
            self.selection.quick_view(),
            Some(QuickView::Done) | Some(QuickView::Planned)
        );
        items.push(
            OrbitMenuItem::new("隐藏已完成")
                .icon(icons::CIRCLE_CHECK, p.muted)
                .checked(hide_done)
                .disabled(hide_done_disabled)
                .on_click(move |_window, cx| {
                    let _ = hidden.update(cx, |this, cx| this.toggle_hide_done(cx));
                }),
        );
        items
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let counts = self.quick_counts();
        let mut children: Vec<AnyElement> = Vec::new();
        // C5：本帧选中行的注册键（共享指示条据此定位）。
        let mut active_nav: Option<String> = None;

        let mut view_header = shell::nav_section(&p, "视图");
        view_header = view_header.child(
            widgets::icon_button(
                &p,
                "sidebar-collapse",
                "icons/panel-left-close.svg",
                22.,
                false,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_sidebar(cx))),
        );
        children.push(view_header.into_any_element());

        for (index, view) in QuickView::ALL.iter().enumerate() {
            let selected = self.selection == Selection::QuickView(*view);
            if selected {
                active_nav = Some(view.label().to_string());
            }
            children.push(
                shell::nav_row(
                    &p,
                    ("quick-view", index),
                    view.icon(),
                    view.label(),
                    // Tauri 侧栏同口径：0 不渲染徽标（不再显示「0」）。
                    (counts[index] > 0).then_some(counts[index]),
                    selected,
                    None,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.selection = Selection::QuickView(*view);
                    this.active_filter = None;
                    this.page = Page::Todo;
                    this.selected_task = None;
                    this.sync_views(cx);
                    cx.notify();
                }))
                .into_any_element(),
            );
        }

        // 项目回顾入口：待回顾项目数即徽标（Tauri 侧栏「回顾」同口径）。
        let review_due = self.review_due_count();
        children.push(
            shell::nav_row(
                &p,
                "nav-review",
                "icons/folder-sync.svg",
                "回顾",
                (review_due > 0).then_some(review_due),
                false,
                None,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_review(window, cx)))
            .into_any_element(),
        );

        // 保存筛选器：条件损坏的条目保留可见（不能静默消失），点击给出提示。
        let saved_filters = self.parsed_saved_filters();
        if !saved_filters.is_empty() {
            let mut filter_header = shell::nav_section(&p, "筛选器");
            filter_header = filter_header.child(
                widgets::icon_button(&p, "new-saved-filter", icons::PLUS, 22., false).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_saved_filter(window, cx);
                    }),
                ),
            );
            children.push(filter_header.into_any_element());
            for (id, name, conditions) in saved_filters.iter().cloned() {
                // F18：侧栏行内删除确认（不跳外部弹窗）。
                if self.filter_delete_confirm == Some(id) {
                    let confirm_id = id;
                    children.push(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_XS))
                            .px(px(SPACE_SM))
                            .py(px(4.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.danger)
                                    .child(SharedString::from(format!("删除「{name}」？"))),
                            )
                            .child(
                                widgets::button_small(
                                    &p,
                                    "filter-delete-cancel",
                                    "取消",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.filter_delete_confirm = None;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button_small(
                                    &p,
                                    "filter-delete-confirm",
                                    "删除",
                                    ButtonKind::Danger,
                                )
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _window, cx| {
                                        this.delete_saved_filter(confirm_id, cx)
                                    },
                                )),
                            )
                            .into_any_element(),
                    );
                    continue;
                }
                let active = self
                    .active_filter
                    .as_ref()
                    .is_some_and(|(active_id, _, _)| *active_id == id);
                let broken = conditions.is_none();
                let label = if broken {
                    format!("{name}（条件损坏）")
                } else {
                    name.clone()
                };
                if active {
                    active_nav = Some(label.clone());
                }
                let click_conditions = conditions.clone();
                let click_name = name.clone();
                let menu_conditions = conditions.clone();
                let menu_name = name.clone();
                children.push(
                    shell::nav_row(
                        &p,
                        ("saved-filter", id as usize),
                        icons::FILTER,
                        label,
                        None,
                        active,
                        None,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        let Some(conditions) = click_conditions.clone() else {
                            this.notice = Some(
                                format!("筛选器「{click_name}」的条件无法解析，请重新保存").into(),
                            );
                            cx.notify();
                            return;
                        };
                        this.apply_saved_filter(id, click_name.clone(), conditions, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_filter_menu(
                                id,
                                menu_name.clone(),
                                menu_conditions.clone(),
                                event.position,
                                window,
                                cx,
                            );
                            cx.stop_propagation();
                        }),
                    )
                    .into_any_element(),
                );
            }
        }

        let mut project_header = shell::nav_section(&p, "项目");
        project_header = project_header.child(
            widgets::icon_button(&p, "new-project", icons::PLUS, 22., self.show_new_project)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.show_new_project = !this.show_new_project;
                    if this.show_new_project {
                        let handle = this.new_project.read(cx).focus_handle(cx);
                        window.focus(&handle, cx);
                    }
                    cx.notify();
                })),
        );
        children.push(project_header.into_any_element());

        // 项目树：parent_uuid 嵌套（防环/孤儿回落由 project_tree 纯函数兜底），
        // 折叠集合按项目本地 id 存；展平结果按 (快照, 折叠集) 缓存。
        for (project, depth, has_children, expanded) in self.sidebar_project_rows().iter() {
            if self.selection == Selection::Project(project.id) {
                active_nav = Some(format!("project-{}", project.id));
            }
            children.push(self.project_tree_row(&p, project, *depth, *has_children, *expanded, cx));
        }

        if self.show_new_project {
            children.push(
                div()
                    .id("new-project-input")
                    .mx(px(theme::NAV_INSET))
                    .my(px(4.))
                    .h(px(32.))
                    .px(px(6.))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.accent)
                    .bg(p.control)
                    .flex()
                    .items_center()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key.as_str() == "escape" {
                            this.create_project(window, cx);
                        }
                    }))
                    .child(
                        crate::ui::field::input(&self.new_project)
                            .appearance(false)
                            .bordered(false),
                    )
                    .into_any_element(),
            );
        }

        let ungrouped = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.ungrouped_undone)
            .unwrap_or(0);
        children.push(
            shell::nav_row(
                &p,
                "nav-ungrouped",
                "icons/inbox.svg",
                "未分组",
                Some(ungrouped),
                self.selection == Selection::Ungrouped,
                None,
            )
            .group("nav-ungrouped-group")
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.selection = Selection::Ungrouped;
                this.active_filter = None;
                this.page = Page::Todo;
                this.selected_task = None;
                this.sync_views(cx);
                cx.notify();
            }))
            // Tauri 未分组行尾「分诊」入口：hover 才显形，不占常态行宽。
            .child(
                div()
                    .id("nav-ungrouped-triage")
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded(px(theme::RADIUS))
                    .opacity(0.)
                    .group_hover("nav-ungrouped-group", |style| style.opacity(1.))
                    .role(Role::Button)
                    .aria_label("分诊未分组")
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover_strong))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        this.open_triage(cx);
                    }))
                    .child(widgets::icon("icons/inbox.svg", 14., p.muted)),
            )
            .into_any_element(),
        );

        // 已归档项目（Tauri `project-sidebar.tsx` 同款）：仅非空时渲染；
        // 默认收起，展开后行可选中读任务，行尾/右键可恢复。
        let archived: &[TodoProject] = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.archived_projects.as_slice())
            .unwrap_or_default();
        if !archived.is_empty() {
            let open = self.archived_open;
            children.push(
                div()
                    .id("archived-toggle")
                    .mx(px(theme::NAV_INSET))
                    .mt(px(4.))
                    .h(px(28.))
                    .px(px(6.))
                    .rounded(px(RADIUS_MENU))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.archived_open = !this.archived_open;
                        cx.notify();
                    }))
                    .child(widgets::icon(icons::ARCHIVE, 14., p.muted))
                    .child("已归档")
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(archived.len().to_string()),
                    )
                    .child(widgets::icon(
                        if open {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        },
                        12.,
                        p.faint,
                    ))
                    .into_any_element(),
            );
            if open {
                for project in archived {
                    children.push(self.archived_project_row(&p, project, cx));
                }
            }
        }

        let footer = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(6.))
            .border_t_1()
            .border_color(p.stroke)
            // 统计/回收站从顶部页签移到左下角，与设置/关于同组。
            .child(
                shell::nav_row(
                    &p,
                    "nav-stats",
                    "icons/chart-column.svg",
                    "统计",
                    None,
                    self.page == Page::Stats,
                    None,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Stats, cx);
                })),
            )
            .child(
                shell::nav_row(
                    &p,
                    "nav-trash",
                    icons::TRASH,
                    "回收站",
                    None,
                    self.page == Page::Trash,
                    None,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Trash, cx);
                })),
            )
            .child(
                shell::nav_row(
                    &p,
                    "nav-settings",
                    icons::SETTINGS,
                    "设置",
                    None,
                    self.page == Page::Settings,
                    None,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::Settings, cx);
                })),
            )
            .child(
                shell::nav_row(
                    &p,
                    "nav-about",
                    icons::INFO,
                    "关于",
                    None,
                    self.page == Page::About,
                    None,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.switch_page(Page::About, cx);
                })),
            );

        // 页级入口（统计/回收站/设置/关于）在 footer，指示条键随页面切换。
        if active_nav.is_none() {
            active_nav = match self.page {
                Page::Stats => Some("统计".to_owned()),
                Page::Trash => Some("回收站".to_owned()),
                Page::Settings => Some("设置".to_owned()),
                Page::About => Some("关于".to_owned()),
                Page::Todo => None,
            };
        }
        let nav_indicator = active_nav.and_then(|label| shell::nav_indicator(&p, &label));
        div()
            .relative()
            .w(px(self.sidebar_width))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.background)
            .border_r_1()
            .border_color(p.stroke)
            .on_prepaint(|bounds, _window, _cx| shell::record_nav_container_top(bounds))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("sidebar-scroll")
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .pt(px(8.))
                    .pb(px(8.))
                    .children(children),
            )
            .child(footer)
            .when_some(nav_indicator, |sidebar, indicator| sidebar.child(indicator))
            .into_any_element()
    }

    /// 侧栏项目行（项目树）：深度缩进 + 折叠箭头 + 项目色文件夹 + 未完成计数。
    fn project_tree_row(
        &self,
        p: &Palette,
        project: &TodoProject,
        depth: usize,
        has_children: bool,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = project.id;
        let selected = self.selection == Selection::Project(id);
        let color = project_color(&project.hex_color);
        // 父项目计数含全部后代（与列表聚合同口径）；N4 快照期已预算，行内 O(1)。
        let count = self.project_undone_total(id);
        // 待回顾角标：到期集合按 (snapshot_rev, 今天) 缓存，行内 O(1) 查。
        let review_due = self.review_due_projects().contains(&id);
        let fg = if selected { p.ink } else { p.muted };

        let mut row = div()
            .id(("project", id as usize))
            .relative()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(30.))
            .mx(px(theme::NAV_INSET))
            .pl(px(6. + depth as f32 * 16.))
            .pr(px(8.))
            .rounded(px(6.))
            .bg(if selected {
                p.accent_soft()
            } else {
                p.hover.opacity(0.)
            })
            .text_color(fg)
            .text_size(crate::theme::font(FONT_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(p.hover).text_color(p.ink))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.selection = Selection::Project(id);
                this.active_filter = None;
                this.page = Page::Todo;
                this.selected_task = None;
                this.sync_views(cx);
                cx.notify();
            }));

        if has_children {
            row = row.child(
                div()
                    .id(("project-toggle", id as usize))
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(RADIUS))
                    .hover(move |style| style.bg(p.hover_strong))
                    .child(widgets::glyph(
                        if expanded {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        },
                        12.,
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if this.collapsed_projects.contains(&id) {
                            this.collapsed_projects.remove(&id);
                        } else {
                            this.collapsed_projects.insert(id);
                        }
                        this.persist_collapsible_state();
                        // 折叠箭头只切展开态，不触发整行的「选中项目」。
                        cx.stop_propagation();
                        cx.notify();
                    })),
            );
        } else {
            row = row.child(div().w(px(16.)));
        }

        row = row.child(widgets::icon(icons::FOLDER, 15., color)).child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(project.title.clone()),
        );
        if review_due {
            row = row.child(
                div()
                    .id(("review-dot", id as usize))
                    .size(px(6.))
                    .rounded(px(RADIUS_PILL))
                    .bg(p.accent)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_review(window, cx);
                    })),
            );
        }
        if count > 0 {
            row = row.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if selected { p.accent } else { p.faint })
                    .child(count.to_string()),
            );
        }

        // C5：选中条由侧栏外层共享指示条绘制；项目行登记自己的实测位置。
        let bounds_key = format!("project-{id}");
        row =
            row.on_prepaint(move |bounds, _window, _cx| shell::record_nav_row(&bounds_key, bounds));

        let entity = cx.entity().downgrade();
        let project_title = project.title.clone();
        let project_for_edit = project.clone();
        // R1：项目拖拽。横移量按「当前指针 x - 按下时 x」计算，落点行即目标；
        // 嵌套/提升/重排三态由 `plan_project_drop` 纯函数判定（预览与落库同源）。
        let drag_entity = cx.entity().downgrade();
        let drag_title = project.title.clone();
        row = row
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, _cx| {
                    this.project_drag_origin_x = Some(event.position.x.into());
                    this.project_drag_hover = None;
                    this.project_drag_delta_x = 0.;
                }),
            )
            .on_drag(
                ProjectDrag {
                    project_id: id,
                    title: drag_title,
                },
                move |drag, _, _, cx| {
                    let title = drag.title.clone();
                    cx.new(move |_| CalendarDragPreview { title })
                },
            )
            .on_drag_move::<ProjectDrag>({
                let hover_entity = drag_entity.clone();
                move |event: &DragMoveEvent<ProjectDrag>, _window, cx| {
                    let active = event.drag(cx).project_id;
                    let bounds = event.bounds;
                    let above = event.event.position.y < bounds.origin.y + bounds.size.height / 2.;
                    let _ = hover_entity.update(cx, |this, _cx| {
                        let x: f32 = event.event.position.x.into();
                        let origin = this.project_drag_origin_x.unwrap_or(x);
                        let delta = x - origin;
                        this.project_drag_delta_x = delta;
                        let kind = this
                            .snapshot
                            .as_ref()
                            .and_then(|snapshot| {
                                crate::project_tree::plan_project_drop(
                                    &snapshot.projects,
                                    active,
                                    id,
                                    delta,
                                )
                            })
                            .map(|plan| plan.kind)
                            .unwrap_or(crate::project_tree::ProjectDropKind::Reorder);
                        let hover = ProjectDragHover {
                            over_id: id,
                            kind,
                            above,
                        };
                        if this.project_drag_hover != Some(hover) {
                            this.project_drag_hover = Some(hover);
                            _cx.notify();
                        }
                    });
                }
            })
            .on_drop({
                let drop_entity = drag_entity.clone();
                move |drag: &ProjectDrag, _window, cx| {
                    let active = drag.project_id;
                    let _ = drop_entity.update(cx, |this, cx| {
                        let delta = this.project_drag_delta_x;
                        this.project_drag_hover = None;
                        this.project_drag_origin_x = None;
                        this.project_drag_delta_x = 0.;
                        this.drop_project(active, id, delta, cx);
                    });
                }
            });
        if let Some(hover) = self.project_drag_hover.filter(|hover| hover.over_id == id) {
            row = match hover.kind {
                crate::project_tree::ProjectDropKind::Nest => {
                    row.bg(p.accent_soft()).border_1().border_color(p.accent)
                }
                crate::project_tree::ProjectDropKind::Outdent => row.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(3.))
                        .bottom(px(3.))
                        .w(px(3.))
                        .rounded(px(RADIUS_PILL))
                        .bg(p.accent),
                ),
                crate::project_tree::ProjectDropKind::Reorder => row.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .h(px(2.))
                        .rounded(px(RADIUS_PILL))
                        .bg(p.accent)
                        .when(hover.above, |style| style.top(px(0.)))
                        .when(!hover.above, |style| style.bottom(px(0.))),
                ),
            };
        }
        row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let mut menu = MenuItems::default();
                let edit = entity.clone();
                let edit_target = project_for_edit.clone();
                menu = menu.item(OrbitMenuItem::new("编辑项目…").on_click(move |window, cx| {
                    let _ = edit.update(cx, |this, cx| {
                        this.open_project_edit(&edit_target, window, cx)
                    });
                }));
                // 归档可逆但会移出当前列表：菜单内联二级确认（保持菜单展开，
                // 不先收菜单再弹外部小窗），确认后若正在看该项目则跳走。
                let open_project = entity.clone();
                menu = menu.item(OrbitMenuItem::new("归档项目").children(vec![
                    OrbitMenuItem::new("确认归档").on_click(move |_window, cx| {
                        let _ =
                            open_project.update(cx, |this, cx| this.archive_project(id, true, cx));
                    }),
                ]));
                menu = menu.separator();
                let delete = entity.clone();
                let label = format!("删除「{project_title}」");
                menu = menu.item(
                    OrbitMenuItem::new(label)
                        .danger()
                        .on_click(move |window, cx| {
                            let _ = delete
                                .update(cx, |this, cx| this.request_delete_project(id, window, cx));
                        }),
                );
                this.open_menu_at(
                    MenuAnchor::Point(event.position),
                    menu.into_vec(),
                    window,
                    cx,
                );
                cx.stop_propagation();
            }),
        );
        // R4 FLIP：项目拖拽落位后，行从旧 Y 滑到新 Y（与任务行同原语）。
        let now = std::time::Instant::now();
        let offset = self.project_flip.offset(&id.to_string(), now);
        if offset.abs() > 0.01 {
            let key = self
                .project_flip_generation
                .wrapping_mul(1_000_003)
                .wrapping_add(id as u64);
            return row
                .with_animation(
                    ("project-flip-settle", key),
                    Animation::new(motion::duration(std::time::Duration::from_millis(220)))
                        .with_easing(motion::ease_out()),
                    move |row, progress| row.top(px(offset * (1.0 - progress))),
                )
                .into_any_element();
        }
        row.into_any_element()
    }

    /// 已归档项目行：与项目行同版式（缩进一档），行尾常驻「恢复」图标。
    ///
    /// 归档区的行不参与项目树拖拽与折叠；点击只切选中态读任务。
    fn archived_project_row(
        &self,
        p: &Palette,
        project: &TodoProject,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = project.id;
        let selected = self.selection == Selection::Project(id);
        let color = project_color(&project.hex_color);
        let title = project.title.clone();
        let entity = cx.entity().downgrade();
        div()
            .id(("archived-project", id as usize))
            .mx(px(theme::NAV_INSET))
            .h(px(30.))
            .pl(px(22.))
            .pr(px(4.))
            .rounded(px(RADIUS_MENU))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .when(selected, |style| style.bg(p.accent_soft()))
            .hover(|style| style.bg(p.hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.selection = Selection::Project(id);
                this.active_filter = None;
                this.page = Page::Todo;
                this.selected_task = None;
                this.sync_views(cx);
                cx.notify();
            }))
            .child(widgets::icon(icons::FOLDER, 15., color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if selected { p.accent } else { p.muted })
                    .child(title.clone()),
            )
            .child(
                widgets::icon_button(
                    p,
                    ("archived-restore", id as usize),
                    icons::ARCHIVE_RESTORE,
                    22.,
                    false,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    cx.stop_propagation();
                    this.archive_project(id, false, cx);
                })),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    let restore = entity.clone();
                    let mut menu = MenuItems::default();
                    menu =
                        menu.item(OrbitMenuItem::new("恢复项目").on_click(move |_window, cx| {
                            let _ =
                                restore.update(cx, |this, cx| this.archive_project(id, false, cx));
                        }));
                    this.open_menu_at(
                        MenuAnchor::Point(event.position),
                        menu.into_vec(),
                        window,
                        cx,
                    );
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    fn sidebar_rail(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut children: Vec<AnyElement> = Vec::new();
        for (index, view) in QuickView::ALL.iter().enumerate() {
            let selected = self.selection == Selection::QuickView(*view);
            let mut button =
                widgets::icon_button(&p, ("rail-view", index), view.icon(), 32., selected);
            button = button.child(div());
            children.push(
                div()
                    .my(px(2.))
                    .child(button.on_click(cx.listener(
                        move |this, _: &ClickEvent, _window, cx| {
                            this.selection = Selection::QuickView(*view);
                            this.page = Page::Todo;
                            this.sync_views(cx);
                            cx.notify();
                        },
                    )))
                    .into_any_element(),
            );
        }
        // A18：折叠条补未分组 / 保存筛选器 / 项目直达（Tauri rail 同口径）。
        if let Some(snapshot) = self.snapshot.as_ref() {
            if snapshot.ungrouped_undone > 0 {
                let button = widgets::icon_button(
                    &p,
                    "rail-ungrouped",
                    icons::INBOX,
                    32.,
                    self.selection == Selection::Ungrouped,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.selection = Selection::Ungrouped;
                    this.active_filter = None;
                    this.page = Page::Todo;
                    this.sync_views(cx);
                    cx.notify();
                }));
                children.push(
                    div()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            "rail-tip-ungrouped",
                            format!("未分组 · {}", snapshot.ungrouped_undone),
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
            // 保存当前筛选：与侧栏展开态同名同动作（Tauri rail 同口径）。
            let save_filter = widgets::icon_button(&p, "rail-save-filter", icons::PLUS, 32., false)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_saved_filter(window, cx);
                }));
            children.push(
                div()
                    .my(px(2.))
                    .child(crate::ui::tooltip::trigger(
                        "rail-tip-save-filter",
                        "保存当前筛选",
                        save_filter,
                        cx,
                    ))
                    .into_any_element(),
            );
            for (id, name, conditions) in self.parsed_saved_filters().iter().cloned() {
                let active = self
                    .active_filter
                    .as_ref()
                    .is_some_and(|(active_id, _, _)| *active_id == id);
                let tip_name = name.clone();
                let button = widgets::icon_button(
                    &p,
                    ("rail-filter", id as usize),
                    icons::FILTER,
                    32.,
                    active,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    let Some(conditions) = conditions.clone() else {
                        this.notice =
                            Some(format!("筛选器「{name}」的条件无法解析，请重新保存").into());
                        cx.notify();
                        return;
                    };
                    this.apply_saved_filter(id, name.clone(), conditions, cx);
                }));
                children.push(
                    div()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            ("rail-tip-filter", id as usize),
                            tip_name,
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
            for project in &snapshot.projects {
                let id = project.id;
                let title = project.title.clone();
                let color = project_color(&project.hex_color);
                let count = snapshot.project_undone.get(&id).copied().unwrap_or(0);
                let selected = self.selection == Selection::Project(id);
                let button = widgets::icon_button(
                    &p,
                    ("rail-project", id as usize),
                    icons::FOLDER,
                    32.,
                    selected,
                )
                .text_color(color)
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.selection = Selection::Project(id);
                    this.active_filter = None;
                    this.page = Page::Todo;
                    this.selected_task = None;
                    this.sync_views(cx);
                    cx.notify();
                }));
                children.push(
                    div()
                        .my(px(2.))
                        .child(crate::ui::tooltip::trigger(
                            ("rail-tip-project", id as usize),
                            format!("{title} · {count}"),
                            button,
                            cx,
                        ))
                        .into_any_element(),
                );
            }
        }

        // 折叠条常驻入口：项目（展开侧栏）/ 回收站 / 统计 / 回顾（Tauri 折叠条同组）。
        for (id, icon, tip, action) in [
            (
                "rail-projects",
                "icons/folder.svg",
                "项目",
                RailAction::Expand,
            ),
            ("rail-trash", icons::TRASH, "回收站", RailAction::Trash),
            (
                "rail-stats",
                "icons/chart-column.svg",
                "统计",
                RailAction::Stats,
            ),
            (
                "rail-review",
                "icons/folder-sync.svg",
                "回顾",
                RailAction::Review,
            ),
        ] {
            children.push(
                div()
                    .my(px(2.))
                    .child(crate::ui::tooltip::trigger(
                        id,
                        tip,
                        widgets::icon_button(&p, id, icon, 32., false).on_click(cx.listener(
                            move |this, _: &ClickEvent, window, cx| match action {
                                RailAction::Expand => this.toggle_sidebar(cx),
                                RailAction::Trash => {
                                    this.page = Page::Trash;
                                    cx.notify();
                                }
                                RailAction::Stats => {
                                    this.page = Page::Stats;
                                    cx.notify();
                                }
                                RailAction::Review => this.open_review(window, cx),
                            },
                        )),
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        div()
            .w(px(theme::NAV_RAIL))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(8.))
            .gap(px(2.))
            .bg(p.background)
            .border_r_1()
            .border_color(p.stroke)
            .child(
                widgets::icon_button(&p, "rail-expand", "icons/panel-left-open.svg", 32., false)
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_sidebar(cx)),
                    ),
            )
            .child(
                div()
                    .id("rail-scroll")
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(children),
            )
            .into_any_element()
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let p = Palette::current(cx);
        let (total, undone, done, today) = self
            .snapshot
            .as_ref()
            .map(|snapshot| (snapshot.all, snapshot.undone, snapshot.done, snapshot.today))
            .unwrap_or((0, 0, 0, 0));

        let mut left = div().flex().items_center().gap(px(SPACE_XXL));
        // Argus 版本徽标：20 高胶囊、1px stroke、点击进「关于 · 更新日志」。
        left = left.child(
            div()
                .id("version-badge")
                .flex()
                .items_center()
                .justify_center()
                .h(px(20.))
                .my(px(-2.))
                .px(px(8.))
                .border_1()
                .border_color(p.stroke)
                .rounded(px(RADIUS_PILL))
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(|style| style.bg(p.hover).text_color(p.ink))
                .active(|style| style.bg(p.press))
                .aria_label("版本与更新日志")
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.about_tab = AboutTab::Changelog;
                    this.switch_page(Page::About, cx);
                }))
                .child(format!("v{VERSION}")),
        );
        left = left
            .child(shell::status_figure(&p, "任务", total.to_string()))
            .child(shell::status_figure(&p, "未完成", undone.to_string()))
            .child(shell::status_figure(&p, "已完成", done.to_string()))
            .child(shell::status_figure(&p, "今日", today.to_string()));
        if self.trash_loaded {
            left = left.child(shell::status_figure(
                &p,
                "回收站",
                self.trash.len().to_string(),
            ));
        }

        let right = div()
            .flex()
            .items_center()
            .gap(px(SPACE_XXL))
            .child(shell::status_item(&p, "本地优先 · 无遥测"))
            .child(shell::status_item(
                &p,
                if self.dark { "深色" } else { "浅色" },
            ))
            .child(shell::status_badge(
                &p,
                if self.encrypted {
                    "SQLCipher 加密"
                } else {
                    "SQLite 明文"
                },
                self.encrypted,
            ));

        div()
            .h(px(theme::STATUS_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(16.))
            .pt(px(6.))
            .pb(px(8.))
            .bg(p.background)
            .child(left)
            .child(right)
    }

    /// 右下 Toast 栈（Argus 规格）：撤销条占角时整栈上移，最新一条贴近底边。
    fn toast_layer(
        &self,
        _p: &Palette,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = crate::ui::toast::stack_width(window.viewport_size().width);
        // 撤销条高约 50（py8/pb10 + 32 按钮），栈让到它上方。
        let bottom = if self.undo_delete.is_some() { 98. } else { 40. };
        // Toast 栈是独立 Entity：倒计时/退场只重绘它自己，不唤醒整棵树（P14）。
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(bottom))
            .w(width)
            .child(self.toast_host.clone())
            .into_any_element()
    }

    // ───────────────────────────── 渲染：页面分发 ─────────────────────────────

    fn todo_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // P2 审计：表格行模型缓存了逾期/我的一天标记，跨过下一条截止或跨日
        // 时需要补一次数据同步；数据没变时 sync_views 只重设选中（Rc 判重）。
        if self.prefs.view_mode == ViewMode::Table {
            let today_zero = date_utils::start_of_day(self.now_ms());
            // 先把逾期边界检查跑一遍（行缓存命中时 O(1)）。
            let _ = self.visible_rows();
            let synced = (self.overdue_gen.get(), today_zero);
            if self.table_synced.get() != synced {
                self.sync_views(cx);
                self.table_synced.set(synced);
            }
        }
        let p = Palette::current(cx);
        let body = div()
            .flex()
            .gap(px(10.))
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.todo_card(&p, cx));
        let mut body = body;
        // 详情宽度过渡始终采样（关闭时目标 0），打开才能从 0 长到 348；
        // 拖动期零缓动，跟手。日历档同样渲染详情（Tauri 右栏/议程行直接开壳层抽屉）。
        let details_target = if self.details_open {
            // 视口变窄时详情栏按 Argus 的 45% 上限收缩，拖拽值本身不丢。
            self.details_width
                .min(f32::from(window.viewport_size().width) * theme::DETAILS_WINDOW_SHARE)
        } else {
            0.
        };
        let details_width = gpui_kit::base::motion::transition(
            "details-panel-width",
            details_target,
            if self.details_drag.is_some() {
                motion::transition_ms(0, |t| t)
            } else {
                motion::transition()
            },
            window,
            cx,
        );
        if details_target > 0. || details_width > 0.5 {
            // R2：开合进度驱动 24px 滑入/淡入；关闭期间保留绘制直到宽度归零。
            let progress = if self.details_width > 0. {
                (details_width / self.details_width).clamp(0., 1.)
            } else {
                0.
            };
            body = body.child(self.details_pane(&p, px(details_width), progress, window, cx));
        }

        let mut page = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(10.))
            .flex_1()
            .min_h_0()
            .w_full()
            .px(px(12.))
            .pt(px(12.))
            .pb(px(12.));
        // 50k 装载上限命中：明确告知只显示前 50000 条（不静默截断）。
        if self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.tasks_truncated)
        {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.accent.opacity(0.35))
                    .bg(p.accent.opacity(0.06))
                    .child(widgets::glyph(icons::INFO, 14.).text_color(p.accent))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child("任务超过 50000 条：当前视图只加载前 50000 条，请归档或清理已完成任务"),
                    ),
            );
        }
        if let Some(error) = self.reload_error.clone() {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.danger.opacity(0.35))
                    .bg(p.danger.opacity(0.06))
                    .child(widgets::glyph(icons::INFO, 14.).text_color(p.danger))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.danger)
                            .child(error),
                    )
                    .child(
                        widgets::button_small(
                            &p,
                            "reload-retry",
                            "重试",
                            widgets::ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.reload_error = None;
                                this.reload(cx);
                                cx.notify();
                            },
                        )),
                    ),
            );
        }
        page = page.child(body);
        if let Some(bar) = self.batch_bar(&p, cx) {
            page = page.child(bar);
        }
        // A16/P3：时间轴首屏定位必须在布局完成后补一次——构造函数里的
        // set_offset 会被 ScrollHandle 按 max_offset=0 钳成 0。
        // 调度点放在卡片构建之后：本帧时间轴确实上屏（gen 变化）才排下一帧，
        // 装载期（卡片未构建）不空耗重试。
        if self.timeline_pending_scroll.get()
            && self.prefs.view_mode == ViewMode::Calendar
            && self.calendar_sub_mode == CalendarSubMode::Timeline
            && self.timeline_rendered_gen.get() != self.timeline_scroll_scheduled_gen.get()
        {
            self.timeline_scroll_scheduled_gen
                .set(self.timeline_rendered_gen.get());
            let this = cx.entity().downgrade();
            window.on_next_frame(move |_window, cx| {
                this.update(cx, |this, cx| {
                    if this.timeline_pending_scroll.get() {
                        this.apply_timeline_scroll(cx);
                    }
                })
                .ok();
            });
        }
        page.into_any_element()
    }

    fn todo_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        match self.prefs.view_mode {
            ViewMode::List => self.list_card(p, cx),
            ViewMode::Table => {
                if let Some(view) = self.table_view.clone() {
                    widgets::card(p)
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(self.card_header(p, cx, Vec::new()))
                        .child(view)
                        .into_any_element()
                } else {
                    self.table_card(p, cx)
                }
            }
            ViewMode::Kanban => self.kanban_card(p, cx),
            ViewMode::Calendar => self.calendar_card(p, cx),
            ViewMode::Matrix => self.matrix_card(p, cx),
        }
    }

    // ───────────────────────────── 渲染：任务表 ─────────────────────────────

    /// 今日容量预算：回车/失焦解析（空 = 清除）并落盘 settings.json。
    fn commit_capacity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.capacity_input.read(cx).value().trim().to_string();
        let parsed = if raw.is_empty() {
            None
        } else {
            raw.parse::<i64>().ok().filter(|value| *value > 0)
        };
        if !raw.is_empty() && parsed.is_none() {
            // 非法输入回到「未设」显示，避免留下无法解析的文本。
            self.capacity_input
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        if self.capacity_minutes != parsed {
            self.capacity_minutes = parsed;
            let mut settings = settings::load();
            settings.capacity_minutes = parsed;
            settings::save_debounced(&settings);
        }
        cx.notify();
    }

    /// 今日条（Tauri `today-strip.tsx`）：今日已达成 / 今日已排（含容量预算编辑）；
    /// 三项都空时隐藏。
    fn today_strip(&self, p: &Palette) -> AnyElement {
        if self.snapshot.is_none() {
            return div().into_any_element();
        }
        let stats = self.stats();
        let done = stats.today_done;
        let planned = stats.today_planned_minutes.max(0);
        let budget = self.capacity_minutes;
        if done == 0 && planned == 0 && budget.is_none() {
            return div().into_any_element();
        }
        let (level, _) = logic::capacity_status(planned, budget);
        let capacity_color = match level {
            logic::CapacityLevel::Over => p.danger,
            logic::CapacityLevel::Tight => p.warn,
            _ => p.muted,
        };
        div()
            .h(px(30.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .text_size(crate::theme::font(FONT_TINY))
            .text_color(p.muted)
            .child(widgets::icon(icons::CIRCLE_CHECK, 14., p.ok))
            .child(format!("今日已达成 {done} 项"))
            .child(div().h(px(12.)).w(px(1.)).bg(p.stroke))
            .child(widgets::icon(icons::CLOCK, 14., capacity_color))
            .child(
                div()
                    .text_color(capacity_color)
                    .child(logic::capacity_hint(planned, budget)),
            )
            .child(div().flex_1())
            .child("每日容量")
            .child(
                div()
                    .w(px(64.))
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(p.stroke)
                    .px(px(6.))
                    .child(
                        crate::ui::field::input(&self.capacity_input)
                            .appearance(false)
                            .bordered(false)
                            .text_size(crate::theme::font(FONT_XS))
                            .h(px(22.)),
                    ),
            )
            .child("min")
            .into_any_element()
    }

    fn card_header(&self, p: &Palette, cx: &mut Context<Self>, extra: Vec<AnyElement>) -> Div {
        let p = *p;
        // 计数取派生行缓存（已含选中态/关键词/保存筛选器/工具栏筛选），
        // 不能再按 snapshot 全量过滤，否则筛选后标题计数与实际行数不一致。
        let (count, done) = self.visible_row_counts();

        let mut header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .flex_shrink_0()
            .relative()
            .child(
                div()
                    .size(px(8.))
                    .rounded(px(RADIUS_PILL))
                    .bg(self.selection_color()),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(self.selection_label()),
            )
            .child(widgets::count_pill(&p, count.to_string()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    // 已完成视图的 count 本身就是完成数，再写「已完成 N」会重复。
                    .child(if self.selection.quick_view() == Some(QuickView::Done) {
                        format!("共 {count} 条")
                    } else {
                        format!("已完成 {done}")
                    }),
            );

        if !self.keyword.is_empty() {
            header = header.child(widgets::pill(
                format!("搜索：{}", self.keyword),
                p.accent.opacity(0.12),
                p.accent,
            ));
        }

        let mut filter_parts: Vec<String> = Vec::new();
        if self.status_filter != 0 {
            filter_parts.push(format!("状态 {}", status_filter_label(self.status_filter)));
        }
        if let Some(priority) = self.priority_filter {
            let name = state::PRIORITY_LABELS
                .get(priority as usize)
                .copied()
                .unwrap_or("无");
            filter_parts.push(format!("优先级 {name}"));
        }
        if let Some(label_id) = self.label_filter {
            let name = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .labels
                        .iter()
                        .find(|label| label.id == label_id)
                        .map(|label| label.title.clone())
                })
                .unwrap_or_else(|| "标签".to_string());
            filter_parts.push(format!("标签 {name}"));
        }
        if !filter_parts.is_empty() {
            header = header.child(
                div()
                    .id("clear-task-filters")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.status_filter = 0;
                        this.priority_filter = None;
                        this.label_filter = None;
                        this.sync_views(cx);
                        cx.notify();
                    }))
                    .child(widgets::pill(
                        format!("筛选：{} ×", filter_parts.join(" · ")),
                        p.accent.opacity(0.12),
                        p.accent,
                    )),
            );
        }

        header = header.child(div().flex_1());

        // 快速添加：Argus 搜索框同款 32 高 / 圆角 4 / 1px 描边。
        header = header.child(self.quick_add_input(&p, cx));
        // 完成进度线（Tauri 工具栏底缘同款）：既有未完成又有已完成时出现，
        // 2px 主题色贴卡头底缘、宽度 = 完成占比；全完成/全未完成不画。
        if done > 0 && done < count {
            header = header.child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .h(px(2.))
                    .w(relative(done as f32 / count as f32))
                    .bg(p.accent),
            );
        }
        let header = header.children(extra);
        let chips = self.quick_add_chips(&p, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(header)
            .when_some(chips, |column, chips| column.child(chips))
            // A6：今日上下文条在列表/表格/看板/矩阵四视图共用（Tauri 放在
            // 视图分支之前；GPUI 各视图共用 card_header，挂这里一次覆盖）。
            .child(self.today_strip(&p))
    }

    /// 快速添加输入条：卡头与日历页共用（Argus 搜索框同款 32 高/圆角 4/1px 描边）。
    fn quick_add_input(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let p = *p;
        div()
            .flex()
            .items_center()
            .w(px(400.))
            .h(px(32.))
            .rounded(px(RADIUS))
            .border_1()
            .border_color(p.stroke)
            .bg(p.control)
            .pl(px(8.))
            .pr(px(6.))
            .gap(px(6.))
            .child(widgets::icon(icons::PLUS, 14., p.faint))
            .child(
                div().flex_1().min_w_0().child(
                    crate::ui::field::input(&self.quick_add)
                        .appearance(false)
                        .bordered(false),
                ),
            )
            .child(self.quick_add_tools(&p, cx))
            .child(widgets::kbd(&p, "Enter"))
    }

    /// 日历页顶部快捷添加栏（输入条 + 解析 chips；Tauri 日历页同入口）。
    fn calendar_quick_add(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(12.))
            .pt(px(8.))
            .child(div().flex().child(self.quick_add_input(p, cx)))
            .when_some(self.quick_add_chips(p, cx), |column, chips| {
                column.child(chips)
            })
            .into_any_element()
    }

    /// 快速添加右侧四个弹层（日期 / 提醒 / 优先级 / 项目）。
    /// NLP 显式 token 优先于这里的值（提交时合并）。
    fn quick_add_tools(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let now = self.now_ms();
        let mut tools = div().flex().items_center().gap(px(2.));
        let entity = cx.entity().downgrade();

        // 日期
        {
            let options = [
                ("今天 18:00", Some(local_at(0, 18, 0))),
                ("明天 18:00", Some(local_at(1, 18, 0))),
                ("下周", Some(now + 7 * DAY_MS)),
                ("清除日期", None),
            ];
            let mut items: Vec<OrbitMenuItem> = options
                .into_iter()
                .map(|(label, value)| {
                    let entity = entity.clone();
                    OrbitMenuItem::new(label).on_click(move |_window, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.qa_due = value;
                            cx.notify();
                        });
                    })
                })
                .collect();
            let pick_entity = entity.clone();
            items.push(
                OrbitMenuItem::new("选择日期和时间…").on_click(move |_window, cx| {
                    let _ = pick_entity.update(cx, |this, cx| {
                        this.open_quick_add_due_picker(cx);
                    });
                }),
            );
            let mut btn = Button::new("qa-due")
                .ghost()
                .compact()
                .rounded(px(RADIUS))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::CALENDAR,
                    14.,
                    if self.qa_due.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_due.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-due",
                "截止日期",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 提醒
        {
            let options = [
                ("1 小时后", Some(now + 3_600_000)),
                ("今晚 18:00", Some(local_at(0, 18, 0))),
                ("明早 09:00", Some(local_at(1, 9, 0))),
                ("不提醒", None),
            ];
            let mut items: Vec<OrbitMenuItem> = options
                .into_iter()
                .map(|(label, value)| {
                    let entity = entity.clone();
                    OrbitMenuItem::new(label).on_click(move |_window, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.qa_reminder = value;
                            cx.notify();
                        });
                    })
                })
                .collect();
            let pick_entity = entity.clone();
            items.push(
                OrbitMenuItem::new("自定义提醒…").on_click(move |_window, cx| {
                    let _ = pick_entity.update(cx, |this, cx| {
                        this.open_quick_add_reminder_picker(cx);
                    });
                }),
            );
            let mut btn = Button::new("qa-reminder")
                .ghost()
                .compact()
                .rounded(px(RADIUS))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    "icons/bell.svg",
                    14.,
                    if self.qa_reminder.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_reminder.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-reminder",
                "提醒",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 优先级
        {
            let selected = self.qa_priority;
            let items: Vec<OrbitMenuItem> = crate::state::PRIORITY_LABELS
                .iter()
                .enumerate()
                .map(|(level, label)| {
                    let entity = entity.clone();
                    let level = level as i32;
                    OrbitMenuItem::new(*label)
                        .icon("icons/circle.svg", theme::priority_color(level))
                        .checked(selected == Some(level))
                        .on_click(move |_window, cx| {
                            let _ = entity.update(cx, |this, cx| {
                                this.qa_priority = (level > 0).then_some(level);
                                cx.notify();
                            });
                        })
                })
                .collect();
            let mut btn = Button::new("qa-priority")
                .ghost()
                .compact()
                .rounded(px(RADIUS))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::CHECK,
                    14.,
                    if self.qa_priority.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_priority.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-priority",
                "优先级",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        items.clone(),
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        // 项目：菜单只在点击时构建（避免每帧 2P 个菜单项/闭包与项目表克隆）。
        {
            let mut btn = Button::new("qa-project")
                .ghost()
                .compact()
                .rounded(px(RADIUS))
                .w(px(22.))
                .h(px(22.))
                .icon(widgets::icon(
                    icons::FOLDER,
                    14.,
                    if self.qa_project.is_some() {
                        p.accent
                    } else {
                        p.muted
                    },
                ));
            if self.qa_project.is_some() {
                btn = btn.bg(p.accent_soft()).text_color(p.accent);
            }
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            tools = tools.child(crate::ui::tooltip::trigger(
                "tip-qa-project",
                "项目",
                btn.on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let entity = cx.entity().downgrade();
                    let selected = this.qa_project;
                    let mut items = Vec::new();
                    items.push({
                        let entity = entity.clone();
                        OrbitMenuItem::new("未分组")
                            .checked(selected.is_none())
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |this, cx| {
                                    this.qa_project = None;
                                    cx.notify();
                                });
                            })
                    });
                    if let Some(snapshot) = &this.snapshot {
                        for project in &snapshot.projects {
                            let entity = entity.clone();
                            let id = project.id;
                            let color = theme::project_color(&project.hex_color);
                            items.push(
                                OrbitMenuItem::new(project.title.clone())
                                    .icon(icons::FOLDER, color)
                                    .checked(selected == Some(id))
                                    .on_click(move |_window, cx| {
                                        let _ = entity.update(cx, |this, cx| {
                                            this.qa_project = Some(id);
                                            cx.notify();
                                        });
                                    }),
                            );
                        }
                    }
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        items,
                        window,
                        cx,
                    );
                })),
                cx,
            ));
        }

        tools.into_any_element()
    }

    fn list_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let rows = self.visible_rows();

        // 虚拟列表：只渲染可见行（分组头 30 / 任务行 36），10k 行不建全量 Element。
        let body: AnyElement = if rows.is_empty() {
            let logbook = self.selection.quick_view() == Some(QuickView::Done);
            let empty = widgets::empty_state(
                &p,
                icons::INBOX,
                if logbook {
                    "还没有完成记录"
                } else {
                    "没有符合条件的任务"
                },
                if logbook {
                    "完成的任务会按完成日归档在这里，形成你的完成历史"
                } else if self.keyword.is_empty() {
                    // Tauri 空态指向底部快速添加栏；本壳的快速添加在页头工具条。
                    "在顶部「添加任务」栏输入标题，回车即可创建。"
                } else {
                    "换个关键词，或清空搜索后再看看。"
                },
            );
            // 空态入口：非搜索/非完成记录时给「新建任务」（Tauri 空态同语义）。
            if logbook || !self.keyword.is_empty() {
                empty.into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(empty)
                    .child(
                        widgets::button(&p, "empty-create-task", "新建任务", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.pending_create = true;
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            }
        } else {
            let rows_for_render = rows.clone();
            let tasks_for_render = self.visible_tasks_shared();
            let sizes = self.visible_row_sizes();
            let content_height = self.visible_content_height();
            let list = v_virtual_list(
                cx.entity(),
                "list-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| {
                            this.render_list_row(&rows_for_render, &tasks_for_render, index, cx)
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            // C16：Argus 自绘滚动条（虚拟列表本身不画条），轨道按压 87.5% 翻页 +
            // 250ms 后每 50ms 连翻；滚轮 capture 阶段走 glide（Argus 同款）。
            let list_scrollbar =
                crate::ui::scrollbar::scrollbar("list-scrollbar", &self.list_scroll, p.dark)
                    .content(px(content_height));
            div()
                .flex_1()
                .min_h_0()
                // 拖到列表空白区（行 hitbox 之外）= 追加到末尾。
                .on_drop::<ListDrag>(cx.listener(|this, drag: &ListDrag, _window, cx| {
                    this.drop_task_to_end(drag.task_id, cx);
                }))
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.list_scroll,
                    &self.list_scroll,
                    cx.entity().entity_id(),
                ))
                .child(list)
                .child(list_scrollbar)
                .into_any_element()
        };

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.card_header(
                &p,
                cx,
                vec![widgets::icon_button(&p, "todo-details", icons::PANEL, 28., self.details_open)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.details_open = !this.details_open;
                            cx.notify();
                        }))
                        .into_any_element()],
            ));
        // 今日条由共享 card_header 统一挂载（A6），列表卡不再重复。
        card.child(self.column_header(&p, TableLayout::List))
            .child(body)
            .into_any_element()
    }

    /// 逾期一键顺延（Tauri `rolloverOverdueTasks`）：有具体时刻保留时分，
    /// 零点按 18:00 落；目标 = 今天/明天。
    fn rollover_overdue(&mut self, to_today: bool, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let now = self.now_ms();
        let today_zero = date_utils::start_of_day(now);
        let ids: Vec<(i64, i64)> = self
            .visible_tasks()
            .iter()
            .filter(|task| task.done == 0 && task.due_date.is_some_and(|due| due < now))
            .filter_map(|task| task.due_date.map(|due| (task.id, due)))
            .collect();
        if ids.is_empty() {
            self.push_toast("没有逾期任务可顺延", crate::ui::toast::ToastKind::Info, cx);
            return;
        }
        let count = ids.len();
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
                    for (id, due) in ids {
                        let target = logic::rollover_due(due, target_zero);
                        service::set_task_due(&pool, id, Some(target)).await?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, move |this, cx| {
                match result.unwrap_or_else(|error| Err(error.to_string())) {
                    Ok(()) => {
                        this.push_toast(
                            format!(
                                "已顺延 {count} 条逾期任务到{}",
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
                            },
                            cx,
                        );
                    }
                    Err(error) => this.push_toast(
                        format!("顺延失败：{error}"),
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

    /// 批量写同一 patch：一次 runtime 内逐条写库，完成后只 reload 一次。
    /// 批量动作的逆 patch 集合（选中任务的原字段值；快照缺失的任务跳过）。
    fn batch_previous_patches(
        &self,
        patch: &TodoTaskUpdateInput,
    ) -> Vec<(i64, TodoTaskUpdateInput)> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        self.selected_ids
            .iter()
            .filter_map(|id| {
                self.task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .map(|task| (*id, invert_batch_patch(task, patch)))
            })
            .collect()
    }

    fn batch_patch(
        &mut self,
        patch: TodoTaskUpdateInput,
        label: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let count = ids.len();
        // 撤销快照：只记录本次 patch 触及的字段原值（批量写成功后可写回）。
        let previous = self.batch_previous_patches(&patch);
        let undo_label = label.to_string();
        // P4：批量乐观 patch（单次重算计数 + 一次 sync_views）。
        self.apply_task_updates_optimistic(&ids, &patch, cx);
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for id in ids {
                        business_api::update_todo_task(&pool, id, &patch)
                            .await
                            .map_err(|error| error.to_string())?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            this.update(cx, |this, cx| {
                match result.unwrap_or_else(|error| Err(error.to_string())) {
                    Ok(()) => {
                        this.selected_ids.clear();
                        if !previous.is_empty() {
                            this.arm_undo_entry(
                                UndoKind::BatchRestoreFields {
                                    patches: previous,
                                    label: undo_label,
                                },
                                cx,
                            );
                        }
                        this.push_toast(
                            format!("已{label} {count} 条"),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                        // 批量纯字段写：乐观快照即真值；失败分支才 reload 回滚。
                        cx.notify();
                    }
                    Err(error) => {
                        // 回滚乐观批量 patch。
                        this.reload(cx);
                        this.push_toast(
                            format!("{label}失败：{error}"),
                            crate::ui::toast::ToastKind::Error,
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn selected_all_done(&self) -> bool {
        let Some(snapshot) = &self.snapshot else {
            return false;
        };
        !self.selected_ids.is_empty()
            && self.selected_ids.iter().all(|id| {
                self.task_by_id
                    .get(id)
                    .and_then(|index| snapshot.tasks.get(*index))
                    .is_some_and(|task| task.done != 0)
            })
    }

    /// 批量完成/取消完成：完成走引擎（重复任务续排），取消只清标记。
    fn batch_toggle_complete(&mut self, cx: &mut Context<Self>) {
        if self.selected_all_done() {
            let mut patch = service::empty_task_update();
            patch.status = Some("pending".into());
            patch.done = Some(0);
            patch.done_at = Some(None);
            self.batch_patch(patch, "移回待办", cx);
        } else {
            self.complete_selected(cx);
        }
    }

    fn batch_set_status(&mut self, status: &str, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.status = Some(status.to_string());
        patch.done = Some(0);
        patch.done_at = Some(None);
        self.batch_patch(
            patch,
            if status == "doing" {
                "移入进行中"
            } else {
                "移回待办"
            },
            cx,
        );
    }

    fn batch_set_my_day(&mut self, cx: &mut Context<Self>) {
        let today = date_utils::start_of_day(self.now_ms());
        let mut patch = service::empty_task_update();
        patch.my_day_date = Some(Some(today));
        self.batch_patch(patch, "加入我的一天", cx);
    }

    fn batch_set_favorite(&mut self, value: bool, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.is_favorite = Some(i32::from(value));
        self.batch_patch(patch, if value { "收藏" } else { "取消收藏" }, cx);
    }

    fn batch_set_priority(&mut self, priority: i32, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.priority = Some(priority.clamp(0, 5));
        self.batch_patch(patch, "设置优先级", cx);
    }

    fn batch_set_due(&mut self, due: Option<i64>, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.due_date = Some(due);
        self.batch_patch(
            patch,
            if due.is_some() {
                "批量改期"
            } else {
                "清除截止"
            },
            cx,
        );
    }

    fn batch_set_project(&mut self, project_id: Option<i64>, cx: &mut Context<Self>) {
        let mut patch = service::empty_task_update();
        patch.project_id = Some(project_id);
        self.batch_patch(patch, "移动到项目", cx);
    }

    /// 多选工具条（Tauri `task-list-view.tsx` 同款）：底部居中浮动，
    /// 计数 + 图标动作 + 优先级/改期/项目三档菜单 + 删除 + 退出。
    fn batch_bar(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.selected_ids.len();
        if count == 0 {
            return None;
        }
        let p = *p;
        let all_done = self.selected_all_done();
        let mut bar = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            .child(
                div()
                    .px(px(8.))
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(format!("已选 {count} 条")),
            )
            .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(p.stroke));
        macro_rules! tip_button {
            ($id:expr, $text:expr, $button:expr $(,)?) => {{
                let button = $button;
                crate::ui::tooltip::trigger($id, $text, button, cx)
            }};
        }
        bar = bar
            .child(tip_button!(
                "batch-tip-complete",
                if all_done {
                    "标记未完成"
                } else {
                    "标记完成"
                },
                widgets::icon_button(
                    &p,
                    "batch-complete",
                    if all_done {
                        icons::CIRCLE_DOT
                    } else {
                        icons::CIRCLE_CHECK
                    },
                    32.,
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    this.batch_toggle_complete(cx)
                })),
            ))
            .child(tip_button!(
                "batch-tip-status",
                if all_done {
                    "移回待办"
                } else {
                    "移入进行中"
                },
                widgets::icon_button(&p, "batch-status", icons::CIRCLE_DOT, 32., false).on_click(
                    cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.batch_set_status(if all_done { "pending" } else { "doing" }, cx)
                    }),
                ),
            ))
            .child(tip_button!(
                "batch-tip-myday",
                "加入我的一天",
                widgets::icon_button(&p, "batch-myday", icons::SUNRISE, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.batch_set_my_day(cx)),
                ),
            ))
            .child(tip_button!(
                "batch-tip-fav",
                "收藏",
                widgets::icon_button(&p, "batch-fav", icons::STAR, 32., false).on_click(
                    cx.listener(
                        |this, _: &ClickEvent, _window, cx| this.batch_set_favorite(true, cx)
                    ),
                ),
            ))
            .child(tip_button!(
                "batch-tip-unfav",
                "取消收藏",
                widgets::icon_button(&p, "batch-unfav", icons::STAR, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.batch_set_favorite(false, cx)
                    }),
                ),
            ));
        // 优先级六档菜单。
        let entity = cx.entity().downgrade();
        let priority_items: Vec<OrbitMenuItem> = crate::state::PRIORITY_LABELS
            .iter()
            .enumerate()
            .map(|(level, label)| {
                let owner = entity.clone();
                OrbitMenuItem::new(*label)
                    .icon("icons/flag.svg", theme::priority_color(level as i32))
                    .on_click(move |_window, cx| {
                        owner
                            .update(cx, |this, cx| this.batch_set_priority(level as i32, cx))
                            .ok();
                    })
            })
            .collect();
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-priority",
            "设置优先级",
            widgets::icon_button(&p, "batch-priority", "icons/flag.svg", 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        priority_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        // 改期：今天 / 明天 / 下周一 / 清除（零点归 18:00，与 React 同口径）。
        let today_zero = date_utils::start_of_day(self.now_ms());
        let at18 = |day_zero: i64| day_zero + 18 * 3_600_000;
        let entity = cx.entity().downgrade();
        let due_today = entity.clone();
        let due_tomorrow = entity.clone();
        let due_monday = entity.clone();
        let due_clear = entity.clone();
        let due_items = vec![
            OrbitMenuItem::new("今天").on_click(move |_window, cx| {
                due_today
                    .update(cx, |this, cx| {
                        this.batch_set_due(Some(at18(today_zero)), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::new("明天").on_click(move |_window, cx| {
                due_tomorrow
                    .update(cx, |this, cx| {
                        this.batch_set_due(Some(at18(date_utils::add_days(today_zero, 1))), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::new("下周一").on_click(move |_window, cx| {
                due_monday
                    .update(cx, |this, cx| {
                        let monday = date_utils::start_of_week(today_zero) + 7 * DAY_MS;
                        this.batch_set_due(Some(at18(monday)), cx)
                    })
                    .ok();
            }),
            OrbitMenuItem::separator(),
            OrbitMenuItem::new("清除截止").on_click(move |_window, cx| {
                due_clear
                    .update(cx, |this, cx| this.batch_set_due(None, cx))
                    .ok();
            }),
        ];
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-due",
            "批量改期",
            widgets::icon_button(&p, "batch-due", icons::CALENDAR_CLOCK, 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        due_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        // 移动到项目（未分组 + 全部活跃项目）。
        let entity = cx.entity().downgrade();
        let mut project_items = vec![OrbitMenuItem::new("未分组").on_click(move |_window, cx| {
            entity
                .update(cx, |this, cx| this.batch_set_project(None, cx))
                .ok();
        })];
        if let Some(snapshot) = &self.snapshot {
            for project in &snapshot.projects {
                let owner = cx.entity().downgrade();
                let id = project.id;
                project_items.push(
                    OrbitMenuItem::new(project.title.clone())
                        .icon(icons::FOLDER, project_color(&project.hex_color))
                        .on_click(move |_window, cx| {
                            owner
                                .update(cx, |this, cx| this.batch_set_project(Some(id), cx))
                                .ok();
                        }),
                );
            }
        }
        let trigger_bounds = crate::ui::menu::trigger_bounds();
        bar = bar.child(tip_button!(
            "batch-tip-project",
            "移动到项目",
            widgets::icon_button(&p, "batch-project", icons::FOLDER, 32., false)
                .on_prepaint({
                    let slot = trigger_bounds.clone();
                    move |bounds, _window, _cx| slot.set(Some(bounds))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_menu_at(
                        crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                        project_items.clone(),
                        window,
                        cx,
                    );
                }),),
        ));
        bar = bar
            .child(tip_button!(
                "batch-tip-delete",
                "删除",
                widgets::icon_button(&p, "batch-delete", icons::TRASH, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.request_batch_delete(cx)),
                ),
            ))
            .child(div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(p.stroke))
            .child(tip_button!(
                "batch-tip-exit",
                "退出多选",
                widgets::icon_button(&p, "batch-clear", icons::X, 32., false).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.selected_ids.clear();
                        cx.notify();
                    }),
                ),
            ));
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(16.))
                .flex()
                .justify_center()
                .child(bar)
                .into_any_element(),
        )
    }

    /// 虚拟列表按索引取行：分组头与任务行共用同一行模型。
    fn render_list_row(
        &self,
        rows: &[ListRow],
        tasks: &[TodoTaskListItem],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        match rows.get(index) {
            Some(ListRow::Header {
                key,
                label,
                count,
                overdue,
                collapsible,
            }) => self.group_header(&p, key, label, *count, *overdue, *collapsible, cx),
            Some(ListRow::DoneDay { label, count, .. }) => {
                self.logbook_day_header(&p, label, *count)
            }
            Some(ListRow::Task(task_index)) => {
                let Some(task) = tasks.get(*task_index) else {
                    return div().into_any_element();
                };
                self.task_row(&p, TableLayout::List, task, cx)
            }
            None => div().into_any_element(),
        }
    }

    fn table_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let tasks = self.visible_tasks_shared();
        let mut body: Vec<AnyElement> = Vec::new();
        if tasks.is_empty() {
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(widgets::empty_state(
                        &p,
                        icons::TABLE,
                        "没有可显示的任务",
                        "切换视图或创建一条任务。",
                    ))
                    .child(
                        widgets::button(&p, "empty-create-table", "新建任务", ButtonKind::Primary)
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.pending_create = true;
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            );
        } else {
            for task in tasks.iter() {
                body.push(self.task_row(&p, TableLayout::Table, task, cx));
            }
        }

        widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.card_header(&p, cx, Vec::new()))
            .child(self.column_header(&p, TableLayout::Table))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .id("table-scroll")
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }

    fn column_header(&self, p: &Palette, layout: TableLayout) -> Div {
        let cell = |label: &'static str, width: f32| {
            div()
                .w(px(width))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::font(FONT_XS))
                .font_weight(crate::theme::body_weight())
                .text_color(p.muted)
                .child(label)
        };
        let mut row = div()
            .flex()
            .items_center()
            .h(px(TABLE_HEADER_HEIGHT))
            .px(px(10.))
            .border_b_1()
            .border_color(p.stroke)
            .bg(p.background)
            .flex_shrink_0()
            .child(div().w(px(26.)).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(crate::theme::body_weight())
                    .text_color(p.muted)
                    .child("任务名称"),
            )
            .child(cell("截止", 120.))
            .child(cell("优先级", 92.))
            .child(cell("项目", 118.));
        if layout == TableLayout::Table {
            row = row.child(cell("创建", 108.)).child(cell("状态", 64.));
        }
        // 行尾两枚 24px 快捷钮（我的一天 + 收藏）占 48：表头同宽留白，
        // 否则表头「项目」会比行内列右移 20px（Argus 表格对齐口径）。
        row.child(div().w(px(48.)).flex_shrink_0())
    }

    #[allow(clippy::too_many_arguments)]
    fn group_header(
        &self,
        p: &Palette,
        key: &str,
        label: &str,
        count: usize,
        overdue: bool,
        collapsible: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = collapsible && !self.collapsed.contains(key);
        let color = if overdue { p.danger } else { p.accent };
        let key_owned = key.to_string();
        let mut head = div()
            .id(format!("group-{key}"))
            .flex()
            .items_center()
            .w_full()
            .gap(px(8.))
            .h(px(GROUP_HEADER_HEIGHT))
            .px(px(10.))
            .bg(if overdue {
                p.danger.opacity(0.08)
            } else {
                p.accent.opacity(0.08)
            })
            .border_b_1()
            .border_color(p.stroke);
        if collapsible {
            head = head
                .cursor_pointer()
                .hover(move |style| {
                    style.bg(if overdue {
                        p.danger.opacity(0.12)
                    } else {
                        p.accent.opacity(0.12)
                    })
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if this.collapsed.contains(&key_owned) {
                        this.collapsed.remove(&key_owned);
                    } else {
                        this.collapsed.insert(key_owned.clone());
                    }
                    this.persist_collapsible_state();
                    cx.notify();
                }))
                .child(widgets::glyph(
                    if open {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    },
                    12.,
                ));
        }
        head = head
            .child(div().size(px(7.)).rounded(px(RADIUS_PILL)).bg(color))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("{count}")),
            );
        if overdue {
            // 逾期处置条「顺延」：今天 / 明天两档（点选即执行，不折叠分组）。
            let entity = cx.entity().downgrade();
            let today_entity = entity.clone();
            let tomorrow_entity = entity;
            let items = vec![
                OrbitMenuItem::new("顺延到今天").on_click(move |_window, cx| {
                    today_entity
                        .update(cx, |this, cx| this.rollover_overdue(true, cx))
                        .ok();
                }),
                OrbitMenuItem::new("顺延到明天").on_click(move |_window, cx| {
                    tomorrow_entity
                        .update(cx, |this, cx| this.rollover_overdue(false, cx))
                        .ok();
                }),
            ];
            let trigger_bounds = crate::ui::menu::trigger_bounds();
            let slot = trigger_bounds.clone();
            head = head.child(div().flex_1()).child(
                div()
                    .id("group-rollover")
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(RADIUS))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.danger.opacity(0.1)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_menu_at(
                            crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                            items.clone(),
                            window,
                            cx,
                        );
                    }))
                    .child(widgets::icon(icons::CALENDAR_CLOCK, 12., p.danger))
                    .child("顺延"),
            );
        }
        head.into_any_element()
    }

    /// Logbook 完成日头：勾选图标 + 日期（今天为强调色胶囊）+ N 条 + 分隔线。
    ///
    /// 与 Tauri `logbook-view.tsx` 的日头同版式；高度 34 介于段头 30 与行 36
    /// 之间，避免与列表分段头（带折叠箭头与整行底色）混淆。
    fn logbook_day_header(&self, p: &Palette, label: &str, count: usize) -> AnyElement {
        let is_today = label == "今天";
        let mut tag = div()
            .px(px(6.))
            .py(px(2.))
            .rounded(px(RADIUS))
            .text_size(crate::theme::font(FONT_XS))
            .font_weight(FontWeight::MEDIUM);
        tag = if is_today {
            tag.bg(p.accent).text_color(p.on_accent)
        } else {
            tag.text_color(p.muted)
        };
        div()
            .flex()
            .items_center()
            .w_full()
            .gap(px(SPACE_MD))
            .h(px(34.))
            .px(px(SPACE_LG))
            .child(widgets::icon(icons::CIRCLE_CHECK, ICON_SM, p.ok))
            .child(tag.child(label.to_string()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!("{count} 条")),
            )
            .child(div().flex_1().h(px(1.)).bg(p.stroke))
            .into_any_element()
    }

    /// 列表行拖拽落位：按目标行上下半区取中点 position 写库（手动排序档）。
    ///
    /// position 语义与 React `position.ts` 一致（prev 缺省 0 / next 缺省 100000），
    /// 拖拽期间不重排本地快照，写库后由 db-change → reload 收敛。
    /// 拖到空白区：落到当前可见序列的末尾（manual 档 only）。
    fn drop_task_to_end(&mut self, dragged_id: i64, cx: &mut Context<Self>) {
        if self.prefs.sort_key != SortKey::Manual {
            return;
        }
        let tasks = self.visible_tasks_shared();
        let Some(last) = tasks
            .iter()
            .rev()
            .find(|task| task.id != dragged_id)
            .map(|task| task.id)
        else {
            return;
        };
        self.drop_task_row(dragged_id, last, false, cx);
    }

    fn drop_task_row(
        &mut self,
        dragged_id: i64,
        target_id: i64,
        above: bool,
        cx: &mut Context<Self>,
    ) {
        if dragged_id == target_id || self.prefs.sort_key != SortKey::Manual {
            return;
        }
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        let tasks = self.visible_tasks_shared();
        let Some(dragged_position) = tasks
            .iter()
            .find(|task| task.id == dragged_id)
            .map(|task| task.position)
        else {
            return;
        };
        // 目标行从「已移除被拖行者」的序列里定位；prev/next 取该序列的邻居。
        let order: Vec<(i64, f64)> = tasks
            .iter()
            .filter(|task| task.id != dragged_id)
            .map(|task| (task.id, task.position))
            .collect();
        let Some(target_index) = order.iter().position(|(id, _)| *id == target_id) else {
            return;
        };
        let insert = if above {
            target_index
        } else {
            target_index + 1
        };
        let prev = insert.checked_sub(1).map(|index| order[index].1);
        let next = order.get(insert).map(|(_, position)| *position);
        let position = logic::midpoint(prev, next);
        if (position - dragged_position).abs() < f64::EPSILON {
            return;
        }
        // R4 FLIP：记录落位前的行 Y，reload 落地后按新旧位移做归位动画。
        self.pending_flip = Some(self.task_row_positions());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::todo_api::update_todo_task_position(
                        &pool, dragged_id, position,
                    )
                    .await
                    .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.notice = Some(format!("排序失败：{error}").into());
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 当前列表每个任务行相对列表顶部的 Y（FLIP 基线；含分组头高度）。
    fn task_row_positions(&self) -> HashMap<i64, f32> {
        let rows = self.visible_rows();
        let tasks = self.visible_tasks_shared();
        let sizes = self.visible_row_sizes();
        let mut y = 0f32;
        let mut positions = HashMap::new();
        for (index, row) in rows.iter().enumerate() {
            if let ListRow::Task(task_index) = row
                && let Some(task) = tasks.get(*task_index)
            {
                positions.insert(task.id, y);
            }
            y += sizes
                .get(index)
                .map(|size| f32::from(size.height))
                .unwrap_or(0.);
        }
        positions
    }

    /// reload 落地后计算 FLIP 偏移：新旧 Y 之差 > 0.5px 的行从旧位置滑入。
    fn prepare_flip(&mut self) {
        let Some(before) = self.pending_flip.take() else {
            return;
        };
        let after = self.task_row_positions();
        let now = std::time::Instant::now();
        let mut started = false;
        for (id, old_y) in before {
            let Some(new_y) = after.get(&id) else {
                continue;
            };
            let delta = old_y - *new_y;
            if delta.abs() > 0.5 {
                // `Flips::moved` 的入参是「新位置 − 旧位置」；中断续播由它负责，
                // 上一段没滑完就从当前视觉位置继续。
                self.flip.moved(&id.to_string(), *new_y - old_y, now);
                started = true;
            }
        }
        if started {
            self.flip_generation = self.flip_generation.wrapping_add(1);
        }
    }

    /// 保存筛选器条件（snapshot_rev 键一次解析；侧栏与 rail 共用）。
    fn parsed_saved_filters(
        &self,
    ) -> std::rc::Rc<Vec<(i64, String, Option<logic::SavedFilterConditions>)>> {
        if let Some((rev, list)) = self.saved_filter_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
        {
            return list.clone();
        }
        let list: Vec<(i64, String, Option<logic::SavedFilterConditions>)> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .saved_filters
                    .iter()
                    .map(|filter| {
                        (
                            filter.id,
                            filter.name.clone(),
                            logic::parse_saved_filter_conditions(&filter.conditions),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let list = std::rc::Rc::new(list);
        *self.saved_filter_cache.borrow_mut() = Some((self.snapshot_rev, list.clone()));
        list
    }

    /// 到期回顾项目 id 集（快照/日界变化才重算；侧栏行与角标共用）。
    fn review_due_projects(&self) -> std::rc::Rc<HashSet<i64>> {
        let today_index = Local
            .timestamp_millis_opt(self.now_ms())
            .single()
            .unwrap_or_else(Local::now)
            .date_naive()
            .num_days_from_ce() as i64
            - 719_163;
        if let Some((rev, day, due)) = self.review_due_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *day == today_index
        {
            return due.clone();
        }
        let due: HashSet<i64> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .projects
                    .iter()
                    .filter(|project| project.is_archived == 0)
                    .filter(|project| {
                        orbit_core::api::project_review_api::review_due_day_index(
                            project,
                            today_index,
                        )
                        .is_some_and(|due| due <= today_index)
                    })
                    .map(|project| project.id)
                    .collect()
            })
            .unwrap_or_default();
        let due = std::rc::Rc::new(due);
        *self.review_due_cache.borrow_mut() = Some((self.snapshot_rev, today_index, due.clone()));
        due
    }

    /// 待回顾项目数（周期开启且到期；暂缓只推迟到期判定）。
    fn review_due_count(&self) -> i64 {
        self.review_due_projects().len() as i64
    }

    /// 侧栏项目树展平行（快照/折叠变化才重建；树构建 O(P) 不再逐帧）。
    fn sidebar_project_rows(&self) -> std::rc::Rc<Vec<(TodoProject, usize, bool, bool)>> {
        if let Some((rev, collapsed, rows)) = self.sidebar_tree_cache.borrow().as_ref()
            && *rev == self.snapshot_rev
            && *collapsed == self.collapsed_projects
        {
            return rows.clone();
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return std::rc::Rc::new(Vec::new());
        };
        let tree = crate::project_tree::build_project_tree(&snapshot.projects);
        let collapsed: HashSet<&str> = snapshot
            .projects
            .iter()
            .filter(|project| self.collapsed_projects.contains(&project.id))
            .map(|project| project.uuid.as_str())
            .collect();
        let rows: Vec<(TodoProject, usize, bool, bool)> =
            crate::project_tree::flatten_project_tree(&tree, &|uuid| collapsed.contains(uuid))
                .iter()
                .map(|node| {
                    (
                        node.project.clone(),
                        node.depth,
                        node.has_children(),
                        !collapsed.contains(node.uuid()),
                    )
                })
                .collect();
        let rows = std::rc::Rc::new(rows);
        *self.sidebar_tree_cache.borrow_mut() = Some((
            self.snapshot_rev,
            self.collapsed_projects.clone(),
            rows.clone(),
        ));
        rows
    }

    /// 侧栏当前项目行的 Y（每行 30，按项目树展平顺序）。
    fn project_row_positions(&self) -> HashMap<i64, f32> {
        self.sidebar_project_rows()
            .iter()
            .enumerate()
            .map(|(index, (project, ..))| (project.id, index as f32 * 30.))
            .collect()
    }

    /// 项目拖拽落位后的 FLIP：与任务行同口径（新位置 − 旧位置，中断续播）。
    fn prepare_project_flip(&mut self) {
        let Some(before) = self.pending_project_flip.take() else {
            return;
        };
        let after = self.project_row_positions();
        let now = std::time::Instant::now();
        let mut started = false;
        for (id, old_y) in before {
            let Some(new_y) = after.get(&id) else {
                continue;
            };
            let delta = old_y - *new_y;
            if delta.abs() > 0.5 {
                self.project_flip
                    .moved(&id.to_string(), *new_y - old_y, now);
                started = true;
            }
        }
        if started {
            self.project_flip_generation = self.project_flip_generation.wrapping_add(1);
        }
    }

    /// 项目拖拽落库：全量 DFS 重编号 +（意图为嵌套/提升时）写父 uuid。
    ///
    /// 失败也要 reload：乐观视觉只存在于拖拽预览，真值收敛以服务端排序为准。
    fn drop_project(&mut self, active_id: i64, over_id: i64, delta_x: f32, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let projects = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.clone())
            .unwrap_or_default();
        let Some(plan) =
            crate::project_tree::plan_project_drop(&projects, active_id, over_id, delta_x)
        else {
            return;
        };
        let parent_changed = plan.kind != crate::project_tree::ProjectDropKind::Reorder;
        let parent_uuid = plan.parent_uuid;
        let order = plan.order;
        // R4 FLIP：项目行落位前记录各行的 Y，reload 落地后按新旧位移滑回。
        self.pending_project_flip = Some(self.project_row_positions());
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    for (index, id) in order.iter().enumerate() {
                        let parent = if parent_changed && *id == active_id {
                            Some(parent_uuid.clone())
                        } else {
                            None
                        };
                        service::update_project_layout(
                            &pool,
                            *id,
                            Some((index + 1) as f64),
                            parent,
                        )
                        .await?;
                    }
                    Ok::<(), String>(())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.push_toast(
                        format!("项目排序保存失败：{error}"),
                        crate::ui::toast::ToastKind::Error,
                        cx,
                    );
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 任务右键菜单：列表 / 表格 / 看板 / 矩阵 / 日历共用同一动作集。
    ///
    /// 菜单数据在弹出时从快照一次性取（渲染路径不查库）；各视图只负责把
    /// `(task_id, position)` 交回来，动作全部走既有公开入口，避免多套菜单漂移。
    pub fn open_task_menu(
        &mut self,
        task_id: i64,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (
            p,
            done,
            favorite,
            in_my_day,
            current_project,
            task_due,
            has_due,
            task_priority,
            priority_name,
            project_options,
            label_options,
            reminder_presets,
        ) = {
            let Some(snapshot) = self.snapshot.as_ref() else {
                return;
            };
            let Some(task) = snapshot.tasks.iter().find(|task| task.id == task_id) else {
                return;
            };
            let today_zero = date_utils::start_of_day(self.now_ms());
            let in_my_day = task.my_day_date == Some(today_zero);
            let task_due = task.due_date;
            let project_options: Vec<(i64, String, Hsla)> = snapshot
                .projects
                .iter()
                .map(|project| {
                    (
                        project.id,
                        project.title.clone(),
                        theme::project_color(&project.hex_color),
                    )
                })
                .collect();
            let label_options: Vec<(i64, String, bool, Hsla)> = {
                let linked = snapshot
                    .task_label_index
                    .get(&task_id)
                    .cloned()
                    .unwrap_or_default();
                snapshot
                    .labels
                    .iter()
                    .map(|label| {
                        (
                            label.id,
                            label.title.clone(),
                            linked.contains(&label.id),
                            theme::project_color(&label.hex_color),
                        )
                    })
                    .collect()
            };
            (
                Palette::current(cx),
                task.done != 0,
                task.is_favorite != 0,
                in_my_day,
                task.project_id,
                task_due,
                task_due.is_some(),
                task.priority,
                crate::state::PRIORITY_LABELS[task.priority.clamp(0, 5) as usize],
                project_options,
                label_options,
                logic::reminder_presets(task_due, task.start_date, task.duration_minutes),
            )
        };
        let menu_palette = p;
        let id = task_id;
        let entity = cx.entity().downgrade();
        let mut menu = MenuItems::default();

        // F27：顶部图标行（日期快捷档 + 优先级六档），对标 TickTick 右键顶部段。
        // 快捷日期直接落绝对毫秒（与 Tauri `buildQuickDateTimeOptions` 同口径）；
        // 22:00 后不再提供「今天晚些时候」。
        let now = Local::now().timestamp_millis();
        let today_start = date_utils::start_of_day(now);
        let mut date_icons = Vec::new();
        {
            let entity = entity.clone();
            date_icons.push(MenuIconButton::new("icons/clock.svg", "一小时后").on_click(
                move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| app.set_due_ms(id, now + 3_600_000, cx));
                },
            ));
        }
        let tonight = today_start + 22 * 3_600_000;
        if now < tonight {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/moon.svg", "今天晚些时候").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.set_due_ms(id, tonight, cx));
                    },
                ),
            );
        }
        {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/sunrise.svg", "明天 09:00").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| {
                            app.set_due_ms(id, today_start + DAY_MS + 9 * 3_600_000, cx)
                        });
                    },
                ),
            );
        }
        {
            let entity = entity.clone();
            let days = match Local::now().weekday() {
                chrono::Weekday::Mon => 7,
                other => 7 - other.num_days_from_monday() as i64,
            };
            let next_monday = today_start + days * DAY_MS + 9 * 3_600_000;
            date_icons.push(
                MenuIconButton::new("icons/calendar-clock.svg", "下周一 09:00").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.set_due_ms(id, next_monday, cx));
                    },
                ),
            );
        }
        {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/calendar-days.svg", "选择日期和时间").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.open_due_picker(id, task_due, cx));
                    },
                ),
            );
        }
        if has_due {
            let entity = entity.clone();
            date_icons.push(
                MenuIconButton::new("icons/calendar-x.svg", "清除截止").on_click(
                    move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.clear_due(id, cx));
                    },
                ),
            );
        }
        menu = menu.item(OrbitMenuItem::new("快捷日期").icon_row(date_icons));

        let mut priority_icons = Vec::new();
        for level in 0..6i32 {
            let entity = entity.clone();
            priority_icons.push(
                MenuIconButton::new(
                    "icons/flag.svg",
                    crate::state::PRIORITY_LABELS[level as usize],
                )
                .color(theme::priority_color(level))
                .checked(level == task_priority)
                .on_click(move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| {
                        app.patch_task(
                            id,
                            serde_json::json!({ "priority": level }),
                            "已更新优先级",
                            cx,
                        );
                    });
                }),
            );
        }
        menu = menu.item(OrbitMenuItem::new("快捷优先级").icon_row(priority_icons));
        menu = menu.item(OrbitMenuItem::separator());

        let open = entity.clone();
        menu = menu.item(OrbitMenuItem::new("打开详情").on_click(move |window, cx| {
            let _ = open.update(cx, |app, cx| app.open_detail(id, window, cx));
        }));
        menu = menu.item(OrbitMenuItem::separator());
        let toggle = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if done { "取消完成" } else { "标记完成" }).on_click(
                move |_window, cx| {
                    let _ = toggle.update(cx, |app, cx| app.toggle_task_public(id, done, cx));
                },
            ),
        );
        let favorite_entity = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if favorite { "取消收藏" } else { "收藏" }).on_click(
                move |_window, cx| {
                    let _ = favorite_entity
                        .update(cx, |app, cx| app.set_favorite_public(id, !favorite, cx));
                },
            ),
        );
        let my_day = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new(if in_my_day {
                "移出我的一天"
            } else {
                "加入我的一天"
            })
            .on_click(move |_window, cx| {
                let _ = my_day.update(cx, |app, cx| app.toggle_my_day(id, in_my_day, cx));
            }),
        );
        let duplicate = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("复制任务")
                .icon(icons::COPY, menu_palette.muted)
                .on_click(move |_window, cx| {
                    let _ = duplicate.update(cx, |app, cx| app.duplicate_task(id, cx));
                }),
        );
        menu = menu.item(OrbitMenuItem::separator());

        // 日期：快捷档 + 选择日期和时间… + 清除截止日期
        let due_entity = entity.clone();
        menu = menu.submenu_with_icon(
            Some((icons::CALENDAR, menu_palette.muted)),
            "日期",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                for (label, offset) in [("今天", 0i64), ("明天", 1), ("+7 天", 7)] {
                    let entity = due_entity.clone();
                    menu = menu.item(OrbitMenuItem::new(label).on_click(move |_window, cx| {
                        let _ = entity.update(cx, |app, cx| app.set_due_offset(id, offset, cx));
                    }));
                }
                let pick = due_entity.clone();
                menu = menu.item(OrbitMenuItem::new("选择日期和时间…").on_click(
                    move |_window, cx| {
                        let _ = pick.update(cx, |app, cx| app.open_due_picker(id, task_due, cx));
                    },
                ));
                if has_due {
                    let clear = due_entity.clone();
                    menu = menu.item(OrbitMenuItem::new("清除截止日期").on_click(
                        move |_window, cx| {
                            let _ = clear.update(cx, |app, cx| app.clear_due(id, cx));
                        },
                    ));
                }
                menu
            },
        );

        // 优先级：六档，当前档打勾
        let priority_entity = entity.clone();
        menu = menu.submenu_with_icon(
            Some((icons::CLOCK, menu_palette.muted)),
            format!("优先级：{priority_name}"),
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                for level in 0..6i32 {
                    let entity = priority_entity.clone();
                    let label = crate::state::PRIORITY_LABELS[level as usize];
                    menu = menu.item(
                        OrbitMenuItem::new(label)
                            .icon("icons/flag.svg", theme::priority_color(level))
                            .checked(level == task_priority)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.patch_task(
                                        id,
                                        serde_json::json!({ "priority": level }),
                                        "已更新优先级",
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                menu
            },
        );

        // 修改标签：已挂打勾，点击挂/卸
        let label_entity = entity.clone();
        let labels = label_options.clone();
        menu = menu.submenu_with_icon(
            Some((icons::TAG, menu_palette.muted)),
            "修改标签",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                if labels.is_empty() {
                    menu = menu.item(OrbitMenuItem::new("还没有标签").disabled(true));
                }
                for (label_id, title, linked, color) in labels.iter() {
                    let entity = label_entity.clone();
                    let (label_id, linked) = (*label_id, *linked);
                    menu = menu.item(
                        OrbitMenuItem::new(title.clone())
                            .icon(icons::TAG, *color)
                            .checked(linked)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.toggle_task_label(id, label_id, linked, cx)
                                });
                            }),
                    );
                }
                menu
            },
        );

        // 更换项目：未分组 + 各项目，当前项 disabled
        let project_entity = entity.clone();
        let projects = project_options.clone();
        let palette = menu_palette;
        menu = menu.submenu_with_icon(
            Some((icons::FOLDER, menu_palette.muted)),
            "更换项目",
            window,
            cx,
            move |menu, _, _| {
                let mut menu = menu;
                let entity = project_entity.clone();
                menu = menu.item(
                    OrbitMenuItem::new("未分组")
                        .icon(icons::INBOX, palette.muted)
                        .checked(current_project.is_none())
                        .disabled(current_project.is_none())
                        .on_click(move |_window, cx| {
                            let _ = entity.update(cx, |app, cx| {
                                app.patch_task(
                                    id,
                                    serde_json::json!({ "project_id": null }),
                                    "已更新所属项目",
                                    cx,
                                )
                            });
                        }),
                );
                for (project_id, title, color) in projects.iter() {
                    let entity = project_entity.clone();
                    let (project_id, is_current) =
                        (*project_id, current_project == Some(*project_id));
                    menu = menu.item(
                        OrbitMenuItem::new(title.clone())
                            .icon(icons::FOLDER, *color)
                            .checked(is_current)
                            .disabled(is_current)
                            .on_click(move |_window, cx| {
                                let _ = entity.update(cx, |app, cx| {
                                    app.patch_task(
                                        id,
                                        serde_json::json!({ "project_id": project_id }),
                                        "已更新所属项目",
                                        cx,
                                    )
                                });
                            }),
                    );
                }
                menu
            },
        );

        menu = menu.item(OrbitMenuItem::separator());
        // F3：右键「设置提醒」直接给相对档（与详情面板同口径），自定义仍走 picker。
        let mut reminder_children: Vec<OrbitMenuItem> = reminder_presets
            .into_iter()
            .map(|(label, hint, at)| {
                let entity = entity.clone();
                let mut item = OrbitMenuItem::new(label).on_click(move |_window, cx| {
                    let _ = entity.update(cx, |app, cx| app.set_reminder_at(id, at, cx));
                });
                if let Some(hint) = hint {
                    item = item.hint(hint);
                }
                item
            })
            .collect();
        if !reminder_children.is_empty() {
            reminder_children.push(OrbitMenuItem::separator());
        }
        let reminder_custom = entity.clone();
        reminder_children.push(OrbitMenuItem::new("自定义…").on_click(move |_window, cx| {
            let _ = reminder_custom.update(cx, |app, cx| app.open_reminder_picker(id, cx));
        }));
        menu = menu.item(
            OrbitMenuItem::new("设置提醒")
                .icon("icons/calendar-clock.svg", menu_palette.muted)
                .children(reminder_children),
        );
        let comment = entity.clone();
        menu = menu.item(
            OrbitMenuItem::new("添加评论")
                .icon(icons::MESSAGE, menu_palette.muted)
                .on_click(move |window, cx| {
                    let _ = comment.update(cx, |app, cx| app.open_comment(id, window, cx));
                }),
        );
        let select = entity.clone();
        menu = menu.item(OrbitMenuItem::new("多选").on_click(move |_window, cx| {
            let _ = select.update(cx, |app, cx| app.toggle_selected(id, cx));
        }));
        menu = menu.item(OrbitMenuItem::separator());
        let remove = entity.clone();
        menu = menu.item(OrbitMenuItem::new("删除任务").on_click(move |_window, cx| {
            let _ = remove.update(cx, |app, cx| {
                app.confirm = Some(Confirm {
                    title: "删除任务",
                    message: "任务会移入回收站，5 秒内可撤销。确定删除？".into(),
                    label: "删除",
                    kind: ConfirmKind::DeleteTask(id),
                    hold_seconds: 0,
                    danger: true,
                });
                cx.notify();
            });
        }));
        // C6：记录右键行；表格据此画 1px `selection` 描边，菜单关闭即清。
        self.context_row = Some(id);
        let clear_context = cx.entity().downgrade();
        self.open_menu_at_with_close(
            MenuAnchor::Point(position),
            menu.into_vec(),
            std::rc::Rc::new(move |cx: &mut App| {
                let _ = clear_context.update(cx, |app, cx| {
                    if app.context_row.take().is_some() {
                        cx.notify();
                    }
                });
            }),
            window,
            cx,
        );
    }

    fn task_row(
        &self,
        p: &Palette,
        layout: TableLayout,
        task: &TodoTaskListItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = task.id;
        let drag_entity = cx.entity();
        let done = task.done != 0;
        let favorite = task.is_favorite != 0;
        let now = self.now_ms();
        let overdue = !done && task.due_date.is_some_and(|due| due < now);
        let selected = self.selected_task == Some(id) || self.cursor == Some(id);
        let project = task
            .project_id
            .and_then(|pid| self.project_map_shared().get(&pid).cloned());
        // 行内标签 chips：全部标签（最多两枚再「+N」，与表格标签列同口径）。
        let label_map = self.label_map_shared();
        let all_labels: Vec<(String, Hsla)> = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| {
                let ids = snapshot.task_label_index.get(&id)?;
                Some(
                    ids.iter()
                        .filter_map(|label_id| label_map.get(label_id).cloned())
                        .collect(),
                )
            })
            .unwrap_or_default();
        let has_reminder = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
        let has_relation = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.relation_task_ids.contains(&id));
        let my_day_today = task
            .my_day_date
            .is_some_and(|day| date_utils::start_of_day(day) == date_utils::start_of_day(now));

        let project_cell = match &project {
            Some((title, color)) => div()
                .w(px(118.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .child(widgets::icon(icons::FOLDER, 12., *color))
                .child(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(title.clone()),
                ),
            None => div()
                .w(px(118.))
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.faint)
                .child("—"),
        };

        let mut row = div()
            .id(("task-row", id as usize))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .role(Role::Button)
            .aria_label(SharedString::from(task.title.clone()))
            .h(px(ROW_HEIGHT))
            .px(px(10.))
            .bg(if selected || self.selected_ids.contains(&id) {
                p.accent_soft()
            } else {
                p.hover.opacity(0.)
            })
            .cursor_pointer()
            .hover(
                move |style| {
                    if selected { style } else { style.bg(p.hover) }
                },
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                let (shift, control) = match event {
                    ClickEvent::Mouse(click) => {
                        (click.down.modifiers.shift, click.down.modifiers.control)
                    }
                    _ => (false, false),
                };
                if shift {
                    this.select_range(id, cx);
                } else if control || !this.selected_ids.is_empty() {
                    this.toggle_selected(id, cx);
                } else {
                    this.selected_ids.clear();
                    this.select_task(id, window, cx);
                }
            }))
            .child({
                let multi = !self.selected_ids.is_empty();
                let marked = self.selected_ids.contains(&id);
                div()
                    .id(("check-cell", id as usize))
                    .w(px(26.))
                    .flex_shrink_0()
                    .flex()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        if this.selected_ids.is_empty() {
                            this.toggle_task(id, done, cx);
                        } else {
                            this.toggle_selected(id, cx);
                        }
                    }))
                    .child(widgets::checkbox(
                        &p,
                        if multi { marked } else { done },
                        if overdue { p.danger } else { p.accent },
                    ))
            })
            .child({
                let mut cell = div()
                    .flex_1()
                    .min_w_0()
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .when(done, |style| style.line_through().text_color(p.faint))
                            .child(task.title.clone()),
                    );

                // A23：逾期行元信息首位红胶囊（Tauri `task-overdue-badge` 同款）。
                if overdue {
                    cell = cell.child(
                        div()
                            .flex_shrink_0()
                            .rounded(px(RADIUS))
                            .bg(p.danger.opacity(0.1))
                            .px(px(4.))
                            .py(px(1.))
                            .text_size(crate::theme::font(11.))
                            .text_color(p.danger)
                            .child("已逾期"),
                    );
                }

                // 行元信息：描述/重复/时长/主标签（React 行内 chips 的精简档，
                // 只读快照字段，不额外查库）。描述图标开启悬浮预览时按本机
                // 延迟弹出完整描述（设置页「描述预览」开关/延迟即时生效）。
                if let Some(description) = task
                    .description
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                {
                    if self.desc_preview_enabled {
                        let button = Button::new(("desc-preview", id as usize))
                            .ghost()
                            .compact()
                            .w(px(14.))
                            .h(px(14.))
                            .icon(widgets::icon(icons::WRAP, 12., p.faint));
                        cell = cell.child(crate::ui::tooltip::trigger_delay(
                            ("tip-desc", id as usize),
                            SharedString::from(description.to_string()),
                            std::time::Duration::from_millis(self.desc_preview_delay_ms),
                            button,
                            cx,
                        ));
                    } else {
                        cell = cell.child(widgets::icon(icons::WRAP, 12., p.faint));
                    }
                }
                if task.repeat_mode > 0 {
                    cell = cell.child(widgets::icon("icons/repeat.svg", 12., p.faint));
                }
                if has_reminder {
                    cell = cell.child(widgets::icon("icons/bell.svg", 12., p.faint));
                }
                if has_relation {
                    cell = cell.child(widgets::icon("icons/link.svg", 12., p.faint));
                }
                if task.percent_done > 0. && task.percent_done < 100. {
                    cell = cell.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(widgets::icon("icons/list-checks.svg", 11., p.faint))
                            .child(format!("{:.0}%", task.percent_done)),
                    );
                }
                if let Some(minutes) = task.duration_minutes.filter(|value| *value > 0) {
                    cell = cell.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(widgets::icon(icons::CLOCK, 11., p.faint))
                            .child(format!("{minutes}m")),
                    );
                }
                for (label_title, label_color) in all_labels.iter().take(2) {
                    cell = cell.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(RADIUS_PILL))
                            .bg(p.hover)
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(*label_color))
                            .child(label_title.clone()),
                    );
                }
                if all_labels.len() > 2 {
                    cell = cell.child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(format!("+{}", all_labels.len() - 2)),
                    );
                }
                cell
            })
            .child(
                div()
                    .w(px(120.))
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if overdue {
                        p.danger
                    } else if done {
                        p.faint
                    } else {
                        p.muted
                    })
                    .child(
                        task.due_date
                            .map(|due| date_utils::format_due_label(due, now))
                            .unwrap_or_else(|| "—".into()),
                    ),
            )
            .child(
                div()
                    .w(px(92.))
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(widgets::priority_dot(theme::priority_color(task.priority)))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(priority_label(task.priority)),
                    ),
            )
            .child(project_cell);

        if layout == TableLayout::Table {
            row = row
                .child(
                    div()
                        .w(px(108.))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.faint)
                        .child(date_utils::format_ymd(task.created_at)),
                )
                .child(
                    div()
                        .w(px(64.))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(if done {
                            Hsla::from(rgb(DONE_COLOR))
                        } else {
                            p.muted
                        })
                        .child(if done { "已完成" } else { "进行中" }),
                );
        }

        row = row
            .child(
                // 我的一天快捷钮（今日已加入时实心高亮；Tauri 行尾同入口）。
                widgets::icon_button(
                    &p,
                    ("myday-task", id as usize),
                    icons::SUNRISE,
                    24.,
                    my_day_today,
                )
                .flex_shrink_0()
                .when(my_day_today, |style| {
                    style.text_color(Hsla::from(rgb(state::MY_DAY_COLOR)))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.toggle_my_day(id, my_day_today, cx)
                })),
            )
            .child(
                widgets::icon_button(&p, ("fav-task", id as usize), icons::STAR, 24., favorite)
                    .flex_shrink_0()
                    .when(favorite, |style| {
                        style.text_color(Hsla::from(rgb(FAVORITE_COLOR)))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_favorite(id, !favorite, cx)
                    })),
            )
            .when(self.prefs.sort_key == SortKey::Manual, {
                let drag_entity = drag_entity.clone();
                let title = task.title.clone();
                move |row| {
                    let hover_entity = drag_entity.clone();
                    let drop_entity = drag_entity.clone();
                    row.on_drag(
                        ListDrag {
                            task_id: id,
                            title: title.clone(),
                        },
                        move |drag, _, _, cx| {
                            let title = drag.title.clone();
                            cx.new(move |_| CalendarDragPreview { title })
                        },
                    )
                    .drag_over::<ListDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drag_move::<ListDrag>(
                        move |event: &DragMoveEvent<ListDrag>, _window, cx| {
                            let middle = event.bounds.origin.y + event.bounds.size.height / 2.0;
                            let above = event.event.position.y < middle;
                            let hover = Some((id, above));
                            hover_entity.update(cx, |this, cx| {
                                if this.drag_hover != hover {
                                    this.drag_hover = hover;
                                    cx.notify();
                                }
                            });
                        },
                    )
                    .on_drop(move |drag: &ListDrag, _window, cx| {
                        let dragged = drag.task_id;
                        drop_entity.update(cx, |this, cx| {
                            let above = this
                                .drag_hover
                                .filter(|(hover_id, _)| *hover_id == id)
                                .map(|(_, above)| above)
                                .unwrap_or(true);
                            this.drag_hover = None;
                            this.drop_task_row(dragged, id, above, cx);
                        });
                    })
                }
            });
        let row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_task_menu(id, event.position, window, cx);
                cx.stop_propagation();
            }),
        );
        // R4：拖拽插入线（上/下半区各贴对应边）。
        let row = if let Some((_, above)) = self.drag_hover.filter(|(hover_id, _)| *hover_id == id)
        {
            row.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(2.))
                    .bg(p.accent)
                    .when(above, |style| style.top(px(-1.)))
                    .when(!above, |style| style.bottom(px(-1.))),
            )
        } else {
            row
        };
        // R4 FLIP：落位后的行从旧位置滑回。用 vendor 的视觉变换（只移动绘制，
        // 布局与命中测试留在新位置），不再是 top 偏移的重排近似；220ms 收敛到 0。
        if layout == TableLayout::List {
            let now = std::time::Instant::now();
            let offset = self.flip.offset(&id.to_string(), now);
            if offset.abs() > 0.01 {
                let key = self
                    .flip_generation
                    .wrapping_mul(1_000_003)
                    .wrapping_add(id as u64);
                return row
                    .with_animation(
                        ("flip-settle", key),
                        Animation::new(motion::duration(std::time::Duration::from_millis(220)))
                            .with_easing(motion::ease_out()),
                        move |row, progress| {
                            row.paint_transform(gpui_kit::LiveTransformValue {
                                offset: point(px(0.), px(offset * (1.0 - progress))),
                                ..Default::default()
                            })
                        },
                    )
                    .into_any_element();
            }
        }
        row.into_any_element()
    }

    // ───────────────────────────── 渲染：看板 / 日历 / 矩阵 ─────────────────────────────

    /// 每列最多渲染的卡片数（React 看板 `BOARD_PAGE_LIMIT = 60`）。
    const KANBAN_PAGE_LIMIT: usize = 60;

    /// 看板：五档分组（按项目 / 状态 / 优先级 / 标签 / 截止日期）。
    ///
    /// 分列定义与任务归属键全部取自 `crate::kanban_group` 纯函数——与 React
    /// `shared/kanban-group.ts` 同一口径（空列保留、脏值回落、多标签取最小 id）。
    /// 列内顺序沿用父层已排序序（`visible_tasks` 已按工具栏排序档排过），
    /// 与 React「本视图不再 position 重排」一致，避免截止/优先级档在看板失效。
    /// 看板跨列拖拽：按当前分组维度改写归属字段（与 React `moveAcross` 同口径）。
    ///
    /// - project：写 project_id（未分组列显式清空）；
    /// - status：写 status，done 列同时置 done/done_at；
    /// - priority：写 priority；
    /// - due：写桶代表时刻（18:00，各桶恒落自家桶）；
    /// - label：换主标签（解挂源、挂目标；其余标签不动）。
    ///
    /// A3：卡片级落点（Tauri 看板同口径）。
    ///
    /// 同列：仅 manual 排序档写 position 中值（落在目标卡上/下方）；
    /// 异列：改归属并同时插到目标位置。
    #[allow(clippy::too_many_arguments)]
    fn kanban_card_drop(
        &mut self,
        dragged: i64,
        group_by: kanban_group::GroupBy,
        from_column: String,
        target: i64,
        to_column: String,
        target_pos: f64,
        prev_pos: Option<f64>,
        next_pos: Option<f64>,
        above: bool,
        cx: &mut Context<Self>,
    ) {
        if dragged == target || group_by != self.prefs.kanban_group {
            return;
        }
        let position = if above {
            logic::midpoint(prev_pos, Some(target_pos))
        } else {
            logic::midpoint(Some(target_pos), next_pos)
        };
        if from_column != to_column {
            // 异列：改归属后按目标位置插入（非 manual 档也允许改归属）。
            self.kanban_move_task(dragged, to_column, group_by, Some(position), cx);
            return;
        }
        if self.prefs.sort_key != SortKey::Manual {
            self.push_toast(
                "列内顺序由当前排序档决定".to_string(),
                crate::ui::toast::ToastKind::Info,
                cx,
            );
            return;
        }
        // 同列 manual：先乐观改 position，再写库并 reload 收敛。
        let optimistic = orbit_core::models::business::TodoTaskUpdateInput {
            position: Some(position),
            ..service::empty_task_update()
        };
        self.apply_task_update_optimistic(dragged, &optimistic, cx);
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let patch = serde_json::json!({ "position": position });
            let result = handle
                .spawn(async move { service::update_task_patch(&pool, dragged, patch).await })
                .await;
            this.update(cx, |this, cx| {
                if let Err(error) = result.unwrap_or_else(|error| Err(error.to_string())) {
                    this.notice = Some(format!("移动失败：{error}").into());
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn kanban_move_task(
        &mut self,
        task_id: i64,
        to_key: String,
        group_by: kanban_group::GroupBy,
        position: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        use kanban_group::GroupBy;
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        let now = self.now_ms();
        let today_zero = date_utils::start_of_day(now);
        let from_label = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.task_primary_label.get(&task_id).copied());
        let to_label = to_key
            .strip_prefix("label:")
            .filter(|suffix| *suffix != "none")
            .and_then(|suffix| suffix.parse::<i64>().ok());
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let result = match group_by {
                        GroupBy::Project => {
                            let project_id = to_key
                                .strip_prefix("project:")
                                .filter(|suffix| *suffix != "none")
                                .and_then(|suffix| suffix.parse::<i64>().ok());
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    project_id: Some(project_id),
                                    position,
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Status => {
                            let status = to_key
                                .strip_prefix("status:")
                                .unwrap_or("pending")
                                .to_string();
                            if status == "done" {
                                // 拖入「已完成」列必须走完成引擎（重复任务滚下一期）。
                                orbit_core::api::todo_api::complete_todo_task(&pool, task_id)
                                    .await
                                    .map(|_| ())
                                    .map_err(|error| error.to_string())
                            } else {
                                business_api::update_todo_task(
                                    &pool,
                                    task_id,
                                    &TodoTaskUpdateInput {
                                        status: Some(status),
                                        done: Some(0),
                                        done_at: Some(None),
                                        position,
                                        ..service::empty_task_update()
                                    },
                                )
                                .await
                                .map(|_| ())
                                .map_err(|error| error.to_string())
                            }
                        }
                        GroupBy::Priority => {
                            let priority = to_key
                                .strip_prefix("priority:")
                                .and_then(|suffix| suffix.parse::<i32>().ok())
                                .unwrap_or(0)
                                .clamp(0, 5);
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    priority: Some(priority),
                                    position,
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Due => {
                            let due = match to_key.strip_prefix("due:").unwrap_or("none") {
                                "overdue" => Some(today_zero - DAY_MS + 18 * 3_600_000),
                                "today" => Some(today_zero + 18 * 3_600_000),
                                "week" => Some(today_zero + 3 * DAY_MS + 18 * 3_600_000),
                                "later" => Some(today_zero + 14 * DAY_MS + 18 * 3_600_000),
                                _ => None,
                            };
                            business_api::update_todo_task(
                                &pool,
                                task_id,
                                &TodoTaskUpdateInput {
                                    due_date: Some(due),
                                    ..service::empty_task_update()
                                },
                            )
                            .await
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                        }
                        GroupBy::Label => {
                            if from_label != to_label {
                                if let Some(from_id) = from_label {
                                    let links = business_api::list_todo_task_labels(
                                        &pool,
                                        &orbit_core::models::business::ListFilter {
                                            page: 1,
                                            page_size: 1000,
                                            ..Default::default()
                                        },
                                    )
                                    .await
                                    .unwrap_or_default();
                                    if let Some(link) = links.iter().find(|link| {
                                        link.task_id == task_id
                                            && link.label_id == from_id
                                            && link.is_deleted == 0
                                    }) {
                                        let _ =
                                            business_api::delete_todo_task_label(&pool, link.id)
                                                .await;
                                    }
                                }
                                if let Some(to_id) = to_label {
                                    business_api::create_todo_task_label(
                                        &pool,
                                        &TodoTaskLabelCreateInput {
                                            task_id,
                                            label_id: to_id,
                                        },
                                    )
                                    .await
                                    .map(|_| ())
                                    .map_err(|error| error.to_string())?;
                                }
                            }
                            Ok(())
                        }
                    };
                    if result.is_ok()
                        && let Some(position) = position
                    {
                        // Due/Label 分支的归属写与落位同一轮完成，只 reload 一次。
                        business_api::update_todo_task(
                            &pool,
                            task_id,
                            &TodoTaskUpdateInput {
                                position: Some(position),
                                ..service::empty_task_update()
                            },
                        )
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())?;
                    }
                    result
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.notice = Some(format!("移动任务失败：{error}").into());
                }
                this.reload(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn kanban_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let tasks = self.visible_tasks_shared();
        // 视图级空态：无任务时不再铺空列（Tauri 看板同口径）。
        if tasks.is_empty() {
            return widgets::card(&p)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(self.card_header(&p, cx, Vec::new()))
                .child(widgets::empty_state(
                    &p,
                    icons::KANBAN,
                    "还没有任务",
                    "创建任务或调整筛选后，在这里按分组查看",
                ))
                .into_any_element();
        }
        let group_by = self.prefs.kanban_group;
        let today_zero = date_utils::start_of_day(self.now_ms());
        let week_end = today_zero + 7 * DAY_MS;

        let empty_projects: Vec<TodoProject> = Vec::new();
        let projects: &[TodoProject] = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.as_slice())
            .unwrap_or(&empty_projects);
        let empty_task_label = HashMap::new();
        let task_label = self
            .snapshot
            .as_ref()
            .map(|snapshot| &snapshot.task_primary_label)
            .unwrap_or(&empty_task_label);

        // P7：分桶与列定义只在视图任务换代 / 分组档 / 日界变化时重算（持有 Rc
        // 防地址复用）；标签/项目映射也只在换代时构建，不再每帧克隆。
        {
            let mut cache = self.kanban_cache.borrow_mut();
            let stale = !cache.as_ref().is_some_and(|cached| {
                std::rc::Rc::ptr_eq(&cached.tasks, &tasks)
                    && cached.group_by == group_by
                    && cached.today_zero == today_zero
            });
            if stale {
                let labels: HashMap<i64, (String, String)> = self
                    .snapshot
                    .as_ref()
                    .map(|snapshot| {
                        snapshot
                            .labels
                            .iter()
                            .map(|label| (label.id, (label.title.clone(), label.hex_color.clone())))
                            .collect()
                    })
                    .unwrap_or_default();
                // P5 审计：按项目分组用 id 集 O(1) 判定，避免 N×P 线性扫描。
                let project_ids: std::collections::HashSet<i64> =
                    projects.iter().map(|project| project.id).collect();
                let context = kanban_group::GroupContext {
                    projects,
                    project_ids: &project_ids,
                    task_label,
                    labels: &labels,
                    today_zero,
                    week_end,
                };
                let defs = kanban_group::columns(group_by, &context);
                let label_chips: HashMap<i64, (SharedString, Hsla)> = self
                    .snapshot
                    .as_ref()
                    .map(|snapshot| {
                        snapshot
                            .labels
                            .iter()
                            .map(|label| {
                                (
                                    label.id,
                                    (
                                        SharedString::from(label.title.clone()),
                                        crate::theme::project_color(&label.hex_color),
                                    ),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
                for (index, task) in tasks.iter().enumerate() {
                    let key = kanban_group::task_column_key(task, group_by, &context);
                    buckets.entry(key).or_default().push(index);
                }
                *cache = Some(KanbanCache {
                    tasks: tasks.clone(),
                    group_by,
                    today_zero,
                    buckets,
                    columns: std::rc::Rc::new(defs),
                    label_chips,
                });
            }
        }
        let kanban_cache = self.kanban_cache.borrow();
        let kanban_cache = kanban_cache.as_ref().expect("看板分桶缓存已建立");
        let defs = kanban_cache.columns.clone();

        let now = self.now_ms();
        let mut columns: Vec<AnyElement> = Vec::new();
        for (column_index, def) in defs.iter().enumerate() {
            let card_column = def.key.clone();
            let items = kanban_cache
                .buckets
                .get(&def.key)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            // 看板不虚拟化（列内自由滚动），全量卡片在万级数据下会打满 CPU；
            // 与 React 看板同口径只渲染每列前 60 条，剩余数量在列头标出。
            let shown = items.len().min(Self::KANBAN_PAGE_LIMIT);
            let cards: Vec<AnyElement> = items
                .iter()
                .take(shown)
                .enumerate()
                .map(|(card_index, item_index)| {
                    let task = &tasks[*item_index];
                    let id = task.id;
                    let done = task.done != 0;
                    // A8：多选态（与列表/表格同口径）：卡片换多选框、选中底色、左缘优先级条。
                    let multi = !self.selected_ids.is_empty();
                    let selected = self.selected_ids.contains(&id);
                    let priority = task.priority;
                    let target_pos = task.position;
                    let prev_pos = card_index
                        .checked_sub(1)
                        .and_then(|index| items.get(index))
                        .map(|index| tasks[*index].position);
                    let next_pos = items
                        .get(card_index + 1)
                        .map(|index| tasks[*index].position);
                    let drop_column = card_column.clone();
                    let favorite = task.is_favorite != 0;
                    let due = task.due_date;
                    let overdue = !done && due.is_some_and(|due| due < now);
                    let percent = task.percent_done;
                    let reminder = self
                        .snapshot
                        .as_ref()
                        .is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
                    let chips: Vec<(SharedString, Hsla)> = self
                        .snapshot
                        .as_ref()
                        .and_then(|snapshot| snapshot.task_label_index.get(&id))
                        .map(|ids| {
                            ids.iter()
                                .filter_map(|label_id| kanban_cache.label_chips.get(label_id))
                                .take(2)
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut card = div()
                        .id(("kanban-card", id as usize))
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(10.))
                        .rounded(px(RADIUS_CARD))
                        .border_1()
                        .border_color(if selected { p.accent } else { p.stroke })
                        .bg(if selected { p.accent_soft() } else { p.card() })
                        .cursor_pointer()
                        .hover(move |style| {
                            style.border_color(if selected { p.accent } else { p.stroke_strong })
                        })
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            let (shift, control) = match event {
                                ClickEvent::Mouse(click) => {
                                    (click.down.modifiers.shift, click.down.modifiers.control)
                                }
                                _ => (false, false),
                            };
                            this.cursor = Some(id);
                            if shift {
                                this.select_range(id, cx);
                            } else if control || !this.selected_ids.is_empty() {
                                this.toggle_selected(id, cx);
                                this.sync_views(cx);
                            } else {
                                this.select_task(id, window, cx);
                            }
                            cx.notify();
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                this.open_task_menu(id, event.position, window, cx);
                                cx.stop_propagation();
                            }),
                        )
                        .on_drag(
                            KanbanDrag {
                                task_id: id,
                                title: task.title.clone(),
                                group_by,
                                column: card_column.clone(),
                            },
                            move |drag, _, _, cx| {
                                let title = drag.title.clone();
                                cx.new(move |_| CalendarDragPreview { title })
                            },
                        )
                        .drag_over::<KanbanDrag>(move |style, drag, _, _| {
                            if drag.task_id == id {
                                style
                            } else {
                                style.border_color(p.accent)
                            }
                        })
                        .on_drag_move::<KanbanDrag>(cx.listener(
                            move |this, event: &DragMoveEvent<KanbanDrag>, _window, cx| {
                                if event.drag(cx).task_id == id {
                                    return;
                                }
                                let middle = event.bounds.origin.y + event.bounds.size.height / 2.;
                                let above = event.event.position.y < middle;
                                if this.kanban_drop_hint != Some((id, above)) {
                                    this.kanban_drop_hint = Some((id, above));
                                    cx.notify();
                                }
                            },
                        ))
                        .on_drop(cx.listener(move |this, drag: &KanbanDrag, _window, cx| {
                            let above = this
                                .kanban_drop_hint
                                .filter(|(target, _)| *target == id)
                                .map(|(_, above)| above)
                                .unwrap_or(true);
                            this.kanban_drop_hint = None;
                            this.kanban_card_drop(
                                drag.task_id,
                                drag.group_by,
                                drag.column.clone(),
                                id,
                                drop_column.clone(),
                                target_pos,
                                prev_pos,
                                next_pos,
                                above,
                                cx,
                            );
                        }));
                    // A8：多选态左缘优先级条（Tauri 仅多选态显示）。
                    if multi {
                        card = card.child(
                            div()
                                .absolute()
                                .left(px(0.))
                                .top(px(6.))
                                .bottom(px(6.))
                                .w(px(3.))
                                .rounded(px(RADIUS_PILL))
                                .bg(crate::theme::priority_color(priority)),
                        );
                    }
                    let check = if multi {
                        div()
                            .id(("kanban-check", id as usize))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(if selected {
                                p.accent
                            } else {
                                p.muted.opacity(0.35)
                            })
                            .cursor_pointer()
                            .when(selected, |style| {
                                style.bg(p.accent).child(
                                    widgets::glyph("icons/check.svg", 12.).text_color(p.on_accent),
                                )
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.toggle_selected(id, cx);
                                this.sync_views(cx);
                                cx.notify();
                            }))
                    } else {
                        div()
                            .id(("kanban-check", id as usize))
                            .child(widgets::checkbox(&p, done, p.accent))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.toggle_task(id, done, cx)
                            }))
                    };
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(check)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .when(done, |style| style.line_through().text_color(p.faint))
                                    .child(task.title.clone()),
                            )
                            .when(favorite, |row| {
                                row.child(widgets::icon(
                                    widgets::icons::STAR,
                                    13.,
                                    Hsla::from(gpui_kit::rgb(0xf5b83d)),
                                ))
                            }),
                    );
                    // A2: card meta line (Tauri kanban parity): labels left,
                    // percent/reminder/due right group pinned to bottom-right.
                    if !chips.is_empty() || percent > 0. || reminder || due.is_some() {
                        let mut meta = div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted);
                        if !chips.is_empty() {
                            let mut chip_row = div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .gap(px(4.))
                                .min_w_0()
                                .overflow_hidden();
                            for (title, color) in chips {
                                chip_row = chip_row.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .min_w_0()
                                        .child(div().size(px(6.)).rounded_full().bg(color))
                                        .child(div().truncate().text_color(p.muted).child(title)),
                                );
                            }
                            meta = meta.child(chip_row);
                        }
                        let mut right = div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(6.))
                            .ml_auto();
                        if percent > 0. {
                            right = right.child(format!("{:.0}%", percent));
                        }
                        if reminder {
                            right = right.child(widgets::icon("icons/bell.svg", 11., p.muted));
                        }
                        if let Some(due) = due {
                            let color = if overdue { p.danger } else { p.muted };
                            let mut chip = div()
                                .flex()
                                .items_center()
                                .flex_shrink_0()
                                .gap(px(3.))
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(RADIUS))
                                .text_size(crate::theme::font(11.))
                                .text_color(color);
                            if overdue {
                                chip = chip.bg(p.danger.opacity(0.1));
                            }
                            chip = chip
                                .child(widgets::icon(widgets::icons::CALENDAR, 11., color))
                                .child(date_utils::format_mm_dd(due));
                            right = right.child(chip);
                        }
                        card = card.child(meta.child(right));
                    }
                    card.into_any_element()
                })
                .collect();

            let header = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .size(px(7.))
                        .rounded(px(RADIUS_PILL))
                        .bg(Hsla::from(rgb(def.color))),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(def.title.clone()),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .text_color(p.faint)
                        .child(if shown < items.len() {
                            format!("{shown} / {}", items.len())
                        } else {
                            items.len().to_string()
                        }),
                );

            columns.push(
                div()
                    .w(px(248.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(header)
                    .child({
                        let column_key = def.key.clone();
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .min_h(px(80.))
                            .rounded(px(RADIUS_CARD))
                            .drag_over::<KanbanDrag>(move |style, _, _, _| {
                                style.bg(p.accent_soft())
                            })
                            .on_drop(cx.listener(move |this, drag: &KanbanDrag, _window, cx| {
                                if drag.group_by == group_by {
                                    this.kanban_move_task(
                                        drag.task_id,
                                        column_key.clone(),
                                        group_by,
                                        None,
                                        cx,
                                    );
                                }
                            }))
                            .children(cards)
                            // 列满 60 条：给出与 Tauri 看板一致的出口（剩余条目在列表视图全量可见）。
                            // A7：能映射到工具栏筛选的分组档带上条件。
                            .when(shown < items.len(), |column| {
                                let hidden = items.len() - shown;
                                let more_priority = if group_by == kanban_group::GroupBy::Priority {
                                    def.key
                                        .strip_prefix("priority:")
                                        .and_then(|suffix| suffix.parse::<i32>().ok())
                                        .map(|value| value.clamp(0, 5))
                                } else {
                                    None
                                };
                                let more_status = if group_by == kanban_group::GroupBy::Status {
                                    match def.key.as_str() {
                                        "status:pending" => 1u8,
                                        "status:doing" => 2,
                                        "status:done" => 4,
                                        _ => 0,
                                    }
                                } else {
                                    0
                                };
                                column.child(
                                    div()
                                        .id(("kanban-more", column_index))
                                        .px(px(8.))
                                        .py(px(6.))
                                        .rounded(px(RADIUS))
                                        .text_size(crate::theme::font(FONT_CAPTION))
                                        .text_color(p.accent)
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(p.hover))
                                        .child(format!("还有 {hidden} 条 · 在列表查看"))
                                        .on_click(cx.listener(
                                            move |this, _: &ClickEvent, _window, cx| {
                                                if let Some(priority) = more_priority {
                                                    this.priority_filter = Some(priority);
                                                }
                                                if more_status != 0 {
                                                    this.status_filter = more_status;
                                                }
                                                this.prefs.view_mode = ViewMode::List;
                                                this.prefs.save();
                                                this.sync_views(cx);
                                                cx.notify();
                                            },
                                        )),
                                )
                            })
                    })
                    .into_any_element(),
            );
        }

        let extra: Vec<AnyElement> = vec![
            widgets::button_with_icon(
                &p,
                "kanban-group",
                group_by.label(),
                icons::KANBAN,
                ButtonKind::Ghost,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    let current = this.prefs.kanban_group;
                    let app = cx.entity().downgrade();
                    let items: Vec<OrbitMenuItem> = kanban_group::GroupBy::ALL
                        .into_iter()
                        .map(|group| {
                            let app = app.clone();
                            OrbitMenuItem::new(group.label())
                                .checked(group == current)
                                .on_click(move |_window, cx| {
                                    let _ = app.update(cx, |this, cx| {
                                        this.prefs.kanban_group = group;
                                        this.prefs.save();
                                        cx.notify();
                                    });
                                })
                        })
                        .collect();
                    this.open_menu_at(MenuAnchor::Point(event.position), items, window, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element(),
        ];

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.card_header(&p, cx, extra))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .p(px(12.))
                    .flex_1()
                    .min_h_0()
                    .id("kanban-scroll")
                    .overflow_x_scroll()
                    .children(columns),
            )
            .into_any_element()
    }

    /// 日历入口：按密度档分派到月 / 周 / 时间轴 / 年 / 议程。
    fn calendar_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let card = match self.calendar_sub_mode {
            CalendarSubMode::Month => self.calendar_month_card(p, cx),
            CalendarSubMode::Week => self.calendar_week_card(p, cx),
            CalendarSubMode::Timeline => self.calendar_timeline_card(p, cx),
            CalendarSubMode::Year => self.calendar_year_card(p, cx),
            CalendarSubMode::Agenda => self.calendar_agenda_card(p, cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_MD))
            .child(self.calendar_quick_add(p, cx))
            .child(card)
            .into_any_element()
    }

    /// 日历密度切换条（月/周/时间轴/年/议程）。
    /// 手动更新节假日（Tauri 日历设置同入口；成功后 reload 刷新休/班标记）。
    fn update_holidays_now(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.db.clone() else {
            return;
        };
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    orbit_core::api::holiday_api::update_holidays(&pool)
                        .await
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                })
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result);
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.push_toast(
                            "节假日已更新".to_string(),
                            crate::ui::toast::ToastKind::Success,
                            cx,
                        );
                        this.reload(cx);
                    }
                    Err(error) => this.push_toast(
                        format!("节假日更新失败：{error}"),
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

    fn calendar_mode_bar(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut bar = div()
            .flex()
            .items_center()
            .h(px(26.))
            .rounded(px(theme::RADIUS_SM))
            .border_1()
            .border_color(p.stroke)
            .overflow_hidden();
        for mode in CalendarSubMode::ALL {
            let active = mode == self.calendar_sub_mode;
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("cal-mode-{}", mode.label())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .px(px(10.))
                    .cursor_pointer()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.on_accent } else { p.muted })
                    .bg(if active { p.accent } else { p.card() })
                    .child(mode.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_sub_mode = mode;
                        if mode == CalendarSubMode::Timeline {
                            this.scroll_timeline_to_initial(cx);
                        }
                        cx.notify();
                    })),
            );
        }
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(bar)
            // A24：时间轴按块起点语义渲染，不提供按截止/按开始切换（Tauri 同口径）。
            .when(self.calendar_sub_mode != CalendarSubMode::Timeline, |row| {
                row.child(self.calendar_date_field_toggle(p, cx))
            })
            .child(
                widgets::button(p, "cal-holiday-update", "更新节假日", ButtonKind::Ghost)
                    .h(px(26.))
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.update_holidays_now(cx)
                    })),
            )
            .into_any_element()
    }

    /// 日历「按截止 / 按开始」二档切换（Tauri `CalendarDateFieldToggle` 同语义）。
    fn calendar_date_field_toggle(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut toggle = div()
            .flex()
            .items_center()
            .h(px(26.))
            .rounded(px(theme::RADIUS_SM))
            .border_1()
            .border_color(p.stroke)
            .overflow_hidden();
        for field in [CalendarDateField::Due, CalendarDateField::Start] {
            let active = field == self.calendar_date_field;
            toggle = toggle.child(
                div()
                    .id(SharedString::from(format!("cal-field-{}", field.key())))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .px(px(10.))
                    .cursor_pointer()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.accent } else { p.muted })
                    .bg(if active { p.accent_soft() } else { p.card() })
                    .child(field.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.set_calendar_date_field(field, cx);
                    })),
            );
        }
        toggle.into_any_element()
    }

    /// 切换日历口径并落盘（Tauri 用 localStorage；GPUI 统一 settings.json）。
    fn set_calendar_date_field(&mut self, field: CalendarDateField, cx: &mut Context<Self>) {
        if self.calendar_date_field == field {
            return;
        }
        self.calendar_date_field = field;
        let mut settings = settings::load();
        settings.calendar_date_field = field.key().to_string();
        settings::save_debounced(&settings);
        cx.notify();
    }

    /// 建立/复用日历按日索引（P2）：视图任务 Rc 或日期口径变化才重扫。
    fn ensure_calendar_index(&self, tasks: &std::rc::Rc<Vec<TodoTaskListItem>>) {
        let mut cache = self.calendar_index.borrow_mut();
        let stale = !cache.as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.tasks, tasks) && cached.field == self.calendar_date_field
        });
        if stale {
            let mut by_day: HashMap<String, Vec<usize>> = HashMap::new();
            for (index, task) in tasks.iter().enumerate() {
                if let Some(date) = calendar_task_date(task, self.calendar_date_field) {
                    by_day
                        .entry(date_utils::day_key(date))
                        .or_default()
                        .push(index);
                }
            }
            *cache = Some(CalendarIndex {
                tasks: tasks.clone(),
                field: self.calendar_date_field,
                by_day,
            });
        }
    }

    fn calendar_month_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let month = self.calendar_month;
        let today = date_utils::start_of_day(self.now_ms());
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let by_day = &calendar_index.by_day;

        let first = Local
            .timestamp_millis_opt(month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let offset = first.weekday().num_days_from_monday() as i64;
        let grid_start = month - offset * DAY_MS;
        let month_prefix = format!("{}-{:02}", first.year(), first.month());
        let month_count: usize = by_day
            .iter()
            .filter(|(key, _)| key.starts_with(&month_prefix))
            .map(|(_, tasks)| tasks.len())
            .sum();
        let mut cells: Vec<AnyElement> = Vec::new();
        for index in 0..42 {
            let day = grid_start + index as i64 * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let in_month = dt.month() == first.month() && dt.year() == first.year();
            let key = date_utils::day_key(day);
            let day_tasks = by_day.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let selected = self.calendar_day == Some(day);
            let is_today = day == today;
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt);

            let holiday = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.holidays.get(&key))
                .cloned();
            let mut chips: Vec<AnyElement> = Vec::new();
            if let Some((is_holiday, name)) = &holiday {
                chips.push(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(10.))
                        .text_color(if *is_holiday { p.danger } else { p.muted })
                        .child(format!(
                            "{}·{}",
                            if *is_holiday { "休" } else { "班" },
                            name
                        ))
                        .into_any_element(),
                );
            }
            for task_index in day_tasks.iter().take(3) {
                let task = &tasks[*task_index];
                chips.push(self.calendar_chip(task.id, &task.title, task.done != 0, &p, cx));
            }
            if day_tasks.len() > 3 {
                chips.push(
                    div()
                        .id(("cal-more", index as usize))
                        .text_size(crate::theme::font(10.))
                        .text_color(p.faint)
                        .cursor_pointer()
                        .hover(move |style| style.text_color(p.accent))
                        .child(format!("+{} 展开", day_tasks.len() - 3))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                            this.calendar_day = Some(day_id);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }

            cells.push(
                div()
                    .id(("cal-day", index as usize))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .h(px(84.))
                    .p(px(6.))
                    .border_1()
                    .border_color(if selected { p.accent } else { p.stroke })
                    .bg(if selected { p.accent_soft() } else { p.card() })
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(crate::theme::font(FONT_TINY))
                                            .font_weight(if is_today {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                crate::theme::body_weight()
                                            })
                                            .text_color(if is_today {
                                                p.accent
                                            } else if in_month {
                                                p.ink
                                            } else {
                                                p.faint
                                            })
                                            .child(dt.day().to_string()),
                                    )
                                    .when_some(lunar_label, |row, label| {
                                        row.child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(crate::theme::font(9.))
                                                .text_color(if is_today {
                                                    p.accent
                                                } else {
                                                    p.faint
                                                })
                                                .child(label),
                                        )
                                    }),
                            )
                            .child(if day_tasks.is_empty() {
                                div()
                            } else {
                                div()
                                    .text_size(crate::theme::font(10.))
                                    .text_color(p.faint)
                                    .child(day_tasks.len().to_string())
                            }),
                    )
                    .children(chips)
                    .into_any_element(),
            );
        }

        let month_label = format!("{} 年 {} 月", first.year(), first.month());
        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(self.calendar_mode_bar(&p, cx))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(month_label),
            )
            .child(widgets::count_pill(&p, month_count.to_string()))
            .child(div().flex_1())
            .child(
                widgets::icon_button(&p, "cal-prev", "icons/chevron-left.svg", 28., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = shift_month(this.calendar_month, -1);
                        cx.notify();
                    })),
            )
            .child(
                widgets::button(&p, "cal-today", "今天", ButtonKind::Ghost).on_click(cx.listener(
                    move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = month_start(today);
                        this.calendar_day = Some(today);
                        cx.notify();
                    },
                )),
            )
            .child(
                widgets::icon_button(&p, "cal-next", "icons/chevron-right.svg", 28., false)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.calendar_month = shift_month(this.calendar_month, 1);
                        cx.notify();
                    })),
            );

        let mut weekdays = div().flex().h(px(24.)).px(px(2.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        let mut grid = div().flex().flex_col().gap(px(2.));
        let mut cells = cells.into_iter();
        for _ in 0..6 {
            let mut week = div().flex().gap(px(2.));
            for _ in 0..7 {
                if let Some(cell) = cells.next() {
                    week = week.child(div().flex_1().child(cell));
                }
            }
            grid = grid.child(week);
        }

        let month_card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(weekdays)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("calendar-scroll")
                    .overflow_y_scroll()
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                        let delta = match event.delta {
                            ScrollDelta::Pixels(point) => f32::from(point.y),
                            ScrollDelta::Lines(point) => point.y,
                            // vendor 补丁新增：滚动一整屏的滚轮（WHEEL_PAGESCROLL）。
                            ScrollDelta::Pages(point) => point.y,
                        };
                        if delta.abs() < 0.5 {
                            return;
                        }
                        this.calendar_month =
                            shift_month(this.calendar_month, if delta > 0. { 1 } else { -1 });
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .p(px(12.))
                    .child(grid),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(month_card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }

    /// 日历任务小条（可拖拽；月/周格内共用）。
    fn calendar_chip(
        &self,
        task_id: i64,
        title: &str,
        done: bool,
        p: &Palette,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = title.to_string();
        div()
            .id(("cal-chip", task_id as usize))
            .truncate()
            .text_size(crate::theme::font(10.))
            .text_color(if done { p.faint } else { p.ink })
            .child(format!("· {title}"))
            .on_drag(
                CalendarDrag {
                    task_id,
                    title: title.clone(),
                },
                move |drag, _, _, cx| {
                    let title = drag.title.clone();
                    cx.new(move |_| CalendarDragPreview { title })
                },
            )
            .into_any_element()
    }

    /// 日历工具栏（密度条 + 标题 + 计数 + 上/今天/下）。
    #[allow(clippy::too_many_arguments)]
    fn calendar_nav_header<P, T, N>(
        &self,
        p: &Palette,
        title: String,
        count: usize,
        prev: P,
        today: T,
        next: N,
        cx: &mut Context<Self>,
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
            .child(self.calendar_mode_bar(p, cx))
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

    /// 周档：7 列日格（周一起始），格内任务可拖拽改期。
    fn calendar_week_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let today = date_utils::start_of_day(self.now_ms());
        let selected_day = self.calendar_day.unwrap_or(today);
        let week_start = date_utils::start_of_week(selected_day);
        let week_end = week_start + 6 * DAY_MS;
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let by_day = &calendar_index.by_day;

        let title = date_utils::week_range_label(week_start, week_end);
        let week_count: usize = (0..7)
            .map(|index| {
                by_day
                    .get(&date_utils::day_key(week_start + index * DAY_MS))
                    .map_or(0, Vec::len)
            })
            .sum();
        let header = self.calendar_nav_header(
            &p,
            title,
            week_count,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_day = Some(
                    this.calendar_day
                        .unwrap_or_else(|| date_utils::start_of_day(this.now_ms()))
                        - 7 * DAY_MS,
                );
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_day = Some(today);
                this.calendar_month = month_start(today);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_day = Some(
                    this.calendar_day
                        .unwrap_or_else(|| date_utils::start_of_day(this.now_ms()))
                        + 7 * DAY_MS,
                );
                cx.notify();
            }),
            cx,
        );

        let mut weekdays = div().flex().h(px(24.));
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            weekdays = weekdays.child(
                div()
                    .flex_1()
                    .px(px(6.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(label),
            );
        }

        let mut columns = div().flex().gap(px(2.)).flex_1().min_h_0();
        for index in 0..7 {
            let day = week_start + index * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let key = date_utils::day_key(day);
            let day_tasks = by_day.get(&key).map(Vec::as_slice).unwrap_or(&[]);
            let holiday = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.holidays.get(&key))
                .cloned();
            let is_today = day == today;
            let selected = self.calendar_day == Some(day);
            let day_id = day;
            let lunar_label = crate::lunar::day_sub_label(dt);

            let mut chips = div().flex().flex_col().gap(px(2.)).px(px(4.));
            if let Some((is_holiday, name)) = &holiday {
                chips = chips.child(
                    div()
                        .truncate()
                        .text_size(crate::theme::font(10.))
                        .text_color(if *is_holiday { p.danger } else { p.muted })
                        .child(format!(
                            "{}·{}",
                            if *is_holiday { "休" } else { "班" },
                            name
                        )),
                );
            }
            for task_index in day_tasks.iter().take(10) {
                let task = &tasks[*task_index];
                chips =
                    chips.child(self.calendar_chip(task.id, &task.title, task.done != 0, &p, cx));
            }
            if day_tasks.len() > 10 {
                chips = chips.child(
                    div()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.faint)
                        .child(format!("+{}", day_tasks.len() - 10)),
                );
            }

            columns = columns.child(
                div()
                    .id(("cal-week-day", index as usize))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .p(px(6.))
                    .border_1()
                    .border_color(if selected { p.accent } else { p.stroke })
                    .bg(if selected { p.accent_soft() } else { p.card() })
                    .cursor_pointer()
                    .drag_over::<CalendarDrag>(move |style, _, _, _| style.bg(p.accent_soft()))
                    .on_drop(cx.listener(move |this, drag: &CalendarDrag, _window, cx| {
                        this.drop_task_on_day(drag.task_id, day, cx);
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day_id);
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _event: &MouseDownEvent, window, cx| {
                            this.open_create_on_date(day_id, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(crate::theme::font(FONT_XS))
                                            .font_weight(if is_today {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                crate::theme::body_weight()
                                            })
                                            .text_color(if is_today { p.accent } else { p.ink })
                                            .child(format!("{} 日", dt.day())),
                                    )
                                    .when_some(lunar_label, |col, label| {
                                        col.child(
                                            div()
                                                .truncate()
                                                .text_size(crate::theme::font(9.))
                                                .text_color(p.faint)
                                                .child(label),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(10.))
                                    .text_color(p.faint)
                                    .child(day_tasks.len().to_string()),
                            ),
                    )
                    .child(chips),
            );
        }

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(weekdays)
            .child(
                div()
                    .id("week-scroll")
                    .flex_1()
                    .min_h_0()
                    .p(px(8.))
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                        let delta = match event.delta {
                            ScrollDelta::Pixels(point) => f32::from(point.y),
                            ScrollDelta::Lines(point) => point.y,
                            // vendor 补丁新增：滚动一整屏的滚轮（WHEEL_PAGESCROLL）。
                            ScrollDelta::Pages(point) => point.y,
                        };
                        if delta.abs() < 0.5 {
                            return;
                        }
                        let today = date_utils::start_of_day(this.now_ms());
                        let current = this.calendar_day.unwrap_or(today);
                        this.calendar_day =
                            Some(current + if delta > 0. { 7 } else { -7 } * DAY_MS);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(columns),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }

    /// 时间轴档（对标 React `TimelinePanel`）：N 天 × 24 小时网格（默认一周）。
    ///
    /// 任务按「显式 start 带时刻，否则带时刻的 due 向截止收拢」渲染为绝对定位块；
    /// 拖块体改起点/换日、拖底边改时长（15 分钟吸附），松手才落库——
    /// 纯几何口径在 [`logic::resolve_timeslot_move`] / [`logic::resolve_timeslot_resize`]。
    fn calendar_timeline_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        // 补帧定位的调度闸门：本代卡片已上屏才允许下一帧落位。
        self.timeline_rendered_gen
            .set(self.timeline_rendered_gen.get().wrapping_add(1));
        let today = date_utils::start_of_day(self.now_ms());
        let selected_day = self.calendar_day.unwrap_or(today);
        let day_count = self.calendar_span.max(1);
        let range_anchor = date_utils::start_of_week(selected_day);
        let range_end = range_anchor + (day_count - 1) * DAY_MS;

        let tasks = self.visible_tasks_shared();
        let by_day = self.timeline_by_day(&tasks, range_anchor, day_count);
        let timeline_count: usize = by_day.values().map(Vec::len).sum();
        let project_map = self.project_map_shared();

        let header = self.calendar_nav_header(
            &p,
            date_utils::week_range_label(range_anchor, range_end),
            timeline_count,
            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.shift_calendar_range(-7, cx);
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_day = Some(today);
                this.calendar_month = month_start(today);
                this.timeline_preview = None;
                this.timeline_drag_origin = None;
                cx.notify();
            }),
            cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.shift_calendar_range(7, cx);
            }),
            cx,
        );

        // 跨度档：日 / 三日 / 周 / 两周（对标 calendar-view 的 TIMELINE_SPANS）。
        let mut span_bar = div().flex().items_center().gap(px(4.));
        for (span, label) in [(1i64, "日"), (3, "三日"), (7, "周"), (14, "两周")] {
            let active = self.calendar_span == span;
            span_bar = span_bar.child(
                div()
                    .id(SharedString::from(format!("cal-span-{span}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(22.))
                    .px(px(9.))
                    .rounded(px(theme::RADIUS_SM))
                    .border_1()
                    .border_color(if active { p.accent } else { p.stroke })
                    .bg(if active { p.accent } else { p.card() })
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if active { p.on_accent } else { p.muted })
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_span = span;
                        this.timeline_preview = None;
                        this.timeline_drag_origin = None;
                        cx.notify();
                    })),
            );
        }
        let span_bar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(34.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("跨度"),
            )
            .child(span_bar);

        let now_minutes = Local
            .timestamp_millis_opt(self.now_ms())
            .single()
            .map(|dt| dt.hour() as f64 * 60.0 + dt.minute() as f64 + dt.second() as f64 / 60.0)
            .unwrap_or(0.0);
        let grid_height = 24.0 * logic::HOUR_PX;

        // P3：只构建与可视窗相交的刻度/网格/块（窗口外滚不到，构建了也白费）。
        let scroll_top = (-f32::from(self.timeline_scroll.offset().y)).max(0.);
        let viewport_h = f32::from(self.timeline_scroll.bounds().size.height);
        if viewport_h > 0.
            && !logic::timeline_window_covers(
                self.timeline_window.get(),
                scroll_top,
                viewport_h,
                grid_height,
            )
        {
            self.timeline_window.set(logic::timeline_visible_window(
                scroll_top,
                viewport_h,
                grid_height,
                logic::TIMELINE_WINDOW_BUFFER_PX,
            ));
        }
        let timeline_window = self.timeline_window.get();

        // 左侧刻度列：每整点一行，绝对定位到该小时高度处。
        let mut scale = div()
            .relative()
            .w(px(44.))
            .h(px(grid_height))
            .flex_shrink_0();
        for hour in 0..24 {
            let top = hour as f32 * logic::HOUR_PX;
            if !logic::time_block_intersects(top - 7., 14., timeline_window) {
                continue;
            }
            scale = scale.child(
                div()
                    .absolute()
                    .top(px(top - 7.))
                    .right(px(6.))
                    .text_size(crate::theme::font(10.))
                    .text_color(p.faint)
                    .child(format!("{hour:02}:00")),
            );
        }

        let mut day_header = div().flex().items_center().h(px(26.)).pl(px(44.));
        let mut columns = div()
            .relative()
            .flex()
            .flex_1()
            .h(px(grid_height))
            .min_w_0()
            .on_drag_move::<TimelineDrag>(cx.listener(
                move |this, event: &DragMoveEvent<TimelineDrag>, _window, cx| {
                    this.update_timeline_preview(event, range_anchor, day_count, cx);
                },
            ))
            .on_drop::<TimelineDrag>(cx.listener(|this, _drag: &TimelineDrag, _window, cx| {
                this.commit_timeline_drag(cx);
            }));

        for index in 0..day_count {
            let day = range_anchor + index * DAY_MS;
            let dt = Local
                .timestamp_millis_opt(day)
                .single()
                .unwrap_or_else(Local::now)
                .date_naive();
            let is_today = day == today;
            let weekday = ["一", "二", "三", "四", "五", "六", "日"]
                [dt.weekday().num_days_from_monday() as usize];
            day_header = day_header.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if is_today { p.accent } else { p.muted })
                    .child(format!("{} {}日", weekday, dt.day())),
            );

            let day_blocks: &[(TodoTaskListItem, logic::TaskTimeBlock)] =
                by_day.get(&day).map(Vec::as_slice).unwrap_or_default();
            let layouts: Vec<(f64, f64)> = day_blocks
                .iter()
                .map(|(_, block)| logic::layout_time_block(block, day))
                .collect();
            let lanes = logic::assign_lanes(&layouts);
            let lane_count = lanes.iter().copied().max().unwrap_or(0) + 1;

            let mut column = div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .border_l_1()
                .border_color(p.stroke)
                .when(is_today, |style| style.bg(p.accent_soft()));
            for hour in 1..24 {
                let top = hour as f32 * logic::HOUR_PX;
                if !logic::time_block_intersects(top, 1., timeline_window) {
                    continue;
                }
                column = column.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .top(px(top))
                        .h(px(1.))
                        .bg(p.stroke.opacity(0.6)),
                );
            }
            if is_today {
                let now_top = (now_minutes / 1440.0) as f32 * grid_height;
                if logic::time_block_intersects(now_top, 1., timeline_window) {
                    column = column.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .top(px(now_top))
                            .h(px(1.))
                            .bg(p.danger),
                    );
                }
            }
            for (index, ((task, block), lane)) in day_blocks.iter().zip(lanes.iter()).enumerate() {
                let (top_ratio, height_ratio) = layouts[index];
                if !logic::time_block_intersects(
                    top_ratio as f32 * grid_height,
                    height_ratio as f32 * grid_height,
                    timeline_window,
                ) {
                    continue;
                }
                if self
                    .timeline_preview
                    .as_ref()
                    .is_some_and(|preview| preview.task_id == task.id)
                {
                    continue;
                }
                let color = task
                    .project_id
                    .and_then(|id| project_map.get(&id).map(|(_, color)| *color))
                    .unwrap_or(p.accent);
                column = column
                    .child(self.timeline_block(task, block, day, *lane, lane_count, color, &p, cx));
            }
            if let Some(preview) = self.timeline_preview.as_ref()
                && preview.day_index == index
            {
                column = column.child(self.timeline_preview_block(preview, day, &p));
            }
            columns = columns.child(column);
        }

        let scroll = div()
            .flex_1()
            .min_h_0()
            .id("timeline-scroll")
            .track_scroll(&self.timeline_scroll)
            .overflow_y_scroll()
            // F15：横向滚轮/触控板翻页（纵向滚轮仍留给 24h 时间轴滚动）。
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                // P3：纵向滚出已渲染窗口时扩窗（视口内滚动不重绘）。
                let grid = 24. * logic::HOUR_PX;
                let offset_px = (-f32::from(this.timeline_scroll.offset().y)).max(0.);
                let viewport_px = f32::from(this.timeline_scroll.bounds().size.height);
                if viewport_px > 0.
                    && !logic::timeline_window_covers(
                        this.timeline_window.get(),
                        offset_px,
                        viewport_px,
                        grid,
                    )
                {
                    this.timeline_window.set(logic::timeline_visible_window(
                        offset_px,
                        viewport_px,
                        grid,
                        logic::TIMELINE_WINDOW_BUFFER_PX,
                    ));
                    cx.notify();
                }
                let (dx, dy) = match event.delta {
                    ScrollDelta::Pixels(point) => (f32::from(point.x), f32::from(point.y)),
                    ScrollDelta::Lines(point) => (0., point.y),
                    // vendor 补丁新增：滚动一整屏的滚轮（WHEEL_PAGESCROLL）。
                    ScrollDelta::Pages(point) => (point.x, point.y),
                };
                if dx.abs() < 0.5 || dx.abs() <= dy.abs() {
                    return;
                }
                let span = this.calendar_span.max(1);
                this.shift_calendar_range(if dx > 0. { span } else { -span }, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex()
                    .h(px(grid_height))
                    .on_children_prepainted({
                        // P3：滚动只重绘不重跑 render；窗口被滚出视口时在此扩窗并
                        // 请求重绘（迟滞 = 上下各 1 小时，视口内滚动零额外帧）。
                        let window_cell = self.timeline_window.clone();
                        let scroll_handle = self.timeline_scroll.clone();
                        let this = cx.entity().downgrade();
                        move |_, _window, cx| {
                            let offset_px = (-f32::from(scroll_handle.offset().y)).max(0.);
                            let viewport_px = f32::from(scroll_handle.bounds().size.height);
                            if viewport_px > 0.
                                && !logic::timeline_window_covers(
                                    window_cell.get(),
                                    offset_px,
                                    viewport_px,
                                    grid_height,
                                )
                            {
                                window_cell.set(logic::timeline_visible_window(
                                    offset_px,
                                    viewport_px,
                                    grid_height,
                                    logic::TIMELINE_WINDOW_BUFFER_PX,
                                ));
                                this.update(cx, |_, cx| cx.notify()).ok();
                            }
                        }
                    })
                    .child(scale)
                    .child(columns),
            );

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    if this.timeline_preview.is_some() || this.timeline_drag_origin.is_some() {
                        this.timeline_preview = None;
                        this.timeline_drag_origin = None;
                        cx.notify();
                    }
                }),
            )
            .child(header)
            .child(self.today_strip(&p))
            .child(span_bar)
            .child(day_header)
            .child(scroll);

        // 时间轴档为全宽布局（Tauri 同口径，无右栏）。
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(card)
            .into_any_element()
    }

    /// A16/P3：进入时间轴时把视口滚到「含今天 → 当前时刻前 1.5h；否则第 7 小时」。
    ///
    /// 布局前的 `set_offset` 会被 ScrollHandle 按 `max_offset=0` 钳成 0，因此这里
    /// 先尽力设置，同时挂 pending 由下一帧（布局完成后）补一次。
    fn scroll_timeline_to_initial(&mut self, cx: &mut Context<Self>) {
        self.timeline_pending_scroll.set(true);
        self.timeline_scroll_retries.set(0);
        self.apply_timeline_scroll(cx);
    }

    /// 时间轴定位落点：负向 offset（ScrollHandle 语义）+ 同步可视窗。
    ///
    /// `ORBIT_START_TIMELINE_SCROLL=<hour>` 为验收/截图钩子，只消费一次。
    fn apply_timeline_scroll(&mut self, cx: &mut Context<Self>) {
        let grid = 24. * logic::HOUR_PX;
        let probe = (!self.timeline_scroll_probe.get())
            .then(|| std::env::var("ORBIT_START_TIMELINE_SCROLL").ok())
            .flatten()
            .and_then(|value| value.parse::<f32>().ok());
        let target_hours = if let Some(hours) = probe {
            self.timeline_scroll_probe.set(true);
            hours
        } else {
            let now = self.now_ms();
            let today = date_utils::start_of_day(now);
            let selected = self.calendar_day.unwrap_or(today);
            let anchor = date_utils::start_of_week(selected);
            let count = self.calendar_span.max(1);
            let end = anchor + (count - 1) * DAY_MS;
            let has_today = today >= anchor && today <= end;
            let hour = (now - today) as f64 / 3_600_000.;
            logic::timeline_initial_offset_hours(hour, has_today) as f32
        };
        let max = f32::from(self.timeline_scroll.max_offset().y).max(0.);
        let viewport_now = f32::from(self.timeline_scroll.bounds().size.height);
        // 内容比视口还矮（超大窗口）时无需滚动，直接接受 0 落位。
        if max <= 0. && target_hours > 0. && viewport_now < 24. * logic::HOUR_PX - 1. {
            // 时间轴还没布局出高度（装载期/首帧）：有限帧内保留 pending 重试。
            let retries = self.timeline_scroll_retries.get().saturating_add(1);
            self.timeline_scroll_retries.set(retries);
            self.timeline_pending_scroll.set(retries < 8);
            cx.notify();
            return;
        }
        self.timeline_pending_scroll.set(false);
        self.timeline_scroll_retries.set(0);
        let y = (-(target_hours * logic::HOUR_PX)).clamp(-max, 0.);
        self.timeline_scroll.set_offset(point(px(0.), px(y)));
        let viewport = f32::from(self.timeline_scroll.bounds().size.height);
        let viewport = if viewport > 0. { viewport } else { 600. };
        self.timeline_window.set(logic::timeline_visible_window(
            -y,
            viewport,
            grid,
            logic::TIMELINE_WINDOW_BUFFER_PX,
        ));
        cx.notify();
    }

    /// 前/后翻时间轴范围（7 天步进，与页头左右箭头一致）。
    fn shift_calendar_range(&mut self, days: i64, cx: &mut Context<Self>) {
        let fallback = date_utils::start_of_day(self.now_ms());
        self.calendar_day = Some(self.calendar_day.unwrap_or(fallback) + days * DAY_MS);
        self.timeline_preview = None;
        self.timeline_drag_origin = None;
        cx.notify();
    }

    /// 时间轴块：绝对定位到「列 × 时刻 × 车道」；块体拖动移动，底边热区拖动改时长。
    #[allow(clippy::too_many_arguments)]
    fn timeline_block(
        &self,
        task: &TodoTaskListItem,
        block: &logic::TaskTimeBlock,
        day_start: i64,
        lane: usize,
        lane_count: usize,
        color: Hsla,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (top, height) = logic::layout_time_block(block, day_start);
        let task_id = task.id;
        let title = task.title.clone();
        let done = block.done;
        let top_px = (top * 24.0 * f64::from(logic::HOUR_PX)) as f32;
        let height_px = ((height * 24.0 * f64::from(logic::HOUR_PX)) as f32).max(18.0);
        let mut el = div()
            .id(SharedString::from(format!("timeline-block-{task_id}")))
            .absolute()
            .top(px(top_px))
            .left(relative(lane as f32 / lane_count as f32))
            .w(relative(1.0 / lane_count as f32))
            .h(px(height_px))
            .rounded(px(4.))
            .border_l_3()
            .border_color(color)
            .bg(color.opacity(if done { 0.08 } else { 0.16 }))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden()
            .cursor_pointer()
            .text_size(crate::theme::font(11.))
            .text_color(if done { p.faint } else { color })
            .when(done, |style| style.line_through())
            .child(div().truncate().child(title))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_detail(task_id, window, cx);
            }))
            .on_drag(
                TimelineDrag {
                    task_id,
                    kind: TimelineDragKind::Move,
                },
                |_drag, _offset, _window, cx| cx.new(|_| TimelineDragGhost),
            );

        // 底边 6px 热区：拖拽改时长（块体其余部分负责移动）。
        if height_px >= 22.0 {
            el = el.child(
                div()
                    .id(SharedString::from(format!("timeline-resize-{task_id}")))
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .bottom(px(0.))
                    .h(px(6.))
                    .on_drag(
                        TimelineDrag {
                            task_id,
                            kind: TimelineDragKind::Resize,
                        },
                        |_drag, _offset, _window, cx| cx.new(|_| TimelineDragGhost),
                    ),
            );
        }
        el.into_any_element()
    }

    /// 拖拽中的落点预览块（已吸附；松手前不落库）。
    fn timeline_preview_block(
        &self,
        preview: &TimelinePreview,
        day_start: i64,
        p: &Palette,
    ) -> AnyElement {
        let rel_start = (preview.start_ms - day_start) as f64;
        let rel_end = rel_start + preview.duration_min as f64 * 60_000.0;
        let top = rel_start.clamp(0.0, DAY_MS as f64) / DAY_MS as f64;
        let bottom = rel_end.clamp(0.0, DAY_MS as f64) / DAY_MS as f64;
        let top_px = (top * 24.0 * f64::from(logic::HOUR_PX)) as f32;
        let height_px =
            (((bottom - top).max(0.0) * 24.0 * f64::from(logic::HOUR_PX)) as f32).max(18.0);
        div()
            .absolute()
            .top(px(top_px))
            .left(px(0.))
            .right(px(0.))
            .h(px(height_px))
            .rounded(px(4.))
            .border_1()
            .border_color(preview.color)
            .bg(preview.color.opacity(0.24))
            .px(px(4.))
            .py(px(2.))
            .overflow_hidden()
            .text_size(crate::theme::font(11.))
            .text_color(if preview.done { p.faint } else { preview.color })
            .when(preview.done, |style| style.line_through())
            .child(div().truncate().child(preview.title.clone()))
            .into_any_element()
    }

    /// 记录拖拽起点（首个 drag_move）并把当前吸附落点写入预览。
    fn update_timeline_preview(
        &mut self,
        event: &DragMoveEvent<TimelineDrag>,
        anchor_ms: i64,
        day_count: i64,
        cx: &mut Context<Self>,
    ) {
        let drag = *event.drag(cx);
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let Some(task) = snapshot.tasks.iter().find(|task| task.id == drag.task_id) else {
            return;
        };
        let Some(block) = logic::task_time_block(task) else {
            return;
        };
        let Some(from_index) = logic::block_day_index(&block, anchor_ms, day_count) else {
            return;
        };
        let position = event.event.position;
        let (origin_position, origin_start, origin_duration) = match self.timeline_drag_origin {
            Some((task_id, start, start_ms, duration)) if task_id == drag.task_id => {
                (start, start_ms, duration)
            }
            _ => {
                self.timeline_drag_origin =
                    Some((drag.task_id, position, block.start_ms, block.duration_min));
                (position, block.start_ms, block.duration_min)
            }
        };
        let delta_x = f32::from(position.x - origin_position.x) as f64;
        let delta_y = f32::from(position.y - origin_position.y) as f64;
        let column_width = f32::from(event.bounds.size.width) as f64 / day_count.max(1) as f64;

        let (start_ms, duration_min) = match drag.kind {
            TimelineDragKind::Move => {
                let (start, _) = logic::resolve_timeslot_move(
                    &block,
                    from_index,
                    day_count,
                    delta_x,
                    delta_y,
                    logic::HOUR_PX as f64,
                    column_width,
                );
                (start, origin_duration)
            }
            TimelineDragKind::Resize => (
                origin_start,
                logic::resolve_timeslot_resize(origin_duration, delta_y, logic::HOUR_PX as f64),
            ),
        };
        let moved = logic::TaskTimeBlock {
            start_ms,
            duration_min,
            ..block.clone()
        };
        let day_index = logic::block_day_index(&moved, anchor_ms, day_count).unwrap_or(from_index);
        let color = task
            .project_id
            .and_then(|id| {
                snapshot
                    .projects
                    .iter()
                    .find(|project| project.id == id)
                    .map(|project| project_color(&project.hex_color))
            })
            .unwrap_or_else(|| Palette::current(cx).accent);
        let next = TimelinePreview {
            task_id: drag.task_id,
            day_index,
            start_ms,
            duration_min,
            title: task.title.clone(),
            done: task.done != 0,
            color,
        };
        if self.timeline_preview.as_ref() != Some(&next) {
            self.timeline_preview = Some(next);
            cx.notify();
        }
    }

    /// 松手：把预览落点折算成写库字段（已吸附），无变化则什么都不做。
    fn commit_timeline_drag(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.timeline_preview.take() else {
            self.timeline_drag_origin = None;
            return;
        };
        self.timeline_drag_origin = None;
        let Some(task) = self.snapshot.as_ref().and_then(|snapshot| {
            snapshot
                .tasks
                .iter()
                .find(|task| task.id == preview.task_id)
                .cloned()
        }) else {
            cx.notify();
            return;
        };
        let Some(patch) = logic::timeslot_patch(&task, preview.start_ms, preview.duration_min)
        else {
            self.notice = Some("时段没有变化".into());
            cx.notify();
            return;
        };
        let mut payload = serde_json::Map::new();
        if let Some(value) = patch.start_date {
            payload.insert("start_date".to_string(), value.into());
        }
        if let Some(value) = patch.due_date {
            payload.insert("due_date".to_string(), value.into());
        }
        if let Some(value) = patch.duration_minutes {
            payload.insert("duration_minutes".to_string(), value.into());
        }
        let message = if patch.due_date.is_some() {
            "时段已调整（截止时刻同步）"
        } else {
            "时段已调整"
        };
        self.patch_task(
            preview.task_id,
            serde_json::Value::Object(payload),
            message,
            cx,
        );
    }

    /// 年档：12 个迷你月历（3×4），点日切回月档。
    fn calendar_year_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let year = Local
            .timestamp_millis_opt(self.calendar_month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive()
            .year();
        let today = date_utils::start_of_day(self.now_ms());
        let tasks = self.visible_tasks_shared();
        self.ensure_calendar_index(&tasks);
        let calendar_index = self.calendar_index.borrow();
        let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
        let year_prefix = format!("{year}-");
        let by_day: HashMap<&str, usize> = calendar_index
            .by_day
            .iter()
            .filter(|(key, _)| key.starts_with(&year_prefix))
            .map(|(key, items)| (key.as_str(), items.len()))
            .collect();
        let year_count: usize = by_day.values().sum();
        // A15：春节（农历正月初一）红杠 / 初一蓝杠。366 次农历换算按年缓存，
        // 跨年/首次进入才重算（旧实现每帧跑满 366 次）。
        let lunar_marks = {
            let cached = self.year_lunar_cache.borrow().clone();
            match cached {
                Some((cached_year, marks)) if cached_year == year => marks,
                _ => {
                    let mut marks: HashMap<String, bool> = HashMap::new();
                    for index in 0..366 {
                        let day = month_start(
                            Local
                                .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
                                .single()
                                .map(|dt| dt.timestamp_millis())
                                .unwrap_or(self.calendar_month),
                        ) + index * DAY_MS;
                        let Some(dt) = Local.timestamp_millis_opt(day).single() else {
                            continue;
                        };
                        if dt.date_naive().year() != year {
                            break;
                        }
                        if let Some(lunar) = crate::lunar::solar_to_lunar(dt.date_naive())
                            && lunar.day == 1
                            && !lunar.is_leap_month
                        {
                            marks.insert(date_utils::day_key(day), lunar.month == 1);
                        }
                    }
                    let marks = std::rc::Rc::new(marks);
                    *self.year_lunar_cache.borrow_mut() = Some((year, marks.clone()));
                    marks
                }
            }
        };
        let header = self.calendar_nav_header(
            &p,
            format!("{year} 年 · {}", crate::lunar::lunar_year_label(year)),
            year_count,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, -12);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_month = month_start(today);
                this.calendar_day = Some(today);
                this.calendar_sub_mode = CalendarSubMode::Month;
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, 12);
                cx.notify();
            }),
            cx,
        );

        let january = month_start(
            Local
                .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
                .single()
                .map(|dt| dt.timestamp_millis())
                .unwrap_or(self.calendar_month),
        );
        let mut rows = div().flex().flex_col().gap(px(8.)).flex_1().min_h_0();
        for row in 0..4 {
            let mut line = div().flex().gap(px(8.));
            for column in 0..3 {
                let month_index = row * 3 + column;
                let month = shift_month(january, month_index);
                let first = Local
                    .timestamp_millis_opt(month)
                    .single()
                    .unwrap_or_else(Local::now)
                    .date_naive();
                let offset = first.weekday().num_days_from_monday() as i64;
                let grid_start = month - offset * DAY_MS;
                let mut cells = div().flex().flex_col().gap(px(1.));
                for week in 0..6 {
                    let mut line_cells = div().flex().gap(px(1.));
                    for weekday in 0..7 {
                        let index = week * 7 + weekday;
                        let day = grid_start + index as i64 * DAY_MS;
                        let dt = Local
                            .timestamp_millis_opt(day)
                            .single()
                            .unwrap_or_else(Local::now)
                            .date_naive();
                        let in_month = dt.month() == first.month() && dt.year() == first.year();
                        let key = date_utils::day_key(day);
                        let count = by_day.get(key.as_str()).copied().unwrap_or(0);
                        let weekend = dt.weekday().num_days_from_monday() >= 5;
                        let weekend_color = if p.dark {
                            Hsla::from(gpui_kit::rgb(0x38bdf8))
                        } else {
                            Hsla::from(gpui_kit::rgb(0x0284c7))
                        };
                        let lunar_mark = lunar_marks.get(&key).copied();
                        let day_id = day;
                        let mut cell = div()
                            .id(("year-day", month_index as usize * 42 + index as usize))
                            .flex_1()
                            .h(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .text_size(crate::theme::font(9.))
                            .cursor_pointer()
                            .text_color(if day == today {
                                p.on_accent
                            } else if in_month && weekend {
                                weekend_color
                            } else if in_month {
                                p.ink
                            } else {
                                p.faint
                            })
                            .bg(if day == today { p.accent } else { p.card() })
                            .child(dt.day().to_string())
                            .when_some(lunar_mark, |cell, spring| {
                                cell.child(
                                    div()
                                        .absolute()
                                        .bottom(px(2.))
                                        .left(relative(0.5))
                                        .ml(px(-6.))
                                        .h(px(2.))
                                        .w(px(12.))
                                        .rounded(px(1.))
                                        .bg(if spring {
                                            Hsla::from(gpui_kit::rgb(0xf43f5e))
                                        } else {
                                            Hsla::from(gpui_kit::rgb(0x0ea5e9))
                                        }),
                                )
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.calendar_month = month_start(day_id);
                                this.calendar_day = Some(day_id);
                                this.calendar_sub_mode = CalendarSubMode::Month;
                                cx.notify();
                            }));
                        if count > 0 && day != today {
                            cell = cell.border_b_2().border_color(p.accent);
                        }
                        line_cells = line_cells.child(cell);
                    }
                    cells = cells.child(line_cells);
                }
                line = line.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .p(px(8.))
                        .rounded(px(theme::RADIUS_MD))
                        .border_1()
                        .border_color(p.stroke)
                        .child(
                            div()
                                .id(("year-month", month_index as usize))
                                .text_size(crate::theme::font(FONT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .cursor_pointer()
                                .hover(|style| style.text_color(p.accent))
                                .child(format!("{} 月", first.month()))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                    this.calendar_month = month;
                                    this.calendar_day = Some(month);
                                    this.calendar_sub_mode = CalendarSubMode::Month;
                                    cx.notify();
                                })),
                        )
                        .child(cells),
                );
            }
            rows = rows.child(line);
        }
        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("calendar-year-scroll")
                    .overflow_y_scroll()
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                        let delta = match event.delta {
                            ScrollDelta::Pixels(point) => f32::from(point.y),
                            ScrollDelta::Lines(point) => point.y,
                            // vendor 补丁新增：滚动一整屏的滚轮（WHEEL_PAGESCROLL）。
                            ScrollDelta::Pages(point) => point.y,
                        };
                        if delta.abs() < 0.5 {
                            return;
                        }
                        this.calendar_month =
                            shift_month(this.calendar_month, if delta > 0. { 12 } else { -12 });
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .p(px(12.))
                    .child(rows),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .child(self.calendar_range_panel(&p, cx))
            .into_any_element()
    }

    /// 议程档：整月按日分组的滚动列表。
    fn calendar_agenda_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let month = self.calendar_month;
        let first = Local
            .timestamp_millis_opt(month)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let tasks = self.visible_tasks_shared();
        let field = self.calendar_date_field;
        // P1 审计：议程行模型/行高按（任务 Rc, 月份, 日期口径）缓存，不再逐帧重建。
        let stale = !self.agenda_cache.borrow().as_ref().is_some_and(|cached| {
            std::rc::Rc::ptr_eq(&cached.tasks, &tasks)
                && cached.month == month
                && cached.field == field
        });
        if stale {
            self.ensure_calendar_index(&tasks);
            let calendar_index = self.calendar_index.borrow();
            let calendar_index = calendar_index.as_ref().expect("日历索引已建立");
            let month_prefix = format!("{}-{:02}-", first.year(), first.month());
            let mut day_keys: Vec<(&str, &Vec<usize>)> = calendar_index
                .by_day
                .iter()
                .filter(|(key, _)| key.starts_with(&month_prefix))
                .map(|(key, items)| (key.as_str(), items))
                .collect();
            day_keys.sort_by(|left, right| left.0.cmp(right.0));
            let total: usize = day_keys.iter().map(|(_, items)| items.len()).sum();
            let mut rows: Vec<AgendaRow> = Vec::new();
            for (_, indices) in day_keys {
                let mut day_indices: Vec<usize> = indices.clone();
                day_indices
                    .sort_by_key(|index| calendar_task_date(&tasks[*index], field).unwrap_or(0));
                let day = day_indices
                    .first()
                    .and_then(|index| calendar_task_date(&tasks[*index], field))
                    .map(date_utils::start_of_day)
                    .unwrap_or(month);
                let dt = Local
                    .timestamp_millis_opt(day)
                    .single()
                    .unwrap_or_else(Local::now)
                    .date_naive();
                let is_today = day == date_utils::start_of_day(self.now_ms());
                rows.push(AgendaRow::Header {
                    label: format!("{} 月 {} 日", dt.month(), dt.day()),
                    count: day_indices.len(),
                    today: is_today,
                });
                for task_index in day_indices {
                    let task = &tasks[task_index];
                    let time = calendar_task_date(task, field)
                        .and_then(|due| Local.timestamp_millis_opt(due).single())
                        .map(|dt| dt.format("%H:%M").to_string())
                        .unwrap_or_default();
                    rows.push(AgendaRow::Task { task_index, time });
                }
            }
            let rows = std::rc::Rc::new(rows);
            let sizes = std::rc::Rc::new(
                rows.iter()
                    .map(|row| {
                        let height = match row {
                            AgendaRow::Header { .. } => 30.,
                            AgendaRow::Task { .. } => 44.,
                        };
                        size(px(1280.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            let content_height: f32 = sizes.iter().map(|size| f32::from(size.height)).sum();
            *self.agenda_cache.borrow_mut() = Some(AgendaCache {
                tasks: tasks.clone(),
                month,
                field,
                rows,
                sizes,
                content_height,
                total,
            });
        }
        let agenda_cache = self.agenda_cache.borrow();
        let agenda_cache = agenda_cache.as_ref().expect("议程缓存已建立");
        let total = agenda_cache.total;
        let header = self.calendar_nav_header(
            &p,
            format!("{} 年 {} 月", first.year(), first.month()),
            total,
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, -1);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                let today = date_utils::start_of_day(this.now_ms());
                this.calendar_month = month_start(today);
                this.calendar_day = Some(today);
                cx.notify();
            }),
            cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.calendar_month = shift_month(this.calendar_month, 1);
                cx.notify();
            }),
            cx,
        );

        // 扁平化成虚拟列表行：日头 30 + 任务行 44（只渲染可见窗口）。
        let body: AnyElement = if agenda_cache.rows.is_empty() {
            div()
                .py(px(48.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(SPACE_MD))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child("本月没有带截止日期的任务"),
                )
                .child(
                    widgets::button(&p, "agenda-empty-new", "新建任务", ButtonKind::Primary)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_create(window, cx)
                        })),
                )
                .into_any_element()
        } else {
            let rows_for_render = agenda_cache.rows.clone();
            let tasks_for_render = agenda_cache.tasks.clone();
            let sizes = agenda_cache.sizes.clone();
            let content_height = agenda_cache.content_height;
            let list = v_virtual_list(
                cx.entity(),
                "calendar-agenda-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| {
                            this.render_agenda_row(&rows_for_render, &tasks_for_render, index, cx)
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.agenda_scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            div()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.agenda_scroll,
                    &self.agenda_scroll,
                    cx.entity().entity_id(),
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar(
                        "agenda-scrollbar",
                        &self.agenda_scroll,
                        p.dark,
                    )
                    .content(px(content_height)),
                )
                .into_any_element()
        };

        let card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(header)
            .child(self.today_strip(&p))
            // 虚拟列表需要 display:flex 的中间层才能解析 flex_1（裸 div 会让
            // body 高度塌成 0，议程曾因此整块空白）。
            .child(div().flex().flex_col().flex_1().min_h_0().child(body));
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(SPACE_XL))
            .child(card)
            .into_any_element()
    }

    /// 议程虚拟列表单行渲染（日头 / 任务行）。
    ///
    /// 任务行按 Tauri `CalendarTaskRow` 版式：两行（标题 + 标签/项目/提醒/
    /// 描述元信息）、行尾时刻或逾期红标、优先级左缘竖条、整行右键菜单。
    fn render_agenda_row(
        &self,
        rows: &[AgendaRow],
        tasks: &[TodoTaskListItem],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        match rows.get(index) {
            Some(AgendaRow::Header {
                label,
                count,
                today,
            }) => div()
                .h(px(30.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(p.accent_soft())
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_TINY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if *today { p.accent } else { p.ink })
                        .child(label.clone()),
                )
                .child(widgets::count_pill(&p, count.to_string()))
                .into_any_element(),
            Some(AgendaRow::Task { task_index, time }) => {
                let task = &tasks[*task_index];
                let id = task.id;
                let done = task.done != 0;
                let today_zero = crate::logic::today_zero();
                let overdue = !done && task.due_date.is_some_and(|due| due < today_zero);
                let snapshot = self.snapshot.as_ref();
                let projects = self.project_map_shared();
                let project = task.project_id.and_then(|pid| projects.get(&pid).cloned());
                let label_map = self.label_map_shared();
                let label = snapshot
                    .and_then(|snapshot| snapshot.task_primary_label.get(&id))
                    .and_then(|label_id| label_map.get(label_id).cloned());
                let has_reminder =
                    snapshot.is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
                let has_description = task
                    .description
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty());
                let title = task.title.clone();
                let time = time.clone();
                let due_label = task.due_date.and_then(|due| {
                    Local
                        .timestamp_millis_opt(due)
                        .single()
                        .map(|dt| dt.format("%m-%d").to_string())
                });
                let priority = task.priority;

                let mut meta = div().flex().items_center().gap(px(6.));
                if let Some((name, color)) = label {
                    meta = meta.child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.muted)
                            .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(color))
                            .child(name),
                    );
                }
                if let Some((name, color)) = project {
                    meta = meta.child(
                        div()
                            .flex_shrink_0()
                            .max_w(px(110.))
                            .truncate()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(color)
                            .child(name),
                    );
                }
                if has_reminder {
                    meta = meta.child(widgets::icon("icons/bell.svg", 11., p.faint));
                }
                if has_description {
                    meta = meta.child(widgets::icon(icons::WRAP, 11., p.faint));
                }

                let trailing = if overdue {
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .rounded(px(RADIUS))
                        .bg(p.danger.opacity(0.1))
                        .px(px(4.))
                        .py(px(1.))
                        .text_size(crate::theme::font(11.))
                        .text_color(p.danger)
                        .child(widgets::icon(icons::CALENDAR_CLOCK, 11., p.danger))
                        .child(due_label.unwrap_or_default())
                        .into_any_element()
                } else {
                    div()
                        .flex_shrink_0()
                        .text_size(crate::theme::font(10.))
                        .text_color(p.muted)
                        .child(time)
                        .into_any_element()
                };

                div()
                    .id(("agenda-task", id as usize))
                    .relative()
                    .h(px(44.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(p.stroke)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(p.hover))
                    .child(
                        div()
                            .absolute()
                            .left(px(3.))
                            .top(px(8.))
                            .bottom(px(8.))
                            .w(px(3.))
                            .rounded(px(2.))
                            .bg(theme::priority_color(priority)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(13.))
                                    .text_color(if done { p.faint } else { p.ink })
                                    .when(done, |style| style.line_through())
                                    .child(title),
                            )
                            .child(meta),
                    )
                    .child(trailing)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_task_menu(id, event.position, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.reveal_task(id, window, cx);
                    }))
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    /// 日历右栏：选中日（未选中则今天）的任务清单。
    ///
    /// 与月历同一份 `visible_tasks()` 派生，按 due_date 落日；点击行直接打开
    /// 右侧详情面板（与列表行同一入口，不另开浮层）。
    /// 日历右栏：当前范围任务的分组清单（A1，Tauri VirtualGroupedList 同口径）。
    ///
    /// 月/周按日分组；年按月分节。行模型只存任务下标（Rc 快照共享，不克隆任务），
    /// 走 `v_virtual_list`，选中日变更时定位到对应日分组头。
    fn calendar_range_panel(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let now = self.now_ms();
        let today = date_utils::start_of_day(now);
        let selected = self.calendar_day.unwrap_or(today);
        let field = self.calendar_date_field;
        let tasks = self.visible_tasks_shared();
        let month_anchor = month_start(self.calendar_month);
        let anchor_date = Local
            .timestamp_millis_opt(month_anchor)
            .single()
            .unwrap_or_else(Local::now)
            .date_naive();
        let year = anchor_date.year();
        let year_start = NaiveDate::from_ymd_opt(year, 1, 1)
            .and_then(|date| {
                Local
                    .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                    .single()
            })
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(month_anchor);
        let next_year_start = NaiveDate::from_ymd_opt(year + 1, 1, 1)
            .and_then(|date| {
                Local
                    .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                    .single()
            })
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(month_anchor);

        // 范围键与选中日无关：点任一天只改高亮/定位，不应重建行模型；
        // Week 用周首、Year 用年初、Month 用月首（P13）。
        let (range_start, range_end, range_title) = match self.calendar_sub_mode {
            CalendarSubMode::Week => {
                let start = date_utils::start_of_week(selected);
                (start, start + 7 * DAY_MS, "本周任务".to_string())
            }
            CalendarSubMode::Year => (year_start, next_year_start, format!("{year} 年的任务")),
            _ => (
                month_anchor,
                shift_month(month_anchor, 1),
                format!("{} 年 {} 月的任务", anchor_date.year(), anchor_date.month()),
            ),
        };
        let cached = self
            .calendar_panel_cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                (std::rc::Rc::ptr_eq(&cache.tasks, &tasks)
                    && cache.sub_mode == self.calendar_sub_mode
                    && cache.range_start == range_start
                    && cache.field == field
                    && cache.today == today)
                    .then(|| {
                        (
                            cache.rows.clone(),
                            cache.sizes.clone(),
                            cache.total,
                            cache.title.clone(),
                        )
                    })
            });
        let (rows, sizes, total, title) = if let Some(cached) = cached {
            cached
        } else {
            let title = range_title;

            // day start → 任务下标（BTreeMap 保证日序）。
            let mut groups: std::collections::BTreeMap<i64, Vec<usize>> =
                std::collections::BTreeMap::new();
            for (index, task) in tasks.iter().enumerate() {
                let Some(ms) = calendar_task_date(task, field) else {
                    continue;
                };
                if ms < range_start || ms >= range_end {
                    continue;
                }
                groups
                    .entry(date_utils::start_of_day(ms))
                    .or_default()
                    .push(index);
            }
            let total: usize = groups.values().map(Vec::len).sum();

            let mut rows: Vec<CalendarPanelRow> = Vec::with_capacity(total + groups.len() * 2);
            let mut last_month: Option<u32> = None;
            for (day_ms, indices) in groups {
                let date = Local
                    .timestamp_millis_opt(day_ms)
                    .single()
                    .map(|dt| dt.date_naive());
                if self.calendar_sub_mode == CalendarSubMode::Year
                    && let Some(date) = date
                    && last_month != Some(date.month())
                {
                    last_month = Some(date.month());
                    rows.push(CalendarPanelRow::Month(day_ms));
                }
                rows.push(CalendarPanelRow::Day {
                    day: day_ms,
                    count: indices.len(),
                });
                for index in indices {
                    let time = calendar_task_date(&tasks[index], field).and_then(|ms| {
                        let dt = Local.timestamp_millis_opt(ms).single()?;
                        if dt.hour() == 0 && dt.minute() == 0 {
                            None
                        } else {
                            Some(SharedString::from(dt.format("%H:%M").to_string()))
                        }
                    });
                    rows.push(CalendarPanelRow::Task { index, time });
                }
            }

            let rows = std::rc::Rc::new(rows);
            let sizes = std::rc::Rc::new(
                rows.iter()
                    .map(|row| {
                        let height = match row {
                            CalendarPanelRow::Task { .. } => ROW_HEIGHT,
                            CalendarPanelRow::Day { .. } | CalendarPanelRow::Month(_) => {
                                GROUP_HEADER_HEIGHT
                            }
                        };
                        size(px(320.), px(height))
                    })
                    .collect::<Vec<_>>(),
            );
            *self.calendar_panel_cache.borrow_mut() = Some(CalendarPanelCache {
                tasks: tasks.clone(),
                sub_mode: self.calendar_sub_mode,
                range_start,
                field,
                today,
                rows: rows.clone(),
                sizes: sizes.clone(),
                total,
                title: title.clone(),
            });
            (rows, sizes, total, title)
        };

        // 选中日定位（仅变更时执行一次）。
        if self.calendar_panel_scrolled_day.get() != Some(selected)
            && let Some(index) = rows.iter().position(
                |row| matches!(row, CalendarPanelRow::Day { day, .. } if *day == selected),
            )
        {
            self.calendar_panel_scrolled_day.set(Some(selected));
            self.calendar_panel_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }

        let mut card = widgets::card(p)
            .flex()
            .flex_col()
            .w(px(theme::DETAILS_WIDTH))
            .min_w(px(theme::DETAILS_WIDTH));
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .px(px(SPACE_LG))
            .py(px(SPACE_MD))
            .border_b_1()
            .border_color(p.stroke)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(widgets::count_pill(p, total.to_string()));
        if total > 0 {
            header = header.child(div().flex_1()).child(
                div()
                    .flex_shrink_0()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("点击日期定位"),
            );
        }
        card = card.child(header);

        if total == 0 {
            return card
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(SPACE_SM))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("此范围没有带日期的任务"),
                        )
                        .child(
                            widgets::button(
                                p,
                                "cal-range-create",
                                "新建任务",
                                ButtonKind::Secondary,
                            )
                            .on_click(cx.listener(
                                move |this, _: &ClickEvent, _window, cx| {
                                    this.pending_calendar_create = Some(selected);
                                    cx.notify();
                                },
                            )),
                        ),
                )
                .into_any_element();
        }

        let tasks_for_render = tasks.clone();
        let rows_for_render = rows.clone();
        let palette = *p;
        let list = v_virtual_list(
            cx.entity(),
            "calendar-range-rows",
            sizes,
            move |this, range, _window, cx| {
                range
                    .map(|index| {
                        this.calendar_range_row(
                            &palette,
                            &tasks_for_render,
                            &rows_for_render,
                            index,
                            today,
                            selected,
                            field,
                            cx,
                        )
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.calendar_panel_scroll)
        .flex_1()
        .min_h_0()
        .w_full();
        card.child(list).into_any_element()
    }

    /// 日历右栏单行：月份小节 / 日分组头 / 任务行。
    #[allow(clippy::too_many_arguments)]
    fn calendar_range_row(
        &self,
        p: &Palette,
        tasks: &[TodoTaskListItem],
        rows: &[CalendarPanelRow],
        index: usize,
        today: i64,
        selected: i64,
        _field: CalendarDateField,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &rows[index] {
            CalendarPanelRow::Month(day_ms) => {
                let label = Local
                    .timestamp_millis_opt(*day_ms)
                    .single()
                    .map(|dt| format!("{} 月", dt.date_naive().month()))
                    .unwrap_or_default();
                div()
                    .flex()
                    .items_center()
                    .h(px(GROUP_HEADER_HEIGHT))
                    .px(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_XS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(label)
                    .into_any_element()
            }
            CalendarPanelRow::Day { day: day_ms, count } => {
                let day = *day_ms;
                let is_today = day == today;
                let is_selected = day == selected;
                let count = *count;
                div()
                    .id(("cal-panel-day", day as usize))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .h(px(GROUP_HEADER_HEIGHT))
                    .px(px(SPACE_LG))
                    .when(is_selected, |row| row.bg(p.accent_soft()))
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        this.calendar_day = Some(day);
                        this.calendar_month = month_start(day);
                        this.calendar_panel_scrolled_day.set(None);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .font_weight(if is_today || is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                crate::theme::body_weight()
                            })
                            .text_color(if is_today { p.accent } else { p.ink })
                            .child(date_utils::calendar_group_label(day, today)),
                    )
                    .child(widgets::count_pill(p, count.to_string()))
                    .into_any_element()
            }
            CalendarPanelRow::Task { index, time } => {
                let task = &tasks[*index];
                let id = task.id;
                let done = task.done != 0;
                let snapshot = self.snapshot.as_ref();
                let projects = self.project_map_shared();
                let project = task.project_id.and_then(|pid| projects.get(&pid).cloned());
                let label_map = self.label_map_shared();
                let label = snapshot
                    .and_then(|snapshot| snapshot.task_primary_label.get(&id))
                    .and_then(|label_id| label_map.get(label_id).cloned());
                let has_reminder =
                    snapshot.is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
                div()
                    .id(("cal-task", id as usize))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .px(px(SPACE_LG))
                    .py(px(SPACE_SM))
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .hover(|style| style.bg(p.hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.select_task(id, window, cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.open_task_menu(id, event.position, window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(widgets::checkbox(p, done, p.stroke_strong))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(if done { p.faint } else { p.ink })
                            .child(SharedString::from(task.title.clone())),
                    )
                    .when_some(label, |row, (name, color)| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.muted)
                                .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(color))
                                .child(name),
                        )
                    })
                    .when_some(project, |row, (name, color)| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .max_w(px(88.))
                                .truncate()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(color)
                                .child(name),
                        )
                    })
                    .when(has_reminder, |row| {
                        row.child(widgets::icon("icons/bell.svg", 11., p.faint))
                    })
                    .when_some(time.clone(), |row, time| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.faint)
                                .child(time),
                        )
                    })
                    .into_any_element()
            }
        }
    }

    fn matrix_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let p = *p;
        let tasks = self.visible_tasks_shared();
        if tasks.is_empty() {
            return widgets::card(&p)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(self.card_header(&p, cx, Vec::new()))
                .child(widgets::empty_state(
                    &p,
                    icons::MATRIX,
                    "还没有任务",
                    "创建任务或调整筛选后，在这里按象限查看",
                ))
                .into_any_element();
        }
        let today_end = date_utils::start_of_day(self.now_ms()) + DAY_MS;
        // P7：四象限分桶与行高只在视图任务换代 / 跨日时重算，不逐帧全量扫。
        {
            let mut cache = self.matrix_cache.borrow_mut();
            let stale = !cache.as_ref().is_some_and(|cached| {
                std::rc::Rc::ptr_eq(&cached.tasks, &tasks) && cached.today_end == today_end
            });
            if stale {
                let mut quadrants: [Vec<usize>; 4] = Default::default();
                for (task_index, task) in tasks.iter().enumerate() {
                    let Some(index) = logic::matrix_quadrant(task, today_end) else {
                        continue;
                    };
                    quadrants[index].push(task_index);
                }
                let quadrants = quadrants.map(std::rc::Rc::new);
                let sizes = quadrants.each_ref().map(|indices| {
                    std::rc::Rc::new(
                        (0..indices.len())
                            .map(|_| size(px(1280.), px(50.)))
                            .collect::<Vec<_>>(),
                    )
                });
                *cache = Some(MatrixCache {
                    tasks: tasks.clone(),
                    today_end,
                    quadrants,
                    sizes,
                });
            }
        }
        let matrix_cache = self.matrix_cache.borrow();
        let matrix_cache = matrix_cache.as_ref().expect("矩阵缓存已建立");
        let quadrant_counts = [
            matrix_cache.quadrants[0].len(),
            matrix_cache.quadrants[1].len(),
            matrix_cache.quadrants[2].len(),
            matrix_cache.quadrants[3].len(),
        ];
        let labels = [
            ("重要且紧急", 0xF44336, "Ⅰ"),
            ("重要不紧急", 0xF59E0B, "Ⅱ"),
            ("不重要但紧急", 0x3B82F6, "Ⅲ"),
            ("不重要不紧急", 0x22C55E, "Ⅳ"),
        ];
        let mut grid: Vec<AnyElement> = Vec::new();
        for (index, (label, color, roman)) in labels.into_iter().enumerate() {
            let indices = matrix_cache.quadrants[index].clone();
            let sizes = matrix_cache.sizes[index].clone();
            let tasks_for_list = tasks.clone();
            let quadrant_color = Hsla::from(rgb(color));
            let list = v_virtual_list(
                cx.entity(),
                ("matrix-list", index),
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|row| {
                            let task = &tasks_for_list[indices[row]];
                            this.matrix_task_row(&p, task, cx)
                        })
                        .collect::<Vec<_>>()
                },
            )
            .flex_1()
            .min_h_0()
            .w_full();
            let body: AnyElement = if quadrant_counts[index] == 0 {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pb(px(16.))
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted.opacity(0.7))
                    .child("暂无任务")
                    .into_any_element()
            } else {
                list.into_any_element()
            };
            grid.push(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.card())
                    .overflow_hidden()
                    .child(div().h(px(3.)).w_full().flex_shrink_0().bg(quadrant_color))
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(12.))
                            .pt(px(8.))
                            .pb(px(4.))
                            .child(
                                div()
                                    .size(px(16.))
                                    .flex_shrink_0()
                                    .rounded(px(RADIUS_PILL))
                                    .bg(quadrant_color)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(crate::theme::font(9.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(Hsla::from(rgb(0xffffff)))
                                    .child(roman),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(quadrant_color)
                                    .child(label),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.muted)
                                    .child(quadrant_counts[index].to_string()),
                            ),
                    )
                    .child(body)
                    .into_any_element(),
            );
        }

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut top = div().flex().gap(px(10.)).flex_1().min_h_0();
        top = top.child(grid.remove(0)).child(grid.remove(0));
        let mut bottom = div().flex().gap(px(10.)).flex_1().min_h_0();
        bottom = bottom.child(grid.remove(0)).child(grid.remove(0));
        rows.push(top.into_any_element());
        rows.push(bottom.into_any_element());

        widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.card_header(&p, cx, Vec::new()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(12.))
                    .flex_1()
                    .min_h_0()
                    .children(rows),
            )
            .into_any_element()
    }

    /// 四象限虚拟列表单行（Tauri `MatrixRow` 同口径：50 高、勾选就地完成、
    /// 元信息行、收藏 hover 显现、Enter/Space 打开详情）。
    fn matrix_task_row(
        &self,
        p: &Palette,
        task: &TodoTaskListItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let id = task.id;
        let done = task.done != 0;
        let favorite = task.is_favorite != 0;
        let now = self.now_ms();
        let overdue = !done && task.due_date.is_some_and(|due| due < now);
        let project = task
            .project_id
            .and_then(|pid| self.project_map_shared().get(&pid).cloned());
        let label_map = self.label_map_shared();
        let labels: Vec<(String, Hsla)> = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| {
                let ids = snapshot.task_label_index.get(&id)?;
                Some(
                    ids.iter()
                        .filter_map(|label_id| label_map.get(label_id).cloned())
                        .collect(),
                )
            })
            .unwrap_or_default();
        let has_reminder = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.reminder_task_ids.contains(&id));
        let due_label = task
            .due_date
            .map(|due| date_utils::format_due_label(due, now));
        let percent = task.percent_done;
        let has_meta = !labels.is_empty()
            || project.is_some()
            || has_reminder
            || due_label.is_some()
            || (percent > 0. && percent < 100.);
        let priority_ring = if task.priority > 0 {
            theme::priority_color(task.priority)
        } else {
            p.muted.opacity(0.4)
        };
        let group = SharedString::from(format!("matrix-row-{id}"));

        let mut content = div()
            .flex()
            .flex_col()
            .justify_center()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_size(crate::theme::font(13.))
                    .when(done, |style| style.line_through().text_color(p.muted))
                    .child(task.title.clone()),
            );
        if has_meta {
            let mut meta = div()
                .mt(px(2.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(crate::theme::font(FONT_TINY))
                .text_color(if overdue { p.danger } else { p.muted });
            for (label_title, label_color) in labels.iter().take(2) {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(div().size(px(6.)).rounded(px(RADIUS_PILL)).bg(*label_color))
                        .child(label_title.clone()),
                );
            }
            if labels.len() > 2 {
                meta = meta.child(format!("+{}", labels.len() - 2));
            }
            if let Some((title, color)) = project {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .max_w(px(110.))
                        .truncate()
                        .text_color(color)
                        .child(title),
                );
            }
            if has_reminder {
                meta = meta.child(widgets::icon("icons/bell.svg", 11., p.muted));
            }
            if let Some(due) = due_label {
                meta = meta.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(widgets::icon(icons::CLOCK, 10., p.muted))
                        .child(due),
                );
            }
            if percent > 0. && percent < 100. {
                meta = meta.child(format!("{percent:.0}%"));
            }
            content = content.child(meta);
        }

        div()
            .id(("matrix-task", id as usize))
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(50.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke.opacity(0.3))
            .role(Role::Button)
            .aria_label(SharedString::from(format!(
                "{}任务：{}",
                if done { "已完成" } else { "未完成" },
                task.title
            )))
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.accent_soft()))
            .hover(move |style| style.bg(p.hover))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.selected_task = Some(id);
                this.details_open = true;
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    this.select_task(id, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_task_menu(id, event.position, window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id(("matrix-check", id as usize))
                    .flex_shrink_0()
                    .flex()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        this.toggle_task(id, done, cx);
                    }))
                    .child(widgets::checkbox_sized(&p, done, priority_ring, 18.)),
            )
            .child(content)
            .child(
                div()
                    .flex_shrink_0()
                    .opacity(if favorite { 1. } else { 0. })
                    .group_hover(
                        group,
                        move |style| {
                            if favorite { style } else { style.opacity(1.) }
                        },
                    )
                    .child(
                        widgets::icon_button(
                            &p,
                            ("matrix-fav", id as usize),
                            icons::STAR,
                            24.,
                            favorite,
                        )
                        .when(favorite, |style| {
                            style.text_color(Hsla::from(rgb(FAVORITE_COLOR)))
                        })
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _window, cx| {
                                cx.stop_propagation();
                                this.set_favorite(id, !favorite, cx);
                            },
                        )),
                    ),
            )
            .into_any_element()
    }

    // ───────────────────────────── 渲染：详情面板 ─────────────────────────────

    /// 右侧详情区：选中任务时挂独立 `DetailDrawer`（内联 348 模式，全字段可编辑），
    /// 未选中时给一张空态卡。
    ///
    /// 旧的内联只读实现（`detail_data` + 手搓字段网格）已随 `views/detail.rs`
    /// 接通删除——两条渲染路径并存会让字段改动漏改一处。
    fn details_pane(
        &mut self,
        p: &Palette,
        width: Pixels,
        progress: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let inner: AnyElement =
            if let (Some(_), Some(view)) = (self.selected_task, self.detail_view.clone()) {
                view.into_any_element()
            } else {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px(px(SPACE_XL))
                            .text_center()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("选中左侧任务查看详情"),
                    )
                    .into_any_element()
            };
        // R2：内容从右侧 24px 滑入并淡入；关闭时随宽度收缩同步退场。
        // Argus widgets.rs 1812-1828：位移按设备像素取整，避免动画期间正文发虚。
        let slide = window.pixel_snap_point(point(px(24. * (1. - progress)), px(0.)));
        let inner = div()
            .relative()
            .left(slide.x)
            .h_full()
            .w_full()
            .child(inner);
        let focused = self.details_resize_focus.is_focused(window);
        div()
            .relative()
            .flex_shrink_0()
            .h_full()
            .w(width)
            .opacity(progress)
            .overflow_hidden()
            .border_l_1()
            .border_color(p.stroke)
            .child(inner)
            .child(
                // 左缘 6px 拖拽热区（Argus 详情面板 248–520，双击复位）。
                // R3：可聚焦，←/→ 步进 16、Home/End 到上下限。
                div()
                    .id("details-resize-handle")
                    .absolute()
                    .left(px(-3.))
                    .top_0()
                    .bottom_0()
                    .w(px(6.))
                    .track_focus(&self.details_resize_focus)
                    .when(focused, |style| style.bg(p.accent.opacity(0.45)))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            window.focus(&this.details_resize_focus, cx);
                            this.details_drag =
                                Some((f32::from(event.position.x), this.details_width));
                            cx.stop_propagation();
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                        let Some((start_x, start_width)) = this.details_drag else {
                            return;
                        };
                        let next = theme::clamp_details_width(
                            start_width + start_x - f32::from(event.position.x),
                            f32::from(window.viewport_size().width),
                        );
                        if (next - this.details_width).abs() > 0.5 {
                            this.details_width = next;
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_details_drag(cx)),
                    )
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            this.details_width = theme::DETAILS_WIDTH;
                            this.end_details_drag(cx);
                        }
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let next = match event.keystroke.key.as_str() {
                            "left" => Some(this.details_width + 16.),
                            "right" => Some(this.details_width - 16.),
                            "home" => Some(theme::DETAILS_MIN_WIDTH),
                            "end" => Some(theme::DETAILS_MAX_WIDTH),
                            _ => None,
                        };
                        let Some(next) = next else {
                            return;
                        };
                        this.details_width = theme::clamp_details_width(
                            next,
                            f32::from(window.viewport_size().width),
                        );
                        this.persist_details_width();
                        cx.stop_propagation();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// 结束详情拖拽并落盘宽度；无拖拽时是空操作。
    fn end_details_drag(&mut self, cx: &mut Context<Self>) {
        if self.details_drag.take().is_some() {
            self.persist_details_width();
            cx.notify();
        }
    }

    fn persist_details_width(&self) {
        let mut settings = settings::load();
        settings.details_width = self.details_width;
        settings::save_debounced(&settings);
    }

    // ───────────────────────────── 渲染：统计 ─────────────────────────────

    // ───────────────────────────── 渲染：回收站 ─────────────────────────────

    fn trash_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let retention = match self.trash_retention {
            0 => "永久保留（不自动清理）".to_string(),
            days => format!("{days} 天后自动清理"),
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .child(widgets::icon(icons::TRASH, 16., p.danger))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("回收站"),
            )
            .child(widgets::count_pill(&p, self.trash.len().to_string()))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(retention),
            )
            .child(div().flex_1())
            .child(
                widgets::button(&p, "trash-refresh", "刷新", ButtonKind::Ghost).on_click(
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_trash(cx)),
                ),
            )
            .when(self.trash_retention > 0, |header| {
                header.child(
                    widgets::button(&p, "trash-clean-expired", "清理已过期", ButtonKind::Ghost)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            if this.expired_trash_ids().is_empty() {
                                this.notice = Some("没有已过保留期的条目".into());
                                cx.notify();
                                return;
                            }
                            this.confirm = Some(Confirm {
                                title: "清理过期任务",
                                message: format!(
                                    "立即执行一次保留期清理（等价于后台守护每 60 秒的一轮）。只物理删除已超过 {} 天保留期的任务。确认后还需再确认一次才会真正执行。",
                                    this.trash_retention
                                ),
                                label: "继续",
                                kind: ConfirmKind::PurgeExpired,
                                hold_seconds: 3,
                    danger: true,
                            });
                            cx.notify();
                        })),
                )
            });
        let mut header = header;
        if !self.trash.is_empty() {
            header = header.child(
                widgets::button(&p, "trash-purge-all", "清空回收站", ButtonKind::DangerGhost)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.confirm = Some(Confirm {
                            title: "清空回收站",
                            message: format!(
                                "确定要清空回收站中的 {} 个任务吗？任务及其子任务、评论、提醒将一并被清除。确认后还需再确认一次才会真正执行。",
                                this.trash.len()
                            ),
                            label: "继续",
                            kind: ConfirmKind::PurgeAll,
                            hold_seconds: 3,
                    danger: true,
                        });
                        cx.notify();
                    })),
            );
        }

        let batch_bar: Option<AnyElement> = if self.trash_selected.is_empty() {
            None
        } else {
            let count = self.trash_selected.len();
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(p.stroke)
                    .bg(p.accent_soft())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.ink)
                            .child(format!("已选 {count} 项")),
                    )
                    .child(div().flex_1())
                    .child(
                        widgets::button(
                            &p,
                            "trash-restore-selected",
                            "恢复选中",
                            ButtonKind::Ghost,
                        )
                        .h(px(26.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                let count = this.trash_selected.len();
                                this.confirm = Some(Confirm {
                                    title: "恢复所选任务",
                                    message: format!("{count} 个任务会回到列表。确定恢复？"),
                                    label: "恢复",
                                    kind: ConfirmKind::RestoreTrashSelected,
                                    hold_seconds: 0,
                                    danger: false,
                                });
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::button(
                            &p,
                            "trash-purge-selected",
                            "彻底删除",
                            ButtonKind::DangerGhost,
                        )
                        .h(px(26.))
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.confirm = Some(Confirm {
                                    title: "彻底删除选中项",
                                    message: "选中条目将被彻底删除，无法恢复。确定继续？".into(),
                                    label: "彻底删除",
                                    kind: ConfirmKind::PurgeSelected,
                                    hold_seconds: 3,
                                    danger: true,
                                });
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        widgets::button(&p, "trash-clear-selected", "取消", ButtonKind::Ghost)
                            .h(px(26.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.trash_selected.clear();
                                cx.notify();
                            })),
                    )
                    .into_any_element(),
            )
        };

        let body: AnyElement = if self.trash.is_empty() {
            widgets::empty_state(
                &p,
                icons::TRASH,
                "回收站是空的",
                "删除的任务会先来到这里，保留期内可以随时恢复。",
            )
            .into_any_element()
        } else {
            let (tasks, sizes) = {
                if let Some((cached_gen, tasks, sizes)) = self.trash_cache.borrow().as_ref()
                    && *cached_gen == self.trash_gen
                {
                    (tasks.clone(), sizes.clone())
                } else {
                    let tasks = std::rc::Rc::new(self.trash.clone());
                    let sizes = std::rc::Rc::new(
                        (0..tasks.len())
                            .map(|_| size(px(1280.), px(44.)))
                            .collect::<Vec<_>>(),
                    );
                    *self.trash_cache.borrow_mut() =
                        Some((self.trash_gen, tasks.clone(), sizes.clone()));
                    (tasks, sizes)
                }
            };
            let tasks_for_render = tasks.clone();
            // 行高固定 44：总高按行数直接算，不再遍历 sizes。
            let content_height = tasks.len() as f32 * 44.;
            let list = v_virtual_list(
                cx.entity(),
                "trash-rows",
                sizes,
                move |this, range, _window, cx| {
                    range
                        .map(|index| this.render_trash_row(&tasks_for_render, index, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.trash_scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            div()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.trash_scroll,
                    &self.trash_scroll,
                    cx.entity().entity_id(),
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar("trash-scrollbar", &self.trash_scroll, p.dark)
                        .content(px(content_height)),
                )
                .into_any_element()
        };

        let mut card = widgets::card(&p)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(header);
        if let Some(batch_bar) = batch_bar {
            card = card.child(batch_bar);
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(12.))
            .py(px(12.))
            .child(card.child(body))
            .into_any_element()
    }

    /// 回收站虚拟列表单行（44 高；保留期/过期态按当前时间计算）。
    fn render_trash_row(
        &self,
        tasks: &[TodoTask],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current(cx);
        let Some(task) = tasks.get(index) else {
            return div().into_any_element();
        };
        let id = task.id;
        let deleted = task
            .deleted_at
            .map(date_utils::format_date_time)
            .unwrap_or_else(|| "—".into());
        let selected = self.trash_selected.contains(&id);
        let expired = self.trash_retention > 0
            && task
                .deleted_at
                .is_some_and(|at| at < self.now_ms() - self.trash_retention * DAY_MS);
        div()
            .id(("trash-row", id as usize))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(44.))
            .px(px(12.))
            .border_b_1()
            .border_color(p.stroke)
            .when(selected, |row| row.bg(p.accent_soft()))
            .hover(move |style| style.bg(p.hover))
            .child(
                div()
                    .id(("trash-check", id as usize))
                    .w(px(24.))
                    .child(widgets::checkbox(&p, selected, p.accent))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                        let shift = match event {
                            ClickEvent::Mouse(click) => click.down.modifiers.shift,
                            _ => false,
                        };
                        this.toggle_trash_selected(id, shift, cx);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .text_color(p.muted)
                    .child(task.title.clone()),
            )
            .child(
                div()
                    .w(px(150.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(if expired { p.danger } else { p.faint })
                    .child(if self.trash_retention <= 0 {
                        deleted
                    } else if expired {
                        format!("{deleted} · 已过期")
                    } else {
                        let remaining = task
                            .deleted_at
                            .map(|at| self.trash_retention - (self.now_ms() - at) / DAY_MS);
                        match remaining {
                            Some(days) if days > 0 => format!("{deleted} · 剩 {days} 天"),
                            _ => deleted,
                        }
                    }),
            )
            .child(
                widgets::button(
                    &p,
                    ("trash-restore", id as usize),
                    "恢复",
                    ButtonKind::Ghost,
                )
                .h(px(28.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.confirm = Some(Confirm {
                        title: "恢复任务",
                        message: "恢复后任务回到原列表与回收站之外的位置。确定恢复？".into(),
                        label: "恢复",
                        kind: ConfirmKind::RestoreTrash(id),
                        hold_seconds: 0,
                        danger: false,
                    });
                    cx.notify();
                })),
            )
            .child(
                widgets::button(
                    &p,
                    ("trash-purge", id as usize),
                    "彻底删除",
                    ButtonKind::DangerGhost,
                )
                .h(px(28.))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.confirm = Some(Confirm {
                        title: "彻底删除",
                        message: "彻底删除后无法恢复，也不会再进入同步墓碑。确定继续？".into(),
                        label: "彻底删除",
                        kind: ConfirmKind::Purge(id),
                        hold_seconds: 0,
                        danger: true,
                    });
                    cx.notify();
                })),
            )
            .into_any_element()
    }

    // ───────────────────────────── 渲染：设置 / 关于 ─────────────────────────────

    fn about_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut nav = div()
            .w(px(theme::NAV_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(8.))
            .border_r_1()
            .border_color(p.stroke)
            .child(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .pb(px(12.))
                    .text_size(crate::theme::font(FONT_XXL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("关于"),
            );
        for tab in AboutTab::ALL {
            let selected = self.about_tab == tab;
            let mut row = div()
                .id(("about-tab", tab as usize))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .px(px(8.))
                .rounded(px(RADIUS_MENU))
                .text_size(crate::theme::font(FONT_XS))
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.about_tab = tab;
                    cx.notify();
                }))
                .child(widgets::icon(
                    tab.icon(),
                    ICON_SM,
                    if selected { p.accent } else { p.muted },
                ))
                .child(tab.label());
            row = if selected {
                row.bg(p.accent_soft()).text_color(p.accent)
            } else {
                row.text_color(p.ink)
            };
            nav = nav.child(row);
        }

        let content: AnyElement = match self.about_tab {
            AboutTab::Info => self.about_info(&p),
            AboutTab::Changelog => Self::about_changelog(&p),
            AboutTab::Licenses => Self::about_licenses(&p),
            AboutTab::Components => self.about_components(&p, cx),
        };

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(nav)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .id("about-scroll")
                    .overflow_y_scroll()
                    .px(px(24.))
                    .py(px(24.))
                    .child(content),
            )
            .into_any_element()
    }

    /// 关于 → 应用信息：品牌块 + 信息行 + 产品能力。
    fn about_info(&self, p: &Palette) -> AnyElement {
        // 用已在内存的加密状态，避免每帧对主密码文件做一次磁盘 stat。
        let encrypted = self.encrypted;
        let rows = [
            ("应用名称", "循迹（Orbit）".to_string()),
            ("版本号", format!("v{VERSION}")),
            (
                "数据库模式",
                if encrypted {
                    "加密（SQLCipher）".to_string()
                } else {
                    "明文（SQLite）".to_string()
                },
            ),
            ("技术栈", "Rust · GPUI 0.11 · GPUI Kit 0.11".to_string()),
            ("界面框架", "GPUI Kit 组件 + 自绘原语".to_string()),
        ];
        let last = rows.len() - 1;
        let mut info = widgets::card(p).w_full().max_w(px(640.));
        for (index, (label, value)) in rows.into_iter().enumerate() {
            let mut row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .h(px(44.))
                .px(px(16.))
                .text_size(crate::theme::font(FONT_XS));
            if index != last {
                row = row.border_b_1().border_color(p.stroke);
            }
            info = info.child(
                row.child(div().text_color(p.muted).child(label)).child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(value),
                ),
            );
        }

        let mut features: Vec<AnyElement> = Vec::new();
        for (icon, title, desc) in [
            (
                icons::LIST,
                "本地优先",
                "待办数据存在本机 SQLCipher 数据库里，不注册账号。",
            ),
            (
                icons::CALENDAR_CLOCK,
                "日期与重复",
                "快速添加支持「明天下午 3 点」「每天」「每周一」等口语。",
            ),
            (
                icons::TAG,
                "项目与标签",
                "按项目清单组织任务，星标进入收藏，回收站保留删除记录。",
            ),
            (
                "icons/cloud.svg",
                "云同步与备份",
                "WebDAV / S3 / 阿里云 OSS 加密同步，本地全量备份与恢复。",
            ),
        ] {
            features.push(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .py(px(8.))
                    .child(widgets::icon(icon, 16., p.accent))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.ink)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(desc),
                            ),
                    )
                    .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(img(APP_ICON).size(px(80.)))
            .child(
                div()
                    .font_family(theme::fonts::display())
                    .text_size(crate::theme::font(FONT_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("循迹"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("桌面优先 · 本地优先 · 端到端加密"),
            )
            .child(widgets::pill(
                format!("v{VERSION}"),
                p.accent.opacity(0.12),
                p.accent,
            ))
            .child(
                div()
                    .mt(px(16.))
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.))
                    .child(info)
                    .child(
                        widgets::card(p)
                            .w_full()
                            .max_w(px(640.))
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .children(features),
                    ),
            )
            .into_any_element()
    }

    /// 关于 → 更新日志：core `models::changelog` 全量（与桌面/移动同源）。
    fn about_changelog(p: &Palette) -> AnyElement {
        // core 的版本表是编译期常量：进程内缓存一份，滚动时不再逐帧深拷贝。
        static VERSIONS: std::sync::OnceLock<Vec<orbit_core::models::changelog::ChangelogVersion>> =
            std::sync::OnceLock::new();
        let versions = VERSIONS.get_or_init(orbit_core::models::changelog::all);
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .max_w(px(760.));
        for version in versions.iter() {
            let mut card = widgets::card(p)
                .w_full()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(6.));
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(format!("v{}", version.version)),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(version.date.clone()),
                    ),
            );
            if !version.summary.is_empty() {
                card = card.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(version.summary.clone()),
                );
            }
            for change in &version.changes {
                let (label, color) = match change.category {
                    orbit_core::models::changelog::ChangelogCategory::Feature => ("新增", p.accent),
                    orbit_core::models::changelog::ChangelogCategory::Fix => ("修复", p.danger),
                    orbit_core::models::changelog::ChangelogCategory::Refactor => ("优化", p.muted),
                    orbit_core::models::changelog::ChangelogCategory::Chore => ("其他", p.faint),
                };
                card = card.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .py(px(2.))
                        .child(widgets::pill(label, color.opacity(0.12), color))
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.ink)
                                .child(change.description.clone()),
                        ),
                );
            }
            list = list.child(card);
        }
        list.into_any_element()
    }

    /// 关于 → 开源许可：GPUI 壳实际依赖的许可清单。
    fn about_licenses(p: &Palette) -> AnyElement {
        let mut card = widgets::card(p).w_full().max_w(px(760.));
        let last = crate::about_data::LICENSES.len().saturating_sub(1);
        for (index, row) in crate::about_data::LICENSES.iter().enumerate() {
            let mut item = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(48.))
                .px(px(16.))
                .hover(|style| style.bg(p.hover))
                .cursor_pointer()
                .id(("license", index))
                .on_click(move |_event, _window, cx: &mut App| cx.open_url(row.homepage))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(row.name),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.accent)
                                .child(row.homepage.trim_start_matches("https://").to_string()),
                        ),
                )
                .child(div().flex_1());
            if index != last {
                item = item.border_b_1().border_color(p.stroke);
            }
            card = card.child(item.child(widgets::pill(row.license, p.control, p.muted)));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(FONT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("开源许可"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(
                        "循迹基于以下开源项目构建，感谢原作者们的贡献。单击条目可打开项目主页。",
                    ),
            )
            .child(card)
            .into_any_element()
    }

    /// 关于 → 开源组件：GPUI 壳的 Rust 直接依赖（版本 / 许可 / 用途），
    /// 带名称/用途筛选与名称排序（Tauri 组件页同能力）。
    fn about_components(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let query = self.components_filter.read(cx).value().to_lowercase();
        let mut rows: Vec<&crate::about_data::ComponentRow> = crate::about_data::COMPONENTS
            .iter()
            .filter(|row| {
                query.is_empty()
                    || row.name.to_lowercase().contains(&query)
                    || row.description.to_lowercase().contains(&query)
                    || row.license.to_lowercase().contains(&query)
            })
            .collect();
        rows.sort_by(|a, b| {
            if self.components_sort_desc {
                b.name.cmp(a.name)
            } else {
                a.name.cmp(b.name)
            }
        });
        let mut card = widgets::card(p).w_full().max_w(px(760.));
        let last = rows.len().saturating_sub(1);
        for (index, row) in rows.iter().enumerate() {
            // F23：行可展开详情（主页 + 打开/复制链接）；筛选/排序后按名称记录展开态。
            let expanded = self.components_expanded == Some(row.name);
            let homepage = crate::about_data::component_homepage(row.name);
            let name = row.name;
            let mut block = div().flex().flex_col();
            let item = div()
                .id(("component-row", index))
                .flex()
                .items_start()
                .gap(px(12.))
                .py(px(10.))
                .px(px(16.))
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.components_expanded = if this.components_expanded == Some(name) {
                        None
                    } else {
                        Some(name)
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.ink)
                                        .child(row.name),
                                )
                                .child(widgets::pill(row.version, p.control, p.muted)),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(row.description),
                        ),
                )
                .child(widgets::pill(row.license, p.control, p.muted))
                .child(widgets::glyph(
                    if expanded {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    14.,
                ));
            block = block.child(item);
            if expanded {
                let mut detail = div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(40.))
                    .pb(px(10.))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.muted)
                    .child("主页");
                match homepage {
                    Some(url) => {
                        let url_for_open = url;
                        let url_for_copy = url;
                        detail = detail
                            .child(div().flex_1().min_w_0().truncate().child(url))
                            .child(
                                widgets::button(
                                    p,
                                    ("component-open", index),
                                    "打开主页",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |_this, _: &ClickEvent, _window, _cx| {
                                        open_url_with_shell(url_for_open);
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    ("component-copy", index),
                                    "复制链接",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |_this, _: &ClickEvent, _window, cx| {
                                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                            url_for_copy.to_string(),
                                        ));
                                    },
                                )),
                            );
                    }
                    None => {
                        detail = detail.child(div().flex_1().child("未收录主页"));
                    }
                }
                block = block.child(detail);
            }
            if index != last {
                block = block.border_b_1().border_color(p.stroke);
            }
            card = card.child(block);
        }
        if rows.is_empty() {
            card = card.child(
                div()
                    .py(px(24.))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("没有匹配的组件"),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(FONT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("开源组件"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(format!(
                        "桌面壳共 {} 个 Rust 直接依赖。",
                        crate::about_data::COMPONENTS.len()
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        div()
                            .w(px(240.))
                            .h(px(30.))
                            .rounded(px(RADIUS))
                            .border_1()
                            .border_color(p.stroke)
                            .px(px(SPACE_SM))
                            .child(
                                crate::ui::field::input(&self.components_filter)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    )
                    .child(
                        widgets::button(
                            p,
                            "components-sort",
                            if self.components_sort_desc {
                                "名称 Z→A"
                            } else {
                                "名称 A→Z"
                            },
                            ButtonKind::Ghost,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.components_sort_desc = !this.components_sort_desc;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(card)
            .into_any_element()
    }

    // ───────────────────────────── 渲染：门控与浮层 ─────────────────────────────

    fn center_card(&self, p: &Palette, children: Vec<AnyElement>) -> AnyElement {
        div()
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .bg(p.background)
            .child(
                widgets::card(p)
                    .w(px(380.))
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(children),
            )
            .into_any_element()
    }

    fn checking_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        self.center_card(
            &p,
            vec![
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(img(APP_ICON).size(px(28.)))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child("正在打开本地数据库…"),
                    )
                    .into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child("首次启动需要解密并加载 SQLCipher 数据库。")
                    .into_any_element(),
            ],
        )
    }

    fn unlock_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut children: Vec<AnyElement> = vec![
            div()
                .size(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_CARD))
                .bg(p.accent_soft())
                .child(widgets::icon("icons/lock.svg", 20., p.accent))
                .into_any_element(),
            div()
                .text_size(crate::theme::font(FONT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child("解锁循迹")
                .into_any_element(),
            div()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child("输入主密码以解密本地数据库。密码只在本机校验。")
                .into_any_element(),
            div()
                .h(px(32.))
                .rounded(px(RADIUS))
                .border_1()
                .border_color(p.stroke)
                .bg(p.control)
                .px(px(8.))
                .flex()
                .items_center()
                .child(
                    crate::ui::field::input(&self.password)
                        .appearance(false)
                        .bordered(false),
                )
                .into_any_element(),
        ];
        if let Some(error) = &self.error {
            children.push(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error.clone())
                    .into_any_element(),
            );
        }
        children.push(
            div()
                .flex()
                .justify_end()
                .child(
                    widgets::button(&p, "unlock-button", "解锁", ButtonKind::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.attempt_unlock(window, cx)
                        }),
                    ),
                )
                .into_any_element(),
        );
        self.center_card(&p, children)
    }

    fn boot_failed_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        self.center_card(
            &p,
            vec![
                widgets::icon("icons/triangle-alert.svg", 24., p.danger).into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("启动失败")
                    .into_any_element(),
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(self.error.clone().unwrap_or_else(|| "未知错误".into()))
                    .into_any_element(),
                div()
                    .flex()
                    .justify_end()
                    .child(
                        widgets::button(&p, "boot-retry", "重试", ButtonKind::Primary).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| this.start_boot(cx)),
                        ),
                    )
                    .into_any_element(),
            ],
        )
    }

    /// 快捷键帮助面板（`?` 呼出；Esc / 点遮罩关闭）。
    fn shortcut_help_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if !self.help_open {
            return div().into_any_element();
        }
        let p = *p;

        let mut card = div()
            .relative()
            .w(px(560.))
            .max_h(px(560.))
            .flex()
            .flex_col()
            .gap(px(SPACE_LG))
            .p(px(SPACE_XL))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke)
            .bg(p.flyout);
        card = card.child(
            div()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child("键盘快捷键"),
                )
                .child(
                    widgets::icon_button(&p, "help-close", icons::X, 24., false).on_click(
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.help_open = false;
                            cx.notify();
                        }),
                    ),
                ),
        );
        for (title, entries) in logic::SHORTCUT_GROUPS {
            let mut group = div().flex().flex_col().gap(px(2.)).child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.faint)
                    .child(*title),
            );
            for (keys, action) in *entries {
                group = group.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_LG))
                        .h(px(26.))
                        .child(div().w(px(148.)).child(widgets::kbd(&p, *keys)))
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(*action),
                        ),
                );
            }
            card = card.child(group);
        }

        let close = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.help_open = false;
            cx.notify();
        });
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("help-scrim")
                    .absolute()
                    .inset_0()
                    .bg(p.scrim)
                    .on_click(close)
                    .with_animation(
                        "help-scrim-in",
                        Animation::new(motion::duration(motion::FAST)),
                        |scrim, delta| scrim.opacity(delta),
                    ),
            )
            .child(card.with_animation(
                "help-card-in",
                Animation::new(motion::duration(motion::SLOW)),
                |card, delta| {
                    let settle = motion::dialog_settle();
                    let scale = 1. - 0.04 * (1. - settle(delta));
                    let opacity = (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            ))
            .into_any_element()
    }

    /// 右键「添加评论」弹层（多行输入 + 取消/保存）。
    fn comment_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.comment_target.is_none() {
            return div().into_any_element();
        }
        let input = self.comment_input.clone();
        div()
            .id("comment-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close_comment(cx)))
            .child(div().absolute().inset_0().bg(p.scrim).with_animation(
                "comment-scrim-in",
                Animation::new(motion::duration(motion::FAST)),
                |scrim, delta| scrim.opacity(delta),
            ))
            .child(
                div()
                    .id("comment-card")
                    .w(px(420.))
                    .p(px(20.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(p.stroke_strong)
                    .bg(p.flyout)
                    .on_click(cx.listener(|_, _: &ClickEvent, _window, _cx| {}))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("添加评论"),
                    )
                    .child(
                        div()
                            .rounded(px(RADIUS))
                            .border_1()
                            .border_color(p.stroke)
                            .p(px(8.))
                            .child(
                                Textarea::new(&input)
                                    .appearance(false)
                                    .bordered(false)
                                    .text_size(crate::theme::font(FONT_SM))
                                    .h(px(96.)),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                widgets::button(p, "comment-cancel", "取消", ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.close_comment(cx)
                                    })),
                            )
                            .child(
                                widgets::button(p, "comment-save", "保存", ButtonKind::Primary)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.save_comment(cx)
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// 关闭确认弹层：先播 167ms 退场（卡片淡出 + 下移 6px、遮罩淡出），再清空。
    fn close_confirm(&mut self, cx: &mut Context<Self>) {
        if self.confirm.is_none() || self.confirm_leaving {
            return;
        }
        self.confirm_leaving = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                // Argus presence.rs：卡片淡出 100ms 完成即移除（不再多拦 67ms）。
                .timer(std::time::Duration::from_millis(100))
                .await;
            this.update(cx, |this, cx| {
                if this.confirm_leaving {
                    this.confirm = None;
                    this.confirm_leaving = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 执行确认动作（按钮与 Enter 共用）。
    fn run_confirm(&mut self, kind: ConfirmKind, cx: &mut Context<Self>) {
        self.confirm = None;
        match kind {
            ConfirmKind::DeleteTask(id) => self.delete_task(id, cx),
            ConfirmKind::DeleteSelected => self.delete_selected(cx),
            ConfirmKind::Purge(id) => self.purge_task(id, cx),
            // 清空回收站两段：第一段只读后果，倒计时走完才进第二段（真删）。
            ConfirmKind::PurgeAll => {
                self.confirm = Some(Confirm {
                    title: "再次确认：清空回收站",
                    message: format!(
                        "即将永久删除 {} 个任务及其子任务、评论、提醒。执行后仅剩 5 秒撤销窗口。",
                        self.trash.len()
                    ),
                    label: "清空回收站",
                    kind: ConfirmKind::PurgeAllFinal,
                    hold_seconds: 3,
                    danger: true,
                });
                // 第二段重新起算冷静期（open 转变检测会重置起点并挂走字计时器）。
                self.confirm_was_open = false;
            }
            ConfirmKind::PurgeAllFinal => self.purge_all(cx),
            ConfirmKind::PurgeSelected => {
                let ids: Vec<i64> = self.trash_selected.iter().copied().collect();
                self.purge_many(ids, cx);
            }
            ConfirmKind::PurgeExpired => {
                self.confirm = Some(Confirm {
                    title: "再次确认：清理过期任务",
                    message: format!(
                        "确认后将物理删除已超过 {} 天保留期的任务，该操作不可撤销。",
                        self.trash_retention
                    ),
                    label: "立即清理",
                    kind: ConfirmKind::PurgeExpiredFinal,
                    hold_seconds: 3,
                    danger: true,
                });
                self.confirm_was_open = false;
            }
            ConfirmKind::PurgeExpiredFinal => {
                let ids = self.expired_trash_ids();
                self.purge_expired(ids, cx);
            }
            ConfirmKind::RestoreTrash(id) => self.restore_trash(id, cx),
            ConfirmKind::RestoreTrashSelected => {
                let ids: Vec<i64> = self.trash_selected.iter().copied().collect();
                self.restore_many(ids, cx);
            }
            ConfirmKind::DeleteProject(id) => self.delete_project_confirmed(id, cx),
        }
        cx.notify();
    }

    fn confirm_overlay(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(confirm) = &self.confirm else {
            return div().into_any_element();
        };
        // Argus dialogs/frame.rs 662-707：卡片随视口限高，body 超出滚动。
        let body_max = (f32::from(window.viewport_size().height) - 180.).max(120.);
        let kind = confirm.kind;
        let title = confirm.title;
        let message = confirm.message.clone();
        let label = confirm.label;
        // 冷静期剩余秒数（0 = 可确认）。按四舍五入向上取整，开层即显示满格秒数。
        let hold = confirm.hold_seconds;
        let elapsed = self.confirm_started.elapsed().as_secs_f32();
        let remaining = (f32::from(hold) - elapsed).ceil().max(0.) as u8;

        let scrim = if self.confirm_leaving {
            // Argus dialogs/scrim.rs：线性 ramp；presence 100ms 后整体移除。
            div().absolute().inset_0().bg(p.scrim).with_animation(
                "confirm-scrim-exit",
                Animation::new(std::time::Duration::from_millis(100)),
                |layer, delta| layer.opacity(1. - delta),
            )
        } else {
            div().absolute().inset_0().bg(p.scrim).with_animation(
                "confirm-scrim-enter",
                Animation::new(motion::duration(motion::FAST)),
                |layer, delta| layer.opacity(delta),
            )
        };
        // Argus 对话框：420 宽，正文 pt22/px24/pb20/gap10，标题 20 display/500，
        // body 13；footer px24/py16 + 上边框 + layer 底；主按钮在前。
        let card = div()
            .id("confirm-card")
            .relative()
            .flex()
            .flex_col()
            .w(px(420.))
            .overflow_hidden()
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .shadow(motion::dialog_shadow(p.dark))
            // K12：容器级焦点圈定（Tab/Shift+Tab 只在取消/确认两钮间循环），
            // 并按 AccessKit 标注 AlertDialog 语义与标题。
            .focus_trap("confirm-dialog", &self.confirm_focus)
            .role(Role::AlertDialog)
            .aria_label(title)
            // 卡片内点击不得冒泡到遮罩（否则点正文空白也会关窗）。
            .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => {
                        this.close_confirm(cx);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        if remaining == 0 {
                            this.run_confirm(kind, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .pt(px(22.))
                    .px(px(24.))
                    .pb(px(20.))
                    .child(
                        div()
                            .font(theme::fonts::display_font())
                            .text_size(crate::theme::font(FONT_XXL))
                            .font_weight(FontWeight(500.))
                            .text_color(p.ink)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("confirm-body")
                            .text_size(crate::theme::font(FONT_SM))
                            .text_color(p.muted)
                            .max_h(px(body_max))
                            .overflow_y_scroll()
                            .child(message),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .px(px(24.))
                    .py(px(16.))
                    .border_t_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .child(if remaining > 0 {
                        widgets::button(
                            p,
                            "confirm-ok",
                            format!("请阅读后果（{remaining}s）"),
                            ButtonKind::Secondary,
                        )
                        .min_w(px(96.))
                        .opacity(0.55)
                    } else {
                        let button_kind = if confirm.danger {
                            ButtonKind::Danger
                        } else {
                            ButtonKind::Primary
                        };
                        widgets::button(p, "confirm-ok", label, button_kind)
                            .min_w(px(96.))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                                this.run_confirm(kind, cx)
                            }))
                    })
                    .child(
                        widgets::button(p, "confirm-cancel", "取消", ButtonKind::Secondary)
                            .min_w(px(96.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.close_confirm(cx);
                            })),
                    ),
            );
        // 入/退场按 Argus `dialogs/presence.rs`：96%→100% 落位（250ms，settle 曲线），
        // 淡入在前 83ms 完成；退场 167ms 回缩到 96%，淡出在前 100ms 完成。
        // vendor 的 live transform 让阴影/底/内容整体缩放，且不改变布局。
        let settle = motion::dialog_settle();
        let card = if self.confirm_leaving {
            card.with_animation(
                "confirm-card-exit",
                Animation::new(motion::duration(motion::FAST)),
                move |card, delta| {
                    let scale = 1. - 0.04 * settle(delta);
                    let opacity = 1. - (delta * motion::FAST.as_secs_f32() / 0.100).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            )
        } else {
            card.with_animation(
                "confirm-card-enter",
                Animation::new(motion::duration(motion::SLOW)),
                move |card, delta| {
                    let scale = 1. - 0.04 * (1. - settle(delta));
                    let opacity = (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            )
        };
        div()
            .id("confirm-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.close_confirm(cx);
            }))
            .child(scrim)
            .child(card)
            .into_any_element()
    }

    /// 项目编辑弹层：名称 / 颜色 / 上级文件夹 / 回顾节奏（Tauri 项目编辑同字段）。
    fn project_edit_overlay(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.edit_project.clone() else {
            return div().into_any_element();
        };
        let projects = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.projects.clone())
            .unwrap_or_default();
        let parent_title = state
            .parent_uuid
            .as_ref()
            .and_then(|uuid| {
                projects
                    .iter()
                    .find(|project| &project.uuid == uuid)
                    .map(|project| project.title.clone())
            })
            .unwrap_or_else(|| "顶层".to_string());

        // Argus 菜单项：顶层 + 其余项目（排除自身）。
        let parent_entity = cx.entity().downgrade();
        let self_id = state.id;
        let current_parent = state.parent_uuid.clone();
        let mut parent_items = Vec::new();
        {
            let top = parent_entity.clone();
            parent_items.push(
                OrbitMenuItem::new("顶层")
                    .checked(current_parent.is_none())
                    .on_click(move |_window, cx| {
                        let _ = top.update(cx, |this, cx| {
                            if let Some(edit) = this.edit_project.as_mut() {
                                edit.parent_uuid = None;
                            }
                            cx.notify();
                        });
                    }),
            );
        }
        for project in projects.iter().filter(|project| project.id != self_id) {
            let parent = parent_entity.clone();
            let uuid = project.uuid.clone();
            let checked = current_parent
                .as_deref()
                .is_some_and(|current| current == project.uuid);
            parent_items.push(
                OrbitMenuItem::new(project.title.clone())
                    .checked(checked)
                    .on_click(move |_window, cx| {
                        let uuid = uuid.clone();
                        let _ = parent.update(cx, |this, cx| {
                            if let Some(edit) = this.edit_project.as_mut() {
                                edit.parent_uuid = Some(uuid.clone());
                            }
                            cx.notify();
                        });
                    }),
            );
        }

        let mut card = div()
            .id("edit-project-card")
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(RADIUS_CARD))
            .border_1()
            .border_color(p.stroke_strong)
            .bg(p.flyout)
            .on_click(cx.listener(|_, _: &ClickEvent, _window, _cx| {}))
            .child(
                div()
                    .text_size(crate::theme::font(FONT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("编辑项目"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "名称"))
                    .child(
                        div()
                            .h(px(CONTROL_HEIGHT))
                            .px(px(8.))
                            .rounded(px(RADIUS))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .flex()
                            .items_center()
                            .child(
                                crate::ui::field::input(&self.edit_project_title)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "颜色"))
                    .child({
                        let mut swatches = div().flex().items_center().gap(px(6.));
                        for (index, color) in PROJECT_COLORS.iter().enumerate() {
                            let selected = state.hex_color.eq_ignore_ascii_case(color);
                            swatches = swatches.child(
                                div()
                                    .id(("project-color", index))
                                    .size(px(22.))
                                    .rounded(px(RADIUS))
                                    .border_2()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(project_color(color))
                                    .cursor_pointer()
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            if let Some(edit) = this.edit_project.as_mut() {
                                                edit.hex_color = color.to_string();
                                                cx.notify();
                                            }
                                        },
                                    )),
                            );
                        }
                        swatches
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(widgets::section_label(p, "上级文件夹"))
                    .child({
                        let trigger_bounds = crate::ui::menu::trigger_bounds();
                        let slot = trigger_bounds.clone();
                        Button::new("edit-project-parent")
                            .ghost()
                            .compact()
                            .rounded(px(RADIUS))
                            .label(parent_title)
                            .icon(widgets::icon(icons::CHEVRON_DOWN, 12., p.muted))
                            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_menu_at(
                                    crate::ui::menu::trigger_anchor(&trigger_bounds, window),
                                    parent_items.clone(),
                                    window,
                                    cx,
                                );
                            }))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(widgets::section_label(p, "回顾节奏"))
                    .child({
                        let mut choices = div().flex().items_center().gap(px(4.));
                        for (days, label) in REVIEW_CHOICES {
                            let selected = state.review_days == days;
                            choices = choices.child(
                                div()
                                    .id(("review-choice", days as usize))
                                    .h(px(26.))
                                    .px(px(10.))
                                    .rounded(px(RADIUS))
                                    .border_1()
                                    .border_color(if selected { p.accent } else { p.stroke })
                                    .bg(if selected { p.accent_soft() } else { p.control })
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(if selected { p.accent } else { p.muted })
                                    .cursor_pointer()
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            if let Some(edit) = this.edit_project.as_mut() {
                                                edit.review_days = days;
                                                cx.notify();
                                            }
                                        },
                                    ))
                                    .child(label),
                            );
                        }
                        choices
                    }),
            );

        if let Some(error) = &state.error {
            card = card.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.danger)
                    .child(error.clone()),
            );
        }
        card = card.child(
            div()
                .mt(px(4.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    widgets::button(p, "edit-project-cancel", "取消", ButtonKind::Secondary)
                        .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.edit_project = None;
                            cx.notify();
                        })),
                )
                .child(
                    widgets::button(p, "edit-project-save", "保存", ButtonKind::Primary).on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.save_project_edit(window, cx)
                        }),
                    ),
                ),
        );

        div()
            .id("edit-project-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.edit_project = None;
                cx.notify();
            }))
            .child(div().absolute().inset_0().bg(p.scrim).with_animation(
                "edit-project-scrim-in",
                Animation::new(motion::duration(motion::FAST)),
                |scrim, delta| scrim.opacity(delta),
            ))
            .child(card.with_animation(
                "edit-project-card-in",
                Animation::new(motion::duration(motion::SLOW)),
                |card, delta| {
                    let settle = motion::dialog_settle();
                    let scale = 1. - 0.04 * (1. - settle(delta));
                    let opacity = (delta * motion::SLOW.as_secs_f32() / 0.083).clamp(0., 1.);
                    card.paint_transform(gpui_kit::LiveTransformValue::zoom(scale, opacity))
                },
            ))
            .into_any_element()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TableLayout {
    List,
    Table,
}

impl Render for OrbitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let probes = probe_env();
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
                "window={}x{} first_frame_ms={} titlebar={} tabs={} status={} nav={} details={} row={} group_header={} table_header={}",
                bounds.size.width,
                bounds.size.height,
                first_frame_ms,
                theme::TOOLBAR_HEIGHT,
                theme::TAB_BAR_HEIGHT,
                theme::STATUS_HEIGHT,
                theme::NAV_WIDTH,
                theme::DETAILS_WIDTH,
                ROW_HEIGHT,
                GROUP_HEADER_HEIGHT,
                TABLE_HEADER_HEIGHT,
            );
        }
        // 历史 `notice = Some(…)` 统一转成右下 Toast：文案归类 + 下一帧出现，
        // 不再常驻状态栏（旧文案不会自动消失，读起来像当前状态）。
        // 确认弹层打开：焦点交给卡片（Enter 确认 / Esc 取消），关闭后归还根。
        if self.confirm.is_some() != self.confirm_was_open {
            self.confirm_was_open = self.confirm.is_some();
            if self.confirm.is_some() {
                self.confirm_started = std::time::Instant::now();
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
                self.selected_ids = self
                    .visible_tasks()
                    .iter()
                    .take(3)
                    .map(|task| task.id)
                    .collect();
                cx.notify();
            }
            if !self.confirm_probed && probes.confirm {
                self.confirm_probed = true;
                if let Some(task) = self.visible_tasks().first().cloned() {
                    self.confirm = Some(Confirm {
                        title: "删除任务",
                        message: format!(
                            "「{}」会移入回收站，可在回收站恢复。确定删除？",
                            task.title
                        ),
                        label: "删除",
                        kind: ConfirmKind::DeleteTask(task.id),
                        hold_seconds: 0,
                        danger: true,
                    });
                    cx.notify();
                }
            }
        }
        if !self.task_menu_probed && self.phase == Phase::Ready && probes.task_menu {
            self.task_menu_probed = true;
            if let Some(task) = self.visible_tasks().first().cloned() {
                let task_id = task.id;
                self.open_task_menu(task_id, point(px(420.), px(220.)), window, cx);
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
                let sidebar = if collapsed {
                    self.sidebar_rail(cx)
                } else {
                    self.sidebar(cx)
                };
                // A8：宽度过渡（250ms；内容即时切换，容器宽度插值），
                // 展开态右缘 5px 可拖宽（双击复位 184）。
                let target = if collapsed {
                    theme::NAV_RAIL
                } else {
                    self.sidebar_width
                };
                let mut sidebar_box = div().relative().flex_shrink_0().h_full().overflow_hidden();
                sidebar_box = sidebar_box.child(sidebar);
                if !collapsed {
                    let resize_focused = self.sidebar_resize_focus.is_focused(window);
                    sidebar_box = sidebar_box.child(
                        div()
                            .id("sidebar-resize")
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            .w(px(5.))
                            .track_focus(&self.sidebar_resize_focus)
                            .role(Role::Splitter)
                            .aria_label("侧栏宽度")
                            .cursor(CursorStyle::ResizeLeftRight)
                            .when(resize_focused, |element| element.bg(p.accent.opacity(0.4)))
                            .hover(move |style| style.bg(p.accent.opacity(0.35)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                    window.focus(&this.sidebar_resize_focus, cx);
                                    this.sidebar_drag =
                                        Some((f32::from(event.position.x), this.sidebar_width));
                                    cx.stop_propagation();
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                |this, event: &MouseMoveEvent, _window, cx| {
                                    let Some((start_x, start_width)) = this.sidebar_drag else {
                                        return;
                                    };
                                    let next = theme::clamp_nav_width(
                                        start_width + f32::from(event.position.x) - start_x,
                                    );
                                    if (next - this.sidebar_width).abs() > 0.5 {
                                        this.sidebar_width = next;
                                        cx.notify();
                                    }
                                },
                            ))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                                    this.end_sidebar_drag(cx)
                                }),
                            )
                            .on_click(cx.listener(|this, event: &ClickEvent, _window, cx| {
                                if event.click_count() == 2 {
                                    this.sidebar_width = theme::NAV_WIDTH;
                                    this.sidebar_drag = Some((0., theme::NAV_WIDTH));
                                    this.end_sidebar_drag(cx);
                                }
                            }))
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
                    Page::Todo => self.todo_page(window, cx),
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
                // Argus 页面入场：250ms、侧导航 24px 纵向滑动、无淡入。用 vendor
                // 的视觉变换只移动绘制，布局不随动画重排；切页序号 0 时不播。
                let content: AnyElement = if self.page_seq == 0 {
                    content
                } else {
                    let direction = self.page_dir;
                    // Argus widgets.rs 1843：入场位移先吸到整设备像素，逐帧只搬绘制。
                    let scale = window.scale_factor();
                    content
                        .with_animation(
                            ("page-enter", self.page_seq),
                            Animation::new(motion::duration(motion::SLOW))
                                .with_easing(motion::ease_enter()),
                            move |element, progress| {
                                let shift = (1. - progress) * theme::PAGE_ENTER_SHIFT * direction;
                                let shift = (shift * scale).round() / scale;
                                div()
                                    .child(element)
                                    .paint_transform(gpui_kit::LiveTransformValue {
                                        offset: point(px(0.), px(shift)),
                                        ..Default::default()
                                    })
                                    .into_any_element()
                            },
                        )
                        .into_any_element()
                };
                let mut right = div().flex().flex_col().flex_1().min_w_0();
                // 顶部页签已撤：只有待办页保留动作工具行，其他页面直接接内容。
                if self.page == Page::Todo {
                    right = right.child(self.page_bar(window, cx));
                }
                let right = right.child(content);
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(sidebar)
                            .child(right),
                    )
                    .child(self.status_bar(cx))
                    .into_any_element()
            }
        };

        let confirm = if self.phase == Phase::Ready {
            self.confirm_overlay(&p, window, cx)
        } else {
            div().into_any_element()
        };

        let mut root_children: Vec<AnyElement> = Vec::new();
        if self.phase == Phase::Ready {
            root_children.push(self.toolbar(window, cx).into_any_element());
        }
        root_children.push(shell_body);
        root_children.push(confirm);
        root_children.push(self.project_edit_overlay(&p, cx));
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
            if let Some(undo) = self.undo_delete.clone() {
                let text = match &undo.kind {
                    UndoKind::RestoreTask { title, .. } => format!("已删除「{title}」"),
                    UndoKind::Purge { label, .. } => format!("已彻底删除 {label}"),
                    UndoKind::BatchRestoreFields { patches, label } => {
                        format!("已{label} {} 条", patches.len())
                    }
                    UndoKind::BatchRestoreDeleted { ids } => {
                        format!("已删除 {} 个任务", ids.len())
                    }
                    UndoKind::ToggleDone { prev_done, .. } => {
                        if *prev_done == 1 {
                            "已取消完成".to_string()
                        } else {
                            "已完成任务".to_string()
                        }
                    }
                };
                // Argus toast：右下 20/40、380 宽、flyout 底 + stroke_strong、
                // 无投影；pl12/pr8/py10、gap10、13px、图标 16；进 250ms 上移淡入。
                let base_bottom = theme::STATUS_HEIGHT + 9.;
                root_children.push(
                    div()
                        .absolute()
                        .right(px(20.))
                        .bottom(px(base_bottom))
                        .w(px(380.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .pl(px(12.))
                        .pr(px(8.))
                        .py(px(10.))
                        .rounded(px(RADIUS_CARD))
                        .border_1()
                        .border_color(p.stroke_strong)
                        .bg(p.flyout.opacity(1.))
                        .child(widgets::icon(icons::CHECK, 16., p.accent))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(crate::theme::font(FONT_SM))
                                .text_color(p.ink)
                                .child(text),
                        )
                        .child(
                            widgets::button_small(&p, "undo-delete", "撤销", ButtonKind::Secondary)
                                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                    this.undo_last_delete(cx)
                                })),
                        )
                        .with_animation(
                            ("undo-enter", undo.token),
                            Animation::new(motion::duration(motion::SLOW))
                                .with_easing(motion::ease_out()),
                            move |toast, delta| {
                                toast
                                    .bottom(px(base_bottom + (1. - delta) * 16.))
                                    .opacity(delta)
                            },
                        )
                        .into_any_element(),
                );
            }
            root_children.push(self.toast_layer(&p, window, cx));
            root_children.push(self.shortcut_help_overlay(&p, cx));
            root_children.push(self.date_picker.clone().into_any_element());
            root_children.push(self.comment_overlay(&p, cx));
            root_children.push(self.tooltip_host.clone().into_any_element());
            // 菜单最后挂：独立 overlay，盖住页面与对话框。
            root_children.push(self.menu_host.clone().into_any_element());
            // listbox 不属菜单：与菜单宿主分离，挂在最上层（Argus 同层级）。
            root_children.push(self.select_host.clone().into_any_element());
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
            // Argus 基线行高 1.4（GPUI 默认 1.618 会让多行正文高 23%）。
            .line_height(relative(theme::LINE_HEIGHT))
            .track_focus(&self.focus)
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_details_drag(cx)),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                let modifiers = &event.keystroke.modifiers;
                // 菜单/确认弹层独占键盘：根层不再执行全局快捷键或列表导航，
                // 否则菜单开着按 Ctrl+N/P/F 会叠出抽屉。
                if this.confirm.is_some()
                    || this.menu_host.read(cx).is_open()
                    || this.select_host.read(cx).is_open()
                {
                    return;
                }
                // Shift+F10 / 菜单键：对当前光标行唤起任务菜单（Tauri 同键位）。
                if this.phase == Phase::Ready
                    && this.page == Page::Todo
                    && ((key == "f10" && modifiers.shift) || key == "menu")
                {
                    let target = this.cursor.or(this.selected_task).or_else(|| {
                        let tasks = this.visible_tasks_shared();
                        this.visible_rows().iter().find_map(|row| match row {
                            ListRow::Task(task_index) => tasks.get(*task_index).map(|task| task.id),
                            _ => None,
                        })
                    });
                    if let Some(id) = target {
                        this.open_task_menu(id, window.mouse_position(), window, cx);
                        cx.stop_propagation();
                        return;
                    }
                }
                if this.help_open && key == "escape" {
                    this.help_open = false;
                    cx.notify();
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
                    && key.len() == 1
                    && key.as_bytes()[0].is_ascii_digit()
                {
                    // Ctrl+1..9 直达页签。
                    let index = (key.as_bytes()[0] - b'1') as usize;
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
                    this.help_open = !this.help_open;
                    cx.notify();
                    cx.stop_propagation();
                } else if key == "escape" {
                    if this.confirm.is_some() {
                        this.close_confirm(cx);
                    } else if !this.keyword.is_empty() {
                        this.keyword.clear();
                        this.search
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        cx.notify();
                    }
                }
            }))
            .children(root_children);
        if std::env::var_os("ORBIT_FRAME_TRACE").is_some() {
            log::info!(
                target: "orbit::frame",
                "render_us={}",
                frame_start.elapsed().as_micros()
            );
        }
        root
    }
}

// ───────────────────────────── 纯函数 ─────────────────────────────

fn project_color(hex: &str) -> Hsla {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return Hsla::from(rgb(state::TODO_ACCENT));
    }
    u32::from_str_radix(value, 16)
        .map(|value| Hsla::from(rgb(value)))
        .unwrap_or_else(|_| Hsla::from(rgb(state::TODO_ACCENT)))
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

/// 本地某天的整点（快速添加弹层用；`day_offset` 相对今天）。
fn local_at(day_offset: i64, hour: u32, minute: u32) -> i64 {
    let date = (Local::now() + chrono::Duration::days(day_offset)).date_naive();
    date.and_hms_opt(hour, minute, 0)
        .and_then(|naive| Local.from_local_datetime(&naive).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| Local::now().timestamp_millis() + 3_600_000)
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
        let accent = Hsla::from(rgb(state::TODO_ACCENT));
        assert_eq!(fallback, accent);
    }
}
