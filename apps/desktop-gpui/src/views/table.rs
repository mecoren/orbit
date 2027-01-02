//! 表格视图：7 列任务表格（完成/标题/项目/标签/开始/截止/时长 + 行尾收藏）。
//!
//! 规格对照 React 版 `apps/desktop-tauri/src/features/todo/desktop/task-table-view.tsx`：
//! 行高 30px（Argus 表格行），走 `v_virtual_list` 虚拟化（只渲染可见行）；数据由
//! 宿主 `OrbitApp` 在每次快照刷新时通过 [`TableView::set_data`] 推入；视图自持
//! 只读展示模型，写操作只调 `OrbitApp` 的公开入口（打开详情 / 切换完成 / 收藏 /
//! 多选）。
//!
//! A3 增补：列宽可拖（边界 5px 热区、双击列宽复位该列）、列顺序可调、列可隐藏
//! （标题/操作列固定）；宽度/顺序/可见性经 `Prefs` 落盘 `settings.json`。

use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::base::{ElementExt as _, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::prelude::*;
use gpui_kit::*;
use orbit_core::models::business::{TodoLabel, TodoProject, TodoTaskListItem};

use crate::app::OrbitApp;
use crate::state::{SortDir, SortKey};
use crate::theme::{self, Palette, PaletteId};
use crate::ui::menu::{self as orbit_menu, MenuAnchor, MenuItem as OrbitMenuItem};
use crate::ui::select::{SelectOption, select_button};
use crate::ui::tokens::{FONT_SM, FONT_XS, SPACE_MD, SPACE_XS};
use crate::ui::widgets;

/// 表头高度（Argus 表格表头 30）。
const HEADER_HEIGHT: f32 = 34.;
/// 表格内容最小宽度：对齐 Tauri `min-w-[860px]`，窄内容区/打开详情栏时改为横向滚动，
/// 不再压缩标题列导致列间叠字。
pub const TABLE_MIN_WIDTH: f32 = 860.;
/// 勾选框边长（与列表/看板同款方角框；Argus 通用 18）。
const CHECKBOX_SIZE: f32 = 18.;

/// 表头「标题」的左侧让位：行内勾选框 + gap 8，保证表头文字与行标题左沿对齐。
const TITLE_INDENT: f32 = CHECKBOX_SIZE + SPACE_MD;

/// 任务表格的五个可选列（标题固定第一、收藏星标固定末列）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Column {
    Project,
    Labels,
    Start,
    Due,
    Duration,
}

impl Column {
    const ALL: [Column; 5] = [
        Column::Project,
        Column::Labels,
        Column::Start,
        Column::Due,
        Column::Duration,
    ];

    fn index(self) -> usize {
        match self {
            Column::Project => 0,
            Column::Labels => 1,
            Column::Start => 2,
            Column::Due => 3,
            Column::Duration => 4,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Column::Project => "project",
            Column::Labels => "labels",
            Column::Start => "start",
            Column::Due => "due",
            Column::Duration => "duration",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Column::ALL.into_iter().find(|column| column.key() == key)
    }

    fn label(self) -> &'static str {
        match self {
            Column::Project => "项目",
            Column::Labels => "标签",
            Column::Start => "开始",
            Column::Due => "截止",
            Column::Duration => "时长",
        }
    }

    /// 默认列宽（项目/标签/开始/截止/时长；标题弹性、操作 28）。
    ///
    /// 项目/标签列按真实中文内容（如「【示例】生活」「【示例】紧急」）留足宽度，
    /// 避免初开表就出现两列半截省略号；日期列保持相对文案可读。
    fn default_width(self) -> f32 {
        match self {
            Column::Project => 120.,
            Column::Labels => 140.,
            // 「大约 N 小时内 / 大约 N 分钟内」相对文案 + 图标 + 单元格内边距。
            Column::Start => 120.,
            Column::Due => 120.,
            Column::Duration => 52.,
        }
    }

    fn min_width(self) -> f32 {
        match self {
            Column::Project | Column::Duration => 48.,
            _ => 60.,
        }
    }

    fn max_width(self) -> f32 {
        400.
    }

    fn sort_key(self) -> Option<SortKey> {
        match self {
            Column::Start => Some(SortKey::Start),
            Column::Due => Some(SortKey::Due),
            _ => None,
        }
    }
}

const COL_ACTION: f32 = 28.;
/// 表头尾部操作区（排序 select + 列选择）与表体行尾（收藏钮）共用宽度。
///
/// 两侧保留同一段尾部宽度，表头可选列才会与表体单元格逐列对齐；
/// 否则表头的 sort/columns 控件会把列整体左推约 120px（2026-12-08 18r 实测）。
const TRAILING_WIDTH: f32 = 160.;

/// 截图辅助环境变量缓存：缺省时不再每帧做 3 次 env 查询。
struct TableProbeEnv {
    drag: bool,
    tip: bool,
    select: bool,
}

fn table_probe_env() -> &'static TableProbeEnv {
    static ENV: std::sync::OnceLock<TableProbeEnv> = std::sync::OnceLock::new();
    ENV.get_or_init(|| TableProbeEnv {
        drag: std::env::var("ORBIT_START_TABLE_DRAG").is_ok_and(|value| value == "1"),
        tip: std::env::var("ORBIT_START_TABLE_TIP").is_ok_and(|value| value == "1"),
        select: std::env::var("ORBIT_START_SELECT").is_ok_and(|value| value == "1"),
    })
}

/// 表头拖拽载荷：只携带被拖动的列；拖拽过程与列位置由表自身持有。
#[derive(Clone, Copy)]
struct ColumnDrag {
    column: Column,
}

/// 表头拖拽载具：Argus 同款空视图（视觉由抬起条与本列内容承担）。
struct ColumnDragGhost;

impl Render for ColumnDragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// 一次表头拖拽：窗口坐标里的抓取点/指针、被拖列起点与当前可见列布局。
struct HeaderDrag {
    column: Column,
    grab_x: f32,
    pointer_x: f32,
    /// 被拖列按下时的窗口 x（列内容左沿）。
    start_x: f32,
    /// 第一个可见可选列的窗口 x（重排后按宽度重算位置）。
    origin_x: f32,
    /// 可见可选列当前布局位置（窗口 x）。
    places: HashMap<Column, f32>,
}

/// 任务 → 存活提醒（快照投影；行内 chip 用）。
type ReminderMap = HashMap<i64, Vec<orbit_core::api::todo_api::ProjectedReminder>>;

/// 渲染行模型：把任务 + 项目映射预计算成只读展示数据，避免每帧查表/格式化。
#[derive(Clone)]
struct TableRow {
    id: i64,
    title: SharedString,
    done: bool,
    favorite: bool,
    /// 已 clamp 到 0..=5，直接可作 [`PRIORITY_LABELS`] 下标。
    priority: usize,
    /// 子任务完成百分比（0 = 不显示；Tauri 标题列右侧徽标）。
    percent: f64,
    project: Option<(SharedString, Hsla)>,
    /// 全部标签（色点 + 名；列内最多展示两枚再省略）。
    labels: Vec<(SharedString, Hsla)>,
    due_ms: Option<i64>,
    start_ms: Option<i64>,
    /// 预计时长（"45m" / "2h"）。
    duration_text: Option<SharedString>,
    overdue: bool,
    /// 行内提醒（Tauri ReminderChip：HH:mm；已到期未完成红色）。
    reminder: Option<crate::logic::DisplayReminder>,
    /// 已加入「我的一天」（行尾快捷钮高亮）。
    my_day_today: bool,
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
    /// 内容总高（set_data 一次算好；渲染帧不再 5 万次求和）。
    content_height: f32,
    /// id → 行索引（j/k 滚动定位 O(1)；随 set_data 重建）。
    row_index: HashMap<i64, usize>,
    scroll: VirtualListScrollHandle,
    /// 横向滚动（内容宽 < [`TABLE_MIN_WIDTH`] 时整表横向滚动；表头与表体共用）。
    h_scroll: ScrollHandle,
    /// 表级键盘焦点：整张表只有一个 Tab 停靠点，方向键由宿主根路由移动光标
    /// （Argus `tables/view.rs`：行不是 Tab 停靠，选择键在表级）。
    focus: FocusHandle,
    /// 当前排序（宿主偏好同步过来；表头点列切换）。
    sort_key: SortKey,
    sort_dir: SortDir,
    /// 多选集合与键盘/点击光标（宿主同步；行高亮与批量条共用）。
    selected: HashSet<i64>,
    cursor: Option<i64>,
    /// 五个可选列的宽度（按 [`Column::ALL`] 下标；列顺序变化不改变宽度归属）。
    widths: [f32; 5],
    /// 可见列顺序（隐藏列仍保留在数组中，渲染时跳过，重新显示即恢复原位）。
    order: Vec<Column>,
    /// 隐藏列集合。
    hidden: HashSet<Column>,
    /// 列宽拖拽起点：(列, 按下时指针 x, 起始宽度)。
    resize: Option<(Column, f32, f32)>,
    /// C7：列宽双击复位 wash（列, 触发时刻, 代次；700ms 淡出）。
    restored: Option<(Column, std::time::Instant, u64)>,
    /// 列复位 wash 代次（每次双击递增，重启同列动画）。
    restore_seq: u64,
    /// 表头整列拖拽状态（一次只有一个列被拖动）。
    column_drag: Option<HeaderDrag>,
    /// 拖拽/落位后仍抬起的列（滑行归位期间继续画贯通抬起条）。
    column_lifted: Option<Column>,
    /// 列 FLIP：key = Column::key()，坐标为列 x（Argus header.rs 220ms 滑行）。
    column_flip: crate::ui::flip::Flips,
    /// 截图辅助：`ORBIT_START_TABLE_DRAG=1` 启动后合成一次拖动中状态（只开一次）。
    drag_probed: bool,
    /// 截图辅助：`ORBIT_START_TABLE_TIP=1` 启动后在首行标题处展示一次单元格提示。
    tip_probed: bool,
    /// C7：表头单元格窗口 bounds（wash 定位用，prepaint 每帧刷新）。
    header_bounds: Rc<std::cell::RefCell<HashMap<Column, Bounds<Pixels>>>>,
    /// C7：表格容器窗口 bounds。
    table_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// C7：列边缘悬停（列, 起始时刻）与代次（700ms 后出提示）。
    edge: Option<(Column, std::time::Instant)>,
    edge_seq: u64,
    /// 已展示的列宽提示宿主 seq（离场按 seq 收起）。
    edge_tooltip: Option<u64>,
    /// 截图辅助：`ORBIT_START_SELECT=1` 启动后展开一次排序 listbox。
    select_probed: bool,
}

