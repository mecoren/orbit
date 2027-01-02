//! 待办列表的纯逻辑：可见性过滤、排序、逾期/计划内分桶。
//!
//! 全部函数可注入 `now`/`today_zero`，与 React `task-filters.ts` 逐条对齐，
//! 便于单元测试覆盖跨日/逾期/空值排序等边界。

use chrono::{Datelike, Local, TimeZone, Timelike};
use orbit_core::api::holiday_api::HolidayProgress;
use orbit_core::api::todo_api::ProjectedReminder;
use orbit_core::models::business::{TodoSubtask, TodoTaskListItem, TodoTaskUpdateInput};
use std::collections::HashSet;

use crate::service::local_today_zero;
use crate::state::{Prefs, QuickView, Selection, SortDir, SortKey};

pub const DAY_MS: i64 = 86_400_000;

/// 项目 10 色预设（Tauri `PRESET_10` 同集；新建项目按已有数量轮换）。
pub const PROJECT_PRESET_COLORS: [&str; 10] = [
    "#EF4444", "#F59E0B", "#22C55E", "#3B82F6", "#8B5CF6", "#EC4899", "#14B8A6", "#F97316",
    "#6366F1", "#6B7280",
];

/// 新项目默认色：按现有项目数在 10 色预设中轮换（Tauri
/// `PRESET_10[projects.length % PRESET_10.length]`）。
pub fn default_project_color(existing: usize) -> &'static str {
    PROJECT_PRESET_COLORS[existing % PROJECT_PRESET_COLORS.len()]
}

/// 行内提醒展示（Tauri `reminder-meta.ts` 同口径）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayReminder {
    /// 本地 `HH:mm`。
    pub clock: String,
    /// 已到期且任务未完成（红色警示态；完成/未来恒 false）。
    pub fired: bool,
}

/// 多条提醒里挑一条展示：有未来 → 最近的未来一条；全部过期 → 最早一条
/// （系列首响，展示「错过了什么」而非最后一响）；fired 叠加任务完成态。
///
/// 入参 `rows` 必须已过滤软删（core 投影的 SQL 保证）；空集返回 None。
pub fn display_reminder(
    rows: &[ProjectedReminder],
    now_ms: i64,
    task_done: bool,
) -> Option<DisplayReminder> {
    let future = rows
        .iter()
        .filter(|row| row.remind_at > now_ms)
        .min_by_key(|row| row.remind_at);
    let pick = future.or_else(|| rows.iter().min_by_key(|row| row.remind_at))?;
    let clock = Local
        .timestamp_millis_opt(pick.remind_at)
        .single()
        .map(|at| at.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_string());
    Some(DisplayReminder {
        clock,
        fired: !task_done && pick.remind_at <= now_ms,
    })
}

/// 快捷日期/时间档（Tauri `quick-dates.ts` 同口径）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickDateOption {
    pub label: String,
    /// 右列提示：星期短名 / `HH:mm`。
    pub hint: String,
    pub value: i64,
}

const WEEKDAY_SHORT: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

fn local_day_zero(now_ms: i64) -> i64 {
    let local = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .unwrap_or_else(Local::now);
    local
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| Local.from_local_datetime(&naive).single())
        .map(|at| at.timestamp_millis())
        .unwrap_or(now_ms)
}

fn local_at(day_zero: i64, hour: u32, minute: u32) -> i64 {
    let local = Local
        .timestamp_millis_opt(day_zero)
        .single()
        .unwrap_or_else(Local::now);
    local
        .date_naive()
        .and_hms_opt(hour, minute, 0)
        .and_then(|naive| Local.from_local_datetime(&naive).single())
        .map(|at| at.timestamp_millis())
        .unwrap_or(day_zero + i64::from(hour) * 3_600_000 + i64::from(minute) * 60_000)
}

fn weekday_short(at_ms: i64) -> &'static str {
    Local
        .timestamp_millis_opt(at_ms)
        .single()
        .map(|at| WEEKDAY_SHORT[at.weekday().num_days_from_monday() as usize])
        .unwrap_or("")
}

/// 下周一零点（今天为周一也取下周一，Tauri `nextMonday` 同口径）。
fn next_monday_zero(now_ms: i64, today_zero: i64) -> i64 {
    let num = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .map(|at| at.weekday().num_days_from_monday())
        .unwrap_or(0);
    let mut delta = (7 - i64::from(num)) % 7;
    if delta == 0 {
        delta = 7;
    }
    today_zero + delta * DAY_MS
}

/// 日期级快捷项：今天/明天/下周，**本地零点**（Tauri `buildQuickDateOptions`）。
///
/// 开始日期、快速添加日期这类无时刻语义的字段用它；不要写 18:00。
pub fn quick_date_options(now_ms: i64) -> Vec<QuickDateOption> {
    let today = local_day_zero(now_ms);
    let tomorrow = today + DAY_MS;
    let next_monday = next_monday_zero(now_ms, today);
    vec![
        QuickDateOption {
            label: "今天".into(),
            hint: weekday_short(today).into(),
            value: today,
        },
        QuickDateOption {
            label: "明天".into(),
            hint: weekday_short(tomorrow).into(),
            value: tomorrow,
        },
        QuickDateOption {
            label: "下周".into(),
            hint: weekday_short(next_monday).into(),
            value: next_monday,
        },
    ]
}

/// 日期时间级快捷项：一小时后 / 今天晚些时候 22:00 / 明天 09:00 / 下周
/// （周一 09:00）；已过 22:00 隐藏「今天晚些时候」（Tauri
/// `buildQuickDateTimeOptions`）。
pub fn quick_datetime_options(now_ms: i64) -> Vec<QuickDateOption> {
    let today = local_day_zero(now_ms);
    let in1h = now_ms + 3_600_000;
    let tonight = local_at(today, 22, 0);
    let tomorrow9 = local_at(today + DAY_MS, 9, 0);
    let next_monday9 = local_at(next_monday_zero(now_ms, today), 9, 0);
    let mut options = vec![QuickDateOption {
        label: "一小时后".into(),
        hint: Local
            .timestamp_millis_opt(in1h)
            .single()
            .map(|at| at.format("%H:%M").to_string())
            .unwrap_or_default(),
        value: in1h,
    }];
    if now_ms < tonight {
        options.push(QuickDateOption {
            label: "今天晚些时候".into(),
            hint: "22:00".into(),
            value: tonight,
        });
    }
    options.push(QuickDateOption {
        label: "明天".into(),
        hint: format!("{}, 09:00", weekday_short(tomorrow9)),
        value: tomorrow9,
    });
    options.push(QuickDateOption {
        label: "下周".into(),
        hint: format!("{}, 09:00", weekday_short(next_monday9)),
        value: next_monday9,
    });
    options
}

/// 多选状态筛选：在掩码上翻转一档（0 待处理 / 1 进行中 / 2 已完成）。
///
/// 空掩码 = 不限；多档可并存（Tauri `statusFilters` 数组同口径）。
pub fn toggle_status_filter(mask: u8, value: u8) -> u8 {
    mask ^ (1 << value)
}

/// 快捷键帮助唯一口径（Tauri `shortcut-help.ts` 同表）。
///
/// `?` 帮助面板与设置·快捷键卡共用本表，避免两份清单互相矛盾。
pub const SHORTCUT_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "全局",
        &[
            ("Ctrl+P", "命令面板（搜索或跳转）"),
            ("Ctrl+K", "全局搜索（任务 / 项目 / 评论）"),
            ("Ctrl+Z", "撤销最近的删除 / 清空等操作"),
            ("?", "打开本帮助面板"),
        ],
    ),
    (
        "任务列表",
        &[
            ("j / ↓", "下移焦点（列表 / 看板 / 表格视图）"),
            ("k / ↑", "上移焦点（列表 / 看板 / 表格视图）"),
            ("Enter / Space", "打开焦点任务详情"),
            ("x", "选中 / 取消选中焦点行或卡片（批量操作）"),
            ("Esc（多选中）", "退出多选（清空全部选中）"),
            ("Shift+点击勾选框", "以上一次勾选为锚做区间多选"),
        ],
    ),
    (
        "任务详情",
        &[
            ("Ctrl+Enter", "评论输入框内直接提交"),
            ("Esc", "关闭详情抽屉 / 弹层"),
        ],
    ),
];

/// 本地时区「今天零点」（毫秒）。
/// 键盘光标单步移动（列表 j/k、PgUp/PgDn、Home/End 共用）。
///
/// 空列表返回 None；无光标时向后再按落在首行、向前落在末行。
pub fn next_cursor_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match current {
        Some(index) => Some((index as isize + delta).clamp(0, len as isize - 1) as usize),
        None if delta >= 0 => Some(0),
        None => Some(len - 1),
    }
}

/// 点击任务行时任务预览块的状态跃迁结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailClickAction {
    /// 未选中 / 预览块已被手动收起：选中任务并展开预览块。
    Open,
    /// 点击另一条任务：切换预览内容，预览块保持展开。
    Switch,
    /// 再次点击当前任务且预览块展开：收回预览块并清空选中。
    Collapse,
}

/// 任务预览点击状态机：同一任务二次点击收回，其余情况选中并展开。
pub fn detail_click_action(
    selected: Option<i64>,
    details_open: bool,
    clicked: i64,
) -> DetailClickAction {
    match selected {
        Some(id) if id == clicked && details_open => DetailClickAction::Collapse,
        Some(id) if id == clicked => DetailClickAction::Open,
        Some(_) => DetailClickAction::Switch,
        None => DetailClickAction::Open,
    }
}

/// 视图选项浮层（Arke 布局切换）的键盘焦点槽位数：
/// 布局 5 档 → 密度 3 档 → 隐藏已完成 → 显示详情面板。
pub const VIEW_OPTIONS_FOCUS_COUNT: usize = 10;

/// 视图选项浮层焦点循环步进（Tab/Shift+Tab、方向键、Home/End 共用）。
///
/// 始终回到 `0..VIEW_OPTIONS_FOCUS_COUNT` 内；负方向从首项绕到末项。
pub fn view_options_focus_step(current: usize, delta: isize) -> usize {
    let len = VIEW_OPTIONS_FOCUS_COUNT as isize;
    (current.min(VIEW_OPTIONS_FOCUS_COUNT - 1) as isize + delta).rem_euclid(len) as usize
}

/// 分诊优先级三档循环：无 → 高 → 紧急 → 无（Tauri `TRIAGE_PRIORITY_CYCLE` 同源；
/// 低/中/立即不在分诊场景的循环内，走表单或详情六档）。
pub fn next_triage_priority(current: i32) -> i32 {
    match current {
        0 => 3,
        3 => 4,
        _ => 0,
    }
}

/// 分诊队列排序（Tauri `collectTriageQueue`）：manual position 升序 →
/// created_at 降序 → id 稳定兜底。
pub fn triage_queue_cmp(a: &TodoTaskListItem, b: &TodoTaskListItem) -> std::cmp::Ordering {
    a.position
        .total_cmp(&b.position)
        .then(b.created_at.cmp(&a.created_at))
        .then(a.id.cmp(&b.id))
}

/// 有界 LIFO 撤销栈（Tauri undo-stack 同口径：30 条，超出丢最旧）。
/// 只做容器语义；撤销条 token/动作执行由调用方处理。
pub struct UndoStack<T> {
    entries: std::collections::VecDeque<T>,
    capacity: usize,
}

impl<T> UndoStack<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: std::collections::VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// 压入栈顶；超出容量时丢最旧一条。
    pub fn push(&mut self, entry: T) {
        while self.entries.len() >= self.capacity {
            self.entries.pop_back();
        }
        self.entries.push_front(entry);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.entries.pop_front()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn position(&self, predicate: impl FnMut(&T) -> bool) -> Option<usize> {
        self.entries.iter().position(predicate)
    }

    pub fn remove(&mut self, index: usize) -> Option<T> {
        self.entries.remove(index)
    }

    pub fn retain(&mut self, predicate: impl FnMut(&T) -> bool) {
        self.entries.retain(predicate);
    }
}

pub fn today_zero() -> i64 {
    local_today_zero()
}

/// 今天结束（明天零点）。
pub fn today_end() -> i64 {
    day_start(today_zero() + 36 * 3_600_000)
}

/// 近 7 天结束（今天+7 天零点，含今天共 7 天：今天 0 点 ~ +7 天 0 点）。
pub fn week_end() -> i64 {
    day_start(today_zero() + 7 * DAY_MS)
}

/// 给定毫秒时间戳所在本地日的零点毫秒。
pub fn day_start(ms: i64) -> i64 {
    let dt = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now);
    let midnight = dt.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|value| value.timestamp_millis())
        .unwrap_or(ms)
}

/// 日历拖拽改期（React `reschedule-due.ts` 同口径）：
/// - 与目标同日 → None（不写库）；
/// - 原截止为本地零点/无截止 → 目标日 18:00；
/// - 其余保留原时分秒，只换日期。
pub fn reschedule_due(original_due: Option<i64>, target_day_zero: i64) -> Option<i64> {
    use chrono::{Local, TimeZone};
    let target = Local
        .timestamp_millis_opt(target_day_zero)
        .single()?
        .date_naive();
    let target_midnight = Local
        .from_local_datetime(&target.and_hms_opt(0, 0, 0)?)
        .single()?
        .timestamp_millis();
    let Some(original) = original_due else {
        return Some(target_midnight + 18 * 3_600_000);
    };
    let original_dt = Local.timestamp_millis_opt(original).single()?;
    if original_dt.date_naive() == target {
        return None;
    }
    let is_midnight = original_dt.hour() == 0
        && original_dt.minute() == 0
        && original_dt.second() == 0
        && original_dt.timestamp_subsec_millis() == 0;
    if is_midnight {
        return Some(target_midnight + 18 * 3_600_000);
    }
    Local
        .from_local_datetime(&target.and_time(original_dt.time()))
        .single()
        .map(|value| value.timestamp_millis())
}

/// 日历拖拽改期（按开始日期口径，React `rescheduleStartDate` 同口径）：
/// - 与目标同日 → None（不写库）；
/// - 原开始日期缺失 → 目标日零点（开始日期第一性是日期级）；
/// - 其余保留原时分秒，只换日期（不把零点升级成 18:00）。
pub fn reschedule_start_date(original_start: Option<i64>, target_day_zero: i64) -> Option<i64> {
    use chrono::{Local, TimeZone};
    let target = Local
        .timestamp_millis_opt(target_day_zero)
        .single()?
        .date_naive();
    let target_midnight = Local
        .from_local_datetime(&target.and_hms_opt(0, 0, 0)?)
        .single()?
        .timestamp_millis();
    let Some(original) = original_start else {
        return Some(target_midnight);
    };
    let original_dt = Local.timestamp_millis_opt(original).single()?;
    if original_dt.date_naive() == target {
        return None;
    }
    Local
        .from_local_datetime(&target.and_time(original_dt.time()))
        .single()
        .map(|value| value.timestamp_millis())
}

/// 批量改期计划：对每条原 due 复用 [`reschedule_due`] 的时间语义——
/// - `target_day_zero = Some(day)`：同日无变化跳过；无截止/零点归目标日
///   18:00；其余保留原时分秒；
/// - `None`：清除档，已无截止的跳过。
///
/// 返回 `(任务 id, 新 due)`；只含真正需要写库的行（Tauri `batchSetDueDate`
/// `plans` 同口径）。
pub fn plan_batch_due(
    items: &[(i64, Option<i64>)],
    target_day_zero: Option<i64>,
) -> Vec<(i64, Option<i64>)> {
    let mut plans = Vec::new();
    for (id, due) in items {
        match target_day_zero {
            None => {
                if due.is_some() {
                    plans.push((*id, None));
                }
            }
            Some(day) => {
                if let Some(next) = reschedule_due(*due, day) {
                    plans.push((*id, Some(next)));
                }
            }
        }
    }
    plans
}

/// 批量标签三态判定：全选/部分/未选。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchLabelToggle {
    AttachAll,
    DetachAll,
}

/// 批量标签动作：已全挂上 → 全部卸下；否则全部挂上。
pub fn batch_label_toggle(selected: usize, linked: usize) -> BatchLabelToggle {
    if selected > 0 && linked >= selected {
        BatchLabelToggle::DetachAll
    } else {
        BatchLabelToggle::AttachAll
    }
}

/// 菜单勾选态（全选, 部分）。
pub fn batch_label_indicator(selected: usize, linked: usize) -> (bool, bool) {
    let all = selected > 0 && linked >= selected;
    let partial = linked > 0 && linked < selected;
    (all, partial)
}

fn local_day_index(ms: i64) -> Option<i64> {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.date_naive().num_days_from_ce() as i64)
}

/// 逾期顺延目标：原任务有具体时刻则保留时分；零点按 18:00 落（React 同口径）。
pub fn rollover_due(due: i64, target_zero: i64) -> i64 {
    let offset = if crate::date_utils::has_time_part(Some(due)) {
        due - crate::date_utils::start_of_day(due)
    } else {
        18 * 3_600_000
    };
    target_zero + offset
}

/// 快捷视图时间边界：批量过滤前一次算好，避免逐任务重复做本地时区换算。
#[derive(Clone, Copy)]
pub struct QuickViewBounds {
    pub today_zero: i64,
    pub today_end: i64,
    pub week_end: i64,
}

