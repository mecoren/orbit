//! 数据库生命周期与 JSON 路由分派。
//!
//! 口径与 `apps/desktop-gpui/src/service.rs` 一致：
//! - 数据目录 = `<系统数据目录>/cn.wait.orbit`（debug 用 `cn.wait.orbit.dev`），
//!   `ORBIT_DATA_DIR` 可覆盖，兼容 `data_dir_override.json`；
//! - 已设置主密码时先返回 `unlockRequired`，解锁后才打开加密库；
//! - 全部读写转发 `orbit-core`，本文件只做参数搬运与错误透传。

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use chrono::{Local, TimeZone};
use orbit_core::api::{business_api, saved_filter_api, stats_api, template_api, todo_api, trash_api};
use orbit_core::crypto::master_auth::{db_key_to_hex, unlock_master_auth};
use orbit_core::db::lifecycle;
use orbit_core::db::pool::{init_pool, init_pool_unencrypted};
use orbit_core::models::business::{
    ListFilter, TodoCommentCreateInput, TodoLabelCreateInput, TodoLabelUpdateInput,
    TodoProjectCreateInput, TodoProjectUpdateInput, TodoSubtaskCreateInput, TodoSubtaskUpdateInput,
    TodoTaskCreateInput, TodoTaskLabelCreateInput, TodoTaskUpdateInput,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;

/// 正式数据目录标识（与 tauri.conf.json identifier 一致）
const APP_IDENTIFIER: &str = "cn.wait.orbit";
/// debug 构建隔离目录，避免开发数据污染正式库
const DEV_IDENTIFIER: &str = "cn.wait.orbit.dev";
const OVERRIDE_FILE_NAME: &str = "data_dir_override.json";

pub struct Service {
    rt: tokio::runtime::Runtime,
    data_dir: PathBuf,
    pool: Mutex<Option<SqlitePool>>,
}

static SERVICE: OnceLock<Service> = OnceLock::new();

fn service() -> &'static Service {
    SERVICE.get_or_init(|| {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("orbit-core")
            .build()
            .expect("创建 orbit-core tokio runtime 失败");
        Service {
            rt,
            data_dir: resolve_data_dir(),
            pool: Mutex::new(None),
        }
    })
}

/// 生效数据目录（与 GPUI 壳同口径）。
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

/// 设备标识（与 GPUI `settings::ensure_device_id` 同口径；写 `settings.json`）。
fn ensure_device_id(dir: &std::path::Path) -> String {
    let path = dir.join("settings.json");
    let mut root: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}));
    if let Some(id) = root
        .get("device_id")
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
    {
        return id.to_owned();
    }
    let id: String = orbit_core::crypto::random_bytes(16)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    root["device_id"] = json!(id);
    let _ = std::fs::write(&path, serde_json::to_string_pretty(&root).unwrap_or_default());
    id
}

fn local_today_zero() -> i64 {
    let now = Local::now();
    let midnight = now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default();
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| now.timestamp_millis() - now.timestamp_millis() % 86_400_000)
}

fn take_pool() -> Result<SqlitePool, String> {
    let svc = service();
    svc.pool
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
        .ok_or_else(|| "[database] 数据库未初始化".to_string())
}

fn store_pool(pool: SqlitePool) {
    let svc = service();
    *svc
        .pool
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(pool);
}

/// 同步入口：由 `#[module]` 的 `blocking` 在线程池里调用。
pub fn dispatch(route: &str, body: &str) -> Result<String, String> {
    let svc = service();
    let body: Value = if body.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(body).map_err(|e| format!("请求体不是合法 JSON：{e}"))?
    };
    let result = svc
        .rt
        .block_on(dispatch_async(route, body))
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

