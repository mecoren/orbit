//! 核心服务层：orbit-core 数据库生命周期 + 首屏快照 + 写路径。
//!
//! UI 线程禁止 block_on：所有 SQL 调用都投递到进程内唯一的 tokio runtime，
//! 结果经 `Msg` 回到 `poll`（与 GPUI `service.rs` 同口径）：
//! - 主密码是否设置决定「解锁页」还是「明文库直接启动」；
//! - 数据库路径 = `<app_data_dir>/orbit.db`，主密码元数据 = `master_auth.json`；
//! - debug 构建使用 `cn.wait.orbit.dev`，release 使用 `cn.wait.orbit`；
//! - 支持默认目录下的 `data_dir_override.json` 覆盖。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};

use chrono::{Local, TimeZone};
use orbit_core::api::business_api;
use orbit_core::crypto::master_auth::{db_key_to_hex, unlock_master_auth};
use orbit_core::db::lifecycle;
use orbit_core::db::pool::{init_pool, init_pool_unencrypted};
use orbit_core::db::repository::sync_config_repo::SyncConfigRepo;
use orbit_core::models::business::{
    ListFilter, TodoLabel, TodoProject, TodoSavedFilter, TodoTaskCreateInput, TodoTaskListItem,
    TodoTaskUpdateInput, TodoTemplate,
};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

use crate::settings;

pub const APP_IDENTIFIER: &str = "cn.wait.orbit";
pub const DEV_IDENTIFIER: &str = "cn.wait.orbit.dev";
pub const OVERRIDE_FILE_NAME: &str = "data_dir_override.json";
/// 首屏快照单次装载上限（R50：>100k 键集分页装载，硬上限 200k 防常驻内存失控；
/// 超过上限才截断并出提示条）。
pub const SNAPSHOT_TASK_LIMIT: usize = 200_000;
/// 快照键集分页每页条数（core 分页上限 1000；20k=20 页、100k=100 页、200k=200 页）。
const SNAPSHOT_PAGE_SIZE: u32 = 1000;

/// 项目域局部装载：口径与 `load_snapshot` 的项目三块完全一致（500 上限/归档/待回顾）。
pub async fn load_project_patch(pool: &SqlitePool) -> Result<ProjectPatch, String> {
    let list_filter = ListFilter {
        page: 1,
        page_size: 500,
        ..Default::default()
    };
    let (projects, archived_projects, review_due) = tokio::join!(
        business_api::list_todo_projects(pool, &list_filter),
        business_api::list_archived_todo_projects(pool),
        orbit_core::api::project_review_api::list_projects_due_for_review(
            pool,
            chrono::Local::now().timestamp_millis(),
        ),
    );
    Ok(ProjectPatch {
        projects: projects.map_err(|e| e.to_string())?,
        archived_projects: archived_projects.unwrap_or_default(),
        review_due: review_due.unwrap_or_default(),
    })
}

/// 标签域局部装载：口径与 `load_snapshot` 的标签表完全一致（1000 上限）。
pub async fn load_labels(pool: &SqlitePool) -> Result<Vec<TodoLabel>, String> {
    let filter = ListFilter {
        page: 1,
        page_size: 1000,
        ..Default::default()
    };
    business_api::list_todo_labels(pool, &filter)
        .await
        .map_err(|e| e.to_string())
}

/// 设置实体域局部快照：标签 / 模板 / 保存筛选器（含预解析条件）写后只重载
/// 这三块，不重拉全部任务（编辑器写路径从整量快照转为域内 patch）。
#[derive(Default, Clone)]
pub struct MetaPatch {
    pub labels: Vec<TodoLabel>,
    pub templates: Vec<TodoTemplate>,
    pub saved_filters: Vec<TodoSavedFilter>,
    pub filter_conditions: HashMap<i64, Option<crate::logic::SavedFilterConditions>>,
}

/// 设置实体域局部装载：口径与 `load_snapshot` 的 labels/templates/saved_filters 一致。
pub async fn load_meta_patch(pool: &SqlitePool) -> Result<MetaPatch, String> {
    let label_filter = ListFilter {
        page: 1,
        page_size: 1000,
        ..Default::default()
    };
    let (labels, templates, saved_filters) = tokio::join!(
        business_api::list_todo_labels(pool, &label_filter),
        orbit_core::api::template_api::list_templates(pool),
        orbit_core::api::saved_filter_api::list_saved_filters(pool),
    );
    let labels = labels.map_err(|e| e.to_string())?;
    let templates = templates.unwrap_or_default();
    let saved_filters = saved_filters.unwrap_or_default();
    let filter_conditions = saved_filters
        .iter()
        .map(|filter| {
            (
                filter.id,
                crate::logic::parse_saved_filter_conditions(&filter.conditions),
            )
        })
        .collect();
    Ok(MetaPatch {
        labels,
        templates,
        saved_filters,
        filter_conditions,
    })
}

/// 首屏快照：侧栏角标 + 全部任务 + 详情/看板/日历所需的只读投影。
#[derive(Default, Clone)]
pub struct Snapshot {
    pub all: i64,
    pub undone: i64,
    pub done: i64,
    pub today: i64,
    pub week: i64,
    pub favorite: i64,
    /// 我的一天 / 计划内计数（侧栏 O(1) 徽标，避免逐帧扫全表）。
    pub myday: i64,
    pub planned: i64,
    pub projects: Vec<TodoProject>,
    /// 项目 id → `projects` 下标（行内项目名 O(1) 解析，不逐行线性扫项目表）。
    pub project_index: std::collections::HashMap<i64, usize>,
    pub archived_projects: Vec<TodoProject>,
    pub labels: Vec<TodoLabel>,
    /// 标签 id → `labels` 下标（行内标签展示 O(1) 解析，标签文案/色值只存一份）。
    pub label_index: HashMap<i64, usize>,
    pub templates: Vec<TodoTemplate>,
    pub saved_filters: Vec<TodoSavedFilter>,
    /// 保存筛选器条件预解析（侧栏每帧直接读，不重复 serde 解析；损坏项 None）。
    pub filter_conditions: HashMap<i64, Option<crate::logic::SavedFilterConditions>>,
    pub holidays: HashMap<String, (bool, String)>,
    pub project_undone: HashMap<i64, i64>,
    pub ungrouped_undone: i64,
    pub tasks: Vec<TodoTaskListItem>,
    pub task_by_id: HashMap<i64, usize>,
    /// 任务 id → 标签 id 表（升序；唯一一份按任务归属的标签投影，标签文案/色值统一
    /// 走 `labels` + `label_index` 解析，100k 库不再为每条关联复制标题/色值字符串）。
    pub task_label_index: HashMap<i64, Vec<i64>>,
    /// 任务 id → 存活提醒行（remind_at 升序；行内徽标「未来最近/全过期最早」数据源）。
    pub task_reminders: HashMap<i64, Vec<orbit_core::api::todo_api::ProjectedReminder>>,
    pub reminder_task_ids: HashSet<i64>,
    pub attachment_task_ids: HashSet<i64>,
    pub open_subtask_task_ids: HashSet<i64>,
    pub relation_task_ids: HashSet<i64>,
    /// 任务 id → 出向关联数量（行内「依赖数量徽标」；0 不收录）。
    pub relation_counts: HashMap<i64, i64>,
    pub tasks_truncated: bool,
    /// 待回顾项目（回顾中心徽标与列表；只读聚合）。
    pub review_due: Vec<orbit_core::api::project_review_api::ProjectReviewStatus>,
    /// 计数/今日条缓存是否已由装载或增量写路径维护（false 时首次派生刷新走一次全量兜底）。
    pub counts_valid: bool,
    /// 今日条聚合（装载初始化 + 本地写增量维护；读取 O(1)，不逐帧扫全表）。
    pub today_load: crate::logic::TodayLoad,
    /// 关键词倒排索引（首次 ≥2 字符关键词查询时懒构建；本地写按快照下标增量维护）。
    pub search_index: Option<Box<crate::search_index::TaskSearchIndex>>,
}

/// 项目域局部快照：项目增删改归档/回顾节奏写后只重载这三块，不重拉全部任务。
#[derive(Default, Clone)]
pub struct ProjectPatch {
    pub projects: Vec<TodoProject>,
    pub archived_projects: Vec<TodoProject>,
    pub review_due: Vec<orbit_core::api::project_review_api::ProjectReviewStatus>,
}

impl Snapshot {
    /// 项目域局部 patch：替换项目列表/归档列表/待回顾列表并重建 id→下标索引。
    pub fn apply_project_patch(&mut self, patch: ProjectPatch) {
        self.projects = patch.projects;
        self.project_index.clear();
        for (index, project) in self.projects.iter().enumerate() {
            self.project_index.insert(project.id, index);
        }
        self.archived_projects = patch.archived_projects;
        self.review_due = patch.review_due;
    }

    /// 标签域局部 patch：替换标签选择器数据源（新建标签写后只重载标签表）。
    pub fn apply_labels(&mut self, labels: Vec<TodoLabel>) {
        self.labels = labels;
        self.rebuild_label_index();
    }

    /// 设置实体域局部 patch：标签 / 模板 / 保存筛选器（含预解析条件）一次替换。
    pub fn apply_meta_patch(&mut self, patch: MetaPatch) {
        self.labels = patch.labels;
        self.rebuild_label_index();
        self.templates = patch.templates;
        self.saved_filters = patch.saved_filters;
        self.filter_conditions = patch.filter_conditions;
    }

    fn rebuild_label_index(&mut self) {
        self.label_index.clear();
        for (index, label) in self.labels.iter().enumerate() {
            self.label_index.insert(label.id, index);
        }
    }

    /// 按标签 id 取定义（文案/色值唯一来源为 `labels`）。
    pub fn label(&self, id: i64) -> Option<&TodoLabel> {
        self.label_index
            .get(&id)
            .and_then(|index| self.labels.get(*index))
    }