impl QuickViewBounds {
    pub fn new(today_zero: i64) -> Self {
        thread_local! {
            // bounded: 单槽标量缓存（最近一次 today_zero 对应的边界），恒定 3×i64。
            static BOUNDS_CACHE: std::cell::Cell<Option<(i64, QuickViewBounds)>> =
                const { std::cell::Cell::new(None) };
        }
        if let Some((cached_zero, bounds)) = BOUNDS_CACHE.with(std::cell::Cell::get)
            && cached_zero == today_zero
        {
            return bounds;
        }
        let bounds = Self {
            today_zero,
            today_end: day_start(today_zero + 36 * 3_600_000),
            week_end: day_start(today_zero + 7 * DAY_MS),
        };
        BOUNDS_CACHE.with(|slot| slot.set(Some((today_zero, bounds))));
        bounds
    }
}

/// 任务是否属于该快捷视图（`bounds` 由调用方一次算好；边界与旧版逐任务换算等价）。
pub fn matches_quick_view_prepared(
    task: &TodoTaskListItem,
    view: QuickView,
    bounds: QuickViewBounds,
) -> bool {
    let done = task.done != 0;
    let due = task.due_date;
    match view {
        QuickView::MyDay => task.my_day_date == Some(bounds.today_zero),
        QuickView::All => true,
        QuickView::Undone => !done,
        QuickView::Done => done,
        QuickView::Today => due.is_some_and(|due| due < bounds.today_end),
        QuickView::Planned => !done && due.is_some(),
        QuickView::Week => due.is_some_and(|due| due < bounds.week_end),
        QuickView::Favorite => task.is_favorite != 0,
    }
}

/// 任务是否属于该快捷视图（`today_zero` 由调用方注入，避免逐行取时钟）。
///
/// 只有 Today/Week 需要按本地日界换算；其余档位直接比较字段，避免逐任务
/// 构造 [`QuickViewBounds`]（R59 性能回归修复）。
pub fn matches_quick_view(task: &TodoTaskListItem, view: QuickView, today_zero: i64) -> bool {
    match view {
        QuickView::MyDay => task.my_day_date == Some(today_zero),
        QuickView::All => true,
        QuickView::Undone => task.done == 0,
        QuickView::Done => task.done != 0,
        QuickView::Planned => task.done == 0 && task.due_date.is_some(),
        QuickView::Today | QuickView::Week => {
            matches_quick_view_prepared(task, view, QuickViewBounds::new(today_zero))
        }
        QuickView::Favorite => task.is_favorite != 0,
    }
}

/// 「我的一天」「计划内」两档单遍统计（侧栏计数热路径：一次扫描，一次边界）。
pub fn special_quick_view_counts(tasks: &[TodoTaskListItem], today_zero: i64) -> (i64, i64) {
    let bounds = QuickViewBounds::new(today_zero);
    let mut my_day = 0i64;
    let mut planned = 0i64;
    for task in tasks {
        if matches_quick_view_prepared(task, QuickView::MyDay, bounds) {
            my_day += 1;
        }
        if matches_quick_view_prepared(task, QuickView::Planned, bounds) {
            planned += 1;
        }
    }
    (my_day, planned)
}

/// 任务完成态（Tauri `isDone = !!t.done || t.status === "done"` 同口径）。
pub fn task_is_done(task: &TodoTaskListItem) -> bool {
    task.done != 0 || task.status == "done"
}

/// 工具栏状态筛选位（待处理 / 进行中 / 已完成）是否命中。
///
/// 完成位按 [`task_is_done`] 判定；其余按 `status` 字符串映射（脏值回落待处理）。
pub fn status_filter_matches(task: &TodoTaskListItem, mask: u8) -> bool {
    if mask == 0 {
        return true;
    }
    let bit = if task_is_done(task) {
        1u8 << 2
    } else if task.status == "doing" {
        1u8 << 1
    } else {
        1u8 << 0
    };
    mask & bit != 0
}

/// 当前选中态（快捷视图 / 项目 / 未分组）是否包含该任务。
pub fn matches_selection(task: &TodoTaskListItem, selection: Selection, today_zero: i64) -> bool {
    matches_selection_prepared(task, selection, QuickViewBounds::new(today_zero))
}

fn matches_selection_prepared(
    task: &TodoTaskListItem,
    selection: Selection,
    bounds: QuickViewBounds,
) -> bool {
    match selection {
        Selection::QuickView(view) => matches_quick_view_prepared(task, view, bounds),
        Selection::Project(project_id) => task.project_id == Some(project_id),
        Selection::Ungrouped => task.project_id.is_none(),
    }
}

/// 可见性：选中态 + 隐藏已完成 + 关键词（标题/描述大小写不敏感 + 标题拼音）。
pub fn is_visible(
    task: &TodoTaskListItem,
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    today_zero: i64,
) -> bool {
    let keyword = keyword.trim();
    let lower = (!keyword.is_empty()).then(|| keyword.to_lowercase());
    is_visible_prepared(
        task,
        selection,
        prefs,
        lower.as_deref(),
        QuickViewBounds::new(today_zero),
    )
}

/// 已裁剪小写关键词的可见性判定（P9：批量过滤时 needle 只转一次小写）。
fn is_visible_prepared(
    task: &TodoTaskListItem,
    selection: Selection,
    prefs: &Prefs,
    lower_keyword: Option<&str>,
    bounds: QuickViewBounds,
) -> bool {
    if !matches_selection_prepared(task, selection, bounds) {
        return false;
    }
    // 「已完成」视图永远显示完成项；其余视图按偏好隐藏。
    if prefs.hide_done && task.done != 0 && selection.quick_view() != Some(QuickView::Done) {
        return false;
    }
    let Some(lower_keyword) = lower_keyword else {
        return true;
    };
    keyword_matches(task, lower_keyword)
}

/// 确定不会因 `to_lowercase()` 改变的字符区间（中文/标点/假名/谚文等无大小写映射区）。
///
/// 单测 `contains_ci_uncased_ranges_are_stable` 逐字符校验当前 Rust Unicode 表，
/// 保证快路径与回退路径完全等价。
#[inline]
fn is_uncased_stable(ch: char) -> bool {
    matches!(
        ch,
        '\u{00A0}'..='\u{00BF}'
            | '\u{1100}'..='\u{11FF}'
            | '\u{2000}'..='\u{206F}'
            | '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF01}'..='\u{FF20}'
            | '\u{FF3B}'..='\u{FF40}'
            | '\u{FF5B}'..='\u{FFEF}'
    )
}

/// 零分配 ASCII 大小写不敏感子串匹配（`needle` 为 ASCII 小写字节）。
///
/// UTF-8 多字节序列的每个字节都 >= 0x80，不可能与 ASCII 小写字节相等，
/// 因此可直接在字节层比对，不会跨字符误命中。
fn ascii_ci_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    let first = needle[0];
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if haystack[index].to_ascii_lowercase() == first {
            let mut matched = 1;
            while matched < needle.len()
                && haystack[index + matched].to_ascii_lowercase() == needle[matched]
            {
                matched += 1;
            }
            if matched == needle.len() {
                return true;
            }
        }
        index += 1;
    }
    false
}

/// 大小写不敏感子串匹配：`lower_needle` 必须已小写（调用方批量转换一次）。
///
/// 快路径（零分配，命中中文/中英混合/纯 ASCII 常态）：
/// - 关键词为 ASCII：haystack 的非 ASCII 字符全部处于无大小写映射区间时，
///   直接做 ASCII 字节忽略大小写比对（UTF-8 多字节字节恒 >= 0x80，不会误命中）；
/// - 关键词为非 ASCII 且双方均只含无大小写映射字符（纯中文/标点）：直接 `contains`。
///
/// 其余含大小写映射的字符（拉丁扩展/希腊/西里尔等）回退原实现，保证完全等价。
pub fn contains_ci(haystack: &str, lower_needle: &str) -> bool {
    if lower_needle.is_empty() {
        return true;
    }
    let haystack_ascii = haystack.is_ascii();
    let haystack_uncased = haystack_ascii
        || haystack
            .chars()
            .all(|ch| ch.is_ascii() || is_uncased_stable(ch));
    if lower_needle.is_ascii() {
        if haystack_uncased {
            return ascii_ci_contains(haystack.as_bytes(), lower_needle.as_bytes());
        }
    } else if haystack_uncased
        && lower_needle
            .chars()
            .all(|ch| !ch.is_ascii() && is_uncased_stable(ch))
    {
        return haystack.contains(lower_needle);
    }
    let unchanged = haystack.chars().all(|ch| {
        let mut lower = ch.to_lowercase();
        lower.next() == Some(ch) && lower.next().is_none()
    });
    if unchanged {
        haystack.contains(lower_needle)
    } else {
        haystack.to_lowercase().contains(lower_needle)
    }
}

/// 标题拼音匹配（全拼 / 首字母）：仅纯 ASCII 字母查询走拼音通道
/// （与 core `search_pinyin::is_pinyin_query` 同口径；全拼与首字母由 core
/// 同一函数生成，非汉字原样保留）。查询统一转小写后比对。
pub fn title_pinyin_matches(title: &str, query: &str) -> bool {
    if !orbit_core::db::search_pinyin::is_pinyin_query(query) {
        return false;
    }
    let needle = query.to_lowercase();
    let (full, initials) = orbit_core::db::search_pinyin::pinyin_index_text(title);
    full.contains(&needle) || initials.contains(&needle)
}

/// 列表关键词命中：标题/描述大小写不敏感子串 + 标题拼音全拼/首字母。
///
/// 倒排索引候选校验与全量扫描可见性共用同一判定，保证两条检索通道逐项等价。
pub fn keyword_matches(task: &TodoTaskListItem, lower_query: &str) -> bool {
    contains_ci(&task.title, lower_query)
        || task
            .description
            .as_deref()
            .is_some_and(|description| contains_ci(description, lower_query))
        || title_pinyin_matches(&task.title, lower_query)
}

/// 大小写不敏感子串命中区间（原始文本字节范围，非重叠、升序、落在字符边界）。
///
/// 全局搜索高亮用：按 Unicode 小写展开逐字符匹配（支持 `İ` 等多字符映射），
/// 中文/ASCII/混合关键词与 `contains_ci` 同口径。空关键词返回空集合。
pub fn highlight_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    if text.is_empty() || query.is_empty() {
        return Vec::new();
    }
    // ASCII 快路径：字节级忽略大小写扫描，无逐字符/needle 堆分配（未命中零分配）。
    if text.is_ascii() && query.is_ascii() {
        let hay = text.as_bytes();
        let needle = query.as_bytes();
        let mut ranges = Vec::new();
        let mut index = 0;
        while index + needle.len() <= hay.len() {
            if hay[index..index + needle.len()]
                .iter()
                .zip(needle)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
            {
                ranges.push(index..index + needle.len());
                index += needle.len();
            } else {
                index += 1;
            }
        }
        return ranges;
    }
    let needle: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    // 非 ASCII：只预存字符边界与字符本体（旧实现每字符分配一个 Vec<char>）；
    // 小写映射按需与 needle 比对，保持 İ 等多字符映射与旧实现逐项等价。
    let mut chars: Vec<(usize, usize, char)> = Vec::with_capacity(text.len());
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let end = iter.peek().map(|(next, _)| *next).unwrap_or(text.len());
        chars.push((start, end, ch));
    }
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let mut cursor = index;
        let mut matched = 0usize;
        while cursor < chars.len() && matched < needle.len() {
            let mut consumed = 0usize;
            let mut ok = true;
            for lower in chars[cursor].2.to_lowercase() {
                if needle.get(matched + consumed) != Some(&lower) {
                    ok = false;
                    break;
                }
                consumed += 1;
            }
            if !ok || consumed == 0 {
                break;
            }
            matched += consumed;
            cursor += 1;
        }
        if matched == needle.len() && cursor > index {
            ranges.push(chars[index].0..chars[cursor - 1].1);
            index = cursor;
        } else {
            index += 1;
        }
    }
    ranges
}

fn cmp_optional_ms(
    left: Option<i64>,
    right: Option<i64>,
    direction: SortDir,
) -> std::cmp::Ordering {
    match (left, right) {
        (Some(left), Some(right)) => {
            if direction == SortDir::Asc {
                left.cmp(&right)
            } else {
                right.cmp(&left)
            }
        }
        // 空值恒沉底，方向只作用于有值行。
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// 标题排序键：按拼音全拼串比较（与 Tauri/移动端拼音序同口径），
/// 汉字经 core `pinyin_index_text` 转写、非汉字原样保留后统一小写。
/// 键在排序入口一次算好，比较器内不再逐次转写。
fn title_sort_key(title: &str) -> String {
    let (full, _) = orbit_core::db::search_pinyin::pinyin_index_text(title);
    full.to_lowercase()
}

/// 标题排序键（P8）：小写标题只算一次，比较器内不再逐次 `to_lowercase`。
#[derive(PartialEq, Eq)]
struct TitleSortKey {
    lower: String,
    created: i64,
    direction: SortDir,
}

impl Ord for TitleSortKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let ordering = self.lower.cmp(&other.lower);
        let ordering = if self.direction == SortDir::Asc {
            ordering
        } else {
            ordering.reverse()
        };
        // 同值一律以创建时间倒序稳定收尾（与其余排序档同口径）。
        ordering.then_with(|| other.created.cmp(&self.created))
    }
}

impl PartialOrd for TitleSortKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// 排序（React `sortTasks` 的 Rust 版；同值一律以创建时间倒序稳定收尾）。
pub fn sort_tasks(tasks: &mut [TodoTaskListItem], key: SortKey, direction: SortDir) {
    if key == SortKey::Title {
        tasks.sort_by_cached_key(|task| TitleSortKey {
            lower: title_sort_key(&task.title),
            created: task.created_at,
            direction,
        });
        return;
    }
    tasks.sort_by(|left, right| compare_task_fields(left, right, key, direction));
}

/// 按任务字段比较（标题档在入口走缓存键，不进这里）。
fn compare_task_fields(
    left: &TodoTaskListItem,
    right: &TodoTaskListItem,
    key: SortKey,
    direction: SortDir,
) -> std::cmp::Ordering {
    let tie = || right.created_at.cmp(&left.created_at);
    match key {
        SortKey::Manual => left
            .position
            .partial_cmp(&right.position)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(tie),
        SortKey::Due => cmp_optional_ms(left.due_date, right.due_date, direction).then_with(tie),
        SortKey::Start => {
            cmp_optional_ms(left.start_date, right.start_date, direction).then_with(tie)
        }
        SortKey::Priority => {
            let ordering = if direction == SortDir::Asc {
                left.priority.cmp(&right.priority)
            } else {
                right.priority.cmp(&left.priority)
            };
            ordering
                .then_with(|| {
                    left.position
                        .partial_cmp(&right.position)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(tie)
        }
        SortKey::Title => unreachable!("标题排序在函数入口走 sort_by_cached_key"),
        SortKey::Created => {
            let ordering = left.created_at.cmp(&right.created_at);
            if direction == SortDir::Asc {
                ordering
            } else {
                ordering.reverse()
            }
        }
    }
}

/// 对下标数组按任务字段排序（逾期段等局部重排；任务本体不搬动）。
fn sort_task_indices(
    indices: &mut [usize],
    tasks: &[TodoTaskListItem],
    key: SortKey,
    direction: SortDir,
) {
    if key == SortKey::Title {
        indices.sort_by_cached_key(|index| TitleSortKey {
            lower: title_sort_key(&tasks[*index].title),
            created: tasks[*index].created_at,
            direction,
        });
        return;
    }
    indices
        .sort_by(|left, right| compare_task_fields(&tasks[*left], &tasks[*right], key, direction));
}

/// 分组头载荷（装箱：`ListRow::Task(usize)` 不得被 String 载荷撑到 48+ 字节）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListHeader {
    pub key: String,
    pub label: String,
    pub count: usize,
    /// true = 红色逾期段头（bg-destructive/5）
    pub overdue: bool,
    /// false = 只读总览条（manual 档的逾期条：不可折叠、无 chevron）。
    pub collapsible: bool,
}

/// Logbook 完成日头载荷（装箱理由同 [`ListHeader`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListDoneDay {
    pub key: String,
    pub label: String,
    pub count: usize,
}

/// 列表行：段头（逾期/计划内四段）或任务行。
///
/// `Header` / `DoneDay` 装箱：任务行占绝大多数，枚举尺寸压在 16 字节级
/// （`Task(usize)` 不再随段头两个 String 一起被撑大，10 万行投影分配减半以上）。
#[derive(Debug, Clone)]
pub enum ListRow {
    Header(Box<ListHeader>),
    /// Logbook 完成日头（与 Tauri `logbook-view.tsx` 同款：勾选图标 + 日期 + N 条）。
    ///
    /// 单独成变体而非复用 [ListRow::Header]：Logbook 日头没有折叠语义、
    /// 不做逾期红底，与列表分段头是两套版式，复用会把两者绑死。
    DoneDay(Box<ListDoneDay>),
    /// 任务行：指向输入任务切片（快照 `tasks`）的下标。
    ///
    /// 行模型不拥有任务数据（P5）：整表行只存 usize，任务唯一副本留在快照里，
    /// 列表/日历/看板等视图按需共享，不再整表 clone 一份可见任务。
    Task(usize),
}

