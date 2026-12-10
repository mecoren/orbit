//! 列表纯逻辑：快捷视图过滤、逾期分组、完成日分组、日期/时长格式化。
//!
//! 与 GPUI `logic.rs` 同语义，但不复刻引擎规则：重复任务完成产生的派生行由
//! core 负责，这里只对已装载行做视图排序/分桶。纯函数，可在无头测试注入固定
//! 时间戳（`today_zero`）验证跨日边界。

use std::collections::HashSet;

use chrono::{Datelike, Local, TimeZone};
use orbit_core::models::business::TodoTaskListItem;

use crate::state::QuickView;

pub const PRIORITY_LABELS: [&str; 6] = ["无", "低", "中", "高", "紧急", "立即处理"];

/// 视图侧瘦行（渲染与测试共用；不直接持有 core 类型）。
#[derive(Clone, Debug)]
pub struct TaskRef {
    /// 在 `Snapshot.tasks` 中的下标。
    pub idx: usize,
    pub id: i64,
    pub title: String,
    pub done: bool,
    pub due: Option<i64>,
    pub done_at: Option<i64>,
    pub my_day: Option<i64>,
    pub project: Option<i64>,
    pub priority: i32,
    pub favorite: bool,
    pub position: f64,
    pub duration_minutes: Option<i64>,
    pub status: String,
}

impl TaskRef {
    pub fn from_item(idx: usize, task: &TodoTaskListItem) -> Self {
        Self {
            idx,
            id: task.id,
            title: task.title.clone(),
            done: task.done != 0,
            due: task.due_date,
            done_at: task.done_at,
            my_day: task.my_day_date,
            project: task.project_id,
            priority: task.priority,
            favorite: task.is_favorite != 0,
            position: task.position,
            duration_minutes: task.duration_minutes,
            status: task.status.clone(),
        }
    }
}

/// 列表行：分组头或任务行。
#[derive(Clone, Debug)]
pub enum ListRow {
    Header {
        key: String,
        title: String,
        count: usize,
        kind: HeaderKind,
    },
    Task(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderKind {
    Overdue,
    Planned,
    DoneDay,
    Plain,
}

/// 本地时区「今天零点」。
pub fn local_today_zero() -> i64 {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis().rem_euclid(86_400_000))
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

/// 列表查询参数（视图 + 关键字 + 项目过滤）。
#[derive(Clone, Copy, Debug)]
pub struct ListQuery<'a> {
    pub view: QuickView,
    pub today: i64,
    pub hide_completed: bool,
    pub keyword: &'a str,
    /// `Some(None)` = 未分组；`Some(Some(id))` = 单项目；`None` = 不限。
    pub project: Option<Option<i64>>,
}

/// 构建某快捷视图的行表。`hide_completed` 只影响「全部/今天/近7天/计划内/收藏/项目」。
pub fn build_rows(tasks: &[TaskRef], q: ListQuery<'_>) -> Vec<ListRow> {
    let view = q.view;
    let today = q.today;
    let hide_completed = q.hide_completed;
    let today_end = day_start(today) + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;
    let keyword = q.keyword.trim().to_lowercase();

    let mut filtered: Vec<&TaskRef> = tasks
        .iter()
        .filter(|t| match view {
            QuickView::MyDay => !t.done && t.my_day == Some(day_start(today)),
            QuickView::All => !hide_completed || !t.done,
            QuickView::Undone => !t.done,
            QuickView::Done => t.done,
            QuickView::Today => !t.done && t.due.is_some_and(|d| d < today_end),
            QuickView::Planned => !t.done && t.due.is_some(),
            QuickView::Week => !t.done && t.due.is_some_and(|d| d < week_end),
            QuickView::Favorite => !t.done && t.favorite,
        })
        .filter(|t| keyword.is_empty() || t.title.to_lowercase().contains(&keyword))
        .filter(|t| match q.project {
            None => true,
            Some(None) => t.project.is_none(),
            Some(Some(id)) => t.project == Some(id),
        })
        .collect();

    // 手动排序：position 升序，id 兜底（GPUI manual 档同口径）。
    filtered.sort_by(|a, b| {
        a.position
            .partial_cmp(&b.position)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.id.cmp(&b.id))
    });

