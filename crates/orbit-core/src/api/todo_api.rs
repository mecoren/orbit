//! 待办模块复杂查询 API（Vikunja 化重构）
//!
//! 提供：
//! - 任务详情（含子任务/标签/评论/关系/提醒）
//! - 子任务完成切换 + 父任务进度自动重算
//! - 任务排序位置更新（拖拽）
//! - 看板视图数据（按项目分组）

use crate::db::repository::generic_repo;
use crate::error::{CoreError, CoreResult};
use crate::eventbus::{
    EVENT_BUS,
    events::{DbEvent, DbOp},
};
use crate::models::business::*;
use chrono::{Datelike, TimeZone};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

/// 任务详情中的标签，附带 task_label 关联记录 id，便于移除
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskLabelWithId {
    #[serde(flatten)]
    pub label: TodoLabel,
    pub task_label_id: i64,
}

impl<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> for TaskLabelWithId {
    fn from_row(row: &'r sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        let label = TodoLabel::from_row(row)?;
        let task_label_id = row.try_get("task_label_id")?;
        Ok(Self {
            label,
            task_label_id,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoTaskDetail {
    #[serde(flatten)]
    pub task: TodoTask,
    pub subtasks: Vec<TodoSubtask>,
    pub labels: Vec<TaskLabelWithId>,
    pub comments: Vec<TodoComment>,
    pub relations: Vec<TodoTaskRelation>,
    pub reminders: Vec<TodoReminder>,
}

/// 查询任务详情（含子任务/标签/评论/关系/提醒）
// bounded-by-data: 五个子查询都按 task_id 取单任务的关联行（十行级）
pub async fn get_todo_task_detail(pool: &SqlitePool, id: i64) -> CoreResult<TodoTaskDetail> {
    let task: TodoTask = generic_repo::get_by_id(pool, "todo_tasks", id).await?;

    let subtasks: Vec<TodoSubtask> = sqlx::query_as(
        "SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0 ORDER BY position, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let labels: Vec<TaskLabelWithId> = sqlx::query_as(
        "SELECT l.*, tl.id as task_label_id FROM todo_labels l
         INNER JOIN todo_task_labels tl ON l.id = tl.label_id
         WHERE tl.task_id = ? AND tl.is_deleted = 0 AND l.is_deleted = 0
         ORDER BY l.title",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let comments: Vec<TodoComment> = sqlx::query_as(
        "SELECT * FROM todo_comments WHERE task_id = ? AND is_deleted = 0 ORDER BY created_at, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let relations: Vec<TodoTaskRelation> =
        sqlx::query_as("SELECT * FROM todo_task_relations WHERE task_id = ? AND is_deleted = 0")
            .bind(id)
            .fetch_all(pool)
            .await?;

    // bounded-by-data: 单任务提醒（个位数）
    let reminders: Vec<TodoReminder> = sqlx::query_as(
        "SELECT * FROM todo_reminders WHERE task_id = ? AND is_deleted = 0 ORDER BY remind_at, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(TodoTaskDetail {
        task,
        subtasks,
        labels,
        comments,
        relations,
        reminders,
    })
}

/// 单任务的双向关联（出边 `task_id = ?` 与入边 `other_task_id = ?` 合并，按 id 升序）。
///
/// 详情抽屉两侧都展示：分页通道 `list_todo_task_relations` 只能整表拉取后在壳层
/// 内存过滤，关系表超过一页时会静默漏行；本函数把谓词下推并命中
/// `todo_task_relations` 两端索引，供双端详情直接使用。
pub async fn list_task_relations(
    pool: &SqlitePool,
    task_id: i64,
) -> CoreResult<Vec<TodoTaskRelation>> {
    let rows: Vec<TodoTaskRelation> = sqlx::query_as(
        "SELECT * FROM todo_task_relations \
         WHERE (task_id = ? OR other_task_id = ?) AND is_deleted = 0 ORDER BY id",
    )
    .bind(task_id)
    .bind(task_id)
    // bounded-by-data: 单任务双向关联（个位数；与详情内联查询同域）
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

// ============================================================================
// 任务列表投影聚合（A4，只读）
//
// 背景：列表行/看板卡/日历行共用的标签 chips 与提醒徽标，此前是
// `todo_labels_list` + `todo_task_labels_list(page_size:10000)` /
// `todo_reminders_list(page_size:10000)` 两次万行整表 + 前端 join
//（见桌面 use-task-labels/use-task-reminders）。现改 core 侧一次往返的
// 瘦投影：只传行内展示必需列（标签 id/title/hex_color、提醒 id/remind_at），
// uuid/version/时间戳等落库元数据不出桥。
//
// 约束（只读聚合三件套，与 stats_api 同口径）：
// - 不 emit db-change 事件（读路径；前端缓存失效仍走写表事件键）；
// - 不进 `db/sync_registry.rs` 同步白名单（无新表、无新行）；
// - 无新迁移（只读现有表）。
//
// 分组方式：SQL 按 task_id 有序输出 + Rust 侧单遍分组。不用
// GROUP_CONCAT——标题含分隔符（逗号/换行）时解析脆弱，且提醒 id 需
// 逐行保留（行内 displayReminder 按 id 选行）。
//
// dependency_flags 口径（Wave 5 的 C7 行内关联徽标）：仅统计出边
//（`todo_task_relations.task_id` 方向），与详情抽屉 relations 查询
//（`WHERE task_id = ?`）一致；入边（仅出现在 other_task_id 侧）不计。
// 只判「有无关联」不含 relation_type 分档：双端详情抽屉的「添加关联」固定写
// relates_to，没有任何入口写 blocks/blocked_by，分档字段会是恒 0 的死数据。
// ============================================================================

/// 行内标签 chip 最小载荷（TodoLabel 子集：展示只需 id/title/hex_color）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedTaskLabel {
    pub id: i64,
    pub title: String,
    pub hex_color: String,
}

/// 单任务的标签分组（按 task_id 聚合，组内按 label id 升序）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskLabelsProjection {
    pub task_id: i64,
    pub labels: Vec<ProjectedTaskLabel>,
}

/// 行内提醒最小载荷（TaskReminder 子集；is_deleted 恒 0 由 SQL 过滤保证，
/// 前端 TaskReminderMeta 的 is_deleted 字段填 0 对齐）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectedReminder {
    pub id: i64,
    pub remind_at: i64,
}

/// 单任务的提醒分组（按 task_id 聚合，组内按 remind_at 升序）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRemindersProjection {
    pub task_id: i64,
    pub reminders: Vec<ProjectedReminder>,
}

/// 单任务的关联计数旗标（C7 行内关联徽标只判“有无关联”，无需拉全量关系表）
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TaskDependencyFlags {
    pub task_id: i64,
    /// 出边存活行总数（> 0 即「有关联」）
    pub relation_count: i64,
}

/// 标签 JOIN 行（内部扁平形状；SQL 别名与字段一一对应）
#[derive(sqlx::FromRow)]
struct FlatTaskLabelRow {
    task_id: i64,
    id: i64,
    title: String,
    hex_color: String,
}

/// 提醒扁平行（内部形状；只取展示列）
#[derive(sqlx::FromRow)]
struct FlatReminderRow {
    id: i64,
    task_id: i64,
    remind_at: i64,
}

/// 任务→标签投影（一次往返替代 labels+task_labels 两次整表拉取；只读）
// bounded-by-lifecycle: 只读投影，Rust 侧不持有；壳层按查询生命周期缓存（db-change 失效即释放）
pub async fn task_labels_projection(pool: &SqlitePool) -> CoreResult<Vec<TaskLabelsProjection>> {
    match crate::db::snapshot_fast::read_task_labels_projection(pool).await {
        Ok(groups) => Ok(groups),
        Err(error) => {
            log::warn!(target: "orbit::snapshot", "labels fast path failed: {error}");
            task_labels_projection_generic(pool).await
        }
    }
}

/// 通用异步通道（快通道失败回落；测试等价基准）。
pub(crate) async fn task_labels_projection_generic(
    pool: &SqlitePool,
) -> CoreResult<Vec<TaskLabelsProjection>> {
    let rows: Vec<FlatTaskLabelRow> = sqlx::query_as(
        "SELECT tl.task_id AS task_id, l.id AS id, l.title AS title, l.hex_color AS hex_color \
         FROM todo_task_labels tl INNER JOIN todo_labels l ON l.id = tl.label_id \
         WHERE tl.is_deleted = 0 AND l.is_deleted = 0 \
         ORDER BY tl.task_id, l.id",
    )
    .fetch_all(pool)
    .await?;
    // 有序单遍分组（SQL 已按 task_id 排序，无任务表依赖：无挂载任务不出现）
    let mut out: Vec<TaskLabelsProjection> = Vec::new();
    for r in rows {
        let chip = ProjectedTaskLabel {
            id: r.id,
            title: r.title,
            hex_color: r.hex_color,
        };
        match out.last_mut() {
            Some(g) if g.task_id == r.task_id => g.labels.push(chip),
            _ => out.push(TaskLabelsProjection {
                task_id: r.task_id,
                labels: vec![chip],
            }),
        }
    }
    Ok(out)
}

/// 任务→提醒投影（一次往返替代万行提醒整表；组内 remind_at 升序，只读）
// bounded-by-lifecycle: 只读投影，Rust 侧不持有；壳层按查询生命周期缓存（db-change 失效即释放）
pub async fn task_reminders_projection(
    pool: &SqlitePool,
) -> CoreResult<Vec<TaskRemindersProjection>> {
    let rows: Vec<FlatReminderRow> = sqlx::query_as(
        "SELECT id AS id, task_id AS task_id, remind_at AS remind_at \
         FROM todo_reminders WHERE is_deleted = 0 \
         ORDER BY task_id, remind_at",
    )
    .fetch_all(pool)
    .await?;
    let mut out: Vec<TaskRemindersProjection> = Vec::new();
    for r in rows {
        let meta = ProjectedReminder {
            id: r.id,
            remind_at: r.remind_at,
        };
        match out.last_mut() {
            Some(g) if g.task_id == r.task_id => g.reminders.push(meta),
            _ => out.push(TaskRemindersProjection {
                task_id: r.task_id,
                reminders: vec![meta],
            }),
        }
    }
    Ok(out)
}

/// 任务→关联计数旗标（SQL GROUP BY task_id；仅出边、仅存活行；只读）
// bounded-by-lifecycle: GROUP BY 投影，Rust 侧不持有；壳层按查询生命周期缓存
pub async fn task_dependency_flags(pool: &SqlitePool) -> CoreResult<Vec<TaskDependencyFlags>> {
    let rows: Vec<TaskDependencyFlags> = sqlx::query_as(
        "SELECT task_id AS task_id, COUNT(*) AS relation_count \
         FROM todo_task_relations WHERE is_deleted = 0 \
         GROUP BY task_id ORDER BY task_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 「有描述」任务 id 位（行内元信息投影；只读）
///
/// 列表通道裁剪 `description`（见 `generic_repo::LIST_COLUMNS_TASKS_PRUNED`，
/// 万级列表下该列占 IPC 体积 47%）后，前端列表行拿不到描述原文——行内描述
/// 图标只需「有无」一位，本投影**只出有描述的行**（无描述任务缺位即 false），
/// 不回传原文不破列裁剪。
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TaskDescriptionFlag {
    pub task_id: i64,
}

/// 任务→「有描述」投影（只读；只出 description 非空串的存活行）
// bounded-by-lifecycle: 一位旗标投影（只出有描述的任务），Rust 侧不持有
pub async fn task_description_flags(pool: &SqlitePool) -> CoreResult<Vec<TaskDescriptionFlag>> {
    let rows: Vec<TaskDescriptionFlag> = sqlx::query_as(
        "SELECT id AS task_id FROM todo_tasks \
         WHERE is_deleted = 0 AND description IS NOT NULL AND description != '' \
         ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 任务→存在旗标一位（#71 筛选器存在键的数据源；只读，只出有行的任务，
/// 缺位即 false；与 TaskDescriptionFlag 同形，调用方按 task_id 建集）。
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct TaskExistenceFlag {
    pub task_id: i64,
}

/// 任务→「有附件」投影（只读；关联表存活行；附件二进制本身不在本表）
// bounded-by-lifecycle: DISTINCT task_id 一位旗标，Rust 侧不持有
pub async fn task_attachment_flags(pool: &SqlitePool) -> CoreResult<Vec<TaskExistenceFlag>> {
    let rows: Vec<TaskExistenceFlag> = sqlx::query_as(
        "SELECT DISTINCT task_id AS task_id FROM todo_task_attachments \
         WHERE is_deleted = 0 ORDER BY task_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 任务→「有未完成子任务」投影（只读；子任务存活且 done = 0）
// bounded-by-lifecycle: DISTINCT task_id 一位旗标，Rust 侧不持有
pub async fn task_open_subtask_flags(pool: &SqlitePool) -> CoreResult<Vec<TaskExistenceFlag>> {
    let rows: Vec<TaskExistenceFlag> = sqlx::query_as(
        "SELECT DISTINCT task_id AS task_id FROM todo_subtasks \
         WHERE is_deleted = 0 AND done = 0 ORDER BY task_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 子任务完成状态切换 + 自动重算父任务 percent_done
pub async fn toggle_todo_subtask_done(
    pool: &SqlitePool,
    subtask_id: i64,
    done: bool,
) -> CoreResult<()> {
    let now = crate::db::clock::next_ms();
    let done_val: i32 = if done { 1 } else { 0 };
    let done_at: Option<i64> = if done { Some(now) } else { None };

    // 1. 更新子任务
    sqlx::query(
        "UPDATE todo_subtasks SET done = ?, done_at = ?, updated_at = ?, version = version + 1 WHERE id = ?"
    )
    .bind(done_val)
    .bind(done_at)
    .bind(now)
    .bind(subtask_id)
    .execute(pool).await?;

    // 2. 查询父任务 id
    let task_id: i64 = sqlx::query_scalar("SELECT task_id FROM todo_subtasks WHERE id = ?")
        .bind(subtask_id)
        .fetch_one(pool)
        .await?;

    // 3. 重算父任务 percent_done
    recalc_task_percent_done(pool, task_id).await?;

    // 活动日志：勾选/取消勾选进父任务历史（target=子任务标题快照）
    let sub_title: Option<String> =
        sqlx::query_scalar("SELECT title FROM todo_subtasks WHERE id = ?")
            .bind(subtask_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    if let Some(t) = sub_title {
        let action = if done {
            "subtask_done"
        } else {
            "subtask_undone"
        };
        crate::api::business_api::log_target_activity(pool, task_id, action, &t).await;
    }

    Ok(())
}

/// 子任务转独立任务（单事务；MS To Do Steps→Task 同款语义）：
/// 软删原子任务行 + 克隆建新任务承接父任务上下文（project_id/priority/
/// due_date——子任务长大了要独立跟踪的 GTD 高频场景，用户少补字段）。
/// percent_done 随软删重算；新任务 position 取父任务列表尾部（不复用
/// 子任务 position 域，避免与任务排序键混淆）。
pub async fn promote_todo_subtask(pool: &SqlitePool, subtask_id: i64) -> CoreResult<TodoTask> {
    let sub: TodoSubtask = generic_repo::get_by_id(pool, "todo_subtasks", subtask_id).await?;
    if sub.is_deleted == 1 {
        return Err(CoreError::Other(format!(
            "子任务 id={subtask_id} 已在回收站，无法转换"
        )));
    }
    let parent: TodoTask = generic_repo::get_by_id(pool, "todo_tasks", sub.task_id).await?;
    let now = crate::db::clock::next_ms();

    let mut tx = pool.begin().await?;
    // 1. 软删子任务行
    sqlx::query(
        "UPDATE todo_subtasks SET is_deleted = 1, deleted_at = ?, updated_at = ?, version = version + 1 WHERE id = ?",
    )
    .bind(now)
    .bind(now)
    .bind(subtask_id)
    .execute(&mut *tx)
    .await?;

    // 2. 尾位 position（同列表项目/批量移动同口径：最大值 + 1，空表兜底 0）
    let max_pos: f64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1.0) FROM todo_tasks \
         WHERE project_id IS ? AND is_deleted = 0",
    )
    .bind(parent.project_id)
    .fetch_one(&mut *tx)
    .await?;

    // 3. 克隆建新任务：承接父任务的 project/priority/due；完成态子任务
    //    转出后 done=1 保留完成事实（与 done_at 一并迁移）
    let new_uuid = uuid::Uuid::new_v4().to_string();
    let created: TodoTask = sqlx::query_as(
        "INSERT INTO todo_tasks (
            uuid, title, description, project_id, priority, status, done, done_at,
            due_date, start_date, repeat_after, repeat_mode,
            percent_done, position, is_favorite, my_day_date,
            is_deleted, created_at, updated_at, version
        ) VALUES (?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, 0, 0, 0, ?, 0, NULL, 0, ?, ?, 1)
         RETURNING *",
    )
    .bind(&new_uuid)
    .bind(&sub.title)
    .bind(parent.project_id)
    .bind(parent.priority)
    .bind(if sub.done == 1 { "done" } else { "pending" })
    .bind(sub.done)
    .bind(sub.done_at)
    .bind(parent.due_date)
    .bind(parent.start_date)
    .bind(max_pos + 1.0)
    .bind(now)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;

    // 3b. 子孙随迁（M10 多层嵌套）：整棵子树的 task_id 改挂新任务。更深层
    //     行的 parent_uuid 保持 uuid 不变（其父行随迁仍存活，树形整体搬迁）；
    //     直接子女的 parent_uuid 显式置 NULL——源行已软删，悬空父引用会被
    //     树构建回落顶层，显式置空更清晰（ grandchildren 不受影响）。
    //     事件提交后补发（ carried_* ）。
    let mut carried: Vec<(i64, String)> = Vec::new();
    let mut frontier = vec![sub.uuid.clone()];
    while let Some(parent_uuid) = frontier.pop() {
        let kids: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT id, uuid, parent_uuid FROM todo_subtasks
             WHERE parent_uuid = ? AND task_id = ? AND is_deleted = 0",
        )
        .bind(&parent_uuid)
        .bind(sub.task_id)
        .fetch_all(&mut *tx)
        .await?;
        for (kid_id, kid_uuid, kid_parent) in kids {
            let new_parent: Option<&str> = if parent_uuid == sub.uuid {
                None // 直接子女提顶层
            } else {
                Some(kid_parent.as_str())
            };
            sqlx::query(
                "UPDATE todo_subtasks
                 SET task_id = ?, parent_uuid = ?, updated_at = ?, version = version + 1
                 WHERE id = ?",
            )
            .bind(created.id)
            .bind(new_parent)
            .bind(now)
            .bind(kid_id)
            .execute(&mut *tx)
            .await?;
            carried.push((kid_id, kid_uuid.clone()));
            frontier.push(kid_uuid);
        }
    }

    tx.commit().await?;

    // F5 拼音索引：裸 INSERT 不经 generic_repo 钩子，提交后精确补索引行
    // （失败不阻断业务写；sync_row_or_mark_dirty 置脏，下次查询对账补齐）
    crate::db::search_pinyin::sync_row_or_mark_dirty(
        pool,
        crate::db::search_pinyin::KIND_TASK,
        &created.uuid,
        &created.title,
        "promote subtask",
    )
    .await;

    // 4. 事件（提交后发）：子任务 Delete + 父任务 Update（percent_done 变化）
    //    + 新任务 Insert + 随迁子孙的 Update（task_id 变更，同步需要）
    let device_id = generic_repo::current_device_id();
    emit_todo_event(
        "todo_subtasks",
        sub.id,
        &sub.uuid,
        DbOp::Delete,
        now,
        &device_id,
    );
    for (kid_id, kid_uuid) in &carried {
        emit_todo_event(
            "todo_subtasks",
            *kid_id,
            kid_uuid,
            DbOp::Update,
            now,
            &device_id,
        );
    }
    emit_todo_event(
        "todo_tasks",
        parent.id,
        &parent.uuid,
        DbOp::Update,
        now,
        &device_id,
    );
    emit_todo_event(
        "todo_tasks",
        created.id,
        &created.uuid,
        DbOp::Insert,
        now,
        &device_id,
    );

    // 5. 父任务 percent_done 重算（软删行不进分母）；新任务同样重算——
    //    随迁子孙可能带完成态，插入时 percent_done=0 会显示成「0% 但有
    //    已完成子任务」（M10）
    recalc_task_percent_done(pool, parent.id).await?;
    recalc_task_percent_done(pool, created.id).await?;

    // 活动日志（F6 同款埋点：显式语义动作）
    let _ = crate::api::activity_log_api::log_activity(
        pool,
        created.id,
        &created.title,
        "create",
        &format!(r#"{{"from":"subtask","parent_id":{}}}"#, parent.id),
    )
    .await;
    // 父任务侧同步记一条：子任务被提升为独立任务（否则父历史凭空少一行）
    crate::api::business_api::log_target_activity(pool, parent.id, "subtask_promote", &sub.title)
        .await;

    Ok(created)
}

/// 重算任务进度（已完成子任务数 / 总子任务数 * 100）
pub async fn recalc_task_percent_done(pool: &SqlitePool, task_id: i64) -> CoreResult<()> {
    let now = crate::db::clock::next_ms();
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0",
    )
    .bind(task_id)
    .fetch_one(pool)
    .await?;

    let done_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0 AND done = 1",
    )
    .bind(task_id)
    .fetch_one(pool)
    .await?;

    let percent = if total == 0 {
        0.0
    } else {
        (done_count as f64 / total as f64) * 100.0
    };

    sqlx::query("UPDATE todo_tasks SET percent_done = ?, updated_at = ?, version = version + 1 WHERE id = ?")
        .bind(percent).bind(now).bind(task_id)
        .execute(pool).await?;

    Ok(())
}

/// 更新任务排序位置（拖拽排序）
pub async fn update_todo_task_position(
    pool: &SqlitePool,
    id: i64,
    position: f64,
) -> CoreResult<()> {
    let now = crate::db::clock::next_ms();
    sqlx::query(
        "UPDATE todo_tasks SET position = ?, updated_at = ?, version = version + 1 WHERE id = ?",
    )
    .bind(position)
    .bind(now)
    .bind(id)
    .execute(pool)
    .await?;

    // 发出更新事件（同步引擎需要）
    let task: TodoTask = generic_repo::get_by_id(pool, "todo_tasks", id).await?;
    EVENT_BUS.emit(DbEvent {
        table: "todo_tasks".into(),
        op: DbOp::Update,
        record_id: task.id,
        record_uuid: task.uuid.clone(),
        payload: serde_json::to_value(&task).ok(),
        device_id: crate::db::repository::generic_repo::current_device_id(),
        timestamp: now,
    });

    Ok(())
}

/// 更新项目排序位置（拖拽排序）
pub async fn update_todo_project_sort_order(
    pool: &SqlitePool,
    id: i64,
    sort_order: f64,
) -> CoreResult<()> {
    let now = crate::db::clock::next_ms();
    sqlx::query("UPDATE todo_projects SET sort_order = ?, updated_at = ?, version = version + 1 WHERE id = ?")
        .bind(sort_order).bind(now).bind(id)
        .execute(pool).await?;

    let project: TodoProject = generic_repo::get_by_id(pool, "todo_projects", id).await?;
    EVENT_BUS.emit(DbEvent {
        table: "todo_projects".into(),
        op: DbOp::Update,
        record_id: project.id,
        record_uuid: project.uuid.clone(),
        payload: serde_json::to_value(&project).ok(),
        device_id: crate::db::repository::generic_repo::current_device_id(),
        timestamp: now,
    });

    Ok(())
}

// ============================================================================
// 重复任务推进引擎（三端统一，07 报告 §五-P1#10 引擎下沉）
// ============================================================================

/// 重复规则取值（与 todo_tasks.repeat_mode 列语义一致）
pub const REPEAT_MODE_NONE: i32 = 0;
pub const REPEAT_MODE_DAILY: i32 = 1;
pub const REPEAT_MODE_WEEKLY: i32 = 2;
pub const REPEAT_MODE_MONTHLY: i32 = 3;
pub const REPEAT_MODE_YEARLY: i32 = 4;

/// `repeat_after` 的防御上界（单位随 mode：天 / 周 / 月 / 年）。
///
/// 该值来自用户输入、CSV/ICS 导入与云同步载荷，写库侧没有取值范围校验；
/// 而 weekly 掩码序列的推进是**逐日扫描最坏 7×N 天**（见 `next_repeat_at_ex`），
/// 不钳制时 N=1e8 级别的脏数据会把同步 CPU 循环钉在 async 工作线程上。
/// 1000 已远超任何合法排程（每 1000 天 / 每 1000 年），超出部分按上界处理
/// 而不是中断序列——宁可在远未来继续重复，也不要让整条完成路径卡死。
pub const REPEAT_AFTER_MAX: i64 = 1000;

/// 月/年推进的日历语义：日号超过目标月天数时截断到月末（1/31 → 2/28），
/// 避免溢出滚入下下月。截断后锚点随链式推进永久退化为短月日号
/// （1/31 → 2/28 → 3/28，与桌面端 repeat.ts 评审 M3 口径一致）。
fn advance_calendar_months(d: &mut chrono::DateTime<chrono::Local>, months: i32) {
    let time = d.time();
    let (year, month) = (d.year(), d.month() as i32);
    // 月号从 0 基换算：先转到目标月的 1 号，再截断日号
    let (ty, tm0) = (
        (year * 12 + month - 1 + months) / 12,
        (month - 1 + months).rem_euclid(12),
    );
    let days_in_target = last_day_of_month(ty, tm0 as u32 + 1);
    let day = d.day().min(days_in_target);
    // 生产路径不允许 panic（`panic = "abort"` 下等于整个进程消失）：
    // ty/tm0 由「本地日期 + 月步长」推出，只有同步对端写入的极端脏日期
    // 才会越界；此时保持原日期不动，让这条重复任务下一轮再试。
    let Some(target) = chrono::NaiveDate::from_ymd_opt(ty, tm0 as u32 + 1, day) else {
        log::warn!(
            "[repeat] 月推进得到非法日期（year={ty}, month={}, day={day}），保持原日期",
            tm0 + 1
        );
        return;
    };
    let naive = target.and_time(time);
    if let Some(local) = chrono::Local.from_local_datetime(&naive).single() {
        *d = local;
    }
}

/// 目标年月的天数（12 月 → 次年 1 月倒推；2 月闰年 29）
///
/// 越界（年份超出 chrono 可表示范围，只可能来自同步脏数据）回退 28：
/// 该函数只用于「把日号截断到目标月」，28 是最保守的安全下界。
fn last_day_of_month(year: i32, month: u32) -> u32 {
    let (y, m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    chrono::NaiveDate::from_ymd_opt(y, m, 1)
        .and_then(|first| first.pred_opt())
        .map(|last| last.day())
        .unwrap_or(28)
}

/// 结束条件类型（todo_tasks.repeat_end_type 列语义一致）
pub const REPEAT_END_NEVER: i32 = 0;
pub const REPEAT_END_ON_DATE: i32 = 1;
pub const REPEAT_END_AFTER_COUNT: i32 = 2;

/// 星期几位掩码：bit0=周一 … bit6=周日（chrono weekday() 周一=0）
pub fn weekday_bit(d: &chrono::DateTime<chrono::Local>) -> u32 {
    1u32 << (d.weekday().num_days_from_monday())
}

/// 月重复模式（todo_tasks.repeat_month_mode 列语义一致；#72）
pub const REPEAT_MONTH_DAY: i32 = 0;
pub const REPEAT_MONTH_NTH: i32 = 1;
/// repeat_nth_week 取值：1-5=第 N 个，6=最后一个，0=未指定（回落日号）
pub const REPEAT_NTH_LAST: i32 = 6;

/// 掩码最低位对应的星期（周一=0 … 周日=6）；掩码为 0 返回 None
fn first_weekday_in_mask(mask: u32) -> Option<u32> {
    (0..7).find(|b| (mask & (1u32 << b)) != 0)
}

/// 某年月的第 N 个星期 X 是几号（#72；X 来自掩码最低位）：
/// - nth 1-5：第 N 个；月份没有该 occurrence（如 2 月第 5 个周一）返回 None
///   （调用方跳过该月，而非截断——截断会把「第 5 个」偷换成「末个」）；
/// - nth 6（REPEAT_NTH_LAST）：最后一个。
fn nth_weekday_in_month(year: i32, month: u32, nth: i32, weekday_mon0: u32) -> Option<u32> {
    let first_day = chrono::NaiveDate::from_ymd_opt(year, month, 1)?;
    // 1 号的星期（周一=0）→ 本月首个星期 X
    let first_wd = first_day.weekday().num_days_from_monday();
    let first = 1 + (weekday_mon0 + 7 - first_wd) % 7;
    let last_day = last_day_of_month(year, month);
    if nth == REPEAT_NTH_LAST {
        // 最后一个：从月末倒推
        let last_wd = chrono::NaiveDate::from_ymd_opt(year, month, last_day)?
            .weekday()
            .num_days_from_monday();
        return Some(last_day - (last_wd + 7 - weekday_mon0) % 7);
    }
    if !(1..=5).contains(&nth) {
        return None;
    }
    let day = first + 7 * (nth as u32 - 1);
    if day <= last_day { Some(day) } else { None }
}

/// base 的下一次发生时间（> from）；无规则或快进超限（>5000 步）返回 None。
/// 天/周为固定毫秒跨度；月/年走日历语义（见 advance_calendar_months）。
/// 快进上限按天约 13 年，防异常数据死循环（与桌面端 nextRepeatAt 一致）。
pub fn next_repeat_at(base_ms: i64, mode: i32, after: i64, from_ms: i64) -> Option<i64> {
    next_repeat_at_ex(base_ms, mode, after, 0, 0, 0, from_ms)
}

/// next_repeat_at 扩展版（#34 重复规则升级，#72 加每月第 N 个星期 X）:
///
/// `weekdays` 位掩码（bit0=周一…bit6=周日，仅 WEEKLY 且非 0 生效）：
/// 多选星期几时序列语义变为"在掩码内的星期几之间推进"——每次从当前点
/// 前进到下一个命中掩码的日期（跨周自然回绕；间隔 N 周 = 掩码命中的
/// 跨度按 7 天滚动，与 Tasks.org/MS To Do 的 weekly+daysOfWeek 对齐）。
/// 0 = 未指定，回落旧语义（每 N 周的同一星期几）。
///
/// `month_mode` / `nth_week`（仅 MONTHLY 且 month_mode=1 生效）：
/// 序列变为"每 N 月的第 K 个星期 X"——锚定 base 所在月，按 after 步长
/// 逐月取 occurrence；无 occurrence 的月份跳过（如 2 月无第 5 个周一，
/// 而非截断——截断会把"第 5 个"偷换成"末个"）；时刻沿用 base 本地时刻。
/// 配置非法（掩码无位/序数越界）回落日号语义——序列不断（UI 层已校验，
/// 此处只防脏数据终结序列）。
///
/// 快进上限语义不变：掩码空转（如掩码=0 的防御）在 5000 步内必命中或返回 None。
pub fn next_repeat_at_ex(
    base_ms: i64,
    mode: i32,
    after: i64,
    weekdays: i32,
    month_mode: i32,
    nth_week: i32,
    from_ms: i64,
) -> Option<i64> {
    if mode == REPEAT_MODE_NONE {
        return None;
    }
    if mode == REPEAT_MODE_WEEKLY && weekdays != 0 {
        // 掩码序列语义（对齐 Tasks.org/MS Graph weekly+daysOfWeek）：
        // 候选日 D 满足 ①weekday(D) ∈ 掩码 ②周序号(D) ≡ 周序号(锚点) (mod N)。
        // 周序号 = floor(本地日序号 / 7)，锚定自然周对齐；N=1 时即"每周的这几个天"。
        // 逐日扫描最坏 7N 天/步，5000 步上限内覆盖正常间隔。
        let mask = weekdays as u32;
        // 必须钳制：`after` 来自用户输入 / CSV-ICS 导入 / 云同步载荷，
        // 不设上界时上面的"最坏 7N 天"直接按 N 线性放大（N=1e8 等于把
        // 同步 CPU 循环钉在 async 工作线程上）。1000 已远超任何合法排程。
        let n = after.clamp(1, REPEAT_AFTER_MAX);
        let mut next = chrono::Local.timestamp_millis_opt(base_ms).single()?;
        let anchor_week = (next.num_days_from_ce() / 7) as i64;
        for _ in 0..5000i64 * n {
            if next.timestamp_millis() > from_ms
                && (mask & weekday_bit(&next)) != 0
                && (((next.num_days_from_ce() / 7) as i64) - anchor_week) % n == 0
            {
                return Some(next.timestamp_millis());
            }
            next += chrono::Duration::days(1);
        }
        return None;
    }
    if mode == REPEAT_MODE_MONTHLY
        && month_mode == REPEAT_MONTH_NTH
        && let Some(weekday) = first_weekday_in_mask(weekdays as u32)
        && (1..=6).contains(&nth_week)
    {
        return next_monthly_nth_from(base_ms, after, weekday, nth_week, from_ms);
    }
    // 非法配置回落日号语义（见函数头注释）。同样钳上界：`as u32` 对超大
    // `after` 会静默截断成无意义步长（如 2^32+1 → 1），序列凭空变密。
    let step = after.clamp(1, REPEAT_AFTER_MAX) as u32;
    let mut next = chrono::Local.timestamp_millis_opt(base_ms).single()?;
    for _ in 0..5000 {
        match mode {
            REPEAT_MODE_DAILY => next += chrono::Duration::days(step as i64),
            REPEAT_MODE_WEEKLY => next += chrono::Duration::days(7 * step as i64),
            REPEAT_MODE_MONTHLY => advance_calendar_months(&mut next, step as i32),
            REPEAT_MODE_YEARLY => advance_calendar_months(&mut next, 12 * step as i32),
            _ => return None,
        }
        if next.timestamp_millis() > from_ms {
            return Some(next.timestamp_millis());
        }
    }
    None
}

/// 每月第 N 个星期 X 序列：锚定 anchor 所在月，按 after 步长逐月推进，
/// 取首个 > from_ms 的 occurrence（k 从 1 起：anchor 当月的 occurrence
/// 属于当前周期，即使晚于 from 也不取——序列语义是"下一个周期"）。
///
/// 时刻沿用 anchor 本地时刻；DST 不存在时刻（如夏令时缺失的 2:30）跳过该月
/// （沿用 advance_calendar_months 的保守口径，不捏造时刻）。
fn next_monthly_nth_from(
    anchor_ms: i64,
    after: i64,
    weekday_mon0: u32,
    nth_week: i32,
    from_ms: i64,
) -> Option<i64> {
    let anchor = chrono::Local.timestamp_millis_opt(anchor_ms).single()?;
    let time = anchor.time();
    let (ay, am) = (anchor.year() as i64, anchor.month() as i64);
    let step = after.clamp(1, REPEAT_AFTER_MAX);
    for k in 1..=5000i64 {
        let total = ay * 12 + (am - 1) + k * step;
        let (ty, tm) = (
            total.div_euclid(12) as i32,
            (total.rem_euclid(12) + 1) as u32,
        );
        let Some(day) = nth_weekday_in_month(ty, tm, nth_week, weekday_mon0) else {
            continue; // 该月无此 occurrence（如 2 月第 5 个周一）：跳过
        };
        let naive = chrono::NaiveDate::from_ymd_opt(ty, tm, day)?.and_time(time);
        let Some(next) = chrono::Local.from_local_datetime(&naive).single() else {
            continue; // DST 歧义/不存在时刻：跳过该月
        };
        if next.timestamp_millis() > from_ms {
            return Some(next.timestamp_millis());
        }
    }
    None
}

/// 下一重复实例的规划结果（与桌面端 NextInstancePlan 同构）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextInstancePlan {
    pub input: TodoTaskCreateInput,
    /// 下一 due 与原 due 的差值(ms)，start 等派生时间用它对齐
    pub delta_ms: i64,
}

/// 计算下一实例；无规则、无 due 或快进超限返回 None
///
/// 语义（与桌面端 repeat-task.ts 逐字对齐）：
/// - due 序列锚定**原 due_date** 推进，提前完成不改变节奏，
///   长期逾期快进到未来最近的序列点；
/// - start 平移与 due 相同的 delta；子任务仅复制标题与顺序；
/// - 克隆字段：标题/描述/项目/优先级/收藏/重复规则；不复制提醒。
pub fn plan_next_recurring_instance(task: &TodoTask, now_ms: i64) -> Option<NextInstancePlan> {
    if task.repeat_mode == REPEAT_MODE_NONE || task.due_date.is_none() {
        return None;
    }
    let due = task.due_date.unwrap();

    // 结束条件判定（#34）：到期日已越过结束日 → 序列终结，不再生成下一实例；
    // 按次数：param 存剩余次数，本次完成后剩余 0 → 终结（次数语义 = param 减在
    // 每次推进中，count-1=1 时本次是最后一次）。
    if task.repeat_end_type == REPEAT_END_ON_DATE {
        let end_at = task.repeat_end_param;
        if next_candidate_would_exceed(due, end_at) {
            return None;
        }
    } else if task.repeat_end_type == REPEAT_END_AFTER_COUNT {
        // param=1 表示本次完成后序列终结（剩余最后一次）；0/负值防御性终结
        if task.repeat_end_param <= 1 {
            return None;
        }
    }

    // when done 语义（#34）：from_done=1 时序列锚点从原 due 平移到完成时刻
    // （理发式：迟到三周完成，下次仍在完成后一个完整间隔）；
    // 默认 0 锚定原 due——提前完成不改节奏、逾期快进越过 now（旧语义不变）
    let anchor = if task.repeat_from_done != 0 {
        now_ms
    } else {
        due
    };
    let next_due = if task.repeat_from_done != 0 {
        // 完成日锚定：从 now 起推进一个完整步长（掩码星期几在 now 之后命中的
        // 下一个符合周序号对齐的候选），不复用快进（快进会吞掉"完整间隔"）
        next_full_step_from(
            anchor,
            task.repeat_mode,
            task.repeat_after,
            task.repeat_weekdays,
            task.repeat_month_mode,
            task.repeat_nth_week,
        )
    } else {
        next_repeat_at_ex(
            due,
            task.repeat_mode,
            task.repeat_after,
            task.repeat_weekdays,
            task.repeat_month_mode,
            task.repeat_nth_week,
            now_ms,
        )
    }?;
    let delta_ms = next_due - due;
    let shift = |ms: Option<i64>| ms.map(|v| v + delta_ms);
    Some(NextInstancePlan {
        input: TodoTaskCreateInput {
            title: task.title.clone(),
            description: task.description.clone(),
            project_id: task.project_id,
            priority: Some(task.priority),
            status: Some("pending".into()),
            done: Some(0),
            done_at: None,
            due_date: Some(next_due),
            start_date: shift(task.start_date),
            repeat_after: Some(task.repeat_after),
            repeat_mode: Some(task.repeat_mode),
            // 重复规则扩展字段随克隆（同一序列语义延续）
            repeat_weekdays: Some(task.repeat_weekdays),
            repeat_end_type: Some(task.repeat_end_type),
            // 次数型：下一实例剩余次数 -1（本次已消耗一次）
            repeat_end_param: Some(if task.repeat_end_type == REPEAT_END_AFTER_COUNT {
                task.repeat_end_param - 1
            } else {
                task.repeat_end_param
            }),
            repeat_from_done: Some(task.repeat_from_done),
            // 月高级语义随克隆（同一序列延续；非法配置由推进侧回落）
            repeat_month_mode: Some(task.repeat_month_mode),
            repeat_nth_week: Some(task.repeat_nth_week),
            percent_done: None,
            position: None,
            is_favorite: Some(task.is_favorite),
            my_day_date: None,
            // 预计时长随克隆（同一系列语义延续）
            duration_minutes: task.duration_minutes,
        },
        delta_ms,
    })
}

/// 结束日判定：due 当天未越过结束日即仍可推进一次（下次 due 可能仍 ≤ 结束日）
/// 下次推进后再由下一次完成时的本判定收口
fn next_candidate_would_exceed(due_ms: i64, end_ms: i64) -> bool {
    due_ms > end_ms
}

/// when done 语义的完整步长推进：从 from 起推进一个完整间隔（不快进）
///
/// 无掩码：DAILY/WEEKLY/MONTHLY/YEARLY 按日历语义加一个步长；
/// 掩码星期几：从 from 起逐日扫描下一个命中掩码且周序号对齐的日期
/// （首候选即可——完整间隔语义下 from 本身不计入）；
/// 每月第 N 个星期 X：从 from 所在月起按 after 步长取下个周期的 occurrence
/// （当月 occurrence 属于当前周期，即使晚于 from 也不取——完整间隔语义）。
fn next_full_step_from(
    from_ms: i64,
    mode: i32,
    after: i64,
    weekdays: i32,
    month_mode: i32,
    nth_week: i32,
) -> Option<i64> {
    if mode == REPEAT_MODE_WEEKLY && weekdays != 0 {
        let mask = weekdays as u32;
        let n = after.max(1);
        let mut next = chrono::Local.timestamp_millis_opt(from_ms).single()?;
        let anchor_week = (next.num_days_from_ce() / 7) as i64;
        for _ in 0..5000i64 * n {
            next += chrono::Duration::days(1);
            if (mask & weekday_bit(&next)) != 0
                && (((next.num_days_from_ce() / 7) as i64) - anchor_week) % n == 0
            {
                return Some(next.timestamp_millis());
            }
        }
        return None;
    }
    if mode == REPEAT_MODE_MONTHLY
        && month_mode == REPEAT_MONTH_NTH
        && let Some(weekday) = first_weekday_in_mask(weekdays as u32)
        && (1..=6).contains(&nth_week)
    {
        return next_monthly_nth_from(from_ms, after, weekday, nth_week, from_ms);
    }
    // 非法配置回落日号语义（与 next_repeat_at_ex 同口径）
    let step = after.max(1) as u32;
    let mut next = chrono::Local.timestamp_millis_opt(from_ms).single()?;
    match mode {
        REPEAT_MODE_DAILY => next += chrono::Duration::days(step as i64),
        REPEAT_MODE_WEEKLY => next += chrono::Duration::days(7 * step as i64),
        REPEAT_MODE_MONTHLY => advance_calendar_months(&mut next, step as i32),
        REPEAT_MODE_YEARLY => advance_calendar_months(&mut next, 12 * step as i32),
        _ => return None,
    }
    Some(next.timestamp_millis())
}

/// 待克隆到新实例的子任务：过滤软删、按「深度 → position」拓扑序（父先于子，
/// M10 树形随迁的前提）、完成态不带走
///
/// 返回 (uuid, title, position, parent_uuid)：uuid 供插入时把 parent_uuid
/// 重映射到新行的 uuid（克隆出来的树与原树同形）。
pub fn subtasks_to_clone(subtasks: &[TodoSubtask]) -> Vec<(String, String, f64, Option<String>)> {
    let live: Vec<&TodoSubtask> = subtasks.iter().filter(|s| s.is_deleted == 0).collect();
    // 集合内 parent_uuid → 行索引（父不在集合内的引用按顶层处理）
    let in_set: std::collections::HashMap<&str, &TodoSubtask> =
        live.iter().map(|s| (s.uuid.as_str(), *s)).collect();
    // 深度记忆化（父链在集合内逐级上溯；悬空/环按顶层兜底）
    let mut depth_cache: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    fn depth_of(
        s: &TodoSubtask,
        in_set: &std::collections::HashMap<&str, &TodoSubtask>,
        cache: &mut std::collections::HashMap<String, usize>,
        seen: &mut Vec<String>,
    ) -> usize {
        if let Some(d) = cache.get(&s.uuid) {
            return *d;
        }
        if seen.iter().any(|u| u == &s.uuid) {
            return 0; // 脏数据成环：按顶层兜底
        }
        seen.push(s.uuid.clone());
        let d = match s.parent_uuid.as_deref() {
            Some(p) => match in_set.get(p) {
                Some(parent) => 1 + depth_of(parent, in_set, cache, seen),
                None => 0,
            },
            None => 0,
        };
        seen.pop();
        cache.insert(s.uuid.clone(), d);
        d
    }
    let mut with_depth: Vec<(usize, &TodoSubtask)> = live
        .iter()
        .map(|s| {
            let mut seen = Vec::new();
            (depth_of(s, &in_set, &mut depth_cache, &mut seen), *s)
        })
        .collect();
    with_depth.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| {
                a.1.position
                    .partial_cmp(&b.1.position)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.1.id.cmp(&b.1.id))
    });
    with_depth
        .into_iter()
        .map(|(_, s)| {
            (
                s.uuid.clone(),
                s.title.clone(),
                s.position,
                s.parent_uuid.clone(),
            )
        })
        .collect()
}

/// 统一完成命令的结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteTaskResult {
    /// 完成后的任务（done=1 / status="done" / done_at=now）
    pub task: TodoTask,
    /// 重复任务推进生成的下一实例（普通任务为 None）
    pub next_instance: Option<TodoTask>,
}

/// 统一完成任务（三端唯一入口）：
/// - 普通任务：标记 done=1 + done_at=now + status="done"；
/// - 重复任务（repeat_mode>0 且有 due_date）：**单事务内**「创建下一实例
///   （含克隆子任务标题）+ 标记本实例完成」，替代桌面端旧的两步 IPC 编排
///   （先建再标，中间崩溃会丢推进；事务保证原子性）；
/// - 不复制提醒（口径同桌面引擎）。
///
/// 事件在事务提交后发出（Insert todo_tasks ×2 / Insert todo_subtasks ×N /
/// Update todo_tasks），同步引擎与双端缓存照常消费。
// bounded-by-data: 重复实例推进只读本实例的子任务与提醒（按 task_id，十行级）
pub async fn complete_todo_task(pool: &SqlitePool, id: i64) -> CoreResult<CompleteTaskResult> {
    let task: TodoTask = generic_repo::get_by_id(pool, "todo_tasks", id).await?;
    if task.is_deleted == 1 {
        return Err(CoreError::Other(format!(
            "任务 id={id} 已在回收站，无法完成"
        )));
    }
    let now = crate::db::clock::next_ms();

    let plan = if task.done == 1 {
        None // 已完成任务的重复完成是幂等动作（评审 I2），不再推进
    } else {
        plan_next_recurring_instance(&task, now)
    };
    let subtasks_to_copy: Vec<(String, String, f64, Option<String>)> = match &plan {
        None => Vec::new(),
        Some(_) => {
            let rows: Vec<TodoSubtask> =
                sqlx::query_as("SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0")
                    .bind(id)
                    .fetch_all(pool)
                    .await?;
            subtasks_to_clone(&rows)
        }
    };

    // 本实例的存活提醒行：完成实例不再提醒（P1#10）——软删原行，
    // 重复任务的行平移 delta 后克隆到下一实例（系列提醒随实例延续，
    // 「不复制提醒」的旧口径废除）。事件在事务提交后统一发射（下方）。
    // bounded-by-data: 按 task_id 取单任务提醒（个位数）
    // 元组带 is_constant（G2）：持续提醒标记随系列跨实例延续，
    // 否则「吃药」这类持续提醒在完成后就被降级成一次性。
    // 元组带 constant_interval_ms：用户设定的间隔也随系列延续，
    // 下一期不该被重置回默认 5 分钟。
    let old_reminders: Vec<TodoReminder> =
        sqlx::query_as("SELECT * FROM todo_reminders WHERE task_id = ? AND is_deleted = 0")
            .bind(id)
            .fetch_all(pool)
            .await?;
    let new_reminder_ats: Vec<(i64, i32, i64)> = match &plan {
        None => Vec::new(),
        Some(plan) => old_reminders
            .iter()
            .map(|r| {
                (
                    r.remind_at + plan.delta_ms,
                    r.is_constant,
                    r.constant_interval_ms,
                )
            })
            .collect(),
    };
    // 事务内写、提交后发的事件队列（todo_reminders 增删为本命令新增发射点）
    let mut pending_events: Vec<(String, i64, String, DbOp)> = Vec::new();

    let mut tx = pool.begin().await?;
    let mut next_instance: Option<TodoTask> = None;
    if let Some(plan) = &plan {
        let new_uuid = uuid::Uuid::new_v4().to_string();
        let i = &plan.input;
        let created: TodoTask = sqlx::query_as(
            "INSERT INTO todo_tasks (
                uuid, title, description, project_id, priority, status, done, done_at,
                due_date, start_date, repeat_after, repeat_mode,
                repeat_weekdays, repeat_end_type, repeat_end_param, repeat_from_done,
                repeat_month_mode, repeat_nth_week,
                percent_done, position, is_favorite, my_day_date, duration_minutes,
                is_deleted, created_at, updated_at, version
            ) VALUES (?, ?, ?, ?, ?, 'pending', 0, NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, ?, ?, ?, 0, ?, ?, 1)
            RETURNING *",
        )
        .bind(&new_uuid)
        .bind(&i.title)
        .bind(i.description.as_deref())
        .bind(i.project_id)
        .bind(i.priority.unwrap_or(0))
        .bind(i.due_date)
        .bind(i.start_date)
        .bind(i.repeat_after.unwrap_or(0))
        .bind(i.repeat_mode.unwrap_or(0))
        .bind(i.repeat_weekdays.unwrap_or(0))
        .bind(i.repeat_end_type.unwrap_or(0))
        .bind(i.repeat_end_param.unwrap_or(0))
        .bind(i.repeat_from_done.unwrap_or(0))
        .bind(i.repeat_month_mode.unwrap_or(0))
        .bind(i.repeat_nth_week.unwrap_or(0))
        .bind(i.is_favorite.unwrap_or(0))
        .bind(i.my_day_date)
        .bind(i.duration_minutes)
        .bind(now)
        .bind(now)
        .fetch_one(&mut *tx)
        .await?;
        // 子任务克隆（M10：parent_uuid 重映射——uuid_map 记「源 uuid → 新
        // uuid」，插入序已按深度拓扑（父先于子），父行就位后子行即可挂父）
        let mut uuid_map: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for (src_uuid, title, position, parent_uuid) in &subtasks_to_copy {
            let sub_uuid = uuid::Uuid::new_v4().to_string();
            let mapped_parent = parent_uuid
                .as_deref()
                .map(|p| uuid_map.get(p).cloned().unwrap_or_else(|| p.to_string()));
            sqlx::query(
                "INSERT INTO todo_subtasks (uuid, task_id, title, done, done_at, position, parent_uuid, is_deleted, created_at, updated_at, version)
                 VALUES (?, ?, ?, 0, NULL, ?, ?, 0, ?, ?, 1)",
            )
            .bind(&sub_uuid)
            .bind(created.id)
            .bind(title)
            .bind(*position)
            .bind(&mapped_parent)
            .bind(now)
            .bind(now)
            .execute(&mut *tx)
            .await?;
            uuid_map.insert(src_uuid.clone(), sub_uuid);
        }
        // 提醒行平移克隆到下一实例（与 due/start 同 delta；锚点口径一致）。
        // 事件先收集，事务提交后统一发射（提交前发射会让消费者读到未提交数据）
        for (remind_at, is_constant, constant_interval_ms) in &new_reminder_ats {
            let rem_uuid = uuid::Uuid::new_v4().to_string();
            let created_reminder: TodoReminder = sqlx::query_as(
                "INSERT INTO todo_reminders (uuid, task_id, remind_at, is_constant, constant_interval_ms, is_deleted, created_at, updated_at, version)
                 VALUES (?, ?, ?, ?, ?, 0, ?, ?, 1) RETURNING *",
            )
            .bind(&rem_uuid)
            .bind(created.id)
            .bind(*remind_at)
            .bind(*is_constant)
            .bind(*constant_interval_ms)
            .bind(now)
            .bind(now)
            .fetch_one(&mut *tx)
            .await?;
            pending_events.push((
                "todo_reminders".to_string(),
                created_reminder.id,
                created_reminder.uuid.clone(),
                DbOp::Insert,
            ));
        }
        next_instance = Some(created);
    }

    // 完成实例的存活提醒行软删（同事务；事件同样延后到提交后）
    for r in &old_reminders {
        sqlx::query(
            "UPDATE todo_reminders SET is_deleted = 1, deleted_at = ?, updated_at = ?, version = version + 1 WHERE id = ?",
        )
        .bind(now)
        .bind(now)
        .bind(r.id)
        .execute(&mut *tx)
        .await?;
        pending_events.push((
            "todo_reminders".to_string(),
            r.id,
            r.uuid.clone(),
            DbOp::Delete,
        ));
    }

    let done_task: TodoTask = sqlx::query_as(
        "UPDATE todo_tasks SET done = 1, done_at = ?, status = 'done', updated_at = ?, version = version + 1
         WHERE id = ? RETURNING *",
    )
    .bind(now)
    .bind(now)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    // 事件在提交后发出（提交前发出会让消费者读到未提交数据）
    let device_id = generic_repo::current_device_id();
    if let Some(next) = &next_instance {
        // F5 拼音索引：重复任务的下一次实例是裸 INSERT，提交后精确补索引行
        // （失败不阻断业务写；sync_row_or_mark_dirty 置脏，下次查询对账补齐）
        crate::db::search_pinyin::sync_row_or_mark_dirty(
            pool,
            crate::db::search_pinyin::KIND_TASK,
            &next.uuid,
            &next.title,
            "repeat next instance",
        )
        .await;
        emit_todo_event(
            "todo_tasks",
            next.id,
            &next.uuid,
            DbOp::Insert,
            now,
            &device_id,
        );
        // bounded-by-data: 新实例的子任务（克隆树，十行级）
        let sub_rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT id, uuid FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0 ORDER BY position, id",
        )
        .bind(next.id)
        .fetch_all(pool)
        .await?;
        for (sid, suuid) in &sub_rows {
            emit_todo_event("todo_subtasks", *sid, suuid, DbOp::Insert, now, &device_id);
        }
    }
    emit_todo_event(
        "todo_tasks",
        done_task.id,
        &done_task.uuid,
        DbOp::Update,
        now,
        &device_id,
    );
    for (table, record_id, record_uuid, op) in pending_events {
        emit_todo_event(&table, record_id, &record_uuid, op, now, &device_id);
    }

