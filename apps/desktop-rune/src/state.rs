//! UI 状态：主题档、当前页面、侧栏/视图模式、首屏快照与列表行缓存。
//!
//! 业务数据经 `service` 异步装载，`poll` 消费 `Msg` 后重建行表；页面只读状态，
//! 写路径统一走 `State` 上的命令式方法（与 GPUI `OrbitApp` 同名动作对齐）。

use std::collections::HashSet;

use chrono::Timelike;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use rune::{TextEdit, Waker};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

use crate::logic::{self, ListQuery, ListRow, TaskRef};
use crate::service::{self, BootOutcome, Msg, Snapshot};
use crate::theme::{self, Palette};
use crate::ui::tokens::ROW_HEIGHT;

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

/// 表格排序档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableSort {
    Manual,
    Due,
    Priority,
    Title,
}

impl TableSort {
    pub fn next(self) -> Self {
        match self {
            TableSort::Manual => TableSort::Due,
            TableSort::Due => TableSort::Priority,
            TableSort::Priority => TableSort::Title,
            TableSort::Title => TableSort::Manual,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TableSort::Manual => "手动",
            TableSort::Due => "截止",
            TableSort::Priority => "优先级",
            TableSort::Title => "标题",
        }
    }
}

/// 日历视图档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarMode {
    Month,
    Week,
    Agenda,
    Year,
}

impl CalendarMode {
    pub const ALL: [CalendarMode; 4] = [
        CalendarMode::Month,
        CalendarMode::Week,
        CalendarMode::Agenda,
        CalendarMode::Year,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CalendarMode::Month => "月",
            CalendarMode::Week => "周",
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
}

#[derive(Clone, Debug, PartialEq)]
pub enum Boot {
    Checking,
    Unlock,
    Ready,
    Failed(String),
}

pub struct State {
    pub theme_mode: ThemeMode,
    pub page: Page,
    pub quick: QuickView,
    pub view_mode: ViewMode,
    pub sidebar_collapsed: bool,
    pub encrypted: bool,

    /// 标题栏全局搜索 / 卡头快速添加 / 解锁密码 / 详情标题与描述。
    pub search: TextEdit,
    pub search_open: bool,
    pub search_results: Option<orbit_core::api::business_api::GlobalSearchResult>,
    pub search_selected: usize,
    pub search_generation: u64,
    pub quick_add: TextEdit,
    pub password: TextEdit,
    pub detail_title: TextEdit,
    pub detail_desc: TextEdit,
    /// 详情面板的关联输入与按需装载结果。
    pub subtask_input: TextEdit,
    pub comment_input: TextEdit,
    pub label_input: TextEdit,
    pub reminder_input: TextEdit,
    pub due_input: TextEdit,
    pub detail_data: Option<service::DetailData>,
    pub detail_loading: bool,
    pub detail_project_open: bool,
    pub detail_labels_open: bool,
    /// 设置页数据与表单（同步/备份/安全/日历/通知）。
    pub settings_data: Option<service::SettingsData>,
    pub settings_loading: bool,
    pub settings_message: Option<(bool, String)>,
    pub sync_protocol: u8,
    pub sync_endpoint: TextEdit,
    pub sync_bucket: TextEdit,
    pub sync_region: TextEdit,
    pub sync_user: TextEdit,
    pub sync_password: TextEdit,
    pub sync_crypto_password: TextEdit,
    pub sync_path: TextEdit,
    pub sync_timeout: i64,
    pub sync_skip_tls: bool,
    pub sync_auto_sync: bool,
    pub sync_upload_cloud: bool,
    pub backup_path: TextEdit,
    pub master_old: TextEdit,
    pub master_new: TextEdit,
    pub master_confirm: TextEdit,
    pub template_name: TextEdit,
    pub template_payload: TextEdit,
    pub calendar_week_start: u8,
    pub calendar_show_weeks: bool,
    pub calendar_lunar: bool,

    pub project_filter: Option<Option<i64>>,
    pub hide_completed: bool,
    pub calendar_month: i32,
    pub calendar_mode: CalendarMode,
    pub calendar_week_offset: i32,
    pub calendar_year: i32,
    pub board_group: BoardGroup,
    pub multi_mode: bool,
    pub multi: std::collections::HashSet<i64>,
    pub drag_task: Option<i64>,
    pub drag_steps: i32,
    pub toast: Option<(String, Option<i64>)>,
    pub toast_until: f64,
    pub last_reminder_poll: f64,
    pub last_digest_day: Option<i64>,
    pub table_sort: TableSort,
    pub table_sort_desc: bool,
    /// 表格列宽：截止 / 优先级 / 项目 / 时长。
    pub table_widths: [f32; 4],
    pub table_resizing: Option<(u8, f32)>,
    pub settings_section: u8,
    pub palette_open: bool,
    pub palette_query: TextEdit,
    pub palette_selected: usize,
    pub trash: Vec<orbit_core::models::business::TodoTask>,
    pub trash_confirm: bool,
    pub last_deleted: Option<(i64, String)>,
    pub collapsed: HashSet<String>,

    pub boot: Boot,
    pub snapshot: Option<Snapshot>,
    pub task_refs: Vec<TaskRef>,
    pub rows: Vec<ListRow>,
    pub selected: Option<i64>,
    pub detail_open: bool,
    pub error: Option<String>,
    pub busy: bool,