/// 列表投影：行模型 + 可见任务在输入切片里的有序下标（不复制任务本体）。
pub struct ListProjection {
    pub rows: Vec<ListRow>,
    pub indices: Vec<usize>,
}

/// 按可见下标借用任务切片（视图零拷贝口径：不 clone 任务本体）。
pub fn visible_task_refs<'a>(
    tasks: &'a [TodoTaskListItem],
    indices: &'a [usize],
) -> impl Iterator<Item = &'a TodoTaskListItem> + 'a {
    indices.iter().filter_map(move |index| tasks.get(*index))
}

/// 构建当前视图的有序行：先过滤/排序，再按 React 规则分段。
///
/// `collapsed` 保存已折叠段头 key；折叠段的成员行跳过但段头仍显示。
/// 当前选中态下的可见任务数（工具栏计数，不含分组段头）。
pub fn count_visible(
    tasks: &[TodoTaskListItem],
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
) -> i64 {
    let today_zero = today_zero();
    let bounds = QuickViewBounds::new(today_zero);
    let keyword = keyword.trim();
    let lower = (!keyword.is_empty()).then(|| keyword.to_lowercase());
    tasks
        .iter()
        .filter(|task| is_visible_prepared(task, selection, prefs, lower.as_deref(), bounds))
        .count() as i64
}

/// 完成日头的日期文案：今天 →「今天」，其余 →「M月d日 星期X」。
///
/// 与 Tauri `logbook-view.tsx` 的 `dayHeadLabel` 同口径（date-fns `EEEE` 中文）。
fn logbook_day_label(day: i64, today_day: i64) -> String {
    if day == today_day {
        return "今天".to_string();
    }
    const WEEKDAYS: [&str; 7] = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ];
    let ce = (day + 719_163).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    match chrono::NaiveDate::from_num_days_from_ce_opt(ce) {
        Some(date) => {
            let weekday = WEEKDAYS[date.weekday().num_days_from_monday() as usize];
            format!("{}月{}日 {weekday}", date.month(), date.day())
        }
        None => "更早".to_string(),
    }
}

/// Logbook 打平序列：[完成日头 + 任务行]；同时把 `visible` 就地排为行内任务顺序。
///
/// 组序 = 完成日倒序（最近的一天在前）；组内 = `done_at` 倒序，同一时刻按 id
/// 倒序稳定收尾。`done_at` 缺失的脏行归入「更早」并沉到最后，不丢行。
/// 预计算一趟排序键 + 单次扁平排序 + 线性扫描分组，避免按天 BTreeMap 产生
/// 成千上万个独立小 Vec 与逐组小排序（2 万任务跨数千天的切换热点）。
fn build_logbook_rows(
    tasks: &[TodoTaskListItem],
    visible: &mut [usize],
    today_zero: i64,
) -> Vec<ListRow> {
    use std::cmp::Reverse;
    type KeyedIndex = (Reverse<(i64, i64, i64)>, usize);
    let today_day = local_day_index(today_zero).unwrap_or(0);
    let mut keyed: Vec<KeyedIndex> = Vec::with_capacity(visible.len());
    for &index in visible.iter() {
        let task = &tasks[index];
        let day = task.done_at.and_then(local_day_index).unwrap_or(i64::MIN);
        keyed.push((Reverse((day, task.done_at.unwrap_or(0), task.id)), index));
    }
    keyed.sort_unstable_by_key(|entry| entry.0);

    let mut rows = Vec::with_capacity(visible.len() + 64);
    for (slot, (_, index)) in visible.iter_mut().zip(keyed.iter()) {
        *slot = *index;
    }
    let mut start = 0;
    while start < keyed.len() {
        let (day, _, _) = keyed[start].0.0;
        let mut end = start + 1;
        while end < keyed.len() {
            let (next_day, _, _) = keyed[end].0.0;
            if next_day != day {
                break;
            }
            end += 1;
        }
        rows.push(ListRow::DoneDay(Box::new(ListDoneDay {
            key: format!("done-day-{day}"),
            label: logbook_day_label(day, today_day),
            count: end - start,
        })));
        rows.extend(
            keyed[start..end]
                .iter()
                .map(|(_, index)| ListRow::Task(*index)),
        );
        start = end;
    }
    rows
}

/// 停滞判定阈值（超过该天数未更新即列入唤醒候选）。
pub const REVIEW_STALL_DAYS: i64 = 7;

/// 周回顾三组清单（与 Tauri `shared/weekly-review.ts` 同口径）。
#[derive(Debug, Default)]
pub struct WeeklyReviewBuckets {
    /// 逾期未完成（due < 今天零点）。
    pub overdue: Vec<TodoTaskListItem>,
    /// 无截止日的未完成。
    pub undated: Vec<TodoTaskListItem>,
    /// 停滞未完成（updated_at 距今超过 7 天）。
    pub stalled: Vec<TodoTaskListItem>,
}

/// 归集周回顾三组清单：只收未完成；三组可重叠；组内保持任务原序。
pub fn collect_weekly_review(tasks: &[TodoTaskListItem], now_ms: i64) -> WeeklyReviewBuckets {
    let day_start = day_start(now_ms);
    let stall_cutoff = now_ms - REVIEW_STALL_DAYS * DAY_MS;
    let mut buckets = WeeklyReviewBuckets::default();
    for task in tasks {
        if task.done != 0 {
            continue;
        }
        if task.due_date.is_some_and(|due| due < day_start) {
            buckets.overdue.push(task.clone());
        }
        if task.due_date.is_none() {
            buckets.undated.push(task.clone());
        }
        if task.updated_at < stall_cutoff {
            buckets.stalled.push(task.clone());
        }
    }
    buckets
}

/// 从单组回顾桶就地摘除已处置任务（N6：不再整桶 clone 后 filter 重建）。
pub fn remove_review_task_ids(tasks: &mut Vec<TodoTaskListItem>, ids: &[i64]) {
    if ids.is_empty() {
        return;
    }
    let remove: HashSet<i64> = ids.iter().copied().collect();
    tasks.retain(|task| !remove.contains(&task.id));
}

/// 下一条未完成任务的截止时刻（> now 的最小值）：逾期派生列表的强制重算边界
/// （P15：不再按分钟桶每分钟重建）。
pub fn next_overdue_boundary(tasks: &[TodoTaskListItem], now: i64) -> Option<i64> {
    tasks
        .iter()
        .filter(|task| task.done == 0)
        .filter_map(|task| task.due_date)
        .filter(|due| *due > now)
        .min()
}

/// 近 7 天创建/完成分桶累加器（`today_zero` 固定后逐任务 observe）。
///
/// 7 天窗口的本地日边界在构造时一次算好（[`crate::date_utils::day_bounds_ending`]）；
/// `observe` 只做边界比较，零逐任务 `start_of_day` 时区换算（与旧实现逐值等价，
/// 见 `pure_logic` 的 `daily_activity_counter_matches_reference_buckets`）。
pub struct DailyActivityCounter {
    /// 7 天窗口的 8 个本地日边界（`[今天-6 零点, …, 今天零点, 明天零点]`）。
    /// 构造时一次算好；`observe` 只做边界比较，不再逐任务时区换算。
    starts: [i64; 8],
    created: [i64; 7],
    done: [i64; 7],
}

impl DailyActivityCounter {
    pub fn new(today_zero: i64) -> Self {
        Self {
            starts: crate::date_utils::day_bounds_ending(today_zero),
            created: [0; 7],
            done: [0; 7],
        }
    }

    fn bucket(&self, ms: i64) -> Option<usize> {
        if ms < self.starts[0] || ms >= self.starts[7] {
            return None;
        }
        // 窗口内 7 天：边界单调，线性定位（至多 7 次比较）；夏令时由本地零点边界处理。
        let mut index = 0;
        while index + 1 < 8 && ms >= self.starts[index + 1] {
            index += 1;
        }
        (index < 7).then_some(index)
    }

    pub fn observe(&mut self, task: &TodoTaskListItem) {
        if let Some(index) = self.bucket(task.created_at) {
            self.created[index] += 1;
        }
        if task.done != 0
            && let Some(at) = task.done_at
            && let Some(index) = self.bucket(at)
        {
            self.done[index] += 1;
        }
    }

    pub fn finish(self) -> ([i64; 7], [i64; 7]) {
        (self.created, self.done)
    }
}

/// 单任务对 `OrbitApp::stats()` 摘要缓存的增量贡献（`summary_task_delta` 产出）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SummaryTaskDelta {
    pub overdue: i64,
    pub today_done: i64,
    pub today_planned_minutes: i64,
    pub priority_counts: [i64; 6],
    pub created_buckets: [i64; 7],
    pub done_buckets: [i64; 7],
}

fn seven_day_bucket(starts: &[i64; 8], ms: i64) -> Option<usize> {
    if ms < starts[0] || ms >= starts[7] {
        return None;
    }
    let mut index = 0;
    while index + 1 < 8 && ms >= starts[index + 1] {
        index += 1;
    }
    (index < 7).then_some(index)
}

/// 摘要增量上下文：本地时钟/今日零点 + 近 7 日 8 个边界（每批写算一次，
/// 避免逐任务重复本地时区换算；与 `OrbitApp::stats()` 单遍口径一致）。
pub struct SummaryDeltaContext {
    pub now: i64,
    pub today_zero: i64,
    day_bounds: [i64; 8],
}

impl SummaryDeltaContext {
    pub fn new(now: i64) -> Self {
        let today_zero = crate::date_utils::start_of_day(now);
        Self {
            now,
            today_zero,
            day_bounds: crate::date_utils::day_bounds_ending(today_zero),
        }
    }
}

/// 单任务对列表摘要的贡献（新增 = +1、删除/替换旧值 = −1）；口径与
/// `OrbitApp::stats()` 全表扫描逐字段一致（今日窗口 = `today_zero..+24h`）。
pub fn summary_task_delta_for(
    task: &TodoTaskListItem,
    ctx: &SummaryDeltaContext,
) -> SummaryTaskDelta {
    let mut delta = SummaryTaskDelta::default();
    let day_end = ctx.today_zero + DAY_MS;
    if task.done == 0
        && let Some(due) = task.due_date
    {
        if due < ctx.now {
            delta.overdue = 1;
        }
        if due >= ctx.today_zero && due < day_end {
            delta.today_planned_minutes = task
                .duration_minutes
                .filter(|minutes| *minutes > 0)
                .unwrap_or(0);
        }
    }
    if task.done != 0
        && task
            .done_at
            .is_some_and(|done_at| done_at >= ctx.today_zero && done_at < day_end)
    {
        delta.today_done = 1;
    }
    if task.priority >= 0 {
        delta.priority_counts[task.priority.clamp(0, 5) as usize] = 1;
    }
    if let Some(index) = seven_day_bucket(&ctx.day_bounds, task.created_at) {
        delta.created_buckets[index] = 1;
    }
    if task.done != 0
        && let Some(at) = task.done_at
        && let Some(index) = seven_day_bucket(&ctx.day_bounds, at)
    {
        delta.done_buckets[index] = 1;
    }
    delta
}

/// 单次便捷入口（自带上下文构造；批量循环请复用 [`SummaryDeltaContext`]）。
pub fn summary_task_delta(task: &TodoTaskListItem, now: i64, today_zero: i64) -> SummaryTaskDelta {
    let ctx = SummaryDeltaContext {
        now,
        today_zero,
        day_bounds: crate::date_utils::day_bounds_ending(today_zero),
    };
    summary_task_delta_for(task, &ctx)
}

/// 单任务对侧栏「我的一天 / 计划内」计数的贡献（与 `special_quick_view_counts` 同口径）。
pub fn quick_view_task_delta(task: &TodoTaskListItem, today_zero: i64) -> (i64, i64) {
    let my_day = i64::from(task.my_day_date == Some(today_zero));
    let planned = i64::from(task.done == 0 && task.due_date.is_some());
    (my_day, planned)
}

/// 近 7 天创建/完成分桶（本地日界；下标 0 = 6 天前，6 = 今天）。
///
/// 单遍扫描（P13）：统计卡不再为每天各扫两趟全量任务。
pub fn daily_activity(tasks: &[TodoTaskListItem], today_zero: i64) -> ([i64; 7], [i64; 7]) {
    let mut counter = DailyActivityCounter::new(today_zero);
    for task in tasks {
        counter.observe(task);
    }
    counter.finish()
}

/// 构建当前视图的行投影：先过滤/排序出唯一任务副本，再用下标分段。
///
/// `collapsed` 保存已折叠段头 key；折叠段的成员行跳过但段头仍显示。
/// 行模型只存下标，任务数据只在本结果的 `tasks` 里出现一次（P5）。
pub fn build_list_projection(
    tasks: &[TodoTaskListItem],
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    collapsed: &std::collections::HashSet<String>,
    // N3：保存筛选/工具栏筛选/项目作用域的谓词由调用方下推，和可见性/关键词
    // 合成同一趟扫描；不再先收集一份再二次过滤。
    prefilter: Option<&dyn Fn(&TodoTaskListItem) -> bool>,
) -> ListProjection {
    build_list_projection_with_candidates(
        tasks, selection, prefs, keyword, collapsed, prefilter, None,
    )
}

/// 带内存索引的列表投影（`app/queries.rs` 热路径）：
/// 关键词倒排索引与标签反查索引各自给出升序候选集，取较短的一路裁剪扫描范围
/// （两者同时存在时另一维由 `prefilter`/可见性判定继续收口，候选集升序保证
/// 稳定排序结果与全量扫描逐项一致）；都不可用时回落全量扫描。
#[allow(clippy::too_many_arguments)] // 与无索引投影同参序，仅多一路候选集，拆结构体反而难对照。
pub fn build_list_projection_indexed(
    tasks: &[TodoTaskListItem],
    search: Option<&crate::search_index::TaskSearchIndex>,
    extra_candidates: Option<&[usize]>,
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    collapsed: &std::collections::HashSet<String>,
    prefilter: Option<&dyn Fn(&TodoTaskListItem) -> bool>,
) -> ListProjection {
    let trimmed = keyword.trim();
    let search_candidates = match search {
        Some(index) if !trimmed.is_empty() => index.matching_indices(tasks, trimmed),
        _ => None,
    };
    let candidates = match (search_candidates.as_deref(), extra_candidates) {
        (Some(search), Some(extra)) => Some(if extra.len() < search.len() {
            extra
        } else {
            search
        }),
        (Some(search), None) => Some(search),
        (None, Some(extra)) => Some(extra),
        (None, None) => None,
    };
    build_list_projection_with_candidates(
        tasks, selection, prefs, keyword, collapsed, prefilter, candidates,
    )
}

