//! 四象限矩阵视图（M5）——**当前未接线**：实际矩阵为 `app.rs` 内联实现
//! （分类 `urgent = 截止早于今日结束`、`important = priority >= 3`，每格虚拟列表
//! 全量可滚动）。本文件为 M5 遗留视图，保留编译但无调用；如需启用先对齐口径。
//!
//! 象限口径（只看 `done == 0`，按 ①②③④ 顺序判断、命中即止，同一任务只进一格）：
//! ① 重要且紧急：`priority >= 4`，或 `priority >= 2` 且到期早于今天结束；
//! ② 重要不紧急：`priority >= 2`；
//! ③ 紧急不重要：到期时间早于当前时刻（逾期或今天已过点）；
//! ④ 不重要不紧急：其余任务。
//!
//! 每格先按「优先级降序 → 到期升序（无到期沉底）→ 创建时间降序」排序，最多铺
//! 6 张卡片，超出以「还有 N 条」提示；卡片点击打开任务详情，左侧复选框完成。

use chrono::TimeZone;
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::models::business::{TodoProject, TodoTaskListItem};

use crate::app::OrbitApp;
use crate::theme::{Palette, PaletteId, priority_color};
use crate::ui::tokens::{FONT_XS, ICON_SM, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS};
use crate::ui::widgets;

/// 每格最多铺开的卡片数，超出显示「还有 N 条」。
const VISIBLE_PER_QUADRANT: usize = 6;

/// 象限静态元信息：标题与右上角图标（沿用仓库已接入的 lucide 资源）。
struct QuadrantMeta {
    title: &'static str,
    icon: &'static str,
}

/// 2×2 网格固定顺序：①重要且紧急、②重要不紧急、③紧急不重要、④不重要不紧急。
const QUADRANTS: [QuadrantMeta; 4] = [
    QuadrantMeta {
        title: "重要且紧急",
        icon: "icons/zap.svg",
    },
    QuadrantMeta {
        title: "重要不紧急",
        icon: "icons/calendar.svg",
    },
    QuadrantMeta {
        title: "紧急不重要",
        icon: "icons/clock.svg",
    },
    QuadrantMeta {
        title: "不重要不紧急",
        icon: "icons/circle-minus.svg",
    },
];

pub struct MatrixView {
    app: WeakEntity<OrbitApp>,
    projects: Vec<TodoProject>,
    /// 四个象限的任务桶（下标与 [`QUADRANTS`] 对齐），`set_data` 时整体重算。
    quadrants: [Vec<TodoTaskListItem>; 4],
}

impl MatrixView {
    pub fn new(
        app: WeakEntity<OrbitApp>,
        _palette: PaletteId,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            app,
            projects: Vec::new(),
            quadrants: std::array::from_fn(|_| Vec::new()),
        }
    }

    /// 灌入全量任务与项目，按象限口径分桶并排序（只保留未完成、未删除的任务）。
    pub fn set_data(
        &mut self,
        tasks: Vec<TodoTaskListItem>,
        projects: Vec<TodoProject>,
        cx: &mut Context<Self>,
    ) {
        self.projects = projects;

        let today_end = crate::logic::today_end();
        let now = chrono::Local::now().timestamp_millis();
        let mut quadrants: [Vec<TodoTaskListItem>; 4] = std::array::from_fn(|_| Vec::new());
        for task in tasks {
            if task.done != 0 || task.is_deleted != 0 {
                continue;
            }
            quadrants[quadrant_of(&task, today_end, now)].push(task);
        }
        for bucket in quadrants.iter_mut() {
            bucket.sort_by(compare_tasks);
        }
        self.quadrants = quadrants;
        cx.notify();
    }
}

impl Render for MatrixView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);

        // 两行各 flex_1：窗口高度变化时四个象限始终等分。
        let mut grid = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(SPACE_LG))
            .p(px(SPACE_XL));
        for row in 0..2 {
            let mut row_element = div().flex().flex_row().flex_1().min_h_0().gap(px(SPACE_LG));
            for column in 0..2 {
                let index = row * 2 + column;
                row_element = row_element.child(render_quadrant(
                    index,
                    &self.quadrants[index],
                    &self.projects,
                    &p,
                    cx,
                ));
            }
            grid = grid.child(row_element);
        }
        grid
    }
}

/// 单个象限：标题行（名称 + 计数 + 右上图标）+ 可滚动的卡片列。
fn render_quadrant(
    index: usize,
    tasks: &[TodoTaskListItem],
    projects: &[TodoProject],
    p: &Palette,
    cx: &mut Context<MatrixView>,
) -> AnyElement {
    let meta = &QUADRANTS[index];
    let accent = quadrant_accent(p, index);
    let total = tasks.len();

    let header = div()
        .flex()
        .items_center()
        .gap(px(SPACE_SM))
        .px(px(SPACE_LG))
        .h(px(36.))
        .border_b_1()
        .border_color(p.stroke.opacity(0.5))
        .child(
            div()
                .text_size(crate::theme::font(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(meta.title),
        )
        .child(
            div()
                .text_size(crate::theme::font(11.))
                .text_color(p.muted)
                .child(total.to_string()),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .text_color(accent)
                .child(widgets::glyph(meta.icon, ICON_SM)),
        );

    let mut body = div()
        .id(("matrix-quadrant", index))
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(SPACE_SM))
        .p(px(SPACE_MD))
        .overflow_y_scroll();

    if total == 0 {
        body = body.child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_size(crate::theme::font(FONT_XS))
                .text_color(p.muted)
                .child("暂无任务"),
        );
    } else {
        for task in tasks.iter().take(VISIBLE_PER_QUADRANT) {
            body = body.child(render_card(task, projects, p, cx));
        }
        if total > VISIBLE_PER_QUADRANT {
            body = body.child(
                div()
                    .px(px(SPACE_SM))
                    .text_size(crate::theme::font(11.))
                    .text_color(p.muted)
                    .child(format!("还有 {} 条", total - VISIBLE_PER_QUADRANT)),
            );
        }
    }

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .rounded(px(crate::theme::radius_card()))
        .bg(p.card().opacity(0.6))
        .border_1()
        .border_color(p.stroke.opacity(0.6))
        .overflow_hidden()
        .child(header)
        .child(body)
        .into_any_element()
}

