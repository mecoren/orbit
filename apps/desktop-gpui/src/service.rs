//! 核心服务层：orbit-core 数据库生命周期 + 只读聚合。
//!
//! GPUI 的 UI 线程禁止 block_on：所有 SQL 调用都投递到进程内唯一的 tokio
//! runtime，结果再经 `Entity::update` 回到 UI 线程。与 Tauri 壳的
//! `commands/db_cmd.rs` + `business_cmd.rs` 口径一致：
//! - 主密码是否设置决定「解锁页」还是「明文库直接启动」；
//! - 数据库路径 = `<app_data_dir>/orbit.db`，主密码元数据 = `master_auth.json`；
//! - debug 构建使用 `cn.wait.orbit.dev`，release 使用 `cn.wait.orbit`；
//! - 支持默认目录下的 `data_dir_override.json` 覆盖（与桌面壳同语义）。

use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};
use orbit_core::api::business_api;
use orbit_core::cloud_sync::progress::{ProgressSender, SyncProgress};
use orbit_core::crypto::master_auth::{db_key_to_hex, unlock_master_auth};
use orbit_core::db::lifecycle;
use orbit_core::db::pool::{init_pool, init_pool_unencrypted};
use orbit_core::db::repository::sync_config_repo::SyncConfigRepo;
use orbit_core::models::business::{
    ListFilter, TodoCommentCreateInput, TodoLabel, TodoProject, TodoProjectCreateInput,
    TodoReminderCreateInput, TodoSavedFilter, TodoTaskCreateInput, TodoTaskListItem,
    TodoTaskUpdateInput, TodoTemplate,
};
use sqlx::SqlitePool;
use tokio::runtime::Runtime;

/// 应用数据目录标识（与 tauri.conf.json identifier 一致）
pub const APP_IDENTIFIER: &str = "cn.wait.orbit";
/// debug 构建隔离目录，避免开发数据污染正式库
pub const DEV_IDENTIFIER: &str = "cn.wait.orbit.dev";
pub const OVERRIDE_FILE_NAME: &str = "data_dir_override.json";

/// 生效数据目录（与 `apps/desktop-tauri/src-tauri/src/commands/data_dir.rs` 同口径）。
///
/// 截图/集成测试额外支持 `ORBIT_DATA_DIR=<绝对路径>` 直指夹具库；生产路径
/// 仍走 identifier + `data_dir_override.json`，不改变双壳共用同一数据目录的约定。
pub fn resolve_data_dir() -> PathBuf {
    // 进程内数据目录固定（env 仅在进程启动前注入，设置页每帧渲染都会调用这里）。
    // 缓存后不再每帧做 env 查找 + create_dir_all/exists 文件系统调用。
    static CACHE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    CACHE.get_or_init(resolve_data_dir_uncached).clone()
}

fn resolve_data_dir_uncached() -> PathBuf {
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

    // 覆盖文件：仅当目标存在且是目录时生效，否则静默回落默认目录。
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

/// 附件目录（与 Tauri `sync_runtime::attachments_dir` 同口径：数据目录/attachments）。
pub fn attachments_dir() -> String {
    resolve_data_dir()
        .join("attachments")
        .to_string_lossy()
        .into_owned()
}

/// 日志目录：优先 `ORBIT_LOG_DIR`（排障时可重定向），否则数据目录下的 `logs/`。
pub fn resolve_log_dir(data_dir: &Path) -> PathBuf {
    if let Some(custom) = std::env::var_os("ORBIT_LOG_DIR") {
        let custom = PathBuf::from(custom);
        if custom.is_absolute() {
            return custom;
        }
    }
    data_dir.join("logs")
}

/// 日志目录下的一个文件（体积、修改时间与绝对路径），供设置页「诊断日志」只读展示。
#[derive(Debug, Clone)]
pub struct LogFile {
    pub name: String,
    pub size: u64,
    /// 最后修改时间（Unix 毫秒；不可得为 0），与 Tauri `log_overview` 同字段。
    pub modified_ms: i64,
    pub path: PathBuf,
}

/// 清单条数上限：与 Tauri `LOG_FILE_LIMIT` 同值，轮转历史再多对排障也无意义。
const LOG_FILE_LIMIT: usize = 20;

/// 列出日志目录中的文件：只认普通文件、不跟符号链接，目录缺失时返回空表；
/// 按修改时间倒序（用户找的是「刚出问题那一轮」），最多 20 条。
pub fn list_log_files(dir: &Path) -> Vec<LogFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<LogFile> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if !metadata.is_file() {
                return None;
            }
            let modified_ms = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            Some(LogFile {
                name: entry.file_name().to_string_lossy().into_owned(),
                size: metadata.len(),
                modified_ms,
                path: entry.path(),
            })
        })
        .collect();
    files.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| b.name.cmp(&a.name))
    });
    files.truncate(LOG_FILE_LIMIT);
    files
}

/// 启动结果：已设置主密码则停在解锁页，否则直接打开明文库并装载首屏快照。
// Ready 分支内联 7 路快照（含 Vec/HashMap），与空分支体积差 200+ 字节；
// 装箱会把每次启动的构造变成两次分配，而 BootOutcome 单次构造即丢弃，
// 大 variant 反而更省——故允许该 lint。
#[allow(clippy::large_enum_variant)]
pub enum BootOutcome {
    UnlockRequired,
    Ready {
        pool: SqlitePool,
        snapshot: Snapshot,
    },
}

/// 首屏快照的任务装载上限：100k 档实测可全量渲染且内存有界
/// （列表虚拟化只画视口行，全量数据用于搜索/筛选/统计的 O(n) 单遍计算）。
pub const SNAPSHOT_TASK_LIMIT: usize = 100_000;

/// 单次本地补丁触碰的任务（old/new 为 None 表示新建/删除）。
#[derive(Clone)]
pub struct TaskLocalChange {
    pub old: Option<TodoTaskListItem>,
    pub new: Option<TodoTaskListItem>,
}

/// 首屏快照：侧栏角标 + 当前快捷视图的任务行。
#[derive(Default, Clone)]
pub struct Snapshot {
    /// 全部（未完成）总数
    pub all: i64,
    pub undone: i64,
    pub done: i64,
    pub today: i64,
    pub week: i64,
    pub favorite: i64,
    /// 「我的一天」计数（`my_day_date == my_day_zero`，含已完成；与
    /// `matches_quick_view_prepared` 同口径）。侧栏八宫格读它，O(1) 不再扫全表。
    pub my_day: i64,
    /// `my_day` 对应的本地日零点毫秒；跨日后置 [`MY_DAY_UNKNOWN`]，由
    /// [`Snapshot::quick_view_special_counts`] 回落一次全表扫描。
    pub my_day_zero: i64,
    /// 「计划内」计数（未完成且有截止日）。
    pub planned: i64,
    /// 项目树（M2 侧栏接线）。
    pub projects: Vec<TodoProject>,
    /// 已归档项目（侧栏「已归档」折叠区；`is_archived=1` 按归档时间倒序）。
    pub archived_projects: Vec<TodoProject>,
    /// 标签全集（快速添加解析 `@标签`、详情标签挂卸用）。
    pub labels: Vec<TodoLabel>,
    /// 每个项目下的未完成计数（项目 id → 数量）。
    pub project_undone: std::collections::HashMap<i64, i64>,
    /// 未分组（project_id 为空）的未完成计数。
    pub ungrouped_undone: i64,
    pub tasks: Vec<TodoTaskListItem>,
    /// 任务 id → 快照下标（后台装载时建好，UI 线程不再扫全量）。
    /// R80：i64 键走轻量 `GramHasher`（受控内部 id，非对抗输入），按 id 查找不承受 SipHash。
    pub task_by_id: std::sync::Arc<TaskIdMap>,
    /// 活跃项目 id → `projects` 下标（R82：按 id 取项目 O(1)，替代热路径线性扫描）。
    /// 装载时一次建好；本地新建项目尾插追加、替换/归档重排后重建。
    pub project_by_id: ProjectIdMap,
    /// 关键词倒排索引（title + description 二元组；派生结构，不持久化/不进同步）。
    /// 懒构建：首次非空关键词查询（含 R87 单字符一元组通道）时才构建，未使用搜索的会话零额外内存/启动成本；
    /// 已构建后本地增删改按 id 增量维护。
    search_index: std::cell::RefCell<Option<std::sync::Arc<crate::search_index::TaskSearchIndex>>>,
    /// 下一条未完成任务的截止时刻（逾期强制重算边界，后台一并算出）。
    pub next_overdue_ms: Option<i64>,
    /// 未完成任务截止时刻计数（装载时构建，本地补丁同步维护；用于 O(log N)
    /// 推进 `next_overdue_ms`，避免每次写后扫描全表）。
    due_counts: std::collections::BTreeMap<i64, usize>,
    /// 任务数超过 [`SNAPSHOT_TASK_LIMIT`]（列表/统计只覆盖前 N 条，UI 出提示条）。
    pub tasks_truncated: bool,
    /// 任务 id → 主标签 id（多标签取最小 id，与 React `kanban-group.ts`
    /// 的 label 档单归属同口径；无标签任务不出现）。
    ///
    /// 看板「按标签」分列用；来源是 core `task_labels_projection` 一次往返
    /// （不是逐任务查库），装载快照时与任务列表同批取。
    pub task_primary_label: std::collections::HashMap<i64, i64>,
    /// 节假日查表（YYYY-MM-DD → (是否放假日, 名称)）。
    ///
    /// 日历要按日展示「休/班」徽标与名称，逐格查库会让 42 格各发一次 SQL；
    /// 装载快照时一次取全量（core 内置表 + 本地缓存合并结果，数百行量级），
    /// 日历与右侧当日列表共用同一份只读映射。
    pub holidays: std::collections::HashMap<String, (bool, String)>,
    /// 任务模板全集（新建抽屉「从模板填充」与工具栏模板菜单共用）。
    pub templates: Vec<TodoTemplate>,
    /// 保存筛选器全集（侧栏筛选器组）。
    pub saved_filters: Vec<TodoSavedFilter>,
    /// 任务 → 全部标签 id（保存筛选器 label_ids 维度用；看板主标签另见
    /// `task_primary_label`）。
    pub task_label_index: std::collections::HashMap<i64, Vec<i64>>,
    /// 标签 id → 快照下标（升序；标签筛选候选集，O(标签命中数)）。
    /// 装载时与 `task_label_index` 同批构建；本地增删改/挂卸标签/`swap_remove`
    /// 搬移按差量维护，保证与 `task_label_index` 逐项等价。
    pub label_task_index: std::collections::HashMap<i64, Vec<usize>>,
    /// 项目 id → 快照下标（升序；项目视图候选集，O(项目任务数)）。
    /// 装载时与任务同批构建；本地增删改/更换项目/`swap_remove` 搬移按差量维护。
    pub project_task_index: std::collections::HashMap<i64, Vec<usize>>,
    /// 未分组（`project_id` 为空）任务的快照下标（升序；未分组视图候选集）。
    pub ungrouped_task_index: Vec<usize>,
    /// 任务 → 存活提醒（按 remind_at 升序；行内展示取「最近未来/最早过期」）。
    pub task_reminders:
        std::collections::HashMap<i64, Vec<orbit_core::api::todo_api::ProjectedReminder>>,
    /// 有提醒 / 有附件 / 有未完成子任务的任务 id 集（筛选器存在性维度）。
    pub reminder_task_ids: std::collections::HashSet<i64>,
    pub attachment_task_ids: std::collections::HashSet<i64>,
    pub open_subtask_task_ids: std::collections::HashSet<i64>,
    /// 有关联（出边）的任务 id 集：列表/表格行内关联徽标。
    pub relation_task_ids: std::collections::HashSet<i64>,
    // bounded-by-lifecycle: 本地写后由 `after_local_snapshot_change` 立即 drain；
    // 单次写批只含本次触碰的行。
    local_changes: Vec<TaskLocalChange>,
}

