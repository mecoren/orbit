//! 表格视图（M4）：7 列任务表格（标题 / 项目 / 优先级 / 状态 / 截止 / 开始 / 操作）。
//!
//! 规格对照 React 版 `apps/desktop/src/features/todo/desktop/task-table-view.tsx`：
//! 行高 30px（Argus 表格行），走 `v_virtual_list` 虚拟化（只渲染可见行）；列宽固定，表头与
//! 数据行共用同一套宽度保证逐列对齐。数据由宿主 `OrbitApp` 在每次快照刷新时
//! 通过 [`TableView::set_data`] 推入；视图自持只读展示模型，写操作只调
//! `OrbitApp` 的公开入口（打开详情 / 切换完成 / 收藏）。

use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use chrono::TimeZone as _;
use gpui_kit::base::{VirtualListScrollHandle, v_virtual_list};
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::models::business::{TodoProject, TodoTaskListItem};

use crate::app::OrbitApp;
use crate::state::{SortDir, SortKey, TODO_ACCENT};
use crate::theme::{self, Palette, PaletteId};
use crate::ui::tokens::{FONT_SM, FONT_XS, SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS};
use crate::ui::widgets;

/// 表头高度（Argus 表格表头 30）。
const HEADER_HEIGHT: f32 = 34.;
/// 数据行高度：虚拟列表按此值写 `Size`，渲染行必须严格同高（Argus 行 36）。
const ROW_HEIGHT: f32 = 30.;
/// 勾选框边长（与列表/看板同款方角框）。
const CHECKBOX_SIZE: f32 = 20.;

/// 固定列宽（标题列弹性、项目 112 / 优先级 62 / 状态 62 / 截止 86 / 开始 86 /
/// 操作 28）。右侧详情面板常驻 348 时表格只剩约 720，固定列必须收窄，
/// 否则弹性标题列会被挤成 0（2026-12-05 验收截图实测「标题空白」）。
const COL_PROJECT: f32 = 112.;
const COL_PRIORITY: f32 = 62.;
const COL_STATUS: f32 = 62.;
const COL_DUE: f32 = 86.;
const COL_START: f32 = 86.;
const COL_ACTION: f32 = 28.;

/// 表头「标题」的左侧让位：行内勾选框 20 + gap 8，保证表头文字与行标题左沿对齐。
const TITLE_INDENT: f32 = CHECKBOX_SIZE + SPACE_MD;

/// 优先级六档文案（与 React `PRIORITY_LABELS` 同档，末档按 GPUI 规格称「最高」）。
const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "最高"];
/// 状态色（与 React `STATUS_COLOR` 同源）。
const STATUS_PENDING: u32 = 0x6B7280;
const STATUS_DOING: u32 = 0x3B82F6;
const STATUS_DONE: u32 = 0x22C55E;
/// 收藏星标色（yellow-400，与列表行同色）。
const FAVORITE_COLOR: u32 = 0xFACC15;

/// 渲染行模型：把任务 + 项目映射预计算成只读展示数据，避免每帧查表/格式化。
struct TableRow {
    id: i64,
    title: SharedString,
    done: bool,
    favorite: bool,
    /// 已 clamp 到 0..=5，直接可作 [`PRIORITY_LABELS`] 下标。
    priority: usize,
    project: Option<(SharedString, Hsla)>,
    status_label: &'static str,
    status_color: Hsla,
    due_text: Option<SharedString>,
    start_text: Option<SharedString>,
    overdue: bool,
}

/// 任务表格视图：数据由 `OrbitApp::sync_views` 推送，滚动位置视图自持。
pub struct TableView {
    app: WeakEntity<OrbitApp>,
    /// 构造契约保留色板；渲染统一读 `Palette::current`，主题切换随宿主重绘生效。
    #[allow(dead_code)]
    palette: PaletteId,
    rows: Rc<Vec<TableRow>>,
    /// 行尺寸与 rows 同生命周期：render 只 clone `Rc`，不在每帧重建 20k `Size`。
    sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
    /// 当前排序（宿主偏好同步过来；表头点列切换）。
    sort_key: SortKey,
    sort_dir: SortDir,
    /// 多选集合与键盘/点击光标（宿主同步；行高亮与批量条共用）。
    selected: HashSet<i64>,
    cursor: Option<i64>,
}