    // 活动日志（F6）：完成动作独立于 update 埋点（complete 是显式语义）；
    // 幂等完成（已 done 再点）不重复记
    if task.done != 1 {
        let _ = crate::api::activity_log_api::log_activity(
            pool,
            done_task.id,
            &done_task.title,
            "complete",
            "{}",
        )
        .await;
    }
    // 重复滚周期双埋点（与子任务提升同构）：原实例记「已滚动下一周期」
    // （target=新实例截止串），新实例记 create(from=repeat) 使其历史可溯源
    if let Some(next) = &next_instance {
        let target = crate::api::business_api::snapshot_dt(next.due_date)
            .as_str()
            .unwrap_or("下一周期")
            .to_string();
        crate::api::business_api::log_target_activity(
            pool,
            done_task.id,
            "repeat_rollover",
            &target,
        )
        .await;
        let _ = crate::api::activity_log_api::log_activity(
            pool,
            next.id,
            &next.title,
            "create",
            &format!(r#"{{"from":"repeat","parent_id":{}}}"#, done_task.id),
        )
        .await;
    }

    Ok(CompleteTaskResult {
        task: done_task,
        next_instance,
    })
}

/// emit DbEvent 辅助（todo_api 本模块；与 generic_repo::emit_event 同构但 pub(crate) 不可跨模块用）
fn emit_todo_event(table: &str, id: i64, uuid: &str, op: DbOp, timestamp: i64, device_id: &str) {
    EVENT_BUS.emit(DbEvent {
        table: table.into(),
        op,
        record_id: id,
        record_uuid: uuid.to_string(),
        payload: None,
        device_id: device_id.to_string(),
        timestamp,
    });
}

// ============================================================================
// 单元测试（引擎纯函数 + complete_todo_task 事务语义；桌面端 repeat-task.test.ts 语义随迁）
// ============================================================================

/// 子任务转独立任务（promote_todo_subtask）引擎测试
#[cfg(test)]
mod promote_subtask_tests {
    use super::*;
    use crate::api::business_api::{create_todo_subtask, create_todo_task, list_todo_tasks};
    use crate::models::business::{ListFilter, TodoSubtaskCreateInput, TodoTaskCreateInput};

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    fn all_filter() -> ListFilter {
        ListFilter {
            page_size: 10_000,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn promote_creates_task_with_parent_context() {
        let pool = setup_db().await;
        let parent = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "父任务".into(),
                project_id: Some(1),
                priority: Some(3),
                due_date: Some(1_700_000_000_000),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let sub = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "独立成长的子任务".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();

        let created = promote_todo_subtask(&pool, sub.id).await.unwrap();
        assert_eq!(created.title, "独立成长的子任务");
        assert_eq!(created.project_id, Some(1));
        assert_eq!(created.priority, 3);
        assert_eq!(created.due_date, Some(1_700_000_000_000));
        assert_eq!(created.done, 0);
        assert_eq!(created.status, "pending");

        // 子任务行已软删（is_deleted=1）且不再出现在父任务子任务列表
        let sub_after: TodoSubtask = generic_repo::get_by_id(&pool, "todo_subtasks", sub.id)
            .await
            .unwrap();
        assert_eq!(sub_after.is_deleted, 1);
    }

    #[tokio::test]
    async fn promote_done_subtask_keeps_done_state() {
        let pool = setup_db().await;
        let parent = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "父".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let sub = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "已完成的子任务".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        toggle_todo_subtask_done(&pool, sub.id, true).await.unwrap();

        let created = promote_todo_subtask(&pool, sub.id).await.unwrap();
        assert_eq!(created.done, 1);
        assert_eq!(created.status, "done");
        assert!(created.done_at.is_some());
    }

    /// M10：promote 带走整棵子孙子树——task_id 改挂新任务，树形（parent_uuid
    /// 链接，深层不变）整体随迁；直接子女提顶层（源行已软删）
    #[tokio::test]
    async fn promote_carries_descendants_to_new_task() {
        let pool = setup_db().await;
        let parent = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "父任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        // a → b → c（promote a）
        let a = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "a".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        let b = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "b".into(),
                position: None,
                parent_uuid: Some(a.uuid.clone()),
            },
        )
        .await
        .unwrap();
        let c = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "c".into(),
                position: None,
                parent_uuid: Some(b.uuid.clone()),
            },
        )
        .await
        .unwrap();