impl TableView {
    pub fn new(
        app: WeakEntity<OrbitApp>,
        palette: PaletteId,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            app,
            palette,
            rows: Rc::new(Vec::new()),
            sizes: Rc::new(Vec::new()),
            content_height: 0.,
            row_index: HashMap::new(),
            scroll: VirtualListScrollHandle::new(),
            h_scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            sort_key: SortKey::Manual,
            sort_dir: SortDir::Asc,
            selected: HashSet::new(),
            cursor: None,
            widths: [
                Column::Project.default_width(),
                Column::Labels.default_width(),
                Column::Start.default_width(),
                Column::Due.default_width(),
                Column::Duration.default_width(),
            ],
            order: Column::ALL.to_vec(),
            hidden: HashSet::new(),
            resize: None,
            restored: None,
            restore_seq: 0,
            column_drag: None,
            column_lifted: None,
            column_flip: crate::ui::flip::Flips::default(),
            drag_probed: false,
            tip_probed: false,
            header_bounds: Rc::new(std::cell::RefCell::new(HashMap::new())),
            table_bounds: Rc::new(std::cell::Cell::new(None)),
            edge: None,
            edge_seq: 0,
            edge_tooltip: None,
            select_probed: false,
        }
    }

    /// 宿主启动时下发列布局（宽度/顺序/隐藏）；非法值按默认回落。
    pub fn set_layout(
        &mut self,
        widths: Option<&[f32]>,
        order: Option<&[String]>,
        hidden: Option<&[String]>,
        cx: &mut Context<Self>,
    ) {
        if let Some(widths) = widths {
            for column in Column::ALL {
                if let Some(width) = widths.get(column.index()).copied()
                    && width.is_finite()
                {
                    self.widths[column.index()] =
                        width.clamp(column.min_width(), column.max_width());
                }
            }
        }
        if let Some(order) = order {
            let mut parsed: Vec<Column> = Vec::with_capacity(Column::ALL.len());
            for key in order {
                if let Some(column) = Column::from_key(key)
                    && !parsed.contains(&column)
                {
                    parsed.push(column);
                }
            }
            for column in Column::ALL {
                if !parsed.contains(&column) {
                    parsed.push(column);
                }
            }
            self.order = parsed;
        }
        if let Some(hidden) = hidden {
            self.hidden = hidden
                .iter()
                .filter_map(|key| Column::from_key(key))
                .collect();
        }
        cx.notify();
    }

    /// 宿主同步多选态与光标（表格行高亮；批量条动作集在宿主侧）。
    pub fn set_selection(
        &mut self,
        selected: &HashSet<i64>,
        cursor: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if self.selected != *selected || self.cursor != cursor {
            // P19：每帧同步时不再无条件克隆整个选中集合，只在实际变化时复制。
            self.selected = selected.clone();
            self.cursor = cursor;
            cx.notify();
        }
    }

    /// 键盘光标滚进视野：表格虚拟列表按行索引（宿主 move_cursor 后调用）。
    /// 表格不接管键事件——宿主根键路由统一处理 ↑↓/Home/End，这里只做滚动定位。
    pub fn scroll_to_task(&self, id: i64) {
        if let Some(index) = self.row_index.get(&id) {
            self.scroll.scroll_to_item(*index, ScrollStrategy::Nearest);
        }
    }

    /// 查询条件变化时复位表格纵/横向滚动（宿主 `reset_list_scroll_on_query_change` 调用）。
    pub fn reset_scroll(&mut self, cx: &mut Context<Self>) {
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.h_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// 宿主同步排序档（表头点击后由宿主回推，保证箭头与列表一致）。
    pub fn set_sort(&mut self, key: SortKey, dir: SortDir, cx: &mut Context<Self>) {
        if self.sort_key != key || self.sort_dir != dir {
            self.sort_key = key;
            self.sort_dir = dir;
            cx.notify();
        }
    }

    /// 按快照任务下标构建表格行模型（不 clone 整表任务，直接借快照切片）。
    #[allow(clippy::too_many_arguments)]
    pub fn set_data_from_indices(
        &mut self,
        tasks: &[TodoTaskListItem],
        indices: &[usize],
        projects: Vec<TodoProject>,
        labels: &[TodoLabel],
        task_label_index: &HashMap<i64, Vec<i64>>,
        task_reminders: &ReminderMap,
        cx: &mut Context<Self>,
    ) {
        let today_zero = crate::logic::today_zero();
        self.rows = Rc::new(build_rows(
            tasks,
            indices,
            &projects,
            labels,
            task_label_index,
            task_reminders,
            today_zero,
        ));
        self.sizes = Rc::new(
            (0..self.rows.len())
                .map(|_| size(px(1280.), px(theme::row_height())))
                .collect(),
        );
        self.content_height = self.rows.len() as f32 * theme::row_height();
        self.row_index = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| (row.id, index))
            .collect();
        cx.notify();
    }

    /// 乐观字段写的行级 patch（N2）：只重算命中的 id，行顺序/尺寸/索引不变。
    ///
    /// 调用方保证本次写不触及排序键与筛选维度（见
    /// `logic::optimistic_patch_touches_order`）；新增/删除/重排行仍走 [`Self::set_data`]。
    pub fn patch_rows(
        &mut self,
        tasks: &[TodoTaskListItem],
        projects: &[TodoProject],
        labels: &[TodoLabel],
        task_label_index: &HashMap<i64, Vec<i64>>,
        task_reminders: &ReminderMap,
        cx: &mut Context<Self>,
    ) {
        if tasks.is_empty() {
            return;
        }
        let projects = project_map(projects);
        let labels = label_map(labels);
        let today_zero = crate::logic::today_zero();
        let now = chrono::Local::now().timestamp_millis();
        let rows = Rc::make_mut(&mut self.rows);
        let mut changed = false;
        for task in tasks {
            let Some(&index) = self.row_index.get(&task.id) else {
                continue;
            };
            if let Some(row) = rows.get_mut(index) {
                *row = build_row(
                    task,
                    &projects,
                    &labels,
                    task_label_index,
                    task_reminders,
                    today_zero,
                    now,
                );
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn width(&self, column: Column) -> f32 {
        self.widths[column.index()]
    }

    /// 双击表头边缘的「自动调整」宽度：按内容测量并夹到列宽上下限。
    ///
    /// 与 Argus `tables/header.rs` 双击恢复自动宽同语义（提示文案承诺的就是
    /// 按内容 fit，不是重置默认值）。只测量前 200 行：100k 数据集下全量测量
    /// 会让一次双击卡住主线程，前 200 行已覆盖典型内容分布。
    fn fit_width(&self, column: Column, window: &Window, cx: &App) -> f32 {
        let measure =
            |text: &str, size: f32| f32::from(crate::theme::text_width(text, px(size), window, cx));
        let now = chrono::Local::now().timestamp_millis();
        let mut width = column.min_width();
        for row in self.rows.iter().take(200) {
            let content = match column {
                Column::Project => {
                    let name = row
                        .project
                        .as_ref()
                        .map(|(name, _)| name.as_ref())
                        .unwrap_or("未分组");
                    measure(name, 13.) + 20.
                }
                Column::Labels => {
                    if row.labels.is_empty() {
                        measure("—", 12.) + 20.
                    } else {
                        let mut labels = 0.;
                        for (index, (name, _)) in row.labels.iter().take(2).enumerate() {
                            if index > 0 {
                                labels += 4.; // 标签块间距
                            }
                            labels += 6. + 3. + measure(name, 12.); // 色点 + 点与名间距
                        }
                        if row.labels.len() > 2 {
                            labels += 4. + measure(&format!("+{}", row.labels.len() - 2), 12.);
                        }
                        labels + 20.
                    }
                }
                Column::Start => {
                    let text = row
                        .start_ms
                        .map(|ms| crate::date_utils::format_due_label(ms, now));
                    let text = text.as_deref().unwrap_or("—");
                    if row.start_ms.is_some() {
                        measure(text, 12.) + 20. + 11. + 4.
                    } else {
                        measure(text, 12.) + 20.
                    }
                }
                Column::Due => {
                    let text = row
                        .due_ms
                        .map(|ms| crate::date_utils::format_due_label(ms, now));
                    let text = text.as_deref().unwrap_or("—");
                    let mut due = if row.due_ms.is_some() {
                        measure(text, 12.) + 20. + 11. + 4.
                    } else {
                        measure(text, 12.) + 20.
                    };
                    if row.reminder.is_some() {
                        due += 11. + 4. + measure("00:00", 12.) + 4.;
                    }
                    due
                }
                Column::Duration => {
                    let text = row.duration_text.as_deref().unwrap_or("—");
                    measure(text, 12.) + 20.
                }
            };
            width = width.max(content + 1.);
        }
        width.clamp(column.min_width(), column.max_width())
    }

    /// 当前可见的可选列（隐藏列不参与拖拽排序与列位置计算）。
    fn visible_columns(&self) -> Vec<Column> {
        self.order
            .iter()
            .copied()
            .filter(|column| !self.hidden.contains(column))
            .collect()
    }

    /// 从 `origin`（第一个可见可选列的窗口 x）起按列宽 + 表头 gap 重算各列位置。
    fn column_places_from(&self, origin: f32) -> HashMap<Column, f32> {
        let mut places = HashMap::new();
        let mut x = origin;
        for column in self.visible_columns() {
            places.insert(column, x);
            x += self.width(column);
        }
        places
    }

    /// 列在绘制上相对当前布局的 x 偏移：被拖列跟随指针，其余列按 FLIP 滑行。
    fn column_shift(&self, column: Column, now: std::time::Instant) -> f32 {
        if let Some(drag) = &self.column_drag
            && drag.column == column
        {
            let place = drag.places.get(&column).copied().unwrap_or(drag.start_x);
            return drag.start_x + drag.pointer_x - drag.grab_x - place;
        }
        self.column_flip.offset(column.key(), now)
    }

    /// 该列正被拖动或仍在 220ms 归位（绘制提升到最上层）。
    ///
    /// Argus 用 priority 3；本仓虚拟列表行在重放层之后绘制，实测 20 才稳定压住邻居。
    fn column_is_lifted(&self, column: Column) -> bool {
        self.column_drag
            .as_ref()
            .is_some_and(|drag| drag.column == column)
            || self.column_lifted == Some(column)
    }

    /// 拖动列抬起的矩形是否压到该列（拖动期把被压住的邻居内容留空，避免叠字）。
    fn column_overlapped_by_drag(&self, column: Column) -> bool {
        let Some(drag) = &self.column_drag else {
            return false;
        };
        if drag.column == column {
            return false;
        }
        let shift = self.column_shift(drag.column, std::time::Instant::now());
        let mut x = 0.;
        let mut dragged = (0., 0.);
        let mut target = (0., 0.);
        for item in self.visible_columns() {
            let width = self.width(item);
            let span = (x, x + width);
            if item == drag.column {
                dragged = span;
            }
            if item == column {
                target = span;
            }
            x += width;
        }
        let lifted = (dragged.0 + shift, dragged.1 + shift);
        target.0 < lifted.1 && target.1 > lifted.0
    }

    /// 表体单元格的列偏移（与表头同 delta，布局/命中测试不动）。
    fn shifted_cell(&self, column: Column, cell: Div) -> AnyElement {
        let offset = self.column_shift(column, std::time::Instant::now());
        let element = if offset.abs() <= 0.01 {
            cell.into_any_element()
        } else {
            // 直接按当前偏移绘制：拖动期是实时的，释放后由 Flips 按时间衰减。
            // 官方 GPUI 无绘制期变换：相对定位的 left 偏移不参与布局。
            cell.left(px(offset)).into_any_element()
        };
        if self.column_is_lifted(column) {
            deferred(element).with_priority(20).into_any_element()
        } else {
            element
        }
    }

    /// 开始拖拽一列：记录抓取点、起点与当前可见列布局。
    fn begin_column_drag(&mut self, column: Column, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = self.header_bounds.borrow().get(&column).copied();
        let Some(bounds) = bounds else {
            return;
        };
        let visible = self.visible_columns();
        let Some(first) = visible.first().copied() else {
            return;
        };
        let origin_x = self
            .header_bounds
            .borrow()
            .get(&first)
            .map(|bounds| f32::from(bounds.left()))
            .unwrap_or(0.);
        let places = visible
            .iter()
            .filter_map(|column| {
                self.header_bounds
                    .borrow()
                    .get(column)
                    .map(|bounds| (*column, f32::from(bounds.left())))
            })
            .collect();
        let pointer = f32::from(window.mouse_position().x);
        self.column_drag = Some(HeaderDrag {
            column,
            grab_x: pointer,
            pointer_x: pointer,
            start_x: f32::from(bounds.left()),
            origin_x,
            places,
        });
        self.column_lifted = Some(column);
        cx.notify();
    }

    /// 跟随指针：被拖列中心越过邻列中心即交换，其余列记 220ms FLIP。
    // `while let` 会把不可变借用拖到 order 交换处，无法编译；loop + 显式 break 是刻意写法。
    #[allow(clippy::while_let_loop)]
    fn move_column_drag(&mut self, pointer_x: f32, cx: &mut Context<Self>) {
        let Some(drag) = self.column_drag.as_ref() else {
            return;
        };
        if (drag.pointer_x - pointer_x).abs() < 0.01 {
            return;
        }
        let now = std::time::Instant::now();
        loop {
            let Some(drag) = self.column_drag.as_ref() else {
                break;
            };
            let column = drag.column;
            let visible = self.visible_columns();
            let Some(index) = visible.iter().position(|item| *item == column) else {
                break;
            };
            let width = self.width(column);
            let reach = drag.start_x + pointer_x - drag.grab_x;
            let middle = reach + width / 2.;
            let next = visible.get(index + 1).copied();
            let previous = index.checked_sub(1).and_then(|at| visible.get(at).copied());
            let passed_next = next.is_some_and(|neighbor| {
                let middle_next =
                    drag.places.get(&neighbor).copied().unwrap_or(0.) + self.width(neighbor) / 2.;
                middle > middle_next
            });
            let passed_previous = previous.is_some_and(|neighbor| {
                let middle_prev =
                    drag.places.get(&neighbor).copied().unwrap_or(0.) + self.width(neighbor) / 2.;
                middle < middle_prev
            });
            let direction = if passed_next {
                1
            } else if passed_previous {
                -1
            } else {
                break;
            };
            if crate::logic::swap_with_visible_neighbor(
                &mut self.order,
                &column,
                &self.hidden,
                direction,
            )
            .is_none()
            {
                break;
            }

            let old_places = drag.places.clone();
            let new_places = self.column_places_from(drag.origin_x);
            for item in self.visible_columns() {
                if item == column {
                    continue;
                }
                let old = old_places.get(&item).copied().unwrap_or(0.);
                let new = new_places.get(&item).copied().unwrap_or(0.);
                if (new - old).abs() > 0.01 {
                    self.column_flip.moved(item.key(), new - old, now);
                }
            }
            if let Some(drag) = self.column_drag.as_mut() {
                drag.pointer_x = pointer_x;
                drag.places = new_places;
            }
            cx.notify();
        }
        // 指针移动但未发生交换时也要更新被拖列位置。
        if let Some(drag) = self.column_drag.as_mut()
            && (drag.pointer_x - pointer_x).abs() >= 0.01
        {
            drag.pointer_x = pointer_x;
            cx.notify();
        }
    }

    /// 列宽拖拽在热区外松手时的统一收尾（根级 mouse_up 也会调用）。
    pub(crate) fn end_column_resize(&mut self, cx: &mut Context<Self>) {
        if self.resize.take().is_some() {
            self.persist_layout(cx);
            cx.notify();
        }
    }

    /// 释放：被拖列从当前视觉位置滑入新列位，顺序落盘。
    fn end_column_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.column_drag.take() else {
            return;
        };
        let now = std::time::Instant::now();
        let place = drag
            .places
            .get(&drag.column)
            .copied()
            .unwrap_or(drag.start_x);
        let reach = drag.start_x + drag.pointer_x - drag.grab_x;
        let delta = place - reach;
        if delta.abs() > 0.01 && !crate::theme::reduced_motion() {
            self.column_flip.moved(drag.column.key(), delta, now);
            self.column_lifted = Some(drag.column);
        } else {
            self.column_lifted = None;
        }
        self.persist_layout(cx);
        cx.notify();
    }

    fn persist_layout(&self, cx: &mut Context<Self>) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let widths = self.widths.to_vec();
        let order = self
            .order
            .iter()
            .map(|column| column.key().to_string())
            .collect();
        let hidden = self
            .hidden
            .iter()
            .map(|column| column.key().to_string())
            .collect();
        app.update(cx, |app, cx| {
            app.set_table_layout(widths, order, hidden, cx)
        });
    }

    fn toggle_column(&mut self, column: Column, cx: &mut Context<Self>) {
        if !self.hidden.remove(&column) {
            self.hidden.insert(column);
        }
        self.persist_layout(cx);
        cx.notify();
    }

    fn move_column(&mut self, column: Column, delta: isize, cx: &mut Context<Self>) {
        let Some(position) = self.order.iter().position(|item| *item == column) else {
            return;
        };
        let target = (position as isize + delta).clamp(0, self.order.len() as isize - 1) as usize;
        if target != position {
            self.order.swap(position, target);
            self.persist_layout(cx);
            cx.notify();
        }
    }

    /// 列选择器：勾选可见列 + 「调整顺序」子菜单（左移/右移）。
    fn open_column_menu(
        &mut self,
        anchor: MenuAnchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity().downgrade();
        let hidden = self.hidden.clone();
        let order = self.order.clone();
        let mut items = Vec::new();
        for column in Column::ALL {
            let view = view.clone();
            let visible = !hidden.contains(&column);
            items.push(
                OrbitMenuItem::new(column.label())
                    .checked(visible)
                    .on_click(move |_window, cx| {
                        let _ = view.update(cx, |table, cx| table.toggle_column(column, cx));
                    }),
            );
        }
        items.push(OrbitMenuItem::separator());
        let mut adjust = Vec::new();
        for column in order {
            let left = view.clone();
            let left_disabled = self.order.first() == Some(&column);
            adjust.push(
                OrbitMenuItem::new(format!("{} 左移", column.label()))
                    .disabled(left_disabled)
                    .on_click(move |_window, cx| {
                        let _ = left.update(cx, |table, cx| table.move_column(column, -1, cx));
                    }),
            );
            let right = view.clone();
            let right_disabled = self.order.last() == Some(&column);
            adjust.push(
                OrbitMenuItem::new(format!("{} 右移", column.label()))
                    .disabled(right_disabled)
                    .on_click(move |_window, cx| {
                        let _ = right.update(cx, |table, cx| table.move_column(column, 1, cx));
                    }),
            );
        }
        items.push(OrbitMenuItem::new("调整顺序").children(adjust));
        orbit_menu::open_global(anchor, items, window, cx);
    }

    /// 单行：完成/多选勾选框 + 标题（弹性列） + 可选列（宿主顺序） + 星标。
    /// 勾选框/星标会 `stop_propagation`，点它们不会触发打开详情。
    fn render_row(
        &self,
        index: usize,
        now: i64,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let labels = row.labels.clone();
        let percent = row.percent;
        let due_text = row
            .due_ms
            .map(|ms| SharedString::from(crate::date_utils::format_due_label(ms, now)));
        let start_text = row
            .start_ms
            .map(|ms| SharedString::from(crate::date_utils::format_due_label(ms, now)));
        let duration_text = row.duration_text.clone();
        let overdue = row.overdue;
        let reminder = row.reminder.clone();
        let my_day_today = row.my_day_today;
        let selected = self.selected.contains(&task_id) || self.cursor == Some(task_id);
        // 多选态：完成钮就地变多选框（Tauri `task-table-view.tsx` 2026-10-29 口径）。
        let multi = !self.selected.is_empty();
        let checked = self.selected.contains(&task_id);
        let check_state = if multi { checked } else { done };
        let check_label = title.clone();
        // C6：右键菜单打开期间该行画 1px `selection` 描边（菜单关闭由宿主清除）。
        let context = self
            .app
            .upgrade()
            .is_some_and(|app| app.read(cx).context_row == Some(task_id));

        let app_toggle = self.app.clone();
        let app_toggle_key = self.app.clone();
        let app_toggle_a11y = self.app.clone();
        let app_toggle_range = self.app.clone();
        let app_my_day = self.app.clone();
        let app_select = self.app.clone();
        let app_select_key = self.app.clone();
        let app_select_a11y = self.app.clone();
        let app_star = self.app.clone();
        let app_click = self.app.clone();
        let app_key = self.app.clone();
        let app_menu = self.app.clone();

        let checkbox_border = if done {
            p.accent
        } else {
            theme::priority_color(priority as i32)
        };
        let title_color = if done { p.muted } else { p.ink };

        let check_cell = if multi {
            div()
                .id(("table-checkbox", task_id as usize))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(CHECKBOX_SIZE))
                .rounded(px(crate::theme::radius_checkbox()))
                .border_1()
                .border_color(if checked {
                    p.accent
                } else {
                    p.muted.opacity(0.35)
                })
                .cursor_pointer()
                .hover(move |style| style.border_color(p.accent))
                .role(Role::CheckBox)
                .accessibility_id(SharedString::from(format!("task-checkbox-{task_id}")))
                .aria_toggled(check_state.into())
                .aria_label(check_label.clone())
                .focus_visible(move |style| style.bg(p.accent_soft()))
                .on_a11y_action(AccessibleAction::Click, move |_, _window, cx| {
                    let _ = app_select_a11y
                        .update(cx, |app, cx| app.toggle_selected_public(task_id, cx));
                })
                .on_key_down(
                    move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                            cx.stop_propagation();
                            let _ = app_select_key
                                .update(cx, |app, cx| app.toggle_selected_public(task_id, cx));
                        }
                    },
                )
                .when(checked, |style| {
                    style
                        .bg(p.accent)
                        .child(widgets::glyph("icons/check.svg", 13.).text_color(p.on_accent))
                })
                .on_click(
                    move |event: &ClickEvent, _window: &mut Window, cx: &mut App| {
                        cx.stop_propagation();
                        let shift = match event {
                            ClickEvent::Mouse(click) => click.down.modifiers.shift,
                            _ => false,
                        };
                        let _ = app_select.update(cx, |app, cx| {
                            if shift {
                                app.select_range_public(task_id, cx);
                            } else {
                                app.toggle_selected_public(task_id, cx);
                            }
                        });
                    },
                )
        } else {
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
                .hover(move |style| style.border_color(p.accent))
                .role(Role::CheckBox)
                .accessibility_id(SharedString::from(format!("task-checkbox-{task_id}")))
                .aria_toggled(check_state.into())
                .aria_label(check_label)
                .focus_visible(move |style| style.bg(p.accent_soft()))
                .on_a11y_action(AccessibleAction::Click, move |_, _window, cx| {
                    let _ = app_toggle_a11y
                        .update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                })
                .on_key_down(
                    move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                            cx.stop_propagation();
                            let _ = app_toggle_key
                                .update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                        }
                    },
                )
                .when(done, |style| {
                    style
                        .bg(p.accent)
                        .child(widgets::glyph("icons/check.svg", 12.).text_color(p.on_accent))
                })
                .on_click(
                    move |event: &ClickEvent, _window: &mut Window, cx: &mut App| {
                        cx.stop_propagation();
                        let shift = match event {
                            ClickEvent::Mouse(click) => click.down.modifiers.shift,
                            _ => false,
                        };
                        if shift {
                            let _ = app_toggle_range
                                .update(cx, |app, cx| app.select_range_public(task_id, cx));
                        } else {
                            let _ = app_toggle
                                .update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                        }
                    },
                )
        };

        let title_cell = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(SPACE_MD))
            .child(check_cell)
            .child(crate::ui::tooltip::trigger_styled(
                ("table-tip-title", task_id as usize),
                title.clone(),
                Some(420.),
                |inner| inner.flex_1().min_w_0(),
                div()
                    .w_full()
                    .truncate()
                    .text_size(crate::theme::font(FONT_SM))
                    .line_height(crate::theme::font(18.))
                    .text_color(title_color)
                    .when(done, |style| style.line_through())
                    .child(title.clone()),
                cx,
            ))
            .when(percent > 0. && percent < 100., |cell| {
                cell.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(widgets::glyph("icons/list-checks.svg", 11.))
                        .child(format!("{:.0}%", percent)),
                )
            })
            .into_any_element();

        let mut cells: Vec<AnyElement> = Vec::new();
        cells.push(title_cell);
        for column in self.order.clone() {
            if self.hidden.contains(&column) {
                continue;
            }
            let width = self.width(column);
            if self.column_overlapped_by_drag(column) {
                cells.push(div().w(px(width)).flex_shrink_0().into_any_element());
                continue;
            }
            let cell = match column {
                Column::Project => match project.clone() {
                    Some((name, color)) => {
                        let content = div()
                            .w_full()
                            .truncate()
                            .text_size(crate::theme::font(13.))
                            .text_color(color)
                            .child(name.clone());
                        let cell = div().w(px(width)).flex_shrink_0().px(px(10.));
                        if crate::logic::text_likely_truncated(&name, width - 20., 13.) {
                            cell.child(crate::ui::tooltip::trigger_styled(
                                ("table-tip-project", task_id as usize),
                                name,
                                Some(420.),
                                |inner| inner.w_full(),
                                content,
                                cx,
                            ))
                        } else {
                            cell.child(content)
                        }
                    }
                    None => div()
                        .w(px(width))
                        .flex_shrink_0()
                        .px(px(10.))
                        .truncate()
                        .text_size(crate::theme::font(13.))
                        .text_color(p.muted)
                        .child("未分组"),
                },
                Column::Labels => {
                    let mut content = div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .overflow_hidden()
                        .text_size(crate::theme::font(FONT_XS));
                    if labels.is_empty() {
                        content = content.text_color(p.faint).child("—");
                    } else {
                        for (name, color) in labels.iter().take(2) {
                            content = content.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .size(px(6.))
                                            .rounded_full()
                                            .bg(*color),
                                    )
                                    .child(
                                        div().truncate().text_color(p.muted).child(name.clone()),
                                    ),
                            );
                        }
                        if labels.len() > 2 {
                            content = content.child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(p.faint)
                                    .child(format!("+{}", labels.len() - 2)),
                            );
                        }
                    }
                    let cell = div().w(px(width)).flex_shrink_0().px(px(10.));
                    let truncated = labels.len() > 2
                        || labels.iter().any(|(name, _)| {
                            crate::logic::text_likely_truncated(name, (width - 20.) / 2., 12.)
                        });
                    if truncated {
                        let tip: SharedString = labels
                            .iter()
                            .map(|(name, _)| name.as_ref())
                            .collect::<Vec<_>>()
                            .join("、")
                            .into();
                        cell.child(crate::ui::tooltip::trigger_styled(
                            ("table-tip-labels", task_id as usize),
                            tip,
                            Some(420.),
                            |inner| inner.w_full(),
                            content,
                            cx,
                        ))
                    } else {
                        cell.child(content)
                    }
                }
                Column::Duration => div()
                    .w(px(width))
                    .flex_shrink_0()
                    .px(px(10.))
                    .truncate()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(if duration_text.is_some() {
                        p.muted
                    } else {
                        p.faint
                    })
                    .child(
                        duration_text
                            .clone()
                            .unwrap_or_else(|| SharedString::from("—")),
                    ),
                Column::Due => {
                    let color = if overdue { p.danger } else { p.muted };
                    let tip = row.due_ms.map(|ms| {
                        SharedString::from(format!(
                            "截止 {}",
                            crate::date_utils::format_date_time(ms)
                        ))
                    });
                    date_cell(
                        "icons/clock.svg",
                        due_text.as_ref(),
                        width,
                        color,
                        reminder.as_ref(),
                        p.danger,
                        ("table-due-tip", task_id as usize),
                        tip,
                        cx,
                    )
                }
                Column::Start => {
                    let tip = row.start_ms.map(|ms| {
                        SharedString::from(format!("开始 {}", crate::date_utils::format_ymd(ms)))
                    });
                    date_cell(
                        "icons/calendar-days.svg",
                        start_text.as_ref(),
                        width,
                        p.muted,
                        None,
                        p.danger,
                        ("table-start-tip", task_id as usize),
                        tip,
                        cx,
                    )
                }
            };
            cells.push(self.shifted_cell(column, cell));
        }

        let (star_icon, star_color) = if favorite {
            (
                "icons/star-fill.svg",
                Hsla::from(rgb(crate::theme::favorite_hex())),
            )
        } else {
            ("icons/star.svg", p.muted.opacity(0.45))
        };
        let myday_tip = if my_day_today {
            "移出我的一天"
        } else {
            "加入我的一天"
        };
        let star_tip = if favorite { "取消收藏" } else { "收藏" };
        cells.push(
            div()
                .w(px(TRAILING_WIDTH))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_end()
                // A13：行尾「我的一天」+ 星标（Tauri 表格行尾双钮，同位同序）。
                .child(crate::ui::tooltip::trigger_styled(
                    ("table-myday-tip", task_id as usize),
                    myday_tip,
                    None,
                    |inner| inner.flex_shrink_0(),
                    div()
                        .id(("table-myday", task_id as usize))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(COL_ACTION))
                        .rounded(px(crate::theme::radius_control()))
                        .role(Role::Button)
                        .aria_label(myday_tip)
                        .cursor_pointer()
                        .text_color(if my_day_today {
                            Hsla::from(rgb(crate::theme::my_day_hex()))
                        } else {
                            p.muted.opacity(0.45)
                        })
                        .hover(move |style| style.bg(p.hover.opacity(0.6)))
                        .child(widgets::glyph(widgets::icons::SUNRISE, 16.))
                        .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                            cx.stop_propagation();
                            let _ = app_my_day.update(cx, |app, cx| {
                                app.toggle_my_day_public(task_id, my_day_today, cx)
                            });
                        }),
                    cx,
                ))
                .child(crate::ui::tooltip::trigger_styled(
                    ("table-star-tip", task_id as usize),
                    star_tip,
                    None,
                    |inner| inner.flex_shrink_0(),
                    div()
                        .id(("table-star", task_id as usize))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(COL_ACTION))
                        .rounded(px(crate::theme::radius_control()))
                        .role(Role::Button)
                        .aria_label(star_tip)
                        .cursor_pointer()
                        .text_color(star_color)
                        .hover(move |style| style.bg(p.hover.opacity(0.6)))
                        .child(widgets::glyph(star_icon, 16.))
                        .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                            cx.stop_propagation();
                            let _ = app_star.update(cx, |app, cx| {
                                app.set_favorite_public(task_id, !favorite, cx)
                            });
                        }),
                    cx,
                ))
                .into_any_element(),
        );

        div()
            .id(("table-row", task_id as usize))
            .relative()
            // Argus delegate.rs 786-790：行先 rounded(4) 再铺选中底，
            // 选中块四角为圆角（不是直角满宽）。
            .rounded(px(crate::theme::radius_control()))
            .flex()
            .items_center()
            .gap(px(0.))
            .h(px(theme::row_height()))
            .w_full()
            .px(px(4.))
            .cursor_pointer()
            // 表格行语义 + Tab 焦点：读屏可定位，Enter 打开、Space 切换完成。
            .role(Role::Row)
            .aria_label(SharedString::from(format!(
                "{}任务：{title}",
                if done { "已完成" } else { "未完成" }
            )))
            .aria_selected(selected)
            .focus_visible(move |style| style.bg(p.accent_soft()))
            .on_key_down(
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| match event
                    .keystroke
                    .key
                    .as_str()
                {
                    "enter" => {
                        let _ = app_key.update(cx, |app, cx| {
                            app.row_click(task_id, false, false, window, cx)
                        });
                        cx.stop_propagation();
                    }
                    "space" => {
                        let _ =
                            app_key.update(cx, |app, cx| app.toggle_task_public(task_id, done, cx));
                        cx.stop_propagation();
                    }
                    "x" => {
                        let _ =
                            app_key.update(cx, |app, cx| app.toggle_selected_public(task_id, cx));
                        cx.stop_propagation();
                    }
                    "escape" => {
                        let _ = app_key.update(cx, |app, cx| app.clear_selection_public(cx));
                        cx.stop_propagation();
                    }
                    _ => {}
                },
            )
            .when(selected, move |style| style.bg(p.accent_soft()))
            // Argus delegate.rs 812-822：选中行的左缘 3px 强调条（上下各让 8px）。
            .when(selected, move |row| {
                row.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(8.))
                        .bottom(px(8.))
                        .w(px(3.))
                        .rounded(px(2.))
                        .bg(p.accent),
                )
            })
            // Argus：选中行 hover 保持选中底（不叠中性 hover，否则选中态被盖掉）。
            .hover(move |style| if selected { style } else { style.bg(p.hover) })
            .children(cells)
            .when(context, move |row| {
                row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(crate::theme::radius_control()))
                        .border_1()
                        .border_color(p.selection),
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                    let _ = app_menu.update(cx, |app, cx| {
                        app.open_task_menu(task_id, MenuAnchor::Point(event.position), window, cx)
                    });
                    cx.stop_propagation();
                },
            )
            .on_click(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let (shift, control) = match event {
                        ClickEvent::Mouse(click) => {
                            (click.down.modifiers.shift, click.down.modifiers.control)
                        }
                        _ => (false, false),
                    };
                    let _ = app_click.update(cx, |app, cx| {
                        app.row_click(task_id, shift, control, window, cx)
                    });
                },
            )
            .into_any_element()
    }
}

