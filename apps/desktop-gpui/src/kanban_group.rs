//! 看板分组纯函数（移植自 React `shared/kanban-group.ts`，docs/07 #70）。
//!
//! 五档：按项目 / 按状态 / 按优先级 / 按标签 / 按截止日期。分列定义、任务归属键
//! 全部是纯函数，视图只负责渲染——跨列拖拽改值不在此模块（需写库）。
//!
//! 口径逐条对齐 React 侧：
//! - **project**：全部项目各一列（按标题排序，空列保留）+ 末列未分组；归档/已删
//!   项目的任务回落未分组。
//! - **status**：pending → doing → done 固定三列（含空列）；脏 status 回落待办。
//! - **priority**：P5 → P0 固定六列；脏值回落 P0。
//! - **label**：有任务的标签各一列（按标题排序，空标签列不出）+ 末列未贴标签；
//!   多标签任务按**最小 label id** 单归属（列间无重复卡）。
//! - **due**：逾期 / 今天 / 本周 / 以后 / 无截止 五桶（含空桶）；done 任务同样
//!   按 due 落桶，不单列。

use orbit_core::models::business::{TodoProject, TodoTaskListItem};

/// 分组维度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBy {
    Project,
    Status,
    Priority,
    Label,
    Due,
}

impl GroupBy {
    /// 全部档位（工具栏循环顺序）。
    pub const ALL: [GroupBy; 5] = [
        GroupBy::Status,
        GroupBy::Project,
        GroupBy::Priority,
        GroupBy::Label,
        GroupBy::Due,
    ];

    /// 工具栏回显文案。
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "按项目",
            Self::Status => "按状态",
            Self::Priority => "按优先级",
            Self::Label => "按标签",
            Self::Due => "按截止日期",
        }
    }

    /// 轮换到下一档。
    pub fn next(self) -> Self {
        match self {
            Self::Status => Self::Project,
            Self::Project => Self::Priority,
            Self::Priority => Self::Label,
            Self::Label => Self::Due,
            Self::Due => Self::Status,
        }
    }

    /// 持久化键（与 React `KanbanGroupBy` 字面量一致）。
    pub fn key(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Status => "status",
            Self::Priority => "priority",
            Self::Label => "label",
            Self::Due => "due",
        }
    }

    /// 持久化键解析；未知值回落「按项目」（React 默认档）。
    pub fn from_key(key: &str) -> Self {
        match key {
            "status" => Self::Status,
            "priority" => Self::Priority,
            "label" => Self::Label,
            "due" => Self::Due,
            _ => Self::Project,
        }
    }
}

/// 一列的静态定义。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDef {
    /// 归属键（与 [`task_column_key`] 返回值对齐）。
    pub key: String,
    pub title: String,
    /// 列头圆点色（`0xRRGGBB`）。
    pub color: u32,
}

/// 排序/分组所需的上下文（一次算好，避免逐任务重复查）。
pub struct GroupContext<'a> {
    pub projects: &'a [TodoProject],
    /// 在列项目 id 集（按项目分组时逐任务 O(1) 判定，避免 N×P 扫描）。
    pub project_ids: &'a std::collections::HashSet<i64>,
    /// 任务 id → 最小标签 id（多标签取最小归属）。
    pub task_label: &'a std::collections::HashMap<i64, i64>,
    /// 标签 id → (标题, 颜色)。
    pub labels: &'a std::collections::HashMap<i64, (String, String)>,
    pub today_zero: i64,
    pub week_end: i64,
}