/// `my_day_zero` 的失效哨兵（跨日/未初始化：非法本地日零点）。
pub const MY_DAY_UNKNOWN: i64 = i64::MIN;

/// 任务 id → 快照下标映射（R80：`GramHasher` 轻量哈希，替代 SipHash）。
pub type TaskIdMap = std::collections::HashMap<
    i64,
    usize,
    std::hash::BuildHasherDefault<crate::search_index::GramHasher>,
>;

/// 活跃项目 id → `projects` 下标映射（R82：与任务同款轻量哈希）。
pub type ProjectIdMap = TaskIdMap;

impl Snapshot {
    /// 「我的一天」「计划内」两档计数（侧栏八宫格热路径）：
    /// 同日直接读装载/写路径增量维护的字段（O(1)、零分配）；跨日或未初始化时
    /// 回落 `logic::special_quick_view_counts` 单遍扫描，结果与旧口径逐项一致。
    pub fn quick_view_special_counts(&self, today_zero: i64) -> (i64, i64) {
        if self.my_day_zero == today_zero {
            (self.my_day, self.planned)
        } else {
            crate::logic::special_quick_view_counts(&self.tasks, today_zero)
        }
    }

    /// 按 id 取任务（R80：走快照 `task_by_id` 下标表 O(1)，替代热路径全表线性扫描）。
    ///
    /// 与 `tasks.iter().find(|task| task.id == id)` 逐项等价：下标表在装载与本地
    /// 增删/替换路径同步维护（`task_by_id.get` 后回 `tasks.get`，不绕过下标校验）。
    pub fn task(&self, id: i64) -> Option<&TodoTaskListItem> {
        let index = *self.task_by_id.get(&id)?;
        self.tasks.get(index)
    }

    /// 按 id 取活跃项目（R82：走快照 `project_by_id` 下标表 O(1)）。
    ///
    /// 与 `projects.iter().find(|project| project.id == id)` 逐项等价：下标表在装载与
    /// 本地新建/替换项目路径同步维护（`project_by_id.get` 后回 `projects.get` 并校验 id）。
    pub fn project(&self, id: i64) -> Option<&TodoProject> {
        let index = self.project_index(id)?;
        self.projects.get(index)
    }

    /// 按 id 取活跃项目在 `projects` 中的下标（R82：写路径移除/替换前定位，O(1)）。
    pub fn project_index(&self, id: i64) -> Option<usize> {
        let index = *self.project_by_id.get(&id)?;
        self.projects
            .get(index)
            .filter(|project| project.id == id)
            .map(|_| index)
    }

    fn push_local_change(&mut self, old: Option<TodoTaskListItem>, new: Option<TodoTaskListItem>) {
        self.local_changes.push(TaskLocalChange { old, new });
    }

    /// 取出并清空自上次收口以来的本地任务变更（供统计摘要/统计页增量消费）。
    pub fn take_local_changes(&mut self) -> Vec<TaskLocalChange> {
        std::mem::take(&mut self.local_changes)
    }

    /// 关键词倒排索引（只读借出；首次调用时懒构建并缓存）。
    pub fn search_index(&self) -> std::sync::Arc<crate::search_index::TaskSearchIndex> {
        let mut slot = self.search_index.borrow_mut();
        if slot.is_none() {
            *slot = Some(std::sync::Arc::new(
                crate::search_index::TaskSearchIndex::build(&self.tasks),
            ));
        }
        slot.clone().expect("搜索索引刚完成初始化")
    }

