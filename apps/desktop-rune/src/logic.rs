//! 列表纯逻辑：快捷视图过滤、逾期分组、完成日分组、日期/时长格式化。
//!
//! 与 GPUI `logic.rs` 同语义，但不复刻引擎规则：重复任务完成产生的派生行由
//! core 负责，这里只对已装载行做视图排序/分桶。纯函数，可在无头测试注入固定
//! 时间戳（`today_zero`）验证跨日边界。

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Local, NaiveDate, TimeZone, Timelike};
use orbit_core::models::business::TodoTaskListItem;

use crate::state::QuickView;

/// 模糊子序列匹配结果：评分 + 标签命中字节区间（用于命令面板高亮）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: i32,
    pub label_ranges: Vec<std::ops::Range<usize>>,
}

/// 大小写不敏感子序列匹配（字符级；返回评分与原文命中字节区间）。
fn match_subsequence(needle: &[char], text: &str) -> Option<(i32, Vec<std::ops::Range<usize>>)> {
    if needle.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut chars: Vec<(usize, usize, char)> = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let end = iter.peek().map(|(next, _)| *next).unwrap_or(text.len());
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        chars.push((start, end, lower));
    }
    let mut matched = 0usize;
    let mut score = 0i32;
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    let mut previous: Option<usize> = None;
    let mut first: Option<usize> = None;
    for (index, (start, end, ch)) in chars.iter().enumerate() {
        if needle.get(matched) != Some(ch) {
            continue;
        }
        if matched == 0 {
            first = Some(index);
        }
        let mut gain = 10;
        let boundary = index == 0
            || chars.get(index - 1).is_some_and(|(_, _, prev)| {
                prev.is_whitespace() || matches!(prev, '_' | '-' | '/')
            });
        if boundary {
            gain += 22;
        }
        if previous == Some(index.wrapping_sub(1)) && index > 0 {
            gain += 18;
        }
        score += gain;
        if let Some(last) = ranges.last_mut()
            && last.end == *start
        {
            last.end = *end;
        } else {
            ranges.push(*start..*end);
        }
        matched += 1;
        previous = Some(index);
        if matched == needle.len() {
            break;
        }
    }
    if matched != needle.len() {
        return None;
    }
    if first == Some(0) {
        score += 40;
    }
    if matched == chars.len() {
        score += 30;
    }
    if let (Some(first), Some(last)) = (first, previous) {
        let span = last - first + 1;
        score -= ((span.saturating_sub(matched)) as i32).min(20) * 2;
    }
    Some((score, ranges))
}

/// 命令面板模糊匹配：对命令名 + 英文/别名关键词做子序列匹配；标签命中优先于仅关键词命中。
pub fn fuzzy_match(needle: &str, label: &str, keywords: &str) -> Option<FuzzyMatch> {
    let needle: Vec<char> = needle.trim().chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return Some(FuzzyMatch {
            score: 0,
            label_ranges: Vec::new(),
        });
    }
    if let Some((score, label_ranges)) = match_subsequence(&needle, label) {
        return Some(FuzzyMatch {
            score: 1000 + score,
            label_ranges,
        });
    }
    match_subsequence(&needle, keywords).map(|(score, _)| FuzzyMatch {
        score: 400 + score,
        label_ranges: Vec::new(),
    })
}

/// 标签反查索引：标签 id → 升序任务行下标（按任务顺序单遍构建，候选保持原序）。
/// 供列表标签筛选 O(K) 候选裁剪，避免每次筛选全表查 `task_label_index`。
pub fn build_label_task_index(
    task_ids: &[i64],
    task_label_index: &HashMap<i64, Vec<i64>>,
) -> HashMap<i64, Vec<usize>> {
    let mut out: HashMap<i64, Vec<usize>> = HashMap::new();
    for (idx, task_id) in task_ids.iter().enumerate() {
        let Some(labels) = task_label_index.get(task_id) else {
            continue;
        };
        for &label in labels {
            out.entry(label).or_default().push(idx);
        }
    }
    out
}

pub const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "立即处理"];

/// 连续完成卡的今日状态说明（与 GPUI `streak_today_hint` 同口径）。
pub fn streak_today_hint(done_today: bool) -> &'static str {
    if done_today {
        "今天已完成 ✅"
    } else {
        "今天还没完成任何任务"
    }
}

/// 关键词命中区间（字节区间，大小写不敏感；不重叠、按出现顺序）。
/// 与 GPUI `logic::highlight_ranges` 同口径：逐字符折叠小写后匹配 needle，
/// 兼容多字节小写展开，输出可直接喂给 `text(...).spans(...)`。
pub fn highlight_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let needle: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let mut chars: Vec<(usize, usize, Vec<char>)> = Vec::new();
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let end = iter.peek().map(|(next, _)| *next).unwrap_or(text.len());
        chars.push((start, end, ch.to_lowercase().collect()));
    }
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let mut cursor = index;
        let mut matched = 0;
        while cursor < chars.len() && matched < needle.len() {
            let lower = &chars[cursor].2;
            if needle[matched..].starts_with(lower.as_slice()) {
                matched += lower.len();
                cursor += 1;
            } else {
                break;
            }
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

/// 单测 `contains_ci` 逐字符校验当前 Rust Unicode 表，保证快路径与回退路径完全等价。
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

/// 视图侧瘦行（渲染与测试共用；不直接持有 core 类型）。
#[derive(Clone, Debug)]
pub struct TaskRef {
    /// 在 `Snapshot.tasks` 中的下标（视图取整行数据用）。
    pub idx: usize,
    /// 在 `State::task_refs`（预过滤后）中的下标（`ListRow::Task` 的索引域）。
    pub row_idx: usize,
    pub id: i64,
    /// 共享标题（`Arc<str>`）：50k 行重建只做引用计数，不复制字符串。
    pub title: std::sync::Arc<str>,
    /// 小写标题（`Arc<str>`）：搜索过滤与「按标题」排序直接比较，避免 50k 行
    /// 每次重建逐行 `to_lowercase`（每次比较分配两个 String）。
    /// `None` = 原标题已是小写（中文/数字标题无需另存副本），匹配时直接用 `title`。
    pub title_lower: Option<std::sync::Arc<str>>,
    pub done: bool,
    pub due: Option<i64>,
    /// 截止文案（今天/明天/M月D日/周X），按快照重建日的「今日」预计算。
    pub due_text: std::sync::Arc<str>,
    pub start: Option<i64>,
    pub done_at: Option<i64>,
    pub my_day: Option<i64>,
    /// 是否「我的一天 = 今天」（按快照重建日预计算，行内不再取 chrono）。
    pub my_day_today: bool,
    pub project: Option<i64>,
    pub priority: i32,
    pub favorite: bool,
    pub position: f64,
    pub duration_minutes: Option<i64>,
    pub status: std::sync::Arc<str>,
    pub created_at: i64,
    pub updated_at: i64,
    pub percent_done: f64,
    pub repeat_mode: i32,
    /// 是否有描述（避免为行内图标克隆整段文本）。
    pub has_description: bool,
}

impl TaskRef {
    /// 小写标题视图（`None` 时标题本身已是小写，直接借用）。
    pub fn title_lower(&self) -> &str {
        self.title_lower.as_deref().unwrap_or(&self.title)
    }

    pub fn from_item(idx: usize, task: &TodoTaskListItem) -> Self {
        let title_lower = task.title.to_lowercase();
        Self {
            idx,
            row_idx: idx,
            id: task.id,
            title: std::sync::Arc::from(task.title.as_str()),
            title_lower: (title_lower != task.title)
                .then(|| std::sync::Arc::from(title_lower.as_str())),
            done: task.done != 0,
            due: task.due_date,
            due_text: std::sync::Arc::from(""),
            start: task.start_date,
            done_at: task.done_at,
            my_day: task.my_day_date,
            my_day_today: false,
            project: task.project_id,
            priority: task.priority,
            favorite: task.is_favorite != 0,
            position: task.position,
            duration_minutes: task.duration_minutes,
            status: std::sync::Arc::from(task.status.as_str()),
            created_at: task.created_at,
            updated_at: task.updated_at,
            percent_done: task.percent_done,
            repeat_mode: task.repeat_mode,
            has_description: task
                .description
                .as_deref()
                .is_some_and(|text| !text.trim().is_empty()),
        }
    }
}

/// 从快照任务表构建基线行：相同状态 / 截止文案共享同一 `Arc<str>`（20k 行仅
/// ~数百次小字符串分配，避免逐行独立 `Arc` 堆头与重复文本占用常驻内存）。
pub fn build_task_refs(tasks: &[TodoTaskListItem], today: i64, now: i64) -> Vec<TaskRef> {
    use std::collections::HashMap;
    let mut status_intern: HashMap<&str, std::sync::Arc<str>> = HashMap::new();
    let mut due_intern: HashMap<String, std::sync::Arc<str>> = HashMap::new();
    tasks
        .iter()
        .enumerate()
        .map(|(index, task)| {
            let mut item = TaskRef::from_item(index, task);
            item.status = status_intern
                .entry(task.status.as_str())
                .or_insert_with(|| std::sync::Arc::from(task.status.as_str()))
                .clone();
            let (label, _) = due_label(item.due, today, now);
            item.due_text = due_intern
                .entry(label)
                .or_insert_with_key(|label| std::sync::Arc::from(label.as_str()))
                .clone();
            item.my_day_today = item.my_day == Some(today);
            item
        })
        .collect()
}

/// 单行增量刷新已有 `TaskRef`（与 [`build_task_refs`] 同口径；标题/状态/截止
/// 未变时复用既有 `Arc`，文本字段不变即零分配，本地写后不再整表重建基线行）。
pub fn refresh_task_ref(
    slot: &mut TaskRef,
    idx: usize,
    task: &TodoTaskListItem,
    today: i64,
    now: i64,
) {
    slot.idx = idx;
    slot.row_idx = idx;
    if slot.title.as_ref() != task.title {
        let lower = task.title.to_lowercase();
        slot.title = std::sync::Arc::from(task.title.as_str());
        slot.title_lower = (lower != task.title).then(|| std::sync::Arc::from(lower.as_str()));
    }
    slot.done = task.done != 0;
    if slot.due != task.due_date {
        slot.due = task.due_date;
        let (label, _) = due_label(task.due_date, today, now);
        slot.due_text = std::sync::Arc::from(label.as_str());
    }
    slot.start = task.start_date;
    slot.done_at = task.done_at;
    slot.my_day = task.my_day_date;
    slot.my_day_today = slot.my_day == Some(today);
    slot.project = task.project_id;
    slot.priority = task.priority;
    slot.favorite = task.is_favorite != 0;
    slot.position = task.position;
    slot.duration_minutes = task.duration_minutes;
    if slot.status.as_ref() != task.status {
        slot.status = std::sync::Arc::from(task.status.as_str());
    }
    slot.created_at = task.created_at;
    slot.updated_at = task.updated_at;
    slot.percent_done = task.percent_done;
    slot.repeat_mode = task.repeat_mode;
    slot.has_description = task
        .description
        .as_deref()
        .is_some_and(|text| !text.trim().is_empty());
}

/// 关键词命中描述的 `TaskRef.idx` 集合（空关键词返回空表）。
///
/// 描述原文只留在快照 `Snapshot.tasks` 里，`TaskRef` 不再存小写描述副本；
/// 仅在有搜索词时按需折叠比较，由 `rebuild_rows` 一次算好传入 `build_rows`。
pub fn description_keyword_hits(
    tasks: &[TodoTaskListItem],
    keyword: &str,
) -> std::collections::HashSet<usize> {
    let keyword = keyword.trim().to_lowercase();
    if keyword.is_empty() {
        return std::collections::HashSet::new();
    }
    tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| {
            task.description
                .as_deref()
                .is_some_and(|description| description.to_lowercase().contains(&keyword))
        })
        .map(|(index, _)| index)
        .collect()
}

/// 状态位集映射：done 兼容 `done=1` 与 `status='done'`；`doing` 单独成档，
/// 未知 status 回落待办（与 core `status_in` 的派生谓词同口径）。
pub fn status_bit(task: &TaskRef) -> u8 {
    if task.done || task.status.as_ref() == "done" {
        4
    } else if task.status.as_ref() == "doing" {
        2
    } else {
        1
    }
}

/// 定时同步间隔档位（分钟：10/30/60/120/360）：存量非档位值映射最近档。
pub fn sync_interval_index(minutes: i64) -> usize {
    const STEPS: [i64; 5] = [10, 30, 60, 120, 360];
    STEPS
        .iter()
        .position(|step| *step >= minutes.max(0))
        .unwrap_or(STEPS.len() - 1)
}

/// 默认每日容量预算（8 小时工作日；与 Tauri `DEFAULT_CAPACITY_MINUTES` 同值）。
pub const DEFAULT_CAPACITY_MINUTES: i64 = 480;

/// 每日容量预算输入：空/非法/非正 = 未设；上限 24 小时（1440 分钟）。
pub fn parse_capacity_budget(raw: &str) -> Option<i64> {
    raw.trim()
        .parse::<i64>()
        .ok()
        .filter(|minutes| *minutes > 0)
        .map(|minutes| minutes.min(1440))
}

/// 今日条聚合：本地日界内完成数 + 今日排程量（今日截止未完成任务的时长和）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodayLoad {
    pub done_today: usize,
    pub load_minutes: i64,
}

/// 任务计数事实（增量更新侧栏/摘要计数与今日条，不克隆任务行）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskCountFact {
    pub done: bool,
    pub done_at: Option<i64>,
    pub due: Option<i64>,
    pub my_day: Option<i64>,
    pub favorite: bool,
    pub project: Option<i64>,
    pub duration_minutes: Option<i64>,
}

impl TaskCountFact {
    pub fn of(task: &TodoTaskListItem) -> Self {
        Self {
            done: task.done != 0,
            done_at: task.done_at,
            due: task.due_date,
            my_day: task.my_day_date,
            favorite: task.is_favorite != 0,
            project: task.project_id,
            duration_minutes: task.duration_minutes,
        }
    }
}

/// 一次任务增/删/改对快照计数的差量（`old` 扣减、`new` 累加，零堆分配）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskCountDelta {
    pub done: i64,
    pub undone: i64,
    pub today: i64,
    pub week: i64,
    pub favorite: i64,
    pub myday: i64,
    pub planned: i64,
    pub ungrouped: i64,
    pub today_done: i64,
    pub today_load_minutes: i64,
    /// 被移除未完成任务的旧项目（`project_undone` 减 1；`None` = 未分组已在 ungrouped）。
    pub old_project: Option<i64>,
    /// 新增/改后未完成项目（`project_undone` 加 1）。
    pub new_project: Option<i64>,
}

fn accumulate_count_fact(
    fact: TaskCountFact,
    sign: i64,
    today_zero: i64,
    delta: &mut TaskCountDelta,
) {
    let day_end = today_zero + 86_400_000;
    if fact.done {
        delta.done += sign;
        if fact
            .done_at
            .is_some_and(|done_at| done_at >= today_zero && done_at < day_end)
        {
            delta.today_done += sign;
        }
        return;
    }
    delta.undone += sign;
    if fact.my_day == Some(today_zero) {
        delta.myday += sign;
    }
    if fact.due.is_some() {
        delta.planned += sign;
    }
    if fact.due.is_some_and(|due| due < day_end) {
        delta.today += sign;
    }
    if fact.due.is_some_and(|due| due < day_end + 6 * 86_400_000) {
        delta.week += sign;
    }
    if fact.favorite {
        delta.favorite += sign;
    }
    match fact.project {
        Some(id) if sign < 0 => delta.old_project = Some(id),
        Some(id) => delta.new_project = Some(id),
        None => delta.ungrouped += sign,
    }
    if fact
        .due
        .is_some_and(|due| due >= today_zero && due < day_end)
        && let Some(minutes) = fact.duration_minutes
        && minutes > 0
    {
        delta.today_load_minutes += sign * minutes;
    }
}

/// 任务变更差量（旧值扣减、新值累加）：O(1) 更新计数，不再整表重扫。
pub fn task_count_delta(
    old: Option<TaskCountFact>,
    new: Option<TaskCountFact>,
    today_zero: i64,
) -> TaskCountDelta {
    let mut delta = TaskCountDelta::default();
    if let Some(fact) = old {
        accumulate_count_fact(fact, -1, today_zero, &mut delta);
    }
    if let Some(fact) = new {
        accumulate_count_fact(fact, 1, today_zero, &mut delta);
    }
    delta
}

/// 今日条数据（Tauri `today-strip` 同口径）：逾期任务不计入排程量。
pub fn today_load(tasks: &[TodoTaskListItem]) -> TodayLoad {
    let day_begin = day_start(local_today_zero());
    let day_end = day_begin + 86_400_000;
    let mut done_today = 0;
    let mut load_minutes = 0;
    for task in tasks {
        if task.done != 0
            && task
                .done_at
                .is_some_and(|done_at| done_at >= day_begin && done_at < day_end)
        {
            done_today += 1;
        }
        if task.done != 0 {
            continue;
        }
        if let Some(due) = task.due_date
            && due >= day_begin
            && due < day_end
            && let Some(minutes) = task.duration_minutes
            && minutes > 0
        {
            load_minutes += minutes;
        }
    }
    TodayLoad {
        done_today,
        load_minutes,
    }
}

/// 容量档：充足 / 偏紧（≥80%）/ 超载（≥100%）/ 未设预算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapacityLevel {
    Unknown,
    Ok,
    Tight,
    Over,
}

pub fn capacity_status(load_minutes: i64, budget: Option<i64>) -> (CapacityLevel, i64) {
    let Some(budget) = budget.filter(|minutes| *minutes > 0) else {
        return (CapacityLevel::Unknown, 0);
    };
    if load_minutes >= budget {
        return (CapacityLevel::Over, (load_minutes - budget).max(0));
    }
    if load_minutes as f64 / budget as f64 >= 0.8 {
        (CapacityLevel::Tight, 0)
    } else {
        (CapacityLevel::Ok, 0)
    }
}

/// 分钟 → 短文案（480→"8h"，510→"8h30m"，45→"45m"；负值归 0m）。
pub fn format_minutes_short(minutes: i64) -> String {
    let total = minutes.max(0);
    let hours = total / 60;
    let rest = total % 60;
    if hours == 0 {
        format!("{rest}m")
    } else if rest == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h{rest}m")
    }
}

/// 访问器：容量提示文案（与 Tauri `capacityHint` 同一措辞）。
pub fn capacity_hint(load_minutes: i64, budget: Option<i64>) -> String {
    let load = format_minutes_short(load_minutes);
    match capacity_status(load_minutes, budget) {
        (CapacityLevel::Unknown, _) => format!("今日已排 {load}"),
        (CapacityLevel::Over, over_by) if over_by > 0 => {
            format!("今日已排 {load} · 超出 {}", format_minutes_short(over_by))
        }
        (CapacityLevel::Over, _) => format!("今日已排 {load} · 已排满"),
        _ => format!(
            "今日已排 {load} / 预算 {}",
            format_minutes_short(budget.unwrap_or(0))
        ),
    }
}

