//! 分诊（Triage）弹层：把未分组任务逐条快速处置。
//!
//! 口径（与 React 版 `triage-dialog.tsx` 一致）：
//! 1. **候选集 = 未分组未完成任务**：`project_id IS NULL` 且未完成、未软删。
//!    这是「收件箱」的待处理堆，分诊的目标是把它们分到具体项目或补上日期。
//! 2. **每条只有三个动作**：指派项目 / 定今天到期 / 暂不处理（跳过）。
//!    一次只看一条，避免列表滚动式「批量」让分诊退化成浏览。
//! 3. **写路径走 core**：指派项目走 `update_todo_task` 的 project_id，
//!    定今天走 due_date = 今天零点。

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, FontWeight,
    SharedString, Window, div, px,
};
use orbit_core::models::business::{ListFilter, TodoProject, TodoTaskListItem};
use sqlx::SqlitePool;
use tokio::runtime::Handle;

use crate::service;
use crate::theme::{Palette, RADIUS_CARD, project_color};
use crate::ui::tokens::*;
use crate::ui::widgets::{self, ButtonKind};

/// 弹层宽度。
const SHEET_WIDTH: f32 = 520.;

/// 可撤销的上一个字段动作（Backspace 恢复并把任务拉回队首）。
struct TriageUndo {
    task: TodoTaskListItem,
    field: UndoField,
}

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
    /// 队列走空或用户关闭。
    Closed,
}

/// 分诊弹层。
pub struct TriageDialog {
    service: Handle,
    pool: Option<SqlitePool>,
    open: bool,
    loading: bool,
    /// 待分诊队列（一次只展示队首）。
    queue: Vec<TodoTaskListItem>,
    /// 可选项目（指派目标）。
    projects: Vec<TodoProject>,
    /// 正在选项目。
    picking_project: bool,
    message: Option<SharedString>,
    /// 已分诊（指派项目/日期/优先级等）计数。
    handled: usize,
    /// 跳过计数（Enter/S）。
    skipped: usize,
    /// 删除计数（Delete）。
    deleted: usize,
    /// 本轮开始时的队列总数（进度条分母）。
    total: usize,
    /// 最近一次字段动作（Backspace 撤销）。
    last_undo: Option<TriageUndo>,
    focus: FocusHandle,
}

impl TriageDialog {
    pub fn new(service: Handle, cx: &mut Context<Self>) -> Self {
        Self {
            service,
            pool: None,
            open: false,
            loading: false,
            queue: Vec::new(),
            projects: Vec::new(),
            picking_project: false,
            message: None,
            handled: 0,
            skipped: 0,
            deleted: 0,
            total: 0,
            last_undo: None,
            focus: cx.focus_handle(),
        }
    }

    /// 打开分诊：拉未分组任务与项目列表。
    pub fn open(&mut self, pool: SqlitePool, cx: &mut Context<Self>) {
        self.pool = Some(pool);
        self.open = true;
        self.picking_project = false;
        self.message = None;
        self.handled = 0;
        self.skipped = 0;
        self.deleted = 0;
        self.total = 0;
        self.last_undo = None;
        self.refresh(cx);
        cx.notify();
    }

    /// 关闭。
    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            // P-P2-25：关闭即释放队列/项目全集，实体只留轻量输入态。
            self.queue.clear();
            self.projects.clear();
            self.last_undo = None;
            self.pool = None;
            cx.emit(TriageEvent::Closed);
            cx.notify();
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
                            page_size: 200,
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
                    Ok((tasks, projects)) => {
                        this.total = this.total.max(tasks.len());
                        this.queue = tasks;
                        this.projects = projects;
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 当前队首任务。
    fn current(&self) -> Option<&TodoTaskListItem> {
        self.queue.first()
    }

    /// 指派到项目：写 project_id 后弹出队首。
    fn assign_project(&mut self, project_id: i64, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Project(task.project_id),
        };
        self.write_project(task.id, Some(project_id), Some(undo), cx);
    }

