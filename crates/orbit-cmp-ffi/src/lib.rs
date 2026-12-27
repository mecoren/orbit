//! orbit-cmp-ffi — Compose Multiplatform 端 FFI 桥接薄壳。
//!
//! 边界口径：
//! - **JSON 入/出**：跨语言只交换 UTF-8 JSON 字符串，不暴露 Rust 类型布局；
//!   平台侧（Kotlin JNI / iOS cinterop）零 Rust 依赖，DTO 演进只改 JSON 字段。
//! - **无业务逻辑**：每个 op 一行委托 `orbit_core::api::*`，与 orbit-flutter
//!   FRB 函数、桌面 Tauri command 同源。
//! - **双入口**：
//!   - JNI：`Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall`
//!     （Android / 桌面 JVM 同一符号；Kotlin 侧 `OrbitCoreNative` 封装）；
//!   - C ABI：`orbit_cmp_ffi_call(op, payload) -> *mut c_char` +
//!     `orbit_cmp_ffi_free(ptr)`（iOS staticlib cinterop 预留）。
//!
//! 已覆盖 ops（2026-12-21，按域扩展；Kotlin `OrbitRepository` 仍为可回退主路径）：
//! - 基础：`ping`、`init`（明文/可选 `db_key` 加密库）
//! - 任务：`create_task`/`get_task`/`update_task`/`delete_task`/`list_tasks`/
//!   `list_tasks_with_description`/`list_tasks_page`/`task_detail`/`complete_task`/
//!   `task_overview`/`search`/`stats`
//! - 项目：`list_projects`/`list_archived_projects`/`get_project`/
//!   `create_project`/`update_project`/`delete_project`
//! - 标签/关联：`list_labels`/`get_label`/`create_label`/`update_label`/`delete_label`/
//!   `create_task_label`/`delete_task_label`
//! - 子集合：`list_subtasks`/`get_subtask`/`create_subtask`/`update_subtask`/
//!   `delete_subtask`/`toggle_subtask_done`/`list_comments`/`get_comment`/
//!   `create_comment`/`delete_comment`/`list_relations`/`get_relation`/
//!   `create_relation`/`delete_relation`/`list_reminders`/`get_reminder`/
//!   `create_reminder`/`delete_reminder`
//! - 备份：`export_backup_v2`/`import_backup_v2`/`peek_backup_v2`
//! - 保存筛选器/模板/回收站：`list_saved_filters`/`create_saved_filter`/
//!   `update_saved_filter`/`delete_saved_filter`、`list_templates`/`create_template`/
//!   `update_template`/`delete_template`、`get_trash_retention`/`set_trash_retention`/
//!   `trash_meta`/`list_trash_tasks`/`restore_trash_task`/`purge_trash_task`/
//!   `purge_all_trash`/`purge_expired_trash`
//! - 二期（2026-12-27，非 todo 域补齐）：活动流 `list_task_activity`/`log_activity`/
//!   `prune_activity`；附件 `list_task_attachments`/`add_task_attachment_from_path`/
//!   `remove_task_attachment`；当日排程 `plan_day`/`apply_day_plan`/
//!   `get_day_plan_prefs`/`set_day_plan_prefs`；项目回顾
//!   `list_projects_due_for_review`/`mark_project_reviewed`/
//!   `set_project_review_interval`/`snooze_project_review`；诊断 `diagnostics_snapshot`；
//!   通知历史 `log_notification`/`list_notification_log`/`clear_notification_log`；
//!   导出与节假日 `export_plaintext_json`/`export_plaintext_csv`/`export_ics`/
//!   `list_holidays`/`builtin_holidays`
//!
//! 后续替换路径：Kotlin 侧按 `TaskBridgeMapper` 做 DTO 适配后逐域切到 FFI
//! （`OrbitCoreBridge` / `OrbitCoreNative.call`），保留 Kotlin 仓库回退开关。

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::{Path, PathBuf};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use sqlx::SqlitePool;

struct BridgeState {
    pool: SqlitePool,
    #[allow(dead_code)]
    base_dir: PathBuf,
}

static STATE: Lazy<Mutex<Option<BridgeState>>> = Lazy::new(|| Mutex::new(None));
static RUNTIME: Lazy<tokio::runtime::Runtime> = Lazy::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("orbit-cmp-ffi: tokio runtime 初始化失败")
});

fn ok_json(mut value: Value) -> String {
    if let Some(obj) = value.as_object_mut() {
        obj.insert("ok".to_string(), Value::Bool(true));
    }
    value.to_string()
}

fn err_json(message: impl Into<String>) -> String {
    json!({ "ok": false, "error": message.into() }).to_string()
}

fn with_pool(f: impl FnOnce(&SqlitePool) -> Result<Value, String>) -> Result<Value, String> {
    let guard = STATE.lock();
    let state = guard
        .as_ref()
        .ok_or_else(|| "[not_initialized] 数据库未初始化，请先调用 init".to_string())?;
    f(&state.pool)
}

fn parse<T: DeserializeOwned>(payload: &str, op: &str) -> Result<T, String> {
    serde_json::from_str(payload).map_err(|e| format!("[invalid_input] {op} 参数解析失败: {e}"))
}

fn parse_id(payload: &str, op: &str) -> Result<i64, String> {
    let value: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
    value
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("[invalid_input] {op} 缺 id"))
}

fn now_ms_i64() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn attachments_dir_of(state: &BridgeState) -> String {
    state
        .base_dir
        .join("attachments")
        .to_string_lossy()
        .to_string()
}

fn with_state(f: impl FnOnce(&BridgeState) -> Result<Value, String>) -> Result<Value, String> {
    let guard = STATE.lock();
    let state = guard
        .as_ref()
        .ok_or_else(|| "[not_initialized] 数据库未初始化，请先调用 init".to_string())?;
    f(state)
}

fn parse_day_plan_prefs(
    payload: &str,
    op: &str,
) -> Result<orbit_core::api::day_planner_api::DayPlanPrefs, String> {
    let mut value: Value = parse(payload, op)?;
    let default = serde_json::to_value(orbit_core::api::day_planner_api::DayPlanPrefs::default())
        .unwrap_or(Value::Null);
    if let (Some(obj), Some(def)) = (value.as_object_mut(), default.as_object()) {
        for (k, dv) in def {
            obj.entry(k.clone()).or_insert_with(|| dv.clone());
        }
    }
    serde_json::from_value(value).map_err(|e| format!("[invalid_input] {op} 解析失败: {e}"))
}

