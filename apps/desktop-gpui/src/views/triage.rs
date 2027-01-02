//! 分诊（Triage）弹层：把未分组任务逐条快速处置。
//!
//! 口径（与 React 版 `triage-dialog.tsx` 一致）：
//! 1. **候选集 = 未分组未完成任务**：`project_id IS NULL` 且未完成、未软删；
//!    打开时快照并按 manual 档排序（position 升序 → created_at 降序）。
//! 2. **队列只前进不回卷**：归属动作（指派项目/排今天/排明天/删除/跳过）
//!    让游标前进；字段修正（清日期/改优先级）就地改当前卡、不出队。
//!    走完全部卡片后显示汇总，不自动关闭。
//! 3. **写路径走 core**：指派项目走 `update_todo_task` 的 project_id，
//!    排期走 due_date = 当日 18:00（与视图创建默认同口径）。

use gpui_kit::ScrollHandle;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, FontWeight,
    SharedString, Window, div, px,
};
use orbit_core::models::business::{ListFilter, TodoProject, TodoTaskListItem};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::logic;
use crate::service;
use crate::theme::{Palette, project_color};
use crate::ui::modal::{self, ModalClose, ModalMotion};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 弹层宽度。
const SHEET_WIDTH: f32 = 520.;

/// 可撤销的上一条动作（Backspace）。
///
/// Tauri `TriageHistoryEntry` 同口径：归属/排期动作已让游标前进，撤销时
/// 回退游标并回退计数；字段修正不出队，只把当前卡字段改回原值。
struct TriageUndo {
    task: TodoTaskListItem,
    field: UndoField,
    /// 动作发生时在快照队列里的位置。
    queue_index: usize,
    /// 是否已出队（归属/排期动作）。
    dequeued: bool,
}

#[derive(Clone, Copy)]
enum UndoField {
    Project(Option<i64>),
    Due(Option<i64>),
    Priority(i32),
}

/// 「今天/明天」排期目标毫秒：当日 18:00（与视图创建默认同口径）。
fn triage_due_ms(day_offset: i64) -> i64 {
    let local = chrono::Local::now();
    let day = local.date_naive() + chrono::Duration::days(day_offset);
    let naive = day
        .and_hms_opt(18, 0, 0)
        .unwrap_or_else(|| day.and_hms_opt(0, 0, 0).expect("00:00 合法"));
    naive
        .and_local_timezone(chrono::Local)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| service::local_today_zero() + day_offset * 86_400_000)
}

/// 分诊事件。
#[derive(Debug, Clone)]
pub enum TriageEvent {
    /// 有任务被处置（宿主应 reload）。
    Changed,
    /// 任务被软删：宿主挂 5 秒撤销条（撤销 = 从回收站恢复）。
    Deleted { id: i64, title: String },
    /// 队列走空或用户关闭。
    Closed,
}

/// 分诊弹层。
pub struct TriageDialog {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    loading: bool,
    /// 打开时的队列快照（只前进，不回卷）。
    queue: Vec<TodoTaskListItem>,
    /// 当前卡片游标（index >= queue.len() 即本轮结束）。
    index: usize,
    /// 可选项目（指派目标）。
    projects: Vec<TodoProject>,
    /// 正在选项目。
    picking_project: bool,
    /// 写库在途锁：动作串行化，防止连按快捷键双写/跳卡（Tauri `busy` 同口径）。
    busy: bool,
    message: Option<SharedString>,
    /// 当前提示是否为错误（成功用 ok 色，错误用 danger 色）。
    message_error: bool,
    /// 已分诊（指派项目/日期/优先级等）计数。
    handled: usize,
    /// 跳过计数（Enter/S）。
    skipped: usize,
    /// 删除计数（Delete）。
    deleted: usize,
    /// 可撤销动作历史（Backspace 弹栈）。
    history: Vec<TriageUndo>,
    focus: FocusHandle,
    /// 项目选择列表滚动句柄（自绘滚动条 + 滑行）。
    scroll: ScrollHandle,
    /// R76：进出场姿态时钟（与根级对话框同源，退场窗结束后才释放队列）。
    motion: ModalMotion,
}