    /// 定今天：due_date = 今天 18:00。
    fn due_today(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let due = triage_due_ms(0);
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
        };
        self.write_due(task.id, Some(due), Some(undo), cx);
    }

    /// 定明天：due_date = 明天 18:00。
    fn due_tomorrow(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let due = triage_due_ms(1);
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
        };
        self.write_due(task.id, Some(due), Some(undo), cx);
    }

    /// 清除截止日期。
    fn clear_due(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let undo = TriageUndo {
            task: task.clone(),
            field: UndoField::Due(task.due_date),
        };
        self.write_due(task.id, None, Some(undo), cx);
    }

    /// 优先级循环：无 → 低 → 中 → 高 → 紧急 → 立即 → 无。
    fn cycle_priority(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let priority = (task.priority + 1) % 6;
        let previous = task.priority;
        let undo_task = task.clone();
        let task_id = task.id;
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_priority(&pool, task_id, priority).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    if let Some(task) = this.queue.first_mut() {
                        task.priority = priority;
                    }
                    this.last_undo = Some(TriageUndo {
                        task: undo_task,
                        field: UndoField::Priority(previous),
                    });
                    this.message = Some(
                        format!(
                            "优先级：{}",
                            crate::state::PRIORITY_LABELS[priority as usize]
                        )
                        .into(),
                    );
                    cx.emit(TriageEvent::Changed);
                }
                Err(error) => this.message = Some(error.into()),
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 删除当前任务（软删进回收站）。
    fn delete_current(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.current().cloned() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::delete_task(&pool, task.id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    this.queue.retain(|item| item.id != task.id);
                    this.deleted += 1;
                    cx.emit(TriageEvent::Changed);
                    if this.queue.is_empty() {
                        this.open = false;
                        cx.emit(TriageEvent::Closed);
                    }
                }
                Err(error) => this.message = Some(error.into()),
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 跳过：不写库，只把队首移到队尾（本轮不再看到它）。
    fn skip(&mut self, cx: &mut Context<Self>) {
        if !self.queue.is_empty() {
            self.skipped += 1;
            let task = self.queue.remove(0);
            self.queue.push(task);
            self.picking_project = false;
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
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_project(&pool, task_id, project_id).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.queue.retain(|task| task.id != task_id);
                        this.handled += 1;
                        this.picking_project = false;
                        this.last_undo = undo;
                        cx.emit(TriageEvent::Changed);
                        if this.queue.is_empty() {
                            this.open = false;
                            cx.emit(TriageEvent::Closed);
                        }
                    }
                    Err(error) => this.message = Some(error.into()),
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
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move { service::set_task_due(&pool, task_id, due).await })
                .await
                .unwrap_or_else(|error| Err(error.to_string()));
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.queue.retain(|task| task.id != task_id);
                        this.handled += 1;
                        this.last_undo = undo;
                        cx.emit(TriageEvent::Changed);
                        if this.queue.is_empty() {
                            this.open = false;
                            cx.emit(TriageEvent::Closed);
                        }
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Backspace：撤销最近一次字段动作，并把已处置的任务拉回队首。
    fn undo_last(&mut self, cx: &mut Context<Self>) {
        let Some(undo) = self.last_undo.take() else {
            return;
        };
        let Some(pool) = self.pool.clone() else {
            return;
        };
        let handle = self.service.clone();
        let TriageUndo { task, field } = undo;
        let task_id = task.id;
        // 优先级动作不弹出任务：就地恢复；其余动作已弹出，撤销时拉回队首。
        let previous_priority = match field {
            UndoField::Priority(previous) => Some(previous),
            _ => None,
        };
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
                match result {
                    Ok(()) => {
                        if let Some(previous) = previous_priority {
                            if let Some(item) =
                                this.queue.iter_mut().find(|item| item.id == task_id)
                            {
                                item.priority = previous;
                            }
                        } else {
                            this.queue.retain(|item| item.id != task_id);
                            this.queue.insert(0, task);
                            this.handled = this.handled.saturating_sub(1);
                        }
                        this.message = Some("已撤销上一步".into());
                        cx.emit(TriageEvent::Changed);
                    }
                    Err(error) => this.message = Some(error.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl EventEmitter<TriageEvent> for TriageDialog {}

impl Focusable for TriageDialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TriageDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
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
                    div().child("收件箱已清空，没有待分诊的任务")
                })
                .into_any_element(),
            Some(task) => {
                let title = task.title.clone();
                let remaining = self.queue.len();
                let mut card = div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .p(px(SPACE_LG))
                    .rounded(px(RADIUS_CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.card())
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.faint)
                            .child(format!("待分诊 {} 条", remaining)),
                    )
                    .child(widgets::progress(
                        &p,
                        if self.total == 0 {
                            0.
                        } else {
                            (self.handled + self.skipped + self.deleted) as f32 / self.total as f32
                        },
                    ))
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
                        .overflow_y_scroll();
                    if self.projects.is_empty() {
                        list = list.child(
                            div()
                                .py(px(SPACE_LG))
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child("还没有项目；先在侧栏新建一个。"),
                        );
                    } else {
                        for project in self.projects.clone() {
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
                                    .rounded(px(RADIUS))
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
                    card = card.child(list);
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
                    .text_color(p.danger)
                    .child(message.clone()),
            );
        }
        footer = footer.child(
            widgets::button(&p, "triage-close", "结束分诊", ButtonKind::Secondary)
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.close(cx))),
        );

        div()
            .id("triage-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(p.scrim)
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, _window, cx| {
                    let key = event.keystroke.key.as_str();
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
                        // 1-9：指派到第 N 个活跃项目（与列表顺序一致）。
                        digit if digit.len() == 1 => {
                            if let Some(index) = digit.chars().next().and_then(|c| c.to_digit(10))
                                && (1..=9).contains(&index)
                                && let Some(project) = this.projects.get(index as usize - 1)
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
            .child(
                div()
                    .id("triage-card")
                    .w(px(SHEET_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_LG))
                    .rounded(px(RADIUS_CARD))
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
            )
            .into_any_element()
    }
}