/// 补默认分页键后再反序列化 `ListFilter`（其 page/page_size 无 serde 缺省）。
fn deserialize_filter(
    value: Value,
    op: &str,
) -> Result<orbit_core::models::business::ListFilter, String> {
    let mut object = match value {
        Value::Object(object) => object,
        _ => serde_json::Map::new(),
    };
    object.entry("page".to_string()).or_insert_with(|| json!(1));
    object
        .entry("page_size".to_string())
        .or_insert_with(|| json!(20));
    let mut filter: orbit_core::models::business::ListFilter =
        serde_json::from_value(Value::Object(object))
            .map_err(|e| format!("[invalid_input] {op} filter 解析失败: {e}"))?;
    if filter.page == 0 {
        filter.page = 1;
    }
    if filter.page_size == 0 {
        filter.page_size = 20;
    }
    Ok(filter)
}

/// 列表类 op 统一接受 `{ "filter": {...} }` 或直接 ListFilter 字段；缺省 page=1/size=20。
fn parse_filter(
    payload: &str,
    op: &str,
) -> Result<orbit_core::models::business::ListFilter, String> {
    let raw: Value = serde_json::from_str(payload).unwrap_or_else(|_| json!({}));
    let filter_value = raw.get("filter").cloned().unwrap_or(raw);
    deserialize_filter(filter_value, op)
}