impl Render for TableView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        // 拖动期与 220ms 归位期逐帧重绘（偏移由指针 / Flips 时间函数直接计算）。
        if self.column_drag.is_some() || self.column_flip.active(std::time::Instant::now()) {
            cx.notify();
        }
        // R1：拖拽在表外松手时不会派发 drop；活动拖拽消失后在本帧收尾（defer 避开渲染期改 App）。
        if self.column_drag.is_some() && !self.drag_probed && !cx.has_active_drag() {
            let view = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = view.update(cx, |this, cx| this.end_column_drag(cx));
            });
        }
        // 截图辅助：合成「表头拖动中」状态（无真实指针，只为 58 号证据图）。
        if !self.drag_probed && table_probe_env().drag {
            let bounds = self.header_bounds.borrow().clone();
            let visible = self.visible_columns();
            if bounds.is_empty() {
                // 首帧 prepaint 才写入 header_bounds；下一帧再合成拖动状态。
                let view = cx.entity().downgrade();
                cx.defer(move |cx| {
                    let _ = view.update(cx, |_this, cx| cx.notify());
                });
            } else if let Some(column) = visible.first().copied()
                && let Some(start) = bounds.get(&column)
            {
                let start_x = f32::from(start.left());
                let places = visible
                    .iter()
                    .filter_map(|column| {
                        bounds
                            .get(column)
                            .map(|bounds| (*column, f32::from(bounds.left())))
                    })
                    .collect();
                self.column_drag = Some(HeaderDrag {
                    column,
                    grab_x: start_x + 8.,
                    pointer_x: start_x + 78.,
                    start_x,
                    origin_x: start_x,
                    places,
                });
                self.column_lifted = Some(column);
                self.drag_probed = true;
                cx.notify();
            }
        }
        // 截图辅助：在首行标题附近展示一次 420px 换行档单元格提示（59 号证据图）。
        if !self.tip_probed
            && table_probe_env().tip
            && let Some(table) = self.table_bounds.get()
        {
            self.tip_probed = true;
            if let Some(handle) = cx.try_global::<crate::ui::tooltip::TooltipHostGlobal>() {
                let host = handle.0.clone();
                let anchor = Bounds {
                    origin: point(
                        table.left() + px(90.),
                        table.top() + px(HEADER_HEIGHT + 140.),
                    ),
                    size: size(px(120.), px(18.)),
                };
                let text: SharedString =
                    "这是一个很长的任务标题，用来验证表格截断单元格的悬停提示会按 420px 换行显示完整内容"
                        .into();
                host.update(cx, |host, cx| {
                    host.show_limited(text, anchor, Some(420.), cx);
                });
            }
        }
        // 截图辅助：启动后以合成锚点展开排序 listbox（C14 视觉证据）。
        if !self.select_probed && table_probe_env().select {
            self.select_probed = true;
            let options: Vec<SelectOption> = SortKey::ALL
                .iter()
                .map(|key| SelectOption::new(key.label(), *key == self.sort_key))
                .collect();
            let selected = options
                .iter()
                .position(|option| option.checked)
                .unwrap_or(0);
            let app = self.app.clone();
            let on_pick = move |index: usize, _window: &mut Window, cx: &mut App| {
                let key = SortKey::ALL[index].key();
                let _ = app.update(cx, |app, cx| app.set_sort_key_public(key, cx));
            };
            crate::ui::select::open_global(
                Bounds {
                    origin: point(px(1000.), px(112.)),
                    size: size(px(90.), px(24.)),
                },
                options,
                selected,
                std::rc::Rc::new(on_pick),
                window,
                cx,
            );
            cx.notify();
        }
        let body: AnyElement = if self.rows.is_empty() {
            empty_state(&p, self.app.clone())
        } else {
            let content_height = self.content_height;
            let frame_now = crate::date_utils::now_ms();
            let list = v_virtual_list(
                cx.entity(),
                "table-rows",
                self.sizes.clone(),
                move |this, range, window, cx| {
                    range
                        .map(|index| this.render_row(index, frame_now, window, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .w_full();
            // C16：Argus 自绘滚动条 + 滚轮 glide（虚拟列表本身不画条）。
            div()
                .flex_1()
                .min_h_0()
                .child(crate::ui::scrollbar::wheel_glide(
                    &self.scroll,
                    &self.scroll,
                    cx.entity().entity_id(),
                    crate::ui::smooth_scroll::glide_key("table"),
                ))
                .child(list)
                .child(
                    crate::ui::scrollbar::scrollbar("table-scrollbar", &self.scroll, p.dark)
                        .content(px(content_height))
                        .glide_key(crate::ui::smooth_scroll::glide_key("table")),
                )
                .into_any_element()
        };

        let wash = self.column_wash(&p);
        let strip = self.lifted_strip(&p);
        let resize_line = self.resize_line(&p);
        let table_bounds = self.table_bounds.clone();
        let drag_view = cx.entity().downgrade();
        let drop_view = drag_view.clone();
        let root_focus = self.focus.clone();
        let header = self.table_header(&p, cx);
        // 横向滚动（对齐 Tauri `min-w-[860px] + overflow-x-auto`）：窄内容区或打开
        // 详情栏时列宽总和不再挤压标题列，改为整表横向滚动，避免列间叠字。
        let h_glide = crate::ui::smooth_scroll::glide_key("table-h");
        let scroller = crate::ui::scrollbar::scrolled_horizontal(
            &self.h_scroll,
            h_glide,
            p.dark,
            cx.entity().entity_id(),
            "table-scrollbar-h",
            div()
                .id("table-h-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(TABLE_MIN_WIDTH))
                .h_full()
                .track_scroll(&self.h_scroll)
                .overflow_x_scroll()
                // 普通纵向滚轮只滚行列表；Shift+滚轮/触控板横向才滚表格。
                .restrict_scroll_to_axis()
                .child(header)
                .child(body),
        )
        .flex()
        .flex_1()
        .min_h_0()
        .min_w_0();
        div()
            .id("table-root")
            .relative()
            .flex()
            .flex_col()
            // 作为 `.cached(...)` 子视图根：填满调用方给的外框（不再用 flex_1，
            // 根节点不参与外层 flex 分配）。
            .size_full()
            .role(Role::Table)
            .aria_label("任务表格")
            // 表级唯一 Tab 停靠点：行不再逐行进入 Tab 序列，方向键由宿主根路由
            // 移动光标；聚焦时画 1px 内描边（Argus 表格焦点不外扩）。
            .track_focus(&self.focus)
            .tab_index(0)
            .focus_visible(move |style| {
                style.shadow(vec![BoxShadow {
                    color: p.accent,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: true,
                }])
            })
            .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                root_focus.focus(window, cx);
            })
            .on_prepaint(move |bounds, _window, _cx| table_bounds.set(Some(bounds)))
            .on_drag_move::<ColumnDrag>(move |event: &DragMoveEvent<ColumnDrag>, _window, cx| {
                let x = f32::from(event.event.position.x);
                let _ = drag_view.update(cx, |this, cx| this.move_column_drag(x, cx));
            })
            .on_drop(move |_drag: &ColumnDrag, _window, cx| {
                let _ = drop_view.update(cx, |this, cx| this.end_column_drag(cx));
            })
            .child(scroller)
            .when_some(wash, |table, wash| table.child(wash))
            .when_some(strip, |table, strip| table.child(strip))
            .when_some(resize_line, |table, line| table.child(line))
    }
}

impl TableView {
    /// R1：被拖列抬起的贯通条（表头到行底；Argus `header.rs::lifted_strip`）。
    ///
    /// 不透明卡面 + 强调色叠加，先于被拖列的内容（priority 20）绘制：
    /// 盖住邻居内容，但本列表头/单元格仍显示在最上层。
    fn lifted_strip(&mut self, p: &Palette) -> Option<AnyElement> {
        let now = std::time::Instant::now();
        let column = self.column_lifted?;
        if self.column_drag.is_none() && self.column_flip.offset(column.key(), now).abs() <= 0.01 {
            self.column_lifted = None;
            return None;
        }
        let bounds = self.header_bounds.borrow().get(&column).copied()?;
        let table = self.table_bounds.get()?;
        let shift = self.column_shift(column, now);
        let left = f32::from(bounds.left()) - f32::from(table.left()) + shift;
        let top = f32::from(bounds.top()) - f32::from(table.top());
        let width = f32::from(bounds.size.width);
        let height = f32::from(table.bottom()) - f32::from(bounds.top());
        Some(
            deferred(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(crate::theme::radius_menu()))
                    .bg(p.background)
                    .border_1()
                    .border_color(p.accent.opacity(0.45))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(px(crate::theme::radius_menu()))
                            .bg(p.accent.opacity(0.07)),
                    ),
            )
            .with_priority(10)
            .into_any_element(),
        )
    }

    /// C7：列宽双击复位后的 700ms 强调 wash（Argus `tables/header.rs:291-336`）。
    fn column_wash(&self, p: &Palette) -> Option<AnyElement> {
        // Argus `header.rs:320-326`：减少动效时 wash 直接不画（不是播 0ms）。
        if crate::theme::reduced_motion() {
            return None;
        }
        let p = *p;
        let (column, _, seq) = self.restored?;
        let bounds = self.header_bounds.borrow().get(&column).copied()?;
        let table = self.table_bounds.get()?;
        let left = f32::from(bounds.left()) - f32::from(table.left());
        let width = f32::from(bounds.size.width);
        let height = f32::from(table.size.height);
        let ease_out = crate::ui::motion::ease_out();
        let ease_in = crate::ui::motion::ease_in();
        Some(
            div()
                .absolute()
                .top(px(0.))
                .left(px(left))
                .w(px(width))
                .h(px(height))
                .rounded(px(6.))
                .with_animation(
                    ("column-restore-wash", seq),
                    Animation::new(std::time::Duration::from_millis(700)),
                    move |wash, t| {
                        // 前 15% 快速点亮、后 85% 慢速淡出（Argus 同曲线）。
                        let level = if t < 0.15 {
                            ease_out(t / 0.15)
                        } else {
                            1. - ease_in((t - 0.15) / 0.85)
                        };
                        wash.border_1()
                            .border_color(p.accent.opacity(0.5 * level))
                            .bg(p.accent.opacity(0.12 * level))
                    },
                )
                .into_any_element(),
        )
    }

    /// B-P2-23：拖宽列时 2px 强调线从表头贯穿到表体底部（Argus `header.rs:210`：
    /// `list.bottom() - band.top() - 8`）。
    fn resize_line(&self, p: &Palette) -> Option<AnyElement> {
        let (column, _, _) = self.resize?;
        let bounds = self.header_bounds.borrow().get(&column).copied()?;
        let table = self.table_bounds.get()?;
        let left = f32::from(bounds.right()) - f32::from(table.left()) - 1.;
        let top = f32::from(bounds.top()) - f32::from(table.top());
        let height = f32::from(table.bottom()) - f32::from(bounds.top()) - 8.;
        Some(
            deferred(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(2.))
                    .h(px(height.max(2.)))
                    .rounded(px(1.))
                    .bg(p.accent),
            )
            .with_priority(10)
            .into_any_element(),
        )
    }

    /// 表头：可选列按宿主顺序渲染；开始/截止可点击排序；每列右缘 5px 可拖宽。
    fn table_header(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let sort_app = self.app.clone();
        let table_entity = cx.entity().downgrade();
        let sort_options: Vec<SelectOption> = SortKey::ALL
            .iter()
            .map(|key| SelectOption::new(key.label(), *key == self.sort_key))
            .collect();
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(0.))
            // 表头高随字体档位增长（Argus `text_growth`）；默认档为 34。
            .h(px(
                HEADER_HEIGHT + f32::from(theme::text_growth(FONT_XS, 1.4))
            ))
            .w_full()
            .px(px(4.))
            // Argus：表头底与行分隔线都取透明 token（table_head/table_row_border
            // = layer/stroke opacity 0），不另铺亮带与 1px 线。
            .text_size(crate::theme::font(FONT_XS))
            .font_weight(crate::theme::body_weight())
            .text_color(p.muted)
            .child(self.sort_cell(p, "标题", None, SortKey::Title, TITLE_INDENT));
        for column in &self.order {
            if self.hidden.contains(column) {
                continue;
            }
            if self.column_overlapped_by_drag(*column) {
                // 拖动列盖住邻居：留出同宽空位，避免两列文字叠在一起。
                header = header.child(div().w(px(self.width(*column))).flex_shrink_0());
                continue;
            }
            header = header.child(self.column_header_cell(p, *column, cx));
        }
        header
            .child(
                div()
                    .w(px(TRAILING_WIDTH))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(
                        select_button(
                            p,
                            cx,
                            "table-sort-select",
                            self.sort_key.label(),
                            sort_options,
                            move |index, _window, cx| {
                                let key = SortKey::ALL[index].key();
                                let _ =
                                    sort_app.update(cx, |app, cx| app.set_sort_key_public(key, cx));
                            },
                        )
                        .flex_shrink_0(),
                    )
                    .child({
                        let trigger_bounds = orbit_menu::trigger_bounds();
                        let slot = trigger_bounds.clone();
                        widgets::icon_button(p, "table-columns", "icons/columns-3.svg", 24., false)
                            .flex_shrink_0()
                            .on_prepaint(move |bounds, _window, _cx| slot.set(Some(bounds)))
                            .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                let anchor =
                                    orbit_menu::trigger_anchor_end(&trigger_bounds, window);
                                let _ = table_entity.update(cx, |this, cx| {
                                    this.open_column_menu(anchor, window, cx)
                                });
                            })
                    }),
            )
            .into_any_element()
    }

    /// 可排序/可调宽的单列表头。
    fn column_header_cell(
        &self,
        p: &Palette,
        column: Column,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = self.width(column);
        let sort = column.sort_key();
        let active = sort.is_some_and(|key| self.sort_key == key);
        let desc = self.sort_dir == SortDir::Desc;
        let palette = *p;
        let app = self.app.clone();
        let mut cell = div()
            .id(column.label())
            .relative()
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .w(px(width))
            .flex_shrink_0()
            .px(px(10.))
            .truncate();
        if let Some(key) = sort {
            cell = widgets::keyboard_focus(cell, palette.accent)
                .role(Role::Button)
                .aria_label(format!("按{}排序", column.label()))
                .cursor_pointer()
                .rounded(px(4.))
                // Argus 排序列：文字 ink + 500，hover 面色 / 按下 control 面色。
                .when(active, |style| {
                    style
                        .text_color(palette.ink)
                        .font_weight(FontWeight::MEDIUM)
                })
                .hover(move |style| style.bg(palette.hover))
                .active(move |style| style.bg(palette.press))
                .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                    let _ = app.update(cx, |app, cx| app.set_sort_public(key.key(), cx));
                })
                .child(column.label())
                .when(active, |cell| {
                    cell.child(widgets::glyph(
                        if desc {
                            widgets::icons::CHEVRON_DOWN
                        } else {
                            widgets::icons::CHEVRON_UP
                        },
                        12.,
                    ))
                });
        } else {
            cell = cell.child(column.label());
        }

        let width_start = width;
        // C7：记录表头单元格窗口位置（复位 wash 定位）。
        let header_bounds = self.header_bounds.clone();
        cell = cell.on_prepaint(move |bounds, _window, _cx| {
            header_bounds.borrow_mut().insert(column, bounds);
        });
        let handle_bounds = Rc::new(std::cell::Cell::new(None::<Bounds<Pixels>>));
        let prepaint_bounds = handle_bounds.clone();
        let resize_group: SharedString = format!("col-resize-{}", column.index()).into();
        let dragging = self.resize.is_some_and(|(col, _, _)| col == column);
        let resize_view = cx.entity().downgrade();
        cell = cell.child(
            div()
                .id(("table-col-resize", column.index()))
                .absolute()
                .right(px(-3.5))
                .top_0()
                .bottom_0()
                .w(px(7.))
                .cursor(CursorStyle::ResizeLeftRight)
                .group(resize_group.clone())
                .on_prepaint(move |bounds, _window, _cx| prepaint_bounds.set(Some(bounds)))
                // C7：边缘静止 700ms 出「拖动调整宽度，双击自动调整」提示（Argus 同款）。
                .on_hover({
                    let handle_bounds = handle_bounds.clone();
                    let edge_view = cx.entity().downgrade();
                    move |hovered: &bool, _window: &mut Window, cx: &mut App| {
                        let _ = edge_view.update(cx, |this, cx| {
                            if *hovered {
                                if this.edge.is_some_and(|(c, _)| c == column) {
                                    return;
                                }
                                this.edge = Some((column, std::time::Instant::now()));
                                this.edge_seq = this.edge_seq.wrapping_add(1);
                                let seq = this.edge_seq;
                                let entity = cx.entity().downgrade();
                                let handle_bounds = handle_bounds.clone();
                                cx.spawn(async move |_this, cx| {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(700))
                                        .await;
                                    let _ = entity.update(cx, |this, cx| {
                                        if this.edge_seq != seq
                                            || this.edge.is_none()
                                            || this.resize.is_some()
                                        {
                                            return;
                                        }
                                        let Some(bounds) = handle_bounds.get() else {
                                            return;
                                        };
                                        let Some(host) = cx
                                            .try_global::<crate::ui::tooltip::TooltipHostGlobal>()
                                        else {
                                            return;
                                        };
                                        let host = host.0.clone();
                                        let shown = host.update(cx, |host, cx| {
                                            host.show(
                                                "拖动调整宽度，双击自动调整".into(),
                                                bounds,
                                                cx,
                                            )
                                        });
                                        this.edge_tooltip = Some(shown);
                                    });
                                })
                                .detach();
                            } else if this.edge.is_some_and(|(c, _)| c == column) {
                                this.edge = None;
                                this.edge_seq = this.edge_seq.wrapping_add(1);
                                if let Some(shown) = this.edge_tooltip.take()
                                    && let Some(host) =
                                        cx.try_global::<crate::ui::tooltip::TooltipHostGlobal>()
                                {
                                    let host = host.0.clone();
                                    host.update(cx, |host, cx| host.hide_if(shown, cx));
                                }
                            }
                        });
                    }
                })
                // Argus tables/header.rs 236-266：hover 竖线高 = 表头高−12（22px），
                // 强调色 80%，拖动期间由表级贯通线接力。
                .child(
                    div()
                        .absolute()
                        .left(px(2.5))
                        .top(px(6.))
                        .bottom(px(6.))
                        .w(px(2.))
                        .rounded(px(1.))
                        .bg(palette.accent)
                        // 拖动期间由表级贯通线（`resize_line`）从表头画到表体，
                        // 本行内短线让位，避免表头段叠成双线。
                        .when(dragging, |line| line.opacity(0.))
                        .when(!dragging, |line| {
                            line.opacity(0.)
                                .group_hover(resize_group.clone(), |style| style.opacity(0.8))
                        }),
                )
                .on_mouse_down(MouseButton::Left, {
                    let resize_view = resize_view.clone();
                    move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                        let x = f32::from(event.position.x);
                        let _ = resize_view.update(cx, |this, cx| {
                            this.resize = Some((column, x, width_start));
                            cx.stop_propagation();
                        });
                    }
                })
                .on_mouse_move({
                    let resize_view = resize_view.clone();
                    move |event: &MouseMoveEvent, _window: &mut Window, cx: &mut App| {
                        let x = f32::from(event.position.x);
                        let _ = resize_view.update(cx, |this, cx| {
                            let Some((dragging, start_x, start_width)) = this.resize else {
                                return;
                            };
                            if dragging != column {
                                return;
                            }
                            let next = (start_width + x - start_x)
                                .clamp(column.min_width(), column.max_width());
                            if (next - this.widths[column.index()]).abs() > 0.5 {
                                this.widths[column.index()] = next;
                                cx.notify();
                            }
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, {
                    let resize_view = resize_view.clone();
                    move |_: &MouseUpEvent, _window: &mut Window, cx: &mut App| {
                        let _ = resize_view.update(cx, |this, cx| this.end_column_resize(cx));
                    }
                })
                .on_click({
                    let resize_view = resize_view.clone();
                    move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                        if event.click_count() == 2 {
                            // 提示文案承诺「自动调整」：按内容 fit，而不是重置默认值。
                            let _ = resize_view.update(cx, |this, cx| {
                                this.widths[column.index()] = this.fit_width(column, window, cx);
                                this.restore_seq = this.restore_seq.wrapping_add(1);
                                this.restored =
                                    Some((column, std::time::Instant::now(), this.restore_seq));
                                this.persist_layout(cx);
                                cx.notify();
                            });
                        }
                    }
                }),
        );

        // R1：整列可拖拽重排（标题/操作列固定；列宽热区在子节点上 stop_propagation）。
        let view = cx.entity().downgrade();
        cell = cell.on_drag(ColumnDrag { column }, move |drag, _, window, cx| {
            let column = drag.column;
            let _ = view.update(cx, |this, cx| this.begin_column_drag(column, window, cx));
            cx.new(|_| ColumnDragGhost)
        });

        let offset = self.column_shift(column, std::time::Instant::now());
        let element = if offset.abs() > 0.01 {
            // 官方 GPUI 无绘制期变换：相对定位的 left 偏移不参与布局。
            cell.left(px(offset)).into_any_element()
        } else {
            cell.into_any_element()
        };
        if self.column_is_lifted(column) {
            deferred(element).with_priority(20).into_any_element()
        } else {
            element
        }
    }

    fn sort_cell(
        &self,
        p: &Palette,
        label: &'static str,
        width: Option<f32>,
        key: SortKey,
        indent: f32,
    ) -> AnyElement {
        let palette = *p;
        let active = self.sort_key == key;
        let desc = self.sort_dir == SortDir::Desc;
        let app = self.app.clone();
        let cell = div()
            .id(label)
            .flex()
            .items_center()
            .gap(px(SPACE_XS))
            .px(px(10.))
            // 首列缩进只让位一次：行 px4 + 勾选框 20 + gap 8 = 表体标题左沿。
            .pl(px(indent))
            .cursor_pointer()
            .rounded(px(4.))
            .when(active, |style| {
                style
                    .text_color(palette.ink)
                    .font_weight(FontWeight::MEDIUM)
            })
            // Argus tables/delegate.rs 597-616：可排序列 hover/press 都有底面。
            .hover(move |style| style.text_color(palette.ink).bg(palette.hover))
            .active(move |style| style.bg(palette.press))
            .role(Role::Button)
            .aria_label(SharedString::from(label))
            .on_click(move |_: &ClickEvent, _window: &mut Window, cx: &mut App| {
                let key = key.key();
                let _ = app.update(cx, |app, cx| app.set_sort_public(key, cx));
            })
            .child(label)
            .when(active, |cell| {
                cell.child(widgets::glyph(
                    if desc {
                        widgets::icons::CHEVRON_DOWN
                    } else {
                        widgets::icons::CHEVRON_UP
                    },
                    12.,
                ))
            });
        let cell = widgets::keyboard_focus(cell, palette.accent);
        match width {
            Some(width) => cell.w(px(width)).flex_shrink_0(),
            // 标题列表头在最小内容宽下仍可截断，不向项目列叠字。
            None => cell.flex_1().min_w_0().truncate(),
        }
        .into_any_element()
    }
}