        let created = promote_todo_subtask(&pool, a.id).await.unwrap();

        // 源行软删
        let a_after: TodoSubtask = generic_repo::get_by_id(&pool, "todo_subtasks", a.id)
            .await
            .unwrap();
        assert_eq!(a_after.is_deleted, 1);
        // b/c 改挂新任务；b 提顶层（父 a 已软删），c 的父链接保持指向 b
        let b_after: TodoSubtask = generic_repo::get_by_id(&pool, "todo_subtasks", b.id)
            .await
            .unwrap();
        let c_after: TodoSubtask = generic_repo::get_by_id(&pool, "todo_subtasks", c.id)
            .await
            .unwrap();
        assert_eq!(b_after.task_id, created.id);
        assert_eq!(c_after.task_id, created.id);
        assert_eq!(b_after.parent_uuid, None, "直接子女提顶层（源行已软删）");
        assert_eq!(
            c_after.parent_uuid.as_deref(),
            Some(b.uuid.as_str()),
            "更深层父链接保持 uuid 不变（树形整体随迁）"
        );
        assert_eq!((b_after.is_deleted, c_after.is_deleted), (0, 0));
        // 新任务详情应能看到随迁的两个子任务（树形可追溯）
        let detail = get_todo_task_detail(&pool, created.id).await.unwrap();
        assert_eq!(detail.subtasks.len(), 2);
    }

    #[tokio::test]
    async fn promote_recalls_parent_percent() {
        let pool = setup_db().await;
        let parent = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "进度父".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let s1 = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "甲".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        let _s2 = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "乙".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        toggle_todo_subtask_done(&pool, s1.id, true).await.unwrap();

        let parent_before: TodoTask = generic_repo::get_by_id(&pool, "todo_tasks", parent.id)
            .await
            .unwrap();
        assert_eq!(parent_before.percent_done, 50.0);

        // 转走「甲」后只剩「乙」，percent 重算为 0
        let _ = promote_todo_subtask(&pool, s1.id).await.unwrap();
        let parent_after: TodoTask = generic_repo::get_by_id(&pool, "todo_tasks", parent.id)
            .await
            .unwrap();
        assert_eq!(parent_after.percent_done, 0.0);
    }

    #[tokio::test]
    async fn promote_appends_tail_position() {
        let pool = setup_db().await;
        let t1 = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "现有任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let parent = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "父".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let sub = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: parent.id,
                title: "尾位验证".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();

        let created = promote_todo_subtask(&pool, sub.id).await.unwrap();
        assert!(created.position > t1.position);
        // 新任务出现在默认聚合里
        let all = list_todo_tasks(&pool, &all_filter()).await.unwrap();
        assert!(all.iter().any(|t| t.id == created.id));
    }
}