impl TableView {
    pub fn new(
        app: WeakEntity<OrbitApp>,
        palette: PaletteId,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            app,
            palette,
            rows: Rc::new(Vec::new()),
            sizes: Rc::new(Vec::new()),
            scroll: VirtualListScrollHandle::new(),
            sort_key: SortKey::Manual,
            sort_dir: SortDir::Asc,
            selected: HashSet::new(),
            cursor: None,
        }
    }

    /// 宿主同步多选态与光标（表格行高亮；批量条动作集在宿主侧）。
    pub fn set_selection(
        &mut self,
        selected: HashSet<i64>,
        cursor: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if self.selected != selected || self.cursor != cursor {
            self.selected = selected;
            self.cursor = cursor;
            cx.notify();
        }
    }

    /// 宿主同步排序档（表头点击后由宿主回推，保证箭头与列表一致）。
    pub fn set_sort(&mut self, key: SortKey, dir: SortDir, cx: &mut Context<Self>) {
        if self.sort_key != key || self.sort_dir != dir {
            self.sort_key = key;
            self.sort_dir = dir;
            cx.notify();
        }
    }

    pub fn set_data(
        &mut self,
        tasks: Vec<TodoTaskListItem>,
        projects: Vec<TodoProject>,
        cx: &mut Context<Self>,
    ) {
        self.rows = Rc::new(build_rows(&tasks, &projects));
        self.sizes = Rc::new(
            (0..self.rows.len())
                .map(|_| size(px(1280.), px(ROW_HEIGHT)))
                .collect(),
        );
        cx.notify();
    }

    /// 单行：勾选框 + 标题（弹性列） | 项目 | 优先级 | 状态 | 截止 | 开始 | 星标。
    /// 勾选框/星标会 `stop_propagation`，点它们不会同时触发打开详情。
    fn render_row(&self, index: usize, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };

        let task_id = row.id;
        let done = row.done;
        let favorite = row.favorite;
        let priority = row.priority;
        let title = row.title.clone();
        let project = row.project.clone();
        let status_label = row.status_label;
        let status_color = row.status_color;
        let due_text = row.due_text.clone();
        let start_text = row.start_text.clone();
        let overdue = row.overdue;
        let selected = self.selected.contains(&task_id) || self.cursor == Some(task_id);

        let app_toggle = self.app.clone();
        let app_star = self.app.clone();
        let app_click = self.app.clone();
        let app_menu = self.app.clone();

        let checkbox_border = if done {
            p.muted
        } else {
            theme::priority_color(priority as i32)
        };
        let title_color = if done { p.muted } else { p.ink };

        let title_cell = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(SPACE_MD))
            .child(
                div()
                    .id(("table-checkbox", task_id as usize))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(CHECKBOX_SIZE))
                    .rounded(px(4.))
                    .border_2()
                    .border_color(checkbox_border)
                    .cursor_pointer()
                    .when(done, |style| {
                        style
                            .bg(p.muted)
                            .child(widgets::glyph("icons/check.svg", 13.).text_color(p.background))
                    })
                    .on_click(cx.listener(move |_this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        let _ = app_toggle
                            .update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .line_height(crate::theme::font(18.))
                    .text_color(title_color)
                    .when(done, |style| style.line_through())
                    .child(title),
            );

        let project_cell = match project {
            Some((name, color)) => div()
                .w(px(COL_PROJECT))
                .flex_shrink_0()
                .truncate()
                .text_size(crate::theme::font(13.))
                .text_color(color)
                .child(name),
            None => div()
                .w(px(COL_PROJECT))
                .flex_shrink_0()
                .truncate()
                .text_size(crate::theme::font(13.))
                .text_color(p.muted)
                .child("未分组"),
        };

        let priority_cell = div()
            .w(px(COL_PRIORITY))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(SPACE_SM))
            .text_size(crate::theme::font(FONT_XS))
            .text_color(if priority == 0 {
                p.muted
            } else {
                p.ink.opacity(0.85)
            })
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme::priority_color(priority as i32)),
            )
            .child(PRIORITY_LABELS[priority]);

        let status_cell = div()
            .w(px(COL_STATUS))
            .flex_shrink_0()
            .truncate()
            .text_size(crate::theme::font(FONT_XS))
            .text_color(status_color)
            .child(status_label);

        let due_color = if overdue { p.danger } else { p.muted };
        let due_cell = date_cell("icons/clock.svg", due_text.as_ref(), COL_DUE, due_color);
        let start_cell = date_cell(
            "icons/calendar-days.svg",
            start_text.as_ref(),
            COL_START,
            p.muted,
        );

        let (star_icon, star_color) = if favorite {
            ("icons/star-fill.svg", Hsla::from(rgb(FAVORITE_COLOR)))
        } else {
            ("icons/star.svg", p.muted.opacity(0.45))
        };
        let action_cell = div()
            .w(px(COL_ACTION))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id(("table-star", task_id as usize))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.))
                    .rounded(px(theme::RADIUS_SM))
                    .cursor_pointer()
                    .text_color(star_color)
                    .hover(move |style| style.bg(p.hover.opacity(0.6)))
                    .child(widgets::glyph(star_icon, 16.))
                    .on_click(cx.listener(move |_this, _: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        let _ = app_star.update(cx, |app, cx| {
                            app.set_favorite_public(task_id, !favorite, cx)
                        });
                    })),
            );

        div()
            .id(("table-row", task_id as usize))
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(SPACE_XL))
            .border_b_1()
            .border_color(p.stroke.opacity(0.3))
            .cursor_pointer()
            .when(selected, move |style| style.bg(p.accent_soft()))
            .hover(move |style| style.bg(p.hover.opacity(0.3)))
            .child(title_cell)
            .child(project_cell)
            .child(priority_cell)
            .child(status_cell)
            .child(due_cell)
            .child(start_cell)
            .child(action_cell)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_this, event: &MouseDownEvent, window, cx| {
                    let _ = app_menu.update(cx, |app, cx| {
                        app.open_task_menu(task_id, event.position, window, cx)
                    });
                    cx.stop_propagation();
                }),
            )
            .on_click(cx.listener(move |_this, event: &ClickEvent, window, cx| {
                let (shift, control) = match event {
                    ClickEvent::Mouse(click) => {
                        (click.down.modifiers.shift, click.down.modifiers.control)
                    }
                    _ => (false, false),
                };
                let _ = app_click.update(cx, |app, cx| {
                    app.row_click(task_id, shift, control, window, cx)
                });
            }))
            .into_any_element()
    }
}

