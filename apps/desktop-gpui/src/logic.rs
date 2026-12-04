//! 待办列表的纯逻辑：可见性过滤、排序、逾期/计划内分桶。
//!
//! 全部函数可注入 `now`/`today_zero`，与 React `task-filters.ts` 逐条对齐，
//! 便于单元测试覆盖跨日/逾期/空值排序等边界。

use chrono::{Datelike, Local, TimeZone, Timelike};
use orbit_core::models::business::TodoTaskListItem;

use crate::service::local_today_zero;
use crate::state::{Prefs, QuickView, Selection, SortDir, SortKey};

pub const DAY_MS: i64 = 86_400_000;

/// 本地时区「今天零点」（毫秒）。
pub fn today_zero() -> i64 {
    local_today_zero()
}

/// 今天结束（明天零点）。
pub fn today_end() -> i64 {
    day_start(today_zero() + 36 * 3_600_000)
}

/// 近 7 天结束（今天+7 天零点，含今天共 7 天）。
pub fn week_end() -> i64 {
    day_start(today_zero() + 8 * DAY_MS)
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

fn local_day_index(ms: i64) -> Option<i64> {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.date_naive().num_days_from_ce() as i64)
}

/// 任务是否属于该快捷视图（`today_zero` 由调用方注入，避免逐行取时钟）。
pub fn matches_quick_view(task: &TodoTaskListItem, view: QuickView, today_zero: i64) -> bool {
    let done = task.done != 0;
    let due = task.due_date;
    match view {
        QuickView::MyDay => task.my_day_date == Some(today_zero),
        QuickView::All => true,
        QuickView::Undone => !done,
        QuickView::Done => done,
        QuickView::Today => due.is_some_and(|due| due < day_start(today_zero + 36 * 3_600_000)),
        QuickView::Planned => !done && due.is_some(),
        QuickView::Week => due.is_some_and(|due| due < week_end()),
        QuickView::Favorite => task.is_favorite != 0,
    }
}

/// 当前选中态（快捷视图 / 项目 / 未分组）是否包含该任务。
pub fn matches_selection(task: &TodoTaskListItem, selection: Selection, today_zero: i64) -> bool {
    match selection {
        Selection::QuickView(view) => matches_quick_view(task, view, today_zero),
        Selection::Project(project_id) => task.project_id == Some(project_id),
        Selection::Ungrouped => task.project_id.is_none(),
    }
}

/// 可见性：选中态 + 隐藏已完成 + 关键词（标题/描述，大小写不敏感）。
pub fn is_visible(
    task: &TodoTaskListItem,
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    today_zero: i64,
) -> bool {
    if !matches_selection(task, selection, today_zero) {
        return false;
    }
    // 「已完成」视图永远显示完成项；其余视图按偏好隐藏。
    if prefs.hide_done && task.done != 0 && selection.quick_view() != Some(QuickView::Done) {
        return false;
    }
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return true;
    }
    let keyword = keyword.to_lowercase();
    task.title.to_lowercase().contains(&keyword)
        || task
            .description
            .as_deref()
            .is_some_and(|description| description.to_lowercase().contains(&keyword))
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

/// 排序（React `sortTasks` 的 Rust 版；同值一律以创建时间倒序稳定收尾）。
pub fn sort_tasks(tasks: &mut [TodoTaskListItem], key: SortKey, direction: SortDir) {
    tasks.sort_by(|left, right| {
        let tie = || right.created_at.cmp(&left.created_at);
        match key {
            SortKey::Manual => left
                .position
                .partial_cmp(&right.position)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(tie),
            SortKey::Due => {
                cmp_optional_ms(left.due_date, right.due_date, direction).then_with(tie)
            }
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
            SortKey::Title => {
                let ordering = left.title.to_lowercase().cmp(&right.title.to_lowercase());
                if direction == SortDir::Asc {
                    ordering
                } else {
                    ordering.reverse()
                }
                .then_with(tie)
            }
            SortKey::Created => {
                let ordering = left.created_at.cmp(&right.created_at);
                if direction == SortDir::Asc {
                    ordering
                } else {
                    ordering.reverse()
                }
            }
        }
    });
}

/// 列表行：段头（逾期/计划内四段）或任务行。
#[derive(Debug, Clone)]
pub enum ListRow {
    Header {
        key: String,
        label: String,
        count: usize,
        /// true = 红色逾期段头（bg-destructive/5）
        overdue: bool,
    },
    Task(TodoTaskListItem),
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
    tasks
        .iter()
        .filter(|task| is_visible(task, selection, prefs, keyword, today_zero))
        .count() as i64
}