async fn init_db(base_dir: String, db_key: Option<String>) -> Result<Value, String> {
    if base_dir.is_empty() {
        return Err("[invalid_input] base_dir 不能为空".to_string());
    }
    let dir = PathBuf::from(&base_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let db_path = orbit_core::db::lifecycle::db_path(&dir);
    // 重入初始化前关闭旧池，避免 Windows 文件句柄占用。
    let old = STATE.lock().take();
    if let Some(old) = old {
        old.pool.close().await;
    }
    let pool = match orbit_core::db::pool::init_pool(&db_path, db_key.as_deref()).await {
        Ok(pool) => pool,
        Err(e) => return Err(format!("数据库初始化失败: {e}")),
    };
    *STATE.lock() = Some(BridgeState {
        pool,
        base_dir: dir,
    });
    Ok(json!({
        "db_path": db_path.display().to_string(),
        "encrypted": db_key.is_some(),
    }))
}

fn dispatch(op: &str, payload: &str) -> String {
    let result: Result<Value, String> = match op {
        "ping" => Ok(json!({
            "bridge": "orbit-cmp-ffi",
            "version": env!("CARGO_PKG_VERSION"),
            "orbit_core": orbit_core_version(),
            "ops": OPS.len(),
        })),
        "init" => (|| {
            #[derive(serde::Deserialize)]
            struct InitInput {
                base_dir: String,
                #[serde(default)]
                db_key: Option<String>,
            }
            let input: InitInput = parse(payload, op)?;
            RUNTIME.block_on(init_db(input.base_dir, input.db_key))
        })(),
        // ---------- todo_tasks ----------
        "create_task" => (|| {
            let input: orbit_core::models::business::TodoTaskCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_task(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "get_task" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "update_task" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoTaskUpdateInput = parse(payload, op)?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::business_api::update_todo_task(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "delete_task" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        "complete_task" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let res = RUNTIME
                    .block_on(orbit_core::api::todo_api::complete_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": res.task, "next_instance": res.next_instance }))
            })
        })(),
        "list_tasks" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_tasks(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "list_tasks_with_description" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(
                        orbit_core::api::business_api::list_todo_tasks_with_description(
                            pool, &filter,
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "list_tasks_page" => (|| {
            #[derive(serde::Deserialize)]
            struct PageInput {
                #[serde(default)]
                filter: Option<Value>,
                #[serde(default)]
                cursor: Option<orbit_core::models::business::ListCursor>,
                #[serde(default)]
                limit: Option<u32>,
            }
            let input: PageInput = parse(payload, op)?;
            let filter = deserialize_filter(input.filter.unwrap_or_else(|| json!({})), op)?;
            let limit = input.limit.unwrap_or(50).clamp(1, 1000);
            with_pool(|pool| {
                let page = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_tasks_page(
                        pool,
                        &filter,
                        input.cursor.as_ref(),
                        limit,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "page": page }))
            })
        })(),
        "task_detail" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let detail = RUNTIME
                    .block_on(orbit_core::api::todo_api::get_todo_task_detail(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "detail": detail }))
            })
        })(),
        "task_overview" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let overview = RUNTIME
                    .block_on(orbit_core::api::business_api::todo_task_overview(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "overview": overview }))
            })
        })(),
        "search" => (|| {
            #[derive(serde::Deserialize)]
            struct SearchInput {
                keyword: String,
                #[serde(default)]
                limit: Option<i32>,
            }
            let input: SearchInput = parse(payload, op)?;
            with_pool(|pool| {
                let result = RUNTIME
                    .block_on(orbit_core::api::business_api::search_all(
                        pool,
                        &input.keyword,
                        input.limit.unwrap_or(20),
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "result": result }))
            })
        })(),
        "stats" => (|| {
            let value: Value = serde_json::from_str(payload).unwrap_or_else(|_| json!({}));
            let year = value.get("year").and_then(Value::as_i64);
            with_pool(|pool| {
                let stats = RUNTIME
                    .block_on(orbit_core::api::stats_api::aggregate(pool, year))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "stats": stats }))
            })
        })(),
        // ---------- todo_projects ----------
        "list_projects" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let projects = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_projects(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "projects": projects }))
            })
        })(),
        "list_archived_projects" => with_pool(|pool| {
            let projects = RUNTIME
                .block_on(orbit_core::api::business_api::list_archived_todo_projects(
                    pool,
                ))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "projects": projects }))
        }),
        "get_project" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_project(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        "create_project" => (|| {
            let input: orbit_core::models::business::TodoProjectCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_project(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        "update_project" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoProjectUpdateInput = parse(payload, op)?;
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(orbit_core::api::business_api::update_todo_project(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        "delete_project" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_project(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_labels / todo_task_labels ----------
        "list_labels" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let labels = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_labels(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "labels": labels }))
            })
        })(),
        "get_label" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let label = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_label(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "label": label }))
            })
        })(),
        "create_label" => (|| {
            let input: orbit_core::models::business::TodoLabelCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let label = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_label(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "label": label }))
            })
        })(),
        "update_label" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoLabelUpdateInput = parse(payload, op)?;
            with_pool(|pool| {
                let label = RUNTIME
                    .block_on(orbit_core::api::business_api::update_todo_label(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "label": label }))
            })
        })(),
        "delete_label" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_label(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        "create_task_label" => (|| {
            let input: orbit_core::models::business::TodoTaskLabelCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let row = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_task_label(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task_label": row }))
            })
        })(),
        "delete_task_label" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_task_label(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_subtasks ----------
        "list_subtasks" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_subtasks(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "get_subtask" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let subtask = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_subtask(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "subtask": subtask }))
            })
        })(),
        "create_subtask" => (|| {
            let input: orbit_core::models::business::TodoSubtaskCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let subtask = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_subtask(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "subtask": subtask }))
            })
        })(),
        "update_subtask" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoSubtaskUpdateInput = parse(payload, op)?;
            with_pool(|pool| {
                let subtask = RUNTIME
                    .block_on(orbit_core::api::business_api::update_todo_subtask(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "subtask": subtask }))
            })
        })(),
        "delete_subtask" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_subtask(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        "toggle_subtask_done" => (|| {
            let value: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
            let id = parse_id(payload, op)?;
            let done = value.get("done").and_then(Value::as_bool).unwrap_or(true);
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::todo_api::toggle_todo_subtask_done(
                        pool, id, done,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "id": id, "done": done }))
            })
        })(),
        // ---------- todo_comments ----------
        "list_comments" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_comments(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "get_comment" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let comment = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_comment(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "comment": comment }))
            })
        })(),
        "create_comment" => (|| {
            let input: orbit_core::models::business::TodoCommentCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let comment = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_comment(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "comment": comment }))
            })
        })(),
        "delete_comment" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_comment(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_task_relations ----------
        "list_relations" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_task_relations(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "get_relation" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let relation = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_task_relation(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "relation": relation }))
            })
        })(),
        "create_relation" => (|| {
            let input: orbit_core::models::business::TodoTaskRelationCreateInput =
                parse(payload, op)?;
            with_pool(|pool| {
                let relation = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_task_relation(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "relation": relation }))
            })
        })(),
        "delete_relation" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_task_relation(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_reminders ----------
        "list_reminders" => (|| {
            let filter = parse_filter(payload, op)?;
            with_pool(|pool| {
                let items = RUNTIME
                    .block_on(orbit_core::api::business_api::list_todo_reminders(
                        pool, &filter,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": items }))
            })
        })(),
        "get_reminder" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let reminder = RUNTIME
                    .block_on(orbit_core::api::business_api::get_todo_reminder(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "reminder": reminder }))
            })
        })(),
        "create_reminder" => (|| {
            let input: orbit_core::models::business::TodoReminderCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let reminder = RUNTIME
                    .block_on(orbit_core::api::business_api::create_todo_reminder(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "reminder": reminder }))
            })
        })(),
        "delete_reminder" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::business_api::delete_todo_reminder(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_saved_filters ----------
        "list_saved_filters" => with_pool(|pool| {
            let rows = RUNTIME
                .block_on(orbit_core::api::saved_filter_api::list_saved_filters(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "saved_filters": rows }))
        }),
        "create_saved_filter" => (|| {
            let input: orbit_core::models::business::TodoSavedFilterCreateInput =
                parse(payload, op)?;
            with_pool(|pool| {
                let row = RUNTIME
                    .block_on(orbit_core::api::saved_filter_api::create_saved_filter(
                        pool, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "saved_filter": row }))
            })
        })(),
        "update_saved_filter" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoSavedFilterUpdateInput =
                parse(payload, op)?;
            with_pool(|pool| {
                let row = RUNTIME
                    .block_on(orbit_core::api::saved_filter_api::update_saved_filter(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "saved_filter": row }))
            })
        })(),
        "delete_saved_filter" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::saved_filter_api::delete_saved_filter(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- todo_templates ----------
        "list_templates" => with_pool(|pool| {
            let rows = RUNTIME
                .block_on(orbit_core::api::template_api::list_templates(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "templates": rows }))
        }),
        "create_template" => (|| {
            let input: orbit_core::models::business::TodoTemplateCreateInput = parse(payload, op)?;
            with_pool(|pool| {
                let row = RUNTIME
                    .block_on(orbit_core::api::template_api::create_template(pool, &input))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "template": row }))
            })
        })(),
        "update_template" => (|| {
            let id = parse_id(payload, op)?;
            let input: orbit_core::models::business::TodoTemplateUpdateInput = parse(payload, op)?;
            with_pool(|pool| {
                let row = RUNTIME
                    .block_on(orbit_core::api::template_api::update_template(
                        pool, id, &input,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "template": row }))
            })
        })(),
        "delete_template" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::template_api::delete_template(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        // ---------- 回收站 ----------
        "get_trash_retention" => with_pool(|pool| {
            let days = RUNTIME
                .block_on(orbit_core::api::trash_api::get_trash_retention_days(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "retention_days": days }))
        }),
        "set_trash_retention" => (|| {
            let input: Value = parse(payload, op)?;
            let days = input
                .get("days")
                .and_then(Value::as_i64)
                .ok_or_else(|| "[invalid_input] set_trash_retention 缺 days".to_string())?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::trash_api::set_trash_retention_days(
                        pool, days,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "retention_days": days }))
            })
        })(),
        "trash_meta" => with_pool(|pool| {
            let meta = RUNTIME
                .block_on(orbit_core::api::trash_api::trash_meta(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "meta": meta }))
        }),
        "list_trash_tasks" => with_pool(|pool| {
            let tasks = RUNTIME
                .block_on(orbit_core::api::trash_api::list_trashed_tasks(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "tasks": tasks }))
        }),
        "restore_trash_task" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let task = RUNTIME
                    .block_on(orbit_core::api::trash_api::restore_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "task": task }))
            })
        })(),
        "purge_trash_task" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::trash_api::purge_todo_task(pool, id))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "deleted": id }))
            })
        })(),
        "purge_all_trash" => with_pool(|pool| {
            let purged = RUNTIME
                .block_on(orbit_core::api::trash_api::purge_all_trashed_tasks(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "purged": purged }))
        }),
        "purge_expired_trash" => with_pool(|pool| {
            let stats = RUNTIME
                .block_on(orbit_core::api::trash_api::maybe_purge_expired(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "stats": stats }))
        }),
        // ---------- backup v2（按路径过桥，不搬整包字节）----------
        "export_backup_v2" => (|| {
            #[derive(serde::Deserialize)]
            struct ExportInput {
                path: String,
                sync_password: String,
                device_id: String,
                #[serde(default)]
                device_name: Option<String>,
            }
            let input: ExportInput = parse(payload, op)?;
            with_pool(|pool| {
                let (file_size, table_counts) = RUNTIME
                    .block_on(orbit_core::api::full_sync_backup_v2_api::export_v2_to_file(
                        pool,
                        Path::new(&input.path),
                        &input.sync_password,
                        &input.device_id,
                        input.device_name,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "file_size": file_size, "table_counts": table_counts }))
            })
        })(),
        "import_backup_v2" => (|| {
            #[derive(serde::Deserialize)]
            struct ImportInput {
                path: String,
                sync_password: String,
                #[serde(default)]
                ignore_schema_mismatch: bool,
            }
            let input: ImportInput = parse(payload, op)?;
            with_pool(|pool| {
                let result = RUNTIME
                    .block_on(
                        orbit_core::api::full_sync_backup_v2_api::import_v2_from_path(
                            pool,
                            Path::new(&input.path),
                            &input.sync_password,
                            input.ignore_schema_mismatch,
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "import": result }))
            })
        })(),
        "peek_backup_v2" => (|| {
            #[derive(serde::Deserialize)]
            struct PeekInput {
                path: String,
                sync_password: String,
            }
            let input: PeekInput = parse(payload, op)?;
            let meta = orbit_core::api::full_sync_backup_v2_api::peek_v2_meta_from_path(
                Path::new(&input.path),
                &input.sync_password,
            )
            .map_err(|e| e.to_string())?;
            Ok(json!({
                "manifest": meta.manifest,
                "schema_version": serde_json::from_str::<Value>(&meta.schema_version_json)
                    .unwrap_or(Value::Null),
            }))
        })(),
        // ---------- 活动流 ----------
        "list_task_activity" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                task_id: i64,
                #[serde(default)]
                limit: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let rows = RUNTIME
                    .block_on(orbit_core::api::activity_log_api::list_task_activity(
                        pool,
                        input.task_id,
                        input.limit,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "activity": rows }))
            })
        })(),
        "log_activity" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                task_id: i64,
                task_title: String,
                action: String,
                #[serde(default)]
                detail_json: Option<String>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::activity_log_api::log_activity(
                        pool,
                        input.task_id,
                        &input.task_title,
                        &input.action,
                        input.detail_json.as_deref().unwrap_or("{}"),
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "logged": true }))
            })
        })(),
        "prune_activity" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                keep_days: i64,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let pruned = RUNTIME
                    .block_on(orbit_core::api::activity_log_api::prune_old(
                        pool,
                        input.keep_days,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "pruned": pruned }))
            })
        })(),
        // ---------- 附件 ----------
        "list_task_attachments" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                task_id: i64,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let rows = RUNTIME
                    .block_on(orbit_core::api::asset_api::get_task_attachments(
                        pool,
                        input.task_id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "attachments": rows }))
            })
        })(),
        "add_task_attachment_from_path" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                task_id: i64,
                file_name: String,
                mime_type: String,
                source_path: String,
                #[serde(default)]
                attachments_dir: Option<String>,
            }
            let input: Input = parse(payload, op)?;
            with_state(|state| {
                let dir = input
                    .attachments_dir
                    .clone()
                    .unwrap_or_else(|| attachments_dir_of(state));
                let view = RUNTIME
                    .block_on(orbit_core::api::asset_api::add_task_attachment_from_path(
                        &state.pool,
                        &dir,
                        input.task_id,
                        &input.file_name,
                        &input.mime_type,
                        Path::new(&input.source_path),
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "attachment": view }))
            })
        })(),
        "remove_task_attachment" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                link_id: i64,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::asset_api::remove_task_attachment(
                        pool,
                        input.link_id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "removed": input.link_id }))
            })
        })(),
        // ---------- 当日排程 ----------
        "plan_day" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                prefs: Option<Value>,
                #[serde(default)]
                now_ms: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            let mut prefs_value = input.prefs.unwrap_or_else(|| json!({}));
            let default =
                serde_json::to_value(orbit_core::api::day_planner_api::DayPlanPrefs::default())
                    .unwrap_or(Value::Null);
            if let (Some(obj), Some(def)) = (prefs_value.as_object_mut(), default.as_object()) {
                for (k, dv) in def {
                    obj.entry(k.clone()).or_insert_with(|| dv.clone());
                }
            }
            let prefs: orbit_core::api::day_planner_api::DayPlanPrefs =
                serde_json::from_value(prefs_value)
                    .map_err(|e| format!("[invalid_input] plan_day prefs 解析失败: {e}"))?;
            let now_ms = input.now_ms.unwrap_or_else(now_ms_i64);
            with_pool(|pool| {
                let plan = RUNTIME
                    .block_on(orbit_core::api::day_planner_api::plan_day(
                        pool, &prefs, now_ms,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "plan": plan }))
            })
        })(),
        "apply_day_plan" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                day_start_ms: i64,
                slots: Vec<orbit_core::api::day_planner_api::ApplySlotInput>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let result = RUNTIME
                    .block_on(orbit_core::api::day_planner_api::apply_day_plan(
                        pool,
                        input.day_start_ms,
                        &input.slots,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "result": result }))
            })
        })(),
        "get_day_plan_prefs" => with_pool(|pool| {
            let prefs = RUNTIME
                .block_on(orbit_core::api::day_planner_api::get_day_plan_prefs(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "prefs": prefs }))
        }),
        "set_day_plan_prefs" => (|| {
            let prefs = parse_day_plan_prefs(payload, op)?;
            with_pool(|pool| {
                let saved = RUNTIME
                    .block_on(orbit_core::api::day_planner_api::set_day_plan_prefs(
                        pool, &prefs,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "prefs": saved }))
            })
        })(),
        // ---------- 项目回顾 ----------
        "list_projects_due_for_review" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                now_ms: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            let now_ms = input.now_ms.unwrap_or_else(now_ms_i64);
            with_pool(|pool| {
                let rows = RUNTIME
                    .block_on(
                        orbit_core::api::project_review_api::list_projects_due_for_review(
                            pool, now_ms,
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "projects": rows }))
            })
        })(),
        "mark_project_reviewed" => (|| {
            let id = parse_id(payload, op)?;
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(orbit_core::api::project_review_api::mark_project_reviewed(
                        pool, id,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        "set_project_review_interval" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                id: i64,
                #[serde(default)]
                days: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(
                        orbit_core::api::project_review_api::set_project_review_interval(
                            pool, input.id, input.days,
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        "snooze_project_review" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                id: i64,
                days: i64,
                #[serde(default)]
                now_ms: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            let now_ms = input.now_ms.unwrap_or_else(now_ms_i64);
            with_pool(|pool| {
                let project = RUNTIME
                    .block_on(orbit_core::api::project_review_api::snooze_project_review(
                        pool, input.id, input.days, now_ms,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "project": project }))
            })
        })(),
        // ---------- 诊断 ----------
        "diagnostics_snapshot" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                attachments_dir: Option<String>,
            }
            let input: Input = parse(payload, op)?;
            with_state(|state| {
                let dir = input
                    .attachments_dir
                    .clone()
                    .unwrap_or_else(|| attachments_dir_of(state));
                let snapshot = RUNTIME
                    .block_on(orbit_core::api::diagnostics_api::diagnostics_snapshot(
                        &state.pool,
                        &dir,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "snapshot": snapshot }))
            })
        })(),
        // ---------- 通知历史 ----------
        "log_notification" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                kind: String,
                #[serde(default)]
                task_id: Option<i64>,
                task_title: String,
                #[serde(default)]
                reminder_id: Option<i64>,
                #[serde(default)]
                payload: Option<String>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                RUNTIME
                    .block_on(orbit_core::api::notification_log_api::log_notification(
                        pool,
                        &input.kind,
                        input.task_id,
                        &input.task_title,
                        input.reminder_id,
                        input.payload.as_deref().unwrap_or("{}"),
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "logged": true }))
            })
        })(),
        "list_notification_log" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                kind: Option<String>,
                #[serde(default)]
                limit: Option<i64>,
            }
            let input: Input = parse(payload, op)?;
            with_pool(|pool| {
                let rows = RUNTIME
                    .block_on(
                        orbit_core::api::notification_log_api::list_notification_log(
                            pool,
                            input.kind,
                            input.limit,
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "items": rows }))
            })
        })(),
        "clear_notification_log" => with_pool(|pool| {
            let cleared = RUNTIME
                .block_on(orbit_core::api::notification_log_api::clear_notification_log(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "cleared": cleared }))
        }),
        // ---------- 明文导出 / ICS ----------
        "export_plaintext_json" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                exclude_deleted: Option<bool>,
            }
            let input: Input = parse(payload, op)?;
            let exclude = input.exclude_deleted.unwrap_or(true);
            with_pool(|pool| {
                let result = RUNTIME
                    .block_on(
                        orbit_core::api::plaintext_export_api::export_plaintext_json(pool, exclude),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "content": result.content, "table_counts": result.table_counts }))
            })
        })(),
        "export_plaintext_csv" => (|| {
            #[derive(serde::Deserialize)]
            struct Input {
                #[serde(default)]
                exclude_deleted: Option<bool>,
            }
            let input: Input = parse(payload, op)?;
            let exclude = input.exclude_deleted.unwrap_or(true);
            with_pool(|pool| {
                let result = RUNTIME
                    .block_on(orbit_core::api::plaintext_export_api::export_plaintext_csv(
                        pool, exclude,
                    ))
                    .map_err(|e| e.to_string())?;
                Ok(json!({ "content": result.content, "table_counts": result.table_counts }))
            })
        })(),
        "export_ics" => with_pool(|pool| {
            let result = RUNTIME
                .block_on(orbit_core::api::ics_export_api::export_ics(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "content": result.content,
                "table_counts": result.table_counts,
                "suggested_filename": result.suggested_filename,
            }))
        }),
        // ---------- 节假日 ----------
        "list_holidays" => with_pool(|pool| {
            let rows = RUNTIME
                .block_on(orbit_core::api::holiday_api::list_holidays(pool))
                .map_err(|e| e.to_string())?;
            Ok(json!({ "holidays": rows }))
        }),
        "builtin_holidays" => {
            let rows = orbit_core::api::holiday_api::builtin_holidays();
            Ok(json!({ "holidays": rows }))
        }
        other => Err(format!("[unknown_op] 未知 op: {other}")),
    };
    match result {
        Ok(value) => ok_json(value),
        Err(message) => err_json(message),
    }
}