/// 日期列：小图标 + 相对/月日文案（±15 天内相对时间，否则 `MM-DD`，
/// docs/04 §3.2 `dateTextOf` 同口径）；无日期显示占位「—」保持列对齐。
/// `reminder = true` 时在日期前补铃铛（Tauri 截止列 ReminderChip 精简档）。
#[allow(clippy::too_many_arguments)]
fn date_cell(
    icon: &'static str,
    text: Option<&SharedString>,
    width: f32,
    color: Hsla,
    reminder: Option<&crate::logic::DisplayReminder>,
    fired_color: Hsla,
    tip_id: (&'static str, usize),
    tooltip: Option<SharedString>,
    cx: &mut Context<TableView>,
) -> Div {
    let mut cell = div()
        .w(px(width))
        .flex_shrink_0()
        .overflow_hidden()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(SPACE_XS))
        .text_size(crate::theme::font(FONT_XS))
        .text_color(color);
    if let Some(reminder) = reminder {
        let reminder_color = if reminder.fired { fired_color } else { color };
        cell = cell.child(
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .text_color(reminder_color)
                .child(widgets::glyph(
                    if reminder.fired {
                        "icons/bell-ring.svg"
                    } else {
                        "icons/bell.svg"
                    },
                    11.,
                ))
                .child(reminder.clock.clone()),
        );
    }
    if let Some(text) = text {
        cell = cell.child(widgets::glyph(icon, 11.));
        let label = div().min_w_0().truncate().child(text.clone());
        // 相对日期在窄列会被截断：悬停给完整 `yyyy-MM-dd HH:mm` 便于核对。
        cell = match tooltip {
            Some(tip) => cell.child(crate::ui::tooltip::trigger_styled(
                tip_id,
                tip,
                Some(420.),
                |inner| inner.min_w_0().flex_1(),
                label,
                cx,
            )),
            None => cell.child(label),
        };
    } else {
        cell = cell.child("—");
    }
    cell
}