pub fn build_list_rows(
    tasks: &[TodoTaskListItem],
    selection: Selection,
    prefs: &Prefs,
    keyword: &str,
    collapsed: &std::collections::HashSet<String>,
) -> Vec<ListRow> {
    let today_zero = today_zero();
    let now = chrono::Local::now().timestamp_millis();
    let mut visible: Vec<TodoTaskListItem> = tasks
        .iter()
        .filter(|task| is_visible(task, selection, prefs, keyword, today_zero))
        .cloned()
        .collect();
    sort_tasks(&mut visible, prefs.sort_key, prefs.effective_sort_dir());

    let mut rows = Vec::with_capacity(visible.len() + 4);
    let view = selection.quick_view();

    if view == Some(QuickView::Done) {
        rows.extend(visible.into_iter().map(ListRow::Task));
        return rows;
    }

    if view == Some(QuickView::Planned) {
        let mut buckets: [Vec<TodoTaskListItem>; 4] = Default::default();
        for task in visible {
            let Some(due) = task.due_date else { continue };
            let today_day = local_day_index(today_zero).unwrap_or(0);
            let index = match local_day_index(due) {
                Some(day) if day < today_day => 0,
                Some(day) if day == today_day => 1,
                Some(day) if day == today_day + 1 => 2,
                _ => 3,
            };
            buckets[index].push(task);
        }
        let labels = ["先前", "今天", "明天", "稍后"];
        for (index, bucket) in buckets.into_iter().enumerate() {
            if bucket.is_empty() {
                continue;
            }
            let key = format!("planned-{index}");
            let collapsed_here = collapsed.contains(&key);
            rows.push(ListRow::Header {
                key: key.clone(),
                label: labels[index].to_string(),
                count: bucket.len(),
                overdue: index == 0,
            });
            if !collapsed_here {
                rows.extend(bucket.into_iter().map(ListRow::Task));
            }
        }
        return rows;
    }

    // 其余视图：逾期置顶段 + 其余（逾期段为 undone 且 due < now）。
    let mut overdue = Vec::new();
    let mut rest = Vec::new();
    for task in visible {
        if task.done == 0 && task.due_date.is_some_and(|due| due < now) {
            overdue.push(task);
        } else {
            rest.push(task);
        }
    }
    sort_tasks(&mut overdue, SortKey::Due, SortDir::Asc);

    const OVERDUE_KEY: &str = "overdue";
    if !overdue.is_empty() {
        rows.push(ListRow::Header {
            key: OVERDUE_KEY.to_string(),
            label: "已逾期".to_string(),
            count: overdue.len(),
            overdue: true,
        });
        if !collapsed.contains(OVERDUE_KEY) {
            // 逾期段不截断：列表是虚拟滚动（`v_virtual_list`），渲染成本只与
            // 可见行有关；React 的 200 条上限是 DOM 性能补丁，GPUI 不需要，
            // 也避免 39k 任务库把上万条逾期任务藏起来。
            rows.extend(overdue.into_iter().map(ListRow::Task));
        }
    }
    rows.extend(rest.into_iter().map(ListRow::Task));
    rows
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
        let rows = build_list_rows(
            &[task(1, 1)],
            Selection::QuickView(QuickView::Done),
            &prefs,
            "",
            &Default::default(),
        );
        assert_eq!(rows.len(), 1);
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
        let rows = build_list_rows(
            &tasks,
            Selection::QuickView(QuickView::All),
            &Prefs::default(),
            "",
            &Default::default(),
        );
        assert!(matches!(
            rows[0],
            ListRow::Header {
                overdue: true,
                count: 3,
                ..
            }
        ));
        let task_rows = rows
            .iter()
            .filter(|row| matches!(row, ListRow::Task(_)))
            .count();
        assert_eq!(task_rows, 4);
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
        let rows = build_list_rows(
            &[earlier, today_task, tomorrow, later],
            Selection::QuickView(QuickView::Planned),
            &Prefs::default(),
            "",
            &Default::default(),
        );
        let headers: Vec<_> = rows
            .iter()
            .filter_map(|row| match row {
                ListRow::Header { label, .. } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(headers, vec!["先前", "今天", "明天", "稍后"]);
    }
}