impl Render for TableView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let body: AnyElement = if self.rows.is_empty() {
            empty_state(&p)
        } else {
            let list = v_virtual_list(
                cx.entity(),
                "table-rows",
                self.sizes.clone(),
                move |this, range, window, cx| {
                    range
                        .map(|index| this.render_row(index, window, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            div().flex_1().min_h_0().child(list).into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.table_header(&p, cx))
            .child(body)
    }
}

impl TableView {
    /// 表头：30px；标题/优先级/截止/开始四列可点击排序（同列再点切方向）。
    fn table_header(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_MD))
            .h(px(HEADER_HEIGHT))
            .w_full()
            .px(px(SPACE_XL))
            .bg(p.layer)
            .border_b_1()
            .border_color(p.stroke)
            .text_size(crate::theme::font(FONT_XS))
            .font_weight(FontWeight::NORMAL)
            .text_color(p.muted)
            .child(self.sort_cell(p, "标题", None, SortKey::Title, TITLE_INDENT, cx))
            .child(header_cell("项目", COL_PROJECT))
            .child(self.sort_cell(p, "优先级", Some(COL_PRIORITY), SortKey::Priority, 0., cx))
            .child(header_cell("状态", COL_STATUS))
            .child(self.sort_cell(p, "截止", Some(COL_DUE), SortKey::Due, 0., cx))
            .child(self.sort_cell(p, "开始", Some(COL_START), SortKey::Start, 0., cx))
            .child(div().w(px(COL_ACTION)).flex_shrink_0())
            .into_any_element()
    }

    fn sort_cell(
        &self,
        p: &Palette,
        label: &'static str,
        width: Option<f32>,
        key: SortKey,
        indent: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let palette = *p;
        let active = self.sort_key == key;
        let arrow = if active {
            if self.sort_dir == SortDir::Desc {
                " ↓"
            } else {
                " ↑"
            }
        } else {
            ""
        };
        let app = self.app.clone();
        let cell = div()
            .id(label)
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .pl(px(indent))
            .cursor_pointer()
            .rounded(px(4.))
            .hover(move |style| style.text_color(palette.ink))
            .on_click(cx.listener(move |_this, _: &ClickEvent, _window, cx| {
                let key = key.key();
                let _ = app.update(cx, |app, cx| app.set_sort_public(key, cx));
            }))
            .child(label)
            .child(arrow);
        match width {
            Some(width) => cell.w(px(width)).flex_shrink_0(),
            None => cell.flex_1().min_w_0(),
        }
        .into_any_element()
    }
}