impl TriageDialog {
    pub fn new(service: Handle, cx: &mut Context<Self>) -> Self {
        Self {
            service,
            pool: None,
            open: false,
            loading: false,
            queue: Vec::new(),
            index: 0,
            projects: Vec::new(),
            picking_project: false,
            busy: false,
            message: None,
            message_error: false,
            handled: 0,
            skipped: 0,
            deleted: 0,
            history: Vec::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            motion: ModalMotion::default(),
        }
    }

    /// 打开分诊：拉未分组任务与项目列表。
    pub fn open(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.motion.open();
        self.open = true;
        self.picking_project = false;
        self.busy = false;
        self.message = None;
        self.message_error = false;
        self.handled = 0;
        self.skipped = 0;
        self.deleted = 0;
        self.index = 0;
        self.history.clear();
        self.refresh(cx);
        cx.notify();
    }

    /// 关闭。
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.begin_modal_close(cx);
        }
    }

    /// 拉取未分组未完成任务 + 全部项目。
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(pool) = self.pool.clone() else {
            return;
        };
        self.loading = true;
        cx.notify();
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let loaded = handle
                .spawn(async move {
                    let tasks = orbit_core::api::business_api::list_todo_tasks(
                        &pool,
                        &ListFilter {
                            ungrouped: Some(true),
                            done: Some(false),
                            page: 1,
                            // 与 Tauri `TASK_LIST_PAGE_SIZE`（10000）同窗口；
                            // 分诊打开时快照一次，关闭即释放。
                            page_size: 10_000,
                            ..Default::default()
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                    let projects = orbit_core::api::business_api::list_todo_projects(
                        &pool,
                        &ListFilter {
                            page: 1,
                            page_size: 200,
                            ..Default::default()
                        },
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                    Ok::<_, String>((tasks, projects))
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.loading = false;
                match loaded {
                    Ok((mut tasks, projects)) => {
                        // Tauri `collectTriageQueue` 同序（纯函数在 `logic`，
                        // 有回归用例）：position↑ / created_at↓ / id 兜底。
                        tasks.sort_by(logic::triage_queue_cmp);
                        this.queue = tasks;
                        this.index = 0;
                        this.projects = projects;
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 当前任务（快照队列 + 游标）。
    fn current(&self) -> Option<&TodoTaskListItem> {
        self.queue.get(self.index)
    }

    /// 是否已走完本轮全部卡片（显示汇总，不自动关闭）。
    fn finished(&self) -> bool {
        !self.loading && self.index >= self.queue.len()
    }

    /// 指派到项目：写 project_id 后游标前进。
    fn assign_project(&mut self, project_id: i64, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Project(task.project_id),
            queue_index: self.index,
            dequeued: true,
        };
        self.write_project(task.id, Some(project_id), Some(undo), cx);
    }

    /// 定今天：due_date = 今天 18:00。
    fn due_today(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        let due = triage_due_ms(0);
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
            queue_index: self.index,
            dequeued: true,
        };
        self.write_due(task.id, Some(due), Some(undo), cx);
    }

    /// 定明天：due_date = 明天 18:00。
    fn due_tomorrow(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        let due = triage_due_ms(1);
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
            queue_index: self.index,
            dequeued: true,
        };
        self.write_due(task.id, Some(due), Some(undo), cx);
    }

    /// 清除截止日期（字段修正：不出队，就地更新当前卡）。
    fn clear_due(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        if task.due_date.is_none() {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
            queue_index: self.index,
            dequeued: false,
        };
        let task_id = task.id;
        let handle = self.service.clone();
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_due(&pool, task_id, None).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(item) = this.queue.iter_mut().find(|item| item.id == task_id) {
                            item.due_date = None;
                        }
                        this.history.push(undo);
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 优先级循环：无 → 高 → 紧急 → 无（Tauri 分诊三档同源）。
    fn cycle_priority(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let priority = logic::next_triage_priority(task.priority);
        let previous = task.priority;
        let undo = TriageUndo {
            task,
            field: UndoField::Priority(previous),
            queue_index: self.index,
            dequeued: false,
        };
        let task_id = undo.task.id;
        let handle = self.service.clone();
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_priority(&pool, task_id, priority).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(item) = this.queue.iter_mut().find(|item| item.id == task_id) {
                            item.priority = priority;
                        }
                        this.history.push(undo);
                        this.message = Some(
                            format!(
                                "优先级：{}",
                                crate::state::PRIORITY_LABELS[priority as usize]
                            )
                            .into(),
                        );
                        this.message_error = false;
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 删除当前任务（软删进回收站，宿主挂 5 秒撤销条）。
    fn delete_current(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(task) = self.current().cloned() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::delete_task(&pool, task.id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.index += 1;
                        this.deleted += 1;
                        this.message = None;
                        this.message_error = false;
                        cx.emit(TriageEvent::Deleted {
                            id: task.id,
                            title: task.title.clone(),
                        });
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 跳过：不写库，游标直接前进（单向，不再回到队尾）。
    fn skip(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.current().is_some() {
            self.skipped += 1;
            self.index += 1;
            self.picking_project = false;
            self.message = None;
            self.message_error = false;
            cx.notify();
        }
    }

    fn write_project(
        &mut self,
        task_id: i64,
        project_id: Option<i64>,
        undo: Option<TriageUndo>,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_project(&pool, task_id, project_id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.index += 1;
                        this.handled += 1;
                        this.picking_project = false;
                        this.message = None;
                        this.message_error = false;
                        if let Some(undo) = undo {
                            this.history.push(undo);
                        }
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn write_due(
        &mut self,
        task_id: i64,
        due: Option<i64>,
        undo: Option<TriageUndo>,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_due(&pool, task_id, due).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        this.index += 1;
                        this.handled += 1;
                        this.message = None;
                        this.message_error = false;
                        if let Some(undo) = undo {
                            this.history.push(undo);
                        }
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Backspace：撤销最近一次动作。归属/排期动作回退游标与计数；
    /// 字段修正只把当前卡字段改回原值。
    fn undo_last(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(undo) = self.history.pop() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        let TriageUndo {
            task,
            field,
            queue_index,
            dequeued,
        } = undo;
        let task_id = task.id;
        self.busy = true;
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    match field {
                        UndoField::Project(previous) => {
                            service::set_task_project(&pool, task_id, previous).await
                        }
                        UndoField::Due(previous) => {
                            service::set_task_due(&pool, task_id, previous).await
                        }
                        UndoField::Priority(previous) => {
                            service::set_task_priority(&pool, task_id, previous).await
                        }
                    }
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(item) = this.queue.iter_mut().find(|item| item.id == task_id) {
                            match field {
                                UndoField::Project(previous) => item.project_id = previous,
                                UndoField::Due(previous) => item.due_date = previous,
                                UndoField::Priority(previous) => item.priority = previous,
                            }
                        }
                        if dequeued {
                            this.index = queue_index;
                            this.handled = this.handled.saturating_sub(1);
                        }
                        this.message = Some("已撤销上一步".into());
                        this.message_error = false;
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => {
                        this.message = Some(error.into());
                        this.message_error = true;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl ModalClose for TriageDialog {
    fn modal_motion(&mut self) -> &mut ModalMotion {
        &mut self.motion
    }

    fn finish_modal_close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：退场窗结束后释放队列/项目全集，实体只留轻量输入态。
            self.queue.clear();
            self.projects.clear();
            self.index = 0;
            self.busy = false;
            self.message = None;
            self.message_error = false;
            self.history.clear();
            self.pool = None;
            cx.emit(TriageEvent::Closed);
            cx.notify();
        }
    }
}

impl EventEmitter<TriageEvent> for TriageDialog {}

impl Focusable for TriageDialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TriageDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        // 打开即把焦点移入弹层：否则根节点 on_key_down 收不到 1-9/T/M/N/P/D/Enter/Backspace/Esc。
        if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        let p = Palette::current(cx);

        let body: AnyElement = match self.current() {
            None => div()
                .py(px(SPACE_XXL))
                .flex()
                .justify_center()
                .text_size(crate::theme::font(FONT_SM))
                .text_color(p.muted)
                .child(if self.loading {
                    crate::ui::spinner::spinner_text(&p, "正在载入未分组任务…")
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(SPACE_SM))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_LG))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child("收件箱已清空"),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(format!(
                                    "已分诊 {} · 跳过 {}{}",
                                    self.handled,
                                    self.skipped,
                                    if self.deleted > 0 {
                                        format!(" · 删除 {}", self.deleted)
                                    } else {
                                        String::new()
                                    }
                                )),
                        )
                })
                .into_any_element(),
            Some(task) => {
                let title = task.title.clone();
                let remaining = self.queue.len().saturating_sub(self.index);
                let progress = if self.queue.is_empty() {
                    1.
                } else {
                    self.index as f32 / self.queue.len() as f32
                };
                let mut card = div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .p(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.card())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .child(format!("待分诊 {} 条", remaining)),
                    )
                    .child(widgets::progress(&p, progress))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_LG))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(SharedString::from(title)),
                    )
                    .child({
                        // A17：当前卡元信息（截止/优先级）。
                        let mut meta = div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted);
                        if let Some(due) = task.due_date {
                            meta = meta.child(format!(
                                "截止 {}",
                                crate::date_utils::format_day_label(due)
                            ));
                        }
                        if task.priority > 0 {
                            meta = meta
                                .child(widgets::priority_dot(crate::theme::priority_color(
                                    task.priority,
                                )))
                                .child(
                                    crate::state::PRIORITY_LABELS
                                        [task.priority.clamp(0, 5) as usize],
                                );
                        }
                        meta
                    });

                if self.picking_project {
                    let mut list = div()
                        .id("triage-projects")
                        .flex()
                        .flex_col()
                        .max_h(px(240.))
                        .track_scroll(&self.scroll)
                        .overflow_y_scroll();
                    // 指派目标与数字键 1-9 同集合：活跃项目（Tauri `projectKeyMap`
                    // 过滤 is_archived 后取前 9 个）。
                    let active: Vec<TodoProject> = self
                        .projects
                        .iter()
                        .filter(|project| project.is_archived == 0)
                        .cloned()
                        .collect();
                    if active.is_empty() {
                        list = list.child(
                            div()
                                .py(px(SPACE_LG))
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("还没有项目；先在侧栏新建一个。"),
                        );
                    } else {
                        for project in active {
                            let id = project.id;
                            let color = project_color(&project.hex_color);
                            list = list.child(
                                div()
                                    .id(("triage-project", id as usize))
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_MD))
                                    .h(px(36.))
                                    .px(px(SPACE_SM))
                                    .rounded(px(crate::theme::radius_control()))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(p.hover))
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, _window, cx| {
                                            this.assign_project(id, cx)
                                        },
                                    ))
                                    .child(div().size(px(8.)).rounded(px(4.)).bg(color))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(crate::theme::font(FONT_SM))
                                            .text_color(p.ink)
                                            .child(SharedString::from(project.title.clone())),
                                    ),
                            );
                        }
                    }
                    card = card.child(crate::ui::scrollbar::scrolled(
                        &self.scroll,
                        crate::ui::smooth_scroll::glide_key("triage-projects"),
                        p.dark,
                        cx.entity().entity_id(),
                        "triage-projects-scrollbar",
                        list,
                    ));
                    card = card.child(
                        widgets::button(&p, "triage-back", "返回", ButtonKind::Ghost).on_click(
                            cx.listener(|this, _: &ClickEvent, _window, cx| {
                                this.picking_project = false;
                                cx.notify();
                            }),
                        ),
                    );
                } else {
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button(
                                    &p,
                                    "triage-project",
                                    "指派项目",
                                    ButtonKind::Primary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| {
                                        this.picking_project = true;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    &p,
                                    "triage-today",
                                    "定今天",
                                    ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.due_today(cx),
                                )),
                            )
                            .child(
                                widgets::button(&p, "triage-skip", "跳过", ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.skip(cx)
                                    })),
                            ),
                    );
                    let priority_label = self
                        .current()
                        .map(|task| {
                            crate::state::PRIORITY_LABELS
                                .get(task.priority as usize)
                                .copied()
                                .unwrap_or("无")
                        })
                        .unwrap_or("无");
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .child(
                                widgets::button(&p, "triage-tomorrow", "定明天", ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.due_tomorrow(cx)
                                    })),
                            )
                            .child(
                                widgets::button(
                                    &p,
                                    "triage-clear-due",
                                    "清除日期",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.clear_due(cx),
                                )),
                            )
                            .child(
                                widgets::button(
                                    &p,
                                    "triage-priority",
                                    format!("优先级：{priority_label}"),
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.cycle_priority(cx),
                                )),
                            )
                            .child(
                                widgets::button(
                                    &p,
                                    "triage-delete",
                                    "删除",
                                    ButtonKind::DangerGhost,
                                )
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _window, cx| this.delete_current(cx),
                                )),
                            ),
                    );
                }
                card.into_any_element()
            }
        };

        let mut footer = div().flex().items_center().gap(px(SPACE_MD));
        footer = footer.child(
            div()
                .flex_1()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child(format!(
                    "已分诊 {} · 跳过 {} · 删除 {}",
                    self.handled, self.skipped, self.deleted
                )),
        );
        if let Some(message) = &self.message {
            footer = footer.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if self.message_error { p.danger } else { p.ok })
                    .child(message.clone()),
            );
        }
        // 撤销上一条（Tauri 同：仅历史非空时可用，Backspace 同路）。
        if !self.history.is_empty() {
            footer = footer.child(
                widgets::button(&p, "triage-undo", "撤销上一条", ButtonKind::Ghost)
                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.undo_last(cx))),
            );
        }
        footer = footer.child(
            widgets::button(
                &p,
                "triage-close",
                if self.finished() {
                    "完成"
                } else {
                    "结束分诊"
                },
                ButtonKind::Secondary,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx))),
        );

        div()
            .id("triage-overlay")
            .absolute()
            .inset_0()
            // 模态层 occlude 截断命中测试：滚动事件不得穿透到背后列表。
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(modal::scrim_bg(&p, &self.motion))
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, _window, cx| {
                    let key = event.keystroke.key.as_str();
                    // 退场窗内不再接受任何业务快捷键（连按 D/Delete 不得误删）。
                    if this.motion.is_leaving() {
                        cx.stop_propagation();
                        return;
                    }
                    if this.busy && key != "escape" {
                        cx.stop_propagation();
                        return;
                    }
                    match key {
                        "escape" => this.close(cx),
                        // Enter/S 跳过当前条（Tauri 同键位）。
                        "enter" | "s" => {
                            if !this.picking_project {
                                this.skip(cx);
                            }
                        }
                        "t" => this.due_today(cx),
                        "m" => this.due_tomorrow(cx),
                        "n" => this.clear_due(cx),
                        "p" => this.cycle_priority(cx),
                        "d" => this.delete_current(cx),
                        "backspace" => this.undo_last(cx),
                        // 1-9：指派到第 N 个活跃项目（Tauri `projectKeyMap` 同序）。
                        digit if digit.len() == 1 => {
                            if let Some(index) = digit.chars().next().and_then(|c| c.to_digit(10))
                                && (1..=9).contains(&index)
                                && let Some(project) = this
                                    .projects
                                    .iter()
                                    .filter(|project| project.is_archived == 0)
                                    .nth(index as usize - 1)
                            {
                                let id = project.id;
                                this.assign_project(id, cx);
                            } else {
                                return;
                            }
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx)))
            .child(modal::animated_card(
                &self.motion,
                "triage-card",
                div()
                    .id("triage-card")
                    .focus_trap("triage-dialog", &self.focus)
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(crate::theme::radius_card()))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.flyout)
                    .p(px(SPACE_XXL))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_LG))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child("分诊收件箱"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child("逐条把未分组任务分到项目或定到今天，清空收件箱。"),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_TINY))
                                    .text_color(p.faint)
                                    .child(
                                        "1-9 指派项目 · T 今天 18:00 · M 明天 · N 清除 · \
                                         P 优先级 · D 删除 · Enter 跳过 · Backspace 撤销",
                                    ),
                            ),
                    )
                    .child(body)
                    .child(footer),
            ))
            .into_any_element()
    }
}