    /// 任务已贴标签 id 切片（升序，缺失返回空切片）。
    pub fn task_label_ids(&self, task_id: i64) -> &[i64] {
        self.task_label_index
            .get(&task_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// 任务已贴标签定义迭代器（按标签 id 升序；未知 id 静默跳过）。
    pub fn task_labels_for<'a>(&'a self, task_id: i64) -> impl Iterator<Item = &'a TodoLabel> + 'a {
        self.task_label_ids(task_id)
            .iter()
            .filter_map(move |id| self.label(*id))
    }

    /// 任务首标签 id（批量切主标签/冲突收敛用；与装载投影 ORDER BY l.id 同序）。
    pub fn task_primary_label(&self, task_id: i64) -> Option<i64> {
        self.task_label_ids(task_id).first().copied()
    }

    /// 懒惰构建并取关键词倒排索引（首次 ≥2 字符关键词查询才付出构建成本）。
    pub fn ensure_search_index(&mut self) -> &crate::search_index::TaskSearchIndex {
        if self.search_index.is_none() {
            self.search_index = Some(Box::new(crate::search_index::TaskSearchIndex::build(
                &self.tasks,
            )));
        }
        self.search_index
            .as_deref()
            .expect("search index just built")
    }

    /// 关键词精确命中（≥2 字符走倒排索引候选；1 字符/空返回 None 交回全量扫描）。
    pub fn search_matching_indices(&mut self, keyword: &str) -> Option<Vec<usize>> {
        if keyword.chars().count() < 2 {
            return None;
        }
        if self.search_index.is_none() {
            let index = crate::search_index::TaskSearchIndex::build(&self.tasks);
            self.search_index = Some(Box::new(index));
        }
        let index = self.search_index.as_deref().expect("search index built");
        index.matching_indices(&self.tasks, keyword)
    }

    /// 写路径乐观 patch 后重算侧栏/摘要计数（与 [`load_snapshot`] 同口径）。
    pub fn recompute_counts(&mut self) {
        let today_zero = local_today_zero();
        let today_end = today_zero + 86_400_000;
        let week_end = today_end + 6 * 86_400_000;
        let (mut undone, mut done, mut today, mut week, mut favorite) =
            (0i64, 0i64, 0i64, 0i64, 0i64);
        let (mut myday, mut planned) = (0i64, 0i64);
        let mut project_undone = HashMap::new();
        let mut ungrouped_undone = 0i64;
        for task in &self.tasks {
            if task.done != 0 {
                done += 1;
                continue;
            }
            undone += 1;
            if task.my_day_date == Some(today_zero) {
                myday += 1;
            }
            if task.due_date.is_some() {
                planned += 1;
            }
            if task.due_date.is_some_and(|due| due < today_end) {
                today += 1;
            }
            if task.due_date.is_some_and(|due| due < week_end) {
                week += 1;
            }
            if task.is_favorite != 0 {
                favorite += 1;
            }
            match task.project_id {
                Some(id) => *project_undone.entry(id).or_insert(0i64) += 1,
                None => ungrouped_undone += 1,
            }
        }
        self.all = undone + done;
        self.undone = undone;
        self.done = done;
        self.today = today;
        self.week = week;
        self.favorite = favorite;
        self.myday = myday;
        self.planned = planned;
        self.project_undone = project_undone;
        self.ungrouped_undone = ungrouped_undone;
        self.today_load = crate::logic::today_load(&self.tasks);
        self.counts_valid = true;
    }

    /// 计数缓存未初始化时做一次全量兜底（装载快照与增量写路径正常恒 true）。
    fn ensure_counts_valid(&mut self) {
        if !self.counts_valid {
            self.recompute_counts();
        }
    }

    fn adjust_project_undone(&mut self, id: i64, delta: i64) {
        let entry = self.project_undone.entry(id).or_insert(0);
        *entry += delta;
        if *entry == 0 {
            self.project_undone.remove(&id);
        }
    }

    /// 应用任务计数差量（O(1)；与 [`Snapshot::recompute_counts`] 同口径）。
    pub fn apply_count_delta(&mut self, delta: &crate::logic::TaskCountDelta) {
        self.done += delta.done;
        self.undone += delta.undone;
        self.all = self.done + self.undone;
        self.today += delta.today;
        self.week += delta.week;
        self.favorite += delta.favorite;
        self.myday += delta.myday;
        self.planned += delta.planned;
        self.ungrouped_undone += delta.ungrouped;
        if let Some(id) = delta.old_project {
            self.adjust_project_undone(id, -1);
        }
        if let Some(id) = delta.new_project {
            self.adjust_project_undone(id, 1);
        }
        self.today_load.done_today =
            (self.today_load.done_today as i64 + delta.today_done).max(0) as usize;
        self.today_load.load_minutes += delta.today_load_minutes;
    }

    /// 详情写局部 patch：用写后重载的详情包更新快照里的该任务行与只读投影，
    /// 避免每次详情写都整量重查 16 条查询并重读全部任务（100k 库下最贵的写后路径）。
    ///
    /// 与 [`load_snapshot`] 的投影口径逐项对齐：
    /// - 任务行取自 `detail.task`（`TodoTask` → `TodoTaskListItem` 同名字段）；
    /// - 标签按 label id 升序（`task_labels_projection` 的 `ORDER BY tl.task_id, l.id`）；
    /// - 提醒按 `(remind_at, id)` 升序（投影 `ORDER BY task_id, remind_at`）；
    /// - 附件旗标 = 存活附件列表非空；未完成子任务旗标 = 存在 `done == 0` 的子任务；
    /// - 关联旗标只看出边（`relation.task_id == 当前任务`，与 `task_dependency_flags`
    ///   的 `GROUP BY task_id` 同口径；入边不计）；
    /// - 计数用增量差量维护（[`Snapshot::apply_count_delta`]，与全量重算同口径）。
    ///
    /// 返回 `false` 表示无法局部收敛（详情缺失或任务行不在快照里），调用方应回落
    /// 整量 reload。会新增全局实体/新任务的写（新建标签、子任务转独立任务、完成重复
    /// 任务派生下一期）不走本函数。
    pub fn patch_from_detail(&mut self, data: &DetailData) -> bool {
        let Some(detail) = data.detail.as_ref() else {
            return false;
        };
        let Some(&index) = self.task_by_id.get(&data.task_id) else {
            return false;
        };
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        self.apply_detail_row(index, &detail.task, today_zero);
        self.apply_detail_projections(data, detail);
        true
    }

    /// 批量单任务写局部 patch：所有详情均对应快照里已存在的存活任务才收敛，
    /// 任一缺失返回 false（调用方回落整量 reload）。投影逐任务更新、计数按差量维护。
    pub fn patch_tasks_from_details(&mut self, details: &[DetailData]) -> bool {
        if details.is_empty() {
            return false;
        }
        let valid = details.iter().all(|data| {
            data.detail.as_ref().is_some_and(|detail| {
                detail.task.id == data.task_id
                    && detail.task.is_deleted == 0
                    && self.task_by_id.contains_key(&data.task_id)
            })
        });
        if !valid {
            return false;
        }
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        for data in details {
            let Some(detail) = data.detail.as_ref() else {
                return false;
            };
            let Some(&index) = self.task_by_id.get(&data.task_id) else {
                return false;
            };
            self.apply_detail_row(index, &detail.task, today_zero);
            self.apply_detail_projections(data, detail);
        }
        true
    }

    /// 完成写合并局部收敛：`patched` 为快照已有任务（完成实例），`upserted` 为
    /// 派生/新建任务（重复下一期）。全部校验通过才应用，计数按差量维护。
    pub fn patch_and_upsert_details(
        &mut self,
        patched: &[DetailData],
        upserted: &[DetailData],
    ) -> bool {
        if patched.is_empty() && upserted.is_empty() {
            return false;
        }
        let valid_patched = patched.iter().all(|data| {
            data.detail.as_ref().is_some_and(|detail| {
                detail.task.id == data.task_id
                    && detail.task.is_deleted == 0
                    && self.task_by_id.contains_key(&data.task_id)
            })
        });
        let valid_upserted = upserted.iter().all(|data| {
            data.detail
                .as_ref()
                .is_some_and(|detail| detail.task.id == data.task_id && detail.task.is_deleted == 0)
        });
        if !valid_patched || !valid_upserted {
            return false;
        }
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        for data in patched {
            let Some(detail) = data.detail.as_ref() else {
                return false;
            };
            let Some(&index) = self.task_by_id.get(&data.task_id) else {
                return false;
            };
            self.apply_detail_row(index, &detail.task, today_zero);
            self.apply_detail_projections(data, detail);
        }
        for data in upserted {
            let Some(detail) = data.detail.as_ref() else {
                return false;
            };
            if let Some(&index) = self.task_by_id.get(&data.task_id) {
                self.apply_detail_row(index, &detail.task, today_zero);
            } else {
                let row = task_list_item_from_detail(&detail.task);
                let delta = crate::logic::task_count_delta(
                    None,
                    Some(crate::logic::TaskCountFact::of(&row)),
                    today_zero,
                );
                self.tasks.insert(0, row);
                self.task_by_id.clear();
                for (index, task) in self.tasks.iter().enumerate() {
                    self.task_by_id.insert(task.id, index);
                }
                // 首位插入推移全部快照下标：倒排索引丢弃，下次搜索懒重建。
                self.search_index = None;
                self.apply_count_delta(&delta);
            }
            self.apply_detail_projections(data, detail);
        }
        true
    }

    /// 完成撤销局部收敛：恢复 `patched` 任务行并摘除派生下一期 `removed` 行；
    /// 校验全部命中后才应用，计数按差量维护。
    pub fn patch_and_remove_details(&mut self, patched: &[DetailData], removed: &[i64]) -> bool {
        if patched.is_empty() && removed.is_empty() {
            return false;
        }
        let valid_patched = patched.iter().all(|data| {
            data.detail.as_ref().is_some_and(|detail| {
                detail.task.id == data.task_id
                    && detail.task.is_deleted == 0
                    && self.task_by_id.contains_key(&data.task_id)
            })
        });
        if !valid_patched || removed.iter().any(|id| !self.task_by_id.contains_key(id)) {
            return false;
        }
        let removed_set: HashSet<i64> = removed.iter().copied().collect();
        if patched
            .iter()
            .any(|data| removed_set.contains(&data.task_id))
        {
            return false;
        }
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        let mut index_changed = false;
        for data in patched {
            let Some(detail) = data.detail.as_ref() else {
                return false;
            };
            let Some(&index) = self.task_by_id.get(&data.task_id) else {
                return false;
            };
            self.apply_detail_row(index, &detail.task, today_zero);
            self.apply_detail_projections(data, detail);
        }
        if !removed_set.is_empty() {
            for id in &removed_set {
                if let Some(&index) = self.task_by_id.get(id)
                    && let Some(task) = self.tasks.get(index)
                {
                    let delta = crate::logic::task_count_delta(
                        Some(crate::logic::TaskCountFact::of(task)),
                        None,
                        today_zero,
                    );
                    self.apply_count_delta(&delta);
                }
            }
            self.tasks.retain(|task| !removed_set.contains(&task.id));
            // retain 摘行后其余下标保序变化：倒排索引丢弃，下次搜索懒重建。
            self.search_index = None;
            index_changed = true;
            for id in &removed_set {
                self.task_label_index.remove(id);
                self.task_reminders.remove(id);
                self.reminder_task_ids.remove(id);
                self.attachment_task_ids.remove(id);
                self.open_subtask_task_ids.remove(id);
                self.relation_task_ids.remove(id);
                self.relation_counts.remove(id);
            }
        }
        if index_changed {
            self.task_by_id.clear();
            for (index, task) in self.tasks.iter().enumerate() {
                self.task_by_id.insert(task.id, index);
            }
        }
        true
    }

    /// 新建/恢复等新增任务行的局部收敛：任务已存在时等价 patch；不存在且存活时
    /// 把详情任务行插入快照首位并重建 id 索引。`detail.task.id` 与请求 task_id 不一致、
    /// 任务已删除或详情缺失时返回 false（调用方回落整量 reload）。
    pub fn upsert_from_detail(&mut self, data: &DetailData) -> bool {
        let Some(detail) = data.detail.as_ref() else {
            return false;
        };
        let source = &detail.task;
        if source.id != data.task_id || source.is_deleted != 0 {
            return false;
        }
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        if let Some(&index) = self.task_by_id.get(&data.task_id) {
            self.apply_detail_row(index, source, today_zero);
        } else {
            let row = task_list_item_from_detail(source);
            let delta = crate::logic::task_count_delta(
                None,
                Some(crate::logic::TaskCountFact::of(&row)),
                today_zero,
            );
            self.tasks.insert(0, row);
            self.task_by_id.clear();
            for (index, task) in self.tasks.iter().enumerate() {
                self.task_by_id.insert(task.id, index);
            }
            self.search_index = None;
            self.apply_count_delta(&delta);
        }
        self.apply_detail_projections(data, detail);
        true
    }

    /// 删除/批量删除的局部收敛：所有 id 均在快照里才摘行并清理该任务的投影映射，
    /// 任一缺失返回 false（调用方回落整量 reload，避免半摘行）。
    pub fn remove_tasks(&mut self, ids: &[i64]) -> bool {
        self.remove_tasks_tracked(ids).is_some()
    }

    /// 同 [`Snapshot::remove_tasks`]，但返回按顺序被摘除的旧下标序列（`swap_remove`
    /// 语义；壳层派生缓存按同样下标序列同步，无需整表重建）。
    pub fn remove_tasks_tracked(&mut self, ids: &[i64]) -> Option<Vec<usize>> {
        if ids.is_empty() {
            return None;
        }
        let mut unique: Vec<i64> = Vec::with_capacity(ids.len());
        let mut seen: HashSet<i64> = HashSet::with_capacity(ids.len());
        for id in ids {
            if seen.insert(*id) {
                unique.push(*id);
            }
        }
        if unique.iter().any(|id| !self.task_by_id.contains_key(id)) {
            return None;
        }
        self.ensure_counts_valid();
        let today_zero = local_today_zero();
        let mut removed_indices = Vec::with_capacity(unique.len());
        for id in &unique {
            let index = self.task_by_id.remove(id)?;
            let task = self.tasks.swap_remove(index);
            if let Some(search) = self.search_index.as_mut() {
                search.remove_task(&task, index);
            }
            let delta = crate::logic::task_count_delta(
                Some(crate::logic::TaskCountFact::of(&task)),
                None,
                today_zero,
            );
            self.apply_count_delta(&delta);
            if index < self.tasks.len() {
                let moved_id = self.tasks[index].id;
                self.task_by_id.insert(moved_id, index);
            }
            self.task_label_index.remove(id);
            self.task_reminders.remove(id);
            self.reminder_task_ids.remove(id);
            self.attachment_task_ids.remove(id);
            self.open_subtask_task_ids.remove(id);
            self.relation_task_ids.remove(id);
            self.relation_counts.remove(id);
            removed_indices.push(index);
        }
        Some(removed_indices)
    }

    fn apply_detail_row(
        &mut self,
        index: usize,
        source: &orbit_core::models::business::TodoTask,
        today_zero: i64,
    ) {
        let old_fact = crate::logic::TaskCountFact::of(&self.tasks[index]);
        let old_search_text = self.search_index.as_ref().map(|_| {
            let row = &self.tasks[index];
            (row.title.clone(), row.description.clone())
        });
        {
            let row = &mut self.tasks[index];
            row.title = source.title.clone();
            row.description = source.description.clone();
            row.project_id = source.project_id;
            row.priority = source.priority;
            row.status = source.status.clone();
            row.done = source.done;
            row.done_at = source.done_at;
            row.due_date = source.due_date;
            row.start_date = source.start_date;
            row.repeat_mode = source.repeat_mode;
            row.percent_done = source.percent_done;
            row.position = source.position;
            row.is_favorite = source.is_favorite;
            row.my_day_date = source.my_day_date;
            row.duration_minutes = source.duration_minutes;
            row.is_deleted = source.is_deleted;
            row.created_at = source.created_at;
            row.updated_at = source.updated_at;
        }
        let new_fact = crate::logic::TaskCountFact::of(&self.tasks[index]);
        let delta = crate::logic::task_count_delta(Some(old_fact), Some(new_fact), today_zero);
        self.apply_count_delta(&delta);
        if let (Some(search), Some((old_title, old_description))) =
            (self.search_index.as_mut(), old_search_text)
        {
            search.replace_task_texts(
                &old_title,
                old_description.as_deref(),
                &self.tasks[index],
                index,
            );
        }
    }

    fn apply_detail_projections(
        &mut self,
        data: &DetailData,
        detail: &orbit_core::api::todo_api::TodoTaskDetail,
    ) {
        // 标签投影：按 label id 升序（与装载投影 ORDER BY tl.task_id, l.id 同序）；
        // 只存标签 id 表，文案/色值由 snapshot.labels 单份解析。详情包里的标签定义
        // 同时并回 labels（新建标签后任务 patch 走局部收敛时无需等待整量重载）。
        for item in &detail.labels {
            match self.label_index.get(&item.label.id).copied() {
                Some(index) => {
                    if let Some(existing) = self.labels.get_mut(index) {
                        *existing = item.label.clone();
                    }
                }
                None => {
                    let index = self.labels.len();
                    self.labels.push(item.label.clone());
                    self.label_index.insert(item.label.id, index);
                }
            }
        }
        let mut label_ids: Vec<i64> = detail.labels.iter().map(|item| item.label.id).collect();
        label_ids.sort_unstable();
        label_ids.dedup();
        if label_ids.is_empty() {
            self.task_label_index.remove(&data.task_id);
        } else {
            self.task_label_index.insert(data.task_id, label_ids);
        }
        // 提醒投影：remind_at 升序（只读徽标数据源）。
        let mut reminders: Vec<orbit_core::api::todo_api::ProjectedReminder> = detail
            .reminders
            .iter()
            .map(|item| orbit_core::api::todo_api::ProjectedReminder {
                id: item.id,
                remind_at: item.remind_at,
            })
            .collect();
        reminders.sort_by_key(|item| (item.remind_at, item.id));
        if reminders.is_empty() {
            self.task_reminders.remove(&data.task_id);
            self.reminder_task_ids.remove(&data.task_id);
        } else {
            self.task_reminders.insert(data.task_id, reminders);
            self.reminder_task_ids.insert(data.task_id);
        }
        // 附件旗标：存活挂接非空（与 task_attachment_flags 的 DISTINCT 口径一致）。
        if data.attachments.is_empty() {
            self.attachment_task_ids.remove(&data.task_id);
        } else {
            self.attachment_task_ids.insert(data.task_id);
        }
        // 未完成子任务旗标：存在 done == 0 的存活子任务。
        if detail.subtasks.iter().any(|item| item.done == 0) {
            self.open_subtask_task_ids.insert(data.task_id);
        } else {
            self.open_subtask_task_ids.remove(&data.task_id);
        }
        // 关联旗标：只看出边（task_id == 当前任务）；入边不计（与 GROUP BY task_id 同口径）。
        let relation_count = data
            .relations
            .iter()
            .filter(|relation| relation.task_id == data.task_id)
            .count() as i64;
        if relation_count > 0 {
            self.relation_task_ids.insert(data.task_id);
            self.relation_counts.insert(data.task_id, relation_count);
        } else {
            self.relation_task_ids.remove(&data.task_id);
            self.relation_counts.remove(&data.task_id);
        }
    }
}

/// 详情全列任务 → 首屏快照瘦行（字段同口径搬运，仅保留列表/投影消费列）。
fn task_list_item_from_detail(source: &orbit_core::models::business::TodoTask) -> TodoTaskListItem {
    TodoTaskListItem {
        id: source.id,
        title: source.title.clone(),
        description: source.description.clone(),
        project_id: source.project_id,
        priority: source.priority,
        status: source.status.clone(),
        done: source.done,
        done_at: source.done_at,
        due_date: source.due_date,
        start_date: source.start_date,
        repeat_mode: source.repeat_mode,
        percent_done: source.percent_done,
        position: source.position,
        is_favorite: source.is_favorite,
        my_day_date: source.my_day_date,
        duration_minutes: source.duration_minutes,
        is_deleted: source.is_deleted,
        created_at: source.created_at,
        updated_at: source.updated_at,
    }
}

/// 详情面板按需装载的关联数据（打开任务时一次取齐）。
#[derive(Default, Clone)]
pub struct DetailData {
    pub task_id: i64,
    pub detail: Option<orbit_core::api::todo_api::TodoTaskDetail>,
    pub attachments: Vec<orbit_core::api::asset_api::TaskAttachmentView>,
    pub activity: Vec<orbit_core::api::activity_log_api::ActivityLogRow>,
    /// 活动流摘要（与 `activity` 同序；装载时一次解析 detail JSON，渲染期不再逐行重算）。
    pub activity_summaries: Vec<Option<String>>,
    /// 子任务树拍平（`(subtasks 下标, 缩进深度)`；装载时一次 DFS）。
    pub subtask_rows: Vec<(usize, usize)>,
    /// 子任务完成数（装载时一次计数）。
    pub subtask_done: usize,
    /// 关联任务（双向：本任务是 task_id 或 other_task_id）。
    pub relations: Vec<orbit_core::models::business::TodoTaskRelation>,
}

pub enum Msg {
    UnlockRequired,
    Ready {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
    Snapshot(Box<Snapshot>),
    Failed(String),
    Unlocked {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
    /// 诊断分区：日志目录概览（进入分区时按需装载，不随首屏）。
    Logs(Box<LogOverview>),
    /// 同步分区：账本（`sync_state.json`）；读取失败保留错误文案。
    SyncLedger(Result<Box<orbit_core::cloud_sync::state::SyncState>, String>),
    /// 节假日范围补写进度（core 广播订阅转发；`Done` 后监听任务退出）。
    HolidayProgress(Box<orbit_core::api::holiday_api::HolidayProgress>),
    /// 写路径失败：页面顶部错误横幅显示。
    Error(String),
    /// 写路径成功、正在重载（仅用于状态栏/忙碌提示）。
    Reloading,
    /// db-change 广播（合并窗口后的批次；时刻用于与显式 reload 去重）。
    /// `relevant=false` 表示本批只含提醒/通知日志等不改变首屏快照的写：
    /// 仅更新侧栏铃铛等轻量态，不触发 50k 全量快照重拉。
    DbChanged {
        at: std::time::Instant,
        relevant: bool,
    },
    /// 回收站装载完成。
    Trash(Vec<orbit_core::models::business::TodoTask>),
    /// 回收站静默刷新完成（手动刷新/恢复后回填，不改首屏忙碌态）。
    TrashReloaded(Vec<orbit_core::models::business::TodoTask>),
    /// 清理过期墓碑后刷新回收站（带结果提示）。
    TrashRefreshed {
        tasks: Vec<orbit_core::models::business::TodoTask>,
        message: String,
    },
    /// 详情关联数据装载完成。
    Detail(Box<DetailData>),
    /// 写已完成，快照装载被更新的一次写取代：触发一次合并重载。
    ReloadNeeded,
    /// 详情写路径（局部 patch）：只重载了详情包；状态层用 `patch_from_detail`
    /// 原地更新快照该任务行与投影，不再整量重查快照。
    DetailPatched(Box<DetailData>),
    /// 详情写路径（局部 patch）并新建标签：随详情包重载标签表。
    DetailPatchedWithLabels {
        data: Box<DetailData>,
        labels: Vec<TodoLabel>,
    },
    /// 单任务写路径（局部 patch，详情面板未打开/未选中该任务）：只更新快照该
    /// 任务行与投影；若响应到达时该任务详情已打开则顺带刷新详情包。
    TaskPatched(Box<DetailData>),
    /// 新建任务写路径（局部 patch）：写成功后只装载新任务详情包并插入快照，
    /// 不再整量 `load_snapshot`。
    TaskCreated(Box<DetailData>),
    /// 删除/批量删除写路径（局部 patch）：写成功后从快照摘除这些任务行并清理投影。
    TasksRemoved(Vec<i64>),
    /// 批量恢复写路径（局部 patch）：写成功后只装载这些任务详情包并 upsert 回快照。
    TasksCreated(Vec<DetailData>),
    /// 批量单任务写路径（局部 patch）：写成功后只装载这些任务详情包并原地更新快照行与投影。
    TasksPatched(Vec<DetailData>),
    /// 项目域写路径（局部 patch）：写成功后只重载项目列表/归档/待回顾。
    ProjectsPatched(Box<ProjectPatch>),
    /// 新建任务并可能新建项目/标签的局部 patch：详情包 + 可选的实体域重载。
    TaskCreatedWithMeta {
        detail: Box<DetailData>,
        project_patch: Option<Box<ProjectPatch>>,
        labels: Option<Vec<TodoLabel>>,
    },
    /// 不改变首屏快照的写路径完成（如回收站彻底删除），只释放忙态。
    WriteFinished,
    /// 设置页数据装载完成。
    Settings(Box<SettingsData>),
    /// 设置写路径：设置数据与首屏快照同时更新，附一行操作结果。
    SettingsAndSnapshot {
        data: Box<SettingsData>,
        snapshot: Box<Snapshot>,
        message: String,
    },
    /// 一次性操作结果（连接测试/同步/备份/维护）。
    Operation {
        ok: bool,
        message: String,
    },
    /// 轻提示（异步动作的即时反馈，如提醒推迟结果）。
    Toast(String, crate::state::ToastKind),
    /// 手动/诊断同步收尾：提示 + 刷新设置/账本/云备份（对齐 Tauri sync-finished 链）。
    SyncFinished {
        message: String,
        kind: crate::state::ToastKind,
    },
    /// 改后即同步（仅推送）收尾：成功静默，失败只留日志/密钥错误走恢复页。
    PushOnlyDone(Result<(), String>),
    /// 附件图片解码句柄（缩略图 / lightbox；解码在 ImageCache worker 上完成）。
    AttachmentImage {
        hash: String,
        image: rune::Image,
    },
    /// 附件图片读取失败（云端未落地 / 非图片）：记入失败集，避免重试风暴。
    AttachmentImageFailed(String),
    /// 编辑器写路径结果（标签 / 保存筛选器 / 模板）；成功时带局部重载的设置实体域。
    EditorDone {
        /// 1 标签 / 2 筛选器 / 3 模板
        target: u8,
        ok: bool,
        message: String,
        meta: Option<Box<MetaPatch>>,
    },
    /// 新建抽屉内联新建标签：返回新标签 id 与重载后的标签表（用于自动勾选）。
    InlineLabelDone(Result<(i64, Vec<TodoLabel>), String>),
    /// 更新检查完成（`Ok(None)` = 已是最新版本）。
    UpdateChecked(Box<Result<Option<crate::updater::DesktopUpdate>, String>>),
    /// 更新包下载 + 验签完成（字节 + 版本；安装由状态层拉起）。
    UpdateDownloaded(Box<Result<(Vec<u8>, String), String>>),
    /// 全局搜索结果（带查询代次，丢弃过期响应；失败进入错误态而非空结果）。
    Search {
        generation: u64,
        result: Result<Box<orbit_core::api::business_api::GlobalSearchResult>, String>,
    },
    /// 彻底删除撤销窗口到期（代次匹配才提交）。
    PurgeDeadline(u64),
    /// 到期提醒 / 每日摘要轮询结果。
    Notifications(NotificationPoll),
    /// 同步冲突记录装载完成。
    Conflicts(Vec<orbit_core::api::sync_conflict_api::SyncConflict>),
    /// 云端备份列表装载完成（失败保留错误文案，不伪装成空列表）。
    CloudBackups(Result<Vec<CloudBackupEntry>, String>),
    /// 恢复预览完成（确认前不写库）。
    RestorePreview(Box<crate::state::PendingRestore>),
    /// 通知历史装载完成（设置「通知」分区）。
    NotificationLog(Vec<orbit_core::api::notification_log_api::NotificationLogRow>),
    /// CSV/ICS 导入预览完成（错误在 UI 横幅提示）。
    CsvPreview(Box<Result<orbit_core::api::csv_import_api::CsvImportPreview, String>>),
    /// CSV/ICS 导入执行完成（成功后由事件泵重拉快照）。
    CsvImported(Box<Result<orbit_core::api::csv_import_api::CsvImportStats, String>>),
    /// CSV/ICS 导入任务轮询（processed/total/finished/cancelled）。
    CsvJobStatus(Box<Result<orbit_core::api::csv_import_api::ImportJobStatus, String>>),
    /// 手动同步结果：命中 `[key_mismatch]` 时打开恢复面板。
    SyncOutcome {
        message: String,
        key_mismatch: bool,
    },
    /// 主密码设置/清除后的进程内重启（重新走 boot_dir）。
    Reboot(Box<BootOutcome>),
    /// 密钥包导入成功（关闭恢复面板并提示）。
    SyncRecovered(String),
    /// 「规划今天」排程预览装载完成。
    PlanDay(Box<Result<orbit_core::api::day_planner_api::DayPlan, String>>),
    /// 排程偏好装载完成（规划今天弹层的偏好编辑初值）。
    PlanPrefs(Box<orbit_core::api::day_planner_api::DayPlanPrefs>),
    /// 统计聚合装载完成（聚合视图 + 与本地任务变更同步维护的增量索引）。
    Stats(
        Box<
            Result<
                (
                    orbit_core::api::stats_api::StatsAggregate,
                    orbit_core::api::stats_api::StatsIndex,
                ),
                String,
            >,
        >,
    ),
    /// 完成任务局部 patch：完成实例 + 可选派生下一期实例；下一期截止时间与 id
    /// 供 Ctrl+Z 回收，`toast_next` 决定是否提示「已生成下一期」（列表勾选口径）。
    TaskCompleted {
        detail: Box<DetailData>,
        next: Option<Box<DetailData>>,
        next_due: Option<i64>,
        next_instance: Option<i64>,
        toast_next: bool,
    },
    /// 批量完成局部 patch：逐任务下一期 id + 完成/派生实例详情包。
    BatchCompleted {
        items: Vec<(i64, Option<i64>)>,
        completed: Vec<DetailData>,
        created: Vec<DetailData>,
    },
    /// 完成/批量完成撤销局部 patch：恢复原任务并摘除派生下一期。
    CompletionUndone {
        restored: Vec<DetailData>,
        removed: Vec<i64>,
    },
    /// 退出前同步完成（成功/失败/超时都继续退出，失败原因只进日志）。
    ExitSyncDone(Result<String, String>),
    /// 云端孤儿附件扫描结果（诊断分区展示逐项勾选清单）。
    CloudOrphans(Box<Result<orbit_core::api::cloud_sync_api::CloudUnusedScanResult, String>>),
    /// 云端孤儿附件删除结果：请求的 hash 列表 + 删除结果（随后刷新扫描清单）。
    CloudOrphansDeleted(
        Box<(
            Vec<String>,
            Result<orbit_core::api::cloud_sync_api::CloudUnusedDeleteResult, String>,
        )>,
    ),
    /// 本地未使用附件扫描结果。
    UnusedAttachments(Box<Result<Vec<orbit_core::api::asset_api::UnusedAttachmentView>, String>>),
    /// 本地未使用附件删除结果（删除条数）。
    UnusedAttachmentsDeleted(Result<usize, String>),
    /// DEV-only 示例数据生成/清除结果：`(写入/清除行数, 耗时 ms, 生成前清掉的行数)`。
    DevSeedDone {
        clear: bool,
        result: Result<(i64, i64, i64), String>,
    },
    /// 备份偏好保存完成（core `save_backup_prefs`）：成功回填 `settings_data.backup_prefs`。
    BackupPrefsSaved {
        ok: bool,
        message: String,
        prefs: Box<orbit_core::full_sync_backup::backup_prefs::BackupPrefs>,
    },
}

/// 解析生效数据目录（与 Tauri `data_dir.rs` / GPUI `resolve_data_dir` 同口径）。
/// 诊断日志目录（env_logger 文件目标；`logs/orbit.log`）。
pub fn log_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

/// 日志文件行（诊断分区清单；按修改时间倒序，最多 [`LOG_FILE_LIMIT`] 个）。
#[derive(Clone)]
pub struct LogFileView {
    pub name: String,
    pub size_bytes: i64,
    pub modified_ms: i64,
}

/// 诊断日志概览：目录路径 + 文件清单（目录不可读时 files 为空）。
#[derive(Default, Clone)]
pub struct LogOverview {
    pub dir: String,
    /// 目录可读；false 时 `reason` 给出原因（与 Tauri `LogOverview.readable` 同口径）。
    pub readable: bool,
    pub reason: Option<String>,
    pub files: Vec<LogFileView>,
}

const LOG_FILE_LIMIT: usize = 20;

/// 读取日志目录概览（与 Tauri `log_cmd::log_overview` 同口径：只列普通文件、
/// 按修改时间倒序、截断 20 个；目录缺失/不可读返回空清单，不报错）。
pub fn log_overview(data_dir: &Path) -> LogOverview {
    let dir = log_dir(data_dir);
    let dir_string = dir.to_string_lossy().to_string();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) => {
            return LogOverview {
                dir: dir_string,
                readable: false,
                reason: Some(format!("日志目录不可读：{error}")),
                files: Vec::new(),
            };
        }
    };
    let mut files: Vec<LogFileView> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified_ms = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|delta| delta.as_millis() as i64)
                .unwrap_or(0);
            Some(LogFileView {
                name: entry.file_name().to_string_lossy().to_string(),
                size_bytes: meta.len() as i64,
                modified_ms,
            })
        })
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.modified_ms));
    files.truncate(LOG_FILE_LIMIT);
    LogOverview {
        dir: dir_string,
        readable: true,
        reason: None,
        files,
    }
}

/// 同步账本（只读诊断）：`sync_state.json` 的水位线 / epoch / 设备 / 远端桶指纹。
/// 与 Tauri `cloud_sync_get_state` 同源（core `SyncStateStore`），文件缺失返回默认账本。
pub fn sync_ledger(data_dir: &Path) -> Result<orbit_core::cloud_sync::state::SyncState, String> {
    orbit_core::cloud_sync::state::SyncStateStore::new(data_dir)
        .load()
        .map_err(|error| error.to_string())
}

pub fn resolve_data_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("ORBIT_DATA_DIR") {
        let custom = PathBuf::from(custom);
        if custom.is_absolute() {
            let _ = std::fs::create_dir_all(&custom);
            return custom;
        }
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    let identifier = if cfg!(debug_assertions) {
        DEV_IDENTIFIER
    } else {
        APP_IDENTIFIER
    };
    let default_dir = base.join(identifier);
    let _ = std::fs::create_dir_all(&default_dir);

    let override_path = default_dir.join(OVERRIDE_FILE_NAME);
    if override_path.exists()
        && let Ok(content) = std::fs::read_to_string(&override_path)
        && let Ok(config) = serde_json::from_str::<DataDirOverride>(&content)
    {
        let custom = PathBuf::from(&config.data_dir);
        if custom.is_dir() {
            return custom;
        }
    }
    default_dir
}

#[derive(serde::Deserialize)]
struct DataDirOverride {
    data_dir: String,
}

/// 本地时区「今天零点」毫秒时间戳（与前端 `todayZero` 同口径）。
pub fn local_today_zero() -> i64 {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis().rem_euclid(86_400_000))
}

pub enum BootOutcome {
    UnlockRequired,
    Ready {
        pool: SqlitePool,
        snapshot: Box<Snapshot>,
    },
}

/// 全局加密配置存储注册状态：一次进程只注册一次（与 Tauri setup 早期同口径）。
static GLOBAL_CONFIG_STORAGE: OnceLock<()> = OnceLock::new();

/// 注册全局 `EncryptedConfigStorage`：CEK 存系统钥匙串 `orbit.sync-crypto/config-cek`，
/// 与 Tauri/GPUI 共用同一条目与同一数据目录。
///
/// 必须在任何 `full_sync_backup` / `sync_config` 偏好读取之前调用：否则 Tauri 写下的
/// `*.enc` 会被当成不存在，自动备份计划与设备名回退默认值并以明文重写。
/// 无钥匙串（非 Windows / 权限被撤销）时静默降级明文，不阻断启动。
fn ensure_global_config_storage(dir: &Path) {
    if GLOBAL_CONFIG_STORAGE.get().is_some() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let storage = orbit_core::config_enc::storage::EncryptedConfigStorage::new(
            Arc::new(KeyringCekProvider),
            dir.to_path_buf(),
        );
        let _ = orbit_core::config_enc::registry::set_global_storage(storage);
        let _ = GLOBAL_CONFIG_STORAGE.set(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = dir;
        let _ = GLOBAL_CONFIG_STORAGE.set(());
    }
}

#[cfg(target_os = "windows")]
struct KeyringCekProvider;

#[cfg(target_os = "windows")]
impl orbit_core::config_enc::cek::CekProvider for KeyringCekProvider {
    fn get_or_create(
        &self,
    ) -> Result<
        [u8; orbit_core::config_enc::cek::CEK_LEN],
        orbit_core::config_enc::error::ConfigEncError,
    > {
        use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
        use orbit_core::config_enc::cek::{CEK_LEN, generate_cek};
        use orbit_core::config_enc::error::ConfigEncError;
        let entry = keyring::Entry::new("orbit.sync-crypto", "config-cek")
            .map_err(|error| ConfigEncError::CekUnavailable(format!("钥匙串不可用: {error}")))?;
        match entry.get_password() {
            Ok(encoded) => {
                let bytes = BASE64
                    .decode(encoded)
                    .map_err(|error| ConfigEncError::Corrupted(format!("CEK 解码失败: {error}")))?;
                let len = bytes.len();
                bytes.try_into().map_err(|_| {
                    ConfigEncError::Corrupted(format!("CEK 长度异常: {len} != {CEK_LEN}"))
                })
            }
            Err(keyring::Error::NoEntry) => {
                let cek = generate_cek();
                entry.set_password(&BASE64.encode(cek)).map_err(|error| {
                    ConfigEncError::CekUnavailable(format!("CEK 写入失败: {error}"))
                })?;
                Ok(cek)
            }
            Err(error) => Err(ConfigEncError::CekUnavailable(format!(
                "CEK 读取失败: {error}"
            ))),
        }
    }

    fn is_available(&self) -> bool {
        keyring::Entry::new("orbit.sync-crypto", "config-cek")
            .map(|entry| matches!(entry.get_password(), Ok(_) | Err(keyring::Error::NoEntry)))
            .unwrap_or(false)
    }
}

/// 启动任务（需要 `'static` 才能投递到 tokio runtime）。
pub async fn boot_dir(dir: PathBuf) -> Result<BootOutcome, String> {
    ensure_global_config_storage(&dir);
    let _ = orbit_core::context::set_device_id(settings::ensure_device_id(&dir));
    let db_path = lifecycle::db_path(&dir);
    if lifecycle::has_master_auth(&dir) {
        return Ok(BootOutcome::UnlockRequired);
    }
    let pool = init_pool_unencrypted(&db_path)
        .await
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    let snapshot = load_snapshot(&pool)
        .await
        .map_err(|e| format!("首屏数据加载失败：{e}"))?;
    restore_sync_session(&dir);
    Ok(BootOutcome::Ready {
        pool,
        snapshot: Box::new(snapshot),
    })
}