/// 表头定宽单元格。
fn header_cell(label: &'static str, width: f32) -> AnyElement {
    div()
        .w(px(width))
        .flex_shrink_0()
        .truncate()
        .child(label)
        .into_any_element()
}

/// 日期列：小图标 + `MM-DD`；无日期显示占位「—」保持列对齐。
fn date_cell(
    icon: &'static str,
    text: Option<&SharedString>,
    width: f32,
    color: Hsla,
) -> AnyElement {
    let mut cell = div()
        .w(px(width))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(SPACE_XS))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(color);
    if let Some(text) = text {
        cell = cell.child(widgets::glyph(icon, 11.)).child(text.clone());
    } else {
        cell = cell.child("—");
    }
    cell.into_any_element()
}

/// 空态：表格整体无任务时的居中提示。
fn empty_state(p: &Palette) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .flex_col()
        .gap(px(SPACE_MD))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.))
                .rounded(px(theme::RADIUS_XL))
                .bg(p.muted)
                .text_color(p.muted)
                .child(widgets::glyph("icons/inbox.svg", 28.)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_SM))
                .text_color(p.muted)
                .child("暂无任务"),
        )
        .into_any_element()
}

/// 任务 + 项目快照 → 渲染行模型（含日期文案与逾期判定，渲染期不再查询）。
fn build_rows(tasks: &[TodoTaskListItem], projects: &[TodoProject]) -> Vec<TableRow> {
    let now = chrono::Local::now().timestamp_millis();
    let projects = project_map(projects);
    tasks
        .iter()
        .map(|task| {
            let done = task.done != 0;
            let priority = task.priority.clamp(0, 5) as usize;
            let status = if done { "done" } else { task.status.as_str() };
            let (status_label, status_color) = status_meta(status);
            TableRow {
                id: task.id,
                title: SharedString::from(task.title.clone()),
                done,
                favorite: task.is_favorite != 0,
                priority,
                project: task.project_id.and_then(|id| projects.get(&id).cloned()),
                status_label,
                status_color: Hsla::from(rgb(status_color)),
                due_text: task.due_date.map(format_date),
                start_text: task.start_date.map(format_date),
                overdue: !done && task.due_date.is_some_and(|due| due < now),
            }
        })
        .collect()
}

/// 状态 key →（中文文案，语义色值）。未知状态按待处理渲染。
fn status_meta(status: &str) -> (&'static str, u32) {
    match status {
        "doing" => ("进行中", STATUS_DOING),
        "done" => ("已完成", STATUS_DONE),
        _ => ("待处理", STATUS_PENDING),
    }
}

/// 项目 id →（标题，染色）映射，颜色取项目 hex_color，非法值回落待办强调色。
fn project_map(projects: &[TodoProject]) -> HashMap<i64, (SharedString, Hsla)> {
    let fallback = Hsla::from(rgb(TODO_ACCENT));
    projects
        .iter()
        .map(|project| {
            let color = hex_color(&project.hex_color).unwrap_or(fallback);
            (
                project.id,
                (SharedString::from(project.title.clone()), color),
            )
        })
        .collect()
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

/// 日期列固定 `MM-DD`；时间戳非法时回落占位符。
fn format_date(timestamp: i64) -> SharedString {
    chrono::Local
        .timestamp_millis_opt(timestamp)
        .single()
        .map(|time| SharedString::from(time.format("%m-%d").to_string()))
        .unwrap_or_else(|| SharedString::from("—"))
}