/// 批量移动到项目的尾序位置（对齐 Tauri `batchMoveToProject` 的 `midpoint` 推进）：
/// 以目标项目现有任务（排除被移动集合）最大 position 为游标起点，逐条取
/// `(cursor + 100000) / 2`，保证严格递增且不撞现有行；`ids` 顺序即目标尾序。
pub fn plan_batch_project_positions(
    ids: &[i64],
    target_project: Option<i64>,
    tasks: &[TodoTaskListItem],
) -> Vec<(i64, f64)> {
    let selected: HashSet<i64> = ids.iter().copied().collect();
    let mut cursor = tasks
        .iter()
        .filter(|task| {
            task.is_deleted == 0
                && task.project_id == target_project
                && !selected.contains(&task.id)
        })
        .map(|task| task.position)
        .fold(0.0_f64, f64::max);
    ids.iter()
        .map(|&id| {
            cursor = (cursor + 100_000.0) / 2.0;
            (id, cursor)
        })
        .collect()
}

/// 保存筛选器条件（`todo_saved_filters.conditions` 的 14 个白名单键）。
///
/// 与 GPUI `logic::SavedFilterConditions` 同语义：缺键 = 不过滤；条件应用在
/// 壳层内存，core 只做键白名单校验与存取。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

/// 单任务是否命中保存筛选器（与 GPUI `matches_saved_filter` 逐条对齐）。
pub fn matches_saved_filter(
    task: &TaskRef,
    conditions: &SavedFilterConditions,
    today_zero: i64,
    task_label_ids: &[i64],
    has_reminder: bool,
    has_attachment: bool,
    has_open_subtask: bool,
) -> bool {
    if let Some(status) = &conditions.status
        && task.status.as_ref() != status.as_str()
    {
        return false;
    }
    if let Some(min) = conditions.priority_min
        && task.priority < min
    {
        return false;
    }
    if let Some(project_ids) = &conditions.project_ids
        && !project_ids.contains(&task.project.unwrap_or(-1))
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
        let Some(due) = task.due else {
            return false;
        };
        if due < today_zero || due >= today_zero + days * 86_400_000 {
            return false;
        }
    }
    if conditions.due_overdue == Some(true) {
        let Some(due) = task.due else {
            return false;
        };
        if due >= today_zero || task.done {
            return false;
        }
    }
    if conditions.favorite_only == Some(true) && !task.favorite {
        return false;
    }
    if let Some(from) = conditions.due_from
        && task.due.is_none_or(|due| due < from)
    {
        return false;
    }
    if let Some(until) = conditions.due_until
        && task.due.is_none_or(|due| due >= until)
    {
        return false;
    }
    if let Some(from) = conditions.created_from
        && task.created_at < from
    {
        return false;
    }
    if let Some(from) = conditions.done_from
        && (!task.done || task.done_at.unwrap_or(0) < from)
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

/// 条件摘要（侧栏管理行副标题/详情提示）：按维度拼可读文案。
pub fn saved_filter_summary(conditions: &SavedFilterConditions) -> String {
    let mut parts = Vec::new();
    if let Some(status) = &conditions.status {
        let label = match status.as_str() {
            "pending" => "待处理",
            "doing" => "进行中",
            "done" => "已完成",
            other => other,
        };
        parts.push(format!("状态={label}"));
    }
    if conditions.due_from.is_some() || conditions.due_until.is_some() {
        parts.push("截止区间".into());
    }
    if conditions.created_from.is_some() {
        parts.push("创建时间".into());
    }
    if conditions.done_from.is_some() {
        parts.push("完成时间".into());
    }
    if let Some(value) = conditions.has_reminder {
        parts.push(if value { "有提醒" } else { "无提醒" }.into());
    }
    if let Some(value) = conditions.has_attachment {
        parts.push(if value { "有附件" } else { "无附件" }.into());
    }
    if let Some(value) = conditions.has_open_subtask {
        parts.push(
            if value {
                "有未完成子任务"
            } else {
                "无未完成子任务"
            }
            .into(),
        );
    }
    if let Some(priority) = conditions.priority_min {
        parts.push(format!("优先级≥{priority}"));
    }
    if let Some(days) = conditions.due_within_days {
        parts.push(format!("{days} 天内到期"));
    }
    if conditions.due_overdue == Some(true) {
        parts.push("仅逾期".into());
    }
    if conditions.favorite_only == Some(true) {
        parts.push("仅收藏".into());
    }
    if let Some(ids) = &conditions.project_ids
        && !ids.is_empty()
    {
        parts.push(format!("{} 个项目", ids.len()));
    }
    if let Some(ids) = &conditions.label_ids
        && !ids.is_empty()
    {
        parts.push(format!("{} 个标签", ids.len()));
    }
    if parts.is_empty() {
        "全部任务（无条件）".into()
    } else {
        parts.join(" · ")
    }
}

/// 分组头载荷（装箱存放：`ListRow` 枚举保持 16 字节，100k 行表两份（平铺/折叠）
/// 由 12.8MB 降到 3.2MB，重建与克隆也只移动枚举标签而非整块 String 头）。
#[derive(Clone, Debug)]
pub struct ListHeader {
    pub key: String,
    pub title: String,
    pub count: usize,
    pub kind: HeaderKind,
}

/// 列表行：分组头或任务行。
#[derive(Clone, Debug)]
pub enum ListRow {
    Header(Box<ListHeader>),
    Task(usize),
}

impl ListRow {
    pub fn header(
        key: impl Into<String>,
        title: impl Into<String>,
        count: usize,
        kind: HeaderKind,
    ) -> Self {
        ListRow::Header(Box::new(ListHeader {
            key: key.into(),
            title: title.into(),
            count,
            kind,
        }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderKind {
    Overdue,
    Planned,
    DoneDay,
    Plain,
}

/// 「已逾期」分组内的任务 id：扁平行里 Header 切换分组、Task 连续收集。
///
/// 列表分组头的「顺延」只用当前分组（可见过滤后）的任务，不扫整库。
pub fn overdue_group_ids(rows: &[ListRow], tasks: &[TaskRef]) -> Vec<i64> {
    let mut ids = Vec::new();
    // 逾期头是置顶段、其后没有新的分组头收尾，按 `count` 截断而不是等下一个 Header。
    let mut remaining = 0usize;
    for row in rows {
        match row {
            ListRow::Header(header) => {
                remaining = if header.kind == HeaderKind::Overdue {
                    header.count
                } else {
                    0
                };
            }
            ListRow::Task(index) if remaining > 0 => {
                ids.push(tasks[*index].id);
                remaining -= 1;
            }
            _ => {}
        }
    }
    ids
}

thread_local! {
    /// 本地日界缓存：(采样 UTC 毫秒, 当日零点)。Windows `chrono::Local::now()` + 时区
    /// 解析实测几十微秒，写路径每步都取「今天零点」会被固定开销拖慢；缓存 250ms 并在
    /// 临近当日结束前 500ms 主动失效（跨午夜精确重算，无日界漂移）。
    static TODAY_ZERO_CACHE: std::cell::Cell<(i64, i64)> = const { std::cell::Cell::new((0, 0)) };
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// 本地时区「今天零点」。
pub fn local_today_zero() -> i64 {
    let now_ms = system_now_ms();
    let cached = TODAY_ZERO_CACHE.with(|cell| cell.get());
    if cached.0 > 0 && (now_ms - cached.0).abs() < 250 && now_ms < cached.1 + 86_400_000 - 500 {
        return cached.1;
    }
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    let zero = Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis().rem_euclid(86_400_000));
    TODAY_ZERO_CACHE.with(|cell| cell.set((now_ms, zero)));
    zero
}

/// 当前本地时间毫秒戳（与前端 `Date.now()` 同口径）。
/// 任务级周回顾三步桶（与 GPUI `collect_weekly_review` 同口径）：
/// - 逾期：未完成且截止早于今天零点；
/// - 无日期：未完成且没有截止日；
/// - 停滞：未完成且超过 7 天没有更新。
#[derive(Clone, Default)]
pub struct WeeklyReviewBuckets {
    pub overdue: Vec<(i64, String)>,
    pub undated: Vec<(i64, String)>,
    pub stalled: Vec<(i64, String)>,
}

const REVIEW_STALL_DAYS: i64 = 7;

pub fn collect_weekly_review<'a>(
    tasks: impl IntoIterator<Item = &'a TodoTaskListItem>,
    now_ms: i64,
) -> WeeklyReviewBuckets {
    let today = day_start(now_ms);
    let stall_cutoff = now_ms - REVIEW_STALL_DAYS * 86_400_000;
    let mut buckets = WeeklyReviewBuckets::default();
    for task in tasks {
        if task.done != 0 || task.is_deleted != 0 {
            continue;
        }
        if task.due_date.is_some_and(|due| due < today) {
            buckets.overdue.push((task.id, task.title.clone()));
        }
        if task.due_date.is_none() {
            buckets.undated.push((task.id, task.title.clone()));
        }
        if task.updated_at < stall_cutoff {
            buckets.stalled.push((task.id, task.title.clone()));
        }
    }
    buckets
}

/// 本地 `day_offset` 天后 `hour:00` 的毫秒时间戳（周回顾顺延/排期用）。
pub fn due_at_local(day_offset: i64, hour: u32) -> i64 {
    let local = Local::now();
    let day = local.date_naive() + chrono::Duration::days(day_offset);
    day.and_hms_opt(hour, 0, 0)
        .and_then(|naive| naive.and_local_timezone(Local).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| local_today_zero() + day_offset * 86_400_000)
}

/// 下一个周一 18:00（周回顾「下周一」档）。
pub fn next_monday_due() -> i64 {
    let weekday = Local::now().date_naive().weekday().num_days_from_monday() as i64;
    let offset = 7 - weekday;
    due_at_local(offset, 18)
}

/// 批量改期：把截止时刻挪到目标日，保留原时刻；零点/无截止按 18:00 归一口径。
///
/// 与 Tauri `batchDuePresetDate` + `rescheduleDue` 同语义：`target_zero` 为目标日
/// 本地零点，返回值为目标日的毫秒时间戳。
pub fn due_on_day(current: Option<i64>, target_zero: i64) -> i64 {
    let time_of_day = current
        .map(|due| due - day_start(due))
        .filter(|offset| *offset > 0)
        .unwrap_or(18 * 3_600_000);
    target_zero + time_of_day
}

pub fn now_ms() -> i64 {
    system_now_ms()
}

/// 提醒推迟目标时刻：过时/长时间停留的提醒以当前时刻为锚，
/// 与 Tauri `snoozeRemindAt` 同口径（`max(remindAt, now) + minutes`），
/// 避免推到过去时间后下一轮轮询立即二次触发。
pub fn snooze_target_ms(remind_at: i64, now_ms: i64, minutes: i64) -> i64 {
    remind_at
        .max(now_ms)
        .saturating_add(minutes.saturating_mul(60_000))
}

/// 日期选择器：本地月首零点（翻月基准）。
pub fn month_start_ms(ms: i64) -> i64 {
    let local = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now);
    let first = local.date_naive().with_day(1).unwrap_or(local.date_naive());
    first
        .and_hms_opt(0, 0, 0)
        .and_then(|naive| naive.and_local_timezone(Local).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| day_start(ms))
}

/// 月首平移（负 delta 用 `div_euclid`，避免跨年借位错月）。
pub fn shift_month_ms(ms: i64, delta: i32) -> i64 {
    let local = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now);
    let total = local.year() * 12 + local.month0() as i32 + delta;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(year, month, 1)
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .and_then(|naive| naive.and_local_timezone(Local).single())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(ms)
}

/// 选择器 6×7 网格起点：月首往前推「月首星期几」天（周一为一周起点）。
pub fn picker_grid_start(month_ms: i64) -> i64 {
    let month = Local
        .timestamp_millis_opt(month_ms)
        .single()
        .unwrap_or_else(Local::now);
    let offset = month.date_naive().weekday().num_days_from_monday() as i64;
    day_start(month_ms) - offset * 86_400_000
}

/// 选择器结果：选中日零点 + 时/分 → 本地毫秒（DST 不存在的时刻返回 None）。
pub fn picker_value(day_ms: i64, hour: u32, minute: u32) -> Option<i64> {
    let date = Local
        .timestamp_millis_opt(day_start(day_ms))
        .single()?
        .date_naive();
    date.and_hms_opt(hour.min(23), minute.min(59), 0)
        .and_then(|naive| naive.and_local_timezone(Local).single())
        .map(|dt| dt.timestamp_millis())
}

/// 本地日界（毫秒 → 当天零点）。
pub fn day_start(ms: i64) -> i64 {
    let local = Local
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_else(Local::now);
    let midnight = local.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or(ms - ms.rem_euclid(86_400_000))
}

// ── 时间轴块（与 GPUI `logic.rs` 同口径；拖拽改期/改时长）──────────────────

/// 时间轴块吸附粒度（分钟）。
pub const SNAP_MINUTES: i64 = 15;
/// 块默认时长（无 `duration_minutes` 时）。
pub const DEFAULT_BLOCK_MINUTES: i64 = 30;
/// 块最短/最长时长。
pub const MIN_SLOT_MINUTES: i64 = 15;
pub const MAX_SLOT_MINUTES: i64 = 24 * 60;

/// 时间轴块（任务 + 真实起点 + 时长 + 起点所在本地日零点）。
#[derive(Debug, Clone, PartialEq)]
pub struct TaskTimeBlock {
    pub task_id: i64,
    pub title: String,
    pub start_ms: i64,
    pub duration_min: i64,
    pub done: bool,
    pub day_start_ms: i64,
}

/// 时间戳是否带本地时刻（时分秒/毫秒非零）——不能按 epoch 取模。
pub fn has_time_part(ms: Option<i64>) -> bool {
    let Some(dt) = ms.and_then(|value| Local.timestamp_millis_opt(value).single()) else {
        return false;
    };
    dt.hour() != 0 || dt.minute() != 0 || dt.second() != 0 || dt.timestamp_subsec_millis() != 0
}

/// 任务 → 时间块：显式 start 带时刻优先；否则带时刻的 due 向截止收拢
/// （起点 = due − 时长）；两者都无时刻 → None（属月/周日格）。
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

/// 块落在锚点起第几列（0 基）；面板外返回 None。
pub fn block_day_index(block: &TaskTimeBlock, anchor_ms: i64, day_count: i64) -> Option<i64> {
    if day_count <= 0 {
        return None;
    }
    let delta = block.day_start_ms - day_start(anchor_ms);
    let index = (delta as f64 / 86_400_000.0).round() as i64;
    (0..day_count).contains(&index).then_some(index)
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
/// 起点不早于落点列 00:00，且 起点+时长 ≤ 落点列 24:00。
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
    let Some(origin) = Local.timestamp_millis_opt(block.start_ms).single() else {
        return (block.start_ms, day_index);
    };
    let target_date = origin.date_naive() + chrono::Duration::days(day_delta);
    let minutes =
        origin.hour() as i64 * 60 + origin.minute() as i64 + snap_minutes_delta(delta_y, hour_px);
    let midnight = Local
        .from_local_datetime(&target_date.and_hms_opt(0, 0, 0).unwrap_or_default())
        .single()
        .map(|value| value.timestamp_millis())
        .unwrap_or_else(|| day_start(block.start_ms + day_delta * 86_400_000));
    let latest = midnight + 86_400_000 - block.duration_min * 60_000;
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
/// - 截止倒推块（due 带时刻）：只写 due_date（= 起点+时长），不种 start；
/// - 时长变化一律写 duration_minutes。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimeslotPatch {
    pub start_date: Option<i64>,
    pub due_date: Option<i64>,
    pub duration_minutes: Option<i64>,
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

/// 全局排序档（Tauri 六档：手动/截止/开始/优先级/标题/创建）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortKey {
    #[default]
    Manual,
    Due,
    Start,
    Priority,
    Title,
    Created,
}

impl SortKey {
    pub const ALL: [SortKey; 6] = [
        SortKey::Manual,
        SortKey::Due,
        SortKey::Start,
        SortKey::Priority,
        SortKey::Title,
        SortKey::Created,
    ];

    pub fn next(self) -> Self {
        match self {
            SortKey::Manual => SortKey::Due,
            SortKey::Due => SortKey::Start,
            SortKey::Start => SortKey::Priority,
            SortKey::Priority => SortKey::Title,
            SortKey::Title => SortKey::Created,
            SortKey::Created => SortKey::Manual,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Manual => "手动",
            SortKey::Due => "截止",
            SortKey::Start => "开始",
            SortKey::Priority => "优先级",
            SortKey::Title => "标题",
            SortKey::Created => "创建",
        }
    }
}

fn compare_option(a: Option<i64>, b: Option<i64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// 手动排序档下切片是否已按 `(position, id)` 有序。
///
/// 默认数据源（快照按 position 升序）与「过滤只 retain 保持原序」都命中，50k 列表
/// 每次重建可跳过整表排序；插入/拖拽后乱序时返回 false 走完整排序。
fn manual_order_sorted(tasks: &[&TaskRef], desc: bool) -> bool {
    tasks.windows(2).all(|pair| {
        let (a, b) = (pair[0], pair[1]);
        let position = a
            .position
            .partial_cmp(&b.position)
            .unwrap_or(std::cmp::Ordering::Equal);
        match if desc { position.reverse() } else { position } {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Greater => false,
            std::cmp::Ordering::Equal => a.id <= b.id,
        }
    })
}

/// 按全局排序档排序任务引用（id 兜底保证稳定；无值排最后再按方向翻转）。
///
/// 泛型收 `TaskRef` 或 `&TaskRef`：列表/表格用引用切片排序，避免克隆。
pub fn sort_task_refs<T: std::borrow::Borrow<TaskRef>>(tasks: &mut [T], key: SortKey, desc: bool) {
    let dir = |ord: std::cmp::Ordering| {
        if desc { ord.reverse() } else { ord }
    };
    match key {
        SortKey::Manual => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(a
                .position
                .partial_cmp(&b.position)
                .unwrap_or(std::cmp::Ordering::Equal))
            .then(a.id.cmp(&b.id))
        }),
        SortKey::Due => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(compare_option(a.due, b.due)).then(a.id.cmp(&b.id))
        }),
        SortKey::Start => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(compare_option(a.start, b.start)).then(a.id.cmp(&b.id))
        }),
        SortKey::Priority => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(a.priority.cmp(&b.priority)).then(a.id.cmp(&b.id))
        }),
        SortKey::Title => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(a.title_lower().cmp(b.title_lower())).then(a.id.cmp(&b.id))
        }),
        SortKey::Created => tasks.sort_by(|a, b| {
            let (a, b) = (a.borrow(), b.borrow());
            dir(a.created_at.cmp(&b.created_at)).then(a.id.cmp(&b.id))
        }),
    }
}