/// 已实现 op 清单（供 ping 与文档/测试对拍，避免新增 op 漏登记）。
const OPS: &[&str] = &[
    "ping",
    "init",
    "create_task",
    "get_task",
    "update_task",
    "delete_task",
    "complete_task",
    "list_tasks",
    "list_tasks_with_description",
    "list_tasks_page",
    "task_detail",
    "task_overview",
    "search",
    "stats",
    "list_projects",
    "list_archived_projects",
    "get_project",
    "create_project",
    "update_project",
    "delete_project",
    "list_labels",
    "get_label",
    "create_label",
    "update_label",
    "delete_label",
    "create_task_label",
    "delete_task_label",
    "list_subtasks",
    "get_subtask",
    "create_subtask",
    "update_subtask",
    "delete_subtask",
    "toggle_subtask_done",
    "list_comments",
    "get_comment",
    "create_comment",
    "delete_comment",
    "list_relations",
    "get_relation",
    "create_relation",
    "delete_relation",
    "list_reminders",
    "get_reminder",
    "create_reminder",
    "delete_reminder",
    "list_saved_filters",
    "create_saved_filter",
    "update_saved_filter",
    "delete_saved_filter",
    "list_templates",
    "create_template",
    "update_template",
    "delete_template",
    "get_trash_retention",
    "set_trash_retention",
    "trash_meta",
    "list_trash_tasks",
    "restore_trash_task",
    "purge_trash_task",
    "purge_all_trash",
    "purge_expired_trash",
    "export_backup_v2",
    "import_backup_v2",
    "peek_backup_v2",
    "list_task_activity",
    "log_activity",
    "prune_activity",
    "list_task_attachments",
    "add_task_attachment_from_path",
    "remove_task_attachment",
    "plan_day",
    "apply_day_plan",
    "get_day_plan_prefs",
    "set_day_plan_prefs",
    "list_projects_due_for_review",
    "mark_project_reviewed",
    "set_project_review_interval",
    "snooze_project_review",
    "diagnostics_snapshot",
    "log_notification",
    "list_notification_log",
    "clear_notification_log",
    "export_plaintext_json",
    "export_plaintext_csv",
    "export_ics",
    "list_holidays",
    "builtin_holidays",
];