fn build_list_projection_with_candidates(
    tasks: &[TodoTaskListItem],
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    collapsed: &std::collections::HashSet<String>,
    prefilter: Option<&dyn Fn(&TodoTaskListItem) -> bool>,
    candidates: Option<&[usize]>,
) -> ListProjection {
    let today_zero = today_zero();
    let bounds = QuickViewBounds::new(today_zero);
    let now = crate::date_utils::now_ms();
    // P9：批量过滤前只把 needle 转一次小写。
    let keyword = keyword.trim();
    let lower = (!keyword.is_empty()).then(|| keyword.to_lowercase());
    let mut visible: Vec<usize> = match candidates {
        Some(indices) => indices
            .iter()
            .copied()
            .filter(|&index| {
                tasks.get(index).is_some_and(|task| {
                    prefilter.is_none_or(|accept| accept(task))
                        && is_visible_prepared(task, selection, prefs, lower.as_deref(), bounds)
                })
            })
            .collect(),
        None => tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| prefilter.is_none_or(|accept| accept(task)))
            .filter(|(_, task)| {
                is_visible_prepared(task, selection, prefs, lower.as_deref(), bounds)
            })
            .map(|(index, _)| index)
            .collect(),
    };
    let view = selection.quick_view();
    if view == Some(QuickView::Done) {
        // Logbook（Tauri `logbook-view.tsx`）：完成日倒序分组、组内完成时刻倒序。
        // 固定语义与 prefs 排序档无关：跳过前置 prefs 排序（Title 档会对 2 万+
        // 标题做拼音转写后整份丢弃），一趟排序同时产出分组行与同序 `indices`。
        let rows = build_logbook_rows(tasks, &mut visible, today_zero);
        return ListProjection {
            rows,
            indices: visible,
        };
    }
    sort_task_indices(
        &mut visible,
        tasks,
        prefs.sort_key,
        prefs.effective_sort_dir(),
    );

    let mut rows = Vec::with_capacity(visible.len() + 4);

    if view == Some(QuickView::Planned) {
        let mut buckets: [Vec<usize>; 4] = Default::default();
        let today_day = local_day_index(today_zero).unwrap_or(0);
        for &index in &visible {
            let task = &tasks[index];
            let Some(due) = task.due_date else { continue };
            let bucket = match local_day_index(due) {
                Some(day) if day < today_day => 0,
                Some(day) if day == today_day => 1,
                Some(day) if day == today_day + 1 => 2,
                _ => 3,
            };
            buckets[bucket].push(index);
        }
        // Tauri groupPlannedByDay：每个桶内固定按截止升序，同刻回落 position、
        // 再回落 created_at 降序，与工具栏排序档无关（日计划必须按时间读）。
        for bucket in &mut buckets {
            bucket.sort_by(|&left, &right| {
                let a = &tasks[left];
                let b = &tasks[right];
                a.due_date
                    .cmp(&b.due_date)
                    .then_with(|| a.position.total_cmp(&b.position))
                    .then_with(|| b.created_at.cmp(&a.created_at))
            });
        }
        let labels = ["先前", "今天", "明天", "稍后"];
        for (index, bucket) in buckets.into_iter().enumerate() {
            if bucket.is_empty() {
                continue;
            }
            let key = format!("planned-{index}");
            let collapsed_here = collapsed.contains(&key);
            rows.push(ListRow::Header(Box::new(ListHeader {
                key: key.clone(),
                label: labels[index].to_string(),
                count: bucket.len(),
                overdue: index == 0,
                collapsible: true,
            })));
            if !collapsed_here {
                rows.extend(bucket.into_iter().map(ListRow::Task));
            }
        }
        return ListProjection {
            rows,
            indices: visible,
        };
    }

    // Manual（拖拽顺序）：逾期不抽段、已完成不沉尾——顺序即 position 序，
    // 拖到哪就是哪；逾期条降级为只读总览（不可折叠），逾期行留在原位参与拖拽。
    // （Tauri `pinOverdue = sortKey !== "manual"` 同口径。）
    if prefs.sort_key == SortKey::Manual {
        let overdue_count = visible
            .iter()
            .filter(|&&index| {
                let task = &tasks[index];
                task.done == 0 && task.due_date.is_some_and(|due| due < now)
            })
            .count();
        if overdue_count > 0 {
            rows.push(ListRow::Header(Box::new(ListHeader {
                key: "overdue".to_string(),
                label: "已逾期".to_string(),
                count: overdue_count,
                overdue: true,
                collapsible: false,
            })));
        }
        rows.extend(visible.iter().copied().map(ListRow::Task));
        return ListProjection {
            rows,
            indices: visible,
        };
    }

    // 其余排序档：逾期置顶段 + 未完成其余 + 已完成沉尾（Tauri task-list-view
    // `pinOverdue` 置顶档：已完成整段移到最后，避免完成行夹在待办中间）。
    let mut overdue = Vec::new();
    let mut rest = Vec::new();
    let mut done = Vec::new();
    for &index in &visible {
        let task = &tasks[index];
        if task_is_done(task) {
            done.push(index);
        } else if task.due_date.is_some_and(|due| due < now) {
            overdue.push(index);
        } else {
            rest.push(index);
        }
    }
    sort_task_indices(&mut overdue, tasks, SortKey::Due, SortDir::Asc);

    const OVERDUE_KEY: &str = "overdue";
    if !overdue.is_empty() {
        rows.push(ListRow::Header(Box::new(ListHeader {
            key: OVERDUE_KEY.to_string(),
            label: "已逾期".to_string(),
            count: overdue.len(),
            overdue: true,
            collapsible: true,
        })));
        if !collapsed.contains(OVERDUE_KEY) {
            // 逾期段不截断：列表是虚拟滚动（`v_virtual_list`），渲染成本只与
            // 可见行有关；React 的 200 条上限是 DOM 性能补丁，GPUI 不需要，
            // 也避免 39k 任务库把上万条逾期任务藏起来。
            rows.extend(overdue.into_iter().map(ListRow::Task));
        }
    }
    rows.extend(rest.into_iter().map(ListRow::Task));
    rows.extend(done.into_iter().map(ListRow::Task));
    ListProjection {
        rows,
        indices: visible,
    }
}

/// Logbook 时间范围档（R64）：全部 / 近 7 / 30 / 90 天（按本地完成日）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogbookRange {
    #[default]
    All,
    Days7,
    Days30,
    Days90,
}

impl LogbookRange {
    pub const ALL: [LogbookRange; 4] = [Self::All, Self::Days7, Self::Days30, Self::Days90];

    pub fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Days7 => "近 7 天",
            Self::Days30 => "近 30 天",
            Self::Days90 => "近 90 天",
        }
    }

    pub fn days(self) -> Option<i64> {
        match self {
            Self::All => None,
            Self::Days7 => Some(7),
            Self::Days30 => Some(30),
            Self::Days90 => Some(90),
        }
    }
}

/// Logbook 项目筛选档（全部 / 未分组 / 指定项目）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogbookProject {
    #[default]
    All,
    Ungrouped,
    Project(i64),
}

/// 任务完成日（本地日序号；`done_at` 缺失的脏行返回 None，与「更早」分组一致）。
pub fn logbook_done_day(task: &TodoTaskListItem) -> Option<i64> {
    task.done_at.and_then(local_day_index)
}

/// Logbook 过滤谓词：已完成 ∩ 项目/未分组 ∩ 时间范围（按本地完成日）。
pub fn matches_logbook(
    task: &TodoTaskListItem,
    range: LogbookRange,
    project: LogbookProject,
    today_zero: i64,
) -> bool {
    if task.done == 0 {
        return false;
    }
    match project {
        LogbookProject::All => {}
        LogbookProject::Ungrouped => {
            if task.project_id.is_some() {
                return false;
            }
        }
        LogbookProject::Project(id) => {
            if task.project_id != Some(id) {
                return false;
            }
        }
    }
    if let Some(days) = range.days() {
        let Some(today_day) = local_day_index(today_zero) else {
            return false;
        };
        let since = today_day - days + 1;
        if !logbook_done_day(task).is_some_and(|day| day >= since) {
            return false;
        }
    }
    true
}

/// Logbook 过滤后的输入下标（保持原顺序；分组/组内排序交给 `build_logbook_rows`）。
pub fn filter_logbook(
    tasks: &[TodoTaskListItem],
    today_zero: i64,
    range: LogbookRange,
    project: LogbookProject,
) -> Vec<usize> {
    tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| matches_logbook(task, range, project, today_zero))
        .map(|(index, _)| index)
        .collect()
}

/// Logbook 过滤下标单槽缓存（R89）：同快照代次 + 本地今日零点 + 范围 + 项目直接复用
/// 上次过滤结果，避免改动关键词/折叠/可见性等其他行缓存键时重扫全表（含逐完成任务
/// 的本地日换算）。首次未命中走 [`filter_logbook`] 全表扫描，后续同键读取 O(1)。
#[derive(Default)]
pub struct LogbookFilterCache {
    key: Option<(u64, i64, LogbookRange, LogbookProject)>,
    indices: Option<std::rc::Rc<Vec<usize>>>,
}

impl LogbookFilterCache {
    /// 取过滤下标（共享只读 Rc）；键含快照代次，本地写/重载后自动失效。
    pub fn get(
        &mut self,
        snapshot_rev: u64,
        tasks: &[TodoTaskListItem],
        today_zero: i64,
        range: LogbookRange,
        project: LogbookProject,
    ) -> std::rc::Rc<Vec<usize>> {
        let key = (snapshot_rev, today_zero, range, project);
        if self.key == Some(key)
            && let Some(indices) = &self.indices
        {
            return indices.clone();
        }
        let indices = std::rc::Rc::new(filter_logbook(tasks, today_zero, range, project));
        self.key = Some(key);
        self.indices = Some(indices.clone());
        indices
    }
}

/// Logbook 摘要（过滤后口径）：累计完成数、活跃天数、最近完成日（本地日序号）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LogbookSummary {
    pub total: usize,
    pub active_days: usize,
    pub latest_day: Option<i64>,
}

/// 汇总当前可见完成记录（输入为 `tasks` 下标；跳过非完成任务与缺失完成日的脏行天数）。
pub fn summarize_logbook(tasks: &[TodoTaskListItem], indices: &[usize]) -> LogbookSummary {
    let mut total = 0usize;
    let mut days = Vec::new();
    for &index in indices {
        let Some(task) = tasks.get(index) else {
            continue;
        };
        if task.done == 0 {
            continue;
        }
        total += 1;
        if let Some(day) = logbook_done_day(task) {
            days.push(day);
        }
    }
    days.sort_unstable();
    days.dedup();
    LogbookSummary {
        total,
        active_days: days.len(),
        latest_day: days.last().copied(),
    }
}

/// 摘要里的「最近完成」文案：今天 / M月d日 / 更早。
pub fn logbook_latest_label(day: i64, today_zero: i64) -> String {
    let today_day = local_day_index(today_zero).unwrap_or(day);
    if day == today_day {
        return "今天".to_string();
    }
    let ce = (day + 719_163).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    match chrono::NaiveDate::from_num_days_from_ce_opt(ce) {
        Some(date) => format!("{}月{}日", date.month(), date.day()),
        None => "更早".to_string(),
    }
}

// ---- Logbook 方案 A「表格账本」共享列宽与纯逻辑（表头与行共用同一组常量） ----

/// 勾选框槽宽（表头占位与行内勾选格一致）。
pub const ROW_CHECK_WIDTH: f32 = 26.;
/// 普通列表截止列宽。
pub const ROW_DUE_WIDTH: f32 = 120.;
/// 优先级列宽。
pub const ROW_PRIORITY_WIDTH: f32 = 92.;
/// 项目列宽。
pub const ROW_PROJECT_WIDTH: f32 = 118.;
/// Logbook 独立标签列宽（最多 2 枚彩色胶囊 + `+N`）。
pub const LOGBOOK_TAG_WIDTH: f32 = 164.;
/// Logbook「完成」时刻列宽（`HH:mm`）。
pub const LOGBOOK_DONE_TIME_WIDTH: f32 = 64.;
/// Logbook 标题左侧元信息图标固定槽宽（最多 2 枚 12px 图标，超出进 tooltip）。
pub const LOGBOOK_META_STRIP_WIDTH: f32 = 34.;
/// 行尾固定槽宽：两枚 24px 按钮（普通列表为我的一天 + 收藏；Logbook 为恢复 + 更多）。
pub const ROW_TRAILING_WIDTH: f32 = 48.;
/// 普通列表双行行的勾选框边长（Tauri 列表行 20px 档）。
pub const LIST_ROW_CHECKBOX: f32 = 20.;
/// 普通列表双行行的勾选框槽宽（20px 框 + 12px 间距，标题左沿对齐基准）。
pub const LIST_ROW_CHECK_SLOT: f32 = 32.;
/// 普通列表双行行的行尾固定槽宽（两枚 24px 按钮 + 8px 间距，显隐不挤标题）。
pub const LIST_ROW_TRAILING_WIDTH: f32 = 56.;
/// 普通列表多选态行左缘优先级竖条宽。
pub const LIST_PRIORITY_BAR_WIDTH: f32 = 4.;

/// Logbook「完成」列的时刻文案：本地时区 `HH:mm`；缺失或非法时间戳显示 `—`。
/// 时间戳 0 是合法的 1970 时刻，不能按「缺失」处理。
pub fn logbook_done_clock(done_at: Option<i64>) -> String {
    done_at
        .and_then(|ms| Local.timestamp_millis_opt(ms).single())
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// Logbook 吸顶日头状态（画在 `ListBody` 内的实色覆盖条）。
#[derive(Debug, Clone, PartialEq)]
pub struct LogbookStickyHeader {
    pub label: String,
    pub count: usize,
    pub is_today: bool,
    /// 相对列表可视区顶部的纵向偏移：`0` 表示吸顶，负值表示被下一组日头向上推移。
    pub translate_y: f32,
}

/// 按滚动偏移计算当前吸顶组与日头推移量。
///
/// 行高口径必须与 `queries.rs` 的 `sizes` 一致：`DoneDay -> day_height`、
/// `Task -> task_height`、`Header -> group_height`（Logbook 行模型只含前两种，保留
/// `Header` 分支保证传错行模型时累计高度也不失真）。无 `DoneDay` 时返回 `None`。
pub fn logbook_sticky_header(
    rows: &[ListRow],
    scroll_top: f32,
    day_height: f32,
    task_height: f32,
    group_height: f32,
) -> Option<LogbookStickyHeader> {
    if rows.is_empty() || day_height <= 0. || task_height <= 0. {
        return None;
    }
    let scroll_top = scroll_top.max(0.);
    let mut y = 0f32;
    let mut current: Option<&ListDoneDay> = None;
    let mut next_top: Option<f32> = None;
    for row in rows {
        let height = match row {
            ListRow::DoneDay(_) => day_height,
            ListRow::Task(_) => task_height,
            ListRow::Header(_) => group_height,
        };
        if let ListRow::DoneDay(day) = row {
            if y <= scroll_top + 0.5 {
                current = Some(day.as_ref());
            } else if current.is_some() {
                next_top = Some(y);
                break;
            }
        }
        y += height;
    }
    let day = current?;
    let translate_y = match next_top {
        Some(top) => (top - scroll_top - day_height).clamp(-day_height, 0.),
        None => 0.,
    };
    Some(LogbookStickyHeader {
        label: day.label.clone(),
        count: day.count,
        is_today: day.label == "今天",
        translate_y,
    })
}

/// 已完成页头计数旁的补充提示：未筛选不重复报总数（count pill 已显示），
/// 任一筛选生效时提示「筛选自 N 条」（N 取快照完成总数，避免与筛选后 count 混淆）。
pub fn logbook_total_hint(filtered: bool, total_all_done: i64) -> Option<String> {
    if filtered {
        Some(format!("筛选自 {total_all_done} 条"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, done: i32) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: format!("任务 {id}"),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done,
            done_at: if done != 0 { Some(1) } else { None },
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 1_000 + id,
            updated_at: 1_000 + id,
        }
    }

    #[test]
    fn hide_done_is_ignored_in_done_view() {
        let prefs = Prefs {
            hide_done: true,
            ..Prefs::default()
        };
        let projection = build_list_projection(
            &[task(1, 1)],
            Selection::QuickView(QuickView::Done),
            &prefs,
            "",
            &Default::default(),
            None,
        );
        assert_eq!(projection.rows.len(), 1);
    }

    #[test]
    fn logbook_groups_done_by_local_day_desc() {
        let today = today_zero();
        let mut older = task(1, 1);
        older.done_at = Some(today - DAY_MS + 3_600_000);
        let mut today_early = task(2, 1);
        today_early.done_at = Some(today + 3_600_000);
        let mut today_late = task(3, 1);
        today_late.done_at = Some(today + 7_200_000);
        let tasks = [older, today_early, today_late];
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::Done),
            &Prefs::default(),
            "",
            &Default::default(),
            None,
        );
        let rows = &projection.rows;
        assert!(matches!(
            &rows[0],
            ListRow::DoneDay(day) if day.label == "今天" && day.count == 2
        ));
        assert!(matches!(&rows[1], ListRow::Task(t) if tasks[*t].id == 3));
        assert!(matches!(&rows[2], ListRow::Task(t) if tasks[*t].id == 2));
        assert!(matches!(
            &rows[3],
            ListRow::DoneDay(day) if day.count == 1 && day.label != "今天"
        ));
        assert!(matches!(&rows[4], ListRow::Task(t) if tasks[*t].id == 1));
    }

    #[test]
    fn logbook_puts_missing_done_at_under_earlier_last() {
        let today = today_zero();
        let mut done_today = task(1, 1);
        done_today.done_at = Some(today + 3_600_000);
        let mut legacy = task(2, 1);
        legacy.done_at = None;
        let tasks = [legacy, done_today];
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::Done),
            &Prefs::default(),
            "",
            &Default::default(),
            None,
        );
        let rows = &projection.rows;
        assert!(matches!(&rows[0], ListRow::DoneDay(day) if day.label == "今天"));
        assert!(matches!(&rows[1], ListRow::Task(t) if tasks[*t].id == 1));
        assert!(matches!(&rows[2], ListRow::DoneDay(day) if day.label == "更早"));
        assert!(matches!(&rows[3], ListRow::Task(t) if tasks[*t].id == 2));
    }

    #[test]
    fn overdue_rows_are_pinned_and_limited() {
        let today = today_zero();
        let mut tasks = Vec::new();
        for id in 0..3 {
            let mut item = task(id, 0);
            item.due_date = Some(today - DAY_MS);
            tasks.push(item);
        }
        tasks.push({
            let mut item = task(9, 0);
            item.due_date = Some(today + 2 * DAY_MS);
            item
        });
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::All),
            &Prefs {
                sort_key: SortKey::Due,
                ..Prefs::default()
            },
            "",
            &Default::default(),
            None,
        );
        let rows = &projection.rows;
        assert!(matches!(
            rows[0],
            ListRow::Header(ref header)
                if header.overdue && header.collapsible && header.count == 3
        ));
        let task_rows = rows
            .iter()
            .filter(|row| matches!(row, ListRow::Task(_)))
            .count();
        assert_eq!(task_rows, 4);
    }

    /// A4：manual（拖拽顺序）档不抽逾期段——逾期行留在 position 序原位，
    /// 顶部只保留不可折叠的只读总览条。
    #[test]
    fn manual_sort_keeps_overdue_in_position_order_with_readonly_bar() {
        let today = today_zero();
        let mut first = task(1, 0);
        first.position = 1.0;
        let mut second = task(2, 0);
        second.position = 2.0;
        second.due_date = Some(today - DAY_MS);
        let tasks = [second, first];
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "",
            &Default::default(),
            None,
        );
        let rows = &projection.rows;
        assert!(matches!(
            &rows[0],
            ListRow::Header(header)
                if header.overdue && !header.collapsible && header.count == 1
        ));
        assert!(matches!(&rows[1], ListRow::Task(t) if tasks[*t].id == 1));
        assert!(matches!(&rows[2], ListRow::Task(t) if tasks[*t].id == 2));
    }

    #[test]
    fn sort_due_puts_empty_last_in_both_directions() {
        let mut tasks = vec![task(1, 0), task(2, 0), task(3, 0)];
        tasks[2].due_date = Some(100);
        tasks[1].due_date = None;
        sort_tasks(&mut tasks, SortKey::Due, SortDir::Asc);
        // 两个空截止按 created desc 决胜：id2 在前、id1 沉底。
        assert_eq!(tasks.last().unwrap().id, 1);
        assert_eq!(tasks[0].id, 3);

        sort_tasks(&mut tasks, SortKey::Due, SortDir::Desc);
        assert_eq!(tasks.last().unwrap().id, 1);
        assert_eq!(tasks[0].id, 3);
    }

    #[test]
    fn keyword_matches_title_or_description_case_insensitively() {
        let mut item = task(1, 0);
        item.title = "Buy Milk".into();
        item.description = Some("From the corner SHOP".into());
        assert!(is_visible(
            &item,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "milk",
            0
        ));
        assert!(is_visible(
            &item,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "shop",
            0
        ));
        assert!(!is_visible(
            &item,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "bread",
            0
        ));
    }

    #[test]
    fn planned_splits_into_four_buckets() {
        let today = today_zero();
        let mut earlier = task(1, 0);
        earlier.due_date = Some(today - DAY_MS);
        let mut today_task = task(2, 0);
        today_task.due_date = Some(today + 3_600_000);
        let mut tomorrow = task(3, 0);
        tomorrow.due_date = Some(today + 30 * 3_600_000);
        let mut later = task(4, 0);
        later.due_date = Some(today + 5 * DAY_MS);
        let projection = build_list_projection(
            &[earlier, today_task, tomorrow, later],
            Selection::QuickView(QuickView::Planned),
            &Prefs::default(),
            "",
            &Default::default(),
            None,
        );
        let rows = &projection.rows;
        let headers: Vec<_> = rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Header(header) => Some(header.label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(headers, vec!["先前", "今天", "明天", "稍后"]);
    }

    /// N3：调用方谓词（保存筛选/项目作用域）与可见性/关键词在同一趟扫描里合取。
    #[test]
    fn prefilter_composes_with_visibility_and_keyword() {
        let first = task(1, 0);
        let mut second = task(2, 0);
        second.title = "beta".into();
        let only_first = |task: &TodoTaskListItem| task.id == 1;
        let tasks = [first.clone(), second.clone()];
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "",
            &Default::default(),
            Some(&only_first),
        );
        assert_eq!(projection.indices.len(), 1);
        assert_eq!(tasks[projection.indices[0]].id, 1);

        let all = |_: &TodoTaskListItem| true;
        let tasks = [first, second];
        let projection = build_list_projection(
            &tasks,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "beta",
            &Default::default(),
            Some(&all),
        );
        assert_eq!(projection.indices.len(), 1);
        assert_eq!(tasks[projection.indices[0]].title.as_str(), "beta");
    }

    /// 标题排序按拼音全拼（与 Tauri/移动端口径一致）：李四 < 王五 < 张三。
    #[test]
    fn title_sort_uses_pinyin_order() {
        let mut li = task(1, 0);
        li.title = "李四".into();
        let mut wang = task(2, 0);
        wang.title = "王五".into();
        let mut zhang = task(3, 0);
        zhang.title = "张三".into();
        let mut tasks = vec![zhang, li, wang];
        sort_tasks(&mut tasks, SortKey::Title, SortDir::Asc);
        let titles: Vec<&str> = tasks.iter().map(|task| task.title.as_str()).collect();
        assert_eq!(titles, vec!["李四", "王五", "张三"]);
    }
}