    /// 某标签命中的快照下标（升序；无命中返回空切片）。
    /// 标签筛选以此作为投影候选集，替代全表逐任务扫 `task_label_index`。
    pub fn label_task_indices(&self, label_id: i64) -> &[usize] {
        self.label_task_index
            .get(&label_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// 某项目直属任务的快照下标（升序；无命中返回空切片）。
    /// 项目视图以此作为投影候选集，替代全表逐任务扫 `project_id`。
    pub fn project_task_indices(&self, project_id: i64) -> &[usize] {
        self.project_task_index
            .get(&project_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// 未分组任务的快照下标（升序；未分组视图候选集）。
    pub fn ungrouped_task_indices(&self) -> &[usize] {
        &self.ungrouped_task_index
    }

    /// 维护项目反查索引：按升序插入快照下标（重复插入幂等）。
    fn project_index_insert(&mut self, project_id: Option<i64>, index: usize) {
        match project_id {
            Some(project_id) => {
                let indices = self.project_task_index.entry(project_id).or_default();
                if let Err(pos) = indices.binary_search(&index) {
                    indices.insert(pos, index);
                }
            }
            None => {
                if let Err(pos) = self.ungrouped_task_index.binary_search(&index) {
                    self.ungrouped_task_index.insert(pos, index);
                }
            }
        }
    }

    /// 维护项目反查索引：摘除快照下标；项目列表空时移除键。
    fn project_index_remove(&mut self, project_id: Option<i64>, index: usize) {
        match project_id {
            Some(project_id) => {
                let Some(indices) = self.project_task_index.get_mut(&project_id) else {
                    return;
                };
                if let Ok(pos) = indices.binary_search(&index) {
                    indices.remove(pos);
                }
                if indices.is_empty() {
                    self.project_task_index.remove(&project_id);
                }
            }
            None => {
                if let Ok(pos) = self.ungrouped_task_index.binary_search(&index) {
                    self.ungrouped_task_index.remove(pos);
                }
            }
        }
    }

    /// 维护标签反查索引：按升序插入快照下标（重复插入幂等）。
    fn label_index_insert(&mut self, label_id: i64, index: usize) {
        let indices = self.label_task_index.entry(label_id).or_default();
        if let Err(pos) = indices.binary_search(&index) {
            indices.insert(pos, index);
        }
    }

    /// 维护标签反查索引：摘除快照下标；列表空时移除标签键。
    fn label_index_remove(&mut self, label_id: i64, index: usize) {
        let Some(indices) = self.label_task_index.get_mut(&label_id) else {
            return;
        };
        if let Ok(pos) = indices.binary_search(&index) {
            indices.remove(pos);
        }
        if indices.is_empty() {
            self.label_task_index.remove(&label_id);
        }
    }

    /// 写路径乐观 patch 后重算侧栏/摘要计数。
    ///
    /// 口径与 [`load_snapshot`] 的单遍聚合一致（今天/近 7 天只算未完成且
    /// due 在界内（含逾期））；修改任一边必须同步另一边。
    pub fn recompute_counts(&mut self) {
        let today_zero = local_today_zero();
        let today_end = today_zero + 86_400_000;
        let week_end = today_end + 6 * 86_400_000;
        let (mut undone, mut done, mut today, mut week, mut favorite) =
            (0i64, 0i64, 0i64, 0i64, 0i64);
        let (mut my_day, mut planned) = (0i64, 0i64);
        let mut project_undone = std::collections::HashMap::new();
        let mut ungrouped_undone = 0i64;
        for task in &self.tasks {
            if task.my_day_date == Some(today_zero) {
                my_day += 1;
            }
            if task.done != 0 {
                done += 1;
                continue;
            }
            undone += 1;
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
        self.my_day = my_day;
        self.my_day_zero = today_zero;
        self.planned = planned;
        self.project_undone = project_undone;
        self.ungrouped_undone = ungrouped_undone;
    }

    fn adjust_counts_for_task(&mut self, task: &TodoTaskListItem, delta: i64) {
        let today_zero = local_today_zero();
        // 跨日后旧日「我的一天」计数失效：置哨兵让读取侧回落一次全表扫描，
        // 避免把昨日口径误当今日；同日写路径仍保持 O(1) 增量维护。
        let my_day_valid = self.my_day_zero == today_zero;
        if !my_day_valid {
            self.my_day_zero = MY_DAY_UNKNOWN;
        }
        let today_end = today_zero + 86_400_000;
        let week_end = today_end + 6 * 86_400_000;
        self.all += delta;
        if my_day_valid && task.my_day_date == Some(today_zero) {
            self.my_day += delta;
        }
        if task.done != 0 {
            self.done += delta;
            return;
        }
        self.undone += delta;
        if task.due_date.is_some() {
            self.planned += delta;
        }
        if task.due_date.is_some_and(|due| due < today_end) {
            self.today += delta;
        }
        if task.due_date.is_some_and(|due| due < week_end) {
            self.week += delta;
        }
        if task.is_favorite != 0 {
            self.favorite += delta;
        }
        match task.project_id {
            Some(id) => {
                let entry = self.project_undone.entry(id).or_insert(0);
                *entry += delta;
                if *entry <= 0 {
                    self.project_undone.remove(&id);
                }
            }
            None => self.ungrouped_undone += delta,
        }
    }

    /// 本地批量字段变更后重算计数与逾期边界（单次 O(N)，只用于无差量信息的
    /// 恢复/兜底路径；常规本地补丁走逐任务差量维护）。
    pub fn refresh_counts_and_boundary(&mut self, now_ms: i64) {
        self.recompute_counts();
        self.due_counts.clear();
        for task in &self.tasks {
            if task.done == 0
                && let Some(due) = task.due_date
            {
                *self.due_counts.entry(due).or_insert(0) += 1;
            }
        }
        self.advance_overdue_boundary(now_ms);
    }

    /// 维护未完成任务的截止时刻计数（`delta` = ±1）。
    fn track_due(&mut self, task: &TodoTaskListItem, delta: i64) {
        let Some(due) = task.due_date.filter(|_| task.done == 0) else {
            return;
        };
        if delta > 0 {
            *self.due_counts.entry(due).or_insert(0) += 1;
        } else if let Some(count) = self.due_counts.get_mut(&due) {
            if *count <= 1 {
                self.due_counts.remove(&due);
            } else {
                *count -= 1;
            }
        }
    }

    /// 下一条未完成任务截止时刻（严格大于 `now_ms` 的最早迫近截止）。
    ///
    /// 与 `logic::next_overdue_boundary` 全表扫描逐项等价；走 `due_counts`
    /// 有序索引 `range((Excluded(now_ms), Unbounded))` O(log N)，供跨过逾期
    /// 边界后的派生列表重算。
    pub fn next_overdue_boundary_after(&self, now_ms: i64) -> Option<i64> {
        use std::ops::Bound;
        self.due_counts
            .range((Bound::Excluded(now_ms), Bound::Unbounded))
            .next()
            .map(|(due, _)| *due)
    }

    /// 从截止时刻索引推进下一条逾期边界（跳过 ≤ now 的历史键，O(log N)）。
    pub fn advance_overdue_boundary(&mut self, now_ms: i64) {
        self.next_overdue_ms = self.next_overdue_boundary_after(now_ms);
    }

    /// 写路径本地插入一条新建任务（快速添加/复制等价路径）：
    /// 同步计数、id 下标、标签投影与提醒投影，避免整快照重拉。
    pub fn insert_task_local(
        &mut self,
        task: TodoTaskListItem,
        label_ids: &[i64],
        reminder: Option<(i64, i64)>,
        now_ms: i64,
    ) {
        self.adjust_counts_for_task(&task, 1);
        self.track_due(&task, 1);
        self.push_local_change(None, Some(task.clone()));
        if let Some(index) = self.search_index.get_mut().as_mut() {
            std::sync::Arc::make_mut(index).insert_task(&task);
        }
        let id = task.id;
        let project_id = task.project_id;
        let index = self.tasks.len();
        self.tasks.push(task);
        std::sync::Arc::make_mut(&mut self.task_by_id).insert(id, index);
        self.project_index_insert(project_id, index);
        self.advance_overdue_boundary(now_ms);
        let mut labels: Vec<i64> = label_ids.to_vec();
        labels.sort_unstable();
        labels.dedup();
        if !labels.is_empty() {
            self.task_primary_label.insert(id, labels[0]);
            for &label_id in &labels {
                self.label_index_insert(label_id, index);
            }
            self.task_label_index.insert(id, labels);
        }
        if let Some((reminder_id, remind_at)) = reminder {
            let rows = self.task_reminders.entry(id).or_default();
            rows.push(orbit_core::api::todo_api::ProjectedReminder {
                id: reminder_id,
                remind_at,
            });
            rows.sort_by_key(|row| (row.remind_at, row.id));
            self.reminder_task_ids.insert(id);
        }
    }

    /// 写路径本地删除一条任务（软删/批量删除）：O(1) `swap_remove` 摘除，
    /// 只修正被搬到删除位的最后一行下标，不再重排后缀全部下标。
    ///
    /// 本地补丁后 `tasks` 顺序不再等同 DB 装载顺序；展示顺序一律由投影排序决定。
    pub fn remove_task_local(&mut self, id: i64, now_ms: i64) -> Option<TodoTaskListItem> {
        let index = self.task_by_id.get(&id).copied()?;
        if index >= self.tasks.len() {
            return None;
        }
        let last_index = self.tasks.len() - 1;
        let removed = self.tasks.swap_remove(index);
        if let Some(search) = self.search_index.get_mut().as_mut() {
            std::sync::Arc::make_mut(search).remove_task(&removed, index);
        }
        {
            let map = std::sync::Arc::make_mut(&mut self.task_by_id);
            map.remove(&id);
            if let Some(moved) = self.tasks.get(index) {
                map.insert(moved.id, index);
            }
        }
        self.adjust_counts_for_task(&removed, -1);
        self.track_due(&removed, -1);
        self.push_local_change(Some(removed.clone()), None);
        self.project_index_remove(removed.project_id, index);
        if index != last_index
            && let Some(moved_project) = self.tasks.get(index).map(|task| task.project_id)
        {
            self.project_index_remove(moved_project, last_index);
            self.project_index_insert(moved_project, index);
        }
        self.task_primary_label.remove(&id);
        if let Some(labels) = self.task_label_index.remove(&id) {
            labels
                .into_iter()
                .for_each(|label_id| self.label_index_remove(label_id, index));
        }
        if index != last_index
            && let Some(moved_id) = self.tasks.get(index).map(|task| task.id)
            && let Some(moved_labels) = self.task_label_index.get(&moved_id).cloned()
        {
            moved_labels.into_iter().for_each(|label_id| {
                self.label_index_remove(label_id, last_index);
                self.label_index_insert(label_id, index);
            });
        }
        if self.task_reminders.remove(&id).is_some() {
            self.reminder_task_ids.remove(&id);
        }
        self.attachment_task_ids.remove(&id);
        self.open_subtask_task_ids.remove(&id);
        self.relation_task_ids.remove(&id);
        self.advance_overdue_boundary(now_ms);
        Some(removed)
    }

    /// 写路径本地挂标签（保留升序投影与最小 id 主标签口径）。
    pub fn attach_label_local(&mut self, task_id: i64, label_id: i64) {
        let Some(index) = self.task_by_id.get(&task_id).copied() else {
            return;
        };
        let mut added = false;
        {
            let labels = self.task_label_index.entry(task_id).or_default();
            if !labels.contains(&label_id) {
                labels.push(label_id);
                labels.sort_unstable();
                added = true;
            }
            if let Some(first) = labels.first() {
                self.task_primary_label.insert(task_id, *first);
            }
        }
        if added {
            self.label_index_insert(label_id, index);
        }
    }

    /// 写路径本地卸标签（空集时同时摘掉主标签与索引行）。
    pub fn detach_label_local(&mut self, task_id: i64, label_id: i64) {
        let Some(index) = self.task_by_id.get(&task_id).copied() else {
            return;
        };
        let Some(labels) = self.task_label_index.get_mut(&task_id) else {
            return;
        };
        let before = labels.len();
        labels.retain(|id| *id != label_id);
        let removed = labels.len() != before;
        let empty = labels.is_empty();
        if !empty && let Some(first) = labels.first() {
            self.task_primary_label.insert(task_id, *first);
        }
        if empty {
            self.task_label_index.remove(&task_id);
            self.task_primary_label.remove(&task_id);
        }
        if removed {
            self.label_index_remove(label_id, index);
        }
    }

    /// 本地摘除一个标签及其任务关联投影（标签删除 5 秒撤销窗内的即时隐藏）。
    /// 只动投影，不触库；撤销后由整快照 reload 恢复。
    pub fn remove_label_local(&mut self, label_id: i64) {
        self.labels.retain(|item| item.id != label_id);
        for ids in self.task_label_index.values_mut() {
            ids.retain(|id| *id != label_id);
        }
        self.task_primary_label.retain(|_, id| *id != label_id);
        self.label_task_index.remove(&label_id);
    }

    /// 写路径本地新增提醒并保持 `remind_at` 升序。
    pub fn add_reminder_local(&mut self, task_id: i64, reminder_id: i64, remind_at: i64) {
        if !self.task_by_id.contains_key(&task_id) {
            return;
        }
        let rows = self.task_reminders.entry(task_id).or_default();
        rows.push(orbit_core::api::todo_api::ProjectedReminder {
            id: reminder_id,
            remind_at,
        });
        rows.sort_by_key(|row| (row.remind_at, row.id));
        self.reminder_task_ids.insert(task_id);
    }

    /// 写路径本地新建项目（项目树尾插入，与 `load_snapshot` 顺序一致）。
    pub fn insert_project_local(&mut self, project: TodoProject) {
        if project.is_archived != 0 {
            self.archived_projects.insert(0, project);
        } else {
            let index = self.projects.len();
            let id = project.id;
            self.projects.push(project);
            self.project_by_id.insert(id, index);
        }
    }

    /// 写路径本地替换已存在任务行（完成/取消完成收敛）：保持下标与顺序，
    /// 按新旧行差量维护计数与逾期边界。
    pub fn replace_task_local(&mut self, task: TodoTaskListItem, now_ms: i64) {
        let Some(index) = self.task_by_id.get(&task.id).copied() else {
            return;
        };
        let Some(old) = self.tasks.get(index).cloned() else {
            return;
        };
        self.adjust_counts_for_task(&old, -1);
        self.adjust_counts_for_task(&task, 1);
        self.track_due(&old, -1);
        self.track_due(&task, 1);
        self.push_local_change(Some(old.clone()), Some(task.clone()));
        if let Some(search) = self.search_index.get_mut().as_mut() {
            std::sync::Arc::make_mut(search).replace_task(&old, &task, index);
        }
        if old.project_id != task.project_id {
            self.project_index_remove(old.project_id, index);
            self.project_index_insert(task.project_id, index);
        }
        self.tasks[index] = task;
        self.advance_overdue_boundary(now_ms);
    }

    /// 写路径本地清空某任务的全部提醒投影（任务完成时旧实例提醒被软删）。
    pub fn clear_reminders_local(&mut self, task_id: i64) {
        if self.task_reminders.remove(&task_id).is_some() {
            self.reminder_task_ids.remove(&task_id);
        }
    }

    /// 写路径本地标记任务存在未完成子任务（重复任务新实例克隆子任务全为未完成）。
    pub fn mark_open_subtasks_local(&mut self, task_id: i64) {
        self.open_subtask_task_ids.insert(task_id);
    }

    /// 应用一次「完成 + 派生下一期」的本地补丁（与整快照 `load_snapshot` 逐字段等价）：
    /// 本行收敛为完成态；旧实例提醒投影清空；下一期插入本行 + 平移后的提醒投影 +
    /// 子任务存在性标记。
    pub fn apply_completed_local(&mut self, completed: &CompletedTaskLocal, now_ms: i64) {
        self.replace_task_local(task_list_item(&completed.task), now_ms);
        self.clear_reminders_local(completed.task.id);
        if let Some(next) = &completed.next_instance {
            let next_id = next.task.id;
            self.insert_task_local(task_list_item(&next.task), &[], None, now_ms);
            for (reminder_id, remind_at) in &next.reminders {
                self.add_reminder_local(next_id, *reminder_id, *remind_at);
            }
            if next.has_open_subtasks {
                self.mark_open_subtasks_local(next_id);
            }
        }
    }

    /// 写路径本地替换项目（归档/恢复/编辑）：按真值排序规则插回对应列表。
    ///
    /// 活跃项目 `sort_order ASC, id ASC`；归档项目 `updated_at DESC, id DESC`。
    pub fn update_project_local(&mut self, project: TodoProject) {
        let id = project.id;
        self.projects.retain(|item| item.id != id);
        self.archived_projects.retain(|item| item.id != id);
        if project.is_archived != 0 {
            let pos = self
                .archived_projects
                .iter()
                .position(|item| {
                    item.updated_at < project.updated_at
                        || (item.updated_at == project.updated_at && item.id < project.id)
                })
                .unwrap_or(self.archived_projects.len());
            self.archived_projects.insert(pos, project);
        } else {
            let pos = self
                .projects
                .iter()
                .position(|item| {
                    item.sort_order.total_cmp(&project.sort_order).is_gt()
                        || (item.sort_order == project.sort_order && item.id > project.id)
                })
                .unwrap_or(self.projects.len());
            self.projects.insert(pos, project);
        }
        // 重排/归档切换后下标整体位移，按当前活跃项目重建索引（项目数量级小，O(P)）。
        self.project_by_id.clear();
        self.project_by_id.reserve(self.projects.len());
        for (index, item) in self.projects.iter().enumerate() {
            self.project_by_id.insert(item.id, index);
        }
    }
}

/// `TodoTask` → 列表瘦行（本地插入快照用；字段一一对应，不做额外查询）。
pub fn task_list_item(task: &orbit_core::models::business::TodoTask) -> TodoTaskListItem {
    TodoTaskListItem {
        id: task.id,
        title: task.title.clone(),
        description: task.description.clone(),
        project_id: task.project_id,
        priority: task.priority,
        status: task.status.clone(),
        done: task.done,
        done_at: task.done_at,
        due_date: task.due_date,
        start_date: task.start_date,
        repeat_mode: task.repeat_mode,
        percent_done: task.percent_done,
        position: task.position,
        is_favorite: task.is_favorite,
        my_day_date: task.my_day_date,
        duration_minutes: task.duration_minutes,
        is_deleted: task.is_deleted,
        created_at: task.created_at,
        updated_at: task.updated_at,
    }
}

/// 启动预取句柄：`main` 在 gpui 初始化前就绪数据库与首屏快照，窗口就绪后直接取结果。
pub struct Preboot {
    pub rx: tokio::sync::oneshot::Receiver<Result<BootOutcome, String>>,
}

/// 进程内核心服务：唯一 tokio runtime + 当前数据库连接池。
pub struct CoreService {
    pub runtime: Runtime,
    pub data_dir: PathBuf,
    pub pool: Option<SqlitePool>,
    /// 同步加密服务单例（Data Key 内存态跨命令存活，禁止每次临时构造）。
    sync_crypto: std::sync::OnceLock<orbit_core::sync_crypto::SyncCryptoService>,
    /// 同步引擎单例（互斥锁/取消令牌/状态缓存必须跨调用持久）。
    sync_engine: std::sync::OnceLock<orbit_core::cloud_sync::engine::SyncEngine>,
}

impl Default for CoreService {
    fn default() -> Self {
        Self::new()
    }
}

impl CoreService {
    pub fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("orbit-core")
            .build()
            .expect("创建 orbit-core tokio runtime 失败");
        Self {
            runtime,
            data_dir: resolve_data_dir(),
            pool: None,
            sync_crypto: std::sync::OnceLock::new(),
            sync_engine: std::sync::OnceLock::new(),
        }
    }

    /// 供 UI 侧投递 core 异步任务的句柄（UI 线程禁止 block_on）。
    pub fn handle(&self) -> tokio::runtime::Handle {
        self.runtime.handle().clone()
    }

    /// 启动预取：在 gpui 初始化之前就把 `boot_dir` 投到进程内 runtime，
    /// 窗口创建完成后由 `start_boot` 直接 await 结果（避免首屏数据串行等待）。
    pub fn prewarm_boot(&self) -> Preboot {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let dir = self.data_dir.clone();
        self.handle().spawn(async move {
            let result = boot_dir(dir).await;
            let _ = tx.send(result);
        });
        Preboot { rx }
    }

    /// 同步加密服务（懒初始化；Data Key 内存态在此进程内共享）。
    pub fn sync_crypto(&self) -> orbit_core::sync_crypto::SyncCryptoService {
        self.sync_crypto
            .get_or_init(|| orbit_core::sync_crypto::SyncCryptoService::new(&self.data_dir))
            .clone()
    }

    /// 同步引擎（懒初始化；需要已打开的连接池）。
    pub fn sync_engine(&self) -> Result<orbit_core::cloud_sync::engine::SyncEngine, String> {
        if let Some(engine) = self.sync_engine.get() {
            return Ok(engine.clone());
        }
        let pool = self
            .pool
            .clone()
            .ok_or_else(|| "[database] 数据库未初始化".to_string())?;
        let engine = orbit_core::api::cloud_sync_api::create_engine(
            pool,
            self.sync_crypto(),
            &self.data_dir,
            std::sync::Arc::new(UiProgressSender),
        );
        Ok(self.sync_engine.get_or_init(|| engine).clone())
    }
}

/// 同步进度广播：core `ProgressSender` 写入，设置页 150ms 轮询取走。
struct UiProgressSender;

static PROGRESS_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static PROGRESS_SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static LAST_PROGRESS: std::sync::Mutex<Option<(u64, SyncProgress)>> = std::sync::Mutex::new(None);

impl ProgressSender for UiProgressSender {
    fn send(&self, progress: SyncProgress) {
        let seq = PROGRESS_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        *LAST_PROGRESS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((seq, progress));
    }
}

/// 取走一条未消费的同步进度（设置页手动同步期间轮询）。
pub fn take_sync_progress() -> Option<SyncProgress> {
    let guard = LAST_PROGRESS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (seq, progress) = guard.as_ref()?;
    if *seq <= PROGRESS_SEEN.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    PROGRESS_SEEN.store(*seq, std::sync::atomic::Ordering::Relaxed);
    Some(progress.clone())
}

/// 装载首屏快照：7 路 overview 口径与桌面 `sidebar-counts.ts` 一致
/// （全部/未完成共用未完成数，今天与近 7 天把逾期算入）。
pub async fn load_snapshot(pool: &SqlitePool) -> Result<Snapshot, String> {
    let today_zero = local_today_zero();
    let today_end = today_zero + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;
    crate::startup_trace("snapshot_queries_start");

    // M2：一次装载全部任务（当前真实库 1200 行量级），由 UI 侧按选中态/
    // 关键词/隐藏已完成过滤并排序（React 的谓词下推在 M3 虚拟滚动窗口化时再切）。
    let task_filter = ListFilter {
        page: 1,
        // 100k 与 perf 文档的终态压测档一致：桌面端全量装载的内存上界。
        // 取上限 +1 条只为判定「是否被截断」，截断后 UI 明确提示
        //（不再静默丢数据）。
        page_size: SNAPSHOT_TASK_LIMIT as u32 + 1,
        ..Default::default()
    };
    // P28：任务主查询与辅助查询互不依赖，全部合并为一轮并发（sqlite 池多连接），
    // 不再串行 12 次往返；任务查询占用 1 条连接时其余投影在另一条连接上并行。
    let list_filter = ListFilter {
        page: 1,
        page_size: 500,
        ..Default::default()
    };
    // 任务主表走高速只读通道（池连接借原始 sqlite3 句柄 + 固定列序解码，
    // 20k 行实测 210–270ms → 60ms 级）；丢到独立任务避免同步解码阻塞
    // 同一轮 join 里的辅助查询发射。任何失败回落通用异步通道。
    let fast_pool = pool.clone();
    let fast_tasks = tokio::spawn(async move {
        business_api::list_todo_tasks_snapshot_fast(
            &fast_pool,
            SNAPSHOT_TASK_LIMIT.saturating_add(1) as u32,
        )
        .await
    });
    let tasks_future = async move {
        match fast_tasks.await {
            Ok(Ok(tasks)) => Ok(tasks),
            Ok(Err(error)) => {
                log::warn!(target: "orbit::snapshot", "snapshot fast path failed: {error}");
                business_api::list_todo_tasks_with_description(pool, &task_filter).await
            }
            Err(error) => {
                log::warn!(target: "orbit::snapshot", "snapshot fast task join failed: {error}");
                business_api::list_todo_tasks_with_description(pool, &task_filter).await
            }
        }
    };
    let (
        tasks_result,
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
        tasks_future,
        business_api::list_todo_projects(pool, &list_filter),
        business_api::list_archived_todo_projects(pool),
        business_api::list_todo_labels(pool, &list_filter),
        orbit_core::api::template_api::list_templates(pool),
        orbit_core::api::holiday_api::list_holidays(pool),
        orbit_core::api::todo_api::task_labels_projection(pool),
        orbit_core::api::saved_filter_api::list_saved_filters(pool),
        orbit_core::api::todo_api::task_reminders_projection(pool),
        orbit_core::api::todo_api::task_attachment_flags(pool),
        orbit_core::api::todo_api::task_open_subtask_flags(pool),
        orbit_core::api::todo_api::task_dependency_flags(pool),
    );
    let mut tasks = tasks_result.map_err(|e| e.to_string())?;
    crate::startup_trace("snapshot_queries_done");
    let tasks_truncated = tasks.len() > SNAPSHOT_TASK_LIMIT;
    if tasks_truncated {
        tasks.truncate(SNAPSHOT_TASK_LIMIT);
    }

    // 侧栏计数与 vitals 总数：从已装载任务单遍聚合，替代旧版 5 路
    // `todo_task_overview`（每路 1 次 COUNT + 5 份重复的按项目 GROUP BY）。
    // 口径与 core `task_overview` 一致：默认过滤已排除归档项目任务；
    // 今天/近 7 天只算未完成且 due 在界内（含逾期）。
    let mut undone: i64 = 0;
    let mut done: i64 = 0;
    let mut today: i64 = 0;
    let mut week: i64 = 0;
    let mut favorite: i64 = 0;
    let (mut my_day, mut planned) = (0i64, 0i64);
    let mut project_undone = std::collections::HashMap::new();
    let mut ungrouped_undone: i64 = 0;
    let now_ms = chrono::Local::now().timestamp_millis();
    // 单遍同时产出计数、id 索引与逾期边界，避免启动/重载各再扫一遍 100k 任务。
    let mut task_by_id = TaskIdMap::with_capacity_and_hasher(tasks.len(), Default::default());
    let mut due_counts: std::collections::BTreeMap<i64, usize> = std::collections::BTreeMap::new();
    for (index, task) in tasks.iter().enumerate() {
        task_by_id.insert(task.id, index);
        if task.my_day_date == Some(today_zero) {
            my_day += 1;
        }
        if task.done != 0 {
            done += 1;
            continue;
        }
        undone += 1;
        if task.due_date.is_some() {
            planned += 1;
        }
        if let Some(due) = task.due_date {
            *due_counts.entry(due).or_insert(0) += 1;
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
    let all = undone + done;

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
    // 标签归属投影：看板「按标签」分列要每个任务的主标签；core 已按
    // 最小 label id 升序输出分组，这里只取每组第一条（= 最小 id）。
    let mut task_label_index: std::collections::HashMap<i64, Vec<i64>> =
        std::collections::HashMap::new();
    let task_primary_label = label_groups
        .map(|groups| {
            groups
                .into_iter()
                .filter_map(|group| {
                    // 只保留仍在快照任务集内的投影（软删任务的悬挂标签行不进快照）。
                    if !task_by_id.contains_key(&group.task_id) {
                        return None;
                    }
                    task_label_index.insert(
                        group.task_id,
                        group.labels.iter().map(|chip| chip.id).collect(),
                    );
                    group.labels.first().map(|chip| (group.task_id, chip.id))
                })
                .collect()
        })
        .unwrap_or_default();
    let saved_filters = saved_filters.unwrap_or_default();
    let mut label_task_index: std::collections::HashMap<i64, Vec<usize>> =
        std::collections::HashMap::new();
    for (index, task) in tasks.iter().enumerate() {
        if let Some(label_ids) = task_label_index.get(&task.id) {
            for &label_id in label_ids {
                label_task_index.entry(label_id).or_default().push(index);
            }
        }
    }
    let mut project_task_index: std::collections::HashMap<i64, Vec<usize>> =
        std::collections::HashMap::new();
    let mut ungrouped_task_index: Vec<usize> = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        match task.project_id {
            Some(project_id) => project_task_index
                .entry(project_id)
                .or_default()
                .push(index),
            None => ungrouped_task_index.push(index),
        }
    }
    let task_reminders: std::collections::HashMap<
        i64,
        Vec<orbit_core::api::todo_api::ProjectedReminder>,
    > = reminder_rows
        .map(|rows| {
            rows.into_iter()
                .filter(|group| task_by_id.contains_key(&group.task_id))
                .map(|group| (group.task_id, group.reminders))
                .collect()
        })
        .unwrap_or_default();
    let reminder_task_ids = task_reminders.keys().copied().collect();
    let attachment_task_ids = attachment_rows
        .map(|rows| {
            rows.into_iter()
                .filter(|row| task_by_id.contains_key(&row.task_id))
                .map(|row| row.task_id)
                .collect()
        })
        .unwrap_or_default();
    let open_subtask_task_ids = open_subtask_rows
        .map(|rows| {
            rows.into_iter()
                .filter(|row| task_by_id.contains_key(&row.task_id))
                .map(|row| row.task_id)
                .collect()
        })
        .unwrap_or_default();
    let relation_task_ids = relation_rows
        .map(|rows| {
            rows.into_iter()
                .filter(|row| row.relation_count > 0 && task_by_id.contains_key(&row.task_id))
                .map(|row| row.task_id)
                .collect()
        })
        .unwrap_or_default();

    use std::ops::Bound;
    let next_overdue_ms = due_counts
        .range((Bound::Excluded(now_ms), Bound::Unbounded))
        .next()
        .map(|(due, _)| *due);
    let task_by_id = std::sync::Arc::new(task_by_id);
    let mut project_by_id =
        ProjectIdMap::with_capacity_and_hasher(projects.len(), Default::default());
    for (index, project) in projects.iter().enumerate() {
        project_by_id.insert(project.id, index);
    }
    crate::startup_trace("snapshot_post_done");
    Ok(Snapshot {
        // 「全部任务」= 未完成 + 已完成。只算未完成会让完成率算出
        // 118%（done/undone），状态栏「X 个任务」也等于未完成数。
        all,
        undone,
        done,
        today,
        week,
        favorite,
        my_day,
        my_day_zero: today_zero,
        planned,
        projects,
        archived_projects,
        labels,
        project_undone,
        ungrouped_undone,
        tasks,
        task_by_id,
        project_by_id,
        search_index: std::cell::RefCell::new(None),
        next_overdue_ms,
        due_counts,
        tasks_truncated,
        task_primary_label,
        holidays,
        templates,
        saved_filters,
        task_label_index,
        label_task_index,
        project_task_index,
        ungrouped_task_index,
        task_reminders,
        reminder_task_ids,
        attachment_task_ids,
        open_subtask_task_ids,
        relation_task_ids,
        local_changes: Vec::new(),
    })
}

/// 重复任务派生下一期的本地补丁载荷。
pub struct NextInstanceLocal {
    pub task: orbit_core::models::business::TodoTask,
    /// 新实例的存活提醒（core 完成引擎按 delta 平移克隆，升序）。
    pub reminders: Vec<(i64, i64)>,
    /// 新实例克隆的子任务（全部未完成）是否存在。
    pub has_open_subtasks: bool,
}

/// 完成任务的本地补丁载荷：完成行 + 可选派生下一期（不再整快照重载）。
pub struct CompletedTaskLocal {
    pub task: orbit_core::models::business::TodoTask,
    pub next_instance: Option<NextInstanceLocal>,
}

/// 完成任务并返回本地补丁载荷（`next_instance` 含新实例提醒/子任务投影）。
pub async fn complete_task(pool: &SqlitePool, id: i64) -> Result<CompletedTaskLocal, String> {
    let result = orbit_core::api::todo_api::complete_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())?;
    let Some(next) = result.next_instance else {
        return Ok(CompletedTaskLocal {
            task: result.task,
            next_instance: None,
        });
    };
    // bounded-by-data: 按新实例 task_id 取克隆提醒/子任务（个位数/十行级）
    let reminders: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT id, remind_at FROM todo_reminders \
         WHERE task_id = ? AND is_deleted = 0 ORDER BY remind_at ASC, id ASC",
    )
    .bind(next.id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let subtask_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0",
    )
    .bind(next.id)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(CompletedTaskLocal {
        task: result.task,
        next_instance: Some(NextInstanceLocal {
            task: next,
            reminders,
            has_open_subtasks: subtask_count > 0,
        }),
    })
}

pub async fn uncomplete_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        status: Some("pending".to_string()),
        done: Some(0),
        done_at: Some(None),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 更新输入的「全空」基底：`TodoTaskUpdateInput` 没有 Default 实现，
/// 由这里集中维护字段清单（core 增字段时编译失败，强制同步）。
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

/// 收藏/取消收藏（React 行尾星标）。
pub async fn set_favorite(pool: &SqlitePool, id: i64, favorite: bool) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        is_favorite: Some(if favorite { 1 } else { 0 }),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 快速添加：仅标题 + 可选项目/截止/优先级（自然语言解析在 M3 接）。
pub async fn create_task(
    pool: &SqlitePool,
    title: String,
    project_id: Option<i64>,
    due_date: Option<i64>,
    priority: Option<i32>,
) -> Result<(), String> {
    let input = TodoTaskCreateInput {
        title,
        project_id,
        due_date,
        priority,
        ..Default::default()
    };
    business_api::create_todo_task(pool, &input)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// 快速添加解析后的完整创建（支持开始时间/时长/重复规则）。
// 八个字段就是待办本身的创建面（标题 + 归属/日期/优先级/时长/重复），
// 拆成结构体只会把同一份组装逻辑推给每个调用点，收益为负。
#[allow(clippy::too_many_arguments)]
pub async fn create_task_full(
    pool: &SqlitePool,
    title: String,
    project_id: Option<i64>,
    due_date: Option<i64>,
    start_date: Option<i64>,
    priority: Option<i32>,
    duration_minutes: Option<i64>,
    repeat: Option<(i32, i32, i32)>,
    my_day_date: Option<i64>,
    favorite: bool,
) -> Result<orbit_core::models::business::TodoTask, String> {
    let input = TodoTaskCreateInput {
        title,
        project_id,
        due_date,
        start_date,
        priority,
        duration_minutes,
        repeat_mode: repeat.map(|(mode, _, _)| mode),
        repeat_after: repeat.map(|(_, after, _)| after as i64),
        repeat_weekdays: repeat.map(|(_, _, weekdays)| weekdays),
        my_day_date,
        is_favorite: favorite.then_some(1),
        ..Default::default()
    };
    business_api::create_todo_task(pool, &input)
        .await
        .map_err(|e| e.to_string())
}

/// 新建任务后挂标签（快速添加 `@标签` 用）。
pub async fn attach_label(pool: &SqlitePool, task_id: i64, label_id: i64) -> Result<(), String> {
    business_api::create_todo_task_label(
        pool,
        &orbit_core::models::business::TodoTaskLabelCreateInput { task_id, label_id },
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// 右键「修改标签」：`linked` 为当前是否已挂——已挂则软删关联行，否则新建。
pub async fn toggle_task_label(
    pool: &SqlitePool,
    task_id: i64,
    label_id: i64,
    linked: bool,
) -> Result<(), String> {
    if !linked {
        return attach_label(pool, task_id, label_id).await;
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

/// 复制任务（右键「复制任务」）：字段与子任务由 core 克隆，完成态重置。
/// 返回（新任务, 是否存在克隆子任务——克隆子任务一律重置为未完成）。
pub async fn duplicate_task(
    pool: &SqlitePool,
    id: i64,
) -> Result<(orbit_core::models::business::TodoTask, bool), String> {
    let task = orbit_core::api::todo_api::duplicate_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())?;
    // bounded-by-data: 单任务子任务数（十行级）
    let subtask_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0",
    )
    .bind(task.id)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok((task, subtask_count > 0))
}

/// 列表拖拽落位并返回落库后的任务（本地补丁用：position 与 updated_at 同步）。
pub async fn update_task_position(
    pool: &SqlitePool,
    id: i64,
    position: f64,
) -> Result<orbit_core::models::business::TodoTask, String> {
    orbit_core::api::todo_api::update_todo_task_position(pool, id, position)
        .await
        .map_err(|e| e.to_string())?;
    business_api::get_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 给任务设置一条一次性提醒（右键「设置提醒」）。
pub async fn create_reminder(
    pool: &SqlitePool,
    task_id: i64,
    remind_at: i64,
) -> Result<i64, String> {
    business_api::create_todo_reminder(
        pool,
        &TodoReminderCreateInput {
            task_id,
            remind_at,
            is_constant: 0,
            constant_interval_ms: 300_000,
        },
    )
    .await
    .map(|row| row.id)
    .map_err(|e| e.to_string())
}

/// 站内提醒「推迟」：删旧建新，沿用原持续提醒属性。
pub async fn snooze_reminder(
    pool: &SqlitePool,
    id: i64,
    input: TodoReminderCreateInput,
) -> Result<i64, String> {
    // 旧行可能已被续排/完成清理删除；删除失败不阻断推迟新建（Tauri 同口径）。
    let _ = business_api::delete_todo_reminder(pool, id).await;
    business_api::create_todo_reminder(pool, &input)
        .await
        .map(|row| row.id)
        .map_err(|e| e.to_string())
}

/// 站内提醒「完成」：复用 core 完成实例（重复任务续排同样下沉）。
pub async fn complete_reminder_task(pool: &SqlitePool, task_id: i64) -> Result<(), String> {
    orbit_core::api::todo_api::complete_todo_task(pool, task_id)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 给任务追加一条评论（右键「添加评论」）。
pub async fn create_comment(
    pool: &SqlitePool,
    task_id: i64,
    content: String,
) -> Result<(), String> {
    business_api::create_todo_comment(pool, &TodoCommentCreateInput { task_id, content })
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 软删任务（右键菜单「删除任务」；壳层另有 5 秒撤销条，撤销走恢复路径）。
pub async fn delete_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_task(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 把任务放进「我的一天」（右键菜单）。
pub async fn set_my_day(pool: &SqlitePool, id: i64, day_zero: i64) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            my_day_date: Some(Some(day_zero)),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 清除任务截止日期（右键菜单）。
pub async fn clear_due_date(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::update_todo_task(
        pool,
        id,
        &TodoTaskUpdateInput {
            due_date: Some(None),
            ..empty_task_update()
        },
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// 侧栏内联新建项目（默认色按现有项目数在 10 色预设中轮换，Tauri 同口径）。
pub async fn create_project(pool: &SqlitePool, title: String) -> Result<TodoProject, String> {
    // 新项目落在树尾：sort_order = 当前最大 + 1（与 Tauri 侧「树尾插入」同口径）。
    let next: f64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(sort_order), 0) FROM todo_projects WHERE is_deleted = 0",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    let existing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_projects WHERE is_deleted = 0 AND is_archived = 0",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    let input = TodoProjectCreateInput {
        title,
        description: None,
        hex_color: Some(crate::logic::default_project_color(existing.max(0) as usize).to_string()),
        sort_order: Some(next + 1.),
        parent_uuid: None,
    };
    business_api::create_todo_project(pool, &input)
        .await
        .map_err(|e| e.to_string())
}

/// 项目改名 / 改色 / 归档（侧栏右键菜单用；未传的字段一律不动）。
pub async fn update_project(
    pool: &SqlitePool,
    id: i64,
    title: Option<String>,
    hex_color: Option<String>,
    is_archived: Option<i32>,
) -> Result<TodoProject, String> {
    let input = orbit_core::models::business::TodoProjectUpdateInput {
        title,
        description: None,
        hex_color,
        sort_order: None,
        is_archived,
        parent_uuid: None,
        review_interval_days: None,
        review_last_at: None,
        review_snooze_until: None,
    };
    business_api::update_todo_project(pool, id, &input)
        .await
        .map_err(|e| e.to_string())
}

/// 编辑项目（名称/颜色/上级 + 回顾节奏）并返回落库后的项目（本地补丁用）。
pub async fn edit_project(
    pool: &SqlitePool,
    id: i64,
    title: String,
    hex_color: String,
    parent_uuid: Option<String>,
    review_days: i64,
) -> Result<TodoProject, String> {
    let input = orbit_core::models::business::TodoProjectUpdateInput {
        title: Some(title),
        hex_color: Some(hex_color),
        parent_uuid: Some(parent_uuid),
        ..Default::default()
    };
    business_api::update_todo_project(pool, id, &input)
        .await
        .map_err(|error| error.to_string())?;
    orbit_core::api::project_review_api::set_project_review_interval(
        pool,
        id,
        (review_days > 0).then_some(review_days),
    )
    .await
    .map_err(|error| error.to_string())
}

/// 项目拖拽落库：写 `sort_order` 与（可选）`parent_uuid`；其余字段不动。
///
/// 拖拽一次会对全量项目逐项调用（Tauri 同口径：重排后全序编号），
/// 调用方在同一个 runtime 任务里顺序执行，完成后统一 reload。
pub async fn update_project_layout(
    pool: &SqlitePool,
    id: i64,
    sort_order: Option<f64>,
    parent_uuid: Option<Option<String>>,
) -> Result<(), String> {
    // 纯排序更新（拖拽重排、不改父级）走 core 专用排序 API，与 Tauri 同口径。
    if parent_uuid.is_none()
        && let Some(sort_order) = sort_order
    {
        return orbit_core::api::todo_api::update_todo_project_sort_order(pool, id, sort_order)
            .await
            .map_err(|e| e.to_string());
    }
    let input = orbit_core::models::business::TodoProjectUpdateInput {
        title: None,
        description: None,
        hex_color: None,
        sort_order,
        is_archived: None,
        parent_uuid,
        review_interval_days: None,
        review_last_at: None,
        review_snooze_until: None,
    };
    business_api::update_todo_project(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 删除项目（软删进回收站）。
pub async fn delete_project(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_project(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 删除标签（core 软删；A9 延迟提交路径用）。
pub async fn delete_label(pool: &SqlitePool, id: i64) -> Result<(), String> {
    business_api::delete_todo_label(pool, id)
        .await
        .map_err(|e| e.to_string())
}

/// 项目下未完成任务数（删除保护：有未完成任务时拒绝删除）。
pub async fn project_undone_count(pool: &SqlitePool, id: i64) -> Result<i64, String> {
    let filter = ListFilter {
        project_ids: Some(vec![id]),
        done: Some(false),
        page: 1,
        page_size: 1,
        ..Default::default()
    };
    business_api::todo_task_overview(pool, &filter)
        .await
        .map(|overview| overview.total)
        .map_err(|e| e.to_string())
}

/// 改任务所属项目（分诊「指派项目」用；`None` = 移回未分组）。
pub async fn set_task_project(
    pool: &SqlitePool,
    id: i64,
    project_id: Option<i64>,
) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        project_id: Some(project_id),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 改任务优先级（分诊「优先级」循环用）。
pub async fn set_task_priority(pool: &SqlitePool, id: i64, priority: i32) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        priority: Some(priority),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 改任务截止日期（分诊「定今天」用；`None` = 清除截止）。
pub async fn set_task_due(pool: &SqlitePool, id: i64, due_date: Option<i64>) -> Result<(), String> {
    let input = TodoTaskUpdateInput {
        due_date: Some(due_date),
        ..empty_task_update()
    };
    business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 本地时区「今天零点」毫秒时间戳（与前端 `todayZero` 同口径）。
///
/// 250ms 线程本地缓存：投影重建/行渲染热路径会反复取今天零点，chrono 本地时区
/// 换算在 Windows 是微秒级热点；缓存到「当日最后 500ms」提前失效，跨午夜精确重算。
pub fn local_today_zero() -> i64 {
    use std::cell::Cell;
    thread_local! {
        // bounded: 单槽标量缓存（仅当前线程最近一次今天零点），进程生命周期恒定 2×i64。
        static TODAY_ZERO_CACHE: Cell<Option<(i64, i64)>> = const { Cell::new(None) };
    }
    let now = crate::date_utils::now_ms();
    if let Some((computed_at, zero)) = TODAY_ZERO_CACHE.with(Cell::get)
        && now >= computed_at
        && now - computed_at < 250
        && now < zero + 86_400_000 - 500
    {
        return zero;
    }
    let now_dt = Local
        .timestamp_millis_opt(now)
        .single()
        .unwrap_or_else(Local::now);
    let midnight = now_dt.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    let zero = Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now - now % 86_400_000);
    TODAY_ZERO_CACHE.with(|slot| slot.set(Some((now, zero))));
    zero
}

/// 启动任务（独立函数：需要 `'static` 才能投递到 tokio runtime）。
pub async fn boot_dir(dir: PathBuf) -> Result<BootOutcome, String> {
    // 设备标识必须在任何写路径/云同步之前就绪（对齐 React 壳 db_set_device_id）。
    crate::startup_trace("boot_enter");
    let device_id = crate::settings::ensure_device_id();
    let _ = orbit_core::context::set_device_id(device_id);
    let db_path = lifecycle::db_path(&dir);
    if lifecycle::has_master_auth(&dir) {
        return Ok(BootOutcome::UnlockRequired);
    }
    let pool = init_pool_unencrypted(&db_path)
        .await
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    crate::startup_trace("db_pool_ready");
    let snapshot = load_snapshot(&pool)
        .await
        .map_err(|e| format!("首屏数据加载失败：{e}"))?;
    crate::startup_trace("snapshot_ready");
    Ok(BootOutcome::Ready { pool, snapshot })
}

/// 解锁任务（独立函数：需要 `'static` 才能投递到 tokio runtime）。
pub async fn unlock_dir(dir: PathBuf, password: String) -> Result<(SqlitePool, Snapshot), String> {
    let device_id = crate::settings::ensure_device_id();
    let _ = orbit_core::context::set_device_id(device_id);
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
    Ok((pool, snapshot))
}

/// 回收站：读取已软删任务（deleted_at 降序）。
pub async fn load_trash(
    pool: &SqlitePool,
) -> Result<Vec<orbit_core::models::business::TodoTask>, String> {
    orbit_core::api::trash_api::list_trashed_tasks(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 回收站元数据（保留档位 + 上次清理时间，设置页与调度共用同一 core 入口）。
pub async fn trash_meta(
    pool: &SqlitePool,
) -> Result<orbit_core::api::trash_api::TrashMeta, String> {
    orbit_core::api::trash_api::trash_meta(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 回收站保留天数（0 = 永久）。
pub async fn trash_retention_days(pool: &SqlitePool) -> Result<i64, String> {
    trash_meta(pool).await.map(|meta| meta.retention_days)
}

/// 设置回收站保留天数（仅接受 0/7/30/90，core 侧强校验）。
pub async fn set_trash_retention_days(pool: &SqlitePool, days: i64) -> Result<(), String> {
    orbit_core::api::trash_api::set_trash_retention_days(pool, days)
        .await
        .map_err(|error| error.to_string())
}

/// 每日摘要偏好（开关 + 本地时刻）。
pub async fn digest_prefs(
    pool: &SqlitePool,
) -> Result<orbit_core::api::digest_api::DigestPrefs, String> {
    orbit_core::api::digest_api::digest_prefs(pool)
        .await
        .map_err(|error| error.to_string())
}

/// 保存每日摘要偏好（开关与时刻一次性落库）。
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

/// 新建任务模板（payload 白名单由 core 校验）。
pub async fn create_template(
    pool: &SqlitePool,
    name: String,
    payload: String,
) -> Result<orbit_core::models::business::TodoTemplate, String> {
    orbit_core::api::template_api::create_template(
        pool,
        &orbit_core::models::business::TodoTemplateCreateInput {
            name,
            payload,
            sort_order: None,
        },
    )
    .await
    .map_err(|error| error.to_string())
}

/// 更新任务模板。
pub async fn update_template(
    pool: &SqlitePool,
    id: i64,
    name: String,
    payload: String,
) -> Result<orbit_core::models::business::TodoTemplate, String> {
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
    .map_err(|error| error.to_string())
}

/// 从回收站恢复一条任务。
pub async fn restore_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::restore_todo_task(pool, id)
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// 彻底删除一条回收站任务（物理删除）。
pub async fn purge_task(pool: &SqlitePool, id: i64) -> Result<(), String> {
    orbit_core::api::trash_api::purge_todo_task(pool, id)
        .await
        .map_err(|error| error.to_string())
}

/// 清空回收站（受云同步墓碑守卫约束）。
pub async fn purge_all_tasks(pool: &SqlitePool) -> Result<u64, String> {
    orbit_core::api::trash_api::purge_all_trashed_tasks(pool)
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::api::business_api;
    use orbit_core::crypto::master_auth::{db_key_to_hex, init_master_auth};
    use orbit_core::db::lifecycle;
    use orbit_core::models::business::TodoTaskCreateInput;

    fn unique_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orbit-gpui-test-{tag}-{}", std::process::id()));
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

    fn sample_task() -> TodoTaskCreateInput {
        TodoTaskCreateInput {
            title: "GPUI M1 测试任务".to_string(),
            priority: Some(2),
            ..Default::default()
        }
    }

    /// 明文库：启动直接 Ready，快照计数 = 库内未完成任务数。
    #[test]
    fn plaintext_boot_loads_snapshot() {
        let dir = unique_dir("plain");
        let rt = runtime();
        let db = lifecycle::db_path(&dir);
        let pool = rt
            .block_on(init_pool_unencrypted(&db))
            .expect("init plaintext pool");
        rt.block_on(business_api::create_todo_task(&pool, &sample_task()))
            .expect("seed task");
        rt.block_on(pool.close());

        match rt.block_on(boot_dir(dir.clone())).expect("boot") {
            BootOutcome::Ready { pool, snapshot } => {
                assert_eq!(snapshot.all, 1, "未完成任务数");
                assert_eq!(snapshot.undone, 1);
                assert_eq!(snapshot.tasks.len(), 1);
                assert_eq!(snapshot.tasks[0].title, "GPUI M1 测试任务");
                rt.block_on(pool.close());
            }
            BootOutcome::UnlockRequired => panic!("明文库不应要求解锁"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 加密库：设置主密码 → 启动停在解锁页 → 错误密码报错 → 正确密码可读。
    #[test]
    fn encrypted_boot_requires_unlock_then_unlocks() {
        let dir = unique_dir("locked");
        let rt = runtime();
        let (meta, db_key) = init_master_auth("correct horse").expect("init master auth");
        lifecycle::save_master_auth(&dir, &meta).expect("save meta");
        let pragma = format!("x'{}'", db_key_to_hex(&db_key));
        let db = lifecycle::db_path(&dir);
        let pool = rt
            .block_on(init_pool(&db, Some(&pragma)))
            .expect("init encrypted pool");
        rt.block_on(business_api::create_todo_task(&pool, &sample_task()))
            .expect("seed task");
        rt.block_on(pool.close());

        match rt.block_on(boot_dir(dir.clone())).expect("boot") {
            BootOutcome::UnlockRequired => {}
            BootOutcome::Ready { pool, .. } => {
                rt.block_on(pool.close());
                panic!("加密库不应直接 Ready");
            }
        }
        assert!(
            rt.block_on(unlock_dir(dir.clone(), "wrong".to_string()))
                .is_err(),
            "错误密码必须失败"
        );
        let (pool, snapshot) = rt
            .block_on(unlock_dir(dir.clone(), "correct horse".to_string()))
            .expect("unlock");
        assert_eq!(snapshot.all, 1);
        assert_eq!(snapshot.tasks.len(), 1);
        rt.block_on(pool.close());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 部分字段更新（JSON patch 语义）：只写传入的键，`null` 表示清空该字段。
pub async fn update_task_patch(
    pool: &SqlitePool,
    id: i64,
    patch: serde_json::Value,
) -> Result<(), String> {
    use orbit_core::models::business::TodoTaskUpdateInput;
    let input: TodoTaskUpdateInput =
        serde_json::from_value(patch).map_err(|error| format!("更新参数无效：{error}"))?;
    orbit_core::api::business_api::update_todo_task(pool, id, &input)
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

// ═════════════════════════ 同步 / 备份 / 安全（设置页数据面） ═════════════════════════
//
// 全部转调 orbit-core；GPUI 壳只负责把参数搬进搬出。与 Tauri 壳的差异：
// 同步配置只落 DB（`sync_configs`），不写 CEK 加密文件（桌面钥匙串在本壳
// 不作为必需依赖，DB 是双端同源真值）。

use orbit_core::models::sync_config::{SyncConfigRecord, SyncConfigSaveInput};

/// 读取激活同步配置（未配置返回 None）。
pub async fn sync_config_record(pool: &SqlitePool) -> Result<Option<SyncConfigRecord>, String> {
    SyncConfigRepo::new(pool.clone())
        .get_active_config()
        .await
        .map_err(|error| format!("[database] 读取同步配置失败：{error}"))
}

/// 保存同步配置（激活互斥由仓储层保证；密码留空沿用已存凭据）。
pub async fn save_sync_config(
    pool: &SqlitePool,
    mut input: SyncConfigSaveInput,
) -> Result<SyncConfigRecord, String> {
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

/// 同步加密状态：(已设置密码, 已解锁)。
pub fn sync_crypto_status(svc: &orbit_core::sync_crypto::SyncCryptoService) -> (bool, bool) {
    (svc.has_sync_password(), svc.is_unlocked())
}

/// 首次设置同步密码（生成 Data Key 并持久化 meta；成功即解锁）。
pub fn sync_crypto_init(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    password: &str,
) -> Result<(), String> {
    svc.init(password)
        .map(|_| ())
        .map_err(|error| format!("[sync_crypto] {error}"))
}

/// 解锁同步加密（验证密码并把 Data Key 载入内存）。
pub fn sync_crypto_unlock(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    password: &str,
) -> Result<(), String> {
    svc.unlock(password)
        .map(|_| ())
        .map_err(|error| format!("[sync_crypto] {error}"))
}

/// 当前同步密钥方案版本（`None` = 未设置；`Some("v1"/"v2")`）。
///
/// 恢复页用它决定是否显示「升级到 v2」入口：v1 存量设备的 Data Key 是随机的，
/// 换机必须靠密钥包分发；v2 同密码即同 Key，升级后此类不一致从根源消失。
pub fn sync_crypto_meta_version(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
) -> Result<Option<String>, String> {
    svc.meta_version()
        .map_err(|error| format!("[sync_crypto] {error}"))
}

/// 导出同步加密元数据包（JSON 文本）。
///
/// 内容 = `sync_crypto_meta.json`（salt / 包装后的 Data Key / nonce / 迭代次数），
/// **不含明文密码**；换机或忘记云端密码时由用户在恢复页导入。默认文件名与
/// Tauri 版同口径：`orbit-crypto-bundle-YYYY-MM-DD.json`。
pub fn sync_export_bundle_json(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
) -> Result<String, String> {
    let meta = svc
        .export_crypto_bundle()
        .map_err(|error| format!("[sync_crypto] {error}"))?;
    serde_json::to_string_pretty(&meta)
        .map_err(|error| format!("[sync_crypto] 序列化密钥包失败：{error}"))
}

/// 导入同步加密元数据包并解锁。
///
/// 本地已存在不同元数据时 core 返回 `LocalMetaExists`；本函数把该分支翻译成
/// `[local_meta_exists]` 前缀，UI 据此弹二次确认后用 `force = true` 重试。
pub fn sync_import_bundle_json(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    json: &str,
    password: &str,
    force: bool,
) -> Result<(), String> {
    let meta: orbit_core::sync_crypto::SyncCryptoMeta =
        serde_json::from_str(json).map_err(|error| format!("[bundle] 密钥包格式无效：{error}"))?;
    svc.import_crypto_bundle(&meta, password, force)
        .map(|_| ())
        .map_err(|error| match error {
            orbit_core::sync_crypto::SyncCryptoError::LocalMetaExists => {
                "[local_meta_exists] 本地已存在不同的同步密钥，覆盖会切换本机 Data Key".to_string()
            }
            other => format!("[sync_crypto] {other}"),
        })
}

/// v1 → v2 一次性升级（验证密码后改为确定性派生）。
///
/// **不触碰云端**：调用方成功后必须接着 `sync_rekey` 全量重加密上传，否则
/// 本机新 Key 与云端 v1 密文必然 KeyMismatch（core 文档口径）。
pub fn sync_upgrade_v2(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    password: &str,
) -> Result<(), String> {
    svc.upgrade_to_v2(password)
        .map(|_| ())
        .map_err(|error| format!("[sync_crypto] {error}"))
}

/// 请求取消在途同步（协作式；下一检查点返回 Cancelled，已完成部分保留）。
pub fn sync_cancel(engine: &orbit_core::cloud_sync::engine::SyncEngine) {
    engine.cancel_token().cancel();
}

/// 是否有同步正在运行。
pub fn sync_is_running(engine: &orbit_core::cloud_sync::engine::SyncEngine) -> bool {
    orbit_core::api::cloud_sync_api::is_running(engine)
}

/// 锁定同步加密：清除内存 Data Key 与引擎密码；本机 meta 保留，可再次解锁。
pub fn sync_lock(
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
) {
    svc.lock();
    engine.clear_sync_password();
}

/// 修改同步密码。
///
/// v1：只重新包装 Data Key（Key 不变，云端无需重传）。
/// v2：密码即密钥，改密后必须 rekey 全量重传；失败回滚本机密码，保证
/// 本机与云端 Key 一致（与 Tauri `sync_crypto_change_password` 同口径）。
pub async fn sync_change_password(
    pool: &SqlitePool,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    old_password: &str,
    new_password: &str,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;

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
    let attachments = attachments_dir();
    match cloud_sync_api::rekey_cloud(
        engine,
        &config,
        SyncOrigin::Manual,
        &device_id,
        &attachments,
    )
    .await
    {
        Ok(result) => Ok(format!(
            "同步密码已修改并全量重传：模块 {} / 附件 {} / {}ms",
            result.pushed_modules, result.uploaded_attachments, result.duration_ms
        )),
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
                    "；本机回滚也失败，请在恢复页「以本机为准」重置云端"
                }
            ))
        }
    }
}

/// 测试连接参数（设置页表单；凭据留空时从已存激活配置回填）。
pub struct ConnectionProbe {
    pub engine: String,
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub username: String,
    pub password: String,
    pub timeout_secs: i64,
    pub skip_tls_verify: bool,
    pub session_token: String,
}

/// 测试连接（不落盘）：validate → 建适配器 → list 探测，返回根目录条目数。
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
        session_token: probe.session_token,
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

/// 断开云同步：软删激活配置 + 清空本地同步状态账本；保留云端数据与 crypto meta。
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
    Ok(())
}

/// 以本机 Data Key 为准全量重加密云端（rekey）。
///
/// 用于 KeyMismatch 的「以本机为准」兜底与 v1→v2 升级后的重传：本机没有的
/// 云端数据会被覆盖丢弃，UI 必须先做破坏性确认。
pub async fn sync_rekey(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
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

/// 立即执行一次完整同步；返回可读摘要。
pub async fn run_sync(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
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
    // 忙时等待引擎空闲再执行（与 Tauri `force_sync` 同口径，避免手动/退出同步被静默跳过）。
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

/// 导出全量备份到本地 `backups/`（可选上传云端副本）；返回 core 导出结果
/// （保留 local_error / cloud_uploaded / cloud_error，壳层据此如实提示）。
pub async fn backup_export(
    pool: &SqlitePool,
    data_dir: &Path,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    upload_cloud: bool,
) -> Result<orbit_core::api::full_sync_backup_api::ExportResult, String> {
    use orbit_core::api::full_sync_backup_api::{self, BackupOrigin};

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
        svc,
        BackupOrigin::Manual,
        cloud_config,
        upload_cloud,
    )
    .await
    .map_err(|error| format!("[backup] 导出失败：{error}"))?;
    Ok(result)
}

/// 明文导出（JSON / CSV）；`exclude_deleted=false` 时包含墓碑行。
pub async fn export_plaintext(
    pool: &SqlitePool,
    csv: bool,
    exclude_deleted: bool,
) -> Result<orbit_core::api::plaintext_export_api::PlaintextExportResult, String> {
    use orbit_core::api::plaintext_export_api;
    let result = if csv {
        plaintext_export_api::export_plaintext_csv(pool, exclude_deleted).await
    } else {
        plaintext_export_api::export_plaintext_json(pool, exclude_deleted).await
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

/// CSV 导入预览（不写库）；只保留前 50 行供确认。
pub async fn preview_csv_import(
    content: &str,
    preset: &str,
) -> Result<orbit_core::api::csv_import_api::CsvImportPreview, String> {
    use orbit_core::api::csv_import_api::{CsvImportPreview, CsvImportStats};
    // ICS 不走 CSV 流式解析（`preview_csv_import` 只接受 CSV 预设）；单独走
    // VTODO 映射后按同一预览形状返回。
    if preset == "ics" {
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

/// 执行 CSV 导入（逐行写库，单行失败不阻断）。
pub async fn execute_csv_import(
    pool: &SqlitePool,
    content: &str,
    preset: &str,
) -> Result<orbit_core::api::csv_import_api::CsvImportStats, String> {
    orbit_core::api::csv_import_api::execute_csv_import(pool, content, preset)
        .await
        .map_err(|error| format!("[import] CSV 导入失败：{error}"))
}

/// 数据库维护（附件 GC + 日志 TTL + ANALYZE + VACUUM）。
pub async fn db_maintenance(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::db_maintenance_api::DbMaintenanceResult, String> {
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    orbit_core::api::db_maintenance_api::db_maintenance(pool, &attachments)
        .await
        .map_err(|error| format!("[maintenance] {error}"))
}

/// 常规维护（WAL checkpoint + 附件 GC + 日志 TTL + 按门槛 ANALYZE，不 VACUUM）。
///
/// 启动空闲维护专用：与 Tauri `spawn_idle_maintenance` 同口径。VACUUM 整库重写
/// 只留给设置页「立即维护」，启动路径跑它会在 100k 库上卡住 IO 数十秒。
pub async fn db_maintenance_routine(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::api::db_maintenance_api::DbMaintenanceResult, String> {
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    orbit_core::api::db_maintenance_api::db_maintenance_routine(pool, &attachments)
        .await
        .map_err(|error| format!("[maintenance] {error}"))
}

/// 扫描云端未被任何任务引用的附件（需同步密码已解锁）。
pub async fn cloud_unused_scan(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
) -> Result<orbit_core::api::cloud_sync_api::CloudUnusedScanResult, String> {
    use orbit_core::api::cloud_sync_api;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
        .ok_or_else(|| "[config] 当前配置不支持云同步（local 引擎）".to_string())?;
    cloud_sync_api::cloud_unused_attachments_scan(engine, &config).await
}

/// 删除云端孤儿附件（带 epoch 防并发漂移）。
pub async fn cloud_unused_delete(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
    data_dir: &Path,
    hashes: Vec<String>,
    expected_epoch: u64,
) -> Result<orbit_core::api::cloud_sync_api::CloudUnusedDeleteResult, String> {
    use orbit_core::api::cloud_sync_api;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
        .ok_or_else(|| "[config] 当前配置不支持云同步（local 引擎）".to_string())?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    cloud_sync_api::cloud_unused_attachments_delete(
        engine,
        &config,
        &attachments,
        hashes,
        expected_epoch,
    )
    .await
}

/// 本地同步账本快照（`sync_state.json`；只读诊断，不触发网络）。
pub fn sync_state(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
) -> Result<orbit_core::cloud_sync::state::SyncState, String> {
    orbit_core::api::cloud_sync_api::get_state(engine).map_err(|error| error.to_string())
}

/// 回收云端孤儿数据分桶（只动 `tables/`，24 小时窗口；需 Data Key 已解锁）。
pub async fn cloud_orphan_chunks_gc(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
) -> Result<orbit_core::api::cloud_sync_api::OrphanChunkGcResult, String> {
    use orbit_core::api::cloud_sync_api;
    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
        .ok_or_else(|| "[config] 当前配置不支持云同步（local 引擎）".to_string())?;
    cloud_sync_api::cloud_orphan_chunks_gc(engine, &config).await
}

/// 单向同步排障：仅推送（跳过拉取侧）。
pub async fn sync_push_only(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;

    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
        .ok_or_else(|| "[config] 当前配置不支持云同步（local 引擎）".to_string())?;
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = data_dir.join("attachments");
    let attachments = attachments.to_string_lossy().into_owned();
    let result = cloud_sync_api::push_only(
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
    let errors = if result.errors.is_empty() {
        String::new()
    } else {
        format!(
            "，错误 {} 条（首条：{}）",
            result.errors.len(),
            result.errors[0]
        )
    };
    Ok(format!(
        "仅推送完成：推送 {} 个模块，耗时 {}ms{errors}",
        result.pushed_modules, result.duration_ms
    ))
}

/// 单向同步排障：先拉后推（跳过推送侧后的合并结果照常落库）。
pub async fn sync_pull_then_push(
    engine: &orbit_core::cloud_sync::engine::SyncEngine,
    record: &SyncConfigRecord,
    data_dir: &Path,
) -> Result<String, String> {
    use orbit_core::api::cloud_sync_api;
    use orbit_core::cloud_sync::progress::SyncOrigin;

    let config = orbit_core::api::full_sync_backup_api::engine_config_from_record(record)
        .ok_or_else(|| "[config] 当前配置不支持云同步（local 引擎）".to_string())?;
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
    let errors = if result.errors.is_empty() {
        String::new()
    } else {
        format!(
            "，错误 {} 条（首条：{}）",
            result.errors.len(),
            result.errors[0]
        )
    };
    Ok(format!(
        "先拉后推完成：拉取 {} 个 / 推送 {} 个模块，耗时 {}ms{errors}",
        result.pulled_modules, result.pushed_modules, result.duration_ms
    ))
}

/// 备份列表展示上限（按时间倒序截断；设置页只渲染最近 N 条，
/// 防止历史备份累积后一次建出上千行 Element）。
pub const BACKUP_LIST_LIMIT: usize = 50;

/// 本地备份列表（最新在前；最多 [`BACKUP_LIST_LIMIT`] 条）。
pub async fn backup_list(
    data_dir: &Path,
) -> Result<Vec<orbit_core::full_sync_backup::backup_repository::BackupEntry>, String> {
    let mut entries = orbit_core::api::full_sync_backup_api::list_backups(data_dir)
        .await
        .map_err(|error| format!("[backup] 列出备份失败：{error}"))?;
    entries.truncate(BACKUP_LIST_LIMIT);
    Ok(entries)
}

/// 增量同步历史（sync_history 表最近 `limit` 条；只读聚合，不触发事件）。
///
/// `scope` 口径与 core `incremental_history` 一致：
/// `all` / `incremental` / `push_only` / `pull_only`。
pub async fn sync_history(
    pool: &SqlitePool,
    scope: &str,
    limit: i64,
) -> Result<Vec<orbit_core::models::business::SyncHistory>, String> {
    orbit_core::api::cloud_sync_api::incremental_history(pool, scope, limit)
        .await
        .map_err(|error| format!("[sync] 读取同步历史失败：{error}"))
}

/// 读取自动备份偏好。
pub async fn backup_prefs(
    data_dir: &Path,
) -> Result<orbit_core::full_sync_backup::backup_prefs::BackupPrefs, String> {
    orbit_core::api::full_sync_backup_api::get_backup_prefs(data_dir)
        .await
        .map_err(|error| format!("[backup] 读取备份偏好失败：{error}"))
}

/// 写入自动备份偏好（core 落 `full_sync_backup_prefs.json`，含调度档校验）。
pub async fn save_backup_prefs(
    data_dir: &Path,
    prefs: &orbit_core::full_sync_backup::backup_prefs::BackupPrefs,
) -> Result<(), String> {
    orbit_core::api::full_sync_backup_api::save_backup_prefs(data_dir, prefs)
        .await
        .map_err(|error| format!("[backup] 保存备份偏好失败：{error}"))
}

/// 从 `.orfullsync` 文件全量恢复；返回 (成功表数, 失败数)。
pub async fn backup_import(
    pool: &SqlitePool,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    path: &std::path::Path,
    ignore_schema_mismatch: bool,
) -> Result<(i64, i64), String> {
    use orbit_core::api::full_sync_backup_api;

    let bytes = std::fs::read(path).map_err(|error| format!("[backup] 读取文件失败：{error}"))?;
    let result =
        full_sync_backup_api::import_full_sync_backup(pool, svc, &bytes, ignore_schema_mismatch)
            .await
            .map_err(|error| format!("[backup] 导入失败：{error}"))?;
    Ok((result.success_count, result.error_count))
}

/// 云端备份条目（列表展示 + 恢复/预览的完整对象键）。
#[derive(Clone)]
pub struct CloudBackupEntry {
    pub name: String,
    pub cloud_path: String,
    pub size_bytes: u64,
    pub modified_at: i64,
}

/// 列出云端备份（`{base_path}/backups/`，最新在前；最多
/// [`BACKUP_LIST_LIMIT`] 条）；需已配置云同步。
pub async fn backup_list_cloud(pool: &SqlitePool) -> Result<Vec<CloudBackupEntry>, String> {
    use orbit_core::api::full_sync_backup_api;

    let config = full_sync_backup_api::get_active_cloud_config_from_db(pool)
        .await
        .map_err(|error| format!("[backup] {error}"))?
        .ok_or_else(|| "[config] 尚未配置云同步，无法列出云端备份".to_string())?;
    let adapter = orbit_core::sync::engine::create_adapter(&config)
        .map_err(|error| format!("[backup] 创建云适配器失败：{error}"))?;
    let files = full_sync_backup_api::list_cloud_backups(&*adapter, &config.base_path)
        .await
        .map_err(|error| format!("[backup] 列出云端备份失败：{error}"))?;
    let mut entries: Vec<CloudBackupEntry> = files
        .into_iter()
        .map(|file| CloudBackupEntry {
            cloud_path: format!(
                "{}/backups/{}",
                config.base_path.trim_end_matches('/'),
                file.name
            ),
            name: file.name,
            size_bytes: file.size,
            modified_at: file.last_modified,
        })
        .collect();
    entries.truncate(BACKUP_LIST_LIMIT);
    Ok(entries)
}

/// 读取本地备份的恢复预览（解密 + 抽样，不写库）。
pub async fn backup_peek_local(
    pool: &SqlitePool,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    path: &std::path::Path,
) -> Result<orbit_core::api::full_sync_backup_api::BackupPreview, String> {
    orbit_core::api::full_sync_backup_api::peek_backup_preview_from_path(pool, svc, path)
        .await
        .map_err(|error| format!("[backup] 预览失败：{error}"))
}

/// 读取云端备份的恢复预览（下载后走本地同一预览路径，不写库）。
pub async fn backup_peek_cloud(
    pool: &SqlitePool,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    cloud_path: &str,
) -> Result<orbit_core::api::full_sync_backup_api::BackupPreview, String> {
    use orbit_core::api::full_sync_backup_api;

    let config = full_sync_backup_api::get_active_cloud_config_from_db(pool)
        .await
        .map_err(|error| format!("[backup] {error}"))?
        .ok_or_else(|| "[config] 尚未配置云同步，无法读取云端备份".to_string())?;
    let adapter = orbit_core::sync::engine::create_adapter(&config)
        .map_err(|error| format!("[backup] 创建云适配器失败：{error}"))?;
    let bytes = full_sync_backup_api::download_cloud_backup(&*adapter, cloud_path)
        .await
        .map_err(|error| format!("[backup] 下载云端备份失败：{error}"))?;
    full_sync_backup_api::peek_backup_preview(pool, svc, &bytes)
        .await
        .map_err(|error| format!("[backup] 预览失败：{error}"))
}

/// 从云端备份副本恢复（下载 → 导入）；返回 (成功表数, 失败数)。
pub async fn backup_restore_cloud(
    pool: &SqlitePool,
    svc: &orbit_core::sync_crypto::SyncCryptoService,
    cloud_path: &str,
    ignore_schema_mismatch: bool,
) -> Result<(i64, i64), String> {
    use orbit_core::api::full_sync_backup_api;

    let config = full_sync_backup_api::get_active_cloud_config_from_db(pool)
        .await
        .map_err(|error| format!("[backup] {error}"))?
        .ok_or_else(|| "[config] 尚未配置云同步，无法读取云端备份".to_string())?;
    let adapter = orbit_core::sync::engine::create_adapter(&config)
        .map_err(|error| format!("[backup] 创建云适配器失败：{error}"))?;
    let bytes = full_sync_backup_api::download_cloud_backup(&*adapter, cloud_path)
        .await
        .map_err(|error| format!("[backup] 下载云端备份失败：{error}"))?;
    let result =
        full_sync_backup_api::import_full_sync_backup(pool, svc, &bytes, ignore_schema_mismatch)
            .await
            .map_err(|error| format!("[backup] 导入失败：{error}"))?;
    Ok((result.success_count, result.error_count))
}

/// 本机设备标识（备份来源 / 恢复预览展示用）。
pub fn backup_device_id() -> String {
    orbit_core::context::require_device_id().unwrap_or_default()
}

/// 是否已设置主密码（决定启动是否需要解锁页）。
pub fn master_auth_has(dir: &Path) -> bool {
    orbit_core::db::lifecycle::has_master_auth(dir)
}

/// 修改主密码（DB Key 不变，仅重新包装）。
pub fn change_master_password(
    dir: &Path,
    old_password: &str,
    new_password: &str,
) -> Result<(), String> {
    use orbit_core::crypto::master_auth::change_master_auth_password;

    let meta = orbit_core::db::lifecycle::load_master_auth(dir)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "未设置主密码".to_string())?;
    let (new_meta, _) = change_master_auth_password(old_password, new_password, &meta)
        .map_err(|error| error.to_string())?;
    orbit_core::db::lifecycle::save_master_auth(dir, &new_meta).map_err(|error| error.to_string())
}

/// 首次设置主密码：生成 DB Key → 明文库迁移为 SQLCipher 加密库。
///
/// 迁移完成后当前连接池已 `close()`，调用方必须提示用户重启应用（与 Tauri
/// 壳同口径；重启后 `boot_dir` 会看到 master_auth 并进入解锁页）。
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
    if password.len() < 4 {
        return Err("主密码至少 4 位".to_string());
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

/// 清除主密码：验证旧密码 → 加密库迁移为明文 → 删除 master_auth。
///
/// 迁移后连接池已关闭，调用方必须提示重启；重启后进入明文库。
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