/// 列表查询参数（视图 + 关键字 + 项目过滤 + 排序）。
#[derive(Clone, Copy, Debug)]
pub struct ListQuery<'a> {
    pub view: QuickView,
    pub today: i64,
    /// 当前时刻（毫秒）：逾期按时间戳比较（当天 18:00 过期后即逾期）。
    pub now: i64,
    pub hide_completed: bool,
    pub keyword: &'a str,
    /// 关键词命中描述的 `TaskRef.idx` 集合（`description_keyword_hits` 产出；
    /// 描述原文留在快照里，`TaskRef` 不再存小写描述副本）。
    pub description_hits: Option<&'a std::collections::HashSet<usize>>,
    /// `Some(None)` = 未分组；`Some(Some(id))` = 单项目；`None` = 不限。
    pub project: Option<Option<i64>>,
    pub sort: SortKey,
    pub sort_desc: bool,
}

/// 构建某快捷视图的行表。`hide_completed` 影响「全部/今天/近7天/收藏/我的一天/项目」
/// （计划内始终只含未完成，同 Tauri `filterTasks`）。
pub fn build_rows(tasks: &[TaskRef], q: ListQuery<'_>) -> Vec<ListRow> {
    let view = q.view;
    let today = q.today;
    let now = q.now;
    let hide_completed = q.hide_completed;
    let today_end = day_start(today) + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;
    let keyword = q.keyword.trim().to_lowercase();
    let show_done = !hide_completed;

    let mut filtered: Vec<&TaskRef> = tasks
        .iter()
        .filter(|t| match view {
            QuickView::MyDay => (show_done || !t.done) && t.my_day == Some(day_start(today)),
            QuickView::All => show_done || !t.done,
            QuickView::Undone => !t.done,
            QuickView::Done => t.done,
            QuickView::Today => (show_done || !t.done) && t.due.is_some_and(|d| d < today_end),
            QuickView::Planned => !t.done && t.due.is_some(),
            QuickView::Week => (show_done || !t.done) && t.due.is_some_and(|d| d < week_end),
            QuickView::Favorite => (show_done || !t.done) && t.favorite,
        })
        .filter(|t| {
            keyword.is_empty()
                || t.title_lower().contains(&keyword)
                || q.description_hits.is_some_and(|hits| hits.contains(&t.idx))
        })
        .filter(|t| match q.project {
            None => true,
            Some(None) => t.project.is_none(),
            Some(Some(id)) => t.project == Some(id),
        })
        .collect();

    // 全局排序档（默认手动 = position 升序，id 兜底）。手动档已有序时跳过整表排序：
    // 快照装载与过滤 retain 都保持 position 顺序，50k 每次重建省一次 O(n log n)。
    if !matches!(q.sort, SortKey::Manual) || !manual_order_sorted(&filtered, q.sort_desc) {
        sort_task_refs(&mut filtered, q.sort, q.sort_desc);
    }

    let mut rows = Vec::new();
    if view == QuickView::Done {
        // Logbook：完成日倒序，日头带当天计数。
        filtered.sort_by_key(|t| std::cmp::Reverse(t.done_at.unwrap_or(0)));
        let mut current_day: Option<i64> = None;
        let mut bucket: Vec<usize> = Vec::new();
        let flush = |rows: &mut Vec<ListRow>, day: Option<i64>, bucket: &mut Vec<usize>| {
            let Some(day) = day else { return };
            let title = done_day_label(day, today);
            rows.push(ListRow::header(
                format!("done-{day}"),
                title,
                bucket.len(),
                HeaderKind::DoneDay,
            ));
            rows.extend(bucket.drain(..).map(ListRow::Task));
        };
        for task in filtered {
            let day = task.done_at.map(day_start);
            if day != current_day {
                flush(&mut rows, current_day, &mut bucket);
                current_day = day;
            }
            bucket.push(task.row_idx);
        }
        flush(&mut rows, current_day, &mut bucket);
        return rows;
    }

    if view == QuickView::Planned {
        let today_start = day_start(today);
        type PlannedPred = fn(Option<i64>, i64, i64) -> bool;
        let groups: [(&str, HeaderKind, PlannedPred); 4] = [
            ("先前", HeaderKind::Overdue, planned_earlier),
            ("今天", HeaderKind::Planned, planned_today),
            ("明天", HeaderKind::Planned, planned_tomorrow),
            ("稍后", HeaderKind::Plain, planned_later),
        ];
        for (title, kind, pred) in groups {
            let ids: Vec<usize> = filtered
                .iter()
                .filter(|t| pred(t.due, today_start, today_start + 86_400_000))
                .map(|t| t.row_idx)
                .collect();
            if !ids.is_empty() {
                rows.push(ListRow::header(
                    format!("planned-{title}"),
                    title,
                    ids.len(),
                    kind,
                ));
                rows.extend(ids.into_iter().map(ListRow::Task));
            }
        }
        return rows;
    }

    // 其他视图：逾期置顶段 + 其余扁平。
    let overdue: Vec<usize> = filtered
        .iter()
        .filter(|t| !t.done && t.due.is_some_and(|d| d < now))
        .map(|t| t.row_idx)
        .collect();
    if !overdue.is_empty() {
        rows.push(ListRow::header(
            "overdue",
            "已逾期",
            overdue.len(),
            HeaderKind::Overdue,
        ));
        rows.extend(overdue.into_iter().map(ListRow::Task));
    }
    // 与 Tauri 列表同口径：非手动排序档把已完成行整段沉尾（manual 拖拽档保持传入顺序）；
    // 逾期行只从未完成中抽取置顶。
    let pin_sorted = !matches!(q.sort, SortKey::Manual);
    if pin_sorted {
        for task in filtered.iter().filter(|task| !task.done) {
            if task.due.is_some_and(|d| d < now) {
                continue;
            }
            rows.push(ListRow::Task(task.row_idx));
        }
        for task in filtered.iter().filter(|task| task.done) {
            rows.push(ListRow::Task(task.row_idx));
        }
    } else {
        for task in filtered {
            if !task.done && task.due.is_some_and(|d| d < now) {
                continue;
            }
            rows.push(ListRow::Task(task.row_idx));
        }
    }
    rows
}

fn planned_earlier(d: Option<i64>, today_start: i64, _: i64) -> bool {
    d.is_some_and(|d| d < today_start)
}
fn planned_today(d: Option<i64>, today_start: i64, tomorrow_start: i64) -> bool {
    d.is_some_and(|d| d >= today_start && d < tomorrow_start)
}
fn planned_tomorrow(d: Option<i64>, today_start: i64, tomorrow_start: i64) -> bool {
    let _ = today_start;
    d.is_some_and(|d| d >= tomorrow_start && d < tomorrow_start + 86_400_000)
}
fn planned_later(d: Option<i64>, _: i64, tomorrow_start: i64) -> bool {
    d.is_some_and(|d| d >= tomorrow_start + 86_400_000)
}

/// 完成日头文案：今天 / 昨天 / M月d日 周X / 更早。
pub fn done_day_label(day: i64, today: i64) -> String {
    let today_start = day_start(today);
    if day == today_start {
        "今天".to_string()
    } else if day == today_start - 86_400_000 {
        "昨天".to_string()
    } else {
        let Some(local) = Local.timestamp_millis_opt(day).single() else {
            return "更早".to_string();
        };
        let week = ["一", "二", "三", "四", "五", "六", "日"];
        let idx = local.weekday().num_days_from_monday() as usize;
        format!(
            "{}月{}日 周{}",
            local.month(),
            local.day(),
            week[idx.min(6)]
        )
    }
}

/// 截止列文案：今天/明天/周X/M月d日；逾期返回 true 由调用方染色。
pub fn due_label(due: Option<i64>, today: i64, now: i64) -> (String, bool) {
    let Some(due) = due else {
        return ("—".to_string(), false);
    };
    let today_start = day_start(today);
    let tomorrow = today_start + 86_400_000;
    let due_day = day_start(due);
    // 当天 18:00 到期、20:00 查看时已逾期：按时间戳而不是日界判断。
    let overdue = due < now;
    let text = if due_day == today_start {
        "今天".to_string()
    } else if due_day == tomorrow {
        "明天".to_string()
    } else if due_day < today_start {
        let Some(local) = Local.timestamp_millis_opt(due).single() else {
            return ("—".to_string(), true);
        };
        format!("{}月{}日", local.month(), local.day())
    } else if due_day < tomorrow + 6 * 86_400_000 {
        let Some(local) = Local.timestamp_millis_opt(due).single() else {
            return ("—".to_string(), false);
        };
        let week = ["一", "二", "三", "四", "五", "六", "日"];
        let idx = local.weekday().num_days_from_monday() as usize;
        format!("周{}", week[idx.min(6)])
    } else {
        let Some(local) = Local.timestamp_millis_opt(due).single() else {
            return ("—".to_string(), false);
        };
        format!("{}月{}日", local.month(), local.day())
    };
    (text, overdue)
}

/// 行内提醒徽标取哪一条 + 是否已到期（与 Tauri `reminder-meta` 同口径）：
/// 有未来行 → 最近未来一条（下一个将响的时刻）；全部已过期 → 最早一条（展示
/// 「错过了什么」而非最后一响）；fired 叠加任务完成态——完成实例不再警示。
/// 返回 `(remind_at, fired)`；无存活提醒行返回 None（调用方不渲染）。
pub fn display_reminder(
    rows: &[orbit_core::api::todo_api::ProjectedReminder],
    now: i64,
    done: bool,
) -> Option<(i64, bool)> {
    if rows.is_empty() {
        return None;
    }
    let future = rows
        .iter()
        .filter(|row| row.remind_at > now)
        .map(|row| row.remind_at)
        .min();
    let pick = future.unwrap_or_else(|| rows.iter().map(|row| row.remind_at).min().unwrap_or(0));
    Some((pick, !done && pick <= now))
}

/// 时长列文案：45m / 2h / 2h30m。
pub fn duration_label(minutes: Option<i64>) -> String {
    let Some(minutes) = minutes.filter(|m| *m > 0) else {
        return "—".to_string();
    };
    let hours = minutes / 60;
    let mins = minutes % 60;
    if hours == 0 {
        format!("{mins}m")
    } else if mins == 0 {
        format!("{hours}h")
    } else {
        format!("{hours}h{mins}m")
    }
}

/// 折叠的分组：返回过滤后的行（跳过被折叠头之后的同组任务）。
/// 无折叠组时原样返回入参（不复制整表；50k 行每帧省一份 1.6MB 克隆）。
pub fn apply_collapsed(rows: Vec<ListRow>, collapsed: &HashSet<String>) -> Vec<ListRow> {
    if collapsed.is_empty() {
        return rows;
    }
    let mut out = Vec::with_capacity(rows.len());
    // 只跳过该组头声明的 count 条任务；「其余扁平」没有组头，不能被上一组吃掉。
    let mut skip_remaining = 0usize;
    for row in rows {
        let skip = match &row {
            ListRow::Header(header) => {
                skip_remaining =
                    if header.kind != HeaderKind::DoneDay && collapsed.contains(&header.key) {
                        header.count
                    } else {
                        0
                    };
                false
            }
            ListRow::Task(_) if skip_remaining > 0 => {
                skip_remaining -= 1;
                true
            }
            ListRow::Task(_) => false,
        };
        if !skip {
            out.push(row);
        }
    }
    out
}

/// 借用版折叠：供 State 缓存未折叠 `flat_rows` 后做 O(n) 快路径（折叠/展开
/// 不重跑过滤排序与描述关键词扫描）。
pub fn apply_collapsed_ref(rows: &[ListRow], collapsed: &HashSet<String>) -> Vec<ListRow> {
    if collapsed.is_empty() {
        return rows.to_vec();
    }
    let mut out = Vec::with_capacity(rows.len());
    let mut skip_remaining = 0usize;
    for row in rows {
        let skip = match row {
            ListRow::Header(header) => {
                skip_remaining =
                    if header.kind != HeaderKind::DoneDay && collapsed.contains(&header.key) {
                        header.count
                    } else {
                        0
                    };
                false
            }
            ListRow::Task(_) if skip_remaining > 0 => {
                skip_remaining -= 1;
                true
            }
            ListRow::Task(_) => false,
        };
        if !skip {
            out.push(row.clone());
        }
    }
    out
}

/// 按完成时间桶出「周一..周日」7 档计数（本地时区口径，与 core `by_weekday` 同序）。
/// 首帧回退用：快照里没有预聚合时避免逐 frame 重扫 50k 行。
pub fn weekday_counts<I: IntoIterator<Item = i64>>(done_at_ms: I) -> [i64; 7] {
    let mut counts = [0i64; 7];
    for done_at in done_at_ms {
        if done_at <= 0 {
            continue;
        }
        let weekday = chrono::Local
            .timestamp_millis_opt(done_at)
            .single()
            .map(|dt| dt.weekday().num_days_from_monday() as usize)
            .unwrap_or(0);
        counts[weekday.min(6)] += 1;
    }
    counts
}

/// 热力图 count → 色阶档（0 = 空；1–4 = 强调色 alpha 22/45/68/90%）。
///
/// 与 Tauri `heatmap.ts::heatLevel` / GPUI 同源：`effectiveMax` 至少 4，
/// 少量完成映射到浅色档，避免单条完成直接吃最深色。
pub fn heat_level(value: i64, max_value: i64) -> u8 {
    if value <= 0 || max_value <= 0 {
        return 0;
    }
    let effective_max = max_value.max(4);
    let ratio = value as f64 / effective_max as f64;
    if ratio <= 0.25 {
        1
    } else if ratio <= 0.5 {
        2
    } else if ratio <= 0.75 {
        3
    } else {
        4
    }
}

/// 热力图月份刻度（列下标 0 基，按周一起始列划分；「M月」文案）。
///
/// 与 Tauri `heatmap.ts::layoutHeatmap` 同口径：某月首日所在列打一枚标签，
/// 最小列距 4 列防「10月/11月」等相邻月文字重叠；窗口首月恒保留。
pub fn heatmap_month_labels(start_date: NaiveDate, end_date: NaiveDate) -> Vec<(usize, String)> {
    if end_date < start_date {
        return Vec::new();
    }
    let start_weekday = start_date.weekday().num_days_from_monday() as i64;
    let mut raw: Vec<(usize, String)> = Vec::new();
    let mut last_month = 0u32;
    let mut cursor = start_date;
    while cursor <= end_date {
        let month = cursor.month();
        if month != last_month {
            let offset = (cursor - start_date).num_days();
            let column = ((start_weekday + offset) / 7) as usize;
            raw.push((column, format!("{month}月")));
            last_month = month;
        }
        cursor += chrono::Duration::days(1);
    }
    let mut labels = Vec::with_capacity(raw.len());
    let mut last_kept: i64 = -4;
    for (column, text) in raw {
        if column as i64 - last_kept >= 4 {
            labels.push((column, text));
            last_kept = column as i64;
        }
    }
    labels
}