/// 空态：表格整体无任务时的居中提示（图标与容器撞色已修正，并补新建入口）。
fn empty_state(p: &Palette, app: WeakEntity<OrbitApp>) -> AnyElement {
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
                .rounded(px(crate::theme::radius_card()))
                .border_1()
                .border_color(p.stroke)
                .bg(p.control)
                .text_color(p.muted)
                .child(widgets::glyph("icons/inbox.svg", 28.)),
        )
        .child(
            div()
                .text_size(crate::theme::font(FONT_SM))
                .text_color(p.muted)
                .child("暂无任务"),
        )
        .child(
            widgets::button(
                p,
                "table-empty-create",
                "新建任务",
                widgets::ButtonKind::Primary,
            )
            .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let _ = app.update(cx, |app, cx| app.open_create(window, cx));
            }),
        )
        .into_any_element()
}

/// 任务 + 项目快照 → 渲染行模型（含日期文案与逾期判定，渲染期不再查询）。
fn build_rows(
    tasks: &[TodoTaskListItem],
    indices: &[usize],
    projects: &[TodoProject],
    labels: &[TodoLabel],
    task_label_index: &HashMap<i64, Vec<i64>>,
    task_reminders: &ReminderMap,
    today_zero: i64,
) -> Vec<TableRow> {
    let now = chrono::Local::now().timestamp_millis();
    let projects = project_map(projects);
    let labels = label_map(labels);
    crate::logic::visible_task_refs(tasks, indices)
        .map(|task| {
            build_row(
                task,
                &projects,
                &labels,
                task_label_index,
                task_reminders,
                today_zero,
                now,
            )
        })
        .collect()
}