/// 附件扩展名 → MIME（与 React `MIME_BY_EXT` 同表；未知回落 octet-stream）。
pub fn mime_from_name(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

/// 人类可读字节数（与 React `humanSize` 同档：B / KB / MB，一位小数）。
pub fn format_size(bytes: i64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.)
    } else {
        format!("{:.1} MB", bytes as f64 / 1024. / 1024.)
    }
}

/// 云端孤儿附件单行体积：密文长度优先，本地账本明文长度兜底，都缺记 0。
///
/// 与 Tauri `cloudItemBytes` 同口径：WebDAV 分片目录拿不到密文长度时不能
/// 把「未知」显示成 0 B，UI 侧用 `format_size(0)` 文本兜底为「0 B」并不理想，
/// 但汇总/勾选不应因此丢行（扫描结果本身已按哈希列出）。
pub fn cloud_item_bytes(cipher_bytes: u64, size_bytes: i64) -> u64 {
    if cipher_bytes > 0 {
        cipher_bytes
    } else {
        size_bytes.max(0) as u64
    }
}

/// 云端孤儿附件显示名：账本无原始文件名时用 hash 前 12 位兜底。
pub fn cloud_attachment_label(original_name: &str, hash: &str) -> String {
    let name = original_name.trim();
    if !name.is_empty() {
        return name.to_string();
    }
    let prefix: String = hash.chars().take(12).collect();
    format!("{prefix}…")
}

/// 云端对象形态文案（删除覆盖整包与分片两种布局）。
pub fn cloud_kind_label(kind: &str) -> &'static str {
    match kind {
        "chunked" => "分片",
        "both" => "整包+分片",
        _ => "整包",
    }
}

/// 云端对象最后写入日期（本地时区 `YYYY-MM-DD`；服务端未提供 mtime 时不编造）。
pub fn cloud_last_modified_label(secs: i64) -> String {
    if secs <= 0 {
        return "时间未知".to_string();
    }
    chrono::DateTime::<chrono::Utc>::from_timestamp(secs, 0)
        .map(|stamp| stamp.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "时间未知".to_string())
}

/// 云端孤儿附件全选/取消全选：全选态返回空集，否则返回全部 hash。
pub fn cloud_toggle_all(items: &[(String, u64)], selected: &HashSet<String>) -> HashSet<String> {
    let all = !items.is_empty() && items.iter().all(|(hash, _)| selected.contains(hash));
    if all {
        HashSet::new()
    } else {
        items.iter().map(|(hash, _)| hash.clone()).collect()
    }
}

/// 云端孤儿附件汇总：(已选条数, 已选字节, 是否全选)。
pub fn cloud_selection_summary(
    items: &[(String, u64)],
    selected: &HashSet<String>,
) -> (usize, u64, bool) {
    let mut count = 0;
    let mut bytes = 0;
    for (hash, size) in items {
        if selected.contains(hash) {
            count += 1;
            bytes += size;
        }
    }
    let all = !items.is_empty() && count == items.len();
    (count, bytes, all)
}

/// 任务模板 payload（与 core `ALLOWED_PAYLOAD_KEYS` 同口径）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplatePayload {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub priority: Option<i32>,
    pub due_offset_days: Option<i64>,
    pub subtasks: Vec<String>,
}

/// 解析模板 payload JSON；非法/非对象返回 `None`（套用侧静默跳过该模板）。
/// 超纲键与类型不符的键按 React `parseTemplatePayload` 口径忽略。
pub fn parse_template_payload(payload: &str) -> Option<TemplatePayload> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let object = value.as_object()?;
    let mut out = TemplatePayload::default();
    if let Some(title) = object.get("title").and_then(|value| value.as_str())
        && !title.trim().is_empty()
    {
        out.title = Some(title.to_string());
    }
    if let Some(notes) = object.get("notes").and_then(|value| value.as_str()) {
        out.notes = Some(notes.to_string());
    }
    if let Some(priority) = object.get("priority").and_then(|value| value.as_i64()) {
        out.priority = Some((priority as i32).clamp(0, 5));
    }
    if let Some(offset) = object
        .get("due_offset_days")
        .and_then(|value| value.as_i64())
    {
        out.due_offset_days = Some(offset);
    }
    if let Some(items) = object.get("subtasks").and_then(|value| value.as_array()) {
        out.subtasks = items
            .iter()
            .filter_map(|item| item.as_str())
            .map(|item| item.to_string())
            .collect();
    }
    Some(out)
}

/// 模板截止偏移 → 毫秒（套用当天零点 + N 天，与 React `templateDueDate` 同口径）。
pub fn template_due_date(offset_days: i64) -> i64 {
    today_zero() + offset_days * DAY_MS
}

/// 保存筛选器条件（与 React `saved-filter.ts` 14 键同口径；缺键 = 不过滤）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedFilterConditions {
    pub status: Option<String>,
    pub priority_min: Option<i32>,
    pub project_ids: Option<Vec<i64>>,
    pub label_ids: Option<Vec<i64>>,
    pub due_within_days: Option<i64>,
    pub due_overdue: Option<bool>,
    pub favorite_only: Option<bool>,
    pub due_from: Option<i64>,
    pub due_until: Option<i64>,
    pub created_from: Option<i64>,
    pub done_from: Option<i64>,
    pub has_reminder: Option<bool>,
    pub has_attachment: Option<bool>,
    pub has_open_subtask: Option<bool>,
}

/// 解析保存筛选器条件 JSON；损坏返回 `None`（调用侧按「不过滤」降级）。
pub fn parse_saved_filter_conditions(raw: &str) -> Option<SavedFilterConditions> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let object = value.as_object()?;
    let number = |key: &str| object.get(key).and_then(|value| value.as_i64());
    let boolean = |key: &str| object.get(key).and_then(|value| value.as_bool());
    let ids = |key: &str| {
        object
            .get(key)
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_i64())
                    .collect::<Vec<_>>()
            })
    };
    Some(SavedFilterConditions {
        status: object
            .get("status")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        priority_min: number("priority_min").map(|value| value as i32),
        project_ids: ids("project_ids"),
        label_ids: ids("label_ids"),
        due_within_days: number("due_within_days"),
        due_overdue: boolean("due_overdue"),
        favorite_only: boolean("favorite_only"),
        due_from: number("due_from"),
        due_until: number("due_until"),
        created_from: number("created_from"),
        done_from: number("done_from"),
        has_reminder: boolean("has_reminder"),
        has_attachment: boolean("has_attachment"),
        has_open_subtask: boolean("has_open_subtask"),
    })
}

/// 单任务是否命中保存筛选器（与 React `applySavedFilter` 逐条对齐）。
#[allow(clippy::too_many_arguments)]
pub fn matches_saved_filter(
    task: &TodoTaskListItem,
    conditions: &SavedFilterConditions,
    today_zero: i64,
    task_label_ids: &[i64],
    has_reminder: bool,
    has_attachment: bool,
    has_open_subtask: bool,
) -> bool {
    if let Some(status) = &conditions.status
        && &task.status != status
    {
        return false;
    }
    if let Some(min) = conditions.priority_min
        && task.priority < min
    {
        return false;
    }
    if let Some(project_ids) = &conditions.project_ids
        && !project_ids.contains(&task.project_id.unwrap_or(-1))
    {
        return false;
    }
    if let Some(label_ids) = &conditions.label_ids
        && !label_ids.is_empty()
        && !label_ids.iter().any(|id| task_label_ids.contains(id))
    {
        return false;
    }
    if let Some(days) = conditions.due_within_days {
        let Some(due) = task.due_date else {
            return false;
        };
        if due < today_zero || due >= today_zero + days * DAY_MS {
            return false;
        }
    }
    if conditions.due_overdue == Some(true) {
        let Some(due) = task.due_date else {
            return false;
        };
        if due >= today_zero || task.done == 1 {
            return false;
        }
    }
    if conditions.favorite_only == Some(true) && task.is_favorite != 1 {
        return false;
    }
    if let Some(from) = conditions.due_from
        && task.due_date.is_none_or(|due| due < from)
    {
        return false;
    }
    if let Some(until) = conditions.due_until
        && task.due_date.is_none_or(|due| due >= until)
    {
        return false;
    }
    if let Some(from) = conditions.created_from
        && task.created_at < from
    {
        return false;
    }
    if let Some(from) = conditions.done_from
        && (task.done != 1 || task.done_at.unwrap_or(0) < from)
    {
        return false;
    }
    if let Some(want) = conditions.has_reminder
        && has_reminder != want
    {
        return false;
    }
    if let Some(want) = conditions.has_attachment
        && has_attachment != want
    {
        return false;
    }
    if let Some(want) = conditions.has_open_subtask
        && has_open_subtask != want
    {
        return false;
    }
    true
}

/// 拖拽排序 position 取中值（与 React `position.ts` 同口径：prev 缺省 0、
/// next 缺省 100000；首尾拖拽得到稳定的半开区间中点）。
pub fn midpoint(prev: Option<f64>, next: Option<f64>) -> f64 {
    (prev.unwrap_or(0.0) + next.unwrap_or(100_000.0)) / 2.0
}

// ===== 时间轴时间块与拖拽（口径对齐 React shared/time-block.ts / timeslot-drag.ts）=====

/// 每小时行高（px）：30 分钟块约 24px，可容一行截断标题。
pub const HOUR_PX: f32 = 48.0;

/// 时间轴首屏滚动位置（小时）：视图含今天 → 当前时刻前 1.5 小时；
/// 否则回到第 7 小时（Tauri `timeline-panel.tsx` 同口径）。
pub fn timeline_initial_offset_hours(now_hour: f64, has_today: bool) -> f64 {
    if has_today {
        (now_hour - 1.5).max(0.)
    } else {
        7.
    }
}

/// 时间轴可视窗上下缓冲（px）：窗口内滚动不触发重渲染。
pub const TIMELINE_WINDOW_BUFFER_PX: f32 = HOUR_PX;

/// 时间轴可视窗（px，相对网格顶部）：视口上下各留一屏外缓冲并钳到网格内。
///
/// `offset_px` 是正向滚动位置（= -ScrollHandle.offset().y），不是句柄的负值坐标。
pub fn timeline_visible_window(
    offset_px: f32,
    viewport_px: f32,
    grid_px: f32,
    buffer_px: f32,
) -> (f32, f32) {
    if !grid_px.is_finite() || grid_px <= 0. {
        return (0., 0.);
    }
    let offset = if offset_px.is_finite() {
        offset_px.clamp(0., grid_px)
    } else {
        0.
    };
    let viewport = if viewport_px.is_finite() {
        viewport_px.max(0.)
    } else {
        0.
    };
    let buffer = if buffer_px.is_finite() {
        buffer_px.max(0.)
    } else {
        0.
    };
    let start = (offset - buffer).max(0.);
    let end = (offset + viewport + buffer).min(grid_px);
    (start, end.max(start))
}

/// 已渲染窗口是否仍覆盖视口（视口末端按网格高度钳制，滚到底不会恒不覆盖）。
pub fn timeline_window_covers(
    window: (f32, f32),
    offset_px: f32,
    viewport_px: f32,
    grid_px: f32,
) -> bool {
    if !grid_px.is_finite() || grid_px <= 0. {
        return true;
    }
    let start = offset_px.clamp(0., grid_px);
    let end = (offset_px + viewport_px.max(0.)).min(grid_px);
    window.0 <= start && window.1 >= end
}

/// 时间轴块（top/height，px）是否与可视窗相交；零/负高块按 1px 参与判定。
pub fn time_block_intersects(top_px: f32, height_px: f32, window: (f32, f32)) -> bool {
    let bottom = top_px + height_px.max(1.);
    top_px < window.1 && bottom > window.0
}
/// 未设时长任务的默认块长（分钟）。
pub const DEFAULT_BLOCK_MINUTES: i64 = 30;
/// 拖拽吸附粒度（分钟）——15 分钟是日程软件事实标准。
pub const SNAP_MINUTES: i64 = 15;
pub const MIN_SLOT_MINUTES: i64 = 15;
pub const MAX_SLOT_MINUTES: i64 = 24 * 60;

/// 时间轴块（任务 + 真实起点 + 时长）。
#[derive(Debug, Clone, PartialEq)]
pub struct TaskTimeBlock {
    pub task_id: i64,
    pub title: String,
    pub start_ms: i64,
    pub duration_min: i64,
    pub done: bool,
    /// 起点所在本地日 0 点。
    pub day_start_ms: i64,
}

/// 时间戳是否带本地时刻（时分秒非零）——与 React hasTimePart 同口径，
/// 不能用 epoch 取模判定（本地零点在 UTC+8 对应前日 16:00）。
pub fn has_time_part(ms: Option<i64>) -> bool {
    let Some(dt) = ms.and_then(|value| Local.timestamp_millis_opt(value).single()) else {
        return false;
    };
    dt.hour() != 0 || dt.minute() != 0 || dt.second() != 0 || dt.timestamp_subsec_millis() != 0
}

/// 四象限归属（0 紧急且重要 / 1 重要不紧急 / 2 紧急不重要 / 3 都不）。
///
/// Tauri `groupEisenhower` 同口径：已完成任务不入任何象限（返回 `None`）；
/// 紧急 = 截止早于今日结束，重要 = 优先级 ≥ 3。
pub fn matrix_quadrant(task: &TodoTaskListItem, today_end: i64) -> Option<usize> {
    if task.done != 0 {
        return None;
    }
    let urgent = task.due_date.is_some_and(|due| due < today_end);
    let important = task.priority >= 3;
    Some(match (urgent, important) {
        (true, true) => 0,
        (false, true) => 1,
        (true, false) => 2,
        (false, false) => 3,
    })
}