/// 按维度生成列定义（顺序即展示顺序）。
pub fn columns(group_by: GroupBy, ctx: &GroupContext<'_>) -> Vec<ColumnDef> {
    match group_by {
        GroupBy::Project => {
            let mut list: Vec<&TodoProject> = ctx.projects.iter().collect();
            list.sort_by(|a, b| a.title.cmp(&b.title));
            let mut result: Vec<ColumnDef> = list
                .into_iter()
                .map(|project| ColumnDef {
                    key: format!("project:{}", project.id),
                    title: project.title.clone(),
                    color: parse_hex_or(&project.hex_color, crate::theme::todo_accent_hex()),
                })
                .collect();
            result.push(ColumnDef {
                key: "project:none".into(),
                title: "未分组".into(),
                color: crate::theme::priority_color_hex(0),
            });
            result
        }
        GroupBy::Status => vec![
            ColumnDef {
                key: "status:pending".into(),
                title: "待处理".into(),
                color: crate::theme::status_hex(0),
            },
            ColumnDef {
                key: "status:doing".into(),
                title: "进行中".into(),
                color: crate::theme::status_hex(1),
            },
            ColumnDef {
                key: "status:done".into(),
                title: "已完成".into(),
                color: crate::theme::status_hex(2),
            },
        ],
        GroupBy::Priority => (0..6)
            .rev()
            .map(|level| ColumnDef {
                key: format!("priority:{level}"),
                title: priority_title(level).to_string(),
                color: crate::theme::priority_color_hex(level),
            })
            .collect(),
        GroupBy::Label => {
            // 只出有任务用到的标签列，按标题排序，末尾补「未贴标签」。
            let mut used: Vec<i64> = ctx.task_label.values().copied().collect();
            used.sort_unstable();
            used.dedup();
            let mut defs: Vec<ColumnDef> = used
                .into_iter()
                .filter_map(|id| {
                    ctx.labels.get(&id).map(|(title, hex)| ColumnDef {
                        key: format!("label:{id}"),
                        title: title.clone(),
                        color: parse_hex_or(hex, crate::theme::todo_accent_hex()),
                    })
                })
                .collect();
            defs.sort_by(|a, b| a.title.cmp(&b.title));
            defs.push(ColumnDef {
                key: "label:none".into(),
                title: "未贴标签".into(),
                color: crate::theme::priority_color_hex(0),
            });
            defs
        }
        GroupBy::Due => vec![
            ColumnDef {
                key: "due:overdue".into(),
                title: "逾期".into(),
                color: crate::theme::priority_color_hex(4),
            },
            ColumnDef {
                key: "due:today".into(),
                title: "今天".into(),
                color: crate::theme::todo_accent_hex(),
            },
            ColumnDef {
                key: "due:week".into(),
                title: "本周".into(),
                color: crate::theme::priority_color_hex(3),
            },
            ColumnDef {
                key: "due:later".into(),
                title: "以后".into(),
                color: crate::theme::priority_color_hex(1),
            },
            ColumnDef {
                key: "due:none".into(),
                title: "无截止日期".into(),
                color: crate::theme::priority_color_hex(0),
            },
        ],
    }
}

/// 任务落在哪一列（返回值必须命中 [`columns`] 的某个 `key`）。
pub fn task_column_key(
    task: &TodoTaskListItem,
    group_by: GroupBy,
    ctx: &GroupContext<'_>,
) -> String {
    match group_by {
        GroupBy::Project => match task.project_id {
            Some(id) if ctx.project_ids.contains(&id) => format!("project:{id}"),
            // 归档/已删项目的任务回落未分组（与 React 一致）。
            _ => "project:none".into(),
        },
        GroupBy::Status => match task.status.as_str() {
            "doing" => "status:doing".into(),
            "done" => "status:done".into(),
            // 脏 status 回落待办。
            _ => "status:pending".into(),
        },
        GroupBy::Priority => format!("priority:{}", task.priority.clamp(0, 5)),
        GroupBy::Label => match ctx.task_label.get(&task.id) {
            Some(id) if ctx.labels.contains_key(id) => format!("label:{id}"),
            _ => "label:none".into(),
        },
        GroupBy::Due => match task.due_date {
            None => "due:none".into(),
            Some(due) if due < ctx.today_zero => "due:overdue".into(),
            Some(due) if due < ctx.today_zero + 86_400_000 => "due:today".into(),
            Some(due) if due < ctx.week_end => "due:week".into(),
            Some(_) => "due:later".into(),
        },
    }
}

/// 优先级档位中文名（P0..P5，直接取 `state::PRIORITY_LABELS` 单一来源）。
pub fn priority_title(level: i32) -> &'static str {
    crate::state::PRIORITY_LABELS[level.clamp(0, 5) as usize]
}