fn orbit_core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// ── C ABI（iOS cinterop / 任意 C 宿主）──

/// C ABI 入口：传入 op 与 payload（NUL 结尾 UTF-8），返回新分配的 JSON 字符串
/// （NUL 结尾）；调用方必须用 [orbit_cmp_ffi_free] 释放。
#[unsafe(no_mangle)]
pub extern "C" fn orbit_cmp_ffi_call(op: *const c_char, payload: *const c_char) -> *mut c_char {
    if op.is_null() || payload.is_null() {
        return to_c_string(err_json("[invalid_input] op/payload 为空指针"));
    }
    let op_str = unsafe { CStr::from_ptr(op) }.to_string_lossy();
    let payload_str = unsafe { CStr::from_ptr(payload) }.to_string_lossy();
    to_c_string(dispatch(&op_str, &payload_str))
}

/// 释放 [orbit_cmp_ffi_call] 返回的字符串。
#[unsafe(no_mangle)]
pub extern "C" fn orbit_cmp_ffi_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

fn to_c_string(text: String) -> *mut c_char {
    CString::new(text)
        .unwrap_or_else(|_| {
            CString::new("{\"ok\":false,\"error\":\"NUL byte in response\"}").unwrap()
        })
        .into_raw()
}

// ── JNI 入口（Android / 桌面 JVM；iOS 不编译）──