/// 任务 → 时间块：显式 start 带时刻优先；否则带时刻的 due 向截止收拢
/// （起点 = due − 时长）；两者都无时刻 → None（属月/周日格，不进时间轴）。
pub fn task_time_block(task: &TodoTaskListItem) -> Option<TaskTimeBlock> {
    let duration_min = task
        .duration_minutes
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_BLOCK_MINUTES);
    let start_ms = if has_time_part(task.start_date) {
        task.start_date?
    } else if has_time_part(task.due_date) {
        task.due_date? - duration_min * 60_000
    } else {
        return None;
    };
    Some(TaskTimeBlock {
        task_id: task.id,
        title: task.title.clone(),
        start_ms,
        duration_min,
        done: task.done != 0,
        day_start_ms: day_start(start_ms),
    })
}

/// 提醒相对档（详情与右键菜单同口径）：结束时 / 截止当天 09:00 /
/// 截止前 1h·30m·15m；同刻去重，按「结束时优先」排序。
///
/// 结束时刻 = start 带时刻且有正时长取 start+dur，否则 due 带时刻取 due
/// （Tauri `reminderEndMs`）。
pub fn reminder_presets(
    due: Option<i64>,
    start: Option<i64>,
    duration: Option<i64>,
) -> Vec<(String, Option<String>, i64)> {
    let hm = |ms: i64| {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| dt.format("%H:%M").to_string())
            .unwrap_or_default()
    };
    let hm_on = |ms: i64, hour: u32, minute: u32| {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .and_then(|dt| {
                dt.date_naive()
                    .and_hms_opt(hour, minute, 0)
                    .and_then(|naive| Local.from_local_datetime(&naive).single())
            })
            .map(|at| at.timestamp_millis())
            .unwrap_or(ms)
    };
    let mut relative: Vec<(String, Option<String>, i64)> = Vec::new();
    if let Some(due) = due {
        let day9 = hm_on(due, 9, 0);
        relative.push(("截止当天 09:00".to_string(), Some(hm(day9)), day9));
        for (label, minutes) in [
            ("截止前 1 小时", 60i64),
            ("截止前 30 分钟", 30),
            ("截止前 15 分钟", 15),
        ] {
            let at = due - minutes * 60_000;
            relative.push((label.to_string(), Some(hm(at)), at));
        }
    }
    let end = if let Some(start) = start
        && has_time_part(Some(start))
        && let Some(minutes) = duration
        && minutes > 0
    {
        Some(start + minutes * 60_000)
    } else {
        due.filter(|due| has_time_part(Some(*due)))
    };
    if let Some(end) = end {
        relative.insert(0, ("结束时".to_string(), Some(hm(end)), end));
    }
    let mut seen: Vec<i64> = Vec::new();
    relative
        .into_iter()
        .filter(|(_, _, at)| {
            if seen.contains(at) {
                false
            } else {
                seen.push(*at);
                true
            }
        })
        .collect()
}

/// 块在某一日的渲染比例（起止 clamp 到该日 [00:00, 24:00]）：
/// 返回 (top_ratio, height_ratio)。
pub fn layout_time_block(block: &TaskTimeBlock, day_start_ms: i64) -> (f64, f64) {
    let rel_start = (block.start_ms - day_start_ms) as f64;
    let rel_end = rel_start + block.duration_min as f64 * 60_000.0;
    let top = rel_start.clamp(0.0, DAY_MS as f64);
    let bottom = rel_end.clamp(top, DAY_MS as f64);
    (top / DAY_MS as f64, (bottom - top) / DAY_MS as f64)
}

/// 块落在锚点起第几列（0 基）；面板外返回 None。
pub fn block_day_index(block: &TaskTimeBlock, anchor_ms: i64, day_count: i64) -> Option<i64> {
    if day_count <= 0 {
        return None;
    }
    let delta = block.day_start_ms - day_start(anchor_ms);
    let index = (delta as f64 / DAY_MS as f64).round() as i64;
    (0..day_count).contains(&index).then_some(index)
}

/// 同列重叠分车道：按「起点已排序」的区间贪心复用最早空闲车道，
/// 返回每块车道号（调用方取 max+1 作车道数）。
pub fn assign_lanes(intervals: &[(f64, f64)]) -> Vec<usize> {
    let mut lane_ends: Vec<f64> = Vec::new();
    let mut lanes = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        match lane_ends.iter().position(|lane_end| *lane_end <= *start) {
            Some(index) => {
                lane_ends[index] = *end;
                lanes.push(index);
            }
            None => {
                lane_ends.push(*end);
                lanes.push(lane_ends.len() - 1);
            }
        }
    }
    lanes
}

/// 纵向像素位移（正 = 向下 = 更晚）→ 吸附后的分钟增量。
pub fn snap_minutes_delta(delta_px: f64, hour_px: f64) -> i64 {
    if !delta_px.is_finite() || !hour_px.is_finite() || hour_px <= 0.0 {
        return 0;
    }
    let raw = (delta_px / hour_px) * 60.0;
    (raw / SNAP_MINUTES as f64).round() as i64 * SNAP_MINUTES
}

/// 横向像素位移 → 列偏移（吸附到整列并夹在面板边界内）。
pub fn snap_day_delta(
    delta_px: f64,
    column_width_px: f64,
    day_count: i64,
    from_day_index: i64,
) -> i64 {
    if !delta_px.is_finite()
        || !column_width_px.is_finite()
        || column_width_px <= 0.0
        || day_count <= 0
    {
        return 0;
    }
    let cols = (delta_px / column_width_px).round() as i64;
    (from_day_index + cols).clamp(0, day_count - 1) - from_day_index
}

/// 移动落点：块 + 指针像素位移 + 网格几何 → (新起点毫秒, 落点列序)。
/// 起点不早于落点列 00:00，且 起点+时长 ≤ 落点列 24:00（跨日排程由多列表达）。
#[allow(clippy::too_many_arguments)]
pub fn resolve_timeslot_move(
    block: &TaskTimeBlock,
    from_day_index: i64,
    day_count: i64,
    delta_x: f64,
    delta_y: f64,
    hour_px: f64,
    column_width_px: f64,
) -> (i64, i64) {
    let day_delta = snap_day_delta(delta_x, column_width_px, day_count, from_day_index);
    let day_index = from_day_index + day_delta;
    let Some(orig) = Local.timestamp_millis_opt(block.start_ms).single() else {
        return (block.start_ms, day_index);
    };
    let target_date = orig.date_naive() + chrono::Duration::days(day_delta);
    let minutes =
        orig.hour() as i64 * 60 + orig.minute() as i64 + snap_minutes_delta(delta_y, hour_px);
    let midnight = Local
        .from_local_datetime(&target_date.and_hms_opt(0, 0, 0).unwrap_or_default())
        .single()
        .map(|value| value.timestamp_millis())
        .unwrap_or_else(|| day_start(block.start_ms + day_delta * DAY_MS));
    let latest = midnight + DAY_MS - block.duration_min * 60_000;
    let start = (midnight + minutes * 60_000).clamp(midnight, latest.max(midnight));
    (start, day_index)
}

/// 改时长：只改长度、起点不动；吸附并夹到 [15, 1440] 分钟。
pub fn resolve_timeslot_resize(duration_min: i64, delta_px: f64, hour_px: f64) -> i64 {
    (duration_min + snap_minutes_delta(delta_px, hour_px)).clamp(MIN_SLOT_MINUTES, MAX_SLOT_MINUTES)
}

/// 拖拽结果 → 写库字段（None = 无变化）。
///
/// 落库口径（与 React timeslotDropPatch 一致）：
/// - 显式排程（start 带时刻）：写 start_date；
/// - 截止倒推块（due 带时刻）：只写 due_date（= 起点+时长），**不种 start**；
/// - 时长变化一律写 duration_minutes。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimeslotPatch {
    pub start_date: Option<i64>,
    pub due_date: Option<i64>,
    pub duration_minutes: Option<i64>,
}

impl TimeslotPatch {
    pub fn is_empty(&self) -> bool {
        self.start_date.is_none() && self.due_date.is_none() && self.duration_minutes.is_none()
    }
}

pub fn timeslot_patch(
    task: &TodoTaskListItem,
    next_start_ms: i64,
    next_duration_min: i64,
) -> Option<TimeslotPatch> {
    let explicit_start = has_time_part(task.start_date);
    let derived_from_due = !explicit_start && has_time_part(task.due_date);
    let duration_min = task
        .duration_minutes
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_BLOCK_MINUTES);
    let duration_changed = duration_min != next_duration_min;
    let block_start = task_time_block(task).map(|block| block.start_ms);
    let start_changed = block_start != Some(next_start_ms);

    if derived_from_due {
        if !duration_changed && !start_changed {
            return None;
        }
        return Some(TimeslotPatch {
            start_date: None,
            due_date: Some(next_start_ms + next_duration_min * 60_000),
            duration_minutes: duration_changed.then_some(next_duration_min),
        });
    }
    if !duration_changed && !start_changed {
        return None;
    }
    Some(TimeslotPatch {
        start_date: (explicit_start && start_changed).then_some(next_start_ms),
        due_date: None,
        duration_minutes: duration_changed.then_some(next_duration_min),
    })
}

// ── 重复规则摘要（18l R6，与 Tauri `shared/repeat.ts::repeatLabel` 同口径）──

/// 重复规则摘要输入（字段名与 `TodoTask` 同口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RepeatLabelInput {
    pub mode: i32,
    pub after: i64,
    pub weekdays: i32,
    /// 0 = 永不，1 = 截止日期，2 = 次数。
    pub end_type: i32,
    /// end_type=1 时是本地毫秒时间戳，=2 时是剩余次数。
    pub end_param: i64,
    pub from_done: i32,
    /// 0 = 按日号，1 = 第 N 个星期 X（仅月档）。
    pub month_mode: i32,
    pub nth_week: i32,
}

/// 星期掩码 → 「一三五」短标签（bit0 = 周一 … bit6 = 周日）。
pub fn weekday_mask_label(mask: i32) -> String {
    let names = ["一", "二", "三", "四", "五", "六", "日"];
    let mut out = String::new();
    for (bit, name) in names.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            out.push_str(name);
        }
    }
    out
}

/// 月序数标签：1..=5 → 「第 N 个」，6 → 「最后一个」。
pub fn nth_week_label(nth: i32) -> Option<&'static str> {
    match nth {
        1 => Some("第 1 个"),
        2 => Some("第 2 个"),
        3 => Some("第 3 个"),
        4 => Some("第 4 个"),
        5 => Some("第 5 个"),
        6 => Some("最后一个"),
        _ => None,
    }
}

/// 重复规则中文摘要：属性行 / 新建表单 / 预览共用。
pub fn repeat_label(input: RepeatLabelInput) -> String {
    let n = input.after.max(1);
    let base = match input.mode {
        1 => {
            if n == 1 {
                "每天".to_string()
            } else {
                format!("每 {n} 天")
            }
        }
        2 => {
            let days = weekday_mask_label(input.weekdays);
            if days.is_empty() {
                if n == 1 {
                    "每周".into()
                } else {
                    format!("每 {n} 周")
                }
            } else if n == 1 {
                format!("每周{days}")
            } else {
                format!("每 {n} 周{days}")
            }
        }
        3 => {
            let nth_on = input.month_mode == 1;
            let nth = nth_week_label(input.nth_week);
            let weekday = if input.weekdays.count_ones() == 1 {
                weekday_mask_label(input.weekdays)
            } else {
                String::new()
            };
            match (nth_on, nth, weekday.is_empty()) {
                (true, Some(nth), false) => {
                    if n == 1 {
                        format!("每月{nth}周{weekday}")
                    } else {
                        format!("每 {n} 个月{nth}周{weekday}")
                    }
                }
                _ => {
                    if n == 1 {
                        "每月".into()
                    } else {
                        format!("每 {n} 个月")
                    }
                }
            }
        }
        4 => {
            if n == 1 {
                "每年".to_string()
            } else {
                format!("每 {n} 年")
            }
        }
        _ => return "不重复".to_string(),
    };

    let mut suffix: Vec<String> = Vec::new();
    if input.from_done != 0 {
        suffix.push("按完成日".into());
    }
    if input.end_type == 2 && input.end_param > 0 {
        suffix.push(format!("剩 {} 次", input.end_param));
    }
    if input.end_type == 1 && input.end_param > 0 {
        let date = chrono::Local
            .timestamp_millis_opt(input.end_param)
            .single()
            .map(|dt| dt.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        if !date.is_empty() {
            suffix.push(format!("至 {date}"));
        }
    }
    if suffix.is_empty() {
        base
    } else {
        format!("{base}（{}）", suffix.join("，"))
    }
}

/// 毫秒 →「M月D日（周X）」中文短日期（Tauri `repeat.ts::formatCnDate` 同口径）。
pub fn format_cn_date(ms: i64) -> String {
    let Some(dt) = Local.timestamp_millis_opt(ms).single() else {
        return String::new();
    };
    const WEEKDAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
    let weekday = WEEKDAYS[dt.weekday().num_days_from_monday() as usize];
    format!("{}月{}日（周{}）", dt.month(), dt.day(), weekday)
}

/// 重复规则「下次 M月D日（周X）」预览（Tauri `nextRepeatLabel` 同口径）。
///
/// 锚点语义与完成引擎一致：`from_done = 0` 按原截止锚点快进到 `now` 之后
/// （节奏恒定）；`from_done != 0` 按当前时刻（不早于锚点）推进一个完整周期。
/// 无规则 / 无锚点日期 / 快进超限返回 `None`。月第 N 个星期与每周掩码直接交给
/// core `next_repeat_at_ex`，保证预览与真实完成引擎同源。
pub fn next_repeat_preview(
    input: RepeatLabelInput,
    anchor_ms: Option<i64>,
    now_ms: i64,
) -> Option<String> {
    if input.mode == 0 {
        return None;
    }
    let anchor = anchor_ms?;
    let (base, from) = if input.from_done != 0 {
        (anchor.max(now_ms), now_ms)
    } else {
        (anchor, anchor.max(now_ms))
    };
    let next = orbit_core::api::todo_api::next_repeat_at_ex(
        base,
        input.mode,
        input.after.max(1),
        input.weekdays,
        input.month_mode,
        input.nth_week,
        from,
    )?;
    let text = format_cn_date(next);
    (!text.is_empty()).then_some(text)
}

/// 提醒推迟锚点：`max(原 remind_at, now) + minutes`。
///
/// 锚点取原时间避免连续推迟雪球；但卡片可能很久后才被点击，用 now 兜底
/// 防止新时间仍在过去导致下一轮轮询立刻再响（与 Tauri `reminder-snooze.ts` 同口径）。
pub fn snooze_remind_at(remind_at: i64, minutes: i64, now_ms: i64) -> i64 {
    remind_at.max(now_ms) + minutes * 60_000
}

/// 分钟 → 短文案（480→"8h"，510→"8h30m"，45→"45m"；负值归 0m）。
///
/// 与 Tauri `shared/capacity.ts::formatMinutesShort` 同口径。
pub fn format_minutes_short(minutes: i64) -> String {
    let m = minutes.max(0);
    let h = m / 60;
    let rest = m % 60;
    if h == 0 {
        format!("{rest}m")
    } else if rest == 0 {
        format!("{h}h")
    } else {
        format!("{h}h{rest}m")
    }
}

/// 容量档位：unknown（未设预算）/ ok / tight / over。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapacityLevel {
    Unknown,
    Ok,
    Tight,
    Over,
}

/// 容量判定：≥100% 即 over（排满也有风险）；≥80% 为 tight（Tauri TIGHT_RATIO 同口径）。
pub fn capacity_status(load: i64, budget: Option<i64>) -> (CapacityLevel, i64) {
    let Some(budget) = budget.filter(|value| *value > 0) else {
        return (CapacityLevel::Unknown, 0);
    };
    if load >= budget {
        return (CapacityLevel::Over, (load - budget).max(0));
    }
    if load as f64 / budget as f64 >= 0.80 {
        (CapacityLevel::Tight, 0)
    } else {
        (CapacityLevel::Ok, 0)
    }
}

/// 回收站条目保留期文案（Tauri `trash-page.tsx::expiresLabel` 同口径）：
/// 永久档（≤0）→「删除于 YYYY-MM-DD」；有档位按剩余毫秒向上取整到天，
/// 已到期 →「即将自动清除」，否则「N 天后自动清除」。删除时刻缺失回退 `—`。
pub fn trash_expires_label(deleted_at: Option<i64>, retention_days: i64, now_ms: i64) -> String {
    let Some(deleted_at) = deleted_at else {
        return "—".to_string();
    };
    let deleted_text = crate::date_utils::format_ymd(deleted_at);
    if retention_days <= 0 {
        return format!("删除于 {deleted_text}");
    }
    let remain_days =
        ((deleted_at + retention_days * DAY_MS - now_ms) as f64 / DAY_MS as f64).ceil() as i64;
    if remain_days <= 0 {
        "即将自动清除".to_string()
    } else {
        format!("{remain_days} 天后自动清除")
    }
}