async fn dispatch_async(route: &str, body: Value) -> Result<Value, String> {
    match route {
        "boot" => boot().await,
        "unlock" => {
            let password = body
                .get("password")
                .and_then(Value::as_str)
                .ok_or_else(|| "unlock 缺少 password".to_string())?;
            unlock(password).await
        }
        "snapshot" => {
            let pool = take_pool()?;
            snapshot(&pool).await
        }
        "app.info" => Ok(json!({
            "dataDir": service().data_dir.to_string_lossy(),
            "unlockRequired": lifecycle::has_master_auth(&service().data_dir),
        })),
        "task.create" => {
            let pool = take_pool()?;
            let input: TodoTaskCreateInput = from_body(body)?;
            let task = business_api::create_todo_task(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "task.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoTaskUpdateInput = from_field(&body, "input")?;
            let task = business_api::update_todo_task(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "task.complete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let result = todo_api::complete_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "task.uncomplete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoTaskUpdateInput =
                serde_json::from_value(json!({"done": 0, "done_at": null, "status": "pending"}))
                    .map_err(|e| e.to_string())?;
            let task = business_api::update_todo_task(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "task.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "task.get" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let task = business_api::get_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "task.detail" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let detail = todo_api::get_todo_task_detail(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(detail))
        }
        "task.duplicate" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let task = todo_api::duplicate_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "task.position" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let position = body
                .get("position")
                .and_then(Value::as_f64)
                .ok_or_else(|| "task.position 缺少 position".to_string())?;
            todo_api::update_todo_task_position(&pool, id, position)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "task.list" => {
            let pool = take_pool()?;
            let filter: ListFilter = body
                .get("filter")
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            let tasks = business_api::list_todo_tasks_with_description(&pool, &filter)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(tasks))
        }
        "subtask.create" => {
            let pool = take_pool()?;
            let input: TodoSubtaskCreateInput = from_body(body)?;
            let row = business_api::create_todo_subtask(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "subtask.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoSubtaskUpdateInput = from_field(&body, "input")?;
            let row = business_api::update_todo_subtask(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "subtask.toggle" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let done = body
                .get("done")
                .and_then(Value::as_bool)
                .ok_or_else(|| "subtask.toggle 缺少 done".to_string())?;
            todo_api::toggle_todo_subtask_done(&pool, id, done)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "subtask.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_subtask(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "subtask.promote" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let task = todo_api::promote_todo_subtask(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "comment.create" => {
            let pool = take_pool()?;
            let input: TodoCommentCreateInput = from_body(body)?;
            let row = business_api::create_todo_comment(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "comment.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_comment(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "project.create" => {
            let pool = take_pool()?;
            let input: TodoProjectCreateInput = from_body(body)?;
            let row = business_api::create_todo_project(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "project.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoProjectUpdateInput = from_field(&body, "input")?;
            let row = business_api::update_todo_project(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "project.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_project(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "label.create" => {
            let pool = take_pool()?;
            let input: TodoLabelCreateInput = from_body(body)?;
            let row = business_api::create_todo_label(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "label.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoLabelUpdateInput = from_field(&body, "input")?;
            let row = business_api::update_todo_label(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "label.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_label(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "task.label.add" => {
            let pool = take_pool()?;
            let input: TodoTaskLabelCreateInput = from_body(body)?;
            let row = business_api::create_todo_task_label(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "task.label.remove" => {
            let pool = take_pool()?;
            let id = body
                .get("task_label_id")
                .and_then(Value::as_i64)
                .ok_or_else(|| "task.label.remove 缺少 task_label_id".to_string())?;
            business_api::delete_todo_task_label(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "trash.list" => {
            let pool = take_pool()?;
            let rows = trash_api::list_trashed_tasks(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let retention = trash_api::get_trash_retention_days(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"items": rows, "retentionDays": retention}))
        }
        "trash.restore" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let task = trash_api::restore_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(task))
        }
        "trash.purge" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            trash_api::purge_todo_task(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "trash.empty" => {
            let pool = take_pool()?;
            let count = trash_api::purge_all_trashed_tasks(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"purged": count}))
        }
        "search" => {
            let pool = take_pool()?;
            let keyword = body
                .get("keyword")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let limit = body.get("limit").and_then(Value::as_i64).unwrap_or(20) as i32;
            let result = business_api::search_all(&pool, keyword, limit)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "stats.aggregate" => {
            let pool = take_pool()?;
            let year = body.get("year").and_then(Value::as_i64);
            let result = stats_api::aggregate(&pool, year)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        other => Err(format!("未知路由：{other}")),
    }
}

fn from_body<T: serde::de::DeserializeOwned>(body: Value) -> Result<T, String> {
    serde_json::from_value(body).map_err(|e| format!("请求体字段不匹配：{e}"))
}

fn from_field<T: serde::de::DeserializeOwned>(body: &Value, field: &str) -> Result<T, String> {
    let value = body
        .get(field)
        .cloned()
        .ok_or_else(|| format!("缺少字段 `{field}`"))?;
    serde_json::from_value(value).map_err(|e| format!("字段 `{field}` 不匹配：{e}"))
}

fn id_of(body: &Value) -> Result<i64, String> {
    body.get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| "缺少 id".to_string())
}

async fn boot() -> Result<Value, String> {
    let svc = service();
    let device_id = ensure_device_id(&svc.data_dir);
    let _ = orbit_core::context::set_device_id(device_id);
    if lifecycle::has_master_auth(&svc.data_dir) {
        return Ok(json!({
            "unlockRequired": true,
            "dataDir": svc.data_dir.to_string_lossy(),
        }));
    }
    let pool = init_pool_unencrypted(&lifecycle::db_path(&svc.data_dir))
        .await
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    store_pool(pool.clone());
    snapshot(&pool).await
}

async fn unlock(password: &str) -> Result<Value, String> {
    let svc = service();
    let device_id = ensure_device_id(&svc.data_dir);
    let _ = orbit_core::context::set_device_id(device_id);
    let meta = lifecycle::load_master_auth(&svc.data_dir)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "主密码元数据不存在".to_string())?;
    let (db_key, upgraded) = unlock_master_auth(password, &meta).map_err(|e| e.to_string())?;
    if let Some(meta) = upgraded {
        lifecycle::save_master_auth(&svc.data_dir, &meta).map_err(|e| e.to_string())?;
    }
    let pragma_key = format!("x'{}'", db_key_to_hex(&db_key));
    let pool = init_pool(&lifecycle::db_path(&svc.data_dir), Some(&pragma_key))
        .await
        .map_err(|e| format!("加密数据库初始化失败：{e}"))?;
    store_pool(pool.clone());
    snapshot(&pool).await
}

/// 首屏快照：任务（上限 100k）+ 项目/标签/模板/筛选器 + 列表投影 + 计数。
async fn snapshot(pool: &SqlitePool) -> Result<Value, String> {
    let task_filter = ListFilter {
        page: 1,
        page_size: 100_000,
        ..Default::default()
    };
    let tasks = business_api::list_todo_tasks_with_description(pool, &task_filter)
        .await
        .map_err(|e| format!("任务加载失败：{e}"))?;
    let projects = business_api::list_todo_projects(
        pool,
        &ListFilter {
            page: 1,
            page_size: 1000,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| format!("项目加载失败：{e}"))?;
    let archived = business_api::list_archived_todo_projects(pool)
        .await
        .map_err(|e| format!("归档项目加载失败：{e}"))?;
    let labels = business_api::list_todo_labels(
        pool,
        &ListFilter {
            page: 1,
            page_size: 1000,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| format!("标签加载失败：{e}"))?;
    let templates = template_api::list_templates(pool)
        .await
        .map_err(|e| format!("模板加载失败：{e}"))?;
    let saved_filters = saved_filter_api::list_saved_filters(pool)
        .await
        .map_err(|e| format!("筛选器加载失败：{e}"))?;
    let task_labels = todo_api::task_labels_projection(pool)
        .await
        .map_err(|e| e.to_string())?;
    let task_reminders = todo_api::task_reminders_projection(pool)
        .await
        .map_err(|e| e.to_string())?;

    let today_zero = local_today_zero();
    let today_end = today_zero + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;
    let (mut undone, mut done, mut today, mut week, mut favorite, mut my_day) =
        (0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    for task in &tasks {
        if task.done != 0 {
            done += 1;
            continue;
        }
        undone += 1;
        if task.due_date.is_some_and(|due| due < today_end) {
            today += 1;
        }
        if task.due_date.is_some_and(|due| due < week_end) {
            week += 1;
        }
        if task.is_favorite != 0 {
            favorite += 1;
        }
        if task.my_day_date.is_some_and(|day| day >= today_zero && day < today_end) {
            my_day += 1;
        }
    }

    Ok(json!({
        "dataDir": service().data_dir.to_string_lossy(),
        "tasks": tasks,
        "projects": projects,
        "archivedProjects": archived,
        "labels": labels,
        "templates": templates,
        "savedFilters": saved_filters,
        "taskLabels": task_labels,
        "taskReminders": task_reminders,
        "counts": {
            "all": undone + done,
            "undone": undone,
            "done": done,
            "today": today,
            "week": week,
            "favorite": favorite,
            "myDay": my_day,
        },
        "todayZero": today_zero,
    }))
}