/// 子任务树 DFS 拍平（返回 `(subtasks 下标, 缩进深度)`；父 uuid 缺失/悬空
/// 按顶层，环兜底深度上限 64）。返回下标而非复制行，供详情装载时一次计算。
pub fn flatten_subtask_indices(
    items: &[orbit_core::models::business::TodoSubtask],
) -> Vec<(usize, usize)> {
    use std::collections::{HashMap, HashSet};
    let known: HashSet<&str> = items.iter().map(|item| item.uuid.as_str()).collect();
    let mut children: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        let parent = item
            .parent_uuid
            .as_deref()
            .filter(|parent| known.contains(parent))
            .unwrap_or("");
        children.entry(parent).or_default().push(index);
    }
    fn walk(
        items: &[orbit_core::models::business::TodoSubtask],
        map: &HashMap<&str, Vec<usize>>,
        key: &str,
        depth: usize,
        out: &mut Vec<(usize, usize)>,
    ) {
        if depth > 64 {
            return;
        }
        if let Some(list) = map.get(key) {
            for &index in list {
                out.push((index, depth));
                walk(items, map, items[index].uuid.as_str(), depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(items, &children, "", 0, &mut out);
    out
}

/// spinner 重绘节流：距上次重绘不足 1/60s 时只续 poll、不重提交视图
/// （高刷屏 160Hz 下加载/同步期不再整壳每帧重绘）。
pub fn spinner_frame_due(last_s: f64, now_s: f64) -> bool {
    now_s - last_s >= 1.0 / 60.0
}

/// 冲突载荷逐字段差异（Tauri `diffFields` 同口径）。
pub struct ConflictFieldDiff {
    pub label: String,
    pub winner: String,
    pub loser: String,
}

/// 同步元字段不展示（两侧必然因同步推进而不同）。
const CONFLICT_SKIP_FIELDS: &[&str] = &[
    "uuid",
    "updated_at",
    "version",
    "deleted_at",
    "is_deleted",
    "id",
];

/// 冲突载荷字段中文名（与 Tauri `FIELD_LABELS` 同源；未知字段回落原键名）。
pub fn conflict_field_label(key: &str) -> &'static str {
    match key {
        "title" => "标题",
        "name" => "名称",
        "content" => "内容",
        "description" => "描述",
        "priority" => "优先级",
        "status" => "状态",
        "done" => "已完成",
        "done_at" => "完成时间",
        "due_date" => "截止日期",
        "start_date" => "开始日期",
        "my_day_date" => "我的一天",
        "is_favorite" => "收藏",
        "percent_done" => "完成度",
        "hex_color" => "颜色",
        "is_archived" => "已归档",
        "project_id" => "所属项目",
        "sort_order" => "排序",
        "position" => "排序",
        "payload" => "模板内容",
        "conditions" => "筛选条件",
        "remind_at" => "提醒时间",
        "relation_type" => "关系类型",
        "hash" => "附件",
        "repeat_mode" => "重复模式",
        "repeat_after" => "重复间隔",
        _ => "",
    }
}

fn conflict_value_text(key: &str, value: &serde_json::Value) -> String {
    use serde_json::Value;
    let text = match value {
        Value::Null => "（空）".to_string(),
        Value::Number(number)
            if (key.ends_with("_at") || key.ends_with("_date"))
                && number.as_i64().is_some_and(|ms| ms > 100_000_000_000) =>
        {
            format_local_datetime(number.as_i64().unwrap_or(0))
        }
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if text.chars().count() > 120 {
        let head: String = text.chars().take(120).collect();
        format!("{head}…")
    } else {
        text
    }
}

/// 解析胜/败两段载荷并逐字段比较；任一侧非法 JSON 或非对象返回 `None`
/// （调用方显示「载荷损坏」，不再把空差异当成「无改动」）。
pub fn conflict_diff(loser_raw: &str, winner_raw: &str) -> Option<Vec<ConflictFieldDiff>> {
    let loser: serde_json::Value = serde_json::from_str(loser_raw).ok()?;
    let winner: serde_json::Value = serde_json::from_str(winner_raw).ok()?;
    let (serde_json::Value::Object(loser), serde_json::Value::Object(winner)) = (loser, winner)
    else {
        return None;
    };
    let mut out = Vec::new();
    for (key, loser_value) in loser.iter() {
        if CONFLICT_SKIP_FIELDS.contains(&key.as_str()) {
            continue;
        }
        // 单侧缺键是 schema 差异（旧版本同步包少一列），不是用户可见改动。
        let Some(winner_value) = winner.get(key) else {
            continue;
        };
        if loser_value == winner_value {
            continue;
        }
        let label = conflict_field_label(key);
        out.push(ConflictFieldDiff {
            label: if label.is_empty() {
                key.clone()
            } else {
                label.to_string()
            },
            winner: conflict_value_text(key, winner_value),
            loser: conflict_value_text(key, loser_value),
        });
    }
    Some(out)
}

/// 命令面板「最近任务」：过滤软删 / 空标题，按 `updated_at` 降序取前 N
/// （与 Tauri `command-palette.tsx` 同口径：updated_at desc, slice 5）。
pub fn recent_tasks(
    tasks: &[orbit_core::models::business::TodoTaskListItem],
    limit: usize,
) -> Vec<(i64, String)> {
    let mut rows: Vec<(i64, i64, &str)> = tasks
        .iter()
        .filter(|task| task.is_deleted == 0 && !task.title.trim().is_empty())
        .map(|task| (task.id, task.updated_at, task.title.as_str()))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.into_iter()
        .take(limit)
        .map(|(id, _, title)| (id, title.to_string()))
        .collect()
}

/// 项目父级候选：排除自身与全部后代（防成环），显示名带祖先路径
/// （"父 / 子"）避免同名歧义；与 Tauri `parentFolderCandidates` +
/// `buildFolderPathLabels` 同口径。孤儿父 uuid 按顶层处理，顺序沿用输入。
pub fn parent_folder_candidates(
    projects: &[orbit_core::models::business::TodoProject],
    self_uuid: Option<&str>,
) -> Vec<(String, String)> {
    use std::collections::{HashMap, HashSet};

    fn parent_of(project: &orbit_core::models::business::TodoProject) -> Option<&str> {
        project
            .parent_uuid
            .as_deref()
            .filter(|uuid| !uuid.is_empty())
    }

    let uuids: HashSet<&str> = projects
        .iter()
        .map(|project| project.uuid.as_str())
        .collect();
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for project in projects {
        if let Some(parent) = parent_of(project).filter(|uuid| uuids.contains(uuid)) {
            children
                .entry(parent)
                .or_default()
                .push(project.uuid.as_str());
        }
    }

    let mut excluded: HashSet<&str> = HashSet::new();
    if let Some(root) = self_uuid {
        let mut stack = vec![root];
        while let Some(uuid) = stack.pop() {
            if !excluded.insert(uuid) {
                continue;
            }
            if let Some(kids) = children.get(uuid) {
                stack.extend(kids.iter().copied());
            }
        }
    }

    // 路径标签：从顶层做起 DFS；已访问集合同时兜底存量数据成环。
    let titles: HashMap<&str, &str> = projects
        .iter()
        .map(|project| (project.uuid.as_str(), project.title.as_str()))
        .collect();
    let mut labels: HashMap<&str, String> = HashMap::new();
    let mut visited: HashSet<&str> = HashSet::new();
    let roots: Vec<&str> = projects
        .iter()
        .filter(|project| {
            parent_of(project)
                .filter(|uuid| uuids.contains(uuid))
                .is_none()
        })
        .map(|project| project.uuid.as_str())
        .collect();
    let mut stack: Vec<(&str, String)> = roots
        .iter()
        .rev()
        .map(|uuid| (*uuid, String::new()))
        .collect();
    while let Some((uuid, prefix)) = stack.pop() {
        if !visited.insert(uuid) {
            continue;
        }
        let Some(title) = titles.get(uuid) else {
            continue;
        };
        let label = if prefix.is_empty() {
            (*title).to_string()
        } else {
            format!("{prefix} / {title}")
        };
        labels.insert(uuid, label.clone());
        if let Some(kids) = children.get(uuid) {
            for kid in kids.iter().rev() {
                stack.push((kid, label.clone()));
            }
        }
    }

    projects
        .iter()
        .filter(|project| !excluded.contains(project.uuid.as_str()))
        .map(|project| {
            let label = labels
                .get(project.uuid.as_str())
                .cloned()
                .unwrap_or_else(|| project.title.clone());
            (project.uuid.clone(), label)
        })
        .collect()
}

/// 侧栏未分组虚拟项在拖拽序列中的占位 id（不落库）。
pub const SIDEBAR_UNGROUPED_ID: i64 = -1;

/// 解析侧栏最终折叠态（Tauri `resolveSidebarCollapsed` 同口径）：
/// 手动覆盖优先于窄窗断点自动折叠。
pub fn resolve_sidebar_collapsed(manual: Option<bool>, viewport_w: f32) -> bool {
    manual.unwrap_or(viewport_w < crate::ui::tokens::NARROW_SIDEBAR_BREAKPOINT)
}

/// 未分组项在可见项目序列中的插入位：存在前驱项目 id 时插到其后，否则最前。
pub fn sidebar_ungrouped_insert_index(visible_ids: &[i64], after: Option<i64>) -> usize {
    after
        .and_then(|id| visible_ids.iter().position(|visible| *visible == id))
        .map_or(0, |index| index + 1)
}

/// 侧栏（项目 + 未分组）拖拽重排规划：返回（新可见序列, 未分组前驱项目 id）。
/// `seq` 含 `SIDEBAR_UNGROUPED_ID` 占位；落位口径与 Tauri `project-sidebar`
/// 的 dnd-kit arrayMove 一致（移除后按 over 原下标插入）。
pub fn plan_sidebar_reorder(
    seq: &[i64],
    active: i64,
    over: i64,
) -> Option<(Vec<i64>, Option<i64>)> {
    if active == over {
        return None;
    }
    let old_index = seq.iter().position(|id| *id == active)?;
    let new_index = seq.iter().position(|id| *id == over)?;
    let mut reordered = seq.to_vec();
    let moved = reordered.remove(old_index);
    reordered.insert(new_index.min(reordered.len()), moved);
    let ug_index = reordered
        .iter()
        .position(|id| *id == SIDEBAR_UNGROUPED_ID)?;
    let after = if ug_index > 0 {
        let prev = reordered[ug_index - 1];
        (prev != SIDEBAR_UNGROUPED_ID).then_some(prev)
    } else {
        None
    };
    Some((reordered, after))
}

/// 右键「截止日期」相对快捷档（Tauri `buildQuickDateTimeOptions` 同口径）：
/// 一小时后 / 今天晚些时候（22:00，已过 22:00 隐藏）/ 明天 09:00 / 下周一 09:00。
/// 返回 `(key, 文案, 毫秒时间戳)`。
pub fn quick_due_time_options(now_ms: i64) -> Vec<(&'static str, String, i64)> {
    const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
    let Some(now) = Local.timestamp_millis_opt(now_ms).single() else {
        return Vec::new();
    };
    let day = now.date_naive();
    let at = |date: NaiveDate, hour: u32, minute: u32| -> i64 {
        date.and_hms_opt(hour, minute, 0)
            .and_then(|naive| naive.and_local_timezone(Local).single())
            .map(|dt| dt.timestamp_millis())
            .unwrap_or_else(|| {
                day_start(now_ms)
                    + (date - day).num_days() * 86_400_000
                    + i64::from(hour) * 3_600_000
                    + i64::from(minute) * 60_000
            })
    };
    let weekday = |date: NaiveDate| WEEKDAYS[date.weekday().num_days_from_monday() as usize];
    let in1h = now_ms + 3_600_000;
    let hhmm = |ms: i64| {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| dt.format("%H:%M").to_string())
            .unwrap_or_default()
    };
    let mut out = vec![("in1h", format!("一小时后（{}）", hhmm(in1h)), in1h)];
    let tonight = at(day, 22, 0);
    if now_ms < tonight {
        out.push(("tonight", "今天晚些时候（22:00）".to_string(), tonight));
    }
    let tomorrow = day + chrono::Duration::days(1);
    out.push((
        "tomorrow",
        format!("明天（{} 09:00）", weekday(tomorrow)),
        at(tomorrow, 9, 0),
    ));
    let monday_offset = 7 - day.weekday().num_days_from_monday() as i64;
    let next_monday = day + chrono::Duration::days(monday_offset);
    out.push((
        "nextWeek",
        format!("下周（{} 09:00）", weekday(next_monday)),
        at(next_monday, 9, 0),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, done: bool, due: Option<i64>, position: f64) -> TaskRef {
        TaskRef {
            idx: (id - 1) as usize,
            row_idx: (id - 1) as usize,
            id,
            title: format!("t{id}").into(),
            title_lower: None,
            done,
            due,
            due_text: "—".into(),
            start: None,
            done_at: None,
            my_day: None,
            my_day_today: false,
            project: None,
            priority: 0,
            favorite: false,
            position,
            duration_minutes: None,
            status: "pending".into(),
            created_at: 0,
            updated_at: 0,
            percent_done: 0.0,
            repeat_mode: 0,
            has_description: false,
        }
    }

    fn today() -> i64 {
        day_start(Local::now().timestamp_millis())
    }

    /// 列表关键词过滤：标题或描述任一命中（大小写不敏感），与 GPUI 同口径。
    #[test]
    fn keyword_matches_title_or_description_case_insensitively() {
        use orbit_core::models::business::TodoTaskListItem;
        let item = |id: i64, title: &str, description: Option<&str>| TodoTaskListItem {
            id,
            title: title.to_string(),
            description: description.map(str::to_string),
            project_id: None,
            priority: 0,
            status: "pending".to_string(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
        };
        let items = vec![
            item(1, "写周报", Some("From the corner SHOP")),
            item(2, "Kotlin 学习", None),
            item(3, "空白描述", Some("   ")),
        ];
        let tasks: Vec<TaskRef> = items
            .iter()
            .enumerate()
            .map(|(index, item)| TaskRef::from_item(index, item))
            .collect();
        assert!(tasks[0].has_description);
        assert!(!tasks[1].has_description);
        assert!(!tasks[2].has_description, "纯空白描述不算有描述");
        let ids = |keyword: &str| -> Vec<i64> {
            let hits = description_keyword_hits(&items, keyword);
            let query = ListQuery {
                view: QuickView::All,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword,
                description_hits: (!keyword.is_empty()).then_some(&hits),
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            };
            build_rows(&tasks, query)
                .iter()
                .filter_map(|row| match row {
                    ListRow::Task(index) => Some(tasks[*index].id),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(ids("shop"), vec![1], "描述命中（大小写不敏感）");
        assert_eq!(ids("周报"), vec![1], "标题命中");
        assert_eq!(ids("kotlin"), vec![2]);
        assert!(ids("不存在的关键词").is_empty());
        // 标题小写缓存：纯小写/中文标题不另存副本，混合大小写标题才存小写副本。
        assert!(tasks[1].title_lower.is_some(), "Kotlin 需小写副本");
        assert!(tasks[0].title_lower.is_none(), "纯中文标题无需副本");
        assert_eq!(tasks[1].title_lower(), "kotlin 学习");
    }

    #[test]
    fn today_view_includes_overdue_and_excludes_future() {
        let tasks = vec![
            task(1, false, Some(day_start(today()) - 86_400_000), 1.0),
            task(2, false, Some(today()), 2.0),
            task(3, false, Some(today() + 86_400_000), 3.0),
            task(4, true, Some(today()), 4.0),
        ];
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Today,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let ids: Vec<i64> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Task(i) => Some(tasks[*i].id),
                _ => None,
            })
            .collect();
        // hide_completed=false 时与 Tauri 同口径：今天视图含已完成行（完成行沉尾/随排序），
        // 计划内仍始终只含未完成。
        assert_eq!(ids, vec![1, 2, 4]);
        assert!(matches!(&rows[0], ListRow::Header(header) if header.title == "已逾期"));

        let hidden = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Today,
                today: today(),
                now: now_ms(),
                hide_completed: true,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let hidden_ids: Vec<i64> = hidden
            .iter()
            .filter_map(|r| match r {
                ListRow::Task(i) => Some(tasks[*i].id),
                _ => None,
            })
            .collect();
        assert_eq!(hidden_ids, vec![1, 2], "隐藏已完成时不含 done 行");
    }

    #[test]
    fn sorted_views_sink_completed_rows_to_bottom() {
        let now = now_ms();
        let tasks = vec![
            task(1, true, Some(now + 1_000), 1.0),
            task(2, false, Some(now + 2_000), 2.0),
            task(3, false, Some(now + 3_000), 3.0),
        ];
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::All,
                today: today(),
                now,
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Due,
                sort_desc: false,
            },
        );
        let ids: Vec<i64> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Task(i) => Some(tasks[*i].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![2, 3, 1], "非手动排序档已完成行沉尾，同 Tauri");
    }

    #[test]
    fn sort_task_refs_applies_key_and_direction() {
        let mut tasks = vec![
            task(1, false, Some(300), 1.0),
            task(2, false, None, 2.0),
            task(3, false, Some(100), 3.0),
        ];
        sort_task_refs(&mut tasks, SortKey::Due, false);
        assert_eq!(
            tasks.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![3, 1, 2],
            "截止升序，无日期最后"
        );
        sort_task_refs(&mut tasks, SortKey::Due, true);
        assert_eq!(
            tasks.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![2, 1, 3],
            "降序翻转（无日期最前）"
        );
    }

    #[test]
    fn manual_order_sorted_matches_position_and_id() {
        let low = task(2, false, None, 1.0);
        let high = task(1, false, None, 2.0);
        assert!(manual_order_sorted(&[&low, &high], false));
        assert!(!manual_order_sorted(&[&high, &low], false));
        // 同 position 时 id 升序兜底（与 sort_task_refs 的 .then 一致）。
        let id_four = task(4, false, None, 3.0);
        let id_five = task(5, false, None, 3.0);
        assert!(manual_order_sorted(&[&id_four, &id_five], false));
        assert!(!manual_order_sorted(&[&id_five, &id_four], false));
    }

    #[test]
    fn date_picker_month_helpers_are_calendar_stable() {
        let dec = Local
            .with_ymd_and_hms(2026, 12, 15, 12, 0, 0)
            .single()
            .expect("local dec")
            .timestamp_millis();
        let month = month_start_ms(dec);
        let month_dt = Local.timestamp_millis_opt(month).single().expect("month");
        assert_eq!(
            (month_dt.year(), month_dt.month(), month_dt.day()),
            (2026, 12, 1)
        );
        let next = Local
            .timestamp_millis_opt(shift_month_ms(month, 1))
            .single()
            .expect("next");
        assert_eq!((next.year(), next.month(), next.day()), (2027, 1, 1));
        let prev = Local
            .timestamp_millis_opt(shift_month_ms(month, -1))
            .single()
            .expect("prev");
        assert_eq!((prev.year(), prev.month()), (2026, 11));
        let grid = Local
            .timestamp_millis_opt(picker_grid_start(month))
            .single()
            .expect("grid");
        assert_eq!(grid.weekday().num_days_from_monday(), 0, "网格从周一起");
        let value = picker_value(day_start(dec), 18, 30).expect("value");
        let value_dt = Local
            .timestamp_millis_opt(value)
            .single()
            .expect("value dt");
        assert_eq!((value_dt.hour(), value_dt.minute()), (18, 30));
        assert_eq!(day_start(value), day_start(dec));
    }

    #[test]
    fn overdue_group_ids_only_collects_overdue_section() {
        let now = now_ms();
        let tasks = vec![
            task(1, false, Some(now - 86_400_000), 1.0),
            task(2, false, Some(now - 1_000), 2.0),
            task(3, false, Some(now + 86_400_000), 3.0),
            task(4, true, Some(now - 1_000), 4.0),
        ];
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::All,
                today: today(),
                now,
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        assert_eq!(overdue_group_ids(&rows, &tasks), vec![1, 2]);
    }

    #[test]
    fn planned_groups_earlier_today_tomorrow_later() {
        let tasks = vec![
            task(1, false, Some(today() - 5 * 86_400_000), 1.0),
            task(2, false, Some(today()), 2.0),
            task(3, false, Some(today() + 86_400_000), 3.0),
            task(4, false, Some(today() + 5 * 86_400_000), 4.0),
        ];
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Planned,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let titles: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Header(header) => Some(header.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(titles, vec!["先前", "今天", "明天", "稍后"]);
    }

    #[test]
    fn done_view_groups_by_done_day_desc() {
        let mut tasks = vec![
            task(1, true, None, 1.0),
            task(2, true, None, 2.0),
            task(3, true, None, 3.0),
        ];
        tasks[0].done_at = Some(today() - 86_400_000);
        tasks[1].done_at = Some(today());
        tasks[2].done_at = Some(today());
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Done,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let headers: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Header(header) => Some(header.title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(headers, vec!["今天", "昨天"]);
    }

    #[test]
    fn logbook_done_day_headers_ignore_collapsed_state() {
        let mut tasks = vec![task(1, true, None, 1.0), task(2, true, None, 2.0)];
        tasks[0].done_at = Some(today());
        tasks[1].done_at = Some(today());
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Done,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let day_key = rows
            .iter()
            .find_map(|row| match row {
                ListRow::Header(header) => Some(header.key.clone()),
                _ => None,
            })
            .expect("完成日头");
        let collapsed: std::collections::HashSet<String> = [day_key].into_iter().collect();
        let filtered = apply_collapsed_ref(&rows, &collapsed);
        let task_rows = filtered
            .iter()
            .filter(|row| matches!(row, ListRow::Task(_)))
            .count();
        assert_eq!(
            task_rows, 2,
            "Logbook 日头不可折叠，旧 done-* 键不得隐藏任务"
        );
    }

    #[test]
    fn due_label_relative_days() {
        // 日界零点不是「未到期」：逾期按时间戳比较；零点到期在零点查看仍未逾期。
        let (text, overdue) = due_label(Some(today()), today(), today());
        assert_eq!(text, "今天");
        assert!(!overdue);
        let (text, overdue) = due_label(Some(today() - 2 * 86_400_000), today(), now_ms());
        assert!(overdue);
        assert!(text.contains('月'));
        // 当天 18:00 到期、20:00 查看 → 已逾期（PAR-25）。
        let (_, overdue) = due_label(
            Some(today() + 18 * 3_600_000),
            today(),
            today() + 20 * 3_600_000,
        );
        assert!(overdue);
    }

    #[test]
    fn collapsed_header_hides_its_tasks() {
        let tasks = vec![
            task(1, false, Some(today() - 86_400_000), 1.0),
            task(2, false, None, 2.0),
        ];
        let rows = build_rows(
            &tasks,
            ListQuery {
                view: QuickView::Undone,
                today: today(),
                now: now_ms(),
                hide_completed: false,
                keyword: "",
                description_hits: None,
                project: None,
                sort: SortKey::Manual,
                sort_desc: false,
            },
        );
        let mut collapsed = HashSet::new();
        collapsed.insert("overdue".to_string());
        let visible = apply_collapsed(rows, &collapsed);
        let task_count = visible
            .iter()
            .filter(|r| matches!(r, ListRow::Task(_)))
            .count();
        assert_eq!(task_count, 1);
    }

    #[test]
    fn duration_formats_hours_and_minutes() {
        assert_eq!(duration_label(Some(45)), "45m");
        assert_eq!(duration_label(Some(120)), "2h");
        assert_eq!(duration_label(Some(150)), "2h30m");
        assert_eq!(duration_label(None), "—");
    }

    #[test]
    fn saved_filter_parses_all_fourteen_keys_and_summarizes() {
        let raw = r#"{
            "status":"doing","priority_min":3,"project_ids":[2,4],"label_ids":[7],
            "due_within_days":7,"due_overdue":true,"favorite_only":true,
            "due_from":100,"due_until":200,"created_from":50,"done_from":60,
            "has_reminder":true,"has_attachment":false,"has_open_subtask":true
        }"#;
        let conditions = parse_saved_filter_conditions(raw).expect("parse");
        assert_eq!(conditions.status.as_deref(), Some("doing"));
        assert_eq!(conditions.priority_min, Some(3));
        assert_eq!(conditions.project_ids, Some(vec![2, 4]));
        assert_eq!(conditions.label_ids, Some(vec![7]));
        assert_eq!(conditions.due_within_days, Some(7));
        assert_eq!(conditions.due_overdue, Some(true));
        assert_eq!(conditions.favorite_only, Some(true));
        assert_eq!(conditions.due_from, Some(100));
        assert_eq!(conditions.due_until, Some(200));
        assert_eq!(conditions.created_from, Some(50));
        assert_eq!(conditions.done_from, Some(60));
        assert_eq!(conditions.has_reminder, Some(true));
        assert_eq!(conditions.has_attachment, Some(false));
        assert_eq!(conditions.has_open_subtask, Some(true));
        let summary = saved_filter_summary(&conditions);
        assert!(summary.contains("状态=进行中"));
        assert!(summary.contains("优先级≥3"));
        assert!(summary.contains("仅逾期"));
        assert!(summary.contains("仅收藏"));
        assert_eq!(
            saved_filter_summary(&SavedFilterConditions::default()),
            "全部任务（无条件）"
        );
        assert!(parse_saved_filter_conditions("{").is_none());
        assert!(parse_saved_filter_conditions("[]").is_none());
    }

    #[test]
    fn saved_filter_matches_task_dimensions_and_presence_flags() {
        let mut task = task(1, false, Some(today() + 2 * 86_400_000), 1.0);
        task.priority = 4;
        task.project = Some(9);
        task.favorite = true;
        task.status = "pending".into();
        task.created_at = 1_000;
        let conditions = SavedFilterConditions {
            status: Some("pending".to_string()),
            priority_min: Some(3),
            project_ids: Some(vec![9]),
            label_ids: Some(vec![5]),
            due_within_days: Some(7),
            favorite_only: Some(true),
            created_from: Some(500),
            has_reminder: Some(true),
            has_attachment: Some(false),
            ..Default::default()
        };
        assert!(matches_saved_filter(
            &task,
            &conditions,
            today(),
            &[5, 8],
            true,
            false,
            false
        ));
        assert!(!matches_saved_filter(
            &task,
            &conditions,
            today(),
            &[8],
            true,
            false,
            false
        ));
        assert!(!matches_saved_filter(
            &task,
            &conditions,
            today(),
            &[5],
            false,
            false,
            false
        ));

        let overdue = SavedFilterConditions {
            due_overdue: Some(true),
            ..Default::default()
        };
        assert!(!matches_saved_filter(
            &task,
            &overdue,
            today(),
            &[],
            false,
            false,
            false
        ));
        let mut late = task.clone();
        late.due = Some(today() - 86_400_000);
        assert!(matches_saved_filter(
            &late,
            &overdue,
            today(),
            &[],
            false,
            false,
            false
        ));
        late.done = true;
        assert!(!matches_saved_filter(
            &late,
            &overdue,
            today(),
            &[],
            false,
            false,
            false
        ));

        let done_from = SavedFilterConditions {
            done_from: Some(2_000),
            ..Default::default()
        };
        let mut done = task.clone();
        done.done = true;
        done.done_at = Some(2_500);
        assert!(matches_saved_filter(
            &done,
            &done_from,
            today(),
            &[],
            false,
            false,
            false
        ));
    }
}

/// 快速添加解析结果（NLP v2；语法与共享向量见 `crate::quick_input`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickParse {
    pub title: String,
    /// 日期 token 无显式时刻时归一本地 18:00（与 GPUI 快速添加菜单一致）。
    pub due: Option<i64>,
    /// due 的时刻是否来自显式时刻 token（真时不再套 18:00）。
    pub due_has_time: bool,
    pub priority: i32,
    /// 命中项目标题（未命中且走内联创建扩展时为原词）。
    pub project: Option<String>,
    pub project_id: Option<i64>,
    /// `@标签` 标题（多个去重；写路径按标题解析或新建后挂载）。
    pub labels: Vec<String>,
    pub label_ids: Vec<i64>,
    /// 预计时长（分钟）。
    pub duration_minutes: Option<i64>,
    /// 重复规则（`todo_tasks.repeat_*` 三列子集）。
    pub repeat: Option<crate::quick_input::ParsedRepeat>,
}

/// 快捷视图内新增的默认标记（Tauri `view-create-defaults.ts` 同口径）。
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewCreateDefaults {
    pub due: Option<i64>,
    pub my_day: Option<i64>,
    pub favorite: bool,
}

/// 视图新建默认：我的一天 → 当天零点；今天/计划内 → 当天 18:00；
/// 近7天 → 本周五 18:00（周末 → 周日 18:00）；收藏 → favorite。
/// 其它视图（全部/未完成/已完成）不注入。日期在提交/打开瞬间重算，跨零点不落昨天。
pub fn view_create_defaults(view: crate::state::QuickView, today_zero: i64) -> ViewCreateDefaults {
    const H18: i64 = 18 * 3_600_000;
    match view {
        crate::state::QuickView::MyDay => ViewCreateDefaults {
            my_day: Some(today_zero),
            ..Default::default()
        },
        crate::state::QuickView::Today | crate::state::QuickView::Planned => ViewCreateDefaults {
            due: Some(today_zero + H18),
            ..Default::default()
        },
        crate::state::QuickView::Week => ViewCreateDefaults {
            due: Some(week_default_due(today_zero)),
            ..Default::default()
        },
        crate::state::QuickView::Favorite => ViewCreateDefaults {
            favorite: true,
            ..Default::default()
        },
        _ => ViewCreateDefaults::default(),
    }
}

/// 本周默认截止：周一~周五锚当周周五 18:00；周六/周日锚周日 18:00。
pub fn week_default_due(today_zero: i64) -> i64 {
    use chrono::{Datelike, Local, TimeZone};
    const H18: i64 = 18 * 3_600_000;
    let Some(dt) = Local.timestamp_millis_opt(today_zero).single() else {
        return today_zero + H18;
    };
    let weekday = dt.weekday().num_days_from_monday() as i64; // 周一=0…周日=6
    let days = if weekday <= 4 {
        4 - weekday
    } else {
        6 - weekday
    };
    today_zero + days * 86_400_000 + H18
}

/// 解析快速添加（NLP v2，逐条移植 Tauri `parse-quick-input.ts`；共享向量见
/// `crate::quick_input` 的测试）。无候选表版本保留内联创建语义：未命中的
/// `#项目` / `@标签` 也剥离并回传名称。
pub fn parse_quick(raw: &str, today: i64) -> QuickParse {
    parse_quick_with(raw, today, &[], &[])
}

/// 带项目/标签候选表的解析：命中回传 id（精确优先、其次前缀，与 Tauri 同口径）。
pub fn parse_quick_with(
    raw: &str,
    today: i64,
    projects: &[(i64, String)],
    labels: &[(i64, String)],
) -> QuickParse {
    let today_date = Local
        .timestamp_millis_opt(day_start(today))
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| Local::now().date_naive());
    // 注入日期 + 当前墙钟：跨日与「纯时刻已过顺延明日」都按真实时刻判定。
    let now = today_date.and_time(Local::now().time());
    let parsed = crate::quick_input::parse(
        raw,
        &crate::quick_input::QuickContext {
            projects,
            labels,
            now,
            resolve_unknown: true,
        },
    );
    let due = match parsed.due {
        Some(ms) if !parsed.due_has_time => Some(day_start(ms) + 18 * 3_600_000),
        other => other,
    };
    QuickParse {
        title: parsed.title,
        due,
        due_has_time: parsed.due_has_time,
        priority: parsed.priority,
        project: parsed.project_name,
        project_id: parsed.project_id,
        labels: parsed.label_names,
        label_ids: parsed.label_ids,
        duration_minutes: parsed.duration_minutes,
        repeat: parsed.repeat,
    }
}

#[cfg(test)]
mod quick_tests {
    use super::*;
    use chrono::Timelike;

    fn today() -> i64 {
        day_start(Local::now().timestamp_millis())
    }

    #[test]
    fn parses_today_priority_and_project() {
        let p = parse_quick("写周报 今天 !3 #工作", today());
        assert_eq!(p.title, "写周报");
        assert_eq!(p.priority, 3);
        assert_eq!(p.project.as_deref(), Some("工作"));
        assert_eq!(p.due, Some(day_start(today()) + 18 * 3_600_000));
    }

    #[test]
    fn parses_weekday_as_next_occurrence() {
        let p = parse_quick("复盘 周五", today());
        assert_eq!(p.title, "复盘");
        assert!(p.due.is_some());
        let due = p.due.unwrap();
        assert!(due > day_start(today()));
    }

    #[test]
    fn parses_clock_labels_and_project() {
        let p = parse_quick("开会 明天 14:30 @工作 @工作 #项目 !3", today());
        assert_eq!(p.title, "开会");
        assert_eq!(p.priority, 3);
        assert_eq!(p.project.as_deref(), Some("项目"));
        assert_eq!(p.labels, vec!["工作".to_string()]);
        assert_eq!(
            p.due,
            Some(day_start(today()) + 86_400_000 + 14 * 3_600_000 + 30 * 60_000)
        );
    }

    #[test]
    fn parses_next_week_evening_and_month_day() {
        let p = parse_quick("复盘 下周一 晚上8点", today());
        let due = p.due.expect("due");
        let dt = Local.timestamp_millis_opt(due).single().expect("local");
        assert_eq!(dt.weekday(), chrono::Weekday::Mon);
        assert_eq!(dt.hour(), 20);
        assert_eq!(dt.minute(), 0);

        let p = parse_quick("生日 12月31日", today());
        let due = p.due.expect("due");
        let dt = Local.timestamp_millis_opt(due).single().expect("local");
        assert_eq!(dt.month(), 12);
        assert_eq!(dt.day(), 31);
    }

    #[test]
    fn empty_date_keywords_leave_due_none() {
        let p = parse_quick("随手记", today());
        assert_eq!(p.title, "随手记");
        assert_eq!(p.due, None);
        assert_eq!(p.priority, 0);
    }

    #[test]
    fn quick_parse_keeps_duration_and_repeat() {
        let p = parse_quick("开会 明天 30分钟 每周五 14:30", today());
        assert_eq!(p.title, "开会");
        assert_eq!(p.duration_minutes, Some(30));
        assert!(p.due_has_time);
        let repeat = p.repeat.expect("repeat");
        assert_eq!(
            (repeat.mode, repeat.after, repeat.weekdays),
            (2, 1, 0b010000)
        );
    }

    /// 视图新建默认（Tauri view-create-defaults 同口径）：今天/计划内 18:00、
    /// 近7天 周五 18:00（周末→周日 18:00）、我的一天/收藏标记。
    #[test]
    fn view_create_defaults_match_tauri_semantics() {
        use crate::state::QuickView;
        use chrono::{Local, TimeZone};
        let tuesday = Local
            .with_ymd_and_hms(2026, 12, 15, 0, 0, 0)
            .single()
            .expect("local tz")
            .timestamp_millis();
        let h18 = 18 * 3_600_000;
        assert_eq!(
            view_create_defaults(QuickView::Today, tuesday).due,
            Some(tuesday + h18)
        );
        assert_eq!(
            view_create_defaults(QuickView::Planned, tuesday).due,
            Some(tuesday + h18)
        );
        // 周二 → 本周五 12-18 18:00。
        assert_eq!(
            view_create_defaults(QuickView::Week, tuesday).due,
            Some(tuesday + 3 * 86_400_000 + h18)
        );
        let saturday = tuesday + 4 * 86_400_000;
        // 周六 → 周日 18:00。
        assert_eq!(
            view_create_defaults(QuickView::Week, saturday).due,
            Some(saturday + 86_400_000 + h18)
        );
        assert_eq!(
            view_create_defaults(QuickView::MyDay, tuesday).my_day,
            Some(tuesday)
        );
        assert!(view_create_defaults(QuickView::Favorite, tuesday).favorite);
        assert_eq!(
            view_create_defaults(QuickView::All, tuesday),
            ViewCreateDefaults::default()
        );
    }
}

#[cfg(test)]
mod repeat_draft_tests {
    use super::*;

    #[test]
    fn slots_map_to_core_columns() {
        // UI 六档 → core 五模式：工作日是 weekly + 掩码，不是 core mode 3。
        let workday = RepeatDraft {
            slot: 3,
            ..Default::default()
        };
        let columns = workday.columns();
        assert_eq!((columns.mode, columns.weekdays), (2, 0b0011111));
        assert_eq!(workday.summary(), "工作日");

        assert_eq!(
            RepeatDraft {
                slot: 4,
                ..Default::default()
            }
            .columns()
            .mode,
            3
        );
        assert_eq!(
            RepeatDraft {
                slot: 5,
                ..Default::default()
            }
            .columns()
            .mode,
            4
        );
        assert_eq!(RepeatDraft::default().columns().mode, 0);

        // 反推：core weekly + 工作日掩码落回「工作日」档。
        let back = RepeatDraft::from_columns(2, 1, 0b0011111, 0, 0, 0, 0, 0);
        assert_eq!(back.slot, 3);
    }

    #[test]
    fn monthly_nth_keeps_single_weekday_and_end_condition() {
        let draft = RepeatDraft {
            slot: 4,
            month_mode: 1,
            weekdays: 0b001010,
            nth_week: 6,
            end_type: 2,
            end_param: 3,
            from_done: true,
            ..Default::default()
        };
        let columns = draft.columns();
        assert_eq!(
            (columns.mode, columns.weekdays, columns.nth_week),
            (3, 0b000010, 6)
        );
        assert_eq!(draft.summary(), "每月最后一个周二（按完成日，剩 3 次）");

        // 收敛只取最低位；周期间隔 2 出现在摘要。
        let draft = RepeatDraft {
            slot: 2,
            after: 2,
            weekdays: 0b0010101,
            ..Default::default()
        };
        assert_eq!(draft.summary(), "每 2 周一三五");
        assert_eq!(draft.columns().weekdays, 0b0010101);
    }
}

/// 解析本地时间文本 `YYYY-MM-DD HH:mm` / `YYYY-MM-DD`（缺时刻按 18:00）。
pub fn parse_local_datetime(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let formats = ["%Y-%m-%d %H:%M", "%Y-%m-%d %H:%M:%S", "%Y/%m/%d %H:%M"];
    for fmt in formats {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(raw, fmt) {
            return Local
                .from_local_datetime(&dt)
                .single()
                .map(|dt| dt.timestamp_millis());
        }
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        let dt = date.and_hms_opt(18, 0, 0)?;
        return Local
            .from_local_datetime(&dt)
            .single()
            .map(|dt| dt.timestamp_millis());
    }
    None
}

pub fn format_local_datetime(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// 云端孤儿附件单行体积口径（Tauri `cloud-unused-attachments-selection.ts` 同口径）：
/// 密文体积优先，WebDAV 分片形态拿不到长度时回退本地账本明文体积；两者都缺记 0。
pub fn cloud_item_bytes(cipher_bytes: u64, size_bytes: i64) -> u64 {
    if cipher_bytes > 0 {
        cipher_bytes
    } else {
        size_bytes.max(0) as u64
    }
}

/// 云端孤儿附件形态文案。
pub fn cloud_kind_label(kind: &str) -> &'static str {
    match kind {
        "chunked" => "分片",
        "both" => "整包+分片",
        _ => "整包",
    }
}

/// 云端孤儿附件显示名：账本无原始文件名时用 hash 前 12 位兜底。
pub fn cloud_attachment_label(hash: &str, original_name: &str) -> String {
    let name = original_name.trim();
    if name.is_empty() {
        format!("{}…", hash.chars().take(12).collect::<String>())
    } else {
        name.to_string()
    }
}

/// 云端对象最后修改日期（本地时区 `YYYY-MM-DD`；服务端未给 mtime 时不造假时间）。
pub fn format_cloud_last_modified(secs: i64) -> String {
    if secs <= 0 {
        return "时间未知".to_string();
    }
    Local
        .timestamp_opt(secs, 0)
        .single()
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "时间未知".to_string())
}

/// 已选云端孤儿汇总：`(项数, 字节合计, 是否全选；空清单不算全选)`。
pub fn cloud_selection_summary(
    items: &[orbit_core::api::cloud_sync_api::CloudUnusedAttachmentView],
    selected: &HashSet<String>,
) -> (usize, u64, bool) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    for item in items {
        if !selected.contains(&item.hash) {
            continue;
        }
        count += 1;
        bytes += cloud_item_bytes(item.cipher_bytes, item.size_bytes);
    }
    (count, bytes, !items.is_empty() && count == items.len())
}