    pub data_dir: PathBuf,
    pub rt: Option<Arc<Runtime>>,
    pub tx: Option<Sender<Msg>>,
    pub rx: Option<Receiver<Msg>>,
    pub waker: Option<Waker>,
    pub pool: Option<SqlitePool>,

    kit_light: rune_kit::Kit,
    kit_dark: rune_kit::Kit,
}

impl Default for State {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            page: Page::Todo,
            quick: QuickView::Today,
            view_mode: ViewMode::List,
            sidebar_collapsed: false,
            encrypted: false,
            search: TextEdit::new(""),
            search_open: false,
            search_results: None,
            search_selected: 0,
            search_generation: 0,
            quick_add: TextEdit::new(""),
            password: TextEdit::new(""),
            detail_title: TextEdit::new(""),
            detail_desc: TextEdit::new(""),
            subtask_input: TextEdit::new(""),
            comment_input: TextEdit::new(""),
            label_input: TextEdit::new(""),
            reminder_input: TextEdit::new(""),
            due_input: TextEdit::new(""),
            detail_data: None,
            detail_loading: false,
            detail_project_open: false,
            detail_labels_open: false,
            settings_data: None,
            settings_loading: false,
            settings_message: None,
            sync_protocol: 0,
            sync_endpoint: TextEdit::new(""),
            sync_bucket: TextEdit::new(""),
            sync_region: TextEdit::new(""),
            sync_user: TextEdit::new(""),
            sync_password: TextEdit::new(""),
            sync_crypto_password: TextEdit::new(""),
            sync_path: TextEdit::new(""),
            sync_timeout: 30,
            sync_skip_tls: false,
            sync_auto_sync: false,
            sync_upload_cloud: false,
            backup_path: TextEdit::new(""),
            master_old: TextEdit::new(""),
            master_new: TextEdit::new(""),
            master_confirm: TextEdit::new(""),
            template_name: TextEdit::new(""),
            template_payload: TextEdit::new(""),
            calendar_week_start: 0,
            calendar_show_weeks: false,
            calendar_lunar: true,
            project_filter: None,
            hide_completed: false,
            calendar_month: 0,
            calendar_mode: CalendarMode::Month,
            calendar_week_offset: 0,
            calendar_year: 0,
            board_group: BoardGroup::Project,
            multi_mode: false,
            multi: HashSet::new(),
            drag_task: None,
            drag_steps: 0,
            toast: None,
            toast_until: 0.0,
            last_reminder_poll: 0.0,
            last_digest_day: None,
            table_sort: TableSort::Manual,
            table_sort_desc: false,
            table_widths: [78.0, 92.0, 96.0, 58.0],
            table_resizing: None,
            settings_section: 0,
            palette_open: false,
            palette_query: TextEdit::new(""),
            palette_selected: 0,
            trash: Vec::new(),
            trash_confirm: false,
            last_deleted: None,
            collapsed: HashSet::new(),
            boot: Boot::Checking,
            snapshot: None,
            task_refs: Vec::new(),
            rows: Vec::new(),
            selected: None,
            detail_open: false,
            error: None,
            busy: false,
            data_dir: PathBuf::new(),
            rt: None,
            tx: None,
            rx: None,
            waker: None,
            pool: None,
            kit_light: theme::build_kit(false),
            kit_dark: theme::build_kit(true),
        }
    }
}

impl State {
    pub fn palette(&self, system_dark: bool) -> Palette {
        Palette::of(self.theme_mode.resolve(system_dark))
    }

    pub fn kit(&self, dark: bool) -> &rune_kit::Kit {
        if dark {
            &self.kit_dark
        } else {
            &self.kit_light
        }
    }

    /// 当前视图标题（项目筛选时显示项目名）。
    pub fn view_title(&self) -> String {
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

    pub fn rebuild_rows(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            self.task_refs.clear();
            self.rows.clear();
            return;
        };
        self.task_refs = snapshot
            .tasks
            .iter()
            .enumerate()
            .map(|(i, t)| TaskRef::from_item(i, t))
            .collect();
        let keyword = self.search.text.trim().to_lowercase();
        let rows = logic::build_rows(
            &self.task_refs,
            ListQuery {
                view: self.quick,
                today: logic::local_today_zero(),
                hide_completed: self.hide_completed,
                keyword: &keyword,
                project: self.project_filter,
            },
        );
        self.rows = logic::apply_collapsed(&rows, &self.collapsed);
    }