/// 单张任务卡片：左侧复选框（勾选完成）+ 标题 + 项目/日期行；点击卡片打开详情。
fn render_card(
    task: &TodoTaskListItem,
    projects: &[TodoProject],
    p: &Palette,
    cx: &mut Context<MatrixView>,
) -> AnyElement {
    let id = task.id;
    let now = chrono::Local::now().timestamp_millis();
    let hover_accent = p.hover;

    let project = task
        .project_id
        .and_then(|project_id| projects.iter().find(|project| project.id == project_id));
    let project_name = project.map(|project| project.title.clone());
    let project_color = project
        .and_then(|project| hex_color(&project.hex_color))
        .unwrap_or_else(|| Hsla::from(rgb(crate::theme::todo_accent_hex())));

    let title = div()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(crate::theme::font(FONT_XS))
        .line_height(crate::theme::font(16.))
        .text_color(p.ink)
        .child(task.title.clone());

    let mut meta = div()
        .flex()
        .items_center()
        .gap(px(SPACE_XS))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(crate::theme::font(11.))
        .text_color(p.muted);
    if let Some(name) = project_name {
        meta = meta
            .child(div().text_color(project_color).child(name))
            .child(div().text_color(p.muted.opacity(0.6)).child("·"));
    }
    if let Some(due) = task.due_date {
        meta = meta.child(
            div()
                .text_color(if due < now { p.danger } else { p.muted })
                .child(format_due(due)),
        );
    }

    let checkbox = div()
        .id(("matrix-checkbox", id as usize))
        .flex()
        .items_center()
        .justify_center()
        .size(px(14.))
        .rounded(px(crate::theme::radius_checkbox()))
        .border_2()
        .border_color(priority_color(task.priority))
        .cursor_pointer()
        .hover(move |style| style.border_color(p.accent))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            // 勾选只切完成态：先拦掉冒泡，避免同一次点击继续触发卡片打开详情。
            cx.stop_propagation();
            let _ = this
                .app
                .update(cx, |app, cx| app.toggle_task_public(id, false, cx));
        }));

    div()
        .id(("matrix-card", id as usize))
        .flex()
        .items_start()
        .gap(px(SPACE_MD))
        .p(px(SPACE_MD))
        .rounded(px(crate::theme::radius_menu()))
        .bg(p.card())
        .border_1()
        .border_color(p.stroke.opacity(0.4))
        .cursor_pointer()
        .hover(move |style| style.bg(hover_accent.opacity(0.4)))
        .child(checkbox)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap(px(SPACE_XS))
                .child(title)
                .child(meta),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            let _ = this
                .app
                .update(cx, |app, cx| app.open_detail(id, window, cx));
        }))
        .into_any_element()
}

/// 象限强调色：①红 ②琥珀 ③蓝 ④绿（与 React 版 `QUADRANT_COLOR` 语义一致）。
fn quadrant_accent(p: &Palette, index: usize) -> Hsla {
    match index {
        0 => p.danger,
        1 => p.warn,
        2 => p.accent,
        _ => p.success(),
    }
}

/// 分桶口径：按 ①②③④ 顺序判断，命中即止。
fn quadrant_of(task: &TodoTaskListItem, today_end: i64, now: i64) -> usize {
    let due = task.due_date;
    if task.priority >= 4 || (task.priority >= 2 && due.is_some_and(|due| due < today_end)) {
        0
    } else if task.priority >= 2 {
        1
    } else if due.is_some_and(|due| due < now) {
        2
    } else {
        3
    }
}

/// 象限内排序：优先级降序 → 到期升序 → 创建时间降序。
fn compare_tasks(a: &TodoTaskListItem, b: &TodoTaskListItem) -> std::cmp::Ordering {
    b.priority
        .cmp(&a.priority)
        .then_with(|| due_rank(a).cmp(&due_rank(b)))
        .then_with(|| b.created_at.cmp(&a.created_at))
}

/// 无到期任务排在所有有到期任务之后。
fn due_rank(task: &TodoTaskListItem) -> i64 {
    task.due_date.unwrap_or(i64::MAX)
}

/// 到期文案：今天/明天/昨天，其余 `MM-DD`。
fn format_due(due: i64) -> String {
    let today = crate::logic::today_zero();
    let due_day = crate::logic::day_start(due);
    match (due_day - today) / crate::logic::DAY_MS {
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

/// 解析 `#RRGGBB` 项目色；非法值交给调用方兜底。
fn hex_color(hex: &str) -> Option<Hsla> {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return None;
    }
    u32::from_str_radix(value, 16)
        .ok()
        .map(|value| Hsla::from(rgb(value)))
}