    let mut rows = Vec::new();
    if view == QuickView::Done {
        // Logbook：完成日倒序，日头带当天计数。
        filtered.sort_by_key(|t| std::cmp::Reverse(t.done_at.unwrap_or(0)));
        let mut current_day: Option<i64> = None;
        let mut bucket: Vec<usize> = Vec::new();
        let flush = |rows: &mut Vec<ListRow>, day: Option<i64>, bucket: &mut Vec<usize>| {
            let Some(day) = day else { return };
            let title = done_day_label(day, today);
            rows.push(ListRow::Header {
                key: format!("done-{day}"),
                title,
                count: bucket.len(),
                kind: HeaderKind::DoneDay,
            });
            rows.extend(bucket.drain(..).map(ListRow::Task));
        };
        for task in filtered {
            let day = task.done_at.map(day_start);
            if day != current_day {
                flush(&mut rows, current_day, &mut bucket);
                current_day = day;
            }
            bucket.push(task.idx);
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
                .map(|t| t.idx)
                .collect();
            if !ids.is_empty() {
                rows.push(ListRow::Header {
                    key: format!("planned-{title}"),
                    title: title.to_string(),
                    count: ids.len(),
                    kind,
                });
                rows.extend(ids.into_iter().map(ListRow::Task));
            }
        }
        return rows;
    }

    // 其他视图：逾期置顶段 + 其余扁平。
    let today_start = day_start(today);
    let overdue: Vec<usize> = filtered
        .iter()
        .filter(|t| !t.done && t.due.is_some_and(|d| d < today_start))
        .map(|t| t.idx)
        .collect();
    if !overdue.is_empty() {
        rows.push(ListRow::Header {
            key: "overdue".to_string(),
            title: "已逾期".to_string(),
            count: overdue.len(),
            kind: HeaderKind::Overdue,
        });
        rows.extend(overdue.into_iter().map(ListRow::Task));
    }
    for task in filtered {
        if !task.done && task.due.is_some_and(|d| d < today_start) {
            continue;
        }
        rows.push(ListRow::Task(task.idx));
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
pub fn due_label(due: Option<i64>, today: i64) -> (String, bool) {
    let Some(due) = due else {
        return ("—".to_string(), false);
    };
    let today_start = day_start(today);
    let tomorrow = today_start + 86_400_000;
    let due_day = day_start(due);
    let overdue = due < today_start + 86_400_000 && due_day < today_start;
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
pub fn apply_collapsed(rows: &[ListRow], collapsed: &HashSet<String>) -> Vec<ListRow> {
    let mut out = Vec::with_capacity(rows.len());
    // 只跳过该组头声明的 count 条任务；「其余扁平」没有组头，不能被上一组吃掉。
    let mut skip_remaining = 0usize;
    for row in rows {
        match row {
            ListRow::Header { key, count, .. } => {
                skip_remaining = if collapsed.contains(key) { *count } else { 0 };
                out.push(row.clone());
            }
            ListRow::Task(_) if skip_remaining > 0 => skip_remaining -= 1,
            ListRow::Task(_) => out.push(row.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: i64, done: bool, due: Option<i64>, position: f64) -> TaskRef {
        TaskRef {
            idx: (id - 1) as usize,
            id,
            title: format!("t{id}"),
            done,
            due,
            done_at: None,
            my_day: None,
            project: None,
            priority: 0,
            favorite: false,
            position,
            duration_minutes: None,
            status: "pending".to_string(),
        }
    }

    fn today() -> i64 {
        day_start(Local::now().timestamp_millis())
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
                hide_completed: false,
                keyword: "",
                project: None,
            },
        );
        let ids: Vec<i64> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Task(i) => Some(tasks[*i].id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec![1, 2]);
        assert!(matches!(&rows[0], ListRow::Header { title, .. } if title == "已逾期"));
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
                hide_completed: false,
                keyword: "",
                project: None,
            },
        );
        let titles: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Header { title, .. } => Some(title.as_str()),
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
                hide_completed: false,
                keyword: "",
                project: None,
            },
        );
        let headers: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                ListRow::Header { title, .. } => Some(title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(headers, vec!["今天", "昨天"]);
    }