/// 连续完成卡的今日状态说明（Tauri `stats-page.tsx` 同口径）。
pub fn streak_today_hint(done_today: bool) -> &'static str {
    if done_today {
        "今天已完成 ✅"
    } else {
        "今天还没完成任何任务"
    }
}

/// 容量提示文案（双端同一措辞）：超载报超出量，未设预算只报已排量。
pub fn capacity_hint(load: i64, budget: Option<i64>) -> String {
    let load_text = format_minutes_short(load);
    let (level, over_by) = capacity_status(load, budget);
    match level {
        CapacityLevel::Unknown => format!("今日已排 {load_text}"),
        CapacityLevel::Over if over_by > 0 => {
            format!(
                "今日已排 {load_text} · 超出 {}",
                format_minutes_short(over_by)
            )
        }
        CapacityLevel::Over => format!("今日已排 {load_text} · 已排满"),
        _ => format!(
            "今日已排 {load_text} / 预算 {}",
            format_minutes_short(budget.unwrap_or(0))
        ),
    }
}

/// 容量提示的悬停说明（Tauri `today-strip.tsx` 三段 TooltipContent 同文）。
pub fn capacity_tooltip(load: i64, budget: Option<i64>) -> &'static str {
    match capacity_status(load, budget).0 {
        CapacityLevel::Over => "已超出每日容量，考虑顺延部分任务或延长预算",
        CapacityLevel::Tight => "接近每日容量上限",
        _ => "今日排程量按未完成任务的预计时长合计（未设时长不计）",
    }
}

/// 月历日格圆点/溢出计数方案：`(圆点数, 溢出文案)`。
///
/// 高密度日（20k 夹具可达单日 2000 条）若固定 4 点 + `+1996`，整行超出日格宽会
/// 被裁成 `+19` 并与相邻日叠压；按总条数降级圆点数，保证 `+N` 始终完整可读。
pub fn calendar_day_dots_plan(total: usize) -> (usize, Option<String>) {
    match total {
        0 => (0, None),
        1..=4 => (total, None),
        5..=99 => (2, Some(format!("+{}", total - 2))),
        100..=999 => (1, Some(format!("+{}", total - 1))),
        _ => (0, Some(format!("+{total}"))),
    }
}

/// 月历视图固定壳层高度（逻辑 px，最小窗 900×600 与常规窗 1280×832 共用）：
/// 标题栏 48 + 页签栏 44 + 页工具行/纸面留白 66 + 卡片头 48 + 星期行 28 +
/// 网格内边距 16 + 5 条行距 20 = 270。
pub const CALENDAR_MONTH_CHROME_H: f32 = 270.;
/// 月历网格行数（固定 6 周）。
pub const CALENDAR_MONTH_WEEKS: f32 = 6.;

/// 月历单元格高度：矮窗（最小窗 900×600）下 6 行仍要一屏放下；
/// 视口非法/过小时夹到 0，不产生负高度。
pub fn calendar_month_cell_height(viewport_height: f32) -> f32 {
    let viewport = if viewport_height.is_finite() {
        viewport_height
    } else {
        0.
    };
    ((viewport - CALENDAR_MONTH_CHROME_H) / CALENDAR_MONTH_WEEKS).max(0.)
}

/// 月历日格紧凑档：高度不足时逐级收起副行（先农历/节气，再任务圆点），
/// 避免 900×600 / 大字号下文字被行高裁成半行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarMonthCellDensity {
    /// 是否显示农历/节气副行。
    pub lunar: bool,
    /// 是否显示任务圆点行。
    pub dots: bool,
}

/// 按单元格高度与字号缩放推导月历日格紧凑档。
///
/// 依据单元格内三行内容的行盒高度：日期 18px、农历 11px（均按全局行高 1.6），
/// 圆点行 16px，行距 4px（紧凑档 2px），单元格上下内边距 2px×2，另留 2px 余量。
pub fn calendar_month_cell_density(cell_height: f32, font_scale: f32) -> CalendarMonthCellDensity {
    let height = if cell_height.is_finite() {
        cell_height.max(0.)
    } else {
        0.
    };
    let scale = if font_scale.is_finite() && font_scale > 0. {
        font_scale
    } else {
        1.
    };
    let number = 18. * 1.6 * scale;
    let lunar = 11. * 1.6 * scale;
    let pad = 4.;
    let margin = 2.;
    let gap = 4.;
    let dots_height = 16.;
    let dots = height >= number + pad + gap + dots_height + margin;
    let lunar = dots && height >= number + pad + gap + lunar + gap + dots_height + margin;
    CalendarMonthCellDensity { lunar, dots }
}

/// 年视图月历最小月块高度（逻辑 px）：标题 12px + 星期行 10px + 6 行日号
/// 各需约 15px 可读行高，再留月块间呼吸，避免矮窗下相邻周数字行叠压；
/// 取 132 使 1280×832 常规窗保持无滚动，仅在更矮（600 高）或大字号档才滚动。
pub const CALENDAR_YEAR_MIN_MONTH_H: f32 = 132.;
/// 年视图网格内固定占用：网格上下内边距 24 + 3 条行距 36。
pub const CALENDAR_YEAR_GRID_CHROME_H: f32 = 60.;
/// 年视图网格上方壳层：标题栏/页签栏/页工具行与纸面留白 158 + 卡片头 48 +
/// 网格内边距 24 + 行距 36 = 266。
pub const CALENDAR_YEAR_CHROME_H: f32 = 266.;
/// 年视图网格行数（4 行 × 3 列）。
pub const CALENDAR_YEAR_ROWS: f32 = 4.;

/// 年视图单个月块可用高度（逻辑 px）。
pub fn calendar_year_month_height(viewport_height: f32) -> f32 {
    let viewport = if viewport_height.is_finite() {
        viewport_height
    } else {
        0.
    };
    ((viewport - CALENDAR_YEAR_CHROME_H) / CALENDAR_YEAR_ROWS).max(0.)
}

/// 年视图在矮窗 / 大字号下是否需要纵向滚动：月块高度低于可读最小高度时
/// 由滚动承载，而不是把 12 个月的日号压叠在一起。
pub fn calendar_year_scrollable(viewport_height: f32, font_scale: f32) -> bool {
    let scale = if font_scale.is_finite() && font_scale > 0. {
        font_scale
    } else {
        1.
    };
    calendar_year_month_height(viewport_height) < CALENDAR_YEAR_MIN_MONTH_H * scale
}

/// 年视图滚动内容最小高度（4 个月块行 + 行距 + 上下内边距）。
pub fn calendar_year_min_grid_height(font_scale: f32) -> f32 {
    let scale = if font_scale.is_finite() && font_scale > 0. {
        font_scale
    } else {
        1.
    };
    CALENDAR_YEAR_ROWS * CALENDAR_YEAR_MIN_MONTH_H * scale + CALENDAR_YEAR_GRID_CHROME_H
}

/// 虚拟列表「目标行置顶」的滚动偏移（负值，可直接交给 `ScrollHandle::set_offset`）。
///
/// gpui-base 1.1.0 的 `VirtualListScrollHandle::scroll_to_item(..., ScrollStrategy::Top)`
/// 实际退化为「最近可见」：目标在视口下方时只把行底贴到视口底部，选中日期后的分组头
/// 会停在面板底部。这里改用行高前缀和显式计算置顶偏移，并按内容总高夹取不滚出空白；
/// `viewport_height <= 0.`（首帧尚未布局）时不提前夹取，由虚拟列表 prepaint 再按真实视口夹。
pub fn list_top_offset(row_heights: &[f32], target: usize, viewport_height: f32) -> f32 {
    let total: f32 = row_heights.iter().map(|height| height.max(0.)).sum();
    let top: f32 = row_heights
        .iter()
        .take(target.min(row_heights.len()))
        .map(|height| height.max(0.))
        .sum();
    let max = if viewport_height > 0. {
        (total - viewport_height).max(0.)
    } else {
        total
    };
    -top.min(max)
}

/// 固定行高列表键盘高亮滚动跟随：返回保持 `index` 可见后的负向滚动偏移。
///
/// `current` 为当前负向偏移（0 或负数），`row_height`/`gap`/`viewport` 为 px，
/// `count` 为总行数。高亮行在视口内时原样返回；越界时只滚到刚好露出该行，
/// 并按内容总高夹取不滚出空白（视图尚未布局时 `viewport <= 0.` 原样返回）。
pub fn keep_index_visible(
    current: f32,
    index: usize,
    count: usize,
    row_height: f32,
    gap: f32,
    viewport: f32,
) -> f32 {
    if count == 0 || row_height <= 0. || viewport <= 0. || index >= count {
        return current;
    }
    let gap = gap.max(0.);
    let pitch = row_height + gap;
    let top = index as f32 * pitch;
    let bottom = top + row_height;
    let total = count as f32 * pitch - gap;
    let max = (total - viewport).max(0.);
    let visible_top = -current;
    let next = if top < visible_top {
        -top
    } else if bottom > visible_top + viewport {
        -(bottom - viewport)
    } else {
        current
    };
    next.clamp(-max, 0.)
}

/// 表头拖拽重排：把 `dragged` 与相邻的可见项交换槽位。
///
/// `hidden` 中的项保持原槽位（跳过它们找邻居），用于表格列拖拽；
/// `direction` < 0 向左、> 0 向右；没有可见邻居时返回 `None` 且不改顺序。
pub fn swap_with_visible_neighbor<T>(
    order: &mut [T],
    dragged: &T,
    hidden: &std::collections::HashSet<T>,
    direction: isize,
) -> Option<T>
where
    T: PartialEq + Eq + std::hash::Hash + Clone,
{
    let from = order.iter().position(|item| item == dragged)?;
    let mut at = from;
    loop {
        if direction < 0 {
            at = at.checked_sub(1)?;
        } else {
            at += 1;
            if at >= order.len() {
                return None;
            }
        }
        if !hidden.contains(&order[at]) {
            break;
        }
    }
    order.swap(from, at);
    Some(order[from].clone())
}

/// 估算文本是否会在给定列宽内被截断（CJK 按 1em、ASCII 按 0.5em）。
///
/// 仅用于决定是否挂单元格 hover 提示；宁可多挂也不漏（500ms 延迟不打扰）。
pub fn text_likely_truncated(text: &str, width: f32, font_size: f32) -> bool {
    let estimate: f32 = text
        .chars()
        .map(|ch| {
            if ch.is_ascii() {
                font_size * 0.5
            } else {
                font_size
            }
        })
        .sum();
    estimate > (width - 8.).max(1.)
}

/// 时分输入清洗：只留数字，最多两位（Tauri `sanitizeTimeDigits` 同口径）。
pub fn sanitize_time_digits(raw: &str) -> String {
    raw.chars()
        .filter(|ch| ch.is_ascii_digit())
        .take(2)
        .collect()
}

/// 时分输入提交：空草稿回退 `fallback`；否则钳制到 `[0, max]`。
///
/// 与 Tauri `clampTimeUnit` 同口径：非数字串按空草稿处理，越界值钳到端点。
pub fn parse_time_unit(raw: &str, max: u32, fallback: u32) -> u32 {
    let digits = sanitize_time_digits(raw);
    if digits.is_empty() {
        return fallback.min(max);
    }
    digits.parse::<u32>().unwrap_or(0).min(max)
}

/// 时分展示：两位补零。
pub fn format_time_unit(value: u32) -> String {
    format!("{value:02}")
}

/// 乐观字段写是否触及当前视图的行集合/顺序（N2）。
///
/// 只有命中当前排序键（含手动档的 position）或搜索/筛选维度的字段才需要整表
/// 重投影；描述/进度/时长/重复档等纯展示字段可以按 id 原地 patch 行缓存，
/// 不再因一次标题描述编辑把 20k/50k 行模型与表格模型全部重建。
pub fn optimistic_patch_touches_order(
    input: &TodoTaskUpdateInput,
    keyword: &str,
    sort_key: SortKey,
) -> bool {
    let structural = input.done.is_some()
        || input.done_at.is_some()
        || input.due_date.is_some()
        || input.project_id.is_some()
        || input.is_favorite.is_some()
        || input.my_day_date.is_some()
        || input.position.is_some()
        || input.priority.is_some()
        || input.status.is_some();
    if structural {
        return true;
    }
    if input.title.is_some() && (!keyword.trim().is_empty() || sort_key == SortKey::Title) {
        return true;
    }
    input.start_date.is_some() && sort_key == SortKey::Start
}

/// 「未分组」虚拟项在可见项目序列中的插入下标。
///
/// `after` = 前驱项目 id（None = 最前）；前驱被删除/折叠不可见时回退最前，
/// 与 Tauri `orderedIds` 的 `visibleIds.indexOf(afterId)` 同口径。
pub fn ungrouped_insert_index(visible_ids: &[i64], after: Option<i64>) -> usize {
    after
        .and_then(|after| visible_ids.iter().position(|id| *id == after))
        .map(|index| index + 1)
        .unwrap_or(0)
}

/// 自动同步的下次预计时间：未开启 / 间隔非法 / 从未同步时返回 None。
pub fn next_sync_at(last_synced_at: Option<i64>, interval_min: i64, auto: bool) -> Option<i64> {
    if !auto || interval_min <= 0 {
        return None;
    }
    last_synced_at
        .filter(|at| *at > 0)
        .map(|at| at + interval_min * 60_000)
}

/// 拖拽「未分组」到目标项目后的新前驱 id。
///
/// `above = true` = 插到目标项目之上，前驱是目标的前一项（可能 None）；
/// 否则插到目标项目之下，前驱就是目标项目本身。目标不在可见序列时返回 None。
pub fn ungrouped_predecessor(
    visible_ids: &[i64],
    over_id: i64,
    above: bool,
) -> Option<Option<i64>> {
    let index = visible_ids.iter().position(|id| *id == over_id)?;
    Some(if above {
        index.checked_sub(1).map(|previous| visible_ids[previous])
    } else {
        Some(visible_ids[index])
    })
}

/// 冲突载荷是否损坏：两侧必须都能解析为 JSON 对象才允许「恢复」。
///
/// 与 Tauri `sync-conflict-section.tsx` 同口径——载荷损坏时禁用展开与恢复，
/// 只允许忽略，避免把无法校验的版本写回业务表。
pub fn conflict_payload_broken(loser: &str, winner: &str) -> bool {
    let is_object = |raw: &str| {
        matches!(
            serde_json::from_str::<serde_json::Value>(raw),
            Ok(serde_json::Value::Object(_))
        )
    };
    !is_object(loser) || !is_object(winner)
}

/// 节假日行日期标签：`YYYY-MM-DD` → `M月D日`（年份由分组头承载）。
///
/// 与 Tauri `calendar-cache-format.ts::holidayMdLabel` 逐字同口径：脏串原样返回。
pub fn holiday_md_label(date: &str) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return date.to_string();
    }
    let (Ok(month), Ok(day)) = (parts[1].parse::<u32>(), parts[2].parse::<u32>()) else {
        return date.to_string();
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return date.to_string();
    }
    format!("{month}月{day}日")
}

/// 节假日范围补写进度文案（Tauri `use-holiday-progress.ts` 逐字同口径）。
pub fn holiday_progress_label(progress: &HolidayProgress) -> String {
    match progress {
        HolidayProgress::Starting { total } => format!("准备更新 {total} 个年份…"),
        HolidayProgress::Year {
            year,
            done,
            total,
            ok,
            empty,
        } => {
            let mark = if *ok {
                if *empty { "无数据" } else { "完成" }
            } else {
                "失败"
            };
            format!("已处理 {done}/{total} 年（{year} 年 {mark}）")
        }
        HolidayProgress::Done {
            ok,
            failed,
            cancelled,
        } => {
            if *cancelled {
                return "已取消（已完成的年份保留）".to_string();
            }
            let mut parts = vec![format!("成功 {ok}")];
            if *failed > 0 {
                parts.push(format!("失败 {failed}"));
            }
            format!("更新完成：{}", parts.join(" · "))
        }
        HolidayProgress::Error { message } => message.clone(),
    }
}

/// 进度比例（0..=1）；非逐年阶段返回 None（进度区退化为不确定态）。
pub fn holiday_progress_percent(progress: &HolidayProgress) -> Option<f32> {
    match progress {
        HolidayProgress::Starting { .. } => Some(0.),
        HolidayProgress::Year { done, total, .. } => {
            if *total == 0 {
                None
            } else {
                Some((*done as f32 / *total as f32).clamp(0., 1.))
            }
        }
        HolidayProgress::Done { .. } | HolidayProgress::Error { .. } => None,
    }
}

/// Ctrl+1..9 页签直达的 0 基下标；`0` 及其它键返回 `None`（避免 u8 下溢）。
pub fn page_shortcut_index(key: &str) -> Option<usize> {
    let bytes = key.as_bytes();
    if bytes.len() != 1 || !(b'1'..=b'9').contains(&bytes[0]) {
        return None;
    }
    Some((bytes[0] - b'1') as usize)
}