#[cfg(test)]
mod repeat_tests {
    use super::*;
    use crate::api::business_api::{create_todo_subtask, create_todo_task};
    use crate::db::repository::generic_repo::create_todo_reminder;
    use crate::models::business::TodoReminderCreateInput;
    use crate::models::business::TodoTaskCreateInput;

    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    /// 2026-08-27 本地零点（与桌面用例同一锚点日期）
    fn date_2026_08_27() -> i64 {
        chrono::Local
            .with_ymd_and_hms(2026, 8, 27, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    }

    /// 近端锚点：今天本地零点往前 N 天。complete_* 集成用例的 due 锚点
    /// 必须相对真实时间取（固定历史日期会在真实时间越过序列点后触发
    /// 逾期快进翻倍步进，期望值随日历漂移——测试炸弹）
    fn local_midnight_days_ago(days_ago: i64) -> i64 {
        let now = chrono::Local::now();
        let midnight = chrono::Local
            .with_ymd_and_hms(now.year(), now.month(), now.day(), 0, 0, 0)
            .single()
            .unwrap();
        midnight.timestamp_millis() - days_ago * DAY
    }

    // ---------- #34 重复规则扩展：星期几掩码 / when done / 结束条件 ----------

    fn weekday_of(ms: i64) -> &'static str {
        let d = chrono::Local.timestamp_millis_opt(ms).single().unwrap();
        match d.weekday() {
            chrono::Weekday::Mon => "一",
            chrono::Weekday::Tue => "二",
            chrono::Weekday::Wed => "三",
            chrono::Weekday::Thu => "四",
            chrono::Weekday::Fri => "五",
            chrono::Weekday::Sat => "六",
            chrono::Weekday::Sun => "日",
        }
    }

    #[test]
    fn weekdays_mask_monday_wednesday_friday() {
        // 2026-08-27 是周四；掩码 bit0|bit2|bit4 = 一/三/五（0b10101 = 21）
        let base = date_2026_08_27();
        // 旧语义（无掩码）：每周 → 9/3（周四）
        let plain = next_repeat_at(base, REPEAT_MODE_WEEKLY, 1, base).unwrap();
        assert_eq!(weekday_of(plain), "四");
        // 掩码语义：下一个命中 一/三/五 的日期（从周四起 → 周五 8/28）
        let masked = next_repeat_at_ex(base, REPEAT_MODE_WEEKLY, 1, 0b10101, 0, 0, base).unwrap();
        assert_eq!(weekday_of(masked), "五");
        // 快进口径：now=9/7（周一，掩码内）但序列点须严格 > now →
        // 跳过当天，命中下一个掩码日周三 9/9（与无掩码版本的 > from 语义一致）
        let now_late = base + DAY * 11; // 9/7 周一
        let late = next_repeat_at_ex(base, REPEAT_MODE_WEEKLY, 1, 0b10101, 0, 0, now_late).unwrap();
        assert_eq!(weekday_of(late), "三");
        // now 落在掩码外（9/8 周二）→ 同样命中周三 9/9
        let late2 =
            next_repeat_at_ex(base, REPEAT_MODE_WEEKLY, 1, 0b10101, 0, 0, now_late + DAY).unwrap();
        assert_eq!(weekday_of(late2), "三");
    }

    #[test]
    fn weekdays_mask_every_two_weeks_alignment() {
        // 每两周 + 周三（bit2=4）：周序号 ≡ 锚点周 (mod 2)——
        // 中间那周的周三必须跳过
        let base = date_2026_08_27(); // 周四
        let n = next_repeat_at_ex(base, REPEAT_MODE_WEEKLY, 2, 0b100, 0, 0, base).unwrap();
        assert_eq!(weekday_of(n), "三");
        // 下一个候选：+14 天的周三（8/27 所在周的下一个周三 = 9/2，
        // 但 +2 周对齐要隔一周 → 9/9？逐日扫描：8/26 的周三（锚点周内、<=from 跳过），
        // 9/2 周三（周序号差 1，非 2 的倍数 → 不命中），9/9 周三（差 2 → 命中）
        let n2 = next_repeat_at_ex(n, REPEAT_MODE_WEEKLY, 2, 0b100, 0, 0, n).unwrap();
        let gap_days = (n2 - n) / DAY;
        assert_eq!(gap_days, 14, "每两周掩码推进必须整两周");
        assert_eq!(weekday_of(n2), "三");
    }

    // ---------- #72 每月第 N 个星期 X ----------