/// 云端孤儿删除请求的 hash 列表：`all=true` 取全量，否则只取已勾选项（保持扫描顺序）。
pub fn cloud_delete_hashes(
    items: &[orbit_core::api::cloud_sync_api::CloudUnusedAttachmentView],
    selected: &HashSet<String>,
    all: bool,
) -> Vec<String> {
    items
        .iter()
        .filter(|item| all || selected.contains(&item.hash))
        .map(|item| item.hash.clone())
        .collect()
}

/// 节假日记账状态文案（与 Tauri `holiday-meta.ts` 同口径）：
/// `last_update_ms <= 0` 表示从未成功更新（不把 0 渲染成 1970-01-01）；
/// 连续失败次数 > 0 时附失败提示，旧缓存仍可用。
pub fn holiday_status_text(last_update_ms: i64, failure_count: i32) -> String {
    let mut text = if last_update_ms > 0 {
        format!("上次成功更新：{}", format_local_datetime(last_update_ms))
    } else {
        "尚未成功更新过".to_string()
    };
    if failure_count > 0 {
        text.push_str(&format!(" · 连续失败 {failure_count} 次"));
    }
    text
}

/// Logbook 摘要「最近完成」文案（GPUI `logbook_latest_label`）：今天 / M月d日。
pub fn logbook_latest_label(ms: i64, today_zero: i64) -> String {
    let day = day_start(ms);
    if day == day_start(today_zero) {
        return "今天".to_string();
    }
    Local
        .timestamp_millis_opt(day)
        .single()
        .map(|dt| format!("{}月{}日", dt.month(), dt.day()))
        .unwrap_or_else(|| "更早".to_string())
}

