//! 看板视图（M4）：按「状态」分组的三列看板。
//!
//! 规格对照 React 版 `apps/desktop-tauri/src/features/todo/desktop/kanban-view.tsx`：
//! 三列 待处理/进行中/已完成，列宽 288px、列距 16px，整块横向滚动；列内
//! 纵向滚动。卡片点击打开详情、勾选框切换完成态，两者都只调用 `OrbitApp`
//! 的公开写入口（视图自持数据，不承载业务逻辑）。

use std::collections::HashMap;

use chrono::TimeZone as _;
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::models::business::{TodoProject, TodoTaskListItem};

use crate::app::OrbitApp;
use crate::logic;
use crate::theme::{self, Palette, PaletteId};
use crate::ui::widgets;

/// 看板列宽（React `w-72` = 18rem = 288px）。
const COLUMN_WIDTH: f32 = 288.;
/// 列间距（React `gap-4`）。
const COLUMN_GAP: f32 = 16.;
/// 看板四周留白。
const BOARD_PADDING: f32 = 16.;
/// 列头高度。
const COLUMN_HEADER_HEIGHT: f32 = 36.;
/// 列内边距。
const COLUMN_PADDING: f32 = 8.;
/// 卡片之间/卡片与列头之间的间距。
const CARD_GAP: f32 = 8.;

/// 状态色（与 React `STATUS_COLOR` 同源）。
fn status_pending() -> u32 {
    crate::theme::kanban_status_hex(0)
}
fn status_doing() -> u32 {
    crate::theme::kanban_status_hex(1)
}
fn status_done() -> u32 {
    crate::theme::kanban_status_hex(2)
}

/// 看板视图：三列按状态分组，数据由宿主 `OrbitApp` 在每次刷新时
/// 通过 [`KanbanView::set_data`] 推入。
pub struct KanbanView {
    tasks: Vec<TodoTaskListItem>,
    projects: Vec<TodoProject>,
    app: WeakEntity<OrbitApp>,
}

impl KanbanView {
    pub fn new(
        app: WeakEntity<OrbitApp>,
        _palette: PaletteId,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            tasks: Vec::new(),
            projects: Vec::new(),
            app,
        }
    }

    pub fn set_data(
        &mut self,
        tasks: Vec<TodoTaskListItem>,
        projects: Vec<TodoProject>,
        cx: &mut Context<Self>,
    ) {
        self.tasks = tasks;
        self.projects = projects;
        cx.notify();
    }

    /// 一列：列头（状态圆点 + 名称 + 计数）+ 可纵向滚动的卡片区。
    #[allow(clippy::too_many_arguments)]
    fn render_column(
        &self,
        p: &Palette,
        title: &'static str,
        status_color: u32,
        tasks: &[&TodoTaskListItem],
        projects: &HashMap<i64, (String, Hsla)>,
        now_ms: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app = self.app.clone();
        let header = div()
            .flex()
            .items_center()
            .gap(px(CARD_GAP))
            .h(px(COLUMN_HEADER_HEIGHT))
            .px(px(2.))
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(8.))
                    .rounded(px(4.))
                    .bg(Hsla::from(rgb(status_color))),
            )
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(
                div()
                    .text_size(crate::theme::font(12.))
                    .text_color(p.muted)
                    .child(tasks.len().to_string()),
            );

        let body: AnyElement = if tasks.is_empty() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font(12.))
                .text_color(p.muted.opacity(0.6))
                .child("暂无任务")
                .into_any_element()
        } else {
            div()
                .id(SharedString::from(format!("kanban-column-{title}")))
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(CARD_GAP))
                .overflow_y_scroll()
                .children(
                    tasks
                        .iter()
                        .map(|task| task_card(task, p, projects, now_ms, &app, cx))
                        .collect::<Vec<_>>(),
                )
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(COLUMN_WIDTH))
            .h_full()
            .rounded(px(crate::theme::radius_card()))
            .bg(p.background.opacity(0.5))
            .p(px(COLUMN_PADDING))
            .child(header)
            .child(body)
            .into_any_element()
    }
}

impl Render for KanbanView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let now_ms = chrono::Local::now().timestamp_millis();

        let mut pending = Vec::new();
        let mut doing = Vec::new();
        let mut done = Vec::new();
        for task in &self.tasks {
            match task.status.as_str() {
                "doing" => doing.push(task),
                // 已完成列按 done_at 倒序：缺完成时间的残留行排最后。
                "done" => done.push(task),
                _ => pending.push(task),
            }
        }
        sort_by_position(&mut pending);
        sort_by_position(&mut doing);
        sort_by_done_at(&mut done);

        let projects = project_map(&self.projects);
        let columns = [
            self.render_column(
                &p,
                "待处理",
                status_pending(),
                &pending,
                &projects,
                now_ms,
                cx,
            ),
            self.render_column(&p, "进行中", status_doing(), &doing, &projects, now_ms, cx),
            self.render_column(&p, "已完成", status_done(), &done, &projects, now_ms, cx),
        ];

        div()
            .id("kanban-board")
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(COLUMN_GAP))
            .p(px(BOARD_PADDING))
            .overflow_x_scroll()
            .children(columns)
    }
}