pub async fn unlock_dir(dir: PathBuf, password: String) -> Result<(SqlitePool, Snapshot), String> {
    ensure_global_config_storage(&dir);
    let _ = orbit_core::context::set_device_id(settings::ensure_device_id(&dir));
    let meta = lifecycle::load_master_auth(&dir)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "主密码元数据不存在".to_string())?;
    let (db_key, upgraded) = unlock_master_auth(&password, &meta).map_err(|e| e.to_string())?;
    if let Some(meta) = upgraded {
        lifecycle::save_master_auth(&dir, &meta).map_err(|e| e.to_string())?;
    }
    let pragma_key = format!("x'{}'", db_key_to_hex(&db_key));
    let pool = init_pool(&lifecycle::db_path(&dir), Some(&pragma_key))
        .await
        .map_err(|e| format!("加密数据库初始化失败：{e}"))?;
    let snapshot = load_snapshot(&pool)
        .await
        .map_err(|e| format!("首屏数据加载失败：{e}"))?;
    restore_sync_session(&dir);
    Ok((pool, snapshot))
}

/// 装载首屏快照：计数从已装载任务单遍聚合（与 GPUI 同口径，逾期算入今天/近 7 天）。
pub async fn load_snapshot(pool: &SqlitePool) -> Result<Snapshot, String> {
    load_snapshot_with_limit(pool, SNAPSHOT_TASK_LIMIT).await
}

/// 以指定上限装载快照（测试可注入小上限验证截断语义，生产固定走常量）。
async fn load_snapshot_with_limit(pool: &SqlitePool, limit: usize) -> Result<Snapshot, String> {
    load_snapshot_with_limit_and_page(pool, limit, SNAPSHOT_PAGE_SIZE).await
}