    /// 本地时刻构造（月高级语义的时刻沿用断言用）
    fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        chrono::Local
            .with_ymd_and_hms(y, m, d, h, min, 0)
            .single()
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn monthly_nth_second_tuesday() {
        // 每月第 2 个周二 18:00：base = 1/13（1 月第 2 个周二）→ 下一个周期 2/10
        let base = dt(2026, 1, 13, 18, 0);
        let next = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0b10, 1, 2, base).unwrap();
        assert_eq!(next, dt(2026, 2, 10, 18, 0));
        assert_eq!(weekday_of(next), "二");
        // 时刻沿用：base 18:30 → occurrence 同样 18:30
        let base2 = dt(2026, 1, 13, 18, 30);
        let next2 = next_repeat_at_ex(base2, REPEAT_MODE_MONTHLY, 1, 0b10, 1, 2, base2).unwrap();
        assert_eq!(next2, dt(2026, 2, 10, 18, 30));
    }

    #[test]
    fn monthly_nth_last_friday() {
        // 每月最后一个周五：base = 3/27（3 月末个周五）→ 4/24（4 月末个周五）
        let base = dt(2026, 3, 27, 9, 0);
        let next = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0b10000, 1, 6, base).unwrap();
        assert_eq!(next, dt(2026, 4, 24, 9, 0));
        assert_eq!(weekday_of(next), "五");
    }

    #[test]
    fn monthly_nth_fifth_monday_skips_missing_month() {
        // 每月第 5 个周一：base = 6/29（6 月第 5 个周一）→ 7 月无第 5 个周一，
        // 跳过（而非截断成末个周一 7/27）→ 8/31
        let base = dt(2026, 6, 29, 9, 0);
        let next = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0b1, 1, 5, base).unwrap();
        assert_eq!(next, dt(2026, 8, 31, 9, 0));
        assert_eq!(weekday_of(next), "一");
    }

    #[test]
    fn monthly_nth_every_two_months() {
        // 每 2 月第 2 个周二：1/13 → 3/10（2 月整月跳过）
        let base = dt(2026, 1, 13, 18, 0);
        let next = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 2, 0b10, 1, 2, base).unwrap();
        assert_eq!(next, dt(2026, 3, 10, 18, 0));
    }

    #[test]
    fn monthly_nth_invalid_config_falls_back_to_day() {
        // 非法配置（掩码无位 / 序数越界）回落日号语义，序列不断：
        // base = 1/31 → 2/28（advance_calendar_months 截断口径）
        let base = dt(2026, 1, 31, 9, 0);
        let no_mask = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0, 1, 2, base).unwrap();
        assert_eq!(no_mask, dt(2026, 2, 28, 9, 0));
        let bad_nth = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0b10, 1, 9, base).unwrap();
        assert_eq!(bad_nth, dt(2026, 2, 28, 9, 0));
        // month_mode=0 本来就是日号语义（存量行为不变）
        let day_mode = next_repeat_at_ex(base, REPEAT_MODE_MONTHLY, 1, 0b10, 0, 2, base).unwrap();
        assert_eq!(day_mode, dt(2026, 2, 28, 9, 0));
    }

    #[test]
    fn monthly_nth_when_done_full_step_skips_current_cycle() {
        // when done 完整间隔：3/10 完成 → 当月 occurrence（3/10 自身）属于
        // 当前周期不取 → 下一个周期 4/14（4 月第 2 个周二）
        let done_at = dt(2026, 3, 10, 20, 0);
        let next = next_full_step_from(done_at, REPEAT_MODE_MONTHLY, 1, 0b10, 1, 2).unwrap();
        assert_eq!(next, dt(2026, 4, 14, 20, 0));
    }

    #[tokio::test]
    async fn monthly_nth_plan_carries_fields_and_migrates_default() {
        let pool = setup_db().await;
        // 存量迁移回填：0006 以前建的行两列为 0（NOT NULL DEFAULT 0 原地回填）
        let plain = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "普通".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .id;
        let row: TodoTask = generic_repo::get_by_id(&pool, "todo_tasks", plain)
            .await
            .unwrap();
        assert_eq!(row.repeat_month_mode, 0);
        assert_eq!(row.repeat_nth_week, 0);

        // 每月第 2 个周二的任务完成 → 下一实例 due 正确 + 规则字段透传
        let task = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "nth".into(),
                due_date: Some(dt(2026, 1, 13, 18, 0)),
                repeat_mode: Some(REPEAT_MODE_MONTHLY),
                repeat_after: Some(1),
                repeat_weekdays: Some(0b10),
                repeat_month_mode: Some(1),
                repeat_nth_week: Some(2),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let plan = plan_next_recurring_instance(&task, dt(2026, 1, 13, 19, 0)).unwrap();
        let next_due = plan.input.due_date.unwrap();
        assert_eq!(next_due, dt(2026, 2, 10, 18, 0));
        assert_eq!(plan.input.repeat_month_mode, Some(1));
        assert_eq!(plan.input.repeat_nth_week, Some(2));
        assert_eq!(plan.input.repeat_weekdays, Some(0b10));
    }

    #[test]
    fn when_done_anchors_full_step_from_completion() {
        // 理发式：每周任务迟到 20 天完成 → 下一实例 = 完成日 + 7 天（非快进口径）
        let due = date_2026_08_27();
        let task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "理发".into(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: None,
            repeat_after: 1,
            repeat_mode: REPEAT_MODE_WEEKLY,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 1,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        let now = due + DAY * 20;
        let plan = plan_next_recurring_instance(&task, now).unwrap();
        // when done：完整一步 = 完成日 + 7 天（旧语义快进会到 now 之后最近的周四，
        // 即 now+6；两口径同为未来但 when done 不吃快进）
        assert_eq!(plan.input.due_date, Some(now + DAY * 7));
        // 规则扩展字段随克隆
        assert_eq!(plan.input.repeat_from_done, Some(1));
    }

    #[test]
    fn when_done_weekdays_mask_next_masked_day_after_completion() {
        // when done + 掩码：完成日起下一个掩码内的星期几
        let due = date_2026_08_27(); // 周四
        let mut task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "健身".into(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: None,
            repeat_after: 1,
            repeat_mode: REPEAT_MODE_WEEKLY,
            repeat_weekdays: 0b10101, // 一/三/五
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 1,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        // 周六完成（8/29 是周六）→ 下一个一是 8/31
        let now = due + DAY * 2;
        let plan = plan_next_recurring_instance(&task, now).unwrap();
        assert_eq!(weekday_of(plan.input.due_date.unwrap()), "一");
        // 掩码随克隆
        assert_eq!(plan.input.repeat_weekdays, Some(0b10101));
        let _ = &mut task;
    }

    #[test]
    fn end_on_date_terminates_sequence() {
        let due = date_2026_08_27();
        // 结束日 = due + 3 天：due 未越过 → 可再推进一次；下一实例 due（+7 天）
        // 已超结束日 → 下次完成时终结
        let task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "短期".into(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: None,
            repeat_after: 1,
            repeat_mode: REPEAT_MODE_DAILY,
            repeat_weekdays: 0,
            repeat_end_type: REPEAT_END_ON_DATE,
            repeat_end_param: due + DAY * 3,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        let plan = plan_next_recurring_instance(&task, due).unwrap();
        assert_eq!(plan.input.due_date, Some(due + DAY));
        // 已越过结束日 → 终结
        let mut overdue = task.clone();
        overdue.due_date = Some(due + DAY * 10);
        assert!(plan_next_recurring_instance(&overdue, due + DAY * 10).is_none());
    }

    #[test]
    fn end_after_count_decrements_and_terminates() {
        let due = date_2026_08_27();
        let task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "三次".into(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: None,
            repeat_after: 1,
            repeat_mode: REPEAT_MODE_DAILY,
            repeat_weekdays: 0,
            repeat_end_type: REPEAT_END_AFTER_COUNT,
            repeat_end_param: 3,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        // 3 → 2（还有下一实例）
        let p1 = plan_next_recurring_instance(&task, due).unwrap();
        assert_eq!(p1.input.repeat_end_param, Some(2));
        // param=1：本次完成后终结
        let mut last = task.clone();
        last.repeat_end_param = 1;
        assert!(plan_next_recurring_instance(&last, due).is_none());
    }

    // ---------- next_repeat_at / plan_next_recurring_instance 纯函数 ----------

    #[test]
    fn daily_advances_one_day() {
        let due = date_2026_08_27();
        let next = next_repeat_at(due, REPEAT_MODE_DAILY, 1, due - DAY).unwrap();
        assert_eq!(next, due + DAY);
    }

    #[test]
    fn weekly_early_completion_keeps_cadence() {
        // 提前完成（from 在 due 之前）：第一步仍按原排程推进
        let due = date_2026_08_27() + 5 * DAY;
        let next = next_repeat_at(due, REPEAT_MODE_WEEKLY, 1, date_2026_08_27()).unwrap();
        assert_eq!(next, due + 7 * DAY);
    }

    #[test]
    fn daily_overdue_fast_forwards_past_now() {
        // 已逾期 16 天：快进到 now 之后最近的一次
        let due = date_2026_08_27() - 16 * DAY;
        let now = date_2026_08_27();
        let next = next_repeat_at(due, REPEAT_MODE_DAILY, 1, now).unwrap();
        assert_eq!(next, now + DAY);
    }

    #[test]
    fn monthly_month_end_clamps_to_short_month() {
        // 1/31 → 2/28（日号超过目标月天数时截断到月末）
        let jan31 = chrono::Local
            .with_ymd_and_hms(2026, 1, 31, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis();
        let next = next_repeat_at(jan31, REPEAT_MODE_MONTHLY, 1, jan31).unwrap();
        let d = chrono::Local.timestamp_millis_opt(next).single().unwrap();
        assert_eq!((d.month(), d.day()), (2, 28));
    }

    #[test]
    fn monthly_clamped_chain_does_not_bounce_back() {
        // 截断后链式推进不回弹：1/31 → 2/28 → 3/28
        let jan31 = chrono::Local
            .with_ymd_and_hms(2026, 1, 31, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis();
        let feb = next_repeat_at(jan31, REPEAT_MODE_MONTHLY, 1, jan31).unwrap();
        let mar = next_repeat_at(feb, REPEAT_MODE_MONTHLY, 1, feb).unwrap();
        let d = chrono::Local.timestamp_millis_opt(mar).single().unwrap();
        assert_eq!((d.month(), d.day()), (3, 28));
    }

    #[test]
    fn yearly_leap_day_clamps_to_feb_28() {
        // 闰日 2024-02-29 推进一年 → 2025-02-28（而非滚到 03-01）
        let leap = chrono::Local
            .with_ymd_and_hms(2024, 2, 29, 0, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis();
        let next = next_repeat_at(
            leap,
            REPEAT_MODE_YEARLY,
            1,
            chrono::Local
                .with_ymd_and_hms(2024, 6, 1, 0, 0, 0)
                .single()
                .unwrap()
                .timestamp_millis(),
        )
        .unwrap();
        let d = chrono::Local.timestamp_millis_opt(next).single().unwrap();
        assert_eq!((d.year(), d.month(), d.day()), (2025, 2, 28));
    }

    #[test]
    fn plan_none_for_no_rule_or_no_due() {
        let task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "任务".into(),
            description: None,
            project_id: None,
            priority: 0,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: None,
            start_date: None,
            repeat_after: 1,
            repeat_mode: 0,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 0,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        assert!(plan_next_recurring_instance(&task, 0).is_none());
        let mut t2 = task.clone();
        t2.repeat_mode = REPEAT_MODE_DAILY;
        assert!(plan_next_recurring_instance(&t2, 0).is_none());
    }

    #[test]
    fn plan_clones_fields_resets_done_and_shifts_start() {
        let due = date_2026_08_27();
        let task = TodoTask {
            id: 1,
            uuid: "u".into(),
            title: "晨会".into(),
            description: Some("站会".into()),
            project_id: Some(5),
            priority: 2,
            status: "pending".into(),
            done: 0,
            done_at: None,
            due_date: Some(due),
            start_date: Some(due - DAY),
            repeat_after: 1,
            repeat_mode: REPEAT_MODE_DAILY,
            repeat_weekdays: 0,
            repeat_end_type: 0,
            repeat_end_param: 0,
            repeat_from_done: 0,
            repeat_month_mode: 0,
            repeat_nth_week: 0,
            percent_done: 0.0,
            position: 0.0,
            is_favorite: 1,
            my_day_date: None,
            duration_minutes: None,
            is_deleted: 0,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        };
        let now = due - DAY;
        let plan = plan_next_recurring_instance(&task, now).unwrap();
        assert_eq!(plan.input.due_date, Some(due + DAY));
        assert_eq!(plan.delta_ms, DAY);
        assert_eq!(plan.input.start_date, Some(due));
        assert_eq!(plan.input.status.as_deref(), Some("pending"));
        assert_eq!(plan.input.done, Some(0));
        assert_eq!(plan.input.done_at, None);
        assert_eq!(plan.input.title, "晨会");
        assert_eq!(plan.input.description.as_deref(), Some("站会"));
        assert_eq!(plan.input.project_id, Some(5));
        assert_eq!(plan.input.priority, Some(2));
        assert_eq!(plan.input.is_favorite, Some(1));
        assert_eq!(plan.input.repeat_mode, Some(REPEAT_MODE_DAILY));
        // my_day_date 不带入下一实例（新实例不属于任何一天的我的一天）
        assert_eq!(plan.input.my_day_date, None);
    }

    #[test]
    fn subtasks_to_clone_filters_soft_deleted_and_sorts() {
        let rows = vec![
            subtask_row(3, "丙", 2.0, 0),
            subtask_row(1, "甲", 0.0, 0),
            subtask_row(2, "乙", 1.0, 1),
        ];
        let cloned = subtasks_to_clone(&rows);
        assert_eq!(
            cloned,
            vec![
                ("s1".to_string(), "甲".to_string(), 0.0, None),
                ("s3".to_string(), "丙".to_string(), 2.0, None),
            ]
        );
    }

    #[test]
    fn subtasks_to_clone_orders_parents_before_children_and_keeps_parent_link() {
        // 树：甲 → 乙 → 丙（输入顺序故意打乱：孙子在前）
        let mut grandchild = subtask_row(3, "孙", 0.0, 0);
        grandchild.parent_uuid = Some("s2".into());
        let mut child = subtask_row(2, "子", 1.0, 0);
        child.parent_uuid = Some("s1".into());
        let parent = subtask_row(1, "父", 0.0, 0);
        let rows = vec![grandchild, child, parent];

        let cloned = subtasks_to_clone(&rows);
        assert_eq!(
            cloned,
            vec![
                ("s1".to_string(), "父".to_string(), 0.0, None),
                (
                    "s2".to_string(),
                    "子".to_string(),
                    1.0,
                    Some("s1".to_string())
                ),
                (
                    "s3".to_string(),
                    "孙".to_string(),
                    0.0,
                    Some("s2".to_string())
                ),
            ],
            "克隆序必须拓扑（父先于子），parent_uuid 供插入时重映射"
        );
    }

    #[test]
    fn subtasks_to_clone_dangling_parent_counts_as_top_level() {
        // 父不在集合内（软删/悬空）：按顶层处理，不伪造父引用
        let mut orphan = subtask_row(2, "孤儿", 0.0, 0);
        orphan.parent_uuid = Some("s-gone".into());
        let rows = vec![orphan, subtask_row(1, "顶层", 0.0, 0)];
        let cloned = subtasks_to_clone(&rows);
        assert_eq!(
            cloned,
            vec![
                ("s1".to_string(), "顶层".to_string(), 0.0, None),
                (
                    "s2".to_string(),
                    "孤儿".to_string(),
                    0.0,
                    Some("s-gone".to_string())
                ),
            ]
        );
    }

    fn subtask_row(id: i64, title: &str, position: f64, is_deleted: i32) -> TodoSubtask {
        TodoSubtask {
            id,
            uuid: format!("s{id}"),
            task_id: 1,
            title: title.into(),
            done: 0,
            done_at: None,
            position,
            parent_uuid: None,
            is_deleted,
            created_at: 0,
            updated_at: 0,
            deleted_at: None,
            version: 1,
        }
    }

    // ---------- complete_todo_task 事务语义（内存库集成） ----------

    #[tokio::test]
    async fn complete_plain_task_marks_done_without_next_instance() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "普通任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let result = complete_todo_task(&pool, t.id).await.unwrap();
        assert!(result.next_instance.is_none());
        assert_eq!(result.task.done, 1);
        assert_eq!(result.task.status, "done");
        assert!(result.task.done_at.is_some());
    }

    #[tokio::test]
    async fn complete_recurring_creates_next_instance_with_cloned_subtasks() {
        let pool = setup_db().await;
        let due = local_midnight_days_ago(1) + 7 * DAY;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "每周任务".into(),
                due_date: Some(due),
                repeat_mode: Some(REPEAT_MODE_WEEKLY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        create_todo_subtask(
            &pool,
            &crate::models::business::TodoSubtaskCreateInput {
                task_id: t.id,
                title: "子任务甲".into(),
                position: Some(0.0),
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        create_todo_subtask(
            &pool,
            &crate::models::business::TodoSubtaskCreateInput {
                task_id: t.id,
                title: "子任务乙".into(),
                position: Some(1.0),
                parent_uuid: None,
            },
        )
        .await
        .unwrap();

        let result = complete_todo_task(&pool, t.id).await.unwrap();
        let next = result.next_instance.expect("应生成下一实例");
        assert_eq!(next.title, "每周任务");
        assert_eq!(next.due_date, Some(due + 7 * DAY));
        assert_eq!(next.done, 0);
        assert_eq!(next.status, "pending");

        // 本实例已标记完成
        assert_eq!(result.task.done, 1);
        assert_eq!(result.task.status, "done");

        // 子任务标题克隆到新实例，完成态重置
        let subs: Vec<TodoSubtask> = sqlx::query_as(
            "SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0 ORDER BY position",
        )
        .bind(next.id)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].title, "子任务甲");
        assert_eq!(subs[1].title, "子任务乙");
        assert!(subs.iter().all(|s| s.done == 0));
    }

    /// M10：重复任务的子任务树随实例克隆——拓扑序插入 + parent_uuid 重映射
    /// （克隆出来的乙.parent_uuid 指向新甲的 uuid，而非原甲的 uuid）
    #[tokio::test]
    async fn complete_recurring_clones_subtask_tree_with_remapped_parents() {
        let pool = setup_db().await;
        let due = local_midnight_days_ago(1);
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "周任务".into(),
                due_date: Some(due),
                repeat_mode: Some(REPEAT_MODE_WEEKLY),
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        // 树：甲 → 乙 → 丙（原行 uuid 由 create 生成）
        let jia = create_todo_subtask(
            &pool,
            &crate::models::business::TodoSubtaskCreateInput {
                task_id: t.id,
                title: "甲".into(),
                position: Some(0.0),
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        let yi = create_todo_subtask(
            &pool,
            &crate::models::business::TodoSubtaskCreateInput {
                task_id: t.id,
                title: "乙".into(),
                position: Some(0.0),
                parent_uuid: Some(jia.uuid.clone()),
            },
        )
        .await
        .unwrap();
        create_todo_subtask(
            &pool,
            &crate::models::business::TodoSubtaskCreateInput {
                task_id: t.id,
                title: "丙".into(),
                position: Some(0.0),
                parent_uuid: Some(yi.uuid.clone()),
            },
        )
        .await
        .unwrap();

        let result = complete_todo_task(&pool, t.id).await.unwrap();
        let next = result.next_instance.expect("应生成下一实例");

        let subs: Vec<TodoSubtask> =
            sqlx::query_as("SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0")
                .bind(next.id)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(subs.len(), 3, "三层树应整体克隆");
        let new_jia = subs.iter().find(|s| s.title == "甲").expect("甲");
        let new_yi = subs.iter().find(|s| s.title == "乙").expect("乙");
        let new_bing = subs.iter().find(|s| s.title == "丙").expect("丙");
        assert_eq!(new_jia.parent_uuid, None, "克隆甲的父引用应保持顶层");
        assert_eq!(
            new_yi.parent_uuid.as_deref(),
            Some(new_jia.uuid.as_str()),
            "克隆乙的父引用必须重映射到新甲的 uuid（而非原甲 uuid={}）",
            jia.uuid
        );
        assert_eq!(
            new_bing.parent_uuid.as_deref(),
            Some(new_yi.uuid.as_str()),
            "克隆丙的父引用必须重映射到新乙的 uuid"
        );
    }

    #[tokio::test]
    async fn complete_idempotent_on_done_task_does_not_advance() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "重复任务".into(),
                due_date: Some(local_midnight_days_ago(1)),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let first = complete_todo_task(&pool, t.id).await.unwrap();
        assert!(first.next_instance.is_some());
        // 对已完成任务再完成：幂等，不重复推进
        let second = complete_todo_task(&pool, t.id).await.unwrap();
        assert!(second.next_instance.is_none());

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM todo_tasks WHERE is_deleted = 0")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 2, "两次完成后应有且只有 1 个下一实例");
    }

    #[tokio::test]
    async fn complete_recurring_logs_rollover_and_origin_trails() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "滚周期任务".into(),
                due_date: Some(local_midnight_days_ago(1)),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let res = complete_todo_task(&pool, t.id).await.unwrap();
        let next = res.next_instance.expect("应生成下一实例");

        // 原实例侧：repeat_rollover 轨迹，target=新实例截止的本地时刻串
        let old_rows = crate::api::activity_log_api::list_task_activity(&pool, t.id, None)
            .await
            .unwrap();
        let roll = old_rows
            .iter()
            .find(|r| r.action == "repeat_rollover")
            .expect("原实例应有滚周期轨迹");
        let detail: serde_json::Value = serde_json::from_str(&roll.detail).unwrap();
        let expect_target = {
            use chrono::TimeZone;
            chrono::Local
                .timestamp_millis_opt(next.due_date.unwrap())
                .single()
                .unwrap()
                .format("%Y-%m-%d %H:%M")
                .to_string()
        };
        assert_eq!(detail["target"].as_str().unwrap(), expect_target);

        // 新实例侧：create(from=repeat) 使其历史可溯源到上一实例
        let new_rows = crate::api::activity_log_api::list_task_activity(&pool, next.id, None)
            .await
            .unwrap();
        let born = new_rows
            .iter()
            .find(|r| r.action == "create")
            .expect("新实例应有 create 轨迹");
        let born_detail: serde_json::Value = serde_json::from_str(&born.detail).unwrap();
        assert_eq!(born_detail["from"].as_str().unwrap(), "repeat");
        assert_eq!(born_detail["parent_id"].as_i64().unwrap(), t.id);

        // 幂等再完成：不再滚、不重复记
        complete_todo_task(&pool, t.id).await.unwrap();
        let after = crate::api::activity_log_api::list_task_activity(&pool, t.id, None)
            .await
            .unwrap();
        assert_eq!(
            after
                .iter()
                .filter(|r| r.action == "repeat_rollover")
                .count(),
            1,
            "重复完成不得叠加滚周期轨迹"
        );
    }

    #[tokio::test]
    async fn complete_trashed_task_is_rejected() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "回收站任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        sqlx::query("UPDATE todo_tasks SET is_deleted = 1 WHERE id = ?")
            .bind(t.id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(complete_todo_task(&pool, t.id).await.is_err());
    }

    // ---------- 完成时提醒行处置（P1#10 修复：完成实例不再提醒） ----------

    /// 本实例的存活提醒行（详情/克隆共用口径：is_deleted=0）
    // bounded-by-data: 单任务存活提醒（个位数）
    async fn live_reminders(pool: &SqlitePool, task_id: i64) -> Vec<TodoReminder> {
        sqlx::query_as(
            "SELECT * FROM todo_reminders WHERE task_id = ? AND is_deleted = 0 ORDER BY remind_at, id",
        )
        .bind(task_id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn complete_plain_task_soft_deletes_live_reminders() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "带提醒的普通任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: chrono::Utc::now().timestamp_millis() + HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();

        let result = complete_todo_task(&pool, t.id).await.unwrap();
        assert_eq!(result.task.done, 1);
        // 完成实例不再提醒：行软删（保留可审计，恢复任务不会复活已过期提醒）
        assert!(
            live_reminders(&pool, t.id).await.is_empty(),
            "完成实例的存活提醒行应被软删"
        );
        let soft_deleted: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM todo_reminders WHERE task_id = ? AND is_deleted = 1",
        )
        .bind(t.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(soft_deleted, 1, "行应软删而非物理删除");
    }

    #[tokio::test]
    async fn complete_recurring_shifts_reminders_to_next_instance_by_delta() {
        let pool = setup_db().await;
        // 昨天零点 due：真实时间未越过序列点，delta 恒 = 一个步长（7 天）
        let due = local_midnight_days_ago(1);
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "每周任务".into(),
                due_date: Some(due),
                repeat_mode: Some(REPEAT_MODE_WEEKLY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        // due 前一天的 9 点提醒（提醒时间先于 due 的常态场景）
        let remind_at = due - DAY + 9 * HOUR;
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();

        let result = complete_todo_task(&pool, t.id).await.unwrap();
        let next = result.next_instance.expect("应生成下一实例");
        // 本实例行软删；下一实例按 delta 平移得到新行（系列提醒延续）
        assert!(
            live_reminders(&pool, t.id).await.is_empty(),
            "完成实例的提醒行应软删"
        );
        let next_rows = live_reminders(&pool, next.id).await;
        assert_eq!(next_rows.len(), 1, "下一实例应有一条平移后的提醒行");
        assert_eq!(next_rows[0].remind_at, remind_at + 7 * DAY);
    }

    #[tokio::test]
    async fn complete_idempotent_second_run_keeps_next_instance_reminders() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "重复任务".into(),
                due_date: Some(local_midnight_days_ago(1)),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: local_midnight_days_ago(1) - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();

        let first = complete_todo_task(&pool, t.id).await.unwrap();
        let next = first.next_instance.unwrap();
        // 已完成任务的重复完成：幂等，不重复推进——下一实例的提醒行不被二次复制
        let _ = complete_todo_task(&pool, t.id).await.unwrap();
        assert_eq!(
            live_reminders(&pool, next.id).await.len(),
            1,
            "幂等完成不应再复制提醒行"
        );
    }

    #[test]
    fn todo_task_create_input_has_default() {
        // TodoTaskCreateInput 需实现 Default 供测试 ..Default::default() 使用
        let input: TodoTaskCreateInput = Default::default();
        assert_eq!(input.title, "");
    }
}

// ============================================================================
// 任务一键复制（#37 小而美批次；Vikunja Duplicate / SP+Focalboard Ctrl+D 同款）
// ============================================================================

/// 复制任务：克隆标题/描述/项目/优先级/状态/截止/开始/收藏/重复规则/子任务（标题+顺序，完成态重置）；
/// 不复制提醒/标签/评论/关联/My Day（新实例是独立内容，社交性字段不带走）。
/// 新 position 追加到原任务之后（同项目内紧邻原任务的复制体可感知）。
pub async fn duplicate_todo_task(pool: &SqlitePool, id: i64) -> CoreResult<TodoTask> {
    let src: TodoTask = generic_repo::get_by_id(pool, "todo_tasks", id).await?;
    let subtasks: Vec<TodoSubtask> = sqlx::query_as(
        "SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0 ORDER BY position, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let now = crate::db::clock::next_ms();
    let new_uuid = uuid::Uuid::new_v4().to_string();
    // position 落在原任务后 +1（列表手动排序下复制体紧邻原任务）
    let new_position = src.position + 1.0;

    let mut tx = pool.begin().await?;
    let created: TodoTask = sqlx::query_as(
        "INSERT INTO todo_tasks (
            uuid, title, description, project_id, priority, status, done, done_at,
            due_date, start_date, repeat_after, repeat_mode,
            repeat_weekdays, repeat_end_type, repeat_end_param, repeat_from_done,
            repeat_month_mode, repeat_nth_week,
            percent_done, position, is_favorite, my_day_date, duration_minutes,
            is_deleted, created_at, updated_at, version
        ) VALUES (?, ?, ?, ?, ?, 'pending', 0, NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, NULL, ?, 0, ?, ?, 1)
        RETURNING *",
    )
    .bind(&new_uuid)
    .bind(format!("{}（副本）", src.title))
    .bind(src.description.as_deref())
    .bind(src.project_id)
    .bind(src.priority)
    .bind(src.due_date)
    .bind(src.start_date)
    .bind(src.repeat_after)
    .bind(src.repeat_mode)
    .bind(src.repeat_weekdays)
    .bind(src.repeat_end_type)
    .bind(src.repeat_end_param)
    .bind(src.repeat_from_done)
    .bind(src.repeat_month_mode)
    .bind(src.repeat_nth_week)
    .bind(new_position)
    .bind(src.is_favorite)
    .bind(src.duration_minutes)
    .bind(now)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    for s in &subtasks {
        let sub_uuid = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO todo_subtasks (uuid, task_id, title, done, done_at, position, is_deleted, created_at, updated_at, version)
             VALUES (?, ?, ?, 0, NULL, ?, 0, ?, ?, 1)",
        )
        .bind(&sub_uuid)
        .bind(created.id)
        .bind(&s.title)
        .bind(s.position)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    // F5 拼音索引：复制任务是裸 INSERT，提交后精确补索引行
    // （失败不阻断业务写；sync_row_or_mark_dirty 置脏，下次查询对账补齐）
    crate::db::search_pinyin::sync_row_or_mark_dirty(
        pool,
        crate::db::search_pinyin::KIND_TASK,
        &created.uuid,
        &created.title,
        "duplicate task",
    )
    .await;

    emit_todo_event(
        "todo_tasks",
        created.id,
        &created.uuid,
        DbOp::Insert,
        now,
        "",
    );
    Ok(created)
}

#[cfg(test)]
mod duplicate_tests {
    use super::*;
    use crate::api::business_api::{create_todo_subtask, create_todo_task};
    use crate::models::business::{TodoSubtaskCreateInput, TodoTaskCreateInput};

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    #[tokio::test]
    async fn duplicate_clones_fields_and_subtasks_resets_done() {
        let pool = setup_db().await;
        let src = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "周报".into(),
                description: Some("模板内容".into()),
                project_id: None,
                priority: Some(3),
                status: None,
                done: None,
                done_at: None,
                due_date: Some(1_800_000_000_000),
                start_date: None,
                repeat_after: Some(1),
                repeat_mode: Some(1),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_month_mode: None,
                repeat_nth_week: None,
                percent_done: None,
                position: None,
                is_favorite: Some(1),
                my_day_date: None,
                duration_minutes: Some(90),
            },
        )
        .await
        .unwrap();
        create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: src.id,
                title: "步骤一".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();

        let copy = duplicate_todo_task(&pool, src.id).await.unwrap();
        // 标题加副本后缀；其余内容字段克隆
        assert_eq!(copy.title, "周报（副本）");
        assert_eq!(copy.description.as_deref(), Some("模板内容"));
        assert_eq!(copy.priority, 3);
        assert_eq!(copy.due_date, src.due_date);
        assert_eq!(copy.repeat_mode, 1);
        assert_eq!(copy.is_favorite, 1);
        // 预计时长随副本（任务内容属性，非社交性字段）
        assert_eq!(copy.duration_minutes, Some(90));
        // 新实例未完成、独立 uuid、position 紧邻原任务
        assert_eq!(copy.done, 0);
        assert_ne!(copy.uuid, src.uuid);
        assert!((copy.position - src.position - 1.0).abs() < 1e-9);

        // 子任务复制标题（完成态重置；新 task_id）
        let subs: Vec<TodoSubtask> =
            sqlx::query_as("SELECT * FROM todo_subtasks WHERE task_id = ? AND is_deleted = 0")
                .bind(copy.id)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].title, "步骤一");
        assert_eq!(subs[0].done, 0);
    }
}

// ============================================================================
// 提醒轮询共享口径（桌面 notification_scheduler + 移动 events 双端复用）
// ============================================================================

/// 到期提醒行（轮询扫描口径统一提取）：
/// `is_deleted=0 AND remind_at <= now AND now - remind_at <= 24h`，
/// 且**任务未完成、未进回收站**（P1#10 修复：已完成实例不再提醒——
/// 完成命令已软删其提醒行，此处过滤兜住历史遗留与云同步落库的僵尸行）。
///
/// limit 传批次上限（防陈旧堆积一次性轰炸，调用方各自常量）。
pub async fn list_due_reminders(
    pool: &SqlitePool,
    now_ms: i64,
    window_ms: i64,
    limit: i64,
) -> CoreResult<Vec<DueReminderRow>> {
    let rows = sqlx::query_as::<_, DueReminderRow>(
        "SELECT r.id, r.task_id, t.title, r.remind_at, r.is_constant, r.constant_interval_ms \
         FROM todo_reminders r \
         JOIN todo_tasks t ON t.id = r.task_id \
         WHERE r.is_deleted = 0 AND t.is_deleted = 0 AND t.done = 0 \
           AND r.remind_at <= ?1 AND ?1 - r.remind_at <= ?2 \
         ORDER BY r.remind_at ASC LIMIT ?3",
    )
    .bind(now_ms)
    .bind(window_ms)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// 到期提醒行（id/标题/时刻/持续标记/间隔——两壳通知通道的最小载荷）
#[derive(Debug, Clone, sqlx::FromRow, Serialize, Deserialize)]
pub struct DueReminderRow {
    pub id: i64,
    pub task_id: i64,
    pub title: String,
    pub remind_at: i64,
    /// 持续提醒标记：1 = 未完成则间隔顺延重排（两壳据此加「完成」action 与文案）
    pub is_constant: i32,
    /// 持续提醒间隔（毫秒）：两壳通知正文展示 + 推迟时随行传递（不回落默认）
    pub constant_interval_ms: i64,
}

/// 持续提醒默认顺延间隔（G2）：到期后任务仍未完成时，隔 5 分钟再次提醒。
///
/// 0002 迁移起间隔改为行级可配（[`DueReminderRow::constant_interval_ms`]），
/// 本常量只作为新建行的默认值与老数据回落值保留。
pub const CONSTANT_REARM_INTERVAL_MS: i64 = crate::models::business::DEFAULT_CONSTANT_INTERVAL_MS;

/// 到期后的提醒处置（原桌面端前端 JS 续排逻辑下沉引擎，窗口隐藏也照常）：
///
/// - 持续提醒（G2，`is_constant = 1`）：任务存活且未完成 → 同一行按
///   [`DueReminderRow::constant_interval_ms`]（默认 5 分钟，写入侧已钳制）
///   顺延重排（**不软删、不克隆**）：删旧建新会
///   在云同步下产生 uuid 漂移与僵尸行，原地 UPDATE 更稳，且天然不带雪球
///   ——优先级高于重复续排（重复任务的持续提醒在**本实例内**反复提醒，
///   完成时才由完成命令把存活行平移到下一实例）；
/// - 重复任务：删旧建新排下一次（锚点 = 原 remind_at 快进越过 now，不漂移）；
/// - 防雪球守卫：任务已存在**其他**未来提醒（推迟产物或用户手排）时只清理
///   不克隆，避免「原系列 + 推迟系列」平行滚动；
/// - 非重复任务 / 已删任务：只清理不续排；
/// - 全部软删/新建语义与前端 snooze 相同（todo_reminders 除持续顺延外无 update 路径）。
///
/// 返回值仅供调试/日志，失败由调用方决定是否静默。
pub async fn advance_fired_reminder(
    pool: &SqlitePool,
    reminder: &DueReminderRow,
) -> CoreResult<bool> {
    let now = crate::db::clock::next_ms();

    // 行已消失（并发清理/用户手删）：软删幂等跳过（软删 UPDATE 无行不报错）
    let task: Option<TodoTask> = sqlx::query_as("SELECT * FROM todo_tasks WHERE id = ?")
        .bind(reminder.task_id)
        .fetch_optional(pool)
        .await?;
    let Some(task) = task else {
        return Ok(false);
    };

    // 原行（顺延/软删都作用于它；行不存在时调用方轮询幂等重扫）
    let row: Option<TodoReminder> =
        sqlx::query_as("SELECT * FROM todo_reminders WHERE id = ? AND is_deleted = 0")
            .bind(reminder.id)
            .fetch_optional(pool)
            .await?;

    // ① 持续提醒分支：未完成 → 同一行顺延，本轮到此为止
    // 间隔取行级配置（读库后的 row 最新值；越界/脏值就地归一），
    // 不再用写死的 5 分钟——用户可按时长档位调整提醒节奏
    if reminder.is_constant != 0 && task.is_deleted == 0 && task.done == 0 {
        let Some(row) = row else {
            return Ok(false);
        };
        let interval_ms =
            crate::models::business::clamp_constant_interval_ms(row.constant_interval_ms);
        return rearm_constant_reminder(pool, &row, now + interval_ms, now).await;
    }

    // ② 既有路径：重复任务删旧建新续排；非重复/已完成/已删只清理
    // 续排判定：任务存活且未完成、带重复规则、能算出下一次
    let next = if task.is_deleted == 0 && task.done == 0 {
        next_repeat_at_ex(
            reminder.remind_at,
            task.repeat_mode,
            task.repeat_after,
            task.repeat_weekdays,
            task.repeat_month_mode,
            task.repeat_nth_week,
            now,
        )
    } else {
        None
    };

    // 软删原行（删旧；行不存在时 UPDATE 静默无操作——调用方轮询幂等重扫）
    if let Some(row) = row {
        soft_delete_reminder_row(pool, &row, now).await?;
    }

    let Some(next) = next else {
        return Ok(false); // 非重复/已完成/已删：只清理不续排
    };

    // 防雪球：本行不再是唯一排程时只清理不克隆
    let has_other_future: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM todo_reminders \
         WHERE task_id = ? AND is_deleted = 0 AND remind_at > ? AND id != ?",
    )
    .bind(reminder.task_id)
    .bind(now)
    .bind(reminder.id)
    .fetch_one(pool)
    .await?;
    if has_other_future > 0 {
        return Ok(false);
    }

    generic_repo::create_todo_reminder(
        pool,
        &TodoReminderCreateInput {
            task_id: reminder.task_id,
            remind_at: next,
            // 持续标记随系列传递：重复任务的持续提醒在下一实例继续生效
            is_constant: reminder.is_constant,
            // 用户设定的间隔同样随系列传递（不回落默认 5 分钟）
            constant_interval_ms: reminder.constant_interval_ms,
        },
    )
    .await?;
    Ok(true)
}

/// 持续提醒顺延（G2）：原地把 `remind_at` 推到 `next_at` + Update 事件。
///
/// 锚点取 `now + 间隔` 而非「原 remind_at + 间隔」：应用离线数小时后补扫时
/// 不会连发（否则 24h 窗口内的陈旧行会按一个间隔批量补给用户）。
async fn rearm_constant_reminder(
    pool: &SqlitePool,
    row: &TodoReminder,
    next_at: i64,
    now_ms: i64,
) -> CoreResult<bool> {
    sqlx::query(
        "UPDATE todo_reminders SET remind_at = ?, updated_at = ?, version = version + 1 WHERE id = ?",
    )
    .bind(next_at)
    .bind(now_ms)
    .bind(row.id)
    .execute(pool)
    .await?;
    let device_id = generic_repo::current_device_id();
    EVENT_BUS.emit(DbEvent::update(
        "todo_reminders",
        row.id,
        &row.uuid,
        serde_json::json!({ "remind_at": next_at }),
        &device_id,
    ));
    Ok(true)
}

/// 软删单条提醒行 + Delete 事件（todo_api 本模块内联写法；与
/// generic_repo::soft_delete_by_id 同构——该函数按表名拼接 SQL，
/// 这里直接绑定免 format）
async fn soft_delete_reminder_row(
    pool: &SqlitePool,
    row: &TodoReminder,
    now_ms: i64,
) -> CoreResult<()> {
    sqlx::query(
        "UPDATE todo_reminders SET is_deleted = 1, deleted_at = ?, updated_at = ?, version = version + 1 WHERE id = ?",
    )
    .bind(now_ms)
    .bind(now_ms)
    .bind(row.id)
    .execute(pool)
    .await?;
    let device_id = generic_repo::current_device_id();
    EVENT_BUS.emit(DbEvent::delete(
        "todo_reminders",
        row.id,
        &row.uuid,
        &device_id,
    ));
    Ok(())
}

#[cfg(test)]
mod reminder_poll_tests {
    use super::*;
    use crate::api::business_api::create_todo_task;
    use crate::db::repository::generic_repo::create_todo_reminder;
    use crate::models::business::{TodoReminderCreateInput, TodoTaskCreateInput};

    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;
    const DAY_WINDOW: i64 = DAY;

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    // bounded-by-data: 单任务存活提醒（个位数）
    async fn live_reminders(pool: &SqlitePool, task_id: i64) -> Vec<TodoReminder> {
        sqlx::query_as(
            "SELECT * FROM todo_reminders WHERE task_id = ? AND is_deleted = 0 ORDER BY remind_at, id",
        )
        .bind(task_id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn due_rows(pool: &SqlitePool, now: i64) -> Vec<DueReminderRow> {
        list_due_reminders(pool, now, DAY_WINDOW, 100)
            .await
            .unwrap()
    }

    // ---------- list_due_reminders：过滤口径 ----------

    #[tokio::test]
    async fn due_query_excludes_done_and_trashed_tasks() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();

        let live = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "正常".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let done = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "已完成".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let trashed = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "回收站".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        for t in [&live, &done, &trashed] {
            create_todo_reminder(
                &pool,
                &TodoReminderCreateInput {
                    task_id: t.id,
                    remind_at: now - HOUR,
                    is_constant: 0,          // G2：测试夹具按一次性提醒落地
                    constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
                },
            )
            .await
            .unwrap();
        }
        sqlx::query("UPDATE todo_tasks SET done = 1 WHERE id = ?")
            .bind(done.id)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE todo_tasks SET is_deleted = 1 WHERE id = ?")
            .bind(trashed.id)
            .execute(&pool)
            .await
            .unwrap();

        let rows = due_rows(&pool, now).await;
        let ids: Vec<i64> = rows.iter().map(|r| r.task_id).collect();
        assert_eq!(ids, vec![live.id], "已完成/回收站任务的提醒不应到期触发");
    }

    #[tokio::test]
    async fn due_query_respects_window_and_future_rows() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();

        let past_window = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "超24h".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let future = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "未来".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let due = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "到期".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: past_window.id,
                remind_at: now - DAY - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: future.id,
                remind_at: now + HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: due.id,
                remind_at: now - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();

        let rows = due_rows(&pool, now).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].task_id, due.id);
    }

    // ---------- advance_fired_reminder：续排/清理语义 ----------

    fn due_row_of(r: &TodoReminder, title: &str) -> DueReminderRow {
        DueReminderRow {
            id: r.id,
            task_id: r.task_id,
            title: title.into(),
            remind_at: r.remind_at,
            is_constant: r.is_constant,
            constant_interval_ms: r.constant_interval_ms,
        }
    }

    #[tokio::test]
    async fn advance_recurring_task_rolls_next_in_series() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "每日任务".into(),
                due_date: Some(chrono::Utc::now().timestamp_millis()),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        let fired = live_reminders(&pool, t.id).await.remove(0);

        let rolled = advance_fired_reminder(&pool, &due_row_of(&fired, "每日任务"))
            .await
            .unwrap();
        assert!(rolled, "重复任务到期应续排");
        let rows = live_reminders(&pool, t.id).await;
        assert_eq!(rows.len(), 1, "删旧建新：仍只有一条存活行");
        assert!(rows[0].remind_at > now, "新行应在未来");
        assert_eq!(
            rows[0].remind_at,
            fired.remind_at + DAY,
            "锚点=原 remind_at 推进一档"
        );
    }

    #[tokio::test]
    async fn advance_plain_task_only_cleans() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "普通任务".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        let fired = live_reminders(&pool, t.id).await.remove(0);

        let rolled = advance_fired_reminder(&pool, &due_row_of(&fired, "普通任务"))
            .await
            .unwrap();
        assert!(!rolled, "非重复任务只清理不续排");
        assert!(live_reminders(&pool, t.id).await.is_empty(), "原行应软删");
    }

    #[tokio::test]
    async fn advance_skips_clone_when_other_future_exists() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "重复任务".into(),
                due_date: Some(chrono::Utc::now().timestamp_millis()),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        // 用户手排的另一条未来提醒（推迟产物同型）
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now + 2 * HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        let fired = live_reminders(&pool, t.id).await.remove(0);

        let rolled = advance_fired_reminder(&pool, &due_row_of(&fired, "重复任务"))
            .await
            .unwrap();
        assert!(!rolled, "防雪球：存在其他未来提醒时只清理不克隆");
        let rows = live_reminders(&pool, t.id).await;
        assert_eq!(rows.len(), 1, "只剩用户手排的未来行");
        assert_eq!(rows[0].remind_at, now + 2 * HOUR);
    }

    #[tokio::test]
    async fn advance_done_task_only_cleans() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "已完成重复任务".into(),
                due_date: Some(chrono::Utc::now().timestamp_millis()),
                repeat_mode: Some(REPEAT_MODE_DAILY),
                repeat_weekdays: None,
                repeat_end_type: None,
                repeat_end_param: None,
                repeat_from_done: None,
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - HOUR,
                is_constant: 0,          // G2：测试夹具按一次性提醒落地
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        sqlx::query("UPDATE todo_tasks SET done = 1 WHERE id = ?")
            .bind(t.id)
            .execute(&pool)
            .await
            .unwrap();
        let fired = live_reminders(&pool, t.id).await.remove(0);

        let rolled = advance_fired_reminder(&pool, &due_row_of(&fired, "已完成重复任务"))
            .await
            .unwrap();
        assert!(!rolled, "已完成任务不续排（P1#10）");
        assert!(live_reminders(&pool, t.id).await.is_empty(), "僵尸行清理");
    }

    // ---------- 持续提醒（G2）：顺延到完成为止 ----------

    /// 建任务 + 一条持续提醒（remind_at 已过 1 分钟），返回 (任务 id, 提醒 id)
    async fn setup_constant_case(pool: &SqlitePool, now: i64) -> (i64, i64) {
        let t = create_todo_task(
            pool,
            &TodoTaskCreateInput {
                title: "吃药".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let r = create_todo_reminder(
            pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - 60_000,
                is_constant: 1,
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        (t.id, r.id)
    }

    #[tokio::test]
    async fn constant_reminder_rearms_in_place() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();
        let (task_id, _rid) = setup_constant_case(&pool, now).await;

        // 扫描口径带出持续标记（两壳据此加「完成」action）
        let rows = due_rows(&pool, now).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].is_constant, 1);

        let advanced = advance_fired_reminder(&pool, &rows[0]).await.unwrap();
        assert!(advanced, "持续提醒未完成应顺延");

        // 同一行原地顺延：不软删、不克隆（行数恒 1）
        let live = live_reminders(&pool, task_id).await;
        assert_eq!(live.len(), 1, "持续提醒不克隆新行（无雪球）");
        assert_eq!(live[0].is_constant, 1, "持续标记保持");
        assert!(
            live[0].remind_at >= now + CONSTANT_REARM_INTERVAL_MS - 1_000,
            "顺延到 now + 间隔（锚点取 now，离线补扫不连发）"
        );

        // 顺延后当前时刻不再命中，间隔后又命中（「响到完成为止」）
        assert!(due_rows(&pool, now).await.is_empty(), "顺延后本轮不再命中");
        let later = live[0].remind_at + 1_000;
        let again = due_rows(&pool, later).await;
        assert_eq!(again.len(), 1, "间隔后再次命中提醒");
        assert_eq!(again[0].id, live[0].id, "仍是同一行");
    }

    #[tokio::test]
    async fn constant_reminder_stops_after_done() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();
        let (task_id, _rid) = setup_constant_case(&pool, now).await;
        let rows = due_rows(&pool, now).await;
        advance_fired_reminder(&pool, &rows[0]).await.unwrap();

        // 完成后：既不再被扫描命中，再处置一次也只会清理行
        sqlx::query("UPDATE todo_tasks SET done = 1 WHERE id = ?")
            .bind(task_id)
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            due_rows(&pool, now + CONSTANT_REARM_INTERVAL_MS + 1_000)
                .await
                .is_empty(),
            "完成即停：done 过滤兜住存活行"
        );

        let live = live_reminders(&pool, task_id).await.remove(0);
        let advanced = advance_fired_reminder(&pool, &due_row_of(&live, "吃药"))
            .await
            .unwrap();
        assert!(!advanced, "完成后不再顺延");
        assert!(
            live_reminders(&pool, task_id).await.is_empty(),
            "存活行被清理（僵尸行不留）"
        );
    }

    /// 持续提醒按「行级间隔」顺延（0002 迁移：不再写死 5 分钟）
    #[tokio::test]
    async fn constant_reminder_honors_custom_interval() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "吃药（15 分钟档）".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let custom = 15 * 60_000;
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now - 60_000,
                is_constant: 1,
                constant_interval_ms: custom,
            },
        )
        .await
        .unwrap();

        let rows = due_rows(&pool, now).await;
        assert_eq!(rows[0].constant_interval_ms, custom, "扫描带出行级间隔");
        advance_fired_reminder(&pool, &rows[0]).await.unwrap();

        let live = live_reminders(&pool, t.id).await;
        assert_eq!(live.len(), 1);
        assert!(
            live[0].remind_at >= now + custom - 1_000,
            "按用户设定间隔顺延（实际 {}，期望 ≈ now + {custom}）",
            live[0].remind_at - now
        );
    }

    /// 间隔写入归一：0/负值回落默认 5 分钟，越界钳到 [1 分钟, 24 小时]
    #[tokio::test]
    async fn constant_interval_is_clamped_on_write() {
        let pool = setup_db().await;
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "间隔钳制".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let now = chrono::Utc::now().timestamp_millis();
        let cases = [
            (0, crate::models::business::DEFAULT_CONSTANT_INTERVAL_MS),
            (-5, crate::models::business::DEFAULT_CONSTANT_INTERVAL_MS),
            (1_000, crate::models::business::MIN_CONSTANT_INTERVAL_MS),
            (
                7 * 24 * 3_600_000,
                crate::models::business::MAX_CONSTANT_INTERVAL_MS,
            ),
            (20 * 60_000, 20 * 60_000),
        ];
        for (input, expected) in cases {
            let r = create_todo_reminder(
                &pool,
                &TodoReminderCreateInput {
                    task_id: t.id,
                    remind_at: now + input, // 时刻互不相同，便于逐条核对
                    is_constant: 1,
                    constant_interval_ms: input,
                },
            )
            .await
            .unwrap();
            assert_eq!(
                r.constant_interval_ms, expected,
                "输入 {input}ms 应归一为 {expected}ms"
            );
        }
    }

    /// 完成重复任务的实例：持续标记与间隔随序列平移到下一实例（不被降级为一次性）
    #[tokio::test]
    async fn constant_flag_carries_to_next_recurring_instance() {
        let pool = setup_db().await;
        let now = chrono::Utc::now().timestamp_millis();
        let t = create_todo_task(
            &pool,
            &TodoTaskCreateInput {
                title: "吃降压药".into(),
                due_date: Some(now),
                repeat_mode: Some(1),
                repeat_after: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: t.id,
                remind_at: now + HOUR,
                is_constant: 1,
                constant_interval_ms: 15 * 60_000, // 自定义间隔也须随实例延续
            },
        )
        .await
        .unwrap();

        complete_todo_task(&pool, t.id).await.unwrap();

        let (next_task_id,): (i64,) =
            sqlx::query_as("SELECT id FROM todo_tasks WHERE id != ? AND is_deleted = 0")
                .bind(t.id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let cloned = live_reminders(&pool, next_task_id).await;
        assert_eq!(cloned.len(), 1, "提醒随实例平移");
        assert_eq!(cloned[0].is_constant, 1, "持续标记跨实例延续");
        assert_eq!(
            cloned[0].constant_interval_ms,
            15 * 60_000,
            "用户设定的持续间隔跨实例延续（不回落默认 5 分钟）"
        );
    }
}