/// 单张任务卡片：勾选框 + 标题/元信息。勾选框切换完成态，标题/元信息区
/// 点击打开详情（勾选框是卡片内的兄弟节点，点它不会冒泡到详情点击）。
fn task_card(
    task: &TodoTaskListItem,
    p: &Palette,
    projects: &HashMap<i64, (String, Hsla)>,
    now_ms: i64,
    app: &WeakEntity<OrbitApp>,
    cx: &mut Context<KanbanView>,
) -> AnyElement {
    let done = task.done != 0;
    let task_id = task.id;
    let checkbox_border = if done {
        p.muted
    } else {
        theme::priority_color(task.priority)
    };
    let title_color = if done { p.muted } else { p.ink };
    let overdue = !done && task.due_date.is_some_and(|due| due < now_ms);
    let project = task.project_id.and_then(|id| projects.get(&id).cloned());

    let meta = if project.is_none() && task.due_date.is_none() {
        None
    } else {
        let mut meta = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(crate::theme::font(11.))
            .text_color(p.muted);
        if let Some((name, color)) = project {
            meta = meta.child(div().text_color(color).child(name));
            if task.due_date.is_some() {
                meta = meta.child(div().text_color(p.muted.opacity(0.6)).child("·"));
            }
        }
        if let Some(due) = task.due_date {
            let due_color = if overdue { p.danger } else { p.muted };
            meta = meta.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_color(due_color)
                    .child(widgets::glyph("icons/calendar-days.svg", 11.))
                    .child(format_due(due)),
            );
        }
        Some(meta)
    };

    let app_for_open = app.clone();
    let app_for_toggle = app.clone();

    div()
        .id(("kanban-card", task_id as usize))
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(crate::theme::radius_menu()))
        .border_1()
        .border_color(p.stroke.opacity(0.5))
        .bg(p.card())
        .p(px(theme::kanban_card_padding()))
        .when(done, |style| style.opacity(0.55))
        .hover(move |style| style.bg(p.hover.opacity(0.35)))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .child(
                    div()
                        .id(("kanban-toggle", task_id as usize))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .mt(px(1.))
                        .size(px(16.))
                        .rounded(px(crate::theme::radius_checkbox()))
                        .border_2()
                        .border_color(checkbox_border)
                        .cursor_pointer()
                        .when(done, |style| {
                            style.bg(p.muted).child(
                                widgets::glyph("icons/check.svg", 11.).text_color(p.background),
                            )
                        })
                        .on_click(cx.listener(move |_this, _: &ClickEvent, _window, cx| {
                            let _ = app_for_toggle
                                .update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                        })),
                )
                .child(
                    div()
                        .id(("kanban-open", task_id as usize))
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(3.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |_this, _: &ClickEvent, window, cx| {
                            let _ = app_for_open
                                .update(cx, |app, cx| app.open_detail(task_id, window, cx));
                        }))
                        .child(
                            div()
                                .overflow_hidden()
                                .text_size(crate::theme::font(13.))
                                .line_height(crate::theme::font(18.))
                                .text_color(title_color)
                                .child(task.title.clone()),
                        )
                        .children(meta),
                ),
        )
        .into_any_element()
}

/// 项目 id →（标题，染色）映射，颜色取项目 hex_color，非法值回落待办强调色。
fn project_map(projects: &[TodoProject]) -> HashMap<i64, (String, Hsla)> {
    let fallback = Hsla::from(rgb(crate::theme::todo_accent_hex()));
    projects
        .iter()
        .map(|project| {
            let color = hex_color(&project.hex_color).unwrap_or(fallback);
            (project.id, (project.title.clone(), color))
        })
        .collect()
}

/// 列内顺序：position 升序，同位置按创建时间倒序（与列表「手动排序」同口径）。
fn sort_by_position(tasks: &mut [&TodoTaskListItem]) {
    tasks.sort_by(|a, b| {
        a.position
            .total_cmp(&b.position)
            .then_with(|| b.created_at.cmp(&a.created_at))
    });
}

/// 已完成列顺序：完成时间倒序，缺失完成时间的行排最后。
fn sort_by_done_at(tasks: &mut [&TodoTaskListItem]) {
    tasks.sort_by(|a, b| match (a.done_at, b.done_at) {
        (Some(a_at), Some(b_at)) => b_at
            .cmp(&a_at)
            .then_with(|| a.position.total_cmp(&b.position)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.position.total_cmp(&b.position),
    });
}

/// `#rrggbb` → Hsla；长度不对或非十六进制返回 None。
fn hex_color(hex: &str) -> Option<Hsla> {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return None;
    }
    u32::from_str_radix(value, 16)
        .ok()
        .map(|value| Hsla::from(rgb(value)))
}

/// 截止日期短文案：今天/明天/昨天，其余 `MM-DD`（与列表行同口径）。
fn format_due(due: i64) -> String {
    let today = logic::today_zero();
    let due_day = logic::day_start(due);
    let days = (due_day - today) / logic::DAY_MS;
    match days {
        0 => "今天".into(),
        1 => "明天".into(),
        -1 => "昨天".into(),
        _ => chrono::Local
            .timestamp_millis_opt(due)
            .single()
            .map(|time| time.format("%m-%d").to_string())
            .unwrap_or_else(|| "—".into()),
    }
}
