//! UI 状态：主题档、当前页面、侧栏/视图模式、首屏快照与列表行缓存。
//!
//! 业务数据经 `service` 异步装载，`poll` 消费 `Msg` 后重建行表；页面只读状态，
//! 写路径统一走 `State` 上的命令式方法（与 GPUI `OrbitApp` 同名动作对齐）。

use std::collections::HashSet;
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

    pub project_filter: Option<Option<i64>>,
    pub hide_completed: bool,
    pub calendar_month: i32,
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
            project_filter: None,
            hide_completed: false,
            calendar_month: 0,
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
            service::create_task_full(&pool, title, parsed.due, parsed.priority, project_id).await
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
pub const COMMANDS: [(&str, &str); 14] = [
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
pub fn poll(s: &mut State, _t: f64, _tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    if let Some(rx) = s.rx.take() {
        while let Ok(msg) = rx.try_recv() {
            s.apply(msg);
            changed = true;
        }
        s.rx = Some(rx);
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