// ============================================================================
// 谓词下推 SQL 集成测试（2026-09-12 F5：ListFilter 六键 → list_todo_tasks）
// ============================================================================

#[cfg(test)]
mod predicate_pushdown_tests {
    use super::*;
    use crate::api::business_api::{
        create_todo_project, create_todo_task, list_todo_tasks, update_todo_project,
    };
    use crate::models::business::TodoTaskCreateInput;

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    /// 建一条任务（快捷参数）；返回 id
    async fn mk(pool: &SqlitePool, title: &str, f: impl FnOnce(&mut TodoTaskCreateInput)) -> i64 {
        let mut input = TodoTaskCreateInput {
            title: title.into(),
            ..Default::default()
        };
        f(&mut input);
        create_todo_task(pool, &input).await.unwrap().id
    }

    /// 建一个项目；parent_uuid 空 = 顶层。返回 (id, uuid)
    async fn mk_project_with_parent(
        pool: &SqlitePool,
        title: &str,
        parent_uuid: Option<&str>,
    ) -> (i64, String) {
        let p = create_todo_project(
            pool,
            &crate::models::business::TodoProjectCreateInput {
                title: title.into(),
                description: None,
                hex_color: None,
                sort_order: None,
                parent_uuid: parent_uuid.map(str::to_string),
            },
        )
        .await
        .unwrap();
        (p.id, p.uuid)
    }