    pub fn visible_task_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| matches!(r, ListRow::Task(_)))
            .count()
    }

    pub fn completed_in_view(&self) -> usize {
        self.rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Task(i) => self.task_refs.get(*i),
                _ => None,
            })
            .filter(|t| t.done)
            .count()
    }

    pub fn set_quick(&mut self, quick: QuickView) {
        self.page = Page::Todo;
        self.quick = quick;
        self.project_filter = None;
        self.rebuild_rows();
    }

    pub fn set_project(&mut self, project: Option<i64>) {
        self.page = Page::Todo;
        self.project_filter = Some(project);
        self.quick = QuickView::All;
        self.rebuild_rows();
    }

    pub fn toggle_group(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_string());
        }
        if let Some(snapshot) = &self.snapshot {
            let keyword = self.search.text.trim().to_lowercase();
            let rows = logic::build_rows(
                &self.task_refs,
                ListQuery {
                    view: self.quick,
                    today: logic::local_today_zero(),
                    hide_completed: self.hide_completed,
                    keyword: &keyword,
                    project: self.project_filter,
                },
            );
            self.rows = logic::apply_collapsed(&rows, &self.collapsed);
            let _ = snapshot;
        }
    }

    // ── 数据动作 ────────────────────────────────────────────────────────────

    fn spawn(&self, fut: impl std::future::Future<Output = Msg> + Send + 'static) {
        if let (Some(rt), Some(tx), Some(w)) = (&self.rt, &self.tx, &self.waker) {
            service::kick(rt, tx, w, fut);
        }
    }

    /// 写路径成功后重载快照。
    fn spawn_write<F>(&mut self, fut: F)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let detail_id = if self.detail_open {
            self.selected
        } else {
            None
        };
        if let (Some(rt), Some(tx), Some(w)) =
            (self.rt.clone(), self.tx.clone(), self.waker.clone())
        {
            self.busy = true;
            service::kick(&rt, &tx, &w, async move {
                match fut.await {
                    Ok(()) => {
                        let snapshot = service::load_snapshot(&pool).await;
                        if let Some(id) = detail_id {
                            let detail = service::load_detail(&pool, id).await;
                            return match (snapshot, detail) {
                                (Ok(snapshot), Ok(data)) => Msg::DetailAndSnapshot {
                                    data: Box::new(data),
                                    snapshot: Box::new(snapshot),
                                },
                                (Err(e), _) | (_, Err(e)) => Msg::Error(e),
                            };
                        }
                        match snapshot {
                            Ok(snapshot) => Msg::Snapshot(Box::new(snapshot)),
                            Err(e) => Msg::Error(e),
                        }
                    }
                    Err(e) => Msg::Error(e),
                }
            });
        }
    }

    fn task(&self, id: i64) -> Option<&orbit_core::models::business::TodoTaskListItem> {
        self.snapshot.as_ref()?.tasks.iter().find(|t| t.id == id)
    }

    fn task_mut(&mut self, id: i64) -> Option<&mut orbit_core::models::business::TodoTaskListItem> {
        self.snapshot
            .as_mut()?
            .tasks
            .iter_mut()
            .find(|t| t.id == id)
    }

    pub fn toggle_complete(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let done = self.task(id).map(|t| t.done != 0).unwrap_or(false);
        if let Some(task) = self.task_mut(id) {
            task.done = if done { 0 } else { 1 };
            task.done_at = if done {
                None
            } else {
                Some(chrono::Local::now().timestamp_millis())
            };
        }
        self.rebuild_rows();
        if done {
            self.spawn_write(async move { service::uncomplete(&pool, id).await });
        } else {
            self.spawn_write(async move { service::complete(&pool, id).await });
        }
    }

    pub fn toggle_favorite(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let next = self.task(id).map(|t| t.is_favorite == 0).unwrap_or(true);
        if let Some(task) = self.task_mut(id) {
            task.is_favorite = if next { 1 } else { 0 };
        }
        self.rebuild_rows();
        self.spawn_write(async move { service::set_favorite(&pool, id, next).await });
    }

    pub fn toggle_my_day(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let today = logic::local_today_zero();
        let next = self.task(id).and_then(|t| t.my_day_date) != Some(today);
        if let Some(task) = self.task_mut(id) {
            task.my_day_date = if next { Some(today) } else { None };
        }
        self.rebuild_rows();
        self.spawn_write(async move { service::set_my_day(&pool, id, next).await });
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
        self.spawn_write(async move { service::delete_task(&pool, id).await });
    }

    pub fn set_priority(&mut self, id: i64, priority: i32) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(task) = self.task_mut(id) {
            task.priority = priority;
        }
        self.rebuild_rows();
        self.spawn_write(async move { service::set_priority(&pool, id, priority).await });
    }

    pub fn set_due(&mut self, id: i64, due: Option<i64>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        if let Some(task) = self.task_mut(id) {
            task.due_date = due;
        }
        self.rebuild_rows();
        self.spawn_write(async move { service::set_due(&pool, id, due).await });
    }

    /// 快速添加：解析日期/优先级/项目，回车创建。
    pub fn submit_quick_add(&mut self) {
        let raw = self.quick_add.text.trim().to_string();
        if raw.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let today = logic::local_today_zero();
        let parsed = logic::parse_quick(&raw, today);
        let project_id = parsed.project.as_ref().and_then(|name| {
            self.snapshot
                .as_ref()?
                .projects
                .iter()
                .find(|p| p.title.eq_ignore_ascii_case(name))
                .map(|p| p.id)
        });
        let project_name = parsed.project.clone();
        let title = if parsed.title.is_empty() {
            raw
        } else {
            parsed.title
        };
        self.quick_add.replace_text("");
        self.quick_add.anchor = 0;
        self.quick_add.focus = 0;
        self.quick_add.focused = true;
        self.spawn_write(async move {
            // `#项目` 未命中已有项目时先建项目（与 GPUI 的「新建项目」内联入口同语义）。
            let project_id = match project_id {
                Some(id) => Some(id),
                None => match project_name {
                    Some(name) if !name.trim().is_empty() => {
                        Some(service::create_project(&pool, name.trim().to_string()).await?)
                    }
                    _ => None,
                },
            };
            service::create_task_full(&pool, title, parsed.due, parsed.priority, project_id)
                .await
                .map(|_| ())
        });
    }

    /// 撤销刚删除的任务（详情/列表删除后的底部提示条）。
    pub fn undo_delete(&mut self) {
        let Some((id, _)) = self.last_deleted.take() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write(async move { service::restore_task(&pool, id).await });
    }

    pub fn restore_trash(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write(async move { service::restore_task(&pool, id).await });
        self.open_trash();
    }

    pub fn purge_trash(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write(async move { service::purge_task(&pool, id).await });
        self.open_trash();
    }

    pub fn purge_all_trash(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_write(async move { service::purge_all(&pool).await.map(|_| ()) });
        self.open_trash();
    }

    pub fn open_detail(&mut self, id: i64) {
        let Some(task) = self.task(id) else {
            return;
        };
        let title = task.title.clone();
        let description = task.description.clone().unwrap_or_default();
        self.detail_title = TextEdit::new(title);
        self.detail_desc = TextEdit::new(description);
        self.subtask_input = TextEdit::new("");
        self.comment_input = TextEdit::new("");
        self.label_input = TextEdit::new("");
        self.reminder_input = TextEdit::new("");
        self.due_input = TextEdit::new("");
        self.detail_data = None;
        self.detail_project_open = false;
        self.detail_labels_open = false;
        self.selected = Some(id);
        self.detail_open = true;
        self.load_detail(id);
    }

    /// 装载当前详情（切换任务时丢弃旧结果由 apply 校验 task_id）。
    pub fn load_detail(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.detail_loading = true;
        self.spawn(async move {
            match service::load_detail(&pool, id).await {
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
    }

    // ── 详情关联写路径 ──────────────────────────────────────────────────────

    /// 详情写路径：成功后同时重载详情包与首屏快照。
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
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(()) => {
                    let detail = service::load_detail(&pool, task_id).await;
                    let snapshot = service::load_snapshot(&pool).await;
                    match (detail, snapshot) {
                        (Ok(data), Ok(snapshot)) => Msg::DetailAndSnapshot {
                            data: Box::new(data),
                            snapshot: Box::new(snapshot),
                        },
                        (Err(e), _) | (_, Err(e)) => Msg::Error(e),
                    }
                }
                Err(e) => Msg::Error(e),
            }
        });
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
        self.spawn_detail_write(async move {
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
        self.subtask_input = TextEdit::new("");
        self.spawn_detail_write(
            async move { service::create_subtask(&pool, task_id, title).await },
        );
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

    /// 提醒：输入 `YYYY-MM-DD HH:mm`，空则默认 1 小时后。
    pub fn add_reminder(&mut self) {
        let raw = self.reminder_input.text.trim().to_string();
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let Some(task_id) = self.selected else {
            return;
        };
        let remind_at = logic::parse_local_datetime(&raw)
            .unwrap_or_else(|| chrono::Local::now().timestamp_millis() + 3_600_000);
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
            service::set_repeat(&pool, id, mode, after, weekdays).await
        });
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
        self.spawn_write(async move { service::duplicate_task(&pool, id).await.map(|_| ()) });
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
        if let Some(task) = self.task_mut(id) {
            task.project_id = project_id;
        }
        if let Some(data) = &mut self.detail_data
            && let Some(detail) = &mut data.detail
        {
            detail.task.project_id = project_id;
        }
        self.rebuild_rows();
        self.spawn_write(async move { service::set_project(&pool, id, project_id).await });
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
        if let Some(task) = self.task_mut(id) {
            task.title = title.clone();
            task.description = if desc.is_empty() {
                None
            } else {
                Some(desc.clone())
            };
        }
        self.rebuild_rows();
        self.spawn_write(async move {
            service::update_task_text(&pool, id, title, Some(desc).filter(|s| !s.is_empty())).await
        });
    }

    // ── 设置页数据动作 ──────────────────────────────────────────────────────

    // ── 全局搜索 ────────────────────────────────────────────────────────────

    /// 标题栏搜索变化：非空则打开结果面板并发起一次后台搜索。
    pub fn update_search(&mut self) {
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
        self.spawn(async move {
            match service::search_all(&pool, &keyword, 20).await {
                Ok(result) => Msg::Search {
                    generation,
                    result: Box::new(result),
                },
                Err(_) => Msg::Search {
                    generation,
                    result: Box::default(),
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
        hits
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_results = None;
        self.search_selected = 0;
    }

    pub fn move_search(&mut self, delta: i32) {
        let len = self.search_hits().len();
        if len == 0 {
            return;
        }
        self.search_selected =
            (self.search_selected as i32 + delta).rem_euclid(len as i32) as usize;
    }

    pub fn activate_search(&mut self) {
        let hits = self.search_hits();
        let Some(hit) = hits
            .get(self.search_selected.min(hits.len().saturating_sub(1)))
            .cloned()
        else {
            return;
        };
        match hit {
            SearchHit::Task(id) | SearchHit::Comment(id) => {
                self.page = Page::Todo;
                self.quick = QuickView::All;
                self.project_filter = None;
                self.rebuild_rows();
                self.open_detail(id);
                self.close_search();
            }
            SearchHit::Project(id) => {
                self.set_project(Some(id));
                self.close_search();
            }
        }
    }

    pub fn open_settings(&mut self, section: u8) {
        self.page = Page::Settings;
        self.settings_section = section.min(10);
        self.settings_message = None;
        self.load_settings();
    }

    pub fn load_settings(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.settings_loading = true;
        self.spawn(async move {
            match service::load_settings(&pool, &data_dir).await {
                Ok(data) => Msg::Settings(Box::new(data)),
                Err(e) => Msg::Operation {
                    ok: false,
                    message: e,
                },
            }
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
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(message) => {
                    let data = service::load_settings(&pool, &data_dir).await;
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
        let (Some(rt), Some(tx), Some(w)) = (self.rt.clone(), self.tx.clone(), self.waker.clone())
        else {
            return;
        };
        self.busy = true;
        service::kick(&rt, &tx, &w, async move {
            match fut.await {
                Ok(message) => match service::load_settings(&pool, &data_dir).await {
                    Ok(data) => Msg::SettingsAndSnapshot {
                        data: Box::new(data),
                        snapshot: Box::new(service::load_snapshot(&pool).await.unwrap_or_default()),
                        message,
                    },
                    Err(e) => Msg::Operation {
                        ok: false,
                        message: e,
                    },
                },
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
            self.settings_message = Some((false, "请填写服务器地址".to_string()));
            return;
        }
        let bucket = self.sync_bucket.text.trim().to_string();
        let region = self.sync_region.text.trim().to_string();
        let path = self.sync_path.text.trim().to_string();
        let username = self.sync_user.text.trim().to_string();
        let password = self.sync_password.text.clone();
        let timeout = self.sync_timeout;
        let skip_tls = self.sync_skip_tls;
        let auto = self.sync_auto_sync;
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move {
            service::save_sync_form(
                &pool, protocol, endpoint, bucket, region, path, username, password, timeout,
                skip_tls, auto,
            )
            .await?;
            Ok("同步配置已保存".to_string())
        });
    }

    /// 首次设置 / 解锁同步密码（同一入口，按是否已设置分流）。
    pub fn submit_sync_crypto_password(&mut self) {
        let password = self.sync_crypto_password.text.clone();
        if password.is_empty() {
            self.settings_message = Some((false, "请填写同步密码".to_string()));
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
        self.spawn_operation(async move {
            let engine = service::sync_engine(&pool, &data_dir)?;
            service::run_sync(&engine, &record, &data_dir).await
        });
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

    pub fn import_backup(&mut self) {
        let path = self.backup_path.text.trim().to_string();
        if path.is_empty() {
            self.settings_message = Some((false, "请填写备份文件路径".to_string()));
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let data_dir = self.data_dir.clone();
        self.spawn_settings_write(async move {
            let (ok, failed) =
                service::backup_import(&pool, &data_dir, std::path::Path::new(&path), false)
                    .await?;
            Ok(format!("备份恢复完成：成功 {ok} 表 / 失败 {failed}"))
        });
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
            service::save_backup_prefs(&data_dir, &prefs)?;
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
            service::save_backup_prefs(&data_dir, &prefs)?;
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
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let minute = self
            .settings_data
            .as_ref()
            .map(|d| d.digest_minute)
            .unwrap_or(0);
        self.spawn_settings_write(async move {
            service::set_digest_prefs(&pool, enabled, hour, minute).await?;
            Ok("每日摘要设置已保存".to_string())
        });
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

    pub fn create_template(&mut self) {
        let name = self.template_name.text.trim().to_string();
        if name.is_empty() {
            self.settings_message = Some((false, "请填写模板名称".to_string()));
            return;
        }
        let payload = self.template_payload.text.trim().to_string();
        let payload = if payload.is_empty() {
            format!("{{\"title\":\"{name}\"}}")
        } else {
            payload
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.template_name = TextEdit::new("");
        self.template_payload = TextEdit::new("");
        self.spawn_settings_write(async move {
            service::create_template(&pool, name, payload).await?;
            Ok("模板已创建".to_string())
        });
    }

    pub fn delete_template(&mut self, id: i64) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.spawn_settings_write(async move {
            service::delete_template(&pool, id).await?;
            Ok("模板已删除".to_string())
        });
    }

    pub fn set_master_password(&mut self) {
        let password = self.master_new.text.clone();
        let confirm = self.master_confirm.text.clone();
        if password.len() < 8 {
            self.settings_message = Some((false, "主密码至少 8 位".to_string()));
            return;
        }
        if password != confirm {
            self.settings_message = Some((false, "两次输入的主密码不一致".to_string()));
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.clone();
        self.spawn_operation(async move {
            service::setup_master_password(&pool, &dir, &password).await?;
            Ok("主密码已设置，请重启应用后使用新密码解锁".to_string())
        });
    }

    pub fn change_master_password(&mut self) {
        let old = self.master_old.text.clone();
        let new = self.master_new.text.clone();
        let confirm = self.master_confirm.text.clone();
        if new.len() < 8 || new != confirm {
            self.settings_message = Some((false, "新密码至少 8 位且两次输入一致".to_string()));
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
        self.spawn_operation(async move {
            service::clear_master_password(&pool, &dir, &password).await?;
            Ok("主密码已清除，请重启应用（数据库将回到明文库）".to_string())
        });
    }

    pub fn export_plaintext(&mut self, csv: bool) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.join("exports");
        let _ = std::fs::create_dir_all(&dir);
        self.spawn_operation(async move {
            let result = service::export_plaintext(&pool, csv, true).await?;
            let name = if csv {
                format!("orbit-{}.csv", chrono::Local::now().format("%Y%m%d-%H%M%S"))
            } else {
                format!(
                    "orbit-{}.json",
                    chrono::Local::now().format("%Y%m%d-%H%M%S")
                )
            };
            let path = dir.join(name);
            std::fs::write(&path, result.content).map_err(|e| format!("写入导出文件失败：{e}"))?;
            let rows: usize = result.table_counts.values().sum();
            Ok(format!("明文导出完成：{} 行 → {}", rows, path.display()))
        });
    }

    pub fn export_ics(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let dir = self.data_dir.join("exports");
        let _ = std::fs::create_dir_all(&dir);
        self.spawn_operation(async move {
            let (content, filename, bytes) = service::export_ics(&pool).await?;
            let path = dir.join(filename);
            std::fs::write(&path, content).map_err(|e| format!("写入 ICS 失败：{e}"))?;
            Ok(format!("ICS 导出完成：{bytes} 字节 → {}", path.display()))
        });
    }

    /// 从模板新建任务（payload 的 title/notes/priority/due_offset_days/subtasks）。
    pub fn apply_template(&mut self, template_id: i64) {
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
            .map(|s| s.to_string());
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
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let due = due_offset.map(|days| {
            logic::day_start(logic::local_today_zero()) + days * 86_400_000 + 18 * 3_600_000
        });
        let project = self.project_filter.flatten();
        self.spawn_write(async move {
            let task_id = service::create_task_full(&pool, title, due, priority, project).await?;
            if let Some(notes) = notes {
                service::update_task_text(&pool, task_id, String::new(), Some(notes))
                    .await
                    .ok();
            }
            for subtask in subtasks {
                service::create_subtask(&pool, task_id, subtask).await?;
            }
            Ok(())
        });
        self.settings_message = Some((true, format!("已从模板「{}」新建任务", template.name)));
    }

    pub fn open_data_dir(&mut self) {
        let _ = rune::open_path(&self.data_dir);
    }

    // ── 多选批量 ────────────────────────────────────────────────────────────

    pub fn toggle_multi(&mut self, id: i64) {
        if !self.multi.remove(&id) {
            self.multi.insert(id);
        }
    }

    pub fn clear_multi(&mut self) {
        self.multi.clear();
        self.multi_mode = false;
    }

    pub fn batch_complete(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.multi.clear();
        self.multi_mode = false;
        self.spawn_write(async move {
            for id in ids {
                service::complete(&pool, id).await?;
            }
            Ok(())
        });
    }

    pub fn batch_delete(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.multi.clear();
        self.multi_mode = false;
        self.spawn_write(async move {
            for id in ids {
                service::delete_task(&pool, id).await?;
            }
            Ok(())
        });
    }

    pub fn batch_my_day(&mut self) {
        let ids: Vec<i64> = self.multi.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.multi.clear();
        self.multi_mode = false;
        self.spawn_write(async move {
            for id in ids {
                service::set_my_day(&pool, id, true).await?;
            }
            Ok(())
        });
    }

    // ── 右键菜单 ────────────────────────────────────────────────────────────

    pub fn open_task_menu(&mut self, id: i64, press: rune::PointerPress, tx: &mut rune::Tx) {
        let Some(task) = self.task(id) else {
            return;
        };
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
        let due = rune::PopupMenu::new()
            .item(rune::PopupItem::new("due:today", "今天"))
            .item(rune::PopupItem::new("due:tomorrow", "明天"))
            .item(rune::PopupItem::new("due:clear", "清除日期"));
        let mut projects =
            rune::PopupMenu::new().item(rune::PopupItem::new("project:none", "未分组"));
        if let Some(snapshot) = &self.snapshot {
            for project in snapshot.projects.iter().take(30) {
                projects = projects.item(rune::PopupItem::new(
                    format!("project:{}", project.id),
                    project.title.clone(),
                ));
            }
        }
        let menu = rune::PopupMenu::new()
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
            .separator()
            .item(rune::PopupItem::new("duplicate", "复制任务"))
            .item(rune::PopupItem::new("delete", "删除任务"));
        tx.popup_menu(menu, press, move |s: &mut State, picked, _| {
            s.task_menu_pick(id, picked);
        });
    }

    pub fn task_menu_pick(&mut self, id: i64, picked: Option<&str>) {
        let Some(picked) = picked else {
            return;
        };
        if picked == "toggle" {
            self.toggle_complete(id);
        } else if picked == "fav" {
            self.toggle_favorite(id);
        } else if picked == "myday" {
            self.toggle_my_day(id);
        } else if picked == "duplicate" {
            self.duplicate_task(id);
        } else if picked == "delete" {
            self.delete_task(id);
        } else if let Some(value) = picked.strip_prefix("priority:") {
            if let Ok(priority) = value.parse::<i32>() {
                self.set_priority(id, priority.clamp(0, 5));
            }
        } else if picked == "due:today" {
            self.set_due(
                id,
                Some(logic::day_start(logic::local_today_zero()) + 18 * 3_600_000),
            );
        } else if picked == "due:tomorrow" {
            self.set_due(
                id,
                Some(logic::day_start(logic::local_today_zero()) + 86_400_000 + 18 * 3_600_000),
            );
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
        self.drag_steps = (dy / ROW_HEIGHT).round() as i32;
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
        self.spawn_write(
            async move { service::update_task_position(&pool, id, new_position).await },
        );
    }

    pub fn begin_table_resize(&mut self, column: u8) {
        let width = self
            .table_widths
            .get(column as usize)
            .copied()
            .unwrap_or(80.0);
        self.table_resizing = Some((column, width));
    }

    pub fn apply_table_resize(&mut self, column: u8, dx: f32) {
        if let Some((active, origin)) = self.table_resizing
            && active == column
            && let Some(width) = self.table_widths.get_mut(column as usize)
        {
            *width = (origin + dx).clamp(48.0, 280.0);
        }
    }

    pub fn set_calendar_prefs(&mut self) {
        crate::settings::save(
            &self.data_dir,
            &crate::settings::Prefs {
                calendar_week_start: Some(self.calendar_week_start),
                calendar_show_weeks: Some(self.calendar_show_weeks),
                calendar_lunar: Some(self.calendar_lunar),
                ..crate::settings::load(&self.data_dir)
            },
        );
        self.settings_message = Some((true, "日历偏好已保存".to_string()));
    }

    // ── 启动与消息 ──────────────────────────────────────────────────────────

    pub fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::UnlockRequired => self.boot = Boot::Unlock,
            Msg::Ready { pool, snapshot } | Msg::Unlocked { pool, snapshot } => {
                self.pool = Some(pool);
                self.snapshot = Some(*snapshot);
                self.boot = Boot::Ready;
                self.busy = false;
                self.error = None;
                self.rebuild_rows();
            }
            Msg::Snapshot(snapshot) => {
                self.snapshot = Some(*snapshot);
                self.busy = false;
                self.rebuild_rows();
            }
            Msg::Failed(error) => {
                self.boot = Boot::Failed(error.clone());
                self.error = Some(error);
                self.busy = false;
            }
            Msg::Error(error) => {
                self.error = Some(error);
                self.busy = false;
            }
            Msg::Reloading => self.busy = true,
            Msg::Trash(tasks) => {
                self.trash = tasks;
                self.busy = false;
            }
            Msg::Detail(data) => {
                if self.selected == Some(data.task_id) {
                    self.detail_data = Some(*data);
                }
                self.detail_loading = false;
                self.busy = false;
            }
            Msg::DetailAndSnapshot { data, snapshot } => {
                if self.selected == Some(data.task_id) {
                    self.detail_data = Some(*data);
                }
                self.snapshot = Some(*snapshot);
                self.detail_loading = false;
                self.busy = false;
                self.error = None;
                self.rebuild_rows();
            }
            Msg::Settings(data) => {
                self.apply_settings_prefill(&data);
                self.settings_data = Some(*data);
                self.settings_loading = false;
                self.busy = false;
            }
            Msg::SettingsAndSnapshot {
                data,
                snapshot,
                message,
            } => {
                self.apply_settings_prefill(&data);
                self.settings_data = Some(*data);
                self.snapshot = Some(*snapshot);
                self.settings_loading = false;
                self.settings_message = Some((true, message));
                self.busy = false;
                self.error = None;
                self.rebuild_rows();
            }
            Msg::Operation { ok, message } => {
                self.settings_message = Some((ok, message));
                self.busy = false;
            }
            Msg::Search { generation, result } => {
                if generation == self.search_generation {
                    self.search_results = Some(*result);
                    self.search_selected = 0;
                }
            }
            Msg::Notifications(poll) => {
                if let Some(first) = poll.reminders.first() {
                    self.toast = Some((
                        format!(
                            "提醒：{}（{}）",
                            first.title,
                            logic::format_local_datetime(first.remind_at)
                        ),
                        Some(first.task_id),
                    ));
                    self.toast_until = self.last_reminder_poll + 8.0;
                }
                if let Some(digest) = poll.digest
                    && digest.enabled
                {
                    let now = chrono::Local::now();
                    let today = logic::local_today_zero();
                    if now.hour() as i64 == digest.hour
                        && now.minute() as i64 >= digest.minute
                        && self.last_digest_day != Some(today)
                    {
                        self.last_digest_day = Some(today);
                        let undone = self.snapshot.as_ref().map(|s| s.undone).unwrap_or(0);
                        self.toast = Some((format!("今日摘要：还有 {undone} 项未完成"), None));
                        self.toast_until = self.last_reminder_poll + 10.0;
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
            self.sync_path = TextEdit::new(config.path.clone());
            self.sync_protocol = if config.protocol.eq_ignore_ascii_case("s3") {
                1
            } else {
                0
            };
            self.sync_timeout = config.timeout;
            self.sync_skip_tls = config.skip_tls_verify != 0;
            self.sync_auto_sync = config.is_auto_sync != 0;
        }
    }

    /// 详情/附件导出用：去掉路径分隔符与 Windows 非法字符。
    pub fn preview_path_for(name: &str) -> String {
        sanitize_file_name(name)
    }

    /// 手动重载首屏（Ctrl+R / 刷新钮）。
    pub fn reload(&mut self) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.busy = true;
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
pub const COMMANDS: [(&str, &str); 21] = [
    ("新建任务", "Ctrl+N"),
    ("我的一天", "Ctrl+1"),
    ("全部任务", "Ctrl+2"),
    ("未完成", "Ctrl+3"),
    ("已完成", "Ctrl+4"),
    ("今天", "Ctrl+5"),
    ("计划内", "Ctrl+6"),
    ("近7天", "Ctrl+7"),
    ("收藏", "Ctrl+8"),
    ("统计", ""),
    ("回收站", ""),
    ("设置", ""),
    ("关于", ""),
    ("切换主题", ""),
    ("切换到看板", ""),
    ("切换到日历", ""),
    ("切换到表格", ""),
    ("切换到四象限", ""),
    ("打开同步设置", ""),
    ("打开备份设置", ""),
    ("导出本地备份", ""),
];

impl State {
    pub fn palette_rows(&self) -> Vec<usize> {
        let query = self.palette_query.text.trim().to_lowercase();
        COMMANDS
            .iter()
            .enumerate()
            .filter(|(_, (label, _))| query.is_empty() || label.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn open_palette(&mut self, tx: &mut rune::Tx) {
        self.palette_open = true;
        self.palette_query = TextEdit::new("");
        self.palette_selected = 0;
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
        if let Some(&idx) = rows.get(self.palette_selected.min(rows.len().saturating_sub(1))) {
            self.run_command(idx, tx);
        }
        self.close_palette();
    }

    pub fn run_command(&mut self, idx: usize, tx: &mut rune::Tx) {
        match idx {
            0 => {
                tx.focus("quick-add-input", false);
                tx.request_poll();
            }
            1..=8 => self.set_quick(QuickView::ALL[idx - 1]),
            9 => self.page = Page::Stats,
            10 => {
                self.page = Page::Trash;
                self.open_trash();
            }
            11 => self.page = Page::Settings,
            12 => self.page = Page::About,
            13 => {
                self.theme_mode = self.theme_mode.cycle();
                save_prefs(self);
            }
            14 => {
                self.page = Page::Todo;
                self.view_mode = ViewMode::Board;
            }
            15 => {
                self.page = Page::Todo;
                self.view_mode = ViewMode::Calendar;
            }
            16 => {
                self.page = Page::Todo;
                self.view_mode = ViewMode::Table;
            }
            17 => {
                self.page = Page::Todo;
                self.view_mode = ViewMode::Matrix;
            }
            18 => self.open_settings(4),
            19 => self.open_settings(5),
            20 => self.export_backup(false),
            _ => {}
        }
        self.palette_open = false;
    }

    /// 打开回收站并投递装载任务。
    pub fn open_trash(&mut self) {
        self.page = Page::Trash;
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

/// 键盘快捷键：命令面板 / 快速添加 / 全局搜索 / 视图切换 / Esc。
pub fn on_key(s: &mut State, ev: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    use rune::Key;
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
            _ => {}
        }
    }
    if s.search_open {
        match ev.key {
            Key::Escape => {
                s.close_search();
                return true;
            }
            Key::Enter => {
                s.activate_search();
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
            _ => {}
        }
    }
    match ev.key {
        Key::Command('k') => {
            if s.palette_open {
                s.close_palette();
            } else {
                s.open_palette(tx);
            }
            true
        }
        Key::Command('n') => {
            tx.focus("quick-add-input", false);
            tx.request_poll();
            true
        }
        Key::Command('f') => {
            tx.focus("search-input", false);
            tx.request_poll();
            true
        }
        Key::Command('r') => {
            s.reload();
            true
        }
        Key::Command(c @ '1'..='8') => {
            let idx = (c as u8 - b'1') as usize;
            s.set_quick(QuickView::ALL[idx.min(7)]);
            true
        }
        Key::Escape if s.detail_open => {
            s.close_detail();
            true
        }
        _ => false,
    }
}

/// 启动装配：解析数据目录、建 runtime、投递 boot 任务。
pub fn setup(s: &mut State, waker: Waker) {
    let dir = service::resolve_data_dir();
    s.data_dir = dir.clone();
    let prefs = crate::settings::load(&dir);
    s.theme_mode = ThemeMode::from_pref(prefs.theme_mode.as_deref());
    s.hide_completed = prefs.hide_completed.unwrap_or(false);
    s.sidebar_collapsed = prefs.sidebar_collapsed.unwrap_or(false);
    s.calendar_week_start = prefs.calendar_week_start.unwrap_or(0);
    s.calendar_show_weeks = prefs.calendar_show_weeks.unwrap_or(false);
    s.calendar_lunar = prefs.calendar_lunar.unwrap_or(true);
    s.encrypted = orbit_core::db::lifecycle::has_master_auth(&dir);

    let (tx, rx) = std::sync::mpsc::channel();
    let rt = service::new_runtime();
    s.tx = Some(tx.clone());
    s.rx = Some(rx);
    s.waker = Some(waker.clone());
    s.rt = Some(rt.clone());
    service::kick(&rt, &tx, &waker, async move {
        match service::boot_dir(dir).await {
            Ok(BootOutcome::UnlockRequired) => Msg::UnlockRequired,
            Ok(BootOutcome::Ready { pool, snapshot }) => Msg::Ready { pool, snapshot },
            Err(e) => Msg::Failed(e),
        }
    });
}

/// 每帧消费后台消息；返回 true 时 Rune 会重新提交视图。
pub fn poll(s: &mut State, t: f64, _tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    if let Some(rx) = s.rx.take() {
        while let Ok(msg) = rx.try_recv() {
            s.apply(msg);
            changed = true;
        }
        s.rx = Some(rx);
    }
    if s.toast.is_some() && t > s.toast_until {
        s.toast = None;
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
    changed
}

/// 退出/换库前落盘壳层偏好。
pub fn save_prefs(s: &State) {
    if s.data_dir.as_os_str().is_empty() {
        return;
    }
    let mut prefs = crate::settings::load(&s.data_dir);
    prefs.theme_mode = Some(s.theme_mode.pref().to_string());
    prefs.hide_completed = Some(s.hide_completed);
    prefs.sidebar_collapsed = Some(s.sidebar_collapsed);
    crate::settings::save(&s.data_dir, &prefs);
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

/// 全局搜索命中（评论归并到所属任务）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchHit {
    Task(i64),
    Project(i64),
    Comment(i64),
}
