//! 首屏快照高速只读通道（池连接借出原始 sqlite3 句柄 + 固定列序下标解码）。
//!
//! 背景：`list_todo_tasks_with_description` 走 `sqlx::query_as` 的 `FromRow`
//! 逐列按名查找与逐列解码，20k 行夹具实测 210–270ms（R61 启动 trace 中
//! `snapshot_queries_done − snapshot_queries_start` 约 308ms）。本模块通过
//! `SqliteConnection::lock_handle()` 借出连接池中**已认证**连接的 `sqlite3*`
//! 句柄，按 `LIST_COLUMNS_TASKS` 固定列序（0..18）直接读取，同一夹具 60ms 级。
//!
//! 口径：
//! - 只覆盖与 `list_with_description` 默认过滤等价的形状：
//!   `is_deleted = 0` + 归档项目排除 + `ORDER BY updated_at DESC LIMIT ? OFFSET 0`；
//! - 任何 SQLite/UTF-8 错误都返回 `Err`，由调用方回落通用异步通道（不静默丢行）；
//! - 持锁期间不调用任何 sqlx 方法，语句离开前一律 `sqlite3_finalize`。

use std::ffi::CString;
use std::os::raw::c_int;
use std::ptr;
use std::sync::OnceLock;

use libsqlite3_sys::{
    SQLITE_DONE, SQLITE_NULL, SQLITE_OK, SQLITE_ROW, sqlite3, sqlite3_bind_int64,
    sqlite3_column_bytes, sqlite3_column_double, sqlite3_column_int64, sqlite3_column_text,
    sqlite3_column_type, sqlite3_errmsg, sqlite3_finalize, sqlite3_prepare_v2, sqlite3_step,
    sqlite3_stmt,
};
use sqlx::SqlitePool;

use crate::api::todo_api::{ProjectedTaskLabel, TaskLabelsProjection};
use crate::error::{CoreError, CoreResult};
use crate::models::business::TodoTaskListItem;

/// 与 `generic_repo::list_with_description` 默认过滤（空 keyword / 空谓词）逐字同形的读取语句。
const SNAPSHOT_SQL: &str = "SELECT id, title, description AS description, project_id, priority, \
    status, done, done_at, due_date, start_date, repeat_mode, percent_done, position, \
    is_favorite, my_day_date, duration_minutes, is_deleted, created_at, updated_at \
    FROM todo_tasks WHERE is_deleted = 0 \
    AND (project_id IS NULL OR project_id NOT IN \
    (SELECT id FROM todo_projects WHERE is_deleted = 0 AND is_archived = 1)) \
    ORDER BY updated_at DESC LIMIT ? OFFSET 0";

fn snapshot_sql() -> &'static CString {
    static SQL: OnceLock<CString> = OnceLock::new();
    SQL.get_or_init(|| CString::new(SNAPSHOT_SQL).expect("snapshot SQL 无内嵌 NUL"))
}

/// 与 `todo_api::task_labels_projection` 的 sqlx 查询逐字同形。
const LABELS_SQL: &str = "SELECT tl.task_id AS task_id, l.id AS id, l.title AS title, \
     l.hex_color AS hex_color FROM todo_task_labels tl INNER JOIN todo_labels l \
     ON l.id = tl.label_id WHERE tl.is_deleted = 0 AND l.is_deleted = 0 \
     ORDER BY tl.task_id, l.id";

fn labels_sql() -> &'static CString {
    static SQL: OnceLock<CString> = OnceLock::new();
    SQL.get_or_init(|| CString::new(LABELS_SQL).expect("labels SQL 无内嵌 NUL"))
}

/// 与 `stats_api` 的 sqlx 统计行查询逐字同形。
const STATS_SQL: &str =
    "SELECT done, done_at, project_id, priority FROM todo_tasks WHERE is_deleted = 0";

fn stats_sql() -> &'static CString {
    static SQL: OnceLock<CString> = OnceLock::new();
    SQL.get_or_init(|| CString::new(STATS_SQL).expect("stats SQL 无内嵌 NUL"))
}

struct Statement(*mut sqlite3_stmt);