/// Logbook「完成」列时刻（GPUI `logbook_done_clock`）：本地 `HH:mm`，缺失显示 `—`。
pub fn logbook_done_clock(done_at: Option<i64>) -> String {
    done_at.map(format_hm).unwrap_or_else(|| "—".to_string())
}

/// 回收站单条保留期文案（GPUI `logic::trash_expires_label` 同口径）。
pub fn trash_expires_label(deleted_at: Option<i64>, retention_days: i64, now_ms: i64) -> String {
    let Some(deleted_at) = deleted_at else {
        return "—".to_string();
    };
    let deleted_text = format_local_date(deleted_at);
    if retention_days <= 0 {
        return format!("删除于 {deleted_text}");
    }
    let remain_days =
        ((deleted_at + retention_days * 86_400_000 - now_ms) as f64 / 86_400_000.0).ceil() as i64;
    if remain_days <= 0 {
        "即将自动清除".to_string()
    } else {
        format!("{remain_days} 天后自动清除")
    }
}

/// 本地日期串（`YYYY-MM-DD`；重复结束日期草稿用）。
pub fn format_local_date(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// 解析 `YYYY-MM-DD`（本地零点毫秒）；供重复结束日期等纯日期输入。
pub fn parse_local_date(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let date = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
    let dt = date.and_hms_opt(0, 0, 0)?;
    Local
        .from_local_datetime(&dt)
        .single()
        .map(|dt| dt.timestamp_millis())
}

/// 时:分（提醒条正文；与 GPUI `fmt_time` 同口径）。
pub fn format_hm(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "—".to_string())
}

/// 提醒条正文：普通提醒「待办提醒 · HH:MM」；持续提醒附间隔与完成停止语义。
pub fn due_toast_text(row: &orbit_core::api::todo_api::DueReminderRow) -> String {
    let time = format_hm(row.remind_at);
    if row.is_constant != 0 {
        let minutes = (row.constant_interval_ms.max(60_000) / 60_000).max(1);
        format!("持续提醒 · 每 {minutes} 分钟 · 完成后停止 · {time}")
    } else {
        format!("待办提醒 · {time}")
    }
}

/// 持续提醒间隔文案（「每 N 分钟 / 每 N 小时」）。
pub fn format_constant_interval(ms: i64) -> String {
    let minutes = (ms / 60_000).max(1);
    if minutes % 60 == 0 {
        format!("每 {} 小时", minutes / 60)
    } else {
        format!("每 {} 分钟", minutes)
    }
}

/// 提醒相对档（详情与右键菜单同口径，与 GPUI `reminder_presets` 逐字同源）：
/// 结束时 / 截止当天 09:00 / 截止前 1h·30m·15m；同刻去重、按「结束时优先」排序。
pub fn reminder_presets(
    due: Option<i64>,
    start: Option<i64>,
    duration: Option<i64>,
) -> Vec<(String, Option<String>, i64)> {
    let hm = |ms: i64| Some(format_hm(ms));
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
        relative.push(("截止当天 09:00".to_string(), hm(day9), day9));
        for (label, minutes) in [
            ("截止前 1 小时", 60i64),
            ("截止前 30 分钟", 30),
            ("截止前 15 分钟", 15),
        ] {
            let at = due - minutes * 60_000;
            relative.push((label.to_string(), hm(at), at));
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
        relative.insert(0, ("结束时".to_string(), hm(end), end));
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

/// 活动明细 → 「字段 A→B · …」摘要（core `detail.changes`，最多三条；对齐 GPUI
/// `activity_changes`）。
pub fn activity_changes(detail: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(detail).ok()?;
    let changes = value.get("changes")?.as_array()?;
    if changes.is_empty() {
        return None;
    }
    let field_label = |field: &str| -> String {
        match field {
            "title" => "标题",
            "description" => "描述",
            "project_id" => "项目",
            "priority" => "优先级",
            "status" => "状态",
            "done" => "完成",
            "done_at" => "完成时间",
            "due_date" => "截止",
            "start_date" => "开始",
            "percent_done" => "进度",
            "is_favorite" => "收藏",
            "my_day_date" => "我的一天",
            "duration_minutes" => "时长",
            "position" => "排序",
            "is_deleted" => "删除",
            other => other,
        }
        .to_string()
    };
    let shorten = |value: &serde_json::Value| -> String {
        if value.is_null() {
            return "空".to_string();
        }
        let text = value
            .as_str()
            .map(ToString::to_string)
            .unwrap_or_else(|| value.to_string());
        let mut chars = text.chars();
        let head: String = chars.by_ref().take(18).collect();
        if chars.next().is_some() {
            format!("{head}…")
        } else {
            head
        }
    };
    let parts: Vec<String> = changes
        .iter()
        .take(3)
        .map(|change| {
            let field = field_label(change.get("field").and_then(|v| v.as_str()).unwrap_or(""));
            let from = shorten(change.get("from").unwrap_or(&serde_json::Value::Null));
            let to = shorten(change.get("to").unwrap_or(&serde_json::Value::Null));
            format!("{field} {from}→{to}")
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// 相对时间：刚刚 / N 分钟前 / N 小时前 / M月d日。
pub fn format_relative(ms: i64, now: i64) -> String {
    let delta = now.saturating_sub(ms);
    if delta < 60_000 {
        "刚刚".to_string()
    } else if delta < 3_600_000 {
        format!("{} 分钟前", delta / 60_000)
    } else if delta < 86_400_000 {
        format!("{} 小时前", delta / 3_600_000)
    } else {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| format!("{}月{}日", dt.month(), dt.day()))
            .unwrap_or_else(|| "更早".to_string())
    }
}

/// 重复档位：`(mode, after, weekdays)` 的下一档（详情点行循环）。
pub fn next_repeat_preset(current: (i32, i64, i32)) -> (i32, i64, i32) {
    let today_weekday = Local::now().weekday().num_days_from_monday() as i32;
    match current.0 {
        0 => (1, 1, 0),
        1 => (2, 1, 1 << today_weekday),
        2 => {
            if current.2 == 0b11111 {
                (3, 1, 0)
            } else {
                (2, 1, 0b11111)
            }
        }
        3 => (4, 1, 0),
        _ => (0, 1, 0),
    }
}

pub fn repeat_label(mode: i32, weekdays: i32) -> &'static str {
    match mode {
        1 => "每天",
        2 => {
            if weekdays == 0b11111 {
                "工作日"
            } else {
                "每周"
            }
        }
        3 => "每月",
        4 => "每年",
        _ => "不重复",
    }
}

/// 重复编辑器 UI 档位（详情与新建抽屉共用；与 core 模式不是同一根轴）。
pub const REPEAT_SLOTS: [&str; 6] = ["无", "每天", "每周", "工作日", "每月", "每年"];

/// 重复规则草稿：UI 六档 + 高级字段。落库前经 [`RepeatDraft::columns`] 收敛成
/// core 三列（`repeat_mode` 0/1/2/3/4 与 `repeat_weekdays` 掩码）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepeatDraft {
    /// UI 档位：0 无 1 每天 2 每周 3 工作日 4 每月 5 每年。
    pub slot: i32,
    /// 间隔数（≥1）。
    pub after: i64,
    /// 星期掩码 bit0=周一 … bit6=周日（每周/工作日；月「第 N 个周X」复用单 bit）。
    pub weekdays: i32,
    /// 结束条件：0 永不 / 1 按日期 / 2 按次数。
    pub end_type: i32,
    /// 结束参数（日期为本地毫秒末刻；次数为剩余次数）。
    pub end_param: i64,
    /// 从完成日推进。
    pub from_done: bool,
    /// 月重复语义：0 按日号 / 1 第 N 个周X。
    pub month_mode: i32,
    /// 第 N 个（1-5）/ 最后一个（6）。
    pub nth_week: i32,
}

impl Default for RepeatDraft {
    fn default() -> Self {
        Self {
            slot: 0,
            after: 1,
            weekdays: 0,
            end_type: 0,
            end_param: 0,
            from_done: false,
            month_mode: 0,
            nth_week: 0,
        }
    }
}

/// 写库形态（`TodoTaskCreateInput` / `update_todo_task` 的 repeat 八列）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatColumns {
    pub mode: i32,
    pub after: i64,
    pub weekdays: i32,
    pub end_type: i32,
    pub end_param: i64,
    pub from_done: i32,
    pub month_mode: i32,
    pub nth_week: i32,
}

impl RepeatDraft {
    /// 从 core 八列反推草稿（编辑已有任务）：周档掩码恰为工作日时落「工作日」档。
    // 八列就是 core 表的镜像，拆成结构只会多一层搬运。
    #[allow(clippy::too_many_arguments)]
    pub fn from_columns(
        mode: i32,
        after: i64,
        weekdays: i32,
        end_type: i32,
        end_param: i64,
        from_done: i32,
        month_mode: i32,
        nth_week: i32,
    ) -> Self {
        let slot = match mode {
            1 => 1,
            2 if weekdays == 0b0011111 => 3,
            2 => 2,
            3 => 4,
            4 => 5,
            _ => 0,
        };
        Self {
            slot,
            after: after.max(1),
            weekdays,
            end_type: end_type.clamp(0, 2),
            end_param,
            from_done: from_done != 0,
            month_mode: month_mode.clamp(0, 1),
            nth_week: nth_week.clamp(0, 6),
        }
    }

    /// 无重复档位。
    pub fn is_none(&self) -> bool {
        self.slot == 0
    }

    /// 收敛为写库八列；`end_type=1` 的日期参数由调用方先解析成毫秒末刻
    /// （解析失败置 `end_param=0` 即回落「永不」）。
    pub fn columns(&self) -> RepeatColumns {
        let mut out = RepeatColumns {
            mode: 0,
            after: 1,
            weekdays: 0,
            end_type: 0,
            end_param: 0,
            from_done: 0,
            month_mode: 0,
            nth_week: 0,
        };
        if self.slot <= 0 {
            return out;
        }
        out.after = self.after.max(1);
        out.from_done = i32::from(self.from_done);
        match self.slot {
            1 => out.mode = 1,
            2 => {
                out.mode = 2;
                out.weekdays = self.weekdays & 0b111_1111;
            }
            3 => {
                out.mode = 2;
                let mask = self.weekdays & 0b111_1111;
                out.weekdays = if mask == 0 { 0b0011111 } else { mask };
            }
            4 => {
                out.mode = 3;
                if self.month_mode == 1 && self.weekdays & 0b111_1111 != 0 {
                    out.month_mode = 1;
                    out.nth_week = self.nth_week.clamp(1, 6);
                    out.weekdays = self.weekdays & self.weekdays.wrapping_neg(); // 只留最低位
                }
            }
            _ => out.mode = 4,
        }
        match self.end_type {
            1 if self.end_param > 0 => {
                out.end_type = 1;
                out.end_param = self.end_param;
            }
            2 => {
                out.end_type = 2;
                out.end_param = self.end_param.max(1);
            }
            _ => {}
        }
        out
    }

    /// 中文摘要（详情行 / 新建抽屉 / 快速添加 chip 共用；与 Tauri `repeatLabel` 同口径）。
    pub fn summary(&self) -> String {
        if self.slot <= 0 {
            return "不重复".to_string();
        }
        let n = self.after.max(1);
        let base = match self.slot {
            1 => {
                if n == 1 {
                    "每天".to_string()
                } else {
                    format!("每 {n} 天")
                }
            }
            2 | 3 => {
                let mask = if self.slot == 3 && self.weekdays & 0b111_1111 == 0 {
                    0b0011111
                } else {
                    self.weekdays & 0b111_1111
                };
                if self.slot == 3 && mask == 0b0011111 {
                    "工作日".to_string()
                } else {
                    let names = weekday_mask_label(mask);
                    if names.is_empty() {
                        if n == 1 {
                            "每周".to_string()
                        } else {
                            format!("每 {n} 周")
                        }
                    } else if n == 1 {
                        format!("每周{names}")
                    } else {
                        format!("每 {n} 周{names}")
                    }
                }
            }
            4 => {
                let nth = (self.month_mode == 1 && self.weekdays & 0b111_1111 != 0).then(|| {
                    let bit = (0..7)
                        .find(|bit| self.weekdays & (1 << bit) != 0)
                        .unwrap_or(0);
                    let weekday = ["一", "二", "三", "四", "五", "六", "日"][bit];
                    let nth = match self.nth_week.clamp(1, 6) {
                        1 => "第 1 个",
                        2 => "第 2 个",
                        3 => "第 3 个",
                        4 => "第 4 个",
                        5 => "第 5 个",
                        _ => "最后一个",
                    };
                    (nth, weekday)
                });
                match nth {
                    Some((nth, weekday)) if n == 1 => format!("每月{nth}周{weekday}"),
                    Some((nth, weekday)) => format!("每 {n} 个月{nth}周{weekday}"),
                    None if n == 1 => "每月".to_string(),
                    None => format!("每 {n} 个月"),
                }
            }
            _ => {
                if n == 1 {
                    "每年".to_string()
                } else {
                    format!("每 {n} 年")
                }
            }
        };
        let mut suffix = Vec::new();
        if self.from_done {
            suffix.push("按完成日".to_string());
        }
        if self.end_type == 2 && self.end_param > 0 {
            suffix.push(format!("剩 {} 次", self.end_param.max(1)));
        }
        if self.end_type == 1 && self.end_param > 0 {
            suffix.push(format!("至 {}", format_local_date(self.end_param)));
        }
        if suffix.is_empty() {
            base
        } else {
            format!("{base}（{}）", suffix.join("，"))
        }
    }
}

/// 星期掩码 → 「一三五」式紧凑标签（bit0=周一）。
fn weekday_mask_label(mask: i32) -> String {
    let names = ["一", "二", "三", "四", "五", "六", "日"];
    (0..7)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| names[bit])
        .collect()
}