/// `#RRGGBB` → u32；非法值回落给定默认色。
fn parse_hex_or(hex: &str, fallback: u32) -> u32 {
    let value = hex.trim().trim_start_matches('#');
    if value.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(value, 16).unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn task(id: i64) -> TodoTaskListItem {
        TodoTaskListItem {
            id,
            title: format!("T{id}"),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_mode: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    fn ctx<'a>(
        projects: &'a [TodoProject],
        task_label: &'a HashMap<i64, i64>,
        labels: &'a HashMap<i64, (String, String)>,
    ) -> GroupContext<'a> {
        // 测试只覆盖空项目集（项目列分桶由 app 侧快照驱动）；生产集在调用点构建。
        static EMPTY_IDS: std::sync::OnceLock<std::collections::HashSet<i64>> =
            std::sync::OnceLock::new();
        GroupContext {
            projects,
            project_ids: EMPTY_IDS.get_or_init(Default::default),
            task_label,
            labels,
            today_zero: 1_000_000,
            week_end: 1_000_000 + 7 * 86_400_000,
        }
    }

    #[test]
    fn status_columns_are_fixed_three() {
        let projects = vec![];
        let task_label = HashMap::new();
        let labels = HashMap::new();
        let context = ctx(&projects, &task_label, &labels);
        let defs = columns(GroupBy::Status, &context);
        assert_eq!(defs.len(), 3);
        assert_eq!(defs[0].key, "status:pending");
        assert_eq!(defs[2].key, "status:done");
    }

    #[test]
    fn priority_columns_are_p5_to_p0() {
        let projects = vec![];
        let task_label = HashMap::new();
        let labels = HashMap::new();
        let context = ctx(&projects, &task_label, &labels);
        let defs = columns(GroupBy::Priority, &context);
        assert_eq!(defs.len(), 6);
        assert_eq!(defs[0].key, "priority:5");
        assert_eq!(defs[5].key, "priority:0");
    }

    #[test]
    fn due_buckets_follow_day_boundaries() {
        let projects = vec![];
        let task_label = HashMap::new();
        let labels = HashMap::new();
        let context = ctx(&projects, &task_label, &labels);

        let mut t = task(1);
        assert_eq!(task_column_key(&t, GroupBy::Due, &context), "due:none");

        t.due_date = Some(999_999);
        assert_eq!(task_column_key(&t, GroupBy::Due, &context), "due:overdue");

        t.due_date = Some(1_000_000);
        assert_eq!(task_column_key(&t, GroupBy::Due, &context), "due:today");

        t.due_date = Some(1_000_000 + 3 * 86_400_000);
        assert_eq!(task_column_key(&t, GroupBy::Due, &context), "due:week");

        t.due_date = Some(1_000_000 + 30 * 86_400_000);
        assert_eq!(task_column_key(&t, GroupBy::Due, &context), "due:later");
    }

    #[test]
    fn dirty_status_falls_back_to_pending() {
        let projects = vec![];
        let task_label = HashMap::new();
        let labels = HashMap::new();
        let context = ctx(&projects, &task_label, &labels);
        let mut t = task(1);
        t.status = "weird".into();
        assert_eq!(
            task_column_key(&t, GroupBy::Status, &context),
            "status:pending"
        );
    }

    #[test]
    fn unknown_project_falls_back_to_none_column() {
        let projects = vec![];
        let task_label = HashMap::new();
        let labels = HashMap::new();
        let context = ctx(&projects, &task_label, &labels);
        let mut t = task(1);
        t.project_id = Some(999);
        assert_eq!(
            task_column_key(&t, GroupBy::Project, &context),
            "project:none"
        );
    }

    #[test]
    fn multi_label_task_belongs_to_smallest_id() {
        let projects = vec![];
        let mut task_label = HashMap::new();
        task_label.insert(1, 3);
        let mut labels = HashMap::new();
        labels.insert(3, ("设计".to_string(), "#3B82F6".to_string()));
        let context = ctx(&projects, &task_label, &labels);
        let t = task(1);
        assert_eq!(task_column_key(&t, GroupBy::Label, &context), "label:3");
    }

    #[test]
    fn group_by_cycles_all_five() {
        let mut seen = vec![GroupBy::Status];
        let mut current = GroupBy::Status;
        for _ in 0..4 {
            current = current.next();
            seen.push(current);
        }
        assert_eq!(current.next(), GroupBy::Status);
        assert_eq!(seen.len(), 5);
    }

    #[test]
    fn priority_title_covers_all_levels() {
        assert_eq!(priority_title(0), "无");
        assert_eq!(priority_title(5), "立即处理");
        assert_eq!(priority_title(9), "立即处理");
        assert_eq!(priority_title(-1), "无");
    }
}