impl Drop for Statement {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: 语句由本模块 prepare 产生，Drop 前未 finalize 过。
            unsafe {
                sqlite3_finalize(self.0);
            }
        }
    }
}

unsafe fn last_error(db: *mut sqlite3) -> String {
    let ptr = unsafe { sqlite3_errmsg(db) };
    if ptr.is_null() {
        return "unknown sqlite error".into();
    }
    unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

unsafe fn is_null(stmt: *mut sqlite3_stmt, col: c_int) -> bool {
    unsafe { sqlite3_column_type(stmt, col) == SQLITE_NULL }
}

unsafe fn opt_i64(stmt: *mut sqlite3_stmt, col: c_int) -> Option<i64> {
    if unsafe { is_null(stmt, col) } {
        None
    } else {
        Some(unsafe { sqlite3_column_int64(stmt, col) })
    }
}

/// 非空 TEXT 列：迁移 DDL 约束保证 NOT NULL，免去逐列 `sqlite3_column_type`
/// 的额外 FFI 调用；NULL/空串都按空串处理（调用方只用它读取展示字段）。
unsafe fn text_value(stmt: *mut sqlite3_stmt, col: c_int) -> CoreResult<String> {
    let ptr = unsafe { sqlite3_column_text(stmt, col) };
    let len = unsafe { sqlite3_column_bytes(stmt, col) };
    if ptr.is_null() || len <= 0 {
        return Ok(String::new());
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    String::from_utf8(bytes.to_vec())
        .map_err(|error| CoreError::Other(format!("snapshot fast: 列 {col} 非法 UTF-8: {error}")))
}

unsafe fn opt_text(stmt: *mut sqlite3_stmt, col: c_int) -> CoreResult<Option<String>> {
    if unsafe { is_null(stmt, col) } {
        return Ok(None);
    }
    unsafe { text_value(stmt, col) }.map(Some)
}

/// 解码一行（列序与 `LIST_COLUMNS_TASKS` 严格一致）。
///
/// 非空列直接按 DDL 约束读取（id/title/priority/status/done/... 均 NOT NULL），
/// 可空列仍先查 `sqlite3_column_type`；热路径 19 列 × 2 万行节省约 30 万次 FFI 调用。
unsafe fn decode_row(stmt: *mut sqlite3_stmt) -> CoreResult<TodoTaskListItem> {
    unsafe {
        Ok(TodoTaskListItem {
            id: sqlite3_column_int64(stmt, 0),
            title: text_value(stmt, 1)?,
            description: opt_text(stmt, 2)?,
            project_id: opt_i64(stmt, 3),
            priority: sqlite3_column_int64(stmt, 4) as i32,
            status: text_value(stmt, 5)?,
            done: sqlite3_column_int64(stmt, 6) as i32,
            done_at: opt_i64(stmt, 7),
            due_date: opt_i64(stmt, 8),
            start_date: opt_i64(stmt, 9),
            repeat_mode: sqlite3_column_int64(stmt, 10) as i32,
            percent_done: sqlite3_column_double(stmt, 11),
            position: sqlite3_column_double(stmt, 12),
            is_favorite: sqlite3_column_int64(stmt, 13) as i32,
            my_day_date: opt_i64(stmt, 14),
            duration_minutes: opt_i64(stmt, 15),
            is_deleted: sqlite3_column_int64(stmt, 16) as i32,
            created_at: sqlite3_column_int64(stmt, 17),
            updated_at: sqlite3_column_int64(stmt, 18),
        })
    }
}

unsafe fn read_rows(db: *mut sqlite3, limit: u32) -> CoreResult<Vec<TodoTaskListItem>> {
    unsafe {
        let mut raw_stmt: *mut sqlite3_stmt = ptr::null_mut();
        let sql = snapshot_sql().as_ptr();
        let rc = sqlite3_prepare_v2(db, sql, -1, &mut raw_stmt, ptr::null_mut());
        if rc != SQLITE_OK {
            return Err(CoreError::Other(format!(
                "snapshot fast prepare({rc}): {}",
                last_error(db)
            )));
        }
        let stmt = Statement(raw_stmt);
        let rc = sqlite3_bind_int64(stmt.0, 1, i64::from(limit.max(1)));
        if rc != SQLITE_OK {
            return Err(CoreError::Other(format!(
                "snapshot fast bind({rc}): {}",
                last_error(db)
            )));
        }
        let mut rows = Vec::new();
        loop {
            match sqlite3_step(stmt.0) {
                SQLITE_ROW => rows.push(decode_row(stmt.0)?),
                SQLITE_DONE => break,
                rc => {
                    return Err(CoreError::Other(format!(
                        "snapshot fast step({rc}): {}",
                        last_error(db)
                    )));
                }
            }
        }
        Ok(rows)
    }
}

/// 首屏快照任务表高速读取：等价于 `list_todo_tasks_with_description(pool,
/// &ListFilter { page: 1, page_size: limit, ..Default::default() })`。
///
/// 连接从连接池借出并 `lock_handle()` 后直接读取；持锁期间不触碰 sqlx 的
/// 语句缓存与工作线程，返回前完成全部列解码并 `finalize` 语句。
pub async fn list_tasks_snapshot_default(
    pool: &SqlitePool,
    limit: u32,
) -> CoreResult<Vec<TodoTaskListItem>> {
    let mut conn = pool.acquire().await?;
    let mut locked = conn.lock_handle().await?;
    let raw = locked.as_raw_handle().as_ptr();
    // SAFETY: `locked` 存活期间工作线程不会对该句柄发起 FFI；
    // `read_rows` 只做 SELECT / prepare / step / finalize。
    unsafe { read_rows(raw, limit) }
}

unsafe fn read_label_rows(db: *mut sqlite3) -> CoreResult<Vec<TaskLabelsProjection>> {
    unsafe {
        let mut raw_stmt: *mut sqlite3_stmt = ptr::null_mut();
        let rc = sqlite3_prepare_v2(
            db,
            labels_sql().as_ptr(),
            -1,
            &mut raw_stmt,
            ptr::null_mut(),
        );
        if rc != SQLITE_OK {
            return Err(CoreError::Other(format!(
                "labels fast prepare({rc}): {}",
                last_error(db)
            )));
        }
        let stmt = Statement(raw_stmt);
        let mut out: Vec<TaskLabelsProjection> = Vec::new();
        loop {
            match sqlite3_step(stmt.0) {
                SQLITE_ROW => {
                    let task_id = sqlite3_column_int64(stmt.0, 0);
                    let chip = ProjectedTaskLabel {
                        id: sqlite3_column_int64(stmt.0, 1),
                        title: text_value(stmt.0, 2)?,
                        hex_color: text_value(stmt.0, 3)?,
                    };
                    match out.last_mut() {
                        Some(group) if group.task_id == task_id => group.labels.push(chip),
                        _ => out.push(TaskLabelsProjection {
                            task_id,
                            labels: vec![chip],
                        }),
                    }
                }
                SQLITE_DONE => break,
                rc => {
                    return Err(CoreError::Other(format!(
                        "labels fast step({rc}): {}",
                        last_error(db)
                    )));
                }
            }
        }
        Ok(out)
    }
}

/// 任务→标签投影高速读取：等价于 `todo_api::task_labels_projection` 的 sqlx 查询。
pub async fn read_task_labels_projection(
    pool: &SqlitePool,
) -> CoreResult<Vec<TaskLabelsProjection>> {
    let mut conn = pool.acquire().await?;
    let mut locked = conn.lock_handle().await?;
    let raw = locked.as_raw_handle().as_ptr();
    unsafe { read_label_rows(raw) }
}

/// 统计聚合行投影：(done, done_at, project_id, priority)。
pub type StatsRow = (i64, Option<i64>, Option<i64>, i64);

/// 统计聚合任务行高速读取：等价于
/// `SELECT done, done_at, project_id, priority FROM todo_tasks WHERE is_deleted = 0`。
///
/// 走池连接原始 `sqlite3*` 句柄按固定列序直读，避免 100k 行 sqlx 逐列解码开销；
/// 项目/优先级分布由调用方在 Rust 侧单遍分桶，不再各自 SQL 全表 GROUP BY。
/// 失败由调用方回落通用异步通道（不静默丢行）。
pub async fn read_stats_rows(pool: &SqlitePool) -> CoreResult<Vec<StatsRow>> {
    let mut conn = pool.acquire().await?;
    let mut locked = conn.lock_handle().await?;
    let raw = locked.as_raw_handle().as_ptr();
    // SAFETY: `locked` 存活期间工作线程不会对该句柄发起 FFI；
    // 本函数只做 prepare / step / 列直读 / finalize。
    unsafe { read_stats_rows_raw(raw) }
}

unsafe fn read_stats_rows_raw(db: *mut sqlite3) -> CoreResult<Vec<StatsRow>> {
    unsafe {
        let mut raw_stmt: *mut sqlite3_stmt = ptr::null_mut();
        let rc = sqlite3_prepare_v2(db, stats_sql().as_ptr(), -1, &mut raw_stmt, ptr::null_mut());
        if rc != SQLITE_OK {
            return Err(CoreError::Other(format!(
                "stats fast prepare({rc}): {}",
                last_error(db)
            )));
        }
        let stmt = Statement(raw_stmt);
        let mut out: Vec<StatsRow> = Vec::with_capacity(1024);
        loop {
            match sqlite3_step(stmt.0) {
                SQLITE_ROW => {
                    let done = sqlite3_column_int64(stmt.0, 0);
                    let done_at = if sqlite3_column_type(stmt.0, 1) == SQLITE_NULL {
                        None
                    } else {
                        Some(sqlite3_column_int64(stmt.0, 1))
                    };
                    let project_id = if sqlite3_column_type(stmt.0, 2) == SQLITE_NULL {
                        None
                    } else {
                        Some(sqlite3_column_int64(stmt.0, 2))
                    };
                    let priority = sqlite3_column_int64(stmt.0, 3);
                    out.push((done, done_at, project_id, priority));
                }
                SQLITE_DONE => break,
                rc => {
                    return Err(CoreError::Other(format!(
                        "stats fast step({rc}): {}",
                        last_error(db)
                    )));
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::business_api::{
        create_todo_project, create_todo_task, list_todo_tasks_with_description,
    };
    use crate::models::business::{ListFilter, TodoProjectCreateInput, TodoTaskCreateInput};

    async fn setup_db() -> SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    async fn seed(pool: &SqlitePool) -> Vec<i64> {
        let project = create_todo_project(
            pool,
            &TodoProjectCreateInput {
                title: "归档项目".into(),
                description: None,
                hex_color: None,
                sort_order: None,
                parent_uuid: None,
            },
        )
        .await
        .unwrap();
        let mut ids = Vec::new();
        for (index, title) in [
            "普通任务",
            "带描述的任务 ✅",
            "归档项目任务",
            "已删除任务",
            "同刻任务 A",
            "同刻任务 B",
        ]
        .into_iter()
        .enumerate()
        {
            let task = create_todo_task(
                pool,
                &TodoTaskCreateInput {
                    title: title.into(),
                    description: (index == 1).then(|| "描述正文：多语言 / 表情 / 标点".to_string()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            ids.push(task.id);
        }
        // 覆盖全部可空列与非默认数值列
        sqlx::query("UPDATE todo_tasks SET project_id = ?, priority = 3, status = 'doing', done = 1, done_at = 1797995941285, due_date = 1797992341285, start_date = 1797682741285, repeat_mode = 2, percent_done = 50.0, position = 42.5, is_favorite = 1, my_day_date = 1797955200000, duration_minutes = 45, created_at = 1796959141285, updated_at = 1797996000000 WHERE id = ?")
            .bind(project.id)
            .bind(ids[1])
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE todo_tasks SET project_id = ?, updated_at = 1797996000001 WHERE id = ?",
        )
        .bind(project.id)
        .bind(ids[2])
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE todo_tasks SET is_deleted = 1, updated_at = 1797996000002 WHERE id = ?",
        )
        .bind(ids[3])
        .execute(pool)
        .await
        .unwrap();
        sqlx::query("UPDATE todo_projects SET is_archived = 1 WHERE id = ?")
            .bind(project.id)
            .execute(pool)
            .await
            .unwrap();
        // 同 updated_at 两行检验顺序与通用通道一致
        sqlx::query(
            "UPDATE todo_tasks SET updated_at = 1797996000003, title = '同刻任务 A' WHERE id = ?",
        )
        .bind(ids[4])
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE todo_tasks SET updated_at = 1797996000003, title = '同刻任务 B' WHERE id = ?",
        )
        .bind(ids[5])
        .execute(pool)
        .await
        .unwrap();
        ids
    }

    #[tokio::test]
    async fn fast_snapshot_matches_generic_query() {
        let pool = setup_db().await;
        seed(&pool).await;
        for limit in [1u32, 2, 10, 100] {
            let filter = ListFilter {
                page: 1,
                page_size: limit,
                ..Default::default()
            };
            let expected = list_todo_tasks_with_description(&pool, &filter)
                .await
                .unwrap();
            let actual = list_tasks_snapshot_default(&pool, limit).await.unwrap();
            let expected_json: Vec<_> = expected
                .iter()
                .map(|row| serde_json::to_value(row).unwrap())
                .collect();
            let actual_json: Vec<_> = actual
                .iter()
                .map(|row| serde_json::to_value(row).unwrap())
                .collect();
            assert_eq!(actual_json, expected_json, "limit={limit} 与通用通道不等价");
        }
    }

    #[tokio::test]
    async fn fast_snapshot_keeps_connection_usable() {
        let pool = setup_db().await;
        seed(&pool).await;
        let _ = list_tasks_snapshot_default(&pool, 100).await.unwrap();
        // 借出后再走 sqlx 语句缓存与正常查询，确认连接状态未被破坏
        let rows = list_todo_tasks_with_description(
            &pool,
            &ListFilter {
                page: 1,
                page_size: 100,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(!rows.is_empty());
    }

    #[tokio::test]
    async fn fast_labels_match_generic_query() {
        use crate::api::business_api::{create_todo_label, create_todo_task_label};
        use crate::api::todo_api::task_labels_projection_generic;
        use crate::models::business::{TodoLabelCreateInput, TodoTaskLabelCreateInput};

        let pool = setup_db().await;
        let task_ids = seed(&pool).await;
        let label_a = create_todo_label(
            &pool,
            &TodoLabelCreateInput {
                title: "标签 A".into(),
                hex_color: Some("#3B82F6".into()),
            },
        )
        .await
        .unwrap();
        let label_b = create_todo_label(
            &pool,
            &TodoLabelCreateInput {
                title: "标签 B 🏷️".into(),
                hex_color: Some("#FF0000".into()),
            },
        )
        .await
        .unwrap();
        for (task_index, label) in [(0usize, label_a.id), (0, label_b.id), (1, label_a.id)] {
            create_todo_task_label(
                &pool,
                &TodoTaskLabelCreateInput {
                    task_id: task_ids[task_index],
                    label_id: label,
                },
            )
            .await
            .unwrap();
        }
        // 一条软删关联不应出现在投影里
        let removed = create_todo_task_label(
            &pool,
            &TodoTaskLabelCreateInput {
                task_id: task_ids[2],
                label_id: label_b.id,
            },
        )
        .await
        .unwrap();
        sqlx::query("UPDATE todo_task_labels SET is_deleted = 1 WHERE id = ?")
            .bind(removed.id)
            .execute(&pool)
            .await
            .unwrap();

        let expected = task_labels_projection_generic(&pool).await.unwrap();
        let actual = read_task_labels_projection(&pool).await.unwrap();
        assert_eq!(
            serde_json::to_value(&actual).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(actual.len(), 2);
        assert_eq!(actual[0].labels.len(), 2);
    }

    #[tokio::test]
    async fn stats_rows_match_generic_query() {
        let pool = setup_db().await;
        seed(&pool).await;
        // 软删一条：统计行读取必须与通用异步查询同样过滤墓碑。
        sqlx::query(
            "UPDATE todo_tasks SET is_deleted = 1 WHERE id = (SELECT MIN(id) FROM todo_tasks)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let generic: Vec<(i64, Option<i64>, Option<i64>, i64)> = sqlx::query_as(
            "SELECT done, done_at, project_id, priority FROM todo_tasks WHERE is_deleted = 0",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let fast = read_stats_rows(&pool).await.unwrap();
        assert_eq!(fast, generic);
    }
}