    #[test]
    fn due_label_relative_days() {
        let (text, overdue) = due_label(Some(today()), today());
        assert_eq!(text, "今天");
        assert!(!overdue);
        let (text, overdue) = due_label(Some(today() - 2 * 86_400_000), today());
        assert!(overdue);
        assert!(text.contains('月'));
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
                hide_completed: false,
                keyword: "",
                project: None,
            },
        );
        let mut collapsed = HashSet::new();
        collapsed.insert("overdue".to_string());
        let visible = apply_collapsed(&rows, &collapsed);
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
}

/// 快速添加解析结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickParse {
    pub title: String,
    /// 本地 18:00（与 GPUI 快速添加菜单一致）。
    pub due: Option<i64>,
    pub priority: i32,
    pub project: Option<String>,
}

/// 解析快速添加：`今天/明天/后天/周X`、`!1..5`、`#项目`，其余为标题。
///
/// 标签 `@标签` 暂只从标题里剥离（P5 未接标签写入；core 标签挂载是独立 API）。
pub fn parse_quick(raw: &str, today: i64) -> QuickParse {
    let today_start = day_start(today);
    let mut out = QuickParse::default();
    let mut words = Vec::new();
    for token in raw.split_whitespace() {
        if let Some(level) = token.strip_prefix('!')
            && let Ok(level) = level.parse::<i32>()
        {
            out.priority = level.clamp(0, 5);
            continue;
        }
        if let Some(project) = token.strip_prefix('#')
            && !project.is_empty()
        {
            out.project = Some(project.to_string());
            continue;
        }
        if token.starts_with('@') && token.len() > 1 {
            continue;
        }
        let day_offset = match token {
            "今天" | "today" | "Today" => Some(0i64),
            "明天" | "tomorrow" | "Tomorrow" => Some(1),
            "后天" => Some(2),
            _ => None,
        };
        if let Some(offset) = day_offset {
            out.due = Some(today_start + offset * 86_400_000 + 18 * 3_600_000);
            continue;
        }
        if let Some(weekday) = parse_weekday(token) {
            let local = Local
                .timestamp_millis_opt(today_start)
                .single()
                .unwrap_or_else(Local::now);
            let current = local.weekday().num_days_from_monday() as i64;
            let target = weekday as i64;
            let mut delta = (target - current).rem_euclid(7);
            if delta == 0 {
                delta = 7;
            }
            out.due = Some(today_start + delta * 86_400_000 + 18 * 3_600_000);
            continue;
        }
        words.push(token);
    }
    out.title = words.join(" ");
    out
}

fn parse_weekday(token: &str) -> Option<u32> {
    let body = token
        .strip_prefix('周')
        .or_else(|| token.strip_prefix("星期"))?;
    match body {
        "一" => Some(0),
        "二" => Some(1),
        "三" => Some(2),
        "四" => Some(3),
        "五" => Some(4),
        "六" => Some(5),
        "日" | "天" => Some(6),
        _ => None,
    }
}

#[cfg(test)]
mod quick_tests {
    use super::*;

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
    fn empty_date_keywords_leave_due_none() {
        let p = parse_quick("随手记", today());
        assert_eq!(p.title, "随手记");
        assert_eq!(p.due, None);
        assert_eq!(p.priority, 0);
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