/// 键集分页装载快照（R50）：`updated_at DESC, id DESC` 游标循环，保留与旧单页
/// `list_with_description` 相同的倒序语义；`limit` 仅作硬上限，超过才截断。
async fn load_snapshot_with_limit_and_page(
    pool: &SqlitePool,
    limit: usize,
    page_size: u32,
) -> Result<Snapshot, String> {
    let today_zero = local_today_zero();
    let today_end = today_zero + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;

    let filter = ListFilter {
        sort_key: Some("updated".to_string()),
        sort_dir: Some("desc".to_string()),
        ..Default::default()
    };
    let mut tasks: Vec<TodoTaskListItem> = Vec::new();
    let mut cursor: Option<orbit_core::models::business::ListCursor> = None;
    let mut tasks_truncated = false;
    let budget = limit.saturating_add(1);
    let page_size = page_size.clamp(1, 1000) as usize;
    loop {
        let want = budget.saturating_sub(tasks.len()).min(page_size);
        if want == 0 {
            break;
        }
        let page = business_api::list_todo_tasks_page_with_description(
            pool,
            &filter,
            cursor.as_ref(),
            want as u32,
        )
        .await
        .map_err(|e| e.to_string())?;
        let got = page.items.len();
        tasks.extend(page.items);
        if tasks.len() > limit {
            tasks.truncate(limit);
            tasks_truncated = true;
            break;
        }
        if got == 0 || !page.has_more {
            break;
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }

    let mut undone = 0i64;
    let mut done = 0i64;
    let mut today = 0i64;
    let mut week = 0i64;
    let mut favorite = 0i64;
    let mut project_undone: HashMap<i64, i64> = HashMap::new();
    let mut ungrouped_undone = 0i64;
    let mut myday = 0i64;
    let mut planned = 0i64;
    for task in &tasks {
        if task.done != 0 {
            done += 1;
            continue;
        }
        undone += 1;
        if task.my_day_date == Some(today_zero) {
            myday += 1;
        }
        if task.due_date.is_some() {
            planned += 1;
        }
        if task.due_date.is_some_and(|due| due < today_end) {
            today += 1;
        }
        if task.due_date.is_some_and(|due| due < week_end) {
            week += 1;
        }
        if task.is_favorite != 0 {
            favorite += 1;
        }
        match task.project_id {
            Some(id) => *project_undone.entry(id).or_insert(0) += 1,
            None => ungrouped_undone += 1,
        }
    }

    let list_filter = ListFilter {
        page: 1,
        page_size: 500,
        ..Default::default()
    };
    // 标签选择器展示全量（Tauri 侧 page_size 1000 + `allLabels.map`）；
    // 其余实体仍按 500 上限装载，避免快照整体放大。
    let label_filter = ListFilter {
        page: 1,
        page_size: 1000,
        ..Default::default()
    };
    let (
        projects,
        archived_projects,
        labels,
        templates,
        holidays,
        label_groups,
        saved_filters,
        reminder_rows,
        attachment_rows,
        open_subtask_rows,
        relation_rows,
    ) = tokio::join!(
        business_api::list_todo_projects(pool, &list_filter),
        business_api::list_archived_todo_projects(pool),
        business_api::list_todo_labels(pool, &label_filter),
        orbit_core::api::template_api::list_templates(pool),
        orbit_core::api::holiday_api::list_holidays(pool),
        orbit_core::api::todo_api::task_labels_projection(pool),
        orbit_core::api::saved_filter_api::list_saved_filters(pool),
        orbit_core::api::todo_api::task_reminders_projection(pool),
        orbit_core::api::todo_api::task_attachment_flags(pool),
        orbit_core::api::todo_api::task_open_subtask_flags(pool),
        orbit_core::api::todo_api::task_dependency_flags(pool),
    );
    let projects = projects.map_err(|e| e.to_string())?;
    let labels = labels.map_err(|e| e.to_string())?;
    let archived_projects = archived_projects.unwrap_or_default();
    let templates = templates.unwrap_or_default();
    let holidays = holidays
        .map(|rows| {
            rows.into_iter()
                .map(|row| (row.date, (row.is_holiday, row.name)))
                .collect()
        })
        .unwrap_or_default();
    // 标签投影：只保留任务→标签 id 表（标签文案/色值统一由 snapshot.labels 单份承载）。
    let task_label_index: HashMap<i64, Vec<i64>> = label_groups
        .map(|groups| {
            groups
                .into_iter()
                .map(|group| {
                    (
                        group.task_id,
                        group.labels.into_iter().map(|chip| chip.id).collect(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let label_index: HashMap<i64, usize> = labels
        .iter()
        .enumerate()
        .map(|(index, label)| (label.id, index))
        .collect();
    let saved_filters = saved_filters.unwrap_or_default();
    let filter_conditions: HashMap<i64, Option<crate::logic::SavedFilterConditions>> =
        saved_filters
            .iter()
            .map(|filter| {
                (
                    filter.id,
                    crate::logic::parse_saved_filter_conditions(&filter.conditions),
                )
            })
            .collect();
    // 提醒行保留整组（行内徽标要展示 HH:mm 与 fired 态），存活性已由投影 SQL 过滤。
    let task_reminders: HashMap<i64, Vec<orbit_core::api::todo_api::ProjectedReminder>> =
        reminder_rows
            .map(|rows| {
                rows.into_iter()
                    .map(|group| (group.task_id, group.reminders))
                    .collect()
            })
            .unwrap_or_default();
    let reminder_task_ids = task_reminders.keys().copied().collect();
    let attachment_task_ids = attachment_rows
        .map(|rows| rows.into_iter().map(|row| row.task_id).collect())
        .unwrap_or_default();
    let open_subtask_task_ids = open_subtask_rows
        .map(|rows| rows.into_iter().map(|row| row.task_id).collect())
        .unwrap_or_default();
    let (relation_task_ids, relation_counts): (HashSet<i64>, HashMap<i64, i64>) = relation_rows
        .map(|rows| {
            let mut ids = HashSet::new();
            let mut counts = HashMap::new();
            for row in rows {
                if row.relation_count > 0 {
                    ids.insert(row.task_id);
                    counts.insert(row.task_id, row.relation_count);
                }
            }
            (ids, counts)
        })
        .unwrap_or_default();
    let task_by_id = tasks
        .iter()
        .enumerate()
        .map(|(index, task)| (task.id, index))
        .collect();

    let review_due = orbit_core::api::project_review_api::list_projects_due_for_review(
        pool,
        chrono::Local::now().timestamp_millis(),
    )
    .await
    .unwrap_or_default();
    let today_load = crate::logic::today_load(&tasks);
    Ok(Snapshot {
        all: undone + done,
        undone,
        done,
        today,
        week,
        favorite,
        myday,
        planned,
        project_index: projects
            .iter()
            .enumerate()
            .map(|(index, project)| (project.id, index))
            .collect(),
        projects,
        archived_projects,
        labels,
        label_index,
        templates,
        saved_filters,
        filter_conditions,
        holidays,
        project_undone,
        ungrouped_undone,
        tasks,
        task_by_id,
        task_label_index,
        task_reminders,
        reminder_task_ids,
        attachment_task_ids,
        open_subtask_task_ids,
        relation_task_ids,
        relation_counts,
        tasks_truncated,
        review_due,
        counts_valid: true,
        today_load,
        search_index: None,
    })
}

// ── 写路径（全部经 core，不在壳层复刻业务规则） ──────────────────────────────

pub async fn complete(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::todo_api::complete_todo_task(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 完成并推进重复任务：返回 `(下一期截止, 下一期任务 id)`。
///
/// 下一期 id 供字段撤销（Ctrl+Z）回收推进生成的实例（Tauri `batch-actions`
/// 跟踪克隆 id 同口径）。
pub async fn complete_with_next(
    pool: &SqlitePool,
    id: i64,
) -> Result<(Option<i64>, Option<i64>), String> {
    orbit_core::api::todo_api::complete_todo_task(pool, id)
        .await
        .map(|result| {
            let next = result.next_instance;
            (
                next.as_ref().and_then(|task| task.due_date),
                next.as_ref().map(|task| task.id),
            )
        })
        .map_err(|e| e.to_string())
}

pub async fn uncomplete(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        status: Some("pending".to_string()),
        done: Some(0),
        done_at: Some(None),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 字段级撤销：直接恢复完成态与完成时间（不走重复引擎，不派生下一期）。
pub async fn restore_completion(
    pool: &SqlitePool,
    id: i64,
    done: bool,
    done_at: Option<i64>,
) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        status: Some(if done { "done" } else { "pending" }.to_string()),
        done: Some(i32::from(done)),
        done_at: Some(done_at),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn create_task(
    pool: &SqlitePool,
    title: String,
    due_date: Option<i64>,
) -> Result<(), String> {
    business_api::create_todo_task(
        pool,
        &TodoTaskCreateInput {
            title,
            due_date,
            ..Default::default()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn create_project(pool: &SqlitePool, title: String) -> Result<i64, String> {
    business_api::create_todo_project(
        pool,
        &orbit_core::models::business::TodoProjectCreateInput {
            title,
            description: None,
            hex_color: Some("#3b82f6".to_string()),
            sort_order: None,
            parent_uuid: None,
        },
    )
    .await
    .map(|p| p.id)
    .map_err(|e| e.to_string())
}

/// 项目编辑器新建（标题/颜色/父项目）。
pub async fn create_project_input(
    pool: &SqlitePool,
    input: orbit_core::models::business::TodoProjectCreateInput,
) -> Result<i64, String> {
    business_api::create_todo_project(pool, &input)
        .await
        .map(|p| p.id)
        .map_err(|e| e.to_string())
}

pub async fn create_task_full(
    pool: &SqlitePool,
    title: String,
    due: Option<i64>,
    priority: i32,
    project_id: Option<i64>,
) -> Result<i64, String> {
    business_api::create_todo_task(
        pool,
        &TodoTaskCreateInput {
            title,
            due_date: due,
            priority: Some(priority),
            project_id,
            ..Default::default()
        },
    )
    .await
    .map(|task| task.id)
    .map_err(|e| e.to_string())
}

/// 完整新建（抽屉）：一次提交全部字段，壳层不拼业务规则。
pub async fn create_task_input(
    pool: &SqlitePool,
    input: TodoTaskCreateInput,
) -> Result<i64, String> {
    business_api::create_todo_task(pool, &input)
        .await
        .map(|task| task.id)
        .map_err(|e| e.to_string())
}

pub async fn update_task_text(
    pool: &SqlitePool,
    id: i64,
    title: String,
    description: Option<String>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            title: Some(title),
            description: Some(description),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 拖拽排序：只改 position（其余字段不动）。
pub async fn update_task_position(pool: &SqlitePool, id: i64, position: f64) -> Result<(), String> {
    orbit_core::api::todo_api::update_todo_task_position(pool, id, position)
        .await
        .map_err(|e| e.to_string())
}

pub async fn delete_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn set_favorite(pool: &SqlitePool, id: i64, favorite: bool) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            is_favorite: Some(if favorite { 1 } else { 0 }),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_my_day(pool: &SqlitePool, id: i64, on: bool) -> Result<(), String> {
    restore_my_day(pool, id, if on { Some(local_today_zero()) } else { None }).await
}

/// 批量撤销「我的一天」：写回原始 my_day_date（与 `set_my_day` 共用写入口）。
pub async fn restore_my_day(
    pool: &SqlitePool,
    id: i64,
    my_day_date: Option<i64>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            my_day_date: Some(my_day_date),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_priority(pool: &SqlitePool, id: i64, priority: i32) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            priority: Some(priority),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_due(pool: &SqlitePool, id: i64, due: Option<i64>) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            due_date: Some(due),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_start(pool: &SqlitePool, id: i64, start: Option<i64>) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            start_date: Some(start),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 按标题取标签 id；不存在则新建（快速添加 `@标签` 用）。
pub async fn ensure_label(pool: &SqlitePool, title: &str) -> Result<i64, String> {
    let labels = orbit_core::api::business_api::list_todo_labels(
        pool,
        &orbit_core::models::business::ListFilter {
            page: 1,
            page_size: 500,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    if let Some(label) = labels
        .iter()
        .find(|label| label.title.eq_ignore_ascii_case(title.trim()))
    {
        return Ok(label.id);
    }
    create_label(pool, title.trim().to_string(), None).await
}

/// 唤醒停滞任务：空 patch 仍会刷新 `updated_at`（周回顾「动一动」）。
pub async fn touch_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::update_todo_task(pool, id, &empty_task_update())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 日排程预览（core `plan_day`；只读，不写库）。
pub async fn plan_day(
    pool: &SqlitePool,
    prefs: &orbit_core::api::day_planner_api::DayPlanPrefs,
    now_ms: i64,
) -> Result<orbit_core::api::day_planner_api::DayPlan, String> {
    orbit_core::api::day_planner_api::plan_day(pool, prefs, now_ms)
        .await
        .map_err(|e| format!("[plan] 排程预览失败：{e}"))
}

/// 应用排程（写 my_day_date + start_date；单事务）。
pub async fn apply_day_plan(
    pool: &SqlitePool,
    day_start_ms: i64,
    slots: &[orbit_core::api::day_planner_api::ApplySlotInput],
) -> Result<orbit_core::api::day_planner_api::ApplyResult, String> {
    orbit_core::api::day_planner_api::apply_day_plan(pool, day_start_ms, slots)
        .await
        .map_err(|e| format!("[plan] 应用排程失败：{e}"))
}

/// 规划今天撤销：写回槽位应用前的 start_date / my_day_date。
pub async fn restore_plan_slot(
    pool: &SqlitePool,
    id: i64,
    start_date: Option<i64>,
    my_day_date: Option<i64>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            start_date: Some(start_date),
            my_day_date: Some(my_day_date),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 排程偏好（工作时段/午休/粒度/默认时长/是否含逾期）。
pub async fn day_plan_prefs(
    pool: &SqlitePool,
) -> Result<orbit_core::api::day_planner_api::DayPlanPrefs, String> {
    orbit_core::api::day_planner_api::get_day_plan_prefs(pool)
        .await
        .map_err(|e| format!("[plan] 读取排程偏好失败：{e}"))
}

/// 写入排程偏好（core 侧做工作窗校验与回落）。
pub async fn set_day_plan_prefs(
    pool: &SqlitePool,
    input: &orbit_core::api::day_planner_api::DayPlanPrefs,
) -> Result<orbit_core::api::day_planner_api::DayPlanPrefs, String> {
    orbit_core::api::day_planner_api::set_day_plan_prefs(pool, input)
        .await
        .map_err(|e| format!("[plan] 保存排程偏好失败：{e}"))
}

/// 重复规则预设写入（无/每天/每周/工作日/每月/每年）。
/// 20 秒轮询载荷：到期提醒 + 每日摘要偏好。
#[derive(Default)]
pub struct NotificationPoll {
    pub reminders: Vec<orbit_core::api::todo_api::DueReminderRow>,
    pub digest: Option<orbit_core::api::digest_api::DigestPrefs>,
}

/// 启动首轮：跳过运行期错过的历史遗留提醒（如 8 点提醒 12 点才启动），
/// 只通知启动前后 5 分钟内到期者；避免打开应用即被过去 24h 提醒轰炸。
static FIRST_POLL_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const STALE_REMINDER_SKIP_MS: i64 = 5 * 60_000;

/// 轮询到期提醒（24h 窗口，最多 8 条）并按核心规则续排/清理。
pub async fn poll_notifications(pool: &SqlitePool) -> Result<NotificationPoll, String> {
    let now = chrono::Local::now().timestamp_millis();
    let first_round = !FIRST_POLL_DONE.swap(true, std::sync::atomic::Ordering::SeqCst);
    poll_notifications_at(pool, now, first_round).await
}

/// 可注入时刻/首轮标记的轮询实现（测试确定性；首轮跳过 >5 分钟的陈旧提醒）。
pub(crate) async fn poll_notifications_at(
    pool: &SqlitePool,
    now: i64,
    first_round: bool,
) -> Result<NotificationPoll, String> {
    let rows = orbit_core::api::todo_api::list_due_reminders(pool, now, 86_400_000, 8)
        .await
        .map_err(|e| e.to_string())?;
    let mut reminders = Vec::with_capacity(rows.len());
    for row in rows {
        // 持续提醒原地顺延、一次性提醒清理/重复续排，全部走 core；首轮跳过的
        // 陈旧提醒也必须推进，避免下一轮再次命中。
        if let Err(error) = orbit_core::api::todo_api::advance_fired_reminder(pool, &row).await {
            log::warn!("advance reminder {} failed: {error}", row.id);
        }
        if first_round && now.saturating_sub(row.remind_at) > STALE_REMINDER_SKIP_MS {
            log::info!(
                "[reminder] 首轮跳过陈旧提醒 {}（{} 分钟前到期）",
                row.id,
                now.saturating_sub(row.remind_at) / 60_000
            );
            continue;
        }
        let payload = format!(r#"{{"remind_at":{}}}"#, row.remind_at);
        if let Err(error) = orbit_core::api::notification_log_api::log_notification(
            pool,
            "reminder_due",
            Some(row.task_id),
            &row.title,
            Some(row.id),
            &payload,
        )
        .await
        {
            log::warn!("log reminder_due {} failed: {error}", row.id);
        }
        reminders.push(row);
    }
    let digest = orbit_core::api::digest_api::digest_prefs(pool).await.ok();
    Ok(NotificationPoll { reminders, digest })
}

/// 站内提醒「推迟」：删旧建新，沿用原持续提醒属性（与 GPUI 同口径）。
pub async fn snooze_reminder(
    pool: &SqlitePool,
    id: i64,
    input: orbit_core::models::business::TodoReminderCreateInput,
) -> Result<i64, String> {
    orbit_core::api::business_api::delete_todo_reminder(pool, id)
        .await
        .map_err(|e| e.to_string())?;
    orbit_core::api::business_api::create_todo_reminder(pool, &input)
        .await
        .map(|row| row.id)
        .map_err(|e| e.to_string())
}

/// 通知历史（最近 50 条；设置「通知」分区与 GPUI 同口径）。
pub async fn notification_list(
    pool: &SqlitePool,
) -> Result<Vec<orbit_core::api::notification_log_api::NotificationLogRow>, String> {
    orbit_core::api::notification_log_api::list_notification_log(pool, None, Some(100))
        .await
        .map_err(|e| format!("[notification] 读取通知历史失败：{e}"))
}

/// 清空通知历史（用户主动操作；core 侧物理 DELETE）。
pub async fn notification_clear(pool: &SqlitePool) -> Result<u64, String> {
    orbit_core::api::notification_log_api::clear_notification_log(pool)
        .await
        .map_err(|e| format!("[notification] 清空通知历史失败：{e}"))
}

/// 统计仪表盘聚合（core 单次往返；热力图年份 None = 当前年）。
pub async fn stats_aggregate(
    pool: &SqlitePool,
    year: Option<i64>,
) -> Result<orbit_core::api::stats_api::StatsAggregate, String> {
    orbit_core::api::stats_api::aggregate(pool, year)
        .await
        .map_err(|e| format!("[stats] 统计聚合失败：{e}"))
}

/// 统计聚合 + 增量索引（统计页缓存与本地写后增量刷新共用；口径同 core）。
pub async fn stats_aggregate_with_index(
    pool: &SqlitePool,
    year: Option<i64>,
) -> Result<
    (
        orbit_core::api::stats_api::StatsAggregate,
        orbit_core::api::stats_api::StatsIndex,
    ),
    String,
> {
    orbit_core::api::stats_api::aggregate_with_index(pool, year)
        .await
        .map_err(|e| format!("[stats] 统计聚合失败：{e}"))
}

/// 全局搜索（任务 / 项目 / 评论；FTS + 拼音兜底由 core 负责）。
pub async fn search_all(
    pool: &SqlitePool,
    keyword: &str,
    limit: i32,
) -> Result<orbit_core::api::business_api::GlobalSearchResult, String> {
    business_api::search_all(pool, keyword, limit)
        .await
        .map_err(|e| e.to_string())
}
#[allow(clippy::too_many_arguments)] // 壳层原语：重复规则八字段一次落库。
pub async fn set_repeat(
    pool: &SqlitePool,
    id: i64,
    mode: i32,
    after: i64,
    weekdays: i32,
    end_type: i32,
    end_param: i64,
    from_done: i32,
    month_mode: i32,
    nth_week: i32,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            repeat_mode: Some(mode),
            repeat_after: Some(after.max(1)),
            repeat_weekdays: Some(weekdays),
            repeat_end_type: Some(end_type),
            repeat_end_param: Some(end_param),
            repeat_from_done: Some(from_done),
            repeat_month_mode: Some(month_mode),
            repeat_nth_week: Some(nth_week),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn set_project(
    pool: &SqlitePool,
    id: i64,
    project_id: Option<i64>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            project_id: Some(project_id),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 看板「按状态」跨列移动：pending/doing 清完成态，done 由引擎完成（调用方分流）。
pub async fn set_status(pool: &SqlitePool, id: i64, status: String) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            status: Some(status),
            done: Some(0),
            done_at: Some(None),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 批量状态流转撤销：写回原始 status/done/done_at（不派生重复实例）。
pub async fn restore_status(
    pool: &SqlitePool,
    id: i64,
    status: String,
    done: bool,
    done_at: Option<i64>,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            status: Some(status),
            done: Some(i32::from(done)),
            done_at: Some(done_at),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 批量移动项目：project_id 与尾序 position 原子写入（Tauri `batchMoveToProject` 同语义）。
pub async fn move_to_project(
    pool: &SqlitePool,
    id: i64,
    project_id: Option<i64>,
    position: f64,
) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            project_id: Some(project_id),
            position: Some(position),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

// ── 详情关联数据（标签 / 子任务 / 评论 / 提醒 / 附件） ──────────────────────

/// 打开任务详情时一次取齐关联数据（详情 / 附件 / 活动流）。
pub async fn load_detail(pool: &SqlitePool, task_id: i64) -> Result<DetailData, String> {
    load_detail_with_activity(pool, task_id, 30).await
}

/// 详情装载（活动流条数可调；「加载更多」逐步放大）。
pub async fn load_detail_with_activity(
    pool: &SqlitePool,
    task_id: i64,
    activity_limit: i64,
) -> Result<DetailData, String> {
    let (detail, attachments, activity, relations) = tokio::join!(
        orbit_core::api::todo_api::get_todo_task_detail(pool, task_id),
        orbit_core::api::asset_api::get_task_attachments(pool, task_id),
        orbit_core::api::activity_log_api::list_task_activity(pool, task_id, Some(activity_limit)),
        orbit_core::api::todo_api::list_task_relations(pool, task_id),
    );
    let relations = relations.unwrap_or_default();
    let activity = activity.unwrap_or_default();
    // 活动摘要 / 子任务树都在装载时一次算好（渲染期只读，避免逐帧 JSON parse 与 DFS）。
    let activity_summaries = activity
        .iter()
        .map(|row| crate::logic::activity_changes(&row.detail))
        .collect();
    let detail = detail.map_err(|e| e.to_string())?;
    let subtask_rows = crate::logic::flatten_subtask_indices(&detail.subtasks);
    let subtask_done = detail.subtasks.iter().filter(|item| item.done != 0).count();
    Ok(DetailData {
        task_id,
        detail: Some(detail),
        attachments: attachments.map_err(|e| e.to_string())?,
        activity,
        activity_summaries,
        subtask_rows,
        subtask_done,
        relations,
    })
}

/// 建立任务关联（relation_type 固定 related；core 双向记活动流）。
pub async fn create_relation(
    pool: &SqlitePool,
    task_id: i64,
    other_task_id: i64,
) -> Result<(), String> {
    orbit_core::api::business_api::create_todo_task_relation(
        pool,
        &orbit_core::models::business::TodoTaskRelationCreateInput {
            task_id,
            other_task_id,
            relation_type: "related".to_string(),
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_relation(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::business_api::delete_todo_task_relation(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn create_subtask(pool: &SqlitePool, task_id: i64, title: String) -> Result<(), String> {
    business_api::create_todo_subtask(
        pool,
        &orbit_core::models::business::TodoSubtaskCreateInput {
            task_id,
            title,
            position: None,
            parent_uuid: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 在指定父级子任务下新建（同任务内多层嵌套；环与跨任务由 core 校验）。
pub async fn create_subtask_under(
    pool: &SqlitePool,
    task_id: i64,
    title: String,
    parent_uuid: Option<String>,
) -> Result<(), String> {
    business_api::create_todo_subtask(
        pool,
        &orbit_core::models::business::TodoSubtaskCreateInput {
            task_id,
            title,
            position: None,
            parent_uuid,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 子任务改挂父级：Some(None) 提到顶层、Some(Some(uuid)) 挂父下。
pub async fn set_subtask_parent(
    pool: &SqlitePool,
    id: i64,
    parent_uuid: Option<String>,
) -> Result<(), String> {
    business_api::update_todo_subtask(
        pool,
        id,
        &orbit_core::models::business::TodoSubtaskUpdateInput {
            title: None,
            done: None,
            done_at: None,
            position: None,
            parent_uuid: Some(parent_uuid),
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn toggle_subtask(pool: &SqlitePool, id: i64, done: bool) -> Result<(), String> {
    // core 统一入口：更新子任务并重算父任务 percent_done（壳层不复制该规则）。
    orbit_core::api::todo_api::toggle_todo_subtask_done(pool, id, done)
        .await
        .map_err(|e| e.to_string())
}

pub async fn promote_subtask(pool: &SqlitePool, id: i64) -> Result<i64, String> {
    orbit_core::api::todo_api::promote_todo_subtask(pool, id)
        .await
        .map(|created| created.id)
        .map_err(|e| e.to_string())
}

pub async fn delete_subtask(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_subtask(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn create_comment(
    pool: &SqlitePool,
    task_id: i64,
    content: String,
) -> Result<(), String> {
    business_api::create_todo_comment(
        pool,
        &orbit_core::models::business::TodoCommentCreateInput { task_id, content },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_comment(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_comment(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn create_reminder(
    pool: &SqlitePool,
    task_id: i64,
    remind_at: i64,
) -> Result<(), String> {
    create_reminder_full(pool, task_id, remind_at, false, 5).await
}

/// 单条提醒（新建抽屉/详情共用）：`is_constant` 时按 `interval_min` 分钟间隔重复
/// （间隔来自设置页「持续提醒默认间隔」，只作新建初值；单条可在详情编辑器覆盖）。
pub async fn create_reminder_full(
    pool: &SqlitePool,
    task_id: i64,
    remind_at: i64,
    is_constant: bool,
    interval_min: i64,
) -> Result<(), String> {
    business_api::create_todo_reminder(
        pool,
        &orbit_core::models::business::TodoReminderCreateInput {
            task_id,
            remind_at,
            is_constant: i32::from(is_constant),
            constant_interval_ms: orbit_core::models::business::clamp_constant_interval_ms(
                interval_min.max(1) * 60_000,
            ),
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_reminder(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_reminder(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn create_label(
    pool: &SqlitePool,
    title: String,
    hex_color: Option<String>,
) -> Result<i64, String> {
    business_api::create_todo_label(
        pool,
        &orbit_core::models::business::TodoLabelCreateInput { title, hex_color },
    )
    .await
    .map(|label| label.id)
    .map_err(|e| e.to_string())
}

pub async fn update_label(
    pool: &SqlitePool,
    id: i64,
    title: String,
    hex_color: Option<String>,
) -> Result<(), String> {
    business_api::update_todo_label(
        pool,
        id,
        &orbit_core::models::business::TodoLabelUpdateInput {
            title: Some(title),
            hex_color,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_label(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_label(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 标签挂卸：`linked` 为当前是否已挂——已挂软删关联，否则新建。
pub async fn toggle_task_label(
    pool: &SqlitePool,
    task_id: i64,
    label_id: i64,
    linked: bool,
) -> Result<(), String> {
    if !linked {
        return business_api::create_todo_task_label(
            pool,
            &orbit_core::models::business::TodoTaskLabelCreateInput { task_id, label_id },
        )
        .await
        .map(|_| ())
        .map_err(|e| e.to_string());
    }
    let Some(row) = business_api::find_todo_task_label(pool, task_id, label_id)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    business_api::delete_todo_task_label(pool, row.id)
        .await
        .map_err(|e| e.to_string())
}

/// 复制任务（字段与子任务由 core 克隆，完成态重置）。
pub async fn duplicate_task(pool: &SqlitePool, id: i64) -> Result<i64, String> {
    orbit_core::api::todo_api::duplicate_todo_task(pool, id)
        .await
        .map(|task| task.id)
        .map_err(|e| e.to_string())
}

// ── 项目 / 标签 / 模板 / 筛选器管理 ─────────────────────────────────────────

/// 项目改名 / 改色 / 归档（未传字段不动）。
pub async fn update_project(
    pool: &SqlitePool,
    id: i64,
    title: Option<String>,
    hex_color: Option<String>,
    is_archived: Option<i32>,
    parent_uuid: Option<Option<String>>,
) -> Result<(), String> {
    business_api::update_todo_project(
        pool,
        id,
        &orbit_core::models::business::TodoProjectUpdateInput {
            title,
            description: None,
            hex_color,
            sort_order: None,
            is_archived,
            parent_uuid,
            review_interval_days: None,
            review_last_at: None,
            review_snooze_until: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_project(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_project(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 项目拖拽落位：写 sort_order，`parent_uuid` 三态（None 不动 / Some(None) 顶层 /
/// Some(Some(uuid)) 挂父下）。与 GPUI `update_project_layout` 同口径。
pub async fn update_project_layout(
    pool: &SqlitePool,
    id: i64,
    sort_order: Option<f64>,
    parent_uuid: Option<Option<String>>,
) -> Result<(), String> {
    business_api::update_todo_project(
        pool,
        id,
        &orbit_core::models::business::TodoProjectUpdateInput {
            title: None,
            description: None,
            hex_color: None,
            sort_order,
            is_archived: None,
            parent_uuid,
            review_interval_days: None,
            review_last_at: None,
            review_snooze_until: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 子任务改名（详情行内编辑）。
pub async fn update_subtask(pool: &SqlitePool, id: i64, title: String) -> Result<(), String> {
    business_api::update_todo_subtask(
        pool,
        id,
        &orbit_core::models::business::TodoSubtaskUpdateInput {
            title: Some(title),
            done: None,
            done_at: None,
            position: None,
            parent_uuid: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 回顾中心：标记已回顾。
pub async fn mark_project_reviewed(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::project_review_api::mark_project_reviewed(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 回顾中心：暂缓 N 天。
pub async fn snooze_project_review(pool: &SqlitePool, id: i64, days: i64) -> Result<(), String> {
    orbit_core::api::project_review_api::snooze_project_review(
        pool,
        id,
        days,
        chrono::Local::now().timestamp_millis(),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 回顾中心：设置回顾周期（0 = 关闭）。
pub async fn set_project_review_interval(
    pool: &SqlitePool,
    id: i64,
    days: i64,
) -> Result<(), String> {
    orbit_core::api::project_review_api::set_project_review_interval(
        pool,
        id,
        (days > 0).then_some(days),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn project_undone_count(pool: &SqlitePool, id: i64) -> Result<i64, String> {
    business_api::todo_task_overview(
        pool,
        &ListFilter {
            project_ids: Some(vec![id]),
            done: Some(false),
            page: 1,
            page_size: 1,
            ..Default::default()
        },
    )
    .await
    .map(|overview| overview.total)
    .map_err(|e| e.to_string())
}

pub async fn create_template(
    pool: &SqlitePool,
    name: String,
    payload: String,
) -> Result<TodoTemplate, String> {
    orbit_core::api::template_api::create_template(
        pool,
        &orbit_core::models::business::TodoTemplateCreateInput {
            name,
            payload,
            sort_order: None,
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub async fn update_template(
    pool: &SqlitePool,
    id: i64,
    name: String,
    payload: String,
) -> Result<TodoTemplate, String> {
    orbit_core::api::template_api::update_template(
        pool,
        id,
        &orbit_core::models::business::TodoTemplateUpdateInput {
            name: Some(name),
            payload: Some(payload),
            sort_order: None,
        },
    )
    .await
    .map_err(|e| e.to_string())
}

pub async fn delete_template(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::template_api::delete_template(pool, id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn create_saved_filter(
    pool: &SqlitePool,
    name: String,
    conditions: String,
) -> Result<(), String> {
    orbit_core::api::saved_filter_api::create_saved_filter(
        pool,
        &orbit_core::models::business::TodoSavedFilterCreateInput {
            name,
            conditions,
            sort_order: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn update_saved_filter(
    pool: &SqlitePool,
    id: i64,
    name: String,
    conditions: String,
) -> Result<(), String> {
    orbit_core::api::saved_filter_api::update_saved_filter(
        pool,
        id,
        &orbit_core::models::business::TodoSavedFilterUpdateInput {
            name: Some(name),
            conditions: Some(conditions),
            sort_order: None,
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn delete_saved_filter(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::saved_filter_api::delete_saved_filter(pool, id)
        .await
        .map_err(|e| e.to_string())
}

// ── 附件（内容寻址；二进制只经 core 落盘） ──────────────────────────────────

pub async fn add_attachment_from_path(
    pool: &SqlitePool,
    data_dir: &Path,
    task_id: i64,
    file_name: String,
    source_path: PathBuf,
) -> Result<(), String> {
    let dir = data_dir.join("attachments").to_string_lossy().into_owned();
    let mime = mime_for_name(&file_name);
    orbit_core::api::asset_api::add_task_attachment_from_path(
        pool,
        &dir,
        task_id,
        &file_name,
        mime,
        &source_path,
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

pub async fn remove_attachment(pool: &SqlitePool, link_id: i64) -> Result<(), String> {
    orbit_core::api::asset_api::remove_task_attachment(pool, link_id)
        .await
        .map_err(|e| e.to_string())
}

/// 剪贴板图片粘贴：字节直接走 core（内容寻址落盘 + 账本行）。
pub async fn add_attachment_bytes(
    pool: &SqlitePool,
    data_dir: &Path,
    task_id: i64,
    file_name: String,
    data: Vec<u8>,
) -> Result<(), String> {
    let dir = data_dir.join("attachments").to_string_lossy().into_owned();
    let mime = mime_for_name(&file_name);
    orbit_core::api::asset_api::add_task_attachment(pool, &dir, task_id, &file_name, mime, &data)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn export_attachment(
    pool: &SqlitePool,
    data_dir: &Path,
    hash: &str,
    target: &Path,
) -> Result<(), String> {
    let dir = data_dir.join("attachments").to_string_lossy().into_owned();
    orbit_core::api::asset_api::export_task_attachment(pool, &dir, hash, target)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn mime_for_name(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".pdf") {
        "application/pdf"
    } else if lower.ends_with(".md") || lower.ends_with(".txt") {
        "text/plain"
    } else {
        "application/octet-stream"
    }
}

pub async fn update_title(pool: &SqlitePool, id: i64, title: String) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            title: Some(title),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 更新输入的「全空」基底（core 增字段时编译失败，强制同步）。
pub fn empty_task_update() -> TodoTaskUpdateInput {
    TodoTaskUpdateInput {
        title: None,
        description: None,
        project_id: None,
        priority: None,
        status: None,
        done: None,
        done_at: None,
        due_date: None,
        start_date: None,
        repeat_after: None,
        repeat_mode: None,
        repeat_weekdays: None,
        repeat_end_type: None,
        repeat_end_param: None,
        repeat_from_done: None,
        repeat_month_mode: None,
        repeat_nth_week: None,
        percent_done: None,
        position: None,
        is_favorite: None,
        my_day_date: None,
        duration_minutes: None,
    }
}

/// 详情属性写路径：调用方只填要改的字段（其余 None）。
pub async fn update_task(
    pool: &SqlitePool,
    id: i64,
    input: TodoTaskUpdateInput,
) -> Result<(), String> {
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 回收站：软删任务（deleted_at 降序）。
pub async fn load_trash(
    pool: &SqlitePool,
) -> Result<Vec<orbit_core::models::business::TodoTask>, String> {
    orbit_core::api::trash_api::list_trashed_tasks(pool)
        .await
        .map_err(|e| e.to_string())
}

pub async fn restore_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::restore_todo_task(pool, id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn purge_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::purge_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 按 id 批量彻底删除（撤销窗口结束后的延迟提交；单事务语义由 core 逐条维护）。
pub async fn purge_ids(pool: &SqlitePool, ids: Vec<i64>) -> Result<u64, String> {
    let mut purged = 0u64;
    for id in ids {
        orbit_core::api::trash_api::purge_todo_task(pool, id)
            .await
            .map_err(|error| error.to_string())?;
        purged += 1;
    }
    Ok(purged)
}

pub async fn purge_all(pool: &SqlitePool) -> Result<u64, String> {
    orbit_core::api::trash_api::purge_all_trashed_tasks(pool)
        .await
        .map_err(|e| e.to_string())
}

/// 立即清理过期墓碑（与守护 tick 同入口：永久档跳过、未同步墓碑 guarded 保留）。
pub async fn purge_expired(
    pool: &SqlitePool,
) -> Result<orbit_core::api::trash_api::PurgeStats, String> {
    orbit_core::api::trash_api::maybe_purge_expired(pool)
        .await
        .map_err(|e| e.to_string())
}

// ═════════════════════ 同步 / 备份 / 安全 / 诊断（设置页数据面） ═════════════════════

static SYNC_CRYPTO: std::sync::Mutex<
    Option<(PathBuf, orbit_core::sync_crypto::SyncCryptoService)>,
> = std::sync::Mutex::new(None);
static SYNC_ENGINE: OnceLock<orbit_core::cloud_sync::engine::SyncEngine> = OnceLock::new();

/// 同步进度快照：单槽覆盖（bounded：进程内只保留最新一条，不累积）。
static SYNC_PROGRESS: std::sync::Mutex<Option<SyncProgressView>> = std::sync::Mutex::new(None);

/// 标题栏同步徽标读取的进度视图（文案/百分比/是否进行中）。
#[derive(Clone, Debug)]
pub struct SyncProgressView {
    /// `Arc<str>`：每次 poll 只做引用计数，不再克隆字符串（同步空闲也每提交读一次）。
    pub text: std::sync::Arc<str>,
    pub percent: u32,
    pub running: bool,
}

/// 把 core 的 `SyncProgress` 事件折叠成 UI 单行状态；同步主流程不感知壳层。
struct RuneProgressSender;

impl orbit_core::cloud_sync::progress::ProgressSender for RuneProgressSender {
    fn send(&self, progress: orbit_core::cloud_sync::progress::SyncProgress) {
        use orbit_core::cloud_sync::progress::SyncProgress;
        let running = !matches!(
            progress,
            SyncProgress::Done { .. } | SyncProgress::Error { .. }
        );
        let view = SyncProgressView {
            text: progress.display_text().into(),
            percent: progress.percent(),
            running,
        };
        if let Ok(mut slot) = SYNC_PROGRESS.lock() {
            *slot = Some(view);
        }
    }
}

/// 最近一条同步进度（None = 本轮尚未开始/已清空）。
pub fn sync_progress() -> Option<SyncProgressView> {
    SYNC_PROGRESS
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().cloned())
}

/// 新一轮同步前清空徽标，避免上一轮的「同步完成」短暂残留。
pub fn reset_sync_progress() {
    if let Ok(mut slot) = SYNC_PROGRESS.lock() {
        *slot = None;
    }
}

/// 请求取消进行中的同步；无引擎/无进行中任务返回 false。
pub fn request_sync_cancel() -> bool {
    SYNC_ENGINE
        .get()
        .is_some_and(|engine| engine.request_cancel())
}

/// 进程内同步加密服务单例（Data Key 内存态必须跨命令存活）。
///
/// 缓存键带数据目录：测试/多库场景切换目录时重建服务，生产仍是单目录单例。
pub fn sync_crypto(data_dir: &Path) -> orbit_core::sync_crypto::SyncCryptoService {
    let mut guard = SYNC_CRYPTO
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((dir, service)) = guard.as_ref()
        && dir == data_dir
    {
        return service.clone();
    }
    let service = orbit_core::sync_crypto::SyncCryptoService::new(data_dir);
    *guard = Some((data_dir.to_path_buf(), service.clone()));
    service
}

/// 进程内同步引擎单例（互斥锁/取消令牌/状态缓存跨调用持久）。
pub fn sync_engine(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::cloud_sync::engine::SyncEngine, String> {
    if let Some(engine) = SYNC_ENGINE.get() {
        return Ok(engine.clone());
    }
    let crypto = sync_crypto(data_dir);
    let engine = orbit_core::api::cloud_sync_api::create_engine(
        pool.clone(),
        crypto.clone(),
        data_dir,
        std::sync::Arc::new(RuneProgressSender),
    );
    if crypto.is_unlocked()
        && let Some(password) = crate::keystore::read_cached_sync_password()
    {
        engine.set_sync_password(password);
    }
    Ok(SYNC_ENGINE.get_or_init(|| engine).clone())
}

pub async fn sync_config_record(
    pool: &SqlitePool,
) -> Result<Option<orbit_core::models::sync_config::SyncConfigRecord>, String> {
    SyncConfigRepo::new(pool.clone())
        .get_active_config()
        .await
        .map_err(|error| format!("[database] 读取同步配置失败：{error}"))
}

/// 云端孤儿附件扫描（只读；需已配置云同步 + 同步密钥已解锁）。
pub async fn cloud_orphans_scan(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::cloud_sync_api::CloudUnusedScanResult, String> {
    let record = sync_config_record(pool)
        .await?
        .ok_or_else(|| "未配置云同步".to_string())?;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
        .ok_or_else(|| "当前同步配置不支持云端清单".to_string())?;
    let engine = sync_engine(pool, data_dir)?;
    orbit_core::api::cloud_sync_api::cloud_unused_attachments_scan(&engine, &config).await
}

/// 删除扫描出的云端孤儿附件（epoch CAS；成功后收尾本地账本）。
pub async fn cloud_orphans_delete(
    pool: &SqlitePool,
    data_dir: &Path,
    hashes: Vec<String>,
    epoch: u64,
) -> Result<orbit_core::api::cloud_sync_api::CloudUnusedDeleteResult, String> {
    let record = sync_config_record(pool)
        .await?
        .ok_or_else(|| "未配置云同步".to_string())?;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
        .ok_or_else(|| "当前同步配置不支持云端清单".to_string())?;
    let engine = sync_engine(pool, data_dir)?;
    let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
    orbit_core::api::cloud_sync_api::cloud_unused_attachments_delete(
        &engine,
        &config,
        &attachments,
        hashes,
        epoch,
    )
    .await
}

/// 回收 `tables/` 下清单未引用的数据分桶（24h 前；不动附件对象）。
pub async fn cloud_orphan_chunks_gc(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::cloud_sync_api::OrphanChunkGcResult, String> {
    let record = sync_config_record(pool)
        .await?
        .ok_or_else(|| "未配置云同步".to_string())?;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
        .ok_or_else(|| "当前同步配置不支持云端清单".to_string())?;
    let engine = sync_engine(pool, data_dir)?;
    orbit_core::api::cloud_sync_api::cloud_orphan_chunks_gc(&engine, &config).await
}

pub async fn save_sync_config(
    pool: &SqlitePool,
    mut input: orbit_core::models::sync_config::SyncConfigSaveInput,
) -> Result<orbit_core::models::sync_config::SyncConfigRecord, String> {
    let existing = sync_config_record(pool).await?;
    if input.id.is_none() {
        input.id = existing.as_ref().map(|record| record.id);
    }
    if input.credential.is_empty() {
        input.credential = existing
            .as_ref()
            .map(|record| record.credential.clone())
            .unwrap_or_default();
    }
    if input.session_token.is_empty() {
        input.session_token = existing
            .as_ref()
            .map(|record| record.session_token.clone())
            .unwrap_or_default();
    }
    SyncConfigRepo::new(pool.clone())
        .save_config(&input)
        .await
        .map_err(|error| format!("[database] 保存同步配置失败：{error}"))
}

/// 同步加密状态：(已设置同步密码, 已解锁)。
pub fn sync_crypto_status(data_dir: &Path) -> (bool, bool) {
    let svc = sync_crypto(data_dir);
    (svc.has_sync_password(), svc.is_unlocked())
}

/// 把同步密码挂载到已创建的引擎（解锁/初始化/导入/恢复后统一调用）
///
/// P1-3：此前只有改密路径设置，普通解锁后 `engine.sync_password` 恒为 None，
/// 导致同步前自动备份被跳过、v1 跨设备 Data Key 导入被跳过。
fn attach_engine_password(password: &str) {
    if let Some(engine) = SYNC_ENGINE.get() {
        engine.set_sync_password(password.to_string());
    }
}

/// 首次设置同步密码（生成 Data Key 并持久化 meta）。
pub fn sync_crypto_init(data_dir: &Path, password: &str) -> Result<(), String> {
    sync_crypto(data_dir)
        .init(password)
        .map(|_| ())
        .map_err(|error| format!("[sync_crypto] {error}"))?;
    crate::keystore::cache_sync_password(password);
    attach_engine_password(password);
    Ok(())
}

/// 解锁同步加密（验证密码并把 Data Key 载入内存）。
pub fn sync_crypto_unlock(data_dir: &Path, password: &str) -> Result<(), String> {
    sync_crypto(data_dir)
        .unlock(password)
        .map(|_| ())
        .map_err(|error| format!("[sync_crypto] {error}"))?;
    crate::keystore::cache_sync_password(password);
    attach_engine_password(password);
    Ok(())
}

/// 锁定同步加密：清内存 Data Key（钥匙串缓存保留，下次可静默恢复）。
pub fn sync_crypto_lock(data_dir: &Path) {
    sync_crypto(data_dir).lock();
    if let Some(engine) = SYNC_ENGINE.get() {
        engine.clear_sync_password();
    }
}

/// 忘记本机同步密码缓存：删除钥匙串条目，下次需手动输入。
pub fn sync_crypto_forget_session() {
    crate::keystore::clear_cached_sync_password();
}

/// 启动静默恢复同步会话：已设密码但内存未解锁时用钥匙串缓存解锁。
///
/// 失败（改密后的旧缓存）清掉缓存并退化为手动输入；自动备份/自动同步
/// 因此能在重启后按计划继续（与 GPUI `keystore` 同口径）。
pub fn restore_sync_session(data_dir: &Path) {
    let svc = sync_crypto(data_dir);
    if !svc.has_sync_password() || svc.is_unlocked() {
        return;
    }
    let Some(password) = crate::keystore::read_cached_sync_password() else {
        return;
    };
    match svc.unlock(&password) {
        Ok(_) => attach_engine_password(&password),
        Err(error) => {
            log::warn!("[sync_crypto] 缓存密码恢复失败，清除缓存: {error}");
            crate::keystore::clear_cached_sync_password();
        }
    }
}

/// 同步密钥方案版本（None = 未设置；v1 = 随机 Data Key；v2 = 密码确定性派生）。
pub fn sync_crypto_meta_version(data_dir: &Path) -> Option<String> {
    sync_crypto(data_dir).meta_version().ok().flatten()
}

/// 导出同步加密元数据包（JSON 文本，不含明文密码）。
pub fn sync_export_bundle_json(data_dir: &Path) -> Result<String, String> {
    let meta = sync_crypto(data_dir)
        .export_crypto_bundle()
        .map_err(|error| format!("[sync_crypto] {error}"))?;
    serde_json::to_string_pretty(&meta)
        .map_err(|error| format!("[sync_crypto] 序列化密钥包失败：{error}"))
}

/// 导入同步加密元数据包并解锁；本地已有不同元数据时返回 `[local_meta_exists]`
/// 前缀，UI 据此弹「强制覆盖」确认后以 `force = true` 重试。
pub fn sync_import_bundle_json(
    data_dir: &Path,
    json: &str,
    password: &str,
    force: bool,
) -> Result<(), String> {
    let meta: orbit_core::sync_crypto::SyncCryptoMeta =
        serde_json::from_str(json).map_err(|error| format!("[bundle] 密钥包格式无效：{error}"))?;
    sync_crypto(data_dir)
        .import_crypto_bundle(&meta, password, force)
        .map(|_| {
            crate::keystore::cache_sync_password(password);
            attach_engine_password(password);
        })
        .map_err(|error| match error {
            orbit_core::sync_crypto::SyncCryptoError::LocalMetaExists => {
                "[local_meta_exists] 本地已存在不同的同步密钥，覆盖会切换本机 Data Key".to_string()
            }
            other => format!("[sync_crypto] {other}"),
        })
}

/// v1 → v2 一次性升级（校验密码后改为确定性派生；不触碰云端）。
///
/// 成功后必须接着 `sync_rekey` 全量重加密云端，否则本机新 Key 与云端 v1
/// 密文必然 KeyMismatch（core 文档口径）。
pub fn sync_upgrade_v2(data_dir: &Path, password: &str) -> Result<(), String> {
    sync_crypto(data_dir)
        .upgrade_to_v2(password)
        .map(|_| {
            crate::keystore::cache_sync_password(password);
            attach_engine_password(password);
        })
        .map_err(|error| format!("[sync_crypto] {error}"))
}

/// 以本机 Data Key 为准全量重加密云端（rekey）。
///
/// 用于 KeyMismatch 的「以本机为准」兜底与 v1→v2 升级后的重传：本机没有的
/// 云端数据会被覆盖丢弃，UI 必须先做破坏性确认。
pub async fn sync_rekey(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
    else {
        return Err("[config] 当前配置不支持云同步（local 引擎）".to_string());
    };
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    let result = cloud_sync_api::rekey_cloud(
        engine,
        &config,
        SyncOrigin::Manual,
        &device_id,
        &attachments,
    )
    .await
    .map_err(|error| format!("[{}] {error}", error.category_tag()))?;
    Ok(format!(
        "已用本机密钥全量重加密云端：推送 {} 个模块 / 附件 {} 个，耗时 {}ms",
        result.pushed_modules, result.uploaded_attachments, result.duration_ms
    ))
}

/// 修改同步密码。
///
/// v1：只重新包装 Data Key（Key 不变，云端无需重传）。
/// v2：密码即密钥，改密后必须 rekey 全量重传；失败回滚本机密码，保证
/// 本机与云端 Key 一致（与 GPUI `sync_change_password` 同口径）。
pub async fn sync_change_password(
    pool: &SqlitePool,
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    data_dir: &Path,
    old_password: &str,
    new_password: &str,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;

    let svc = sync_crypto(data_dir);
    let is_v2 = svc.meta_version().ok().flatten().as_deref()
        == Some(orbit_core::sync_crypto::KEY_DERIVATION_V2);
    if !is_v2 {
        svc.change_sync_password(old_password, new_password)
            .map_err(|error| format!("[sync_crypto] {error}"))?;
        engine.set_sync_password(new_password.to_string());
        if let Some(record) = sync_config_record(pool).await?
            && let Some(config) =
                orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
            && let Err(e) = cloud_sync_api::upload_crypto_bundle(engine, &config).await
        {
            if svc.change_sync_password(new_password, old_password).is_ok() {
                engine.set_sync_password(old_password.to_string());
            }
            return Err(format!(
                "[{}] v1 改密后更新云端配置失败，已回滚本机密码：{e}",
                e.category_tag()
            ));
        }
        crate::keystore::cache_sync_password(new_password);
        return Ok("同步密码已修改（v1：重新包装 Data Key 并更新云端配置）".to_string());
    }

    let record = sync_config_record(pool)
        .await?
        .ok_or_else(|| "[config] v2 改密需要重传云端数据：尚未配置云同步".to_string())?;
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
    else {
        return Err("[config] v2 改密需要重传云端数据：当前为本地同步配置".to_string());
    };
    svc.change_sync_password(old_password, new_password)
        .map_err(|error| format!("[sync_crypto] {error}"))?;
    engine.set_sync_password(new_password.to_string());

    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    match cloud_sync_api::rekey_cloud(
        engine,
        &config,
        SyncOrigin::Manual,
        &device_id,
        &attachments,
    )
    .await
    {
        Ok(result) => {
            crate::keystore::cache_sync_password(new_password);
            Ok(format!(
                "同步密码已修改并全量重传：模块 {} / 附件 {} / {}ms",
                result.pushed_modules, result.uploaded_attachments, result.duration_ms
            ))
        }
        Err(error) => {
            let rollback = svc.change_sync_password(new_password, old_password);
            if rollback.is_ok() {
                engine.set_sync_password(old_password.to_string());
            }
            Err(format!(
                "[{}] v2 改密后全量重传失败：{}{}",
                error.category_tag(),
                error,
                if rollback.is_ok() {
                    "（已回滚本机密码）"
                } else {
                    "；本机回滚也失败，请在恢复面板「以本机为准」重置云端"
                }
            ))
        }
    }
}

/// 测试连接（不落盘）：validate → 建适配器 → list 探测。
pub struct ConnectionProbe {
    pub engine: String,
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub username: String,
    pub password: String,
    pub timeout_secs: i64,
    pub skip_tls_verify: bool,
    /// S3 STS 会话令牌（空 = 沿用已存配置的令牌 / 长期凭据）。
    pub session_token: String,
}

pub async fn sync_test_connection(
    pool: &SqlitePool,
    probe: ConnectionProbe,
) -> Result<u32, String> {
    let engine = probe.engine.to_lowercase();
    if engine != "webdav" && engine != "s3" {
        return Err("[config] 不支持的引擎类型，仅支持 webdav/s3".to_string());
    }
    let mut username = probe.username.trim().to_string();
    let mut password = probe.password.trim().to_string();
    let mut session_token = probe.session_token.trim().to_string();
    if (username.is_empty() || password.is_empty())
        && let Some(saved) = sync_config_record(pool).await?
        && saved.protocol.eq_ignore_ascii_case(&engine)
    {
        if username.is_empty() {
            username = saved.device_id.clone();
        }
        if password.is_empty() {
            password = saved.credential.clone();
        }
        if session_token.is_empty() {
            session_token = saved.session_token.clone();
        }
    }
    if username.is_empty() || password.is_empty() {
        return Err("[config] 请填写用户名与密码".to_string());
    }
    let config = orbit_core::sync::engine::SyncConfig {
        adapter_type: engine,
        endpoint: probe.endpoint.trim().to_string(),
        bucket: probe.bucket.trim().to_string(),
        region: probe.region.trim().to_string(),
        access_key: username,
        secret_key: password,
        base_path: String::new(),
        device_id: "test-device".to_string(),
        device_name: "test".to_string(),
        timeout_secs: probe.timeout_secs.max(0) as u64,
        skip_tls_verify: probe.skip_tls_verify,
        session_token,
    };
    orbit_core::sync::engine::validate_config(&config)
        .map_err(|error| format!("[config] {error}"))?;
    let adapter = orbit_core::sync::engine::create_adapter(&config)
        .map_err(|error| format!("[network] {error}"))?;
    let files = adapter
        .list_all_files("")
        .await
        .map_err(|error| format!("[network] 连接失败: {error}"))?;
    Ok(files.len() as u32)
}

/// 断开云同步：软删激活配置 + 清空本地同步账本；保留云端数据与 crypto meta。
pub async fn sync_disconnect(pool: &SqlitePool, data_dir: &Path) -> Result<(), String> {
    let repo = SyncConfigRepo::new(pool.clone());
    if let Some(record) = repo
        .get_active_config()
        .await
        .map_err(|error| format!("[database] 读取配置失败：{error}"))?
    {
        repo.soft_delete_config(record.id)
            .await
            .map_err(|error| format!("[database] 断开失败：{error}"))?;
    }
    orbit_core::cloud_sync::state::SyncStateStore::new(data_dir)
        .clear()
        .map_err(|error| format!("[other] 清空同步状态失败：{error}"))?;
    // P2-19：断开后清除钥匙串缓存与引擎密码
    crate::keystore::clear_cached_sync_password();
    if let Some(engine) = SYNC_ENGINE.get() {
        engine.clear_sync_password();
    }
    Ok(())
}

/// 部分模块失败（Ok(errors 非空)）必须上抛为失败，供调度器退避与 UI 如实展示
fn reject_partial_errors(
    result: &orbit_core::cloud_sync::engine::SyncResult,
) -> Result<(), String> {
    if result.errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "[sync] 部分模块同步失败：{}",
            result.errors.join("；")
        ))
    }
}

/// 立即执行一次完整同步；返回可读摘要。
pub async fn run_sync(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
    else {
        return Err("[config] 当前配置不支持云同步（local 引擎）".to_string());
    };
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    let result = cloud_sync_api::force_sync(
        engine,
        &config,
        SyncOrigin::Manual,
        &device_id,
        &attachments,
        3_000,
    )
    .await
    .map_err(|error| format!("[{}] {error}", error.category_tag()))?;
    if result.skipped {
        return Ok("已有同步在进行，已跳过".to_string());
    }
    reject_partial_errors(&result)?;
    Ok(format!(
        "同步完成：推送 {} 个模块 / 拉取 {} 个，附件 +{} / -{}，冲突 {}，耗时 {}ms",
        result.pushed_modules,
        result.pulled_modules,
        result.uploaded_attachments,
        result.downloaded_attachments,
        result.conflicts,
        result.duration_ms
    ))
}

/// 改后即同步的轻通道：与 Tauri `useSyncOnChange` 同口径，只推送本地变更，
/// 不拉取远端（避免每次编辑都跑完整合并与冲突扫描）。
pub async fn run_push_only(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::cloud_sync::progress::SyncOrigin;
    run_push_only_origin(engine, record, data_dir, SyncOrigin::Background).await
}

/// 诊断「仅推送」：跳过拉取只上传本机变更（Tauri `cloud_sync_push_only` 同口径，Manual 记账）。
pub async fn run_push_only_manual(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::cloud_sync::progress::SyncOrigin;
    run_push_only_origin(engine, record, data_dir, SyncOrigin::Manual).await
}

async fn run_push_only_origin(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
    origin: orbit_core::cloud_sync::progress::SyncOrigin,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
    else {
        return Err("[config] 当前配置不支持云同步（local 引擎）".to_string());
    };
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    let result = cloud_sync_api::push_only(engine, &config, origin, &device_id, &attachments)
        .await
        .map_err(|error| format!("[{}] {error}", error.category_tag()))?;
    if result.skipped {
        return Ok("已有同步在进行，已跳过".to_string());
    }
    reject_partial_errors(&result)?;
    Ok(format!(
        "已推送 {} 个模块，附件 +{}，耗时 {}ms",
        result.pushed_modules, result.uploaded_attachments, result.duration_ms
    ))
}

/// 诊断「先拉后推」：先合并云端再上传本机（Tauri `cloud_sync_pull_then_push` 同口径）。
pub async fn run_pull_then_push(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &orbit_core::models::sync_config::SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
    else {
        return Err("[config] 当前配置不支持云同步（local 引擎）".to_string());
    };
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    let result = cloud_sync_api::pull_then_push(
        engine,
        &config,
        SyncOrigin::Manual,
        &device_id,
        &attachments,
    )
    .await
    .map_err(|error| format!("[{}] {error}", error.category_tag()))?;
    if result.skipped {
        return Ok("已有同步在进行，已跳过".to_string());
    }
    reject_partial_errors(&result)?;
    Ok(format!(
        "已拉取 {} 个模块并推送 {} 个，附件 +{} / -{}，冲突 {}，耗时 {}ms",
        result.pulled_modules,
        result.pushed_modules,
        result.uploaded_attachments,
        result.downloaded_attachments,
        result.conflicts,
        result.duration_ms
    ))
}

/// 后台自动同步 tick（60s 调度器调用）：仅在已配置、自动同步开启、
/// 已过间隔且同步密码已解锁时跑一次「拉取后推送」；失败交调用方退避。
pub async fn auto_sync_once(pool: &SqlitePool, data_dir: &Path) -> Result<(), String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;
    let Some(record) = sync_config_record(pool).await? else {
        return Ok(());
    };
    if record.is_auto_sync == 0 || record.sync_interval <= 0 {
        return Ok(());
    }
    let (has, unlocked) = sync_crypto_status(data_dir);
    if !has || !unlocked {
        return Ok(());
    }
    let now = chrono::Local::now().timestamp_millis();
    let last = record.last_synced_at.unwrap_or(0);
    if last != 0 && now.saturating_sub(last) < record.sync_interval * 60_000 {
        return Ok(());
    }
    let Some(config) = orbit_core::api::full_sync_backup_api::engine_config_from_record(&record)
    else {
        return Ok(());
    };
    let engine = sync_engine(pool, data_dir)?;
    if cloud_sync_api::is_running(&engine) {
        return Ok(());
    }
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
    let result = cloud_sync_api::sync_now(
        &engine,
        &config,
        SyncOrigin::Background,
        &device_id,
        &attachments,
    )
    .await
    .map_err(|error| format!("[{}] {error}", error.category_tag()))?;
    reject_partial_errors(&result)
}

/// 启动同步（与 GPUI `startup_sync` 同语义）：配置存在且已解锁时延迟约 1.5s
/// 先拉后推一次，让多设备启动即看到最新数据；失败静默（调度器退避重试）。
pub fn start_startup_sync(rt: &Arc<Runtime>, pool: SqlitePool, data_dir: PathBuf) {
    rt.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        if let Err(error) = auto_sync_once_force(&pool, &data_dir).await {
            log::debug!("startup sync skipped/failed: {error}");
        }
    });
}

async fn auto_sync_once_force(pool: &SqlitePool, data_dir: &Path) -> Result<(), String> {
    let record = sync_config_record(pool).await?;
    let Some(record) = record else {
        return Ok(());
    };
    let (has, unlocked) = sync_crypto_status(data_dir);
    if !has || !unlocked {
        return Ok(());
    }
    let engine = sync_engine(pool, data_dir)?;
    run_sync(&engine, &record, data_dir).await?;
    Ok(())
}

pub async fn sync_history(
    pool: &SqlitePool,
    scope: &str,
    limit: i64,
) -> Result<Vec<orbit_core::models::business::SyncHistory>, String> {
    orbit_core::api::cloud_sync_api::incremental_history(pool, scope, limit)
        .await
        .map_err(|error| format!("[sync] 读取同步历史失败：{error}"))
}

/// 导出全量备份到本地 `backups/`（可选上传云端副本）；返回 (路径, 字节数)。
pub async fn backup_export(
    pool: &SqlitePool,
    data_dir: &Path,
    upload_cloud: bool,
) -> Result<(String, u64), String> {
    use orbit_core::api::full_sync_backup_api::{self, BackupOrigin};
    let svc = sync_crypto(data_dir);
    let cloud_config = if upload_cloud {
        Some(
            full_sync_backup_api::get_active_cloud_config_from_db(pool)
                .await
                .map_err(|error| format!("[backup] {error}"))?
                .ok_or_else(|| "[config] 尚未配置云同步，无法上传云端副本".to_string())?,
        )
    } else {
        None
    };
    let result = full_sync_backup_api::export_full_sync_backup(
        pool,
        data_dir,
        &svc,
        BackupOrigin::Manual,
        cloud_config,
        upload_cloud,
    )
    .await
    .map_err(|error| format!("[backup] 导出失败：{error}"))?;
    let path = result
        .local_path
        .clone()
        .unwrap_or(result.file_path.clone());
    Ok((path, result.file_size))
}

/// 本地备份列表（最新在前；最多 50 条）。
pub async fn backup_list(
    data_dir: &Path,
) -> Result<Vec<orbit_core::full_sync_backup::backup_repository::BackupEntry>, String> {
    let mut entries = orbit_core::api::full_sync_backup_api::list_backups(data_dir)
        .await
        .map_err(|error| format!("[backup] 列出备份失败：{error}"))?;
    entries.truncate(50);
    Ok(entries)
}

pub async fn backup_prefs(
    data_dir: &Path,
) -> Result<orbit_core::full_sync_backup::backup_prefs::BackupPrefs, String> {
    orbit_core::api::full_sync_backup_api::get_backup_prefs(data_dir)
        .await
        .map_err(|error| format!("[backup] 读取备份偏好失败：{error}"))
}

pub async fn save_backup_prefs(
    data_dir: &Path,
    prefs: &orbit_core::full_sync_backup::backup_prefs::BackupPrefs,
) -> Result<(), String> {
    // 走 core `full_sync_backup_api::save_backup_prefs`（双端同口径入口：内部先做
    // 调度档校验，防手写配置文件/旧版本偏好把非法分钟、星期写回）。
    orbit_core::api::full_sync_backup_api::save_backup_prefs(data_dir, prefs)
        .await
        .map_err(|error| format!("[backup] 保存备份偏好失败：{error}"))
}

/// 从 `.orfullsync` 文件全量恢复；返回 (成功表数, 失败数)。
pub async fn backup_import(
    pool: &SqlitePool,
    data_dir: &Path,
    path: &Path,
    ignore_schema_mismatch: bool,
) -> Result<(i64, i64), String> {
    let svc = sync_crypto(data_dir);
    let bytes = std::fs::read(path).map_err(|error| format!("[backup] 读取文件失败：{error}"))?;
    let result = orbit_core::api::full_sync_backup_api::import_full_sync_backup(
        pool,
        &svc,
        &bytes,
        ignore_schema_mismatch,
    )
    .await
    .map_err(|error| format!("[backup] 导入失败：{error}"))?;
    Ok((result.success_count, result.error_count))
}

pub async fn backup_peek_local(
    pool: &SqlitePool,
    data_dir: &Path,
    path: &Path,
) -> Result<orbit_core::api::full_sync_backup_api::BackupPreview, String> {
    let svc = sync_crypto(data_dir);
    orbit_core::api::full_sync_backup_api::peek_backup_preview_from_path(pool, &svc, path)
        .await
        .map_err(|error| format!("[backup] 预览失败：{error}"))
}

/// 云端备份条目（设置「数据」分区列表用）。
#[derive(Clone, Debug)]
pub struct CloudBackupEntry {
    pub name: String,
    pub cloud_path: String,
    pub size_bytes: u64,
    pub modified_at: i64,
}

fn cloud_adapter(
    config: &orbit_core::sync::engine::SyncConfig,
) -> Result<Box<dyn orbit_core::sync_adapters::SyncAdapter>, String> {
    orbit_core::sync::engine::create_adapter(config)
        .map_err(|error| format!("[sync] 构造适配器失败：{error}"))
}

async fn active_cloud_config(
    pool: &SqlitePool,
) -> Result<orbit_core::sync::engine::SyncConfig, String> {
    orbit_core::api::full_sync_backup_api::get_active_cloud_config_from_db(pool)
        .await
        .map_err(|error| format!("[backup] {error}"))?
        .ok_or_else(|| "[config] 尚未配置云同步".to_string())
}

/// 列出云端 `{base_path}/backups/` 下的备份（最新在前，最多 50 条）。
pub async fn cloud_backup_list(pool: &SqlitePool) -> Result<Vec<CloudBackupEntry>, String> {
    let config = active_cloud_config(pool).await?;
    let adapter = cloud_adapter(&config)?;
    let files = orbit_core::api::full_sync_backup_api::list_cloud_backups(
        adapter.as_ref(),
        &config.base_path,
    )
    .await
    .map_err(|error| format!("[backup] 列出云端备份失败：{error}"))?;
    Ok(files
        .into_iter()
        .take(50)
        .map(|file| CloudBackupEntry {
            cloud_path: format!(
                "{}/backups/{}",
                config.base_path.trim_end_matches('/'),
                file.name
            ),
            name: file.name,
            size_bytes: file.size,
            modified_at: file.last_modified * 1000,
        })
        .collect())
}

/// 下载云端备份并预览（不写库）。
pub async fn cloud_backup_peek(
    pool: &SqlitePool,
    data_dir: &Path,
    cloud_path: &str,
) -> Result<orbit_core::api::full_sync_backup_api::BackupPreview, String> {
    let config = active_cloud_config(pool).await?;
    let adapter = cloud_adapter(&config)?;
    let bytes =
        orbit_core::api::full_sync_backup_api::download_cloud_backup(adapter.as_ref(), cloud_path)
            .await
            .map_err(|error| format!("[backup] 下载云端备份失败：{error}"))?;
    let svc = sync_crypto(data_dir);
    orbit_core::api::full_sync_backup_api::peek_backup_preview(pool, &svc, &bytes)
        .await
        .map_err(|error| format!("[backup] 预览失败：{error}"))
}

/// 下载云端备份并全量恢复；返回 (成功表数, 失败数)。
pub async fn cloud_backup_import(
    pool: &SqlitePool,
    data_dir: &Path,
    cloud_path: &str,
    ignore_schema_mismatch: bool,
) -> Result<(i64, i64), String> {
    let config = active_cloud_config(pool).await?;
    let adapter = cloud_adapter(&config)?;
    let bytes =
        orbit_core::api::full_sync_backup_api::download_cloud_backup(adapter.as_ref(), cloud_path)
            .await
            .map_err(|error| format!("[backup] 下载云端备份失败：{error}"))?;
    let svc = sync_crypto(data_dir);
    let result = orbit_core::api::full_sync_backup_api::import_full_sync_backup(
        pool,
        &svc,
        &bytes,
        ignore_schema_mismatch,
    )
    .await
    .map_err(|error| format!("[backup] 云端恢复失败：{error}"))?;
    Ok((result.success_count, result.error_count))
}

/// 自动备份（宿主 60s 调度器调用；origin = Auto，未解锁时返回错误让调用侧顺延）。
pub async fn backup_export_auto(
    pool: &SqlitePool,
    data_dir: &Path,
    prefs: &orbit_core::full_sync_backup::backup_prefs::BackupPrefs,
) -> Result<(String, u64), String> {
    use orbit_core::api::full_sync_backup_api::{self, BackupOrigin};
    let svc = sync_crypto(data_dir);
    // 云端开关打开但尚无有效配置时只做本地备份，不把自动备份整体判失败。
    let cloud_config = if prefs.cloud_backup_enabled {
        full_sync_backup_api::get_active_cloud_config_from_db(pool)
            .await
            .unwrap_or(None)
    } else {
        None
    };
    let result = full_sync_backup_api::export_full_sync_backup(
        pool,
        data_dir,
        &svc,
        BackupOrigin::Auto,
        cloud_config,
        prefs.cloud_backup_enabled,
    )
    .await
    .map_err(|error| format!("[backup] 自动备份失败：{error}"))?;
    if prefs.local_backup_enabled
        && let Some(error) = result.local_error.as_deref()
    {
        return Err(format!("[backup] 本地备份写入失败：{error}"));
    }
    if prefs.cloud_backup_enabled && !result.cloud_uploaded {
        log::warn!(
            "auto backup cloud upload failed: {}",
            result.cloud_error.as_deref().unwrap_or("unknown")
        );
    }
    let path = result
        .local_path
        .clone()
        .unwrap_or(result.file_path.clone());
    Ok((path, result.file_size))
}

/// 同步冲突：列出（默认未处理优先，按创建时间倒序）。
pub async fn conflict_list(
    pool: &SqlitePool,
    pending_only: bool,
) -> Result<Vec<orbit_core::api::sync_conflict_api::SyncConflict>, String> {
    let resolution = pending_only.then(|| "unresolved".to_string());
    orbit_core::api::sync_conflict_api::list_conflicts(pool, resolution, 200, 0)
        .await
        .map_err(|error| format!("[conflict] 读取冲突记录失败：{error}"))
}

pub async fn conflict_restore(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::sync_conflict_api::restore_conflict(pool, id)
        .await
        .map(|_| ())
        .map_err(|error| format!("[conflict] 恢复失败：{error}"))
}

pub async fn conflict_dismiss(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::sync_conflict_api::dismiss_conflict(pool, id)
        .await
        .map_err(|error| format!("[conflict] 忽略失败：{error}"))
}

pub async fn conflict_clear(pool: &SqlitePool) -> Result<u64, String> {
    orbit_core::api::sync_conflict_api::clear_conflicts(pool, None)
        .await
        .map_err(|error| format!("[conflict] 清空失败：{error}"))
}

/// 明文导出（JSON / CSV）；`exclude_deleted=false` 时包含墓碑行。
pub async fn export_plaintext(
    pool: &SqlitePool,
    csv: bool,
    exclude_deleted: bool,
) -> Result<orbit_core::api::plaintext_export_api::PlaintextExportResult, String> {
    let result = if csv {
        orbit_core::api::plaintext_export_api::export_plaintext_csv(pool, exclude_deleted).await
    } else {
        orbit_core::api::plaintext_export_api::export_plaintext_json(pool, exclude_deleted).await
    };
    result.map_err(|error| format!("[export] 明文导出失败：{error}"))
}

/// 导出 ICS（RFC 5545 VTODO）：返回 (内容, 建议文件名, 字节数)。
pub async fn export_ics(pool: &SqlitePool) -> Result<(String, String, usize), String> {
    let result = orbit_core::api::ics_export_api::export_ics(pool)
        .await
        .map_err(|error| format!("[export] ICS 导出失败：{error}"))?;
    let len = result.content.len();
    Ok((result.content, result.suggested_filename, len))
}

pub async fn preview_csv_import(
    content: &str,
    preset: &str,
) -> Result<orbit_core::api::csv_import_api::CsvImportPreview, String> {
    if preset == "ics" {
        use orbit_core::api::csv_import_api::{CsvImportPreview, CsvImportStats};
        let mut stats = CsvImportStats::default();
        let mapped = orbit_core::api::ics_import_api::map_ics_rows(content)
            .map_err(|error| format!("[import] ICS 解析失败：{error}"))?;
        let mut rows = Vec::new();
        for row in mapped {
            if row.skip_reason.is_some() {
                stats.skipped += 1;
            } else {
                stats.success += 1;
            }
            if rows.len() < 50 {
                rows.push(row);
            }
        }
        return Ok(CsvImportPreview {
            preset: "ics".to_string(),
            rows,
            stats,
        });
    }
    orbit_core::api::csv_import_api::preview_csv_import(content, preset, 50)
        .await
        .map_err(|error| format!("[import] CSV 解析失败：{error}"))
}

pub async fn execute_csv_import(
    pool: &SqlitePool,
    content: &str,
    preset: &str,
) -> Result<orbit_core::api::csv_import_api::CsvImportStats, String> {
    orbit_core::api::csv_import_api::execute_csv_import(pool, content, preset)
        .await
        .map_err(|error| format!("[import] CSV 导入失败：{error}"))
}

/// 启动后台导入任务：返回 job_id，进度经 `csv_import_job_status` 轮询。
pub fn start_csv_import_job(
    pool: SqlitePool,
    content: String,
    preset: String,
) -> Result<String, String> {
    orbit_core::api::csv_import_api::start_csv_import_job(pool, content, preset)
        .map_err(|error| format!("[import] 启动导入失败：{error}"))
}

pub fn csv_import_job_status(
    job_id: &str,
) -> Result<orbit_core::api::csv_import_api::ImportJobStatus, String> {
    orbit_core::api::csv_import_api::csv_import_job_status(job_id)
        .map_err(|error| format!("[import] 导入进度读取失败：{error}"))
}

pub fn csv_import_job_cancel(job_id: &str) {
    let _ = orbit_core::api::csv_import_api::csv_import_job_cancel(job_id);
}

pub fn csv_import_job_drop(job_id: &str) {
    orbit_core::api::csv_import_api::csv_import_job_drop(job_id);
}

pub async fn diagnostics(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::diagnostics_api::DiagnosticsSnapshot, String> {
    let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
    orbit_core::api::diagnostics_api::diagnostics_snapshot(pool, &attachments)
        .await
        .map_err(|error| format!("[diagnostics] {error}"))
}

pub async fn db_maintenance(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::db_maintenance_api::DbMaintenanceResult, String> {
    let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
    orbit_core::api::db_maintenance_api::db_maintenance(pool, &attachments)
        .await
        .map_err(|error| format!("[maintenance] {error}"))
}

/// 本地未使用附件清单（附件账本无任务引用的行；Tauri `attachments_unused_list` 同口径）。
pub async fn list_unused_attachments(
    pool: &SqlitePool,
) -> Result<Vec<orbit_core::api::asset_api::UnusedAttachmentView>, String> {
    orbit_core::api::asset_api::list_unused_attachments(pool)
        .await
        .map_err(|error| format!("[asset] {error}"))
}

/// 删除本地未使用附件（逐个 hash 复验任务引用后删文件与账本行）。
pub async fn delete_unused_attachments(
    pool: &SqlitePool,
    data_dir: &Path,
    hashes: &[String],
) -> Result<usize, String> {
    let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
    orbit_core::api::asset_api::delete_unused_attachments(pool, &attachments, hashes)
        .await
        .map_err(|error| format!("[asset] {error}"))
}

/// DEV-only 测试数据：生成示例库（release 构建直接返回不可用，与 Tauri `dev_cmd` 同口径）。
/// 业务（单事务批量写入 + uuid 前缀幂等清理）全在 core `dev_seed_api`。
pub async fn dev_seed_demo(
    pool: &SqlitePool,
    tasks: i64,
) -> Result<orbit_core::api::dev_seed_api::DevSeedResult, String> {
    if !cfg!(debug_assertions) {
        return Err("测试数据仅在开发构建可用".to_string());
    }
    let plan = orbit_core::api::dev_seed_api::DevSeedPlan { tasks };
    orbit_core::api::dev_seed_api::seed_demo_data(pool, &plan)
        .await
        .map_err(|error| error.to_string())
}

/// DEV-only 测试数据：仅清除 `dev-seed-` 前缀的示例行（release 不可用）。
pub async fn dev_clear_demo(
    pool: &SqlitePool,
) -> Result<orbit_core::api::dev_seed_api::DevSeedClearResult, String> {
    if !cfg!(debug_assertions) {
        return Err("测试数据仅在开发构建可用".to_string());
    }
    orbit_core::api::dev_seed_api::clear_demo_data(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 启动空闲轻维护（与 Tauri `spawn_idle_maintenance` / GPUI 同口径）：
/// 首屏就绪后 15s 跑一次 `db_maintenance_routine`（WAL checkpoint、孤儿附件、
/// 2GB 附件缓存 LRU、日志 TTL；不含 VACUUM）。失败只记日志，不打扰用户。
pub fn start_idle_maintenance(rt: &Runtime, pool: SqlitePool, data_dir: PathBuf) {
    rt.spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        let attachments = data_dir.join("attachments").to_string_lossy().into_owned();
        match orbit_core::api::db_maintenance_api::db_maintenance_routine(&pool, &attachments).await
        {
            Ok(r) => {
                if r.attachments_cleaned > 0 || r.log_rows_pruned > 0 {
                    log::info!(
                        "[maintenance] 启动轻维护完成：孤儿附件 {} 个、过期日志 {} 行",
                        r.attachments_cleaned,
                        r.log_rows_pruned
                    );
                }
            }
            Err(error) => log::warn!("[maintenance] 启动轻维护失败（不影响功能）: {error}"),
        }
    });
}

pub async fn trash_retention_days(pool: &SqlitePool) -> Result<i64, String> {
    orbit_core::api::trash_api::trash_meta(pool)
        .await
        .map(|meta| meta.retention_days)
        .map_err(|error| error.to_string())
}

pub async fn set_trash_retention_days(pool: &SqlitePool, days: i64) -> Result<(), String> {
    orbit_core::api::trash_api::set_trash_retention_days(pool, days)
        .await
        .map_err(|error| error.to_string())
}

pub async fn digest_prefs(
    pool: &SqlitePool,
) -> Result<orbit_core::api::digest_api::DigestPrefs, String> {
    orbit_core::api::digest_api::digest_prefs(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 今日摘要预览（设置「通知」分区；与定时通知同一份 `summary_body`）。
pub async fn digest_preview(pool: &SqlitePool) -> Result<String, String> {
    let now = crate::logic::now_ms();
    let summary = orbit_core::api::digest_api::digest_summary(pool, now)
        .await
        .map_err(|error| format!("[digest] 生成摘要失败：{error}"))?;
    Ok(orbit_core::api::digest_api::summary_body(&summary))
}

pub async fn set_digest_prefs(
    pool: &SqlitePool,
    enabled: bool,
    hour: i64,
    minute: i64,
) -> Result<(), String> {
    orbit_core::api::digest_api::set_digest_prefs(pool, enabled, hour, minute)
        .await
        .map_err(|error| error.to_string())
}

pub async fn set_holiday_auto(pool: &SqlitePool, enabled: bool) -> Result<(), String> {
    orbit_core::api::holiday_api::set_holiday_auto_enabled(pool, enabled)
        .await
        .map_err(|error| error.to_string())
}

/// 手动刷新节假日（网络失败时核心返回错误，不阻断本地数据）。
pub async fn update_holidays(pool: &SqlitePool) -> Result<String, String> {
    let meta = orbit_core::api::holiday_api::update_holidays(pool)
        .await
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "节假日已更新：上次成功 {}，失败 {} 次",
        logic_date(meta.last_update_ms),
        meta.failure_count
    ))
}

/// 单年节假日更新（设置页日历缓存「更新该年」；空响应提示无数据而非报错）。
pub async fn fetch_holiday_year(pool: &SqlitePool, year: i32) -> Result<String, String> {
    let outcome = orbit_core::api::holiday_api::fetch_holiday_year(pool, year)
        .await
        .map_err(|error| error.to_string())?;
    Ok(if outcome.row_count == 0 {
        format!("{year} 年线上无数据")
    } else {
        format!("{year} 年数据已更新（{} 条）", outcome.row_count)
    })
}

/// 预取指定年份区间的节假日（「更新三年」；与 GPUI 同口径）。
pub async fn fetch_holiday_range(
    pool: &SqlitePool,
    start: i32,
    end: i32,
) -> Result<String, String> {
    let summary = orbit_core::api::holiday_api::fetch_holiday_range(pool, start, end)
        .await
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "节假日已更新（{start}–{end} 年）：成功 {} 年，空数据 {} 年，失败 {} 年{}",
        summary.ok,
        summary.empty,
        summary.failed,
        if summary.cancelled {
            "，已取消"
        } else {
            ""
        }
    ))
}

fn logic_date(ms: i64) -> String {
    if ms <= 0 {
        "从未".to_string()
    } else {
        chrono::Local
            .timestamp_millis_opt(ms)
            .single()
            .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_else(|| "未知".to_string())
    }
}

pub async fn delete_backup(path: &Path) -> Result<(), String> {
    orbit_core::api::full_sync_backup_api::delete_backup(path)
        .await
        .map_err(|error| format!("[backup] 删除失败：{error}"))
}
pub async fn holiday_meta(
    pool: &SqlitePool,
) -> Result<orbit_core::api::holiday_api::HolidayMeta, String> {
    orbit_core::api::holiday_api::holiday_meta(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 首次设置主密码（迁移为 SQLCipher 后连接池关闭，调用方须提示重启）。
pub async fn setup_master_password(
    pool: &SqlitePool,
    dir: &Path,
    password: &str,
) -> Result<(), String> {
    use orbit_core::crypto::master_auth::{db_key_to_hex, init_master_auth};
    use orbit_core::db::{lifecycle, migrate};
    if lifecycle::has_master_auth(dir) {
        return Err("已设置主密码，请使用「修改主密码」".to_string());
    }
    if password.len() < 8 {
        return Err("主密码至少 8 位".to_string());
    }
    let (meta, db_key) = init_master_auth(password).map_err(|error| error.to_string())?;
    let db_path = lifecycle::db_path(dir);
    migrate::migrate_to_encrypted(pool, &db_path, &db_key_to_hex(&db_key))
        .await
        .map_err(|error| format!("数据库加密迁移失败：{error}"))?;
    pool.close().await;
    migrate::finalize_encrypted_migration(&db_path)
        .map_err(|error| format!("加密库文件替换失败：{error}"))?;
    lifecycle::save_master_auth(dir, &meta).map_err(|error| error.to_string())?;
    Ok(())
}

/// 清除主密码（迁移为明文后连接池关闭，调用方须提示重启）。
pub async fn clear_master_password(
    pool: &SqlitePool,
    dir: &Path,
    password: &str,
) -> Result<(), String> {
    use orbit_core::crypto::master_auth::verify_master_auth;
    use orbit_core::db::{lifecycle, migrate};
    let meta = lifecycle::load_master_auth(dir)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "未设置主密码".to_string())?;
    if !verify_master_auth(password, &meta) {
        return Err("[password] 主密码错误".to_string());
    }
    let db_path = lifecycle::db_path(dir);
    migrate::migrate_to_plaintext(pool, &db_path)
        .await
        .map_err(|error| format!("数据库解密迁移失败：{error}"))?;
    pool.close().await;
    migrate::finalize_migration(&db_path)
        .map_err(|error| format!("明文库文件替换失败：{error}"))?;
    lifecycle::clear_master_auth(dir).map_err(|error| error.to_string())?;
    Ok(())
}

/// 修改主密码（DB Key 不变，仅重新包装）。
pub fn change_master_password(
    dir: &Path,
    old_password: &str,
    new_password: &str,
) -> Result<(), String> {
    use orbit_core::crypto::master_auth::change_master_auth_password;
    let meta = lifecycle::load_master_auth(dir)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "未设置主密码".to_string())?;
    let (new_meta, _) = change_master_auth_password(old_password, new_password, &meta)
        .map_err(|error| error.to_string())?;
    lifecycle::save_master_auth(dir, &new_meta).map_err(|error| error.to_string())
}

/// 设置页一次性装载的数据（只读聚合；失败项按默认值降级）。
#[derive(Clone)]
pub struct SettingsData {
    pub trash_retention_days: i64,
    pub digest_enabled: bool,
    pub digest_hour: i64,
    pub digest_minute: i64,
    pub holiday_auto: bool,
    pub holiday_last_update_ms: i64,
    pub holiday_failure_count: i32,
    /// 节假日缓存全量（设置页日历分区按年分组展示与单年更新）。
    pub holiday_cache: Vec<orbit_core::api::holiday_api::HolidayInfo>,
    pub diagnostics: Option<orbit_core::api::diagnostics_api::DiagnosticsSnapshot>,
    pub backups: Vec<orbit_core::full_sync_backup::backup_repository::BackupEntry>,
    pub backup_prefs: orbit_core::full_sync_backup::backup_prefs::BackupPrefs,
    pub sync_config: Option<orbit_core::models::sync_config::SyncConfigRecord>,
    pub sync_history: Vec<orbit_core::models::business::SyncHistory>,
    pub conflicts: Vec<orbit_core::api::sync_conflict_api::SyncConflict>,
    /// 待处理冲突总数（core `count_conflicts` 权威计数；列表可能分页截断）。
    pub conflict_unresolved_count: i64,
    pub cloud_backups: Vec<CloudBackupEntry>,
    /// 今日摘要预览（`summary_body` 纯文本；生成失败为 None）。
    pub digest_preview: Option<String>,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            trash_retention_days: 30,
            digest_enabled: false,
            digest_hour: 9,
            digest_minute: 0,
            holiday_auto: true,
            holiday_last_update_ms: 0,
            holiday_failure_count: 0,
            holiday_cache: Vec::new(),
            diagnostics: None,
            backups: Vec::new(),
            backup_prefs: Default::default(),
            sync_config: None,
            sync_history: Vec::new(),
            conflicts: Vec::new(),
            conflict_unresolved_count: 0,
            cloud_backups: Vec::new(),
            digest_preview: None,
        }
    }
}

pub async fn load_settings(
    pool: &SqlitePool,
    data_dir: &Path,
    history_scope: &str,
) -> Result<SettingsData, String> {
    let (
        trash,
        digest,
        holiday,
        diagnostics,
        backups,
        backup_prefs,
        sync_config,
        history,
        conflicts,
        conflict_unresolved_count,
        digest_text,
        holiday_cache,
    ) = tokio::join!(
        trash_retention_days(pool),
        digest_prefs(pool),
        holiday_meta(pool),
        diagnostics(pool, data_dir),
        backup_list(data_dir),
        backup_prefs(data_dir),
        sync_config_record(pool),
        sync_history(pool, history_scope, 50),
        conflict_list(pool, false),
        orbit_core::api::sync_conflict_api::count_conflicts(pool, Some("unresolved".to_string())),
        digest_preview(pool),
        orbit_core::api::holiday_api::list_holidays(pool),
    );
    let digest = digest.ok();
    let holiday = holiday.ok();
    let backup_prefs = backup_prefs.unwrap_or_default();
    let mut data = SettingsData {
        trash_retention_days: trash.unwrap_or(30),
        digest_enabled: digest.as_ref().map(|d| d.enabled).unwrap_or(false),
        digest_hour: digest.as_ref().map(|d| d.hour).unwrap_or(9),
        digest_minute: digest.as_ref().map(|d| d.minute).unwrap_or(0),
        holiday_auto: holiday.as_ref().map(|h| h.auto_enabled).unwrap_or(true),
        holiday_last_update_ms: holiday.as_ref().map(|h| h.last_update_ms).unwrap_or(0),
        holiday_failure_count: holiday.as_ref().map(|h| h.failure_count).unwrap_or(0),
        holiday_cache: holiday_cache.unwrap_or_default(),
        diagnostics: diagnostics.ok(),
        backups: backups.unwrap_or_default(),
        backup_prefs,
        sync_config: sync_config.ok().flatten(),
        sync_history: history.unwrap_or_default(),
        conflicts: conflicts.unwrap_or_default(),
        conflict_unresolved_count: conflict_unresolved_count.unwrap_or(0),
        cloud_backups: Vec::new(),
        digest_preview: digest_text.ok(),
    };
    data.backups.truncate(50);
    Ok(data)
}

/// 保存同步表单（协议/地址/凭据；空凭据沿用已存值）。
#[allow(clippy::too_many_arguments)]
pub async fn save_sync_form(
    pool: &SqlitePool,
    protocol: String,
    endpoint: String,
    bucket: String,
    region: String,
    path: String,
    username: String,
    password: String,
    session_token: String,
    timeout_secs: i64,
    skip_tls_verify: bool,
    auto_sync: bool,
    sync_interval: i64,
    sync_on_change: bool,
) -> Result<(), String> {
    let existing = sync_config_record(pool).await?;
    let input = orbit_core::models::sync_config::SyncConfigSaveInput {
        id: existing.as_ref().map(|record| record.id),
        protocol,
        endpoint,
        bucket,
        region,
        path,
        device_id: username,
        credential: password,
        encryption_key_id: existing
            .as_ref()
            .map(|record| record.encryption_key_id.clone())
            .unwrap_or_default(),
        merge_strategy: existing
            .as_ref()
            .map(|record| record.merge_strategy.clone())
            .unwrap_or_else(|| "last_write_wins".to_string()),
        sync_mode: existing
            .as_ref()
            .map(|record| record.sync_mode.clone())
            .unwrap_or_else(|| "two_way".to_string()),
        max_update_age_hours: existing
            .as_ref()
            .map(|record| record.max_update_age_hours)
            .unwrap_or(0),
        is_encrypted: 1,
        is_active: 1,
        is_auto_sync: i64::from(auto_sync),
        sync_interval: sync_interval.max(0),
        sync_on_change: i64::from(sync_on_change),
        concurrent_reqs: existing
            .as_ref()
            .map(|record| record.concurrent_reqs)
            .unwrap_or(2),
        timeout: timeout_secs.max(5),
        skip_tls_verify: i64::from(skip_tls_verify),
        session_token,
        targets: existing
            .as_ref()
            .map(|record| record.targets.clone())
            .unwrap_or_default(),
        local_path: existing
            .as_ref()
            .and_then(|record| record.local_path.clone()),
        schedule_type: existing
            .as_ref()
            .map(|record| record.schedule_type.clone())
            .unwrap_or_else(|| "manual".to_string()),
        schedule_time: existing
            .as_ref()
            .and_then(|record| record.schedule_time.clone()),
        schedule_weekday: existing.as_ref().and_then(|record| record.schedule_weekday),
        sync_scope: existing
            .as_ref()
            .map(|record| record.sync_scope.clone())
            .unwrap_or_default(),
        full_sync_interval: existing
            .as_ref()
            .map(|record| record.full_sync_interval)
            .unwrap_or(0),
        history_keep_count: existing
            .as_ref()
            .map(|record| record.history_keep_count)
            .unwrap_or(100),
        notify_progress: existing
            .as_ref()
            .map(|record| record.notify_progress)
            .unwrap_or(1),
    };
    save_sync_config(pool, input).await.map(|_| ())
}

/// 单例 runtime：UI 与后台任务共用（GPUI 同口径）。
pub fn new_runtime() -> Arc<Runtime> {
    Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("orbit-rune-svc")
            .build()
            .expect("build tokio runtime"),
    )
}

/// 投递一个产出 `Msg` 的异步任务，完成后唤醒 UI。
pub fn kick<F>(rt: &Arc<Runtime>, tx: &Sender<Msg>, waker: &rune::Waker, fut: F)
where
    F: std::future::Future<Output = Msg> + Send + 'static,
{
    let tx = tx.clone();
    let waker = waker.clone();
    rt.spawn(async move {
        let msg = fut.await;
        let _ = tx.send(msg);
        waker();
    });
}

/// 写完重载快照（失败只报错，不清空现有数据）。
pub fn kick_reload(rt: &Arc<Runtime>, tx: &Sender<Msg>, waker: &rune::Waker, pool: SqlitePool) {
    kick(rt, tx, waker, async move {
        match load_snapshot(&pool).await {
            Ok(s) => Msg::Snapshot(Box::new(s)),
            Err(e) => Msg::Error(e),
        }
    });
}

/// 数据目录（供附件/日志路径使用）。
pub fn attachments_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("attachments")
}

/// 首屏可见任务数（状态栏/测试用）。
pub fn visible_task_count(rx: &Receiver<Msg>) -> usize {
    let _ = rx;
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::api::business_api;
    use orbit_core::models::business::TodoTaskCreateInput;

    fn unique_dir(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "orbit-rune-svc-{tag}-{}-{stamp}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");
        dir
    }

    fn runtime() -> Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime")
    }

    #[test]
    fn plaintext_boot_loads_snapshot_and_aux_projections() {
        let dir = unique_dir("plain");
        let rt = runtime();
        let db = lifecycle::db_path(&dir);
        let pool = rt
            .block_on(init_pool_unencrypted(&db))
            .expect("init plaintext pool");
        let task = rt
            .block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "R2 测试任务".to_string(),
                    ..Default::default()
                },
            ))
            .expect("seed task");
        let label = rt
            .block_on(create_label(
                &pool,
                "工作".to_string(),
                Some("#3b82f6".into()),
            ))
            .expect("label");
        rt.block_on(toggle_task_label(&pool, task.id, label, false))
            .expect("attach label");
        rt.block_on(create_subtask(&pool, task.id, "子任务一".to_string()))
            .expect("subtask");
        rt.block_on(create_comment(&pool, task.id, "评论一".to_string()))
            .expect("comment");
        rt.block_on(create_reminder(
            &pool,
            task.id,
            local_today_zero() + 3_600_000,
        ))
        .expect("reminder");

        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        assert_eq!(snapshot.all, 1);
        assert_eq!(snapshot.labels.len(), 1);
        assert!(snapshot.task_label_index.contains_key(&task.id));
        assert!(snapshot.reminder_task_ids.contains(&task.id));
        assert!(snapshot.open_subtask_task_ids.contains(&task.id));
        assert_eq!(snapshot.task_by_id.get(&task.id), Some(&0));

        let detail = rt.block_on(load_detail(&pool, task.id)).expect("detail");
        let detail = detail.detail.expect("task detail");
        assert_eq!(detail.subtasks.len(), 1);
        assert_eq!(detail.comments.len(), 1);
        assert_eq!(detail.reminders.len(), 1);
        assert_eq!(detail.labels.len(), 1);

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 快照截断语义：等于上限不截断，超过才截断并置提示位。
    #[test]
    fn snapshot_truncates_only_above_limit() {
        assert_eq!(SNAPSHOT_TASK_LIMIT, 200_000);
        let dir = unique_dir("limit");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        for title in ["上限一", "上限二"] {
            rt.block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: title.to_string(),
                    ..Default::default()
                },
            ))
            .expect("seed task");
        }

        let full = rt
            .block_on(load_snapshot_with_limit(&pool, 2))
            .expect("snapshot at limit");
        assert_eq!(full.tasks.len(), 2);
        assert!(!full.tasks_truncated);

        let capped = rt
            .block_on(load_snapshot_with_limit(&pool, 1))
            .expect("snapshot above limit");
        assert_eq!(capped.tasks.len(), 1);
        assert!(capped.tasks_truncated);

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 键集分页装载（R50）：小页多轮拼装全部任务、顺序为 updated_at DESC + id DESC，
    /// 超过上限才截断；用于验证 >100k 分页通道（每页 2 条 × 3 页）。
    #[test]
    fn snapshot_keyset_pages_assemble_all_tasks_in_order() {
        let dir = unique_dir("keyset");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        for idx in 0..5 {
            rt.block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: format!("分页任务-{idx}"),
                    ..Default::default()
                },
            ))
            .expect("seed task");
        }
        let full = rt
            .block_on(load_snapshot_with_limit_and_page(&pool, 5, 2))
            .expect("paged snapshot");
        assert_eq!(full.tasks.len(), 5, "2 条/页 × 3 页应全部装载");
        assert!(!full.tasks_truncated);
        let ids: std::collections::HashSet<i64> = full.tasks.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), 5, "分页不得重复或丢行");
        for pair in full.tasks.windows(2) {
            assert!(
                pair[0].updated_at > pair[1].updated_at
                    || (pair[0].updated_at == pair[1].updated_at && pair[0].id > pair[1].id),
                "应为 updated_at DESC, id DESC：{:?} → {:?}",
                (pair[0].id, pair[0].updated_at),
                (pair[1].id, pair[1].updated_at)
            );
        }
        let capped = rt
            .block_on(load_snapshot_with_limit_and_page(&pool, 3, 2))
            .expect("paged snapshot above limit");
        assert_eq!(capped.tasks.len(), 3);
        assert!(capped.tasks_truncated);
        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 首屏快照带描述真值（与 GPUI 同口径）：行内描述图标、描述关键词搜索与详情
    /// 初值都依赖它；此前改用裁剪 description 的列表通道导致有描述位恒为 false。
    #[test]
    fn snapshot_keeps_task_descriptions() {
        let dir = unique_dir("descriptions");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        rt.block_on(business_api::create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "带描述任务".to_string(),
                description: Some("描述里的关键词".to_string()),
                ..Default::default()
            },
        ))
        .expect("seed described task");
        rt.block_on(business_api::create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "无描述任务".to_string(),
                ..Default::default()
            },
        ))
        .expect("seed bare task");
        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let described = snapshot
            .tasks
            .iter()
            .find(|task| task.title == "带描述任务")
            .expect("described task");
        assert_eq!(described.description.as_deref(), Some("描述里的关键词"));
        let bare = snapshot
            .tasks
            .iter()
            .find(|task| task.title == "无描述任务")
            .expect("bare task");
        assert_eq!(bare.description, None);
        // 走 TaskRef 投影后：有描述位就绪（列表行内图标）；描述关键词命中从快照按需计算。
        let tasks: Vec<crate::logic::TaskRef> = crate::logic::build_task_refs(
            &snapshot.tasks,
            crate::logic::local_today_zero(),
            crate::logic::now_ms(),
        );
        let described = tasks
            .iter()
            .find(|task| &*task.title == "带描述任务")
            .expect("described ref");
        assert!(described.has_description);
        let described_index = snapshot
            .tasks
            .iter()
            .position(|task| task.title == "带描述任务")
            .expect("described index");
        assert!(
            crate::logic::description_keyword_hits(&snapshot.tasks, "描述里的关键词")
                .contains(&described_index)
        );
        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 详情写局部 patch 与整量 `load_snapshot` 等价：标签/子任务/评论/提醒/附件/
    /// 关系/开始与时长/状态/完成/重复/删除逐步对照（计数字段 + 任务行 + 全部投影）。
    #[test]
    fn detail_patch_matches_full_snapshot_reload() {
        let dir = unique_dir("detail-patch");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let task = rt
            .block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "局部补丁".to_string(),
                    description: Some("描述".to_string()),
                    ..Default::default()
                },
            ))
            .expect("task");
        let other = rt
            .block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "被关联任务".to_string(),
                    ..Default::default()
                },
            ))
            .expect("other");
        let label = rt
            .block_on(create_label(
                &pool,
                "工作".to_string(),
                Some("#3b82f6".to_string()),
            ))
            .expect("label");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");

        // 逐步断言：patch 后的快照与一次全新 load_snapshot 逐字段一致。
        let assert_same = |snapshot: &Snapshot, step: &str| {
            let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh snapshot");
            assert_eq!(snapshot.all, fresh.all, "{step}: all");
            assert_eq!(snapshot.undone, fresh.undone, "{step}: undone");
            assert_eq!(snapshot.done, fresh.done, "{step}: done");
            assert_eq!(snapshot.today, fresh.today, "{step}: today");
            assert_eq!(snapshot.week, fresh.week, "{step}: week");
            assert_eq!(snapshot.favorite, fresh.favorite, "{step}: favorite");
            assert_eq!(snapshot.myday, fresh.myday, "{step}: myday");
            assert_eq!(snapshot.planned, fresh.planned, "{step}: planned");
            assert_eq!(
                snapshot.project_undone, fresh.project_undone,
                "{step}: project_undone"
            );
            assert_eq!(
                snapshot.ungrouped_undone, fresh.ungrouped_undone,
                "{step}: ungrouped_undone"
            );
            // 快照 tasks 顺序随 SQL 排序（position 相同时不保证稳定），按 id 归一对齐后比较；
            // task_by_id 只要求每个 id 指到自己那一行（索引随顺序变，语义等价）。
            let rows_by_id = |snap: &Snapshot| {
                let mut rows: Vec<(i64, String)> = snap
                    .tasks
                    .iter()
                    .map(|task| (task.id, format!("{task:?}")))
                    .collect();
                rows.sort_by_key(|row| row.0);
                rows
            };
            assert_eq!(rows_by_id(snapshot), rows_by_id(&fresh), "{step}: tasks");
            let mut left_ids: Vec<i64> = snapshot.task_by_id.keys().copied().collect();
            let mut right_ids: Vec<i64> = fresh.task_by_id.keys().copied().collect();
            left_ids.sort_unstable();
            right_ids.sort_unstable();
            assert_eq!(left_ids, right_ids, "{step}: task_by_id keys");
            for (id, index) in &snapshot.task_by_id {
                assert_eq!(snapshot.tasks[*index].id, *id, "{step}: task_by_id {id}");
            }
            assert_eq!(
                format!("{:?}", snapshot.task_label_index),
                format!("{:?}", fresh.task_label_index),
                "{step}: task_label_index"
            );
            assert_eq!(
                format!("{:?}", snapshot.label_index),
                format!("{:?}", fresh.label_index),
                "{step}: label_index"
            );
            assert_eq!(
                format!("{:?}", snapshot.task_reminders),
                format!("{:?}", fresh.task_reminders),
                "{step}: task_reminders"
            );
            assert_eq!(
                snapshot.reminder_task_ids, fresh.reminder_task_ids,
                "{step}: reminder_task_ids"
            );
            assert_eq!(
                snapshot.attachment_task_ids, fresh.attachment_task_ids,
                "{step}: attachment_task_ids"
            );
            assert_eq!(
                snapshot.open_subtask_task_ids, fresh.open_subtask_task_ids,
                "{step}: open_subtask_task_ids"
            );
            assert_eq!(
                snapshot.relation_task_ids, fresh.relation_task_ids,
                "{step}: relation_task_ids"
            );
            assert_eq!(
                format!("{:?}", snapshot.labels),
                format!("{:?}", fresh.labels),
                "{step}: labels"
            );
        };
        let check = |snapshot: &mut Snapshot, step: &str| {
            let detail = rt.block_on(load_detail(&pool, task.id)).expect("detail");
            assert!(snapshot.patch_from_detail(&detail), "{step}: patch applies");
            assert_same(snapshot, step);
        };

        rt.block_on(toggle_task_label(&pool, task.id, label, false))
            .expect("attach label");
        check(&mut snapshot, "label attach");

        rt.block_on(create_subtask(&pool, task.id, "子任务".to_string()))
            .expect("add subtask");
        check(&mut snapshot, "subtask add");
        let subtask_id = rt
            .block_on(load_detail(&pool, task.id))
            .expect("detail")
            .detail
            .expect("detail body")
            .subtasks[0]
            .id;
        rt.block_on(toggle_subtask(&pool, subtask_id, true))
            .expect("toggle subtask");
        check(&mut snapshot, "subtask done");

        rt.block_on(create_comment(&pool, task.id, "评论".to_string()))
            .expect("add comment");
        check(&mut snapshot, "comment add");
        let comment_id = rt
            .block_on(load_detail(&pool, task.id))
            .expect("detail")
            .detail
            .expect("detail body")
            .comments[0]
            .id;

        rt.block_on(create_reminder(
            &pool,
            task.id,
            local_today_zero() + 3_600_000,
        ))
        .expect("add reminder");
        check(&mut snapshot, "reminder add");
        let reminder_id = rt
            .block_on(load_detail(&pool, task.id))
            .expect("detail")
            .detail
            .expect("detail body")
            .reminders[0]
            .id;

        let mut update = empty_task_update();
        update.start_date = Some(Some(local_today_zero()));
        update.duration_minutes = Some(Some(30));
        rt.block_on(update_task(&pool, task.id, update))
            .expect("start+duration");
        check(&mut snapshot, "start+duration");

        rt.block_on(set_status(&pool, task.id, "doing".to_string()))
            .expect("status doing");
        check(&mut snapshot, "status doing");

        rt.block_on(create_relation(&pool, task.id, other.id))
            .expect("add relation");
        check(&mut snapshot, "relation add");
        let relation_id = rt
            .block_on(load_detail(&pool, task.id))
            .expect("detail")
            .relations
            .iter()
            .find(|relation| relation.task_id == task.id)
            .expect("out-edge relation")
            .id;
        rt.block_on(delete_relation(&pool, relation_id))
            .expect("delete relation");
        check(&mut snapshot, "relation delete");

        rt.block_on(add_attachment_bytes(
            &pool,
            &dir,
            task.id,
            "note.txt".to_string(),
            b"hello patch".to_vec(),
        ))
        .expect("add attachment");
        check(&mut snapshot, "attachment add");
        let link_id = rt
            .block_on(load_detail(&pool, task.id))
            .expect("detail")
            .attachments[0]
            .link_id;
        rt.block_on(remove_attachment(&pool, link_id))
            .expect("remove attachment");
        check(&mut snapshot, "attachment remove");

        // 完成/重开（任务无重复规则，不会派生下一期）。
        rt.block_on(complete(&pool, task.id)).expect("complete");
        check(&mut snapshot, "complete");
        rt.block_on(uncomplete(&pool, task.id)).expect("uncomplete");
        rt.block_on(set_status(&pool, task.id, "pending".to_string()))
            .expect("status pending");
        check(&mut snapshot, "reopen");

        rt.block_on(set_repeat(&pool, task.id, 2, 1, 0, 0, 0, 0, 0, 0))
            .expect("repeat set");
        check(&mut snapshot, "repeat set");

        rt.block_on(delete_reminder(&pool, reminder_id))
            .expect("delete reminder");
        check(&mut snapshot, "reminder delete");
        rt.block_on(delete_comment(&pool, comment_id))
            .expect("delete comment");
        check(&mut snapshot, "comment delete");
        rt.block_on(delete_subtask(&pool, subtask_id))
            .expect("delete subtask");
        check(&mut snapshot, "subtask delete");
        rt.block_on(toggle_task_label(&pool, task.id, label, true))
            .expect("detach label");
        check(&mut snapshot, "label detach");

        // 任务不在快照里（或详情缺失）时返回 false，调用方据此回落整量 reload。
        let mut missing = rt.block_on(load_detail(&pool, task.id)).expect("detail");
        missing.task_id = 999_999;
        assert!(!snapshot.patch_from_detail(&missing));
        missing.task_id = task.id;
        missing.detail = None;
        assert!(!snapshot.patch_from_detail(&missing));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 新建任务局部 patch：详情包插入空快照后，与整量 `load_snapshot` 的计数、任务行与
    /// 标签/提醒/子任务投影逐字段一致；任务 id 不匹配或已删除时拒绝局部收敛。
    #[test]
    fn upsert_from_detail_matches_full_snapshot_after_create() {
        let dir = unique_dir("upsert-detail");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let mut empty = rt.block_on(load_snapshot(&pool)).expect("empty snapshot");
        let task_id = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "局部新建".to_string(),
                    description: Some("描述".to_string()),
                    project_id: Some(project),
                    priority: Some(3),
                    due_date: Some(1_700_000_000_000),
                    ..Default::default()
                },
            ))
            .expect("task");
        let label = rt
            .block_on(create_label(&pool, "工作".to_string(), None))
            .expect("label");
        rt.block_on(toggle_task_label(&pool, task_id, label, false))
            .expect("label attach");
        rt.block_on(create_subtask(&pool, task_id, "子任务".to_string()))
            .expect("subtask");
        rt.block_on(create_reminder(&pool, task_id, 1_700_000_100_000))
            .expect("reminder");

        let detail = rt.block_on(load_detail(&pool, task_id)).expect("detail");
        let mut patched = empty.clone();
        assert!(patched.upsert_from_detail(&detail));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh snapshot");

        assert_eq!(patched.all, fresh.all);
        assert_eq!(patched.undone, fresh.undone);
        assert_eq!(patched.planned, fresh.planned);
        assert_eq!(patched.project_undone, fresh.project_undone);
        assert_eq!(format!("{:?}", patched.tasks), format!("{:?}", fresh.tasks));
        assert_eq!(
            format!("{:?}", patched.task_label_index),
            format!("{:?}", fresh.task_label_index)
        );
        assert_eq!(
            format!("{:?}", patched.labels),
            format!("{:?}", fresh.labels)
        );
        assert_eq!(
            format!("{:?}", patched.task_reminders),
            format!("{:?}", fresh.task_reminders)
        );
        assert_eq!(patched.open_subtask_task_ids, fresh.open_subtask_task_ids);
        assert_eq!(patched.task_by_id.get(&task_id), Some(&0));

        let mut mismatch = detail.clone();
        mismatch.task_id = 999_999;
        assert!(!empty.upsert_from_detail(&mismatch));
        let mut missing = detail.clone();
        missing.detail = None;
        assert!(!empty.upsert_from_detail(&missing));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 删除/恢复局部 patch 与整量 `load_snapshot` 等价：摘行后计数/投影清理，
    /// 恢复 upsert 后重算计数与任务行；缺失 id 拒绝局部收敛。
    #[test]
    fn remove_and_restore_patch_match_full_snapshot() {
        let dir = unique_dir("remove-restore");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let first = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "摘除任务".to_string(),
                    project_id: Some(project),
                    due_date: Some(1_700_000_000_000),
                    ..Default::default()
                },
            ))
            .expect("first");
        let second = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "保留任务".to_string(),
                    project_id: Some(project),
                    ..Default::default()
                },
            ))
            .expect("second");
        let label = rt
            .block_on(create_label(&pool, "工作".to_string(), None))
            .expect("label");
        rt.block_on(toggle_task_label(&pool, first, label, false))
            .expect("label attach");
        rt.block_on(create_subtask(&pool, first, "子任务".to_string()))
            .expect("subtask");
        rt.block_on(create_reminder(&pool, first, 1_700_000_100_000))
            .expect("reminder");

        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let rows = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .tasks
                .iter()
                .map(|task| (task.id, format!("{task:?}")))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        };
        rt.block_on(delete_task(&pool, first)).expect("delete");
        assert!(snapshot.remove_tasks(&[first]));
        let fresh = rt
            .block_on(load_snapshot(&pool))
            .expect("fresh after delete");
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.undone, fresh.undone);
        assert_eq!(snapshot.planned, fresh.planned);
        assert_eq!(snapshot.project_undone, fresh.project_undone);
        assert_eq!(rows(&snapshot), rows(&fresh));
        assert!(!snapshot.task_label_index.contains_key(&first));
        assert!(!snapshot.task_reminders.contains_key(&first));
        assert!(!snapshot.open_subtask_task_ids.contains(&first));
        assert_eq!(snapshot.task_by_id.len(), 1);
        assert_eq!(snapshot.task_by_id.get(&second), Some(&0));

        rt.block_on(restore_task(&pool, first)).expect("restore");
        let detail = rt.block_on(load_detail(&pool, first)).expect("detail");
        assert!(snapshot.upsert_from_detail(&detail));
        let fresh = rt
            .block_on(load_snapshot(&pool))
            .expect("fresh after restore");
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.undone, fresh.undone);
        assert_eq!(snapshot.planned, fresh.planned);
        assert_eq!(snapshot.project_undone, fresh.project_undone);
        assert_eq!(rows(&snapshot), rows(&fresh));
        assert_eq!(
            format!("{:?}", snapshot.task_label_index),
            format!("{:?}", fresh.task_label_index)
        );
        assert_eq!(
            format!("{:?}", snapshot.labels),
            format!("{:?}", fresh.labels)
        );
        assert_eq!(
            format!("{:?}", snapshot.task_reminders),
            format!("{:?}", fresh.task_reminders)
        );
        assert_eq!(snapshot.open_subtask_task_ids, fresh.open_subtask_task_ids);
        assert_eq!(snapshot.task_by_id.len(), 2);
        for (id, index) in &snapshot.task_by_id {
            assert_eq!(snapshot.tasks[*index].id, *id);
        }

        // 批量删除/恢复：两条一起摘行再批量 upsert，仍与整量快照等价。
        rt.block_on(delete_task(&pool, first))
            .expect("delete first");
        rt.block_on(delete_task(&pool, second))
            .expect("delete second");
        assert!(snapshot.remove_tasks(&[first, second]));
        assert_eq!(snapshot.all, 0);
        assert!(snapshot.tasks.is_empty());
        rt.block_on(restore_task(&pool, first))
            .expect("restore first");
        rt.block_on(restore_task(&pool, second))
            .expect("restore second");
        let details = [
            rt.block_on(load_detail(&pool, first))
                .expect("first detail"),
            rt.block_on(load_detail(&pool, second))
                .expect("second detail"),
        ];
        for detail in &details {
            assert!(snapshot.upsert_from_detail(detail));
        }
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh batch");
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.undone, fresh.undone);
        assert_eq!(snapshot.project_undone, fresh.project_undone);
        assert_eq!(rows(&snapshot), rows(&fresh));
        assert_eq!(
            format!("{:?}", snapshot.task_label_index),
            format!("{:?}", fresh.task_label_index)
        );
        assert_eq!(snapshot.task_by_id.len(), 2);

        assert!(!snapshot.remove_tasks(&[999_999]));
        assert!(!snapshot.remove_tasks(&[]));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 批量单任务写局部 patch 与整量快照等价：多任务改期/优先级/项目/标签后，
    /// 计数、任务行与投影逐字段一致；空集合或缺失任务拒绝局部收敛。
    #[test]
    fn patch_tasks_from_details_match_full_snapshot() {
        let dir = unique_dir("batch-patch");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let first = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "批量一".to_string(),
                    project_id: Some(project),
                    ..Default::default()
                },
            ))
            .expect("first");
        let second = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "批量二".to_string(),
                    ..Default::default()
                },
            ))
            .expect("second");
        let label = rt
            .block_on(create_label(&pool, "工作".to_string(), None))
            .expect("label");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let rows = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .tasks
                .iter()
                .map(|task| (task.id, format!("{task:?}")))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        };

        let due = local_today_zero() + 18 * 3_600_000;
        rt.block_on(set_due(&pool, first, Some(due)))
            .expect("due first");
        rt.block_on(set_due(&pool, second, Some(due)))
            .expect("due second");
        rt.block_on(set_priority(&pool, first, 4))
            .expect("priority");
        rt.block_on(set_project(&pool, second, Some(project)))
            .expect("project");
        rt.block_on(toggle_task_label(&pool, first, label, false))
            .expect("label first");
        rt.block_on(toggle_task_label(&pool, second, label, false))
            .expect("label second");
        let details = [
            rt.block_on(load_detail(&pool, first))
                .expect("first detail"),
            rt.block_on(load_detail(&pool, second))
                .expect("second detail"),
        ];
        assert!(snapshot.patch_tasks_from_details(&details));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh");
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.undone, fresh.undone);
        assert_eq!(snapshot.planned, fresh.planned);
        assert_eq!(snapshot.project_undone, fresh.project_undone);
        assert_eq!(rows(&snapshot), rows(&fresh));
        assert_eq!(snapshot.task_label_index, fresh.task_label_index);
        assert_eq!(snapshot.label_index, fresh.label_index);
        assert_eq!(snapshot.task_by_id.len(), 2);
        assert!(!snapshot.patch_tasks_from_details(&[]));
        let mut missing = details[0].clone();
        missing.task_id = 999_999;
        assert!(!snapshot.patch_tasks_from_details(&[missing]));
        let mut no_detail = details[0].clone();
        no_detail.detail = None;
        assert!(!snapshot.patch_tasks_from_details(&[no_detail]));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 项目域局部 patch 与整量快照等价：新建/改名/归档/删除/回顾节奏写后，
    /// 项目列表、归档列表、待回顾列表与 id→下标索引逐字段一致。
    #[test]
    fn project_patch_matches_full_snapshot() {
        let dir = unique_dir("project-patch");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let first = rt
            .block_on(create_project_input(
                &pool,
                orbit_core::models::business::TodoProjectCreateInput {
                    title: "项目一".to_string(),
                    description: None,
                    hex_color: Some("#3b82f6".to_string()),
                    sort_order: None,
                    parent_uuid: None,
                },
            ))
            .expect("first project");
        let second = rt
            .block_on(create_project(&pool, "项目二".to_string()))
            .expect("second project");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let project_rows = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .projects
                .iter()
                .map(|project| (project.id, format!("{project:?}")))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        };
        let archived_rows = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .archived_projects
                .iter()
                .map(|project| (project.id, format!("{project:?}")))
                .collect();
            rows.sort_by_key(|row| row.0);
            rows
        };
        let review_rows = |snap: &Snapshot| {
            let mut rows: Vec<String> = snap
                .review_due
                .iter()
                .map(|row| format!("{row:?}"))
                .collect();
            rows.sort();
            rows
        };

        rt.block_on(update_project(
            &pool,
            first,
            Some("项目一改名".to_string()),
            Some("#ef4444".to_string()),
            None,
            None,
        ))
        .expect("rename");
        rt.block_on(set_project_review_interval(&pool, first, 7))
            .expect("review");
        rt.block_on(update_project(&pool, second, None, None, Some(1), None))
            .expect("archive");
        let third = rt
            .block_on(create_project_input(
                &pool,
                orbit_core::models::business::TodoProjectCreateInput {
                    title: "项目三".to_string(),
                    description: None,
                    hex_color: Some("#22c55e".to_string()),
                    sort_order: None,
                    parent_uuid: None,
                },
            ))
            .expect("third project");
        let patch = rt
            .block_on(load_project_patch(&pool))
            .expect("project patch");
        snapshot.apply_project_patch(patch);
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh");
        assert_eq!(project_rows(&snapshot), project_rows(&fresh));
        assert_eq!(archived_rows(&snapshot), archived_rows(&fresh));
        assert_eq!(review_rows(&snapshot), review_rows(&fresh));
        assert_eq!(snapshot.project_index, fresh.project_index);
        assert_eq!(
            snapshot.project_index.get(&first).copied(),
            snapshot
                .projects
                .iter()
                .position(|project| project.id == first)
        );
        assert!(snapshot.projects.iter().any(|project| project.id == third));

        let label = rt
            .block_on(create_label(&pool, "新标签".to_string(), None))
            .expect("label");
        snapshot.apply_labels(rt.block_on(load_labels(&pool)).expect("labels"));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh with label");
        assert_eq!(
            format!("{:?}", snapshot.labels),
            format!("{:?}", fresh.labels)
        );
        assert!(snapshot.labels.iter().any(|row| row.id == label));

        rt.block_on(delete_project(&pool, first)).expect("delete");
        snapshot.apply_project_patch(
            rt.block_on(load_project_patch(&pool))
                .expect("patch after delete"),
        );
        let fresh = rt
            .block_on(load_snapshot(&pool))
            .expect("fresh after delete");
        assert_eq!(project_rows(&snapshot), project_rows(&fresh));
        assert_eq!(archived_rows(&snapshot), archived_rows(&fresh));
        assert_eq!(snapshot.project_index, fresh.project_index);
        assert!(!snapshot.project_index.contains_key(&first));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 主路径回归：新建 → 完成 → 删除（回收站）→ 恢复 → 彻底删除，
    /// 每一步都用首屏快照计数验收（P1-4 五条主路径中的三条）。
    #[test]
    fn workflow_create_complete_trash_restore_purge() {
        let dir = unique_dir("workflow");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("init plaintext pool");
        let id = rt
            .block_on(create_task_full(
                &pool,
                "主路径任务".to_string(),
                None,
                2,
                None,
            ))
            .expect("create task");

        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot created");
        assert_eq!(snapshot.all, 1);
        assert_eq!(snapshot.undone, 1);

        rt.block_on(complete(&pool, id)).expect("complete task");
        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot done");
        assert_eq!(snapshot.done, 1);
        assert_eq!(snapshot.undone, 0);

        rt.block_on(delete_task(&pool, id)).expect("trash task");
        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot trashed");
        assert_eq!(snapshot.all, 0);

        rt.block_on(restore_task(&pool, id)).expect("restore task");
        let snapshot = rt
            .block_on(load_snapshot(&pool))
            .expect("snapshot restored");
        assert_eq!(snapshot.all, 1);
        assert_eq!(snapshot.done, 1);

        rt.block_on(delete_task(&pool, id)).expect("re-trash task");
        rt.block_on(purge_task(&pool, id)).expect("purge task");
        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot purged");
        assert_eq!(snapshot.all, 0);

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 彻底删除的延迟提交：只删指定 id，其余墓碑保留；空列表是 no-op。
    #[test]
    fn purge_ids_only_removes_listed_trash_rows() {
        let dir = unique_dir("purge");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let create = |title: &str| {
            rt.block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: title.to_string(),
                    ..Default::default()
                },
            ))
            .expect("task")
        };
        let first = create("待彻底删除");
        let second = create("保留墓碑");
        rt.block_on(business_api::delete_todo_task(&pool, first.id))
            .expect("soft delete first");
        rt.block_on(business_api::delete_todo_task(&pool, second.id))
            .expect("soft delete second");
        assert_eq!(rt.block_on(load_trash(&pool)).expect("trash").len(), 2);

        assert_eq!(rt.block_on(purge_ids(&pool, vec![])).expect("noop"), 0);
        assert_eq!(
            rt.block_on(purge_ids(&pool, vec![first.id]))
                .expect("purge"),
            1
        );
        let left = rt.block_on(load_trash(&pool)).expect("trash after");
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, second.id);

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 设置页数据面：设置装载、同步密码、全量备份导出、附件落盘与提醒轮询。
    #[test]
    fn settings_backup_attachment_and_reminder_poll() {
        let dir = unique_dir("settings");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let task = rt
            .block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "设置面".to_string(),
                    ..Default::default()
                },
            ))
            .expect("task");

        let settings = rt
            .block_on(load_settings(&pool, &dir, "all"))
            .expect("settings");
        assert_eq!(settings.trash_retention_days, 30);
        assert!(settings.sync_config.is_none());

        // 进程内单例按目录只缓存一份，测试并行时会被其它目录驱逐；
        // 这里持有同一实例再断言内存态，避免用例间竞态。
        let crypto = sync_crypto(&dir);
        crypto.init("backup-pass").expect("sync crypto init");
        assert!(crypto.has_sync_password() && crypto.is_unlocked());
        sync_crypto_unlock(&dir, "backup-pass").expect("unlock");

        let (path, size) = rt
            .block_on(backup_export(&pool, &dir, false))
            .expect("export backup");
        assert!(std::path::Path::new(&path).exists(), "{path}");
        assert!(size > 0);
        let backups = rt.block_on(backup_list(&dir)).expect("list backups");
        assert_eq!(backups.len(), 1);

        // 附件：内容寻址落盘 + 关联行 + 卸载。
        let source = dir.join("note.txt");
        std::fs::write(&source, b"hello attachment").expect("write source");
        rt.block_on(add_attachment_from_path(
            &pool,
            &dir,
            task.id,
            "note.txt".to_string(),
            source,
        ))
        .expect("attach");
        let attachments = rt
            .block_on(orbit_core::api::asset_api::get_task_attachments(
                &pool, task.id,
            ))
            .expect("list attachments");
        assert_eq!(attachments.len(), 1);
        rt.block_on(remove_attachment(&pool, attachments[0].link_id))
            .expect("remove");

        // 提醒：过去时刻应被轮询命中并推进（一次性提醒被清理）。
        rt.block_on(create_reminder(
            &pool,
            task.id,
            chrono::Local::now().timestamp_millis() - 1_000,
        ))
        .expect("reminder");
        let poll = rt.block_on(poll_notifications(&pool)).expect("poll");
        assert_eq!(poll.reminders.len(), 1);
        assert_eq!(poll.reminders[0].title, "设置面");

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 重复任务完成/批量完成/撤销局部 patch 与整量 `load_snapshot` 逐字段等价：
    /// 完成行 + 派生下一期（子任务克隆/提醒平移）一次收敛，撤销恢复原任务并摘除下一期。
    #[test]
    fn repeat_completion_patch_matches_full_snapshot() {
        let dir = unique_dir("repeat-complete");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let due = local_today_zero() + 3 * 86_400_000;
        let check = |snap: &Snapshot, fresh: &Snapshot, step: &str| {
            assert_eq!(snap.all, fresh.all, "{step}: all");
            assert_eq!(snap.undone, fresh.undone, "{step}: undone");
            assert_eq!(snap.done, fresh.done, "{step}: done");
            assert_eq!(snap.today, fresh.today, "{step}: today");
            assert_eq!(snap.week, fresh.week, "{step}: week");
            assert_eq!(snap.favorite, fresh.favorite, "{step}: favorite");
            assert_eq!(snap.myday, fresh.myday, "{step}: myday");
            assert_eq!(snap.planned, fresh.planned, "{step}: planned");
            assert_eq!(
                snap.project_undone, fresh.project_undone,
                "{step}: project_undone"
            );
            let rows = |snapshot: &Snapshot| {
                let mut rows: Vec<(i64, String)> = snapshot
                    .tasks
                    .iter()
                    .map(|task| (task.id, format!("{task:?}")))
                    .collect();
                rows.sort();
                rows
            };
            assert_eq!(rows(snap), rows(fresh), "{step}: tasks");
            assert_eq!(
                snap.task_label_index, fresh.task_label_index,
                "{step}: task_label_index"
            );
            assert_eq!(
                format!("{:?}", snap.labels),
                format!("{:?}", fresh.labels),
                "{step}: labels"
            );
            assert_eq!(snap.label_index, fresh.label_index, "{step}: label_index");
            let reminders = |snapshot: &Snapshot| {
                let mut rows: Vec<(i64, String)> = snapshot
                    .task_reminders
                    .iter()
                    .map(|(id, rows)| (*id, format!("{rows:?}")))
                    .collect();
                rows.sort();
                rows
            };
            assert_eq!(reminders(snap), reminders(fresh), "{step}: task_reminders");
            assert_eq!(
                snap.reminder_task_ids, fresh.reminder_task_ids,
                "{step}: reminder_task_ids"
            );
            assert_eq!(
                snap.open_subtask_task_ids, fresh.open_subtask_task_ids,
                "{step}: open_subtask_task_ids"
            );
            assert_eq!(
                snap.attachment_task_ids, fresh.attachment_task_ids,
                "{step}: attachment_task_ids"
            );
            assert_eq!(
                snap.relation_task_ids, fresh.relation_task_ids,
                "{step}: relation_task_ids"
            );
            for (id, index) in &snap.task_by_id {
                assert_eq!(snap.tasks[*index].id, *id, "{step}: task_by_id index");
            }
        };

        let repeat_id = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "每周任务".to_string(),
                    due_date: Some(due),
                    repeat_mode: Some(orbit_core::api::todo_api::REPEAT_MODE_WEEKLY),
                    repeat_after: Some(1),
                    ..Default::default()
                },
            ))
            .expect("repeat task");
        let plain_id = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "普通任务".to_string(),
                    ..Default::default()
                },
            ))
            .expect("plain task");
        let label = rt
            .block_on(create_label(
                &pool,
                "标签".to_string(),
                Some("#3b82f6".to_string()),
            ))
            .expect("label");
        rt.block_on(toggle_task_label(&pool, repeat_id, label, false))
            .expect("label attach");
        rt.block_on(create_subtask(&pool, repeat_id, "子任务".to_string()))
            .expect("subtask");
        rt.block_on(create_reminder(&pool, repeat_id, due - 3_600_000))
            .expect("reminder");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");

        // 单条重复任务完成：局部 patch + upsert 新实例与整量快照等价。
        let (_, next_id) = rt
            .block_on(complete_with_next(&pool, repeat_id))
            .expect("complete repeat");
        let next_id = next_id.expect("next instance");
        let completed = rt
            .block_on(load_detail(&pool, repeat_id))
            .expect("detail done");
        let next = rt
            .block_on(load_detail(&pool, next_id))
            .expect("detail next");
        assert!(snapshot.patch_and_upsert_details(
            std::slice::from_ref(&completed),
            std::slice::from_ref(&next),
        ));
        let fresh = rt
            .block_on(load_snapshot(&pool))
            .expect("fresh after repeat");
        check(&snapshot, &fresh, "single repeat");
        assert!(!snapshot.reminder_task_ids.contains(&repeat_id));
        assert!(snapshot.reminder_task_ids.contains(&next_id));

        // 批量完成（重复 + 普通混合）：一次 patch + upsert 与整量快照等价。
        let repeat2 = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "每周任务二".to_string(),
                    due_date: Some(due),
                    repeat_mode: Some(orbit_core::api::todo_api::REPEAT_MODE_WEEKLY),
                    repeat_after: Some(1),
                    ..Default::default()
                },
            ))
            .expect("repeat2");
        snapshot = rt.block_on(load_snapshot(&pool)).expect("fresh baseline");
        let (_, next2) = rt
            .block_on(complete_with_next(&pool, repeat2))
            .expect("complete repeat2");
        let next2 = next2.expect("next2 instance");
        let (_, plain_next) = rt
            .block_on(complete_with_next(&pool, plain_id))
            .expect("complete plain");
        assert!(plain_next.is_none());
        let d_repeat2 = rt
            .block_on(load_detail(&pool, repeat2))
            .expect("detail repeat2");
        let d_plain = rt
            .block_on(load_detail(&pool, plain_id))
            .expect("detail plain");
        let d_next2 = rt
            .block_on(load_detail(&pool, next2))
            .expect("detail next2");
        assert!(snapshot.patch_and_upsert_details(
            &[d_repeat2.clone(), d_plain.clone()],
            std::slice::from_ref(&d_next2),
        ));
        let fresh = rt
            .block_on(load_snapshot(&pool))
            .expect("fresh after batch");
        check(&snapshot, &fresh, "batch repeat");

        // 撤销：恢复两个完成实例并摘除派生下一期，等价于整量快照。
        rt.block_on(restore_completion(&pool, plain_id, false, None))
            .expect("restore plain");
        rt.block_on(restore_completion(&pool, repeat2, false, None))
            .expect("restore repeat2");
        rt.block_on(business_api::delete_todo_task(&pool, next2))
            .expect("delete next2");
        let r_plain = rt
            .block_on(load_detail(&pool, plain_id))
            .expect("detail plain undone");
        let r_repeat2 = rt
            .block_on(load_detail(&pool, repeat2))
            .expect("detail repeat2 undone");
        assert!(snapshot.patch_and_remove_details(&[r_plain, r_repeat2], &[next2]));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh after undo");
        check(&snapshot, &fresh, "completion undo");
        assert!(!snapshot.task_by_id.contains_key(&next2));

        // 校验拒绝：缺详情/缺任务/重叠 id 不局部收敛（调用方回落整量 reload）。
        let mut invalid = completed.clone();
        invalid.detail = None;
        assert!(!snapshot.patch_and_upsert_details(std::slice::from_ref(&invalid), &[]));
        assert!(!snapshot.patch_and_upsert_details(&[], &[invalid]));
        assert!(!snapshot.patch_and_remove_details(std::slice::from_ref(&completed), &[repeat_id]));
        assert!(!snapshot.patch_and_remove_details(&[], &[999_999]));

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 设置实体域局部 patch 与子任务转独立任务局部收敛与整量快照等价。
    #[test]
    fn meta_patch_and_promote_subtask_match_full_snapshot() {
        let dir = unique_dir("meta-promote");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let parent = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "父任务".to_string(),
                    project_id: Some(project),
                    ..Default::default()
                },
            ))
            .expect("parent");
        rt.block_on(create_subtask(&pool, parent, "子任务甲".to_string()))
            .expect("subtask");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");

        // 设置实体域：新建标签/筛选器/模板后 meta patch 与整量快照等价。
        let label = rt
            .block_on(create_label(
                &pool,
                "标签甲".to_string(),
                Some("#3b82f6".to_string()),
            ))
            .expect("label");
        rt.block_on(create_saved_filter(
            &pool,
            "筛选甲".to_string(),
            r#"{"status":"pending"}"#.to_string(),
        ))
        .expect("filter");
        rt.block_on(create_template(
            &pool,
            "模板甲".to_string(),
            r#"{"title":"模板"}"#.to_string(),
        ))
        .expect("template");
        snapshot.apply_meta_patch(rt.block_on(load_meta_patch(&pool)).expect("meta"));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh meta");
        assert_eq!(
            format!("{:?}", snapshot.labels),
            format!("{:?}", fresh.labels)
        );
        assert_eq!(
            format!("{:?}", snapshot.templates),
            format!("{:?}", fresh.templates)
        );
        assert_eq!(
            format!("{:?}", snapshot.saved_filters),
            format!("{:?}", fresh.saved_filters)
        );
        let conditions = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .filter_conditions
                .iter()
                .map(|(id, value)| (*id, format!("{value:?}")))
                .collect();
            rows.sort();
            rows
        };
        assert_eq!(conditions(&snapshot), conditions(&fresh));
        assert!(snapshot.labels.iter().any(|row| row.id == label));
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.templates.len(), 1);
        assert_eq!(snapshot.saved_filters.len(), 1);

        // 子任务转独立任务：父任务详情 patch + 新任务详情 upsert 与整量快照等价。
        let parent_detail = rt
            .block_on(load_detail(&pool, parent))
            .expect("parent detail");
        let subtask_id = parent_detail
            .detail
            .as_ref()
            .expect("detail")
            .subtasks
            .iter()
            .find(|item| item.title == "子任务甲")
            .expect("subtask row")
            .id;
        let new_id = rt
            .block_on(promote_subtask(&pool, subtask_id))
            .expect("promote");
        let parent_after = rt
            .block_on(load_detail(&pool, parent))
            .expect("parent after");
        let created = rt.block_on(load_detail(&pool, new_id)).expect("created");
        assert!(snapshot.patch_and_upsert_details(
            std::slice::from_ref(&parent_after),
            std::slice::from_ref(&created),
        ));
        let fresh = rt.block_on(load_snapshot(&pool)).expect("fresh promote");
        assert_eq!(snapshot.all, fresh.all);
        assert_eq!(snapshot.undone, fresh.undone);
        assert_eq!(snapshot.project_undone, fresh.project_undone);
        let rows = |snap: &Snapshot| {
            let mut rows: Vec<(i64, String)> = snap
                .tasks
                .iter()
                .map(|task| (task.id, format!("{task:?}")))
                .collect();
            rows.sort();
            rows
        };
        assert_eq!(rows(&snapshot), rows(&fresh));
        assert_eq!(
            snapshot.open_subtask_task_ids, fresh.open_subtask_task_ids,
            "parent open-subtask flag clears"
        );
        assert!(snapshot.task_by_id.contains_key(&new_id));
        assert_eq!(snapshot.tasks[snapshot.task_by_id[&parent]].title, "父任务");

        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 启动首轮跳过 >5 分钟的陈旧提醒并推进数据库；到期提醒写入 notification_log。
    #[test]
    fn reminder_poll_skips_stale_first_round_and_logs_history() {
        let dir = unique_dir("notif-poll");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let task = rt
            .block_on(business_api::create_todo_task(
                &pool,
                &TodoTaskCreateInput {
                    title: "轮询任务".to_string(),
                    ..Default::default()
                },
            ))
            .expect("task");
        let now = chrono::Local::now().timestamp_millis();
        rt.block_on(create_reminder(&pool, task.id, now - 10 * 60_000))
            .expect("stale reminder");
        rt.block_on(create_reminder(&pool, task.id, now - 30_000))
            .expect("fresh reminder");
        let poll = rt
            .block_on(poll_notifications_at(&pool, now, true))
            .expect("poll");
        assert_eq!(poll.reminders.len(), 1, "首轮只通知 5 分钟内的提醒");
        assert_eq!(poll.reminders[0].title, "轮询任务");
        let log = rt.block_on(notification_list(&pool)).expect("history");
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].kind, "reminder_due");
        assert_eq!(log[0].reminder_id, Some(poll.reminders[0].id));
        let left = rt
            .block_on(orbit_core::api::todo_api::list_due_reminders(
                &pool, now, 86_400_000, 8,
            ))
            .expect("left");
        assert!(left.is_empty(), "陈旧提醒也要被推进，避免下一轮重复命中");

        ok_test_cleanup(&rt, &pool, &dir);
    }

    /// 增量计数/今日条随 patch/删除收敛：每步与全量重算逐字段一致，
    /// swap_remove 后 task_by_id 与 tasks 同步。
    #[test]
    fn incremental_counts_and_today_load_match_full_recompute() {
        let dir = unique_dir("incremental-counts");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let first = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "一".to_string(),
                    project_id: Some(project),
                    due_date: Some(local_today_zero() + 3_600_000),
                    duration_minutes: Some(60),
                    ..Default::default()
                },
            ))
            .expect("first");
        let second = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "二".to_string(),
                    ..Default::default()
                },
            ))
            .expect("second");
        let third = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "三".to_string(),
                    project_id: Some(project),
                    is_favorite: Some(1),
                    my_day_date: Some(local_today_zero()),
                    ..Default::default()
                },
            ))
            .expect("third");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let check = |snap: &Snapshot| {
            let mut expected = snap.clone();
            expected.recompute_counts();
            assert_eq!(
                (
                    snap.all,
                    snap.undone,
                    snap.done,
                    snap.today,
                    snap.week,
                    snap.favorite,
                    snap.myday,
                    snap.planned
                ),
                (
                    expected.all,
                    expected.undone,
                    expected.done,
                    expected.today,
                    expected.week,
                    expected.favorite,
                    expected.myday,
                    expected.planned
                )
            );
            assert_eq!(snap.project_undone, expected.project_undone);
            assert_eq!(snap.ungrouped_undone, expected.ungrouped_undone);
            assert_eq!(snap.today_load, expected.today_load);
            assert_eq!(snap.task_by_id.len(), snap.tasks.len());
            for (id, index) in &snap.task_by_id {
                assert_eq!(snap.tasks[*index].id, *id);
            }
        };
        check(&snapshot);

        // 完成第一条：done/undone/today_load.done_today 增量更新。
        rt.block_on(complete(&pool, first)).expect("complete");
        let detail = rt.block_on(load_detail(&pool, first)).expect("detail");
        assert!(snapshot.patch_from_detail(&detail));
        check(&snapshot);

        // 摘除第二条（swap_remove 搬末行，索引表同步）。
        rt.block_on(delete_task(&pool, second)).expect("delete");
        assert!(snapshot.remove_tasks(&[second]));
        check(&snapshot);
        assert!(!snapshot.task_by_id.contains_key(&second));

        // 取消第三条收藏与「我的一天」：favorite/myday 归零，projects 计数不变。
        rt.block_on(set_favorite(&pool, third, false))
            .expect("fav off");
        rt.block_on(set_my_day(&pool, third, false))
            .expect("myday off");
        let detail = rt.block_on(load_detail(&pool, third)).expect("detail3");
        assert!(snapshot.patch_from_detail(&detail));
        check(&snapshot);
        assert_eq!((snapshot.favorite, snapshot.myday), (0, 0));

        ok_test_cleanup(&rt, &pool, &dir);
    }

    /// 关键词倒排索引：首次查询懒构建；标题改写/删除后增量维护与全量扫描语义一致。
    #[test]
    fn search_index_lazy_build_and_local_maintenance_match_full_scan() {
        let dir = unique_dir("search-index");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let task = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "旧词标题".to_string(),
                    description: Some("旧词 描述 QP000123".to_string()),
                    ..Default::default()
                },
            ))
            .expect("task");
        let other = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "保留任务".to_string(),
                    description: Some("旧词另一条".to_string()),
                    ..Default::default()
                },
            ))
            .expect("other");
        let mut snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        assert!(snapshot.search_index.is_none(), "未搜索前不建索引");
        let hits = snapshot
            .search_matching_indices("QP000123")
            .expect("index query");
        assert_eq!(hits.len(), 1);
        assert!(snapshot.search_index.is_some());
        assert_eq!(
            snapshot
                .search_matching_indices("旧词")
                .expect("index query"),
            snapshot
                .tasks
                .iter()
                .enumerate()
                .filter(|(_, row)| {
                    crate::logic::contains_ci(&row.title, "旧词")
                        || row
                            .description
                            .as_deref()
                            .is_some_and(|text| crate::logic::contains_ci(text, "旧词"))
                })
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
        );

        // 改写标题并清空描述后局部 patch：索引按快照下标增量替换。
        let mut input = empty_task_update();
        input.title = Some("唯一新词".to_string());
        input.description = Some(None);
        rt.block_on(update_task(&pool, task, input))
            .expect("rename");
        let detail = rt.block_on(load_detail(&pool, task)).expect("detail");
        assert!(snapshot.patch_from_detail(&detail));
        assert!(
            snapshot
                .search_matching_indices("QP000123")
                .expect("query")
                .is_empty()
        );
        let hits = snapshot.search_matching_indices("唯一新词").expect("query");
        assert_eq!(hits.len(), 1);
        assert_eq!(snapshot.tasks[hits[0]].id, task);

        // 删除任务：swap_remove 下标映射同步，命中消失且不影响保留任务。
        rt.block_on(delete_task(&pool, task)).expect("delete");
        assert!(snapshot.remove_tasks(&[task]));
        assert!(
            snapshot
                .search_matching_indices("唯一新词")
                .expect("query")
                .is_empty()
        );
        assert_eq!(
            snapshot
                .search_matching_indices("旧词")
                .expect("query")
                .len(),
            1
        );
        let kept = snapshot
            .search_matching_indices("保留任务")
            .expect("query kept");
        assert_eq!(kept.len(), 1);
        assert_eq!(snapshot.tasks[kept[0]].id, other);

        ok_test_cleanup(&rt, &pool, &dir);
    }

    /// 统计页增量索引：本地详情写后 `stats_data` 增量收敛与整库重算聚合一致。
    #[test]
    fn stats_index_incremental_matches_full_aggregate_after_write() {
        let dir = unique_dir("stats-incremental");
        let rt = runtime();
        let pool = rt
            .block_on(init_pool_unencrypted(&lifecycle::db_path(&dir)))
            .expect("pool");
        let project = rt
            .block_on(create_project(&pool, "项目".to_string()))
            .expect("project");
        let first = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "已完成".to_string(),
                    project_id: Some(project),
                    done: Some(1),
                    done_at: Some(local_today_zero() + 1_000),
                    priority: Some(2),
                    ..Default::default()
                },
            ))
            .expect("first");
        let second = rt
            .block_on(create_task_input(
                &pool,
                TodoTaskCreateInput {
                    title: "待完成".to_string(),
                    project_id: Some(project),
                    priority: Some(4),
                    due_date: Some(local_today_zero() + 3_600_000),
                    ..Default::default()
                },
            ))
            .expect("second");
        let _ = first;
        let snapshot = rt.block_on(load_snapshot(&pool)).expect("snapshot");
        let (aggregate, index) = rt
            .block_on(stats_aggregate_with_index(&pool, None))
            .expect("aggregate with index");
        let mut state = crate::state::State::default();
        state.snapshot = Some(snapshot);
        state.stats_data = Some(aggregate);
        state.stats_index = Some(index);

        rt.block_on(complete(&pool, second)).expect("complete");
        let detail = rt.block_on(load_detail(&pool, second)).expect("detail");
        assert!(state.apply_detail_patch(&detail), "local patch converges");
        let fresh = rt
            .block_on(stats_aggregate(&pool, None))
            .expect("fresh aggregate");
        let cached = state.stats_data.as_ref().expect("cached aggregate");
        assert_eq!(
            serde_json::to_value(cached).expect("cached json"),
            serde_json::to_value(&fresh).expect("fresh json"),
        );
        assert!(state.stats_index.is_some(), "同日内增量索引保持可用");

        ok_test_cleanup(&rt, &pool, &dir);
    }

    fn ok_test_cleanup(rt: &tokio::runtime::Runtime, pool: &SqlitePool, dir: &Path) {
        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(dir);
    }
}