/// 排程偏好的分钟数 → `HH:MM`（规划今天弹层初值）。
pub fn format_hhmm(minute: i64) -> String {
    let minute = minute.clamp(0, 24 * 60);
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// 解析 `HH:MM`（也接受 `H:MM`）；范围 00:00–24:00，失败返回 None。
pub fn parse_hhmm(text: &str) -> Option<i64> {
    let (hour, minute) = text.trim().split_once(':')?;
    let hour: i64 = hour.trim().parse().ok()?;
    let minute: i64 = minute.trim().parse().ok()?;
    if !(0..=24).contains(&hour) || minute >= 60 || (hour == 24 && minute != 0) {
        return None;
    }
    Some(hour * 60 + minute)
}

// ── 项目拖拽落点（侧栏项目树；与 GPUI `project_tree::plan_project_drop` 同口径） ──

/// 右移 ≥ 阈值 = 嵌套为落点子项；左移 ≥ 阈值 = 提升一级；否则同级重排。
pub const DRAG_REPARENT_PX: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectDropKind {
    Reorder,
    Nest,
    Outdent,
}

/// 拖拽落点计划：全量 DFS 序号（本地 id）+ 拖拽项应挂的父 uuid。
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectDropPlan {
    pub kind: ProjectDropKind,
    /// `Reorder` 时原样返回归一化值、不落库；Nest/Outdent 为新的父 uuid。
    pub parent_uuid: Option<String>,
    pub order: Vec<i64>,
}

/// 项目拖拽落点纯函数。
///
/// 数据前提：`projects` 已按 sort_order 排好且 parent_uuid 指向活跃项目（core 写路径
/// 保证无环、无自引用；损坏数据退化为顶层，不递归）。返回的 order 是**未折叠**
/// 全量 DFS 序——折叠只是浏览态，不参与落库。
pub fn plan_project_drop(
    projects: &[orbit_core::models::business::TodoProject],
    active_id: i64,
    over_id: i64,
    delta_x: f32,
) -> Option<ProjectDropPlan> {
    if active_id == over_id {
        return None;
    }
    let normalize = |raw: Option<&str>| -> Option<String> {
        raw.map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let index_by_uuid: std::collections::HashMap<&str, usize> = projects
        .iter()
        .enumerate()
        .map(|(index, project)| (project.uuid.as_str(), index))
        .collect();
    let parents: Vec<Option<usize>> = projects
        .iter()
        .enumerate()
        .map(|(index, project)| {
            project
                .parent_uuid
                .as_deref()
                .and_then(|uuid| index_by_uuid.get(uuid.trim()).copied())
                .filter(|parent| *parent != index)
        })
        .collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); projects.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (index, parent) in parents.iter().enumerate() {
        match parent {
            Some(parent) => children[*parent].push(index),
            None => roots.push(index),
        }
    }
    let id_index: std::collections::HashMap<i64, usize> = projects
        .iter()
        .enumerate()
        .map(|(index, project)| (project.id, index))
        .collect();
    let active_idx = *id_index.get(&active_id)?;
    let over_idx = *id_index.get(&over_id)?;

    fn walk(list: &[usize], children: &[Vec<usize>], depth: usize, out: &mut Vec<(usize, usize)>) {
        for index in list {
            out.push((*index, depth));
            walk(&children[*index], children, depth + 1, out);
        }
    }
    let mut full: Vec<(usize, usize)> = Vec::new();
    walk(&roots, &children, 0, &mut full);
    let dfs_index: std::collections::HashMap<usize, usize> = full
        .iter()
        .enumerate()
        .map(|(pos, (index, _))| (*index, pos))
        .collect();
    let active_pos = *dfs_index.get(&active_idx)?;
    let over_pos = *dfs_index.get(&over_idx)?;
    let active_depth = full[active_pos].1;
    let mut subtree_end = active_pos;
    while subtree_end + 1 < full.len() && full[subtree_end + 1].1 > active_depth {
        subtree_end += 1;
    }
    let over_in_active_subtree = over_pos >= active_pos && over_pos <= subtree_end;

    let active_parent = parents[active_idx];
    let mut old_siblings: Vec<usize> = match active_parent {
        Some(parent) => children[parent].clone(),
        None => roots.clone(),
    };
    old_siblings.retain(|index| *index != active_idx);
    if let Some(parent) = active_parent {
        children[parent] = old_siblings.clone();
    } else {
        roots = old_siblings.clone();
    }

    let over_uuid = normalize(Some(projects[over_idx].uuid.as_str()));
    let mut kind = ProjectDropKind::Reorder;
    let mut parent_uuid = normalize(projects[active_idx].parent_uuid.as_deref());

    if delta_x >= DRAG_REPARENT_PX && over_uuid.is_some() && !over_in_active_subtree {
        kind = ProjectDropKind::Nest;
        parent_uuid = over_uuid;
        // 落到落点子树的末尾（与 GPUI 相同：push 即最后）。
        children[over_idx].push(active_idx);
    } else if delta_x <= -DRAG_REPARENT_PX
        && let Some(parent_idx) = active_parent
    {
        kind = ProjectDropKind::Outdent;
        let grand = parents[parent_idx];
        parent_uuid = grand.and_then(|index| normalize(Some(projects[index].uuid.as_str())));
        let target: &mut Vec<usize> = match grand {
            Some(index) => &mut children[index],
            None => &mut roots,
        };
        let insert_at = target
            .iter()
            .position(|index| *index == parent_idx)
            .map(|pos| pos + 1)
            .unwrap_or(target.len());
        target.insert(insert_at, active_idx);
    } else {
        let mut next = old_siblings;
        let insert_at = if active_pos < over_pos {
            let mut anchor: Option<usize> = None;
            for (pos, sibling) in next.iter().enumerate() {
                if dfs_index.get(sibling).copied().unwrap_or(0) <= over_pos {
                    anchor = Some(pos);
                }
            }
            anchor.map(|pos| pos + 1).unwrap_or(0)
        } else {
            next.iter()
                .position(|sibling| {
                    dfs_index.get(sibling).copied().unwrap_or(usize::MAX) >= over_pos
                })
                .unwrap_or(next.len())
        };
        next.insert(insert_at, active_idx);
        let target: &mut Vec<usize> = match active_parent {
            Some(index) => &mut children[index],
            None => &mut roots,
        };
        *target = next;
    }

    let mut ordered: Vec<(usize, usize)> = Vec::new();
    walk(&roots, &children, 0, &mut ordered);
    Some(ProjectDropPlan {
        kind,
        parent_uuid,
        order: ordered
            .into_iter()
            .map(|(index, _)| projects[index].id)
            .collect(),
    })
}

#[cfg(test)]
mod r9_logic_tests {
    use super::*;
    use orbit_core::models::business::TodoProject;

    fn project(id: i64, parent: Option<i64>, sort: f64) -> TodoProject {
        TodoProject {
            id,
            uuid: format!("u{id}"),
            title: format!("项目{id}"),
            description: None,
            hex_color: "#4E8CFF".to_string(),
            sort_order: sort,
            parent_uuid: parent.map(|parent| format!("u{parent}")),
            review_interval_days: None,
            review_last_at: None,
            review_snooze_until: None,
            is_archived: 0,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        }
    }

    #[test]
    fn project_drop_reorders_within_siblings() {
        let projects = vec![
            project(1, None, 1.0),
            project(2, None, 2.0),
            project(3, None, 3.0),
        ];
        let plan = plan_project_drop(&projects, 1, 3, 0.0).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Reorder);
        assert_eq!(plan.order, vec![2, 3, 1]);
        assert_eq!(plan.parent_uuid, None);
    }

    #[test]
    fn project_drop_nests_under_target() {
        let projects = vec![project(1, None, 1.0), project(2, None, 2.0)];
        let plan = plan_project_drop(&projects, 2, 1, DRAG_REPARENT_PX).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Nest);
        assert_eq!(plan.parent_uuid.as_deref(), Some("u1"));
        assert_eq!(plan.order, vec![1, 2]);
    }

    #[test]
    fn project_drop_rejects_nesting_into_own_subtree() {
        let projects = vec![project(1, None, 1.0), project(2, Some(1), 2.0)];
        // 把 1 拖到自己的子项 2 上：嵌套被拒，退化为同级重排（顺序不变）。
        let plan = plan_project_drop(&projects, 1, 2, DRAG_REPARENT_PX).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Reorder);
        assert_eq!(plan.order, vec![1, 2]);
    }

    #[test]
    fn project_drop_outdents_to_grandparent() {
        let projects = vec![
            project(1, None, 1.0),
            project(2, None, 2.0),
            project(3, Some(2), 3.0),
        ];
        let plan = plan_project_drop(&projects, 3, 2, -DRAG_REPARENT_PX).unwrap();
        assert_eq!(plan.kind, ProjectDropKind::Outdent);
        assert_eq!(plan.parent_uuid, None);
        assert_eq!(plan.order, vec![1, 2, 3]);
    }

    #[test]
    fn hhmm_round_trips_and_rejects_invalid() {
        assert_eq!(parse_hhmm("09:05"), Some(545));
        assert_eq!(format_hhmm(545), "09:05");
        assert_eq!(parse_hhmm("24:00"), Some(1440));
        assert_eq!(parse_hhmm("24:01"), None);
        assert_eq!(parse_hhmm("9:60"), None);
        assert_eq!(parse_hhmm("noon"), None);
    }

    /// 状态位集：done 兼容 done 标志与 status='done'，doing 单列，未知状态回落待办。
    #[test]
    fn status_bit_maps_three_states() {
        let task = |done: bool, status: &str| TaskRef {
            idx: 0,
            row_idx: 0,
            id: 1,
            title: std::sync::Arc::from("t"),
            title_lower: None,
            done,
            due: None,
            due_text: "—".into(),
            start: None,
            done_at: None,
            my_day: None,
            my_day_today: false,
            project: None,
            priority: 0,
            favorite: false,
            position: 0.0,
            duration_minutes: None,
            status: std::sync::Arc::from(status),
            created_at: 0,
            updated_at: 0,
            percent_done: 0.0,
            repeat_mode: 0,
            has_description: false,
        };
        assert_eq!(status_bit(&task(false, "pending")), 1);
        assert_eq!(status_bit(&task(false, "doing")), 2);
        assert_eq!(
            status_bit(&task(true, "pending")),
            4,
            "done 标志优先于 status"
        );
        assert_eq!(status_bit(&task(false, "done")), 4);
        assert_eq!(status_bit(&task(false, "unknown")), 1, "未知状态回落待办");
        // 位集组合：待办 + 进行中 = 未完成档。
        let set = status_bit(&task(false, "pending")) | status_bit(&task(false, "doing"));
        assert_eq!(set, 3);
    }

    /// 定时同步间隔档位：存量值映射最近档，超上限落最大档。
    #[test]
    fn sync_interval_index_maps_to_nearest_step() {
        assert_eq!(sync_interval_index(0), 0);
        assert_eq!(sync_interval_index(10), 0);
        assert_eq!(sync_interval_index(11), 1);
        assert_eq!(sync_interval_index(30), 1);
        assert_eq!(sync_interval_index(120), 3);
        assert_eq!(sync_interval_index(360), 4);
        assert_eq!(sync_interval_index(10_000), 4);
    }

    fn item(
        done: i32,
        done_at: Option<i64>,
        due: Option<i64>,
        duration: Option<i64>,
    ) -> TodoTaskListItem {
        TodoTaskListItem {
            id: 1,
            title: "t".to_string(),
            description: None,
            project_id: None,
            priority: 0,
            status: if done == 1 { "done" } else { "pending" }.to_string(),
            done,
            done_at,
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: duration,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    /// 今日条：今日完成计数（本地日界）+ 今日截止未完成任务的时长和；逾期不计。
    #[test]
    fn today_load_aggregates_done_and_scheduled_minutes() {
        let day = day_start(local_today_zero());
        let tasks = vec![
            item(1, Some(day + 3_600_000), None, None),
            item(1, Some(day - 1), None, None), // 昨天完成，不计
            item(0, None, Some(day + 40_000_000), Some(90)),
            item(0, None, Some(day - 40_000_000), Some(120)), // 逾期，不计
            item(0, None, Some(day + 40_000_000), None),      // 无时长，不计
        ];
        let load = today_load(&tasks);
        assert_eq!(load.done_today, 1);
        assert_eq!(load.load_minutes, 90);
    }

    /// 容量档：未设预算 → unknown；≥80% 偏紧；≥100% 超载并给超出量。
    #[test]
    fn capacity_status_three_levels() {
        assert_eq!(capacity_status(300, None), (CapacityLevel::Unknown, 0));
        assert_eq!(capacity_status(300, Some(0)), (CapacityLevel::Unknown, 0));
        assert_eq!(capacity_status(300, Some(480)), (CapacityLevel::Ok, 0));
        assert_eq!(capacity_status(384, Some(480)), (CapacityLevel::Tight, 0));
        assert_eq!(capacity_status(480, Some(480)), (CapacityLevel::Over, 0));
        assert_eq!(capacity_status(510, Some(480)), (CapacityLevel::Over, 30));
        assert_eq!(format_minutes_short(480), "8h");
        assert_eq!(format_minutes_short(510), "8h30m");
        assert_eq!(format_minutes_short(45), "45m");
        assert_eq!(capacity_hint(540, Some(480)), "今日已排 9h · 超出 1h");
        assert_eq!(capacity_hint(480, Some(480)), "今日已排 8h · 已排满");
        assert_eq!(capacity_hint(300, None), "今日已排 5h");
    }

    /// 预算输入解析：空/0/非法 = 未设；上限 1440。
    #[test]
    fn capacity_budget_parsing() {
        assert_eq!(parse_capacity_budget(""), None);
        assert_eq!(parse_capacity_budget("0"), None);
        assert_eq!(parse_capacity_budget("abc"), None);
        assert_eq!(parse_capacity_budget("480"), Some(480));
        assert_eq!(parse_capacity_budget(" 9999 "), Some(1440));
    }

    /// 批量移动项目尾序：排除被移动任务自身，接在目标项目最大 position 之后，顺序稳定递增。
    #[test]
    fn batch_project_positions_append_after_target_tail() {
        let mut existing = item(0, None, None, None);
        existing.id = 10;
        existing.project_id = Some(2);
        existing.position = 4.0;
        let mut selected = item(0, None, None, None);
        selected.id = 1;
        selected.project_id = Some(2);
        selected.position = 99.0;
        let mut other = item(0, None, None, None);
        other.id = 11;
        other.project_id = Some(1);
        other.position = 500.0;
        let tasks = vec![existing, selected.clone(), other];

        let plan = plan_batch_project_positions(&[1, 2], Some(2), &tasks);
        assert_eq!(
            plan.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert!(plan[0].1 > 4.0, "必须接在目标项目现有尾序之后");
        assert!(plan[1].1 > plan[0].1, "多条移动顺序严格递增");

        // 空目标项目从 0 起步；目标项目仅有被移动任务时也按同一游标规则。
        let plan_empty = plan_batch_project_positions(&[1, 2], None, &tasks);
        assert_eq!(plan_empty[0].1, 50_000.0);
        assert!(plan_empty[1].1 > plan_empty[0].1);
    }

    fn folder_project(
        id: i64,
        uuid: &str,
        title: &str,
        parent: Option<&str>,
    ) -> orbit_core::models::business::TodoProject {
        orbit_core::models::business::TodoProject {
            id,
            uuid: uuid.to_string(),
            title: title.to_string(),
            description: None,
            hex_color: "#3B82F6".to_string(),
            sort_order: id as f64,
            parent_uuid: parent.map(str::to_string),
            review_interval_days: None,
            review_last_at: None,
            review_snooze_until: None,
            is_archived: 0,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        }
    }

    /// 上级候选：编辑 A 时排除 A 与其孙辈；路径标签带祖先；孤儿按顶层。
    #[test]
    fn parent_candidates_exclude_self_and_descendants() {
        let projects = vec![
            folder_project(1, "a", "工作", None),
            folder_project(2, "b", "项目", Some("a")),
            folder_project(3, "c", "子项", Some("b")),
            folder_project(4, "d", "生活", None),
            folder_project(5, "e", "孤儿", Some("missing")),
        ];
        let edit_a = parent_folder_candidates(&projects, Some("a"));
        let uuids: Vec<&str> = edit_a.iter().map(|(uuid, _)| uuid.as_str()).collect();
        assert_eq!(uuids, ["d", "e"]);
        assert_eq!(edit_a[0].1, "生活");
        assert_eq!(edit_a[1].1, "孤儿");

        let new_project = parent_folder_candidates(&projects, None);
        assert_eq!(new_project.len(), 5);
        assert_eq!(new_project[1].1, "工作 / 项目");
        assert_eq!(new_project[2].1, "工作 / 项目 / 子项");
    }

    /// 存量环不应死循环：环内节点退回标题作标签，候选照常返回。
    #[test]
    fn parent_candidates_survive_existing_cycle() {
        let projects = vec![
            folder_project(1, "a", "A", Some("b")),
            folder_project(2, "b", "B", Some("a")),
        ];
        let candidates = parent_folder_candidates(&projects, Some("a"));
        // A 与 B 互为祖先/后代，全部排除（不允许把环接得更深）。
        assert!(candidates.is_empty());
    }

    fn recent_item(id: i64, title: &str, updated_at: i64, deleted: i32) -> TodoTaskListItem {
        let mut row = item(0, None, None, None);
        row.id = id;
        row.title = title.to_string();
        row.updated_at = updated_at;
        row.is_deleted = deleted;
        row
    }

    /// 星期分布：本地时区周一..周日七档；0 / 负值（未完成）跳过。
    #[test]
    fn weekday_counts_buckets_local_weekdays() {
        let monday = chrono::Local
            .with_ymd_and_hms(2024, 1, 1, 12, 0, 0)
            .unwrap()
            .timestamp_millis();
        let sunday = chrono::Local
            .with_ymd_and_hms(2024, 1, 7, 12, 0, 0)
            .unwrap()
            .timestamp_millis();
        let next_monday = chrono::Local
            .with_ymd_and_hms(2024, 1, 8, 12, 0, 0)
            .unwrap()
            .timestamp_millis();
        assert_eq!(
            weekday_counts([monday, sunday, next_monday, 0, -1]),
            [2, 0, 0, 0, 0, 0, 1]
        );
    }

    /// 最近任务：过滤软删/空标题，updated_at 降序；同刻按 id 升序保证稳定。
    #[test]
    fn recent_tasks_filter_sort_and_limit() {
        let tasks = vec![
            recent_item(1, "旧", 100, 0),
            recent_item(2, "新", 300, 0),
            recent_item(3, "已删", 999, 1),
            recent_item(4, "   ", 500, 0),
            recent_item(5, "并列", 100, 0),
        ];
        let all = recent_tasks(&tasks, 5);
        assert_eq!(
            all,
            vec![
                (2, "新".to_string()),
                (1, "旧".to_string()),
                (5, "并列".to_string())
            ]
        );
        assert_eq!(recent_tasks(&tasks, 1), vec![(2, "新".to_string())]);
    }

    /// 批量改期：保留原时刻；零点/无截止归 18:00。
    #[test]
    fn due_on_day_keeps_time_or_normalizes() {
        use chrono::TimeZone;
        let day = Local
            .with_ymd_and_hms(2026, 12, 14, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        let nine = 9 * 3_600_000;
        let eighteen = 18 * 3_600_000;
        assert_eq!(due_on_day(Some(day + nine), day), day + nine);
        assert_eq!(
            due_on_day(Some(day), day + 86_400_000),
            day + 86_400_000 + eighteen
        );
        assert_eq!(due_on_day(None, day), day + eighteen);
    }

    /// 行内提醒徽标口径：未来最近 / 全过期最早 / 完成态不警示（Tauri reminder-meta 同款）。
    #[test]
    fn display_reminder_picks_future_nearest_or_earliest_past() {
        use orbit_core::api::todo_api::ProjectedReminder;
        let row = |id: i64, at: i64| ProjectedReminder { id, remind_at: at };
        assert!(display_reminder(&[], 1_000, false).is_none());
        // 有未来：取最近未来一条，未到期不警示。
        let rows = [row(1, 900), row(2, 5_000), row(3, 2_000)];
        assert_eq!(display_reminder(&rows, 1_000, false), Some((2_000, false)));
        // 全部过期：取最早一条并警示。
        let rows = [row(1, 900), row(2, 1_000)];
        assert_eq!(display_reminder(&rows, 1_500, false), Some((900, true)));
        // 完成实例不警示（沿用同一选取）。
        assert_eq!(display_reminder(&rows, 1_500, true), Some((900, false)));
        // 恰好在 now 的提醒按已到期处理（未来要求严格大于 now）。
        let rows = [row(1, 1_000)];
        assert_eq!(display_reminder(&rows, 1_000, false), Some((1_000, true)));
    }

    /// 活动明细 diff：解析 core `detail.changes` 并截断（最多 3 条、值 18 字）。
    #[test]
    fn activity_changes_parses_and_truncates() {
        let detail = r#"{"fields":["title","priority"],"changes":[
            {"field":"title","from":"旧标题","to":"新标题"},
            {"field":"priority","from":1,"to":4}
        ]}"#;
        let summary = activity_changes(detail).expect("changes");
        assert_eq!(summary, "标题 旧标题→新标题 · 优先级 1→4");
        assert!(activity_changes("{}").is_none());
        assert!(activity_changes("not json").is_none());
        let long = r#"{"changes":[{"field":"description","from":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","to":null}]}"#;
        let summary = activity_changes(long).expect("long");
        assert_eq!(summary, "描述 aaaaaaaaaaaaaaaaaa…→空");
    }

    /// 热力图色阶：effectiveMax 至少 4，四档边界与 Tauri `heatLevel` 一致。
    #[test]
    fn heat_level_quantizes_with_floor_at_four() {
        assert_eq!(heat_level(0, 10), 0);
        assert_eq!(heat_level(1, 0), 0);
        // 少量完成（max=1..4）映射到浅档。
        assert_eq!(heat_level(1, 1), 1);
        assert_eq!(heat_level(2, 2), 2);
        // effectiveMax = max(max, 4) 后按 25/50/75% 分档。
        assert_eq!(heat_level(1, 8), 1);
        assert_eq!(heat_level(2, 8), 1);
        assert_eq!(heat_level(3, 8), 2);
        assert_eq!(heat_level(4, 8), 2);
        assert_eq!(heat_level(5, 8), 3);
        assert_eq!(heat_level(6, 8), 3);
        assert_eq!(heat_level(7, 8), 4);
        assert_eq!(heat_level(8, 8), 4);
    }

    /// 热力图月份刻度：某月首日所在列、最小 4 列距过滤重叠（Tauri 同口径）。
    #[test]
    fn heatmap_month_labels_mark_month_starts_with_min_gap() {
        // 2026-01-01 是周四：start_weekday = 3 → 列 0。
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).expect("date");
        let end = NaiveDate::from_ymd_opt(2026, 3, 31).expect("date");
        let labels = heatmap_month_labels(start, end);
        assert_eq!(
            labels,
            vec![
                (0, "1月".to_string()),
                (4, "2月".to_string()),
                (8, "3月".to_string())
            ]
        );
        // 短窗口：2 月 25 日（周三）起窗，3 月 1 日落在同一列 → 重叠被滤掉。
        let labels = heatmap_month_labels(
            NaiveDate::from_ymd_opt(2026, 2, 25).expect("date"),
            NaiveDate::from_ymd_opt(2026, 3, 3).expect("date"),
        );
        assert_eq!(labels, vec![(0, "2月".to_string())]);
        // 相邻月份落在同一列（列距 < 4）时只保留先出现的标签。
        let close = heatmap_month_labels(
            NaiveDate::from_ymd_opt(2026, 1, 29).expect("date"),
            NaiveDate::from_ymd_opt(2026, 2, 5).expect("date"),
        );
        assert_eq!(close, vec![(0, "1月".to_string())]);
        // 倒序窗口为空。
        assert!(heatmap_month_labels(end, start).is_empty());
    }

    /// spinner 节流：60Hz 栅格内不重提交（高刷屏省重绘），跨栅格才重绘。
    #[test]
    fn spinner_frame_due_quantizes_to_60hz() {
        assert!(!spinner_frame_due(10.0, 10.010));
        assert!(spinner_frame_due(10.0, 10.0167));
        assert!(spinner_frame_due(0.0, 0.1));
    }

    /// 节假日记账：从未成功不渲染 1970，失败次数附提示（Tauri holiday-meta 同款）。
    #[test]
    fn holiday_status_text_handles_never_and_failures() {
        assert_eq!(holiday_status_text(0, 0), "尚未成功更新过");
        assert_eq!(holiday_status_text(0, 2), "尚未成功更新过 · 连续失败 2 次");
        let stamp = Local
            .with_ymd_and_hms(2026, 12, 17, 3, 49, 0)
            .single()
            .expect("local datetime")
            .timestamp_millis();
        assert_eq!(
            holiday_status_text(stamp, 0),
            "上次成功更新：2026-12-17 03:49"
        );
        assert_eq!(
            holiday_status_text(stamp, 1),
            "上次成功更新：2026-12-17 03:49 · 连续失败 1 次"
        );
    }

    /// 窄窗自动折叠 + 手动覆盖优先（Tauri sidebar-collapsed.ts 同口径）。
    #[test]
    fn sidebar_collapsed_manual_override_and_narrow_breakpoint() {
        assert!(!resolve_sidebar_collapsed(None, 1280.0));
        assert!(resolve_sidebar_collapsed(None, 1023.0));
        assert!(!resolve_sidebar_collapsed(Some(false), 900.0));
        assert!(resolve_sidebar_collapsed(Some(true), 1280.0));
    }

    #[test]
    fn sidebar_ungrouped_insert_index_after_predecessor() {
        assert_eq!(sidebar_ungrouped_insert_index(&[10, 20], None), 0);
        assert_eq!(sidebar_ungrouped_insert_index(&[10, 20], Some(10)), 1);
        assert_eq!(sidebar_ungrouped_insert_index(&[10, 20], Some(20)), 2);
        assert_eq!(sidebar_ungrouped_insert_index(&[10, 20], Some(99)), 0);
    }

    #[test]
    fn sidebar_reorder_moves_ungrouped_and_records_predecessor() {
        let seq = vec![SIDEBAR_UNGROUPED_ID, 10, 20, 30];
        let (next, after) = plan_sidebar_reorder(&seq, SIDEBAR_UNGROUPED_ID, 20).expect("plan");
        assert_eq!(next, vec![10, 20, SIDEBAR_UNGROUPED_ID, 30]);
        assert_eq!(after, Some(20));
        let (next, after) = plan_sidebar_reorder(&seq, 30, SIDEBAR_UNGROUPED_ID).expect("plan");
        assert_eq!(next, vec![30, SIDEBAR_UNGROUPED_ID, 10, 20]);
        assert_eq!(after, Some(30), "未分组前驱 = 拖到它之前的项目");
        let (_, after) = plan_sidebar_reorder(&seq, 10, 20).expect("plan");
        assert_eq!(after, None, "未分组仍在最前时无前驱");
        assert!(plan_sidebar_reorder(&seq, 10, 10).is_none());
    }

    /// 右键截止快捷档：相对时间、已过 22:00 隐藏今晚、明天/下周一 09:00。
    #[test]
    fn quick_due_time_options_mirror_tauri_and_hide_past_tonight() {
        let morning = Local
            .with_ymd_and_hms(2026, 12, 21, 10, 0, 0)
            .single()
            .expect("dt");
        let options = quick_due_time_options(morning.timestamp_millis());
        let keys: Vec<&str> = options.iter().map(|(key, ..)| *key).collect();
        assert_eq!(keys, vec!["in1h", "tonight", "tomorrow", "nextWeek"]);
        assert_eq!(options[0].1, "一小时后（11:00）");
        assert_eq!(options[1].1, "今天晚些时候（22:00）");
        assert_eq!(options[2].1, "明天（周二 09:00）");
        assert_eq!(options[3].1, "下周（周一 09:00）");
        let late = Local
            .with_ymd_and_hms(2026, 12, 21, 22, 30, 0)
            .single()
            .expect("dt");
        let late_options = quick_due_time_options(late.timestamp_millis());
        let late_keys: Vec<&str> = late_options.iter().map(|(key, ..)| *key).collect();
        assert!(!late_keys.contains(&"tonight"));
        let tomorrow = Local
            .timestamp_millis_opt(options[2].2)
            .single()
            .expect("dt");
        assert_eq!(
            tomorrow.format("%Y-%m-%d %H:%M").to_string(),
            "2026-12-22 09:00"
        );
        let next_monday = Local
            .timestamp_millis_opt(options[3].2)
            .single()
            .expect("dt");
        assert_eq!(
            next_monday.format("%Y-%m-%d %H:%M").to_string(),
            "2026-12-28 09:00"
        );
    }
    #[test]
    fn snooze_target_anchors_expired_reminders_to_now() {
        assert_eq!(
            snooze_target_ms(1_000, 1_000 + 600_000, 10),
            1_000 + 1_200_000
        );
        assert_eq!(snooze_target_ms(1_000, 5_000, 10), 5_000 + 600_000);
        assert_eq!(snooze_target_ms(9_000, 5_000, 30), 9_000 + 1_800_000);
    }

    /// 云端孤儿附件展示/汇总纯函数（对齐 Tauri cloud-unused-attachments-selection.ts）。
    #[test]
    fn cloud_orphan_labels_and_selection_summary_match_tauri() {
        use orbit_core::api::cloud_sync_api::CloudUnusedAttachmentView;

        let make = |hash: &str, cipher: u64, size: i64, kind: &str, name: &str| {
            CloudUnusedAttachmentView {
                hash: hash.to_string(),
                cipher_bytes: cipher,
                last_modified: 0,
                kind: kind.to_string(),
                original_name: name.to_string(),
                size_bytes: size,
                is_local_cached: 0,
                is_uploaded: 0,
            }
        };
        let items = vec![
            make("abcdef1234567890", 2048, 4096, "whole", "设计稿.png"),
            make("fedcba0987654321", 0, 1024, "chunked", ""),
            make("0123456789abcdef", 0, 0, "both", "   "),
        ];
        assert_eq!(cloud_item_bytes(2048, 4096), 2048, "密文优先");
        assert_eq!(cloud_item_bytes(0, 1024), 1024, "缺密文回退明文");
        assert_eq!(cloud_item_bytes(0, -1), 0, "负值记 0");
        assert_eq!(cloud_kind_label("chunked"), "分片");
        assert_eq!(cloud_kind_label("both"), "整包+分片");
        assert_eq!(cloud_kind_label("weird"), "整包");
        assert_eq!(
            cloud_attachment_label("abcdef1234567890", " 设计稿.png "),
            "设计稿.png"
        );
        assert_eq!(
            cloud_attachment_label("abcdef1234567890", "  "),
            "abcdef123456…"
        );
        assert_eq!(format_cloud_last_modified(0), "时间未知");
        assert_eq!(format_cloud_last_modified(-5), "时间未知");
        let expected = Local
            .with_ymd_and_hms(2026, 12, 21, 8, 0, 0)
            .single()
            .expect("dt")
            .timestamp();
        assert_eq!(format_cloud_last_modified(expected), "2026-12-21");

        let mut selected = HashSet::new();
        assert_eq!(cloud_selection_summary(&items, &selected), (0, 0, false));
        selected.insert("abcdef1234567890".to_string());
        selected.insert("fedcba0987654321".to_string());
        assert_eq!(cloud_selection_summary(&items, &selected), (2, 3072, false));
        selected.insert("0123456789abcdef".to_string());
        assert_eq!(cloud_selection_summary(&items, &selected), (3, 3072, true));
        assert_eq!(
            cloud_selection_summary(&[], &selected),
            (0, 0, false),
            "空清单不算全选"
        );
        selected.remove("fedcba0987654321");
        assert_eq!(
            cloud_delete_hashes(&items, &selected, false),
            vec!["abcdef1234567890", "0123456789abcdef"]
        );
        assert_eq!(
            cloud_delete_hashes(&items, &selected, true),
            vec!["abcdef1234567890", "fedcba0987654321", "0123456789abcdef"]
        );
    }
}