#[cfg(not(target_os = "ios"))]
mod jni_entry {
    use super::dispatch;
    use jni::objects::{JClass, JString};
    use jni::sys::jstring;
    use jni::JNIEnv;

    /// Kotlin: `cn.wait.orbit.cmp.core.ffi.OrbitCoreNativeJni.nativeCall(op, payload)`。
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_cn_wait_orbit_cmp_core_ffi_OrbitCoreNativeJni_nativeCall(
        mut env: JNIEnv,
        __class: JClass,
        op: JString,
        payload: JString,
    ) -> jstring {
        let op_str: String = env.get_string(&op).map(|s| s.into()).unwrap_or_default();
        let payload_str: String = env
            .get_string(&payload)
            .map(|s| s.into())
            .unwrap_or_default();
        let response = dispatch(&op_str, &payload_str);
        match env.new_string(response) {
            Ok(value) => value.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 全局 STATE 为进程单例：测试串行执行，避免互相覆盖连接池。
    static TEST_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

    fn init_temp(dir: &tempfile::TempDir) -> Value {
        let out = dispatch(
            "init",
            &json!({ "base_dir": dir.path().display().to_string() }).to_string(),
        );
        serde_json::from_str(&out).unwrap()
    }

    fn call_ok(op: &str, payload: Value) -> Value {
        let out = dispatch(op, &payload.to_string());
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{op} → {out}");
        v
    }

    #[test]
    fn ping_returns_json() {
        let out = dispatch("ping", "{}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["bridge"], "orbit-cmp-ffi");
        assert_eq!(v["ops"], OPS.len());
    }

    #[test]
    fn unknown_op_returns_error_json() {
        let out = dispatch("nope", "{}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], false);
        assert!(v["error"].as_str().unwrap().contains("unknown_op"));
    }

    #[test]
    fn init_create_get_list_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        let v = init_temp(&dir);
        assert_eq!(v["ok"], true, "{v}");
        let created = call_ok("create_task", json!({ "title": "ffi probe task" }));
        let id = created["task"]["id"].as_i64().unwrap();
        let got = call_ok("get_task", json!({ "id": id }));
        assert_eq!(got["task"]["title"], "ffi probe task");
        let list = call_ok("list_tasks", json!({ "page": 1, "page_size": 20 }));
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
        assert_eq!(list["items"][0]["title"], "ffi probe task");
    }

    #[test]
    fn todo_domain_crud_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);

        let project = call_ok(
            "create_project",
            json!({ "title": "核心项目", "hex_color": "#123456" }),
        );
        let project_id = project["project"]["id"].as_i64().unwrap();
        let label = call_ok(
            "create_label",
            json!({ "title": "标签A", "hex_color": "#EF4444" }),
        );
        let label_id = label["label"]["id"].as_i64().unwrap();
        let due = 1_800_000_000_000i64;
        let task = call_ok(
            "create_task",
            json!({
                "title": "FFI 任务",
                "project_id": project_id,
                "priority": 3,
                "due_date": due,
            }),
        );
        let task_id = task["task"]["id"].as_i64().unwrap();
        let other = call_ok("create_task", json!({ "title": "关联任务" }));
        let other_id = other["task"]["id"].as_i64().unwrap();

        let link = call_ok(
            "create_task_label",
            json!({ "task_id": task_id, "label_id": label_id }),
        );
        let link_id = link["task_label"]["id"].as_i64().unwrap();
        let subtask = call_ok(
            "create_subtask",
            json!({ "task_id": task_id, "title": "子任务一" }),
        );
        let subtask_id = subtask["subtask"]["id"].as_i64().unwrap();
        call_ok(
            "toggle_subtask_done",
            json!({ "id": subtask_id, "done": true }),
        );
        let comment = call_ok(
            "create_comment",
            json!({ "task_id": task_id, "content": "评论一" }),
        );
        assert!(comment["comment"]["id"].as_i64().is_some());
        let reminder = call_ok(
            "create_reminder",
            json!({ "task_id": task_id, "remind_at": due, "is_constant": 1, "constant_interval_ms": 600_000 }),
        );
        assert_eq!(reminder["reminder"]["is_constant"], 1);
        let relation = call_ok(
            "create_relation",
            json!({ "task_id": task_id, "other_task_id": other_id, "relation_type": "relates_to" }),
        );
        assert!(relation["relation"]["id"].as_i64().is_some());

        let updated = call_ok(
            "update_task",
            json!({ "id": task_id, "title": "FFI 任务（已改）", "priority": 4 }),
        );
        assert_eq!(updated["task"]["title"], "FFI 任务（已改）");
        let detail = call_ok("task_detail", json!({ "id": task_id }));
        assert_eq!(detail["detail"]["title"], "FFI 任务（已改）");
        assert_eq!(detail["detail"]["subtasks"].as_array().unwrap().len(), 1);
        assert_eq!(detail["detail"]["subtasks"][0]["done"], 1);
        assert_eq!(detail["detail"]["labels"].as_array().unwrap().len(), 1);
        assert_eq!(detail["detail"]["comments"].as_array().unwrap().len(), 1);
        assert_eq!(detail["detail"]["reminders"].as_array().unwrap().len(), 1);
        assert_eq!(detail["detail"]["relations"].as_array().unwrap().len(), 1);
        assert_eq!(detail["detail"]["percent_done"], 100.0);

        let page = call_ok(
            "list_tasks_page",
            json!({ "filter": { "sort_key": "due", "sort_dir": "asc" }, "limit": 10 }),
        );
        assert_eq!(page["page"]["items"].as_array().unwrap().len(), 2);
        let search = call_ok("search", json!({ "keyword": "FFI 任务" }));
        assert_eq!(search["result"]["tasks"].as_array().unwrap().len(), 1);
        let stats = call_ok("stats", json!({ "year": 2026 }));
        assert!(stats["stats"]["overview"].is_object());

        call_ok("delete_task_label", json!({ "id": link_id }));
        call_ok(
            "delete_relation",
            json!({ "id": relation["relation"]["id"] }),
        );
        call_ok("delete_subtask", json!({ "id": subtask_id }));
        call_ok("delete_project", json!({ "id": project_id }));
        let projects = call_ok("list_projects", json!({ "page_size": 50 }));
        // 基线迁移自带「收件箱」默认项目；只断言本次创建的项目已软删隐藏。
        assert!(
            projects["projects"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["title"] != "核心项目"),
            "projects={projects}"
        );
    }

    #[test]
    fn complete_recurring_task_creates_next_instance() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);
        let created = call_ok(
            "create_task",
            json!({
                "title": "重复任务",
                "due_date": 1_800_000_000_000i64,
                "repeat_mode": 1,
                "repeat_after": 1,
            }),
        );
        let id = created["task"]["id"].as_i64().unwrap();
        let done = call_ok("complete_task", json!({ "id": id }));
        assert_eq!(done["task"]["done"], 1);
        assert!(done["next_instance"].is_object());
        assert_ne!(done["next_instance"]["id"], done["task"]["id"]);
    }

    #[test]
    fn backup_v2_export_peek_import_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);
        call_ok("create_project", json!({ "title": "备份项目" }));
        call_ok("create_task", json!({ "title": "备份任务", "priority": 2 }));
        let backup = dir.path().join("roundtrip.orfullsync");
        let exported = call_ok(
            "export_backup_v2",
            json!({
                "path": backup.display().to_string(),
                "sync_password": "fixture-pass-123",
                "device_id": "ffi-test-device",
            }),
        );
        assert!(exported["file_size"].as_u64().unwrap() > 0);
        assert_eq!(exported["table_counts"]["todo_tasks"], 1);
        let peeking = call_ok(
            "peek_backup_v2",
            json!({
                "path": backup.display().to_string(),
                "sync_password": "fixture-pass-123",
            }),
        );
        assert_eq!(peeking["manifest"]["device_id"], "ffi-test-device");

        // 换空库导入，验证来自备份的任务/项目恢复。
        let dir2 = tempfile::tempdir().unwrap();
        init_temp(&dir2);
        let imported = call_ok(
            "import_backup_v2",
            json!({
                "path": backup.display().to_string(),
                "sync_password": "fixture-pass-123",
            }),
        );
        assert_eq!(
            imported["import"]["success_count"].as_i64().unwrap() >= 2,
            true
        );
        let tasks = call_ok("list_tasks", json!({ "page": 1, "page_size": 20 }));
        assert_eq!(tasks["items"].as_array().unwrap().len(), 1);
        assert_eq!(tasks["items"][0]["title"], "备份任务");
    }

    #[test]
    fn core_task_json_covers_cross_shell_fixture_keys() {
        let _guard = TEST_LOCK.lock();
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../fixtures/cross-shell/task_flutter_dto_v1.json"
        ))
        .expect("跨端 DTO 夹具必须是合法 JSON");
        let fixture_keys: Vec<&String> = fixture
            .as_object()
            .expect("夹具应为 JSON 对象")
            .keys()
            .collect();

        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);
        let created = call_ok(
            "create_task",
            json!({ "title": "schema fixture task", "priority": 4, "duration_minutes": 45 }),
        );
        let task = created["task"].as_object().expect("task 应为 JSON 对象");
        for key in fixture_keys {
            assert!(
                task.contains_key(key),
                "core TodoTask 输出缺少跨端夹具字段 `{key}`"
            );
        }
    }

    #[test]
    fn saved_filter_and_template_crud_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);

        let filter = call_ok(
            "create_saved_filter",
            json!({
                "name": "高优筛选",
                "conditions": "{\"priority_min\":4,\"favorite_only\":true}",
                "sort_order": 1,
            }),
        );
        let filter_id = filter["saved_filter"]["id"].as_i64().unwrap();
        let listed = call_ok("list_saved_filters", json!({}));
        assert_eq!(listed["saved_filters"].as_array().unwrap().len(), 1);
        let updated = call_ok(
            "update_saved_filter",
            json!({
                "id": filter_id,
                "name": "高优筛选（改）",
                "conditions": "{\"due_overdue\":true}",
            }),
        );
        assert_eq!(updated["saved_filter"]["name"], "高优筛选（改）");
        call_ok("delete_saved_filter", json!({ "id": filter_id }));
        let after = call_ok("list_saved_filters", json!({}));
        assert!(after["saved_filters"].as_array().unwrap().is_empty());

        let bad = dispatch(
            "create_saved_filter",
            &json!({ "name": "非法", "conditions": "{\"unknown_key\":1}" }).to_string(),
        );
        let bad: Value = serde_json::from_str(&bad).unwrap();
        assert_eq!(bad["ok"], false);

        let template = call_ok(
            "create_template",
            json!({
                "name": "周报模板",
                "payload": "{\"title\":\"周报\",\"priority\":2,\"subtasks\":[\"写周报\"]}",
                "sort_order": 1,
            }),
        );
        let template_id = template["template"]["id"].as_i64().unwrap();
        let listed = call_ok("list_templates", json!({}));
        assert_eq!(listed["templates"].as_array().unwrap().len(), 1);
        let updated = call_ok(
            "update_template",
            json!({
                "id": template_id,
                "name": "周报模板（改）",
                "payload": "{\"title\":\"周报 2\"}",
            }),
        );
        assert_eq!(updated["template"]["name"], "周报模板（改）");
        call_ok("delete_template", json!({ "id": template_id }));
        let after = call_ok("list_templates", json!({}));
        assert!(after["templates"].as_array().unwrap().is_empty());
    }

    #[test]
    fn trash_retention_restore_purge_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);

        let created = call_ok("create_task", json!({ "title": "回收任务" }));
        let id = created["task"]["id"].as_i64().unwrap();
        call_ok("delete_task", json!({ "id": id }));
        let trash = call_ok("list_trash_tasks", json!({}));
        assert_eq!(trash["tasks"].as_array().unwrap().len(), 1);

        let restored = call_ok("restore_trash_task", json!({ "id": id }));
        assert_eq!(restored["task"]["title"], "回收任务");
        call_ok("delete_task", json!({ "id": id }));
        call_ok("purge_trash_task", json!({ "id": id }));
        let trash = call_ok("list_trash_tasks", json!({}));
        assert!(trash["tasks"].as_array().unwrap().is_empty());

        call_ok("set_trash_retention", json!({ "days": 30 }));
        let retention = call_ok("get_trash_retention", json!({}));
        assert_eq!(retention["retention_days"], 30);
        let meta = call_ok("trash_meta", json!({}));
        assert_eq!(meta["meta"]["retention_days"], 30);
        let bad = dispatch("set_trash_retention", &json!({ "days": 13 }).to_string());
        let bad: Value = serde_json::from_str(&bad).unwrap();
        assert_eq!(bad["ok"], false);

        let second = call_ok("create_task", json!({ "title": "批量回收" }));
        let second_id = second["task"]["id"].as_i64().unwrap();
        call_ok("delete_task", json!({ "id": second_id }));
        let purged = call_ok("purge_all_trash", json!({}));
        assert_eq!(purged["purged"].as_i64().unwrap(), 1);
        let stats = call_ok("purge_expired_trash", json!({}));
        assert!(stats["stats"].is_object());
    }

    #[test]
    fn activity_attachments_planner_and_review_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);

        let created = call_ok("create_task", json!({ "title": "二期任务" }));
        let task_id = created["task"]["id"].as_i64().unwrap();

        call_ok(
            "log_activity",
            json!({
                "task_id": task_id,
                "task_title": "二期任务",
                "action": "update",
                "detail_json": "{\"fields\":[\"title\"]}",
            }),
        );
        let activity = call_ok("list_task_activity", json!({ "task_id": task_id }));
        let rows = activity["activity"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["action"], "update");
        let pruned = call_ok("prune_activity", json!({ "keep_days": 30 }));
        assert_eq!(pruned["pruned"].as_i64().unwrap(), 0);

        let source = dir.path().join("sample.txt");
        std::fs::write(&source, b"hello orbit ffi").unwrap();
        let added = call_ok(
            "add_task_attachment_from_path",
            json!({
                "task_id": task_id,
                "file_name": "sample.txt",
                "mime_type": "text/plain",
                "source_path": source.display().to_string(),
            }),
        );
        let link_id = added["attachment"]["link_id"].as_i64().unwrap();
        assert_eq!(added["attachment"]["original_name"], "sample.txt");
        let listed = call_ok("list_task_attachments", json!({ "task_id": task_id }));
        assert_eq!(listed["attachments"].as_array().unwrap().len(), 1);
        call_ok("remove_task_attachment", json!({ "link_id": link_id }));
        let listed = call_ok("list_task_attachments", json!({ "task_id": task_id }));
        assert!(listed["attachments"].as_array().unwrap().is_empty());

        let prefs = call_ok("get_day_plan_prefs", json!({}));
        assert_eq!(prefs["prefs"]["granularity_minutes"], 15);
        let saved = call_ok(
            "set_day_plan_prefs",
            json!({ "work_start_minute": 540, "work_end_minute": 1080, "granularity_minutes": 20 }),
        );
        assert_eq!(saved["prefs"]["granularity_minutes"], 20);
        let now_ms = now_ms_i64();
        let plan = call_ok("plan_day", json!({ "now_ms": now_ms }));
        assert!(plan["plan"]["slots"].is_array());
        let day_start = plan["plan"]["day_start_ms"].as_i64().unwrap();
        let applied = call_ok(
            "apply_day_plan",
            json!({
                "day_start_ms": day_start,
                "slots": [{ "task_id": task_id, "start_ms": day_start + 9 * 3_600_000_i64 }],
            }),
        );
        assert_eq!(applied["result"]["applied"].as_array().unwrap().len(), 1);

        let project = call_ok("create_project", json!({ "title": "回顾项目" }));
        let project_id = project["project"]["id"].as_i64().unwrap();
        let interval = call_ok(
            "set_project_review_interval",
            json!({ "id": project_id, "days": 7 }),
        );
        assert_eq!(interval["project"]["review_interval_days"], 7);
        let due = call_ok("list_projects_due_for_review", json!({ "now_ms": now_ms }));
        assert!(due["projects"].is_array());
        let reviewed = call_ok("mark_project_reviewed", json!({ "id": project_id }));
        assert!(reviewed["project"]["review_last_at"].is_i64());
        let snoozed = call_ok(
            "snooze_project_review",
            json!({ "id": project_id, "days": 3, "now_ms": now_ms }),
        );
        assert!(snoozed["project"]["review_snooze_until"].is_i64());
    }

    #[test]
    fn notification_exports_diagnostics_and_holidays_roundtrip() {
        let _guard = TEST_LOCK.lock();
        let dir = tempfile::tempdir().unwrap();
        init_temp(&dir);
        let created = call_ok("create_task", json!({ "title": "导出任务" }));
        let task_id = created["task"]["id"].as_i64().unwrap();

        call_ok(
            "log_notification",
            json!({
                "kind": "reminder_due",
                "task_id": task_id,
                "task_title": "导出任务",
                "payload": "{\"remind_at\":1800000000000}",
            }),
        );
        let items = call_ok("list_notification_log", json!({ "limit": 10 }));
        assert_eq!(items["items"].as_array().unwrap().len(), 1);
        let filtered = call_ok("list_notification_log", json!({ "kind": "snooze" }));
        assert!(filtered["items"].as_array().unwrap().is_empty());
        let cleared = call_ok("clear_notification_log", json!({}));
        assert!(cleared["cleared"].as_i64().unwrap() >= 1);

        let plain_json = call_ok("export_plaintext_json", json!({}));
        assert!(plain_json["content"].as_str().unwrap().contains("导出任务"));
        assert!(plain_json["table_counts"]["todo_tasks"].as_u64().unwrap() >= 1);
        let plain_csv = call_ok("export_plaintext_csv", json!({ "exclude_deleted": true }));
        assert!(plain_csv["content"].as_str().unwrap().contains("导出任务"));
        let ics = call_ok("export_ics", json!({}));
        assert!(ics["content"].as_str().unwrap().contains("BEGIN:VCALENDAR"));
        assert!(ics["suggested_filename"]
            .as_str()
            .unwrap()
            .ends_with(".ics"));

        let snapshot = call_ok("diagnostics_snapshot", json!({}));
        assert!(snapshot["snapshot"]["table_rows"].is_array());
        assert!(snapshot["snapshot"]["db_size_bytes"].as_i64().unwrap() > 0);

        let holidays = call_ok("list_holidays", json!({}));
        assert!(!holidays["holidays"].as_array().unwrap().is_empty());
        let builtin = call_ok("builtin_holidays", json!({}));
        assert!(!builtin["holidays"].as_array().unwrap().is_empty());
    }
}