/// 保存筛选器的相对截止窗口档（Tauri `DUE_WINDOW_CHOICES` 同集）。
pub const DUE_WINDOW_CHOICES: [(i32, &str); 6] = [
    (1, "1 天内到期"),
    (3, "3 天内到期"),
    (7, "7 天内到期"),
    (14, "14 天内到期"),
    (30, "30 天内到期"),
    (90, "90 天内到期"),
];

/// 相对截止窗口对应的展示文案；非标准档返回 `None`。
pub fn due_window_label(days: i32) -> Option<&'static str> {
    DUE_WINDOW_CHOICES
        .iter()
        .find(|(value, _)| *value == days)
        .map(|(_, label)| *label)
}

/// 截止区间是否倒置（左闭右开：起始 >= 结束恒无命中）。
pub fn due_range_is_inverted(from: Option<i64>, until: Option<i64>) -> bool {
    matches!((from, until), (Some(from), Some(until)) if from >= until)
}

/// 子任务树的一行（DFS 展开顺序 + 层级深度）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubtaskTreeRow {
    pub index: usize,
    pub depth: usize,
}

fn normalize_subtask_uuid(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|value| !value.is_empty())
}

/// 子任务按 `parent_uuid` 构建树并 DFS 展平（Tauri `subtask-tree.ts` 同口径）。
///
/// 容错：父缺失/已软删 → 回落顶层；父指向自身 → 回落顶层；处于环上的节点整体
/// 回落顶层（保证递归终止）；父接入环但自身不在环上的节点仍挂父下；同层保持
/// 入参顺序（详情查询已按 position 排序）。
pub fn flatten_subtask_tree(subtasks: &[TodoSubtask]) -> Vec<SubtaskTreeRow> {
    let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (i, subtask) in subtasks.iter().enumerate() {
        if let Some(uuid) = normalize_subtask_uuid(Some(subtask.uuid.as_str())) {
            index.entry(uuid).or_insert(i);
        }
    }
    let parent_of = |i: usize| -> Option<usize> {
        let up = normalize_subtask_uuid(subtasks.get(i)?.parent_uuid.as_deref())?;
        index.get(up).copied()
    };
    // 三色迭代 DFS 标定「处于环上」的节点（含自引用）。
    let mut state = vec![0u8; subtasks.len()];
    let mut cyclic = std::collections::HashSet::new();
    for start in 0..subtasks.len() {
        if state[start] != 0 {
            continue;
        }
        let mut path = Vec::new();
        let mut pos_in_path = std::collections::HashMap::new();
        let mut cur = Some(start);
        while let Some(node) = cur {
            if state[node] != 0 {
                break;
            }
            state[node] = 1;
            pos_in_path.insert(node, path.len());
            path.push(node);
            let next = parent_of(node);
            if next == Some(node) {
                cyclic.insert(node);
                cur = None;
            } else {
                cur = next;
            }
        }
        if let Some(node) = cur
            && state[node] == 1
            && let Some(&from) = pos_in_path.get(&node)
        {
            for &n in &path[from..] {
                cyclic.insert(n);
            }
        }
        for &n in &path {
            state[n] = 2;
        }
    }

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); subtasks.len()];
    let mut roots = Vec::new();
    for i in 0..subtasks.len() {
        let parent = if cyclic.contains(&i) {
            None
        } else {
            parent_of(i).filter(|parent| *parent != i)
        };
        match parent {
            Some(parent) => children[parent].push(i),
            None => roots.push(i),
        }
    }

    let mut out = Vec::with_capacity(subtasks.len());
    let mut stack: Vec<(usize, usize)> = roots.into_iter().rev().map(|root| (root, 0)).collect();
    while let Some((idx, depth)) = stack.pop() {
        out.push(SubtaskTreeRow { index: idx, depth });
        for &child in children[idx].iter().rev() {
            stack.push((child, depth + 1));
        }
    }
    out
}

/// 任务描述长度上限（Tauri `maxLength=5000` 同口径，按字符计）。
pub const DESCRIPTION_MAX_CHARS: usize = 5000;

/// 任务标题长度上限（Tauri 新建抽屉 `maxLength=200` 同口径）。
pub const TASK_TITLE_MAX_CHARS: usize = 200;

/// 项目名称长度上限（Tauri 编辑项目 `maxLength=50` 同口径）。
pub const PROJECT_TITLE_MAX_CHARS: usize = 50;

/// 按字符数截断文本（超出上限保留前 `max` 个字符）。
pub fn clamp_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max).collect()
}

/// 按字符数截断描述（超出上限时保留前 5000 个字符）。
pub fn clamp_description(text: &str) -> String {
    clamp_chars(text, DESCRIPTION_MAX_CHARS)
}

// ── 详情描述悬浮预览（Tauri `DescriptionPreviewHover` 同口径）──

/// 悬浮预览是否应弹出：设置开启、非编辑态且展示区内容确实溢出限高。
pub fn desc_preview_allowed(enabled: bool, editing: bool, overflow: bool) -> bool {
    enabled && !editing && overflow
}

/// 悬浮预览浮层的窗口内布局：优先落在描述区左侧 8px 处（详情面板贴右缘，
/// Tauri Popover 的 `side="right"` 在 GPUI 侧对应向左翻转），下缘越界时上移，
/// 高度封顶视口 60%。
///
/// 返回 `(left, top, width, max_height)`（单位 px）。
pub fn desc_preview_layout(
    desc_x: f32,
    desc_y: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> (f32, f32, f32, f32) {
    const GAP: f32 = 8.;
    const MARGIN: f32 = 12.;
    let avail = desc_x - GAP - MARGIN;
    let width = avail
        .clamp(160., 420.)
        .min((viewport_w - 2. * MARGIN).max(160.));
    let left = (desc_x - GAP - width).max(MARGIN);
    let max_height = (viewport_h * 0.6).max(120.);
    let top_max = (viewport_h - MARGIN - max_height).max(MARGIN);
    let top = desc_y.clamp(MARGIN, top_max);
    (left, top, width, max_height)
}

// ── 详情预览块属性卡布局（窄单列 / 宽双列）──

/// 属性卡切换双列的最小面板宽度（px）。
///
/// 面板 480 时：正文左右各 16、属性卡左右各 8 → 行宽 432；扣掉两列间距 16
/// 后每列 208，再减行内边距 6×2、图标 14 + 间距 8 + 标签（最长「完成时间」48）
/// + 间距 8，值区仍有约 118px，可完整容纳「2026-12-28 09:00」而不截断。
pub const DETAIL_PROPERTIES_WIDE_MIN: f32 = 480.;

/// 预览块宽度是否足以把属性卡排成双列。
pub fn detail_properties_wide(panel_width: f32) -> bool {
    panel_width >= DETAIL_PROPERTIES_WIDE_MIN
}

// ── 持续提醒默认间隔（Tauri `shared/constant-interval.ts` 同口径）──

/// 默认持续提醒间隔（5 分钟，与 core `DEFAULT_CONSTANT_INTERVAL_MS` 一致）。
pub const DEFAULT_CONSTANT_INTERVAL_MS: i64 = 5 * 60_000;
/// 间隔下限（1 分钟）。
pub const MIN_CONSTANT_INTERVAL_MS: i64 = 60_000;
/// 间隔上限（24 小时）。
pub const MAX_CONSTANT_INTERVAL_MS: i64 = 24 * 60 * 60_000;

/// 归一持续提醒间隔：非正 → 默认 5 分钟；越界钳到 [1 分钟, 24 小时]。
pub fn normalize_constant_interval_ms(ms: i64) -> i64 {
    if ms <= 0 {
        DEFAULT_CONSTANT_INTERVAL_MS
    } else {
        ms.clamp(MIN_CONSTANT_INTERVAL_MS, MAX_CONSTANT_INTERVAL_MS)
    }
}

/// 默认间隔（毫秒）→ 分钟档位（1..=1440）；抽屉初始化/设置变更同步共用。
pub fn default_constant_interval_min(ms: i64) -> i64 {
    (normalize_constant_interval_ms(ms) / 60_000).clamp(1, 1440)
}

// ── DEV 测试数据确认文案（Tauri `test-data-confirm.ts` 同口径）──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevSeedAction {
    Seed,
    Clear,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevSeedConfirmCopy {
    pub title: String,
    pub description: String,
    pub confirm_label: &'static str,
}

/// 千分位十进制计数（300 / 1,200 / 5,000；负数保留符号）。
pub fn format_count(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    let first = digits.len() % 3;
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && index >= first && (index - first).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// 生成/清除示例数据的两步确认文案（1 = 说明范围，2 = 再次确认）。
pub fn dev_seed_confirm_copy(action: DevSeedAction, step: u8, tasks: i64) -> DevSeedConfirmCopy {
    let is_seed = action == DevSeedAction::Seed;
    let verb = if is_seed { "生成" } else { "清除" };
    let count = format_count(tasks);
    if step <= 1 {
        DevSeedConfirmCopy {
            title: format!("{verb}示例数据（第 1 步 / 共 2 步）"),
            description: if is_seed {
                format!(
                    "将写入约 {count} 条示例任务，以及按固定比例派生的子任务、提醒、评论、标签关联与任务关联；生成前会先清掉上一批示例数据，手工数据不受影响。"
                )
            } else {
                "将删除库中 uuid 以 dev-seed- 开头的全部示例行（项目、标签、任务、子任务、提醒、评论、关联），手工数据不受影响。".to_string()
            },
            confirm_label: "继续",
        }
    } else {
        DevSeedConfirmCopy {
            title: format!("再次确认{verb}（第 2 步 / 共 2 步）"),
            description: if is_seed {
                format!(
                    "再确认一次：本次会先删掉上一批示例数据，再写入 {count} 条任务；写入后可在本页用「清除示例数据」撤销。"
                )
            } else {
                "再确认一次：删除是物理删除、不可撤销，确认后需重新生成才能恢复示例数据。"
                    .to_string()
            },
            confirm_label: if is_seed {
                "确认生成"
            } else {
                "确认清除"
            },
        }
    }
}

// ── 活动历史文案（Tauri `shared/activity-format.ts::describeActivity` 同口径）──

fn activity_action_label(action: &str) -> &str {
    match action {
        "create" => "创建了任务",
        "update" => "更新",
        "complete" => "标记为完成",
        "uncomplete" => "恢复为未完成",
        "delete" => "移入回收站",
        "restore" => "从回收站恢复",
        "label_add" => "添加标签",
        "label_remove" => "移除标签",
        "subtask_add" => "添加子任务",
        "subtask_delete" => "删除子任务",
        "subtask_done" => "完成子任务",
        "subtask_undone" => "取消完成子任务",
        "subtask_rename" => "子任务改名",
        "subtask_promote" => "子任务转为独立任务",
        "comment_add" => "添加评论",
        "comment_delete" => "删除评论",
        "link_add" => "添加关联任务",
        "link_remove" => "移除关联任务",
        "reminder_add" => "添加提醒",
        "reminder_delete" => "移除提醒",
        "attachment_add" => "添加附件",
        "attachment_delete" => "移除附件",
        "repeat_rollover" => "已滚动下一周期",
        other => other,
    }
}

fn is_activity_target_action(action: &str) -> bool {
    matches!(
        action,
        "subtask_add"
            | "subtask_delete"
            | "subtask_done"
            | "subtask_undone"
            | "subtask_rename"
            | "subtask_promote"
            | "comment_add"
            | "comment_delete"
            | "link_add"
            | "link_remove"
            | "reminder_add"
            | "reminder_delete"
            | "attachment_add"
            | "attachment_delete"
            | "repeat_rollover"
    )
}

fn activity_field_label(field: &str) -> String {
    match field {
        "title" => "标题",
        "description" => "描述",
        "project_id" => "所属项目",
        "priority" => "优先级",
        "status" => "状态",
        "done" => "完成标记",
        "done_at" => "完成时间",
        "due_date" => "截止日期",
        "start_date" => "开始日期",
        "repeat_rule" => "重复规则",
        "percent_done" => "进度",
        "position" => "顺序",
        "is_favorite" => "收藏",
        "my_day_date" => "我的一天",
        other => return other.to_string(),
    }
    .to_string()
}

fn activity_value_text(value: &serde_json::Value) -> String {
    value
        .as_str()
        .map(ToString::to_string)
        .unwrap_or_else(|| value.to_string())
}

fn activity_value_label(field: &str, value: &serde_json::Value) -> String {
    if value.is_null() {
        return "无".to_string();
    }
    match field {
        "priority" => value
            .as_i64()
            .and_then(|level| {
                (0..=5)
                    .contains(&level)
                    .then(|| crate::state::PRIORITY_LABELS[level as usize].to_string())
            })
            .unwrap_or_else(|| activity_value_text(value)),
        "status" => match value.as_str() {
            Some("pending") => "待办".to_string(),
            Some("doing") => "进行中".to_string(),
            Some("done") => "已完成".to_string(),
            _ => activity_value_text(value),
        },
        "done" => {
            if value.as_i64() == Some(1) {
                "已完成".to_string()
            } else {
                "未完成".to_string()
            }
        }
        "is_favorite" => {
            if value.as_i64() == Some(1) {
                "是".to_string()
            } else {
                "否".to_string()
            }
        }
        "repeat_rule" => {
            let Some(obj) = value.as_object() else {
                return activity_value_text(value);
            };
            let int = |key: &str| {
                obj.get(key)
                    .and_then(serde_json::Value::as_i64)
                    .unwrap_or(0)
            };
            repeat_label(RepeatLabelInput {
                mode: int("mode") as i32,
                after: int("after"),
                weekdays: int("weekdays") as i32,
                end_type: int("end_type") as i32,
                end_param: int("end_param"),
                from_done: int("from_done") as i32,
                month_mode: int("month_mode") as i32,
                nth_week: int("nth_week") as i32,
            })
        }
        "percent_done" => format!("{}%", activity_value_text(value)),
        "position" => "已调整".to_string(),
        _ => {
            let text = activity_value_text(value);
            let mut chars = text.chars();
            let head: String = chars.by_ref().take(30).collect();
            if chars.next().is_some() {
                format!("{head}…")
            } else {
                head
            }
        }
    }
}

/// 活动历史行文案：动作 + 标签/对象名 + 字段前后值（未知动作/损坏 JSON 回退）。
pub fn describe_activity(action: &str, detail: &str) -> String {
    let base = activity_action_label(action);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(detail) else {
        return base.to_string();
    };
    if matches!(action, "label_add" | "label_remove") {
        if let Some(label) = value
            .get("label")
            .and_then(serde_json::Value::as_str)
            .filter(|label| !label.is_empty())
        {
            return format!("{base}「{label}」");
        }
        return base.to_string();
    }
    if is_activity_target_action(action) {
        if let Some(target) = value
            .get("target")
            .and_then(serde_json::Value::as_str)
            .filter(|target| !target.is_empty())
        {
            return format!("{base}「{target}」");
        }
        return base.to_string();
    }
    if action != "update" {
        return base.to_string();
    }
    if let Some(changes) = value
        .get("changes")
        .and_then(serde_json::Value::as_array)
        .filter(|changes| !changes.is_empty())
    {
        let parts: Vec<String> = changes
            .iter()
            .map(|change| {
                let field = change
                    .get("field")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let name = activity_field_label(field);
                let from = activity_value_label(
                    field,
                    change.get("from").unwrap_or(&serde_json::Value::Null),
                );
                let to = activity_value_label(
                    field,
                    change.get("to").unwrap_or(&serde_json::Value::Null),
                );
                format!("{name}：{from} → {to}")
            })
            .collect();
        return format!("{base}（{}）", parts.join("、"));
    }
    if let Some(fields) = value
        .get("fields")
        .and_then(serde_json::Value::as_array)
        .filter(|fields| !fields.is_empty())
    {
        let names: Vec<String> = fields
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(activity_field_label)
            .collect();
        if !names.is_empty() {
            return format!("{base}（{}）", names.join("、"));
        }
    }
    base.to_string()
}

/// 字体家族下拉选项与当前选中下标（设置页外观分区）。
///
/// 首项恒为 `None`（系统默认）；其后为去重、按名称排序的已安装字体。
/// 当前设置若不在已安装列表中（例如从其他设备同步而来），插到首项之后并选中，
/// 避免把已生效的字体误显示成「系统默认」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamilyChoices {
    pub choices: Vec<Option<String>>,
    pub selected: usize,
}

/// 构造字体家族下拉数据：`installed` 来自平台文本系统的已安装字体族。
pub fn font_family_choices(current: Option<&str>, installed: &[String]) -> FontFamilyChoices {
    let current = current.map(str::trim).filter(|name| !name.is_empty());
    let mut families: Vec<String> = Vec::new();
    for name in installed {
        let name = name.trim();
        if name.is_empty() || families.iter().any(|seen| seen.eq_ignore_ascii_case(name)) {
            continue;
        }
        families.push(name.to_string());
    }
    families.sort_by_cached_key(|name| name.to_lowercase());
    let selected = match current {
        None => 0,
        Some(current) => match families
            .iter()
            .position(|name| name.eq_ignore_ascii_case(current))
        {
            Some(index) => index + 1,
            None => {
                families.insert(0, current.to_string());
                1
            }
        },
    };
    let mut choices = Vec::with_capacity(families.len() + 1);
    choices.push(None);
    choices.extend(families.into_iter().map(Some));
    FontFamilyChoices { choices, selected }
}