/// 单行构建（`set_data` 与增量 `patch_rows` 共用，避免两套字段映射漂移）。
fn build_row(
    task: &TodoTaskListItem,
    projects: &HashMap<i64, (SharedString, Hsla)>,
    labels: &HashMap<i64, (SharedString, Hsla)>,
    task_label_index: &HashMap<i64, Vec<i64>>,
    task_reminders: &ReminderMap,
    today_zero: i64,
    now: i64,
) -> TableRow {
    let done = task.done != 0;
    let priority = task.priority.clamp(0, 5) as usize;
    TableRow {
        id: task.id,
        title: SharedString::from(task.title.clone()),
        done,
        favorite: task.is_favorite != 0,
        priority,
        percent: task.percent_done,
        project: task.project_id.and_then(|id| projects.get(&id).cloned()),
        labels: task_label_index
            .get(&task.id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| labels.get(id).cloned())
                    .collect()
            })
            .unwrap_or_default(),
        due_ms: task.due_date,
        start_ms: task.start_date,
        duration_text: task
            .duration_minutes
            .filter(|minutes| *minutes > 0)
            .map(|minutes| SharedString::from(crate::logic::format_minutes_short(minutes))),
        overdue: !done && task.due_date.is_some_and(|due| due < now),
        reminder: task_reminders
            .get(&task.id)
            .and_then(|rows| crate::logic::display_reminder(rows, now, done)),
        my_day_today: task
            .my_day_date
            .is_some_and(|day| crate::date_utils::start_of_day(day) == today_zero),
    }
}

/// 标签 id →（标题，染色）映射，颜色取标签 hex_color，非法值回落中性灰。
fn label_map(labels: &[TodoLabel]) -> HashMap<i64, (SharedString, Hsla)> {
    let fallback = Hsla::from(rgb(crate::theme::table_fallback_hex()));
    labels
        .iter()
        .map(|label| {
            let color = hex_color(&label.hex_color).unwrap_or(fallback);
            (label.id, (SharedString::from(label.title.clone()), color))
        })
        .collect()
}

/// 项目 id →（标题，染色）映射，颜色取项目 hex_color，非法值回落待办强调色。
fn project_map(projects: &[TodoProject]) -> HashMap<i64, (SharedString, Hsla)> {
    let fallback = Hsla::from(rgb(crate::theme::todo_accent_hex()));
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