#[cfg(test)]
mod compact_row_tests {
    use super::*;

    /// 100k 大库两份行表（平铺 + 折叠）常驻成本回归守卫：
    /// 分组头必须装箱，`ListRow` 保持单指针 + 判别位大小（16B），不得回涨到 64B。
    #[test]
    fn list_row_enum_stays_compact() {
        assert!(
            std::mem::size_of::<ListRow>() <= 16,
            "ListRow 回涨到 {}B（应 <=16B）；分组头载荷必须继续 Box 装箱",
            std::mem::size_of::<ListRow>()
        );
        let row = ListRow::header("done-1", "今天", 3, HeaderKind::DoneDay);
        match row {
            ListRow::Header(header) => {
                assert_eq!(header.key, "done-1");
                assert_eq!(header.count, 3);
            }
            _ => panic!("expected header"),
        }
    }
}

#[cfg(test)]
mod task_count_delta_fn_tests {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    fn task(
        id: i64,
        done: bool,
        done_at: Option<i64>,
        due: Option<i64>,
        my_day: Option<i64>,
        favorite: bool,
        project: Option<i64>,
        duration_minutes: Option<i64>,
    ) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: format!("任务 {id}"),
            description: None,
            project_id: project,
            priority: 0,
            status: if done {
                "done".to_string()
            } else {
                "pending".to_string()
            },
            done: i32::from(done),
            done_at,
            due_date: due,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: id as f64,
            is_favorite: i32::from(favorite),
            my_day_date: my_day,
            duration_minutes,
            is_deleted: 0,
            created_at: 1_000,
            updated_at: 1_000,
        }
    }

    /// 全表口径计数（测试基准，与 `Snapshot::recompute_counts` 同式）。
    #[derive(Debug, PartialEq, Eq)]
    struct FullScan {
        done: i64,
        undone: i64,
        today: i64,
        week: i64,
        favorite: i64,
        myday: i64,
        planned: i64,
        ungrouped: i64,
        projects: HashMap<i64, i64>,
        today_done: i64,
        load_minutes: i64,
    }

    fn full_scan(tasks: &[TodoTaskListItem], today: i64) -> FullScan {
        let mut out = FullScan {
            done: 0,
            undone: 0,
            today: 0,
            week: 0,
            favorite: 0,
            myday: 0,
            planned: 0,
            ungrouped: 0,
            projects: HashMap::new(),
            today_done: 0,
            load_minutes: 0,
        };
        for t in tasks {
            if t.done != 0 {
                out.done += 1;
                if t.done_at
                    .is_some_and(|at| at >= today && at < today + 86_400_000)
                {
                    out.today_done += 1;
                }
                continue;
            }
            out.undone += 1;
            if t.my_day_date == Some(today) {
                out.myday += 1;
            }
            if t.due_date.is_some() {
                out.planned += 1;
            }
            if t.due_date.is_some_and(|due| due < today + 86_400_000) {
                out.today += 1;
            }
            if t.due_date.is_some_and(|due| due < today + 7 * 86_400_000) {
                out.week += 1;
            }
            if t.is_favorite != 0 {
                out.favorite += 1;
            }
            match t.project_id {
                Some(id) => *out.projects.entry(id).or_insert(0) += 1,
                None => out.ungrouped += 1,
            }
            if t.due_date
                .is_some_and(|due| due >= today && due < today + 86_400_000)
                && let Some(minutes) = t.duration_minutes
                && minutes > 0
            {
                out.load_minutes += minutes;
            }
        }
        out
    }

    /// 增量差量累积与全表口径逐项一致（含跨日/项目迁移/收藏/我的一天/今日容量）。
    #[test]
    fn task_count_delta_accumulates_to_full_scan() {
        let today = local_today_zero();
        let tomorrow = today + 86_400_000;
        let next_week = today + 8 * 86_400_000;
        let old = task(
            1,
            false,
            None,
            Some(today + 3_600_000),
            Some(today),
            true,
            Some(7),
            Some(90),
        );
        let new = task(
            1,
            true,
            Some(today + 1_000),
            Some(today + 3_600_000),
            Some(today),
            true,
            Some(7),
            Some(90),
        );
        let moving = task(2, false, None, Some(tomorrow), None, false, None, Some(30));
        let moved = task(
            2,
            false,
            None,
            Some(next_week),
            Some(today),
            true,
            Some(9),
            Some(30),
        );
        let delta1 = task_count_delta(
            Some(TaskCountFact::of(&old)),
            Some(TaskCountFact::of(&new)),
            today,
        );
        let delta2 = task_count_delta(
            Some(TaskCountFact::of(&moving)),
            Some(TaskCountFact::of(&moved)),
            today,
        );

        let before = full_scan(&[old.clone(), moving.clone()], today);
        let after = full_scan(&[new, moved], today);
        let (mut delta_done, mut delta_undone, mut delta_today, mut delta_week) =
            (0i64, 0i64, 0i64, 0i64);
        let (mut delta_fav, mut delta_myday, mut delta_planned, mut delta_ungrouped) =
            (0i64, 0i64, 0i64, 0i64);
        let (mut delta_today_done, mut delta_load) = (0i64, 0i64);
        let mut delta_projects: HashMap<i64, i64> = HashMap::new();
        for d in [&delta1, &delta2] {
            delta_done += d.done;
            delta_undone += d.undone;
            delta_today += d.today;
            delta_week += d.week;
            delta_fav += d.favorite;
            delta_myday += d.myday;
            delta_planned += d.planned;
            delta_ungrouped += d.ungrouped;
            delta_today_done += d.today_done;
            delta_load += d.today_load_minutes;
            if let Some(id) = d.old_project {
                *delta_projects.entry(id).or_insert(0) -= 1;
            }
            if let Some(id) = d.new_project {
                *delta_projects.entry(id).or_insert(0) += 1;
            }
        }
        delta_projects.retain(|_, v| *v != 0);
        // 初始 + 差量 = 全表结果（逐字段断言）。
        assert_eq!(before.done + delta_done, after.done);
        assert_eq!(before.undone + delta_undone, after.undone);
        assert_eq!(before.today + delta_today, after.today);
        assert_eq!(before.week + delta_week, after.week);
        assert_eq!(before.favorite + delta_fav, after.favorite);
        assert_eq!(before.myday + delta_myday, after.myday);
        assert_eq!(before.planned + delta_planned, after.planned);
        assert_eq!(before.ungrouped + delta_ungrouped, after.ungrouped);
        assert_eq!(before.today_done + delta_today_done, after.today_done);
        assert_eq!(before.load_minutes + delta_load, after.load_minutes);
        // 项目未完成计数：把初始表按差量表调整后与 after 的未完成项目表一致。
        let mut adjusted = before.projects.clone();
        for (id, change) in &delta_projects {
            let entry = adjusted.entry(*id).or_insert(0);
            *entry += *change;
        }
        adjusted.retain(|_, v| *v != 0);
        assert_eq!(adjusted, after.projects);
    }

    /// 日界缓存与 UTC 毫秒直读结果自洽（快路径不漂移，仍落在当天窗口内）。
    #[test]
    fn local_today_zero_cache_and_now_ms_stay_consistent() {
        let zero = local_today_zero();
        assert_eq!(zero.rem_euclid(1000), 0, "本地零点必须是整秒");
        let now = now_ms();
        assert!(
            now >= zero && now < zero + 86_400_000,
            "now 必须落在今天窗口内"
        );
        assert_eq!(local_today_zero(), zero, "同一日内缓存结果一致");
        let chrono_now = chrono::Local::now().timestamp_millis();
        assert!((now - chrono_now).abs() < 1_000, "now_ms 与本地时钟同口径");
    }

    /// 单行增量刷新与整表重建逐字段一致（标题/截止/状态变化都会同步）。
    #[test]
    fn refresh_task_ref_matches_rebuild_for_updated_row() {
        let today = local_today_zero();
        let now = now_ms();
        let tasks = vec![
            task(1, false, None, Some(today), None, false, None, None),
            task(2, false, None, None, None, false, None, None),
        ];
        let mut refs = build_task_refs(&tasks, today, now);
        let mut updated = tasks[0].clone();
        updated.title = "新标题 ABC".to_string();
        updated.done = 1;
        updated.done_at = Some(now);
        updated.due_date = Some(today + 86_400_000);
        updated.status = "doing".to_string();
        updated.description = Some("描述".to_string());
        updated.is_favorite = 1;
        updated.my_day_date = Some(today);
        refresh_task_ref(&mut refs[0], 0, &updated, today, now);
        let mut fresh_tasks = tasks.clone();
        fresh_tasks[0] = updated;
        let fresh = build_task_refs(&fresh_tasks, today, now);
        let a = &refs[0];
        let b = &fresh[0];
        assert_eq!(a.idx, b.idx);
        assert_eq!(a.title.as_ref(), b.title.as_ref());
        assert_eq!(a.title_lower.as_deref(), b.title_lower.as_deref());
        assert_eq!(a.due_text.as_ref(), b.due_text.as_ref());
        assert_eq!(a.status.as_ref(), b.status.as_ref());
        assert_eq!(
            (
                a.done,
                a.due,
                a.done_at,
                a.my_day,
                a.my_day_today,
                a.favorite
            ),
            (
                b.done,
                b.due,
                b.done_at,
                b.my_day,
                b.my_day_today,
                b.favorite
            )
        );
        assert_eq!(a.has_description, b.has_description);
    }
}