    #[tokio::test]
    async fn done_predicate_filters_sql_side() {
        let pool = setup_db().await;
        let a = mk(&pool, "未完成甲", |_| {}).await;
        mk(&pool, "已完成乙", |i| {
            i.done = Some(1);
            i.status = Some("done".into());
        })
        .await;

        // done=false：SQL 侧只返未完成
        let undone = list_todo_tasks(
            &pool,
            &ListFilter {
                done: Some(false),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(undone.len(), 1);
        assert_eq!(undone[0].id, a);

        // done=true：只返已完成
        let done = list_todo_tasks(
            &pool,
            &ListFilter {
                done: Some(true),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].title, "已完成乙");

        // 无谓词：全量
        let all = list_todo_tasks(
            &pool,
            &ListFilter {
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn status_priority_project_predicates() {
        let pool = setup_db().await;
        let _ = mk(&pool, "低优", |i| i.priority = Some(1)).await;
        let _ = mk(&pool, "高优进行中", |i| {
            i.priority = Some(4);
            i.status = Some("doing".into());
        })
        .await;
        let p = create_todo_project(
            &pool,
            &TodoProjectCreateInput {
                title: "项目甲".into(),
                description: None,
                hex_color: None,
                sort_order: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        let in_proj = mk(&pool, "项目内高优", |i| {
            i.project_id = Some(p.id);
            i.priority = Some(3);
        })
        .await;

        // status=doing + priority_min=3 → 只剩「高优进行中」
        let both = list_todo_tasks(
            &pool,
            &ListFilter {
                status: Some("doing".into()),
                priority_min: Some(3),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].title, "高优进行中");

        // project_id → 只剩项目内任务
        let by_proj = list_todo_tasks(
            &pool,
            &ListFilter {
                project_id: Some(p.id),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_proj.len(), 1);
        assert_eq!(by_proj[0].id, in_proj);
    }

    /// project_ids 集合谓词：父清单视图聚合「自身 + 后代项目」任务
    ///（M8+ 清单文件夹聚合的 SQL 侧口径）
    #[tokio::test]
    async fn project_ids_aggregates_descendant_tasks() {
        let pool = setup_db().await;
        let (parent, parent_uuid) = mk_project_with_parent(&pool, "父清单", None).await;
        let (child, _child_uuid) =
            mk_project_with_parent(&pool, "子清单", Some(&parent_uuid)).await;
        let (other, _) = mk_project_with_parent(&pool, "无关清单", None).await;

        mk(&pool, "父任务", |i| i.project_id = Some(parent)).await;
        mk(&pool, "子任务", |i| i.project_id = Some(child)).await;
        mk(&pool, "无关任务", |i| i.project_id = Some(other)).await;
        mk(&pool, "未分组任务", |_| {}).await;

        // 只选父 → 仅父自身任务（等值语义不变）
        let only_parent = list_todo_tasks(
            &pool,
            &ListFilter {
                project_id: Some(parent),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(only_parent.len(), 1);
        assert_eq!(only_parent[0].title, "父任务");

        // 集合 = 父 + 子（客户端展开后代后传入）→ 两者任务都在，无关/未分组不入
        let aggregated = list_todo_tasks(
            &pool,
            &ListFilter {
                project_ids: Some(vec![parent, child]),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let mut titles: Vec<&str> = aggregated.iter().map(|t| t.title.as_str()).collect();
        titles.sort_unstable();
        assert_eq!(titles, vec!["子任务", "父任务"]);

        // 空集合 → 空结果（不是全量）
        let none = list_todo_tasks(
            &pool,
            &ListFilter {
                project_ids: Some(vec![]),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(none.is_empty());
    }

    /// start 区间谓词（日历时间轴按块起点取数）：NULL 不命中，半开区间。
    ///
    /// 走分页通道（`list_todo_tasks_page`）——范围谓词只在键集分页的
    /// `build_task_where` 里下推，旧全量 `list` 通道维持原有谓词面。
    #[tokio::test]
    async fn start_range_predicate_filters_sql_side() {
        use crate::api::business_api::list_todo_tasks_page;

        let pool = setup_db().await;
        const DAY: i64 = 86_400_000;
        let base = 1_700_000_000_000i64;
        let in_range = mk(&pool, "范围内", |i| i.start_date = Some(base + 1_000)).await;
        let before = mk(&pool, "范围前", |i| i.start_date = Some(base - DAY)).await;
        let after = mk(&pool, "范围后", |i| i.start_date = Some(base + 2 * DAY)).await;
        let no_start = mk(&pool, "无开始", |_| {}).await;

        // [base, base + DAY)：只命中范围内的显式排程
        let page = list_todo_tasks_page(
            &pool,
            &ListFilter {
                start_from: Some(base),
                start_to: Some(base + DAY),
                ..Default::default()
            },
            None,
            100,
        )
        .await
        .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].id, in_range);

        // 只有下界：NULL 仍不命中（与 due_from/due_to 同口径）
        let from_only = list_todo_tasks_page(
            &pool,
            &ListFilter {
                start_from: Some(base),
                ..Default::default()
            },
            None,
            100,
        )
        .await
        .unwrap();
        let ids: Vec<i64> = from_only.items.iter().map(|t| t.id).collect();
        assert!(ids.contains(&in_range));
        assert!(ids.contains(&after));
        assert!(!ids.contains(&before));
        assert!(!ids.contains(&no_start));
    }

    /// 保存筛选器谓词下推（2026-10-26）：标签任一 / 三档存在性 / 创建·完成
    /// 时间下界。
    ///
    /// 这些键此前只存在于本地过滤（`applySavedFilterConditions`），保存筛选器
    /// 一旦要在某个清单内取交集就得回退全量 10k 行——现在同一份子句被
    /// `list` / `list_tasks_page` / `task_overview` / `task_board` 共用，
    /// 窗口化通道不再丢条件。用例走**分页通道**验证，正是移动端读取路径。
    #[tokio::test]
    async fn saved_filter_predicates_filter_sql_side() {
        use crate::api::business_api::{
            create_todo_label, create_todo_reminder, create_todo_subtask, create_todo_task_label,
            get_todo_task,
        };
        use crate::models::business::{
            ListFilter, TodoLabelCreateInput, TodoReminderCreateInput, TodoSubtaskCreateInput,
            TodoTaskLabelCreateInput,
        };

        // 嵌套项不继承外层块级 use，签名与调用都走全限定路径
        async fn page_ids(
            pool: &SqlitePool,
            filter: crate::models::business::ListFilter,
        ) -> Vec<i64> {
            let page = crate::api::business_api::list_todo_tasks_page(pool, &filter, None, 100)
                .await
                .unwrap();
            let mut ids: Vec<i64> = page.items.iter().map(|t| t.id).collect();
            ids.sort_unstable();
            ids
        }

        let pool = setup_db().await;
        const DAY: i64 = 86_400_000;
        let base = 1_700_000_000_000i64;

        let l1 = create_todo_label(
            &pool,
            &TodoLabelCreateInput {
                title: "甲".into(),
                hex_color: None,
            },
        )
        .await
        .unwrap();
        let l2 = create_todo_label(
            &pool,
            &TodoLabelCreateInput {
                title: "乙".into(),
                hex_color: None,
            },
        )
        .await
        .unwrap();

        let both = mk(&pool, "甲乙都有", |_| {}).await;
        let second = mk(&pool, "只有乙", |_| {}).await;
        let bare = mk(&pool, "无标签", |_| {}).await;
        for (task_id, label_id) in [(both, l1.id), (both, l2.id), (second, l2.id)] {
            create_todo_task_label(&pool, &TodoTaskLabelCreateInput { task_id, label_id })
                .await
                .unwrap();
        }

        // 标签「任一命中」：甲 → 只有 both
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    label_ids: Some(vec![l1.id]),
                    ..Default::default()
                }
            )
            .await,
            vec![both]
        );
        // 多个标签仍是 OR 而非 AND
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    label_ids: Some(vec![l1.id, l2.id]),
                    ..Default::default()
                }
            )
            .await,
            vec![both, second]
        );
        // 空集合 = 不过滤（条件里「没选标签」不该清空列表）
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    label_ids: Some(vec![]),
                    ..Default::default()
                }
            )
            .await,
            vec![both, second, bare]
        );

        // has_reminder 两态
        create_todo_reminder(
            &pool,
            &TodoReminderCreateInput {
                task_id: second,
                remind_at: base,
                is_constant: 0,
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap();
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    has_reminder: Some(true),
                    ..Default::default()
                }
            )
            .await,
            vec![second]
        );
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    has_reminder: Some(false),
                    ..Default::default()
                }
            )
            .await,
            vec![both, bare]
        );

        // has_open_subtask：子任务完成后该谓词翻面
        let sub = create_todo_subtask(
            &pool,
            &TodoSubtaskCreateInput {
                task_id: both,
                title: "子任务".into(),
                position: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    has_open_subtask: Some(true),
                    ..Default::default()
                }
            )
            .await,
            vec![both]
        );
        toggle_todo_subtask_done(&pool, sub.id, true).await.unwrap();
        assert!(
            page_ids(
                &pool,
                ListFilter {
                    has_open_subtask: Some(true),
                    ..Default::default()
                }
            )
            .await
            .is_empty()
        );

        // has_attachment：内容寻址要真实文件，故直接落一行关联（谓词只看活行）
        sqlx::query(
            "INSERT INTO todo_task_attachments \
             (uuid, task_id, hash, is_deleted, created_at, updated_at, version) \
             VALUES ('att-1', ?, 'h1', 0, 0, 0, 1)",
        )
        .bind(bare)
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    has_attachment: Some(true),
                    ..Default::default()
                }
            )
            .await,
            vec![bare]
        );

        // created_from：下界含界（用已存在行的 created_at 当界，时钟单调递增）
        let first_created = get_todo_task(&pool, both).await.unwrap().created_at;
        let third_created = get_todo_task(&pool, bare).await.unwrap().created_at;
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    created_from: Some(first_created),
                    ..Default::default()
                }
            )
            .await,
            vec![both, second, bare]
        );
        // 以末尾行的 created_at + 1 为界：一条也不命中
        assert!(
            page_ids(
                &pool,
                ListFilter {
                    created_from: Some(third_created + 1),
                    ..Default::default()
                }
            )
            .await
            .is_empty()
        );

        // done_from：隐含只看已完成，且未完成行恒不命中
        let finished = mk(&pool, "已完成", |i| {
            i.done = Some(1);
            i.status = Some("done".into());
            i.done_at = Some(base + DAY);
        })
        .await;
        assert_eq!(
            page_ids(
                &pool,
                ListFilter {
                    done_from: Some(base + DAY),
                    ..Default::default()
                }
            )
            .await,
            vec![finished]
        );
        assert!(
            page_ids(
                &pool,
                ListFilter {
                    done_from: Some(base + 2 * DAY),
                    ..Default::default()
                }
            )
            .await
            .is_empty()
        );
    }

    /// project_ids 与 project_id 同口径放行归档项目任务
    ///（选中父清单时其归档子清单的任务仍可见：归档=从默认列表收起，非软删）
    #[tokio::test]
    async fn project_ids_bypasses_archived_exclusion() {
        let pool = setup_db().await;
        let (parent, parent_uuid) = mk_project_with_parent(&pool, "父清单", None).await;
        let (child, _child_uuid) =
            mk_project_with_parent(&pool, "归档子清单", Some(&parent_uuid)).await;
        mk(&pool, "子任务", |i| i.project_id = Some(child)).await;

        update_todo_project(
            &pool,
            child,
            &crate::models::business::TodoProjectUpdateInput {
                title: None,
                description: None,
                hex_color: None,
                sort_order: None,
                is_archived: Some(1),
                parent_uuid: None,
                ..Default::default()
            },
        )
        .await
        .unwrap();

        // 默认聚合视图（无项目谓词）→ 归档项目任务被排除
        let all = list_todo_tasks(
            &pool,
            &ListFilter {
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(all.is_empty(), "归档项目的任务不进默认聚合视图");

        // 显式选中父清单（集合含归档子）→ 放行
        let by_folder = list_todo_tasks(
            &pool,
            &ListFilter {
                project_ids: Some(vec![parent, child]),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_folder.len(), 1);
        assert_eq!(by_folder[0].title, "子任务");
    }

    #[tokio::test]
    async fn favorite_and_my_day_predicates() {
        let pool = setup_db().await;
        let fav = mk(&pool, "星标任务", |i| i.is_favorite = Some(1)).await;
        let zero = 1_789_142_400_000_i64; // 任意零点（调用方算好传入）
        let my_day = mk(&pool, "我的一天任务", |i| i.my_day_date = Some(zero)).await;
        mk(&pool, "普通任务", |_| {}).await;

        let favs = list_todo_tasks(
            &pool,
            &ListFilter {
                favorite_only: Some(true),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].id, fav);

        let today = list_todo_tasks(
            &pool,
            &ListFilter {
                my_day_today: Some(zero),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(today.len(), 1);
        assert_eq!(today[0].id, my_day);

        // 我的一天窗口外零点不命中（视图语义：昨天加入自动退出）
        let none = list_todo_tasks(
            &pool,
            &ListFilter {
                my_day_today: Some(zero + 86_400_000),
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(none.is_empty());
    }
}

/// 任务列表投影聚合回归（A4：列表行/看板卡/日历行共用的标签 chips 与
/// 提醒徽标，不再各拉一次万行整表在前端 join；dependency_flags 同批给
/// Wave 5 的 C7 消费——列表徽标只需“有无关联”，无需拉全量关系表）
#[cfg(test)]
mod task_projection_tests {
    use super::*;
    use crate::api::business_api::{
        create_todo_label, create_todo_reminder, create_todo_task, create_todo_task_label,
        create_todo_task_relation, delete_todo_label, delete_todo_reminder, delete_todo_task_label,
        delete_todo_task_relation,
    };
    use crate::models::business::{
        TodoLabelCreateInput, TodoReminderCreateInput, TodoTaskCreateInput,
        TodoTaskLabelCreateInput, TodoTaskRelationCreateInput,
    };

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    async fn mk_task(pool: &SqlitePool, title: &str) -> i64 {
        create_todo_task(
            pool,
            &TodoTaskCreateInput {
                title: title.into(),
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .id
    }

    async fn mk_task_with_desc(pool: &SqlitePool, title: &str, description: Option<&str>) -> i64 {
        create_todo_task(
            pool,
            &TodoTaskCreateInput {
                title: title.into(),
                description: description.map(|d| d.into()),
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .id
    }

    async fn mk_label(pool: &SqlitePool, title: &str) -> i64 {
        create_todo_label(
            pool,
            &TodoLabelCreateInput {
                title: title.into(),
                hex_color: None,
            },
        )
        .await
        .unwrap()
        .id
    }

    async fn link_label(pool: &SqlitePool, task_id: i64, label_id: i64) -> i64 {
        create_todo_task_label(pool, &TodoTaskLabelCreateInput { task_id, label_id })
            .await
            .unwrap()
            .id
    }

    async fn add_reminder(pool: &SqlitePool, task_id: i64, remind_at: i64) -> i64 {
        create_todo_reminder(
            pool,
            &TodoReminderCreateInput {
                task_id,
                remind_at,
                is_constant: 0,
                constant_interval_ms: 0, // 0 = 落地按默认 5 分钟
            },
        )
        .await
        .unwrap()
        .id
    }

    async fn link_relation(
        pool: &SqlitePool,
        task_id: i64,
        other_task_id: i64,
        relation_type: &str,
    ) -> i64 {
        create_todo_task_relation(
            pool,
            &TodoTaskRelationCreateInput {
                task_id,
                other_task_id,
                relation_type: relation_type.into(),
            },
        )
        .await
        .unwrap()
        .id
    }

    #[tokio::test]
    async fn labels_projection_groups_and_filters_deleted() {
        let pool = setup_db().await;
        let t1 = mk_task(&pool, "任务甲").await;
        let t2 = mk_task(&pool, "任务乙").await;
        let l1 = mk_label(&pool, "工作").await;
        let l2 = mk_label(&pool, "生活").await;
        link_label(&pool, t1, l1).await;
        link_label(&pool, t1, l2).await;
        link_label(&pool, t2, l1).await;
        // 软删关联行：t2 的 l2 挂载后摘除，不应出现在投影里
        let dead_link = link_label(&pool, t2, l2).await;
        delete_todo_task_label(&pool, dead_link).await.unwrap();
        // 软删标签行：挂到 t1 上的“作废”标签整体不可见
        let l3 = mk_label(&pool, "作废").await;
        link_label(&pool, t1, l3).await;
        delete_todo_label(&pool, l3).await.unwrap();

        let proj = task_labels_projection(&pool).await.unwrap();
        assert_eq!(proj.len(), 2);
        let g1 = proj.iter().find(|g| g.task_id == t1).expect("t1 应有分组");
        assert_eq!(g1.labels.len(), 2);
        assert!(g1.labels.iter().any(|l| l.title == "工作"));
        assert!(g1.labels.iter().any(|l| l.title == "生活"));
        assert!(g1.labels.iter().all(|l| l.title != "作废"));
        let g2 = proj.iter().find(|g| g.task_id == t2).expect("t2 应有分组");
        assert_eq!(g2.labels.len(), 1);
        assert_eq!(g2.labels[0].title, "工作");
    }

    #[tokio::test]
    async fn reminders_projection_groups_sorted_and_filters_deleted() {
        let pool = setup_db().await;
        let t1 = mk_task(&pool, "任务甲").await;
        let t2 = mk_task(&pool, "任务乙").await;
        add_reminder(&pool, t1, 3000).await;
        add_reminder(&pool, t1, 1000).await;
        let dead = add_reminder(&pool, t1, 2000).await;
        delete_todo_reminder(&pool, dead).await.unwrap();
        add_reminder(&pool, t2, 5000).await;

        let proj = task_reminders_projection(&pool).await.unwrap();
        assert_eq!(proj.len(), 2);
        let g1 = proj.iter().find(|g| g.task_id == t1).expect("t1 应有分组");
        let ats: Vec<i64> = g1.reminders.iter().map(|r| r.remind_at).collect();
        // 存活行按 remind_at 升序（displayReminder 的选取前提）
        assert_eq!(ats, vec![1000, 3000]);
        let g2 = proj.iter().find(|g| g.task_id == t2).expect("t2 应有分组");
        assert_eq!(g2.reminders.len(), 1);
        assert_eq!(g2.reminders[0].remind_at, 5000);
    }

    #[tokio::test]
    async fn dependency_flags_counts_outgoing_undeleted_only() {
        let pool = setup_db().await;
        let t1 = mk_task(&pool, "任务甲").await;
        let t2 = mk_task(&pool, "任务乙").await;
        let t3 = mk_task(&pool, "任务丙").await;
        link_relation(&pool, t1, t2, "blocks").await;
        // 软删的出边不计数
        let dead = link_relation(&pool, t1, t3, "relates_to").await;
        delete_todo_task_relation(&pool, dead).await.unwrap();
        // 入边（t2 → t1）只计在 t2 名下，不计入 t1
        link_relation(&pool, t2, t1, "blocked_by").await;

        let flags = task_dependency_flags(&pool).await.unwrap();
        let f1 = flags
            .iter()
            .find(|f| f.task_id == t1)
            .expect("t1 应有 flags");
        assert_eq!(f1.relation_count, 1);
        let f2 = flags
            .iter()
            .find(|f| f.task_id == t2)
            .expect("t2 应有 flags");
        assert_eq!(f2.relation_count, 1);
        assert!(flags.iter().all(|f| f.task_id != t3));
    }

    #[tokio::test]
    async fn list_task_relations_covers_both_directions() {
        let pool = setup_db().await;
        let a = mk_task(&pool, "A").await;
        let b = mk_task(&pool, "B").await;
        let c = mk_task(&pool, "C").await;
        link_relation(&pool, a, b, "blocks").await;
        link_relation(&pool, c, a, "blocked_by").await;

        let rows = super::list_task_relations(&pool, a).await.unwrap();
        assert_eq!(rows.len(), 2, "出边与入边都要出现：{rows:?}");
        assert!(rows.iter().any(|r| r.task_id == a && r.other_task_id == b));
        assert!(rows.iter().any(|r| r.task_id == c && r.other_task_id == a));
        // 另一端只看到自己那条，不把无关关系带出来
        let only_b = super::list_task_relations(&pool, b).await.unwrap();
        assert_eq!(only_b.len(), 1);
    }

    #[tokio::test]
    async fn description_flags_only_non_empty_alive_rows() {
        let pool = setup_db().await;
        let t_no_desc = mk_task(&pool, "无描述").await;
        let t_with_desc = mk_task_with_desc(&pool, "有描述", Some("正文")).await;
        // 空串 = 无描述口径（与 SQL description != '' 一致）
        let _t_empty_desc = mk_task_with_desc(&pool, "空描述", Some("")).await;
        // 软删行不出现（软删墓碑进回收站，列表行图标不亮）
        let t_dead = mk_task_with_desc(&pool, "软删带描述", Some("正文")).await;
        crate::api::business_api::delete_todo_task(&pool, t_dead)
            .await
            .unwrap();

        let flags = task_description_flags(&pool).await.unwrap();
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].task_id, t_with_desc);
        assert!(flags.iter().all(|f| f.task_id != t_no_desc));
    }

    #[tokio::test]
    async fn projections_empty_on_fresh_db() {
        let pool = setup_db().await;
        assert!(task_labels_projection(&pool).await.unwrap().is_empty());
        assert!(task_reminders_projection(&pool).await.unwrap().is_empty());
        assert!(task_dependency_flags(&pool).await.unwrap().is_empty());
        assert!(task_description_flags(&pool).await.unwrap().is_empty());
        assert!(task_attachment_flags(&pool).await.unwrap().is_empty());
        assert!(task_open_subtask_flags(&pool).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn attachment_flags_only_alive_links() {
        let pool = setup_db().await;
        let t_bare = mk_task(&pool, "无附件").await;
        let t_with = mk_task(&pool, "有附件").await;
        // 投影只读关联行：直接插链行（uuid 随机防同步冲突；二进制本身不在本表）
        for task_id in [t_with, t_with] {
            sqlx::query(
                "INSERT INTO todo_task_attachments (uuid, task_id, hash) VALUES (?, ?, 'abc')",
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(task_id)
            .execute(&pool)
            .await
            .unwrap();
        }
        // 同任务多链行只出一位（DISTINCT）
        let t_dead_link = mk_task(&pool, "链已删").await;
        let link_id: i64 = sqlx::query_scalar(
            "INSERT INTO todo_task_attachments (uuid, task_id, hash) VALUES (?, ?, 'x') RETURNING id",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(t_dead_link)
        .fetch_one(&pool)
        .await
        .unwrap();
        crate::api::asset_api::remove_task_attachment(&pool, link_id)
            .await
            .unwrap();

        let flags = task_attachment_flags(&pool).await.unwrap();
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].task_id, t_with);
        assert!(flags.iter().all(|f| f.task_id != t_bare));
        assert!(flags.iter().all(|f| f.task_id != t_dead_link));
    }

    #[tokio::test]
    async fn open_subtask_flags_only_undone_alive() {
        use crate::models::business::TodoSubtaskCreateInput;
        let pool = setup_db().await;
        let t_bare = mk_task(&pool, "无子任务").await;
        let t_open = mk_task(&pool, "有未完成子任务").await;
        let t_closed = mk_task(&pool, "子任务全完成").await;
        async fn mk_sub(pool: &SqlitePool, task_id: i64, title: &str) -> i64 {
            crate::api::business_api::create_todo_subtask(
                pool,
                &TodoSubtaskCreateInput {
                    task_id,
                    title: title.into(),
                    position: None,
                    parent_uuid: None,
                },
            )
            .await
            .unwrap()
            .id
        }
        mk_sub(&pool, t_open, "未完成").await;
        let s_done = mk_sub(&pool, t_open, "已完成").await;
        toggle_todo_subtask_done(&pool, s_done, true).await.unwrap();
        let s_all = mk_sub(&pool, t_closed, "做完").await;
        toggle_todo_subtask_done(&pool, s_all, true).await.unwrap();
        // 软删的子任务不计（删的是未完成行也不应出现）
        let s_del = mk_sub(&pool, t_bare, "删掉").await;
        crate::api::business_api::delete_todo_subtask(&pool, s_del)
            .await
            .unwrap();

        let flags = task_open_subtask_flags(&pool).await.unwrap();
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].task_id, t_open);
        assert!(flags.iter().all(|f| f.task_id != t_bare));
        assert!(flags.iter().all(|f| f.task_id != t_closed));
    }
}
