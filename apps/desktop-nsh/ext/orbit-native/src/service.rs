//! 数据库生命周期与 JSON 路由分派。
//!
//! 口径与 `apps/desktop-gpui/src/service.rs` 一致：
//! - 数据目录 = `<系统数据目录>/cn.wait.orbit`（debug 用 `cn.wait.orbit.dev`），
//!   `ORBIT_DATA_DIR` 可覆盖，兼容 `data_dir_override.json`；
//! - 已设置主密码时先返回 `unlockRequired`，解锁后才打开加密库；
//! - 全部读写转发 `orbit-core`，本文件只做参数搬运与错误透传。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use base64::Engine as _;
use chrono::{Local, TimeZone};
use orbit_core::api::{
    activity_log_api, asset_api, business_api, changelog_api, cloud_sync_api, csv_import_api,
    day_planner_api, db_maintenance_api, dev_seed_api, diagnostics_api, digest_api,
    full_sync_backup_api, holiday_api, ics_export_api, notification_log_api,
    oss_components_api, plaintext_export_api, project_review_api, saved_filter_api, stats_api,
    sync_conflict_api, template_api, todo_api, trash_api, ui_preferences_api,
};
use orbit_core::cloud_sync::progress::{ProgressSender, SyncProgress};
use orbit_core::crypto::master_auth::{
    change_master_auth_password, db_key_to_hex, init_master_auth, unlock_master_auth,
    verify_master_auth,
};
use orbit_core::db::lifecycle;
use orbit_core::db::migrate;
use orbit_core::db::pool::{init_pool, init_pool_unencrypted};
use orbit_core::db::repository::sync_config_repo::SyncConfigRepo;
use orbit_core::models::business::{
    ListFilter, TodoCommentCreateInput, TodoLabelCreateInput, TodoLabelUpdateInput,
    TodoProjectCreateInput, TodoProjectUpdateInput, TodoReminderCreateInput,
    TodoSavedFilterCreateInput, TodoSavedFilterUpdateInput, TodoSubtaskCreateInput,
    TodoSubtaskUpdateInput, TodoTaskCreateInput, TodoTaskLabelCreateInput, TodoTaskListItem,
    TodoTaskUpdateInput, TodoTemplateCreateInput, TodoTemplateUpdateInput,
};
use orbit_core::models::sync_config::{SyncConfigRecord, SyncConfigSaveInput};
use serde_json::{Value, json};
use sqlx::SqlitePool;

/// 正式数据目录标识（与 tauri.conf.json identifier 一致）
const APP_IDENTIFIER: &str = "cn.wait.orbit";
/// debug 构建隔离目录，避免开发数据污染正式库
const DEV_IDENTIFIER: &str = "cn.wait.orbit.dev";
/// 首屏任务快照上限（与 Rune 200k 同口径：超限截断并显式标记，避免静默丢数据）。
const SNAPSHOT_TASK_LIMIT: usize = 200_000;
const OVERRIDE_FILE_NAME: &str = "data_dir_override.json";

pub struct Service {
    rt: tokio::runtime::Runtime,
    data_dir: PathBuf,
    pool: Mutex<Option<SqlitePool>>,
}

static SERVICE: OnceLock<Service> = OnceLock::new();

/// 同步加密服务单例：Data Key 内存态必须跨路由存活（与 Rune/GPUI 壳同口径）。
///
/// 缓存键带数据目录，测试切换 ORBIT_DATA_DIR 时重建。
static SYNC_CRYPTO: Mutex<Option<(PathBuf, orbit_core::sync_crypto::SyncCryptoService)>> =
    Mutex::new(None);
/// 同步引擎单例：互斥锁/取消令牌/进度状态跨调用持久。
static SYNC_ENGINE: OnceLock<orbit_core::cloud_sync::engine::SyncEngine> = OnceLock::new();

/// 同步进度单槽（bounded：进程内只保留最新一帧，不累积）。Tauri 用事件流推送
/// `sync-progress`；NSH 桥是 JSON 请求-响应，壳层用 `sync.progress` 轮询等价拉取。
static SYNC_PROGRESS: Mutex<Option<(u64, SyncProgress)>> = Mutex::new(None);
static SYNC_PROGRESS_SEQ: AtomicU64 = AtomicU64::new(0);
/// 同步会话密码内存副本（keyring 静默恢复后给新建的 SyncEngine 挂载）。
static SYNC_SESSION_PASSWORD: Mutex<Option<String>> = Mutex::new(None);

/// 把 core 的 `SyncProgress` 写入单槽（trait 契约：不阻塞同步主流程）。
struct NshProgressSender;

impl ProgressSender for NshProgressSender {
    fn send(&self, progress: SyncProgress) {
        let seq = SYNC_PROGRESS_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
        if let Ok(mut slot) = SYNC_PROGRESS.lock() {
            *slot = Some((seq, progress));
        }
    }
}

fn reset_sync_progress() {
    if let Ok(mut slot) = SYNC_PROGRESS.lock() {
        *slot = None;
    }
}

/// 节假日范围补写进度单槽（bounded：只留最新一帧事件与失败年份列表，不累积）。
/// Tauri 侧由 `holiday-progress` 事件推送；NSH 桥以 `holiday.progress` 轮询拉取。
struct HolidayProgressSlot {
    seq: u64,
    running: bool,
    progress: Option<Value>,
    failed_years: Vec<i32>,
}

static HOLIDAY_PROGRESS: Mutex<HolidayProgressSlot> = Mutex::new(HolidayProgressSlot {
    seq: 0,
    running: false,
    progress: None,
    failed_years: Vec::new(),
});

fn begin_holiday_progress() {
    if let Ok(mut slot) = HOLIDAY_PROGRESS.lock() {
        slot.seq = slot.seq.saturating_add(1);
        slot.running = true;
        slot.progress = None;
        slot.failed_years.clear();
    }
}

/// 把 core 进度事件写入单槽：starting 清空失败年份、逐年失败追加年份、
/// done/error 落 running=false（对齐 Tauri `applyHolidayProgress` 语义）。
fn apply_holiday_progress(progress: &holiday_api::HolidayProgress) {
    use holiday_api::HolidayProgress as P;
    let Ok(mut slot) = HOLIDAY_PROGRESS.lock() else {
        return;
    };
    let value = serde_json::to_value(progress).unwrap_or(Value::Null);
    match progress {
        P::Starting { .. } => {
            slot.failed_years.clear();
            slot.progress = Some(value);
        }
        P::Year { year, ok: false, .. } => {
            if !slot.failed_years.contains(year) {
                slot.failed_years.push(*year);
            }
            slot.progress = Some(value);
        }
        P::Year { .. } => {
            slot.progress = Some(value);
        }
        P::Done { .. } | P::Error { .. } => {
            slot.progress = Some(value);
            slot.running = false;
        }
    }
}

fn finish_holiday_progress(summary: Option<&holiday_api::HolidayRangeSummary>) {
    let Ok(mut slot) = HOLIDAY_PROGRESS.lock() else {
        return;
    };
    slot.running = false;
    if slot.progress.is_none()
        && let Some(summary) = summary
    {
        slot.progress = Some(json!({
            "phase": "done",
            "ok": summary.ok,
            "failed": summary.failed,
            "cancelled": summary.cancelled,
        }));
    }
}

fn holiday_progress_json() -> Value {
    let snapshot = HOLIDAY_PROGRESS.lock().ok().map(|slot| {
        (
            slot.seq,
            slot.running,
            slot.progress.clone(),
            slot.failed_years.clone(),
        )
    });
    let Some((seq, running, progress, failed_years)) = snapshot else {
        return json!({"seq": 0, "running": false, "progress": Value::Null, "failedYears": []});
    };
    json!({
        "seq": seq,
        "running": running,
        "progress": progress.unwrap_or(Value::Null),
        "failedYears": failed_years,
    })
}

/// 最近一帧同步进度的 JSON 形状（`phase`/`origin` 等原样留在 event 内，另加
/// core 的 `display_text`/`percent` 与壳层 `running`，供设置页进度条与状态栏消费）。
fn sync_progress_json() -> Value {
    let current = SYNC_PROGRESS
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().cloned());
    let Some((seq, progress)) = current else {
        return json!({
            "seq": 0,
            "running": false,
            "percent": 0,
            "text": "",
            "event": Value::Null,
        });
    };
    let running = !matches!(
        &progress,
        SyncProgress::Done { .. } | SyncProgress::Error { .. }
    );
    json!({
        "seq": seq,
        "running": running,
        "percent": progress.percent(),
        "text": progress.display_text(),
        "event": serde_json::to_value(&progress).unwrap_or(Value::Null),
    })
}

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
    let _ = std::fs::write(
        &path,
        serde_json::to_string_pretty(&root).unwrap_or_default(),
    );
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
    *svc.pool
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
    // 首屏热路径直接返回快照 JSON 串：不建 20k 任务 Value 树、不二次序列化。
    if matches!(route, "boot" | "unlock" | "snapshot") {
        return svc.rt.block_on(async {
            match route {
                "boot" => boot_json().await,
                "snapshot" => {
                    let pool = take_pool()?;
                    // 刷新可显式要紧凑列式快照；默认保持对象数组供测试/旧调用方消费。
                    if body.get("compact").and_then(Value::as_bool) == Some(true) {
                        compact_snapshot_json(&pool).await.map(|(json, _)| json)
                    } else {
                        snapshot_json(&pool).await.map(|(json, _)| json)
                    }
                }
                "unlock" => {
                    let password = body
                        .get("password")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "unlock 缺少 password".to_string())?;
                    unlock_json(password).await
                }
                _ => unreachable!(),
            }
        });
    }
    let result = svc
        .rt
        .block_on(dispatch_async(route, body))
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

async fn dispatch_async(route: &str, body: Value) -> Result<Value, String> {
    match route {
        // ─────────── 主密码（数据库加密启停）───────────
        "master.has" => Ok(json!({
            "hasPassword": lifecycle::has_master_auth(&service().data_dir),
        })),
        "master.verify" => {
            let dir = service().data_dir.clone();
            let password = str_field(&body, "password");
            let meta = lifecycle::load_master_auth(&dir)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "未设置主密码".to_string())?;
            Ok(json!({"valid": verify_master_auth(&password, &meta)}))
        }
        "master.change" => {
            let dir = service().data_dir.clone();
            let old_password = str_field(&body, "old_password");
            let new_password = str_field(&body, "new_password");
            if new_password.trim().is_empty() {
                return Err("新主密码不能为空".to_string());
            }
            let meta = lifecycle::load_master_auth(&dir)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "未设置主密码".to_string())?;
            let (new_meta, _) = change_master_auth_password(&old_password, &new_password, &meta)
                .map_err(|e| e.to_string())?;
            lifecycle::save_master_auth(&dir, &new_meta).map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "master.init" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let password = str_field(&body, "password");
            if password.trim().is_empty() {
                return Err("主密码不能为空".to_string());
            }
            if lifecycle::has_master_auth(&dir) {
                return Err("主密码已设置".to_string());
            }
            let (meta, db_key) = init_master_auth(&password).map_err(|e| e.to_string())?;
            lifecycle::save_master_auth(&dir, &meta).map_err(|e| e.to_string())?;
            let key_hex = db_key_to_hex(&db_key);
            let db_path = lifecycle::db_path(&dir);
            migrate::migrate_to_encrypted(&pool, &db_path, &key_hex)
                .await
                .map_err(|e| format!("[database] 加密迁移失败：{e}"))?;
            pool.close().await;
            migrate::finalize_encrypted_migration(&db_path)
                .map_err(|e| format!("[database] 加密迁移收尾失败：{e}"))?;
            let pragma_key = format!("x'{}'", key_hex);
            let new_pool = init_pool(&db_path, Some(&pragma_key))
                .await
                .map_err(|e| format!("[database] 加密库重开失败：{e}"))?;
            store_pool(new_pool.clone());
            snapshot(&new_pool).await
        }
        "master.clear" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            if !lifecycle::has_master_auth(&dir) {
                return Err("未设置主密码".to_string());
            }
            let db_path = lifecycle::db_path(&dir);
            migrate::migrate_to_plaintext(&pool, &db_path)
                .await
                .map_err(|e| format!("[database] 明文迁移失败：{e}"))?;
            pool.close().await;
            migrate::finalize_migration(&db_path)
                .map_err(|e| format!("[database] 明文迁移收尾失败：{e}"))?;
            lifecycle::clear_master_auth(&dir).map_err(|e| e.to_string())?;
            let new_pool = init_pool_unencrypted(&db_path)
                .await
                .map_err(|e| format!("[database] 明文库重开失败：{e}"))?;
            store_pool(new_pool.clone());
            snapshot(&new_pool).await
        }
        // ─────────── 关联任务 / 活动流 ───────────
        "relation.list" => {
            let pool = take_pool()?;
            let rows = business_api::list_todo_task_relations(
                &pool,
                &ListFilter {
                    page: 1,
                    page_size: 2_000,
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        "relation.create" => {
            let pool = take_pool()?;
            let input: orbit_core::models::business::TodoTaskRelationCreateInput = from_body(body)?;
            let row = business_api::create_todo_task_relation(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "relation.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_task_relation(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "activity.list" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let limit = body.get("limit").and_then(Value::as_i64).or(Some(100));
            let rows = activity_log_api::list_task_activity(&pool, id, limit)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        // ─────────── 同步冲突留档 ───────────
        "conflict.count" => {
            let pool = take_pool()?;
            let resolution = body
                .get("resolution")
                .and_then(Value::as_str)
                .map(str::to_string);
            let count = sync_conflict_api::count_conflicts(&pool, resolution)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"count": count}))
        }
        "conflict.list" => {
            let pool = take_pool()?;
            let resolution = body
                .get("resolution")
                .and_then(Value::as_str)
                .map(str::to_string);
            let limit = body.get("limit").and_then(Value::as_i64).unwrap_or(100);
            let offset = body.get("offset").and_then(Value::as_i64).unwrap_or(0);
            let rows = sync_conflict_api::list_conflicts(&pool, resolution, limit, offset)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        "conflict.restore" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let affected = sync_conflict_api::restore_conflict(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"affected": affected}))
        }
        "conflict.dismiss" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            sync_conflict_api::dismiss_conflict(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "conflict.clear" => {
            let pool = take_pool()?;
            let resolution = body
                .get("resolution")
                .and_then(Value::as_str)
                .map(str::to_string);
            let removed = sync_conflict_api::clear_conflicts(&pool, resolution)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"removed": removed}))
        }
        "snapshot" => {
            let pool = take_pool()?;
            snapshot(&pool).await
        }
        "app.info" => {
            let encrypted = lifecycle::has_master_auth(&service().data_dir);
            Ok(json!({
                "dataDir": service().data_dir.to_string_lossy(),
                "unlockRequired": encrypted,
                "encrypted": encrypted,
                "platform": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
            }))
        }
        // 跨壳 UI 偏好镜像（core ui_preferences.json；与 Tauri/GPUI/Rune 同文件同口径）。
        "prefs.get" => {
            // 无头测试进程共享同一 ORBIT_DATA_DIR：默认不采纳跨测试残留的共享偏好
            // （test.mjs 设 ORBIT_DISABLE_SHARED_PREFS=1）；显式 raw=true 仍可读回。
            if std::env::var("ORBIT_DISABLE_SHARED_PREFS").is_ok_and(|v| v == "1")
                && !body.get("raw").and_then(Value::as_bool).unwrap_or(false)
            {
                return Ok(Value::Null);
            }
            let prefs = ui_preferences_api::read(&service().data_dir)
                .map_err(|e| format!("[prefs] 读取共享偏好失败：{e}"))?;
            Ok(match prefs {
                Some(prefs) => serde_json::to_value(prefs).unwrap_or(Value::Null),
                None => Value::Null,
            })
        }
        "prefs.merge" => {
            let raw = body
                .get("values")
                .and_then(Value::as_object)
                .ok_or_else(|| "prefs.merge 缺少 values 对象".to_string())?;
            let mut updates = std::collections::BTreeMap::new();
            for (key, value) in raw {
                match value {
                    Value::Null => {
                        updates.insert(key.clone(), None);
                    }
                    Value::String(text) => {
                        updates.insert(key.clone(), Some(text.clone()));
                    }
                    other => {
                        updates.insert(key.clone(), Some(other.to_string()));
                    }
                }
            }
            let prefs = ui_preferences_api::merge(
                &service().data_dir,
                &updates,
                Local::now().timestamp_millis(),
            )
            .map_err(|e| format!("[prefs] 合并共享偏好失败：{e}"))?;
            Ok(serde_json::to_value(prefs).unwrap_or(Value::Null))
        }
        // 性能探针标记（仅 ORBIT_PERF_PROBE=1 时落盘；生产启动默认 no-op）。
        "perf.mark" => {
            if !perf_probe_enabled() {
                return Ok(json!({"ok": true, "probe": false}));
            }
            let stage = str_field(&body, "stage");
            let name = match stage.as_str() {
                "interactive" => "perf-interactive.json",
                "scroll" => "perf-scroll.json",
                "integration" => "perf-integration.json",
                _ => "perf-mark.json",
            };
            write_perf_json(name, &body)?;
            Ok(json!({"ok": true, "probe": true}))
        }
        "perf.report" => {
            if !perf_probe_enabled() {
                return Ok(json!({"ok": true, "probe": false}));
            }
            write_perf_json("perf-report.json", &body)?;
            Ok(json!({"ok": true, "probe": true}))
        }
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
            let meta = trash_api::trash_meta(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "items": rows,
                "retentionDays": meta.retention_days,
                "lastPurgeMs": meta.last_purge_ms,
            }))
        }
        "trash.meta" => {
            let pool = take_pool()?;
            let meta = trash_api::trash_meta(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "retentionDays": meta.retention_days,
                "lastPurgeMs": meta.last_purge_ms,
            }))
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
        // ─────────── 提醒：编辑 / 到期轮询 / 推迟 ───────────
        "reminder.create" => {
            let pool = take_pool()?;
            let input: TodoReminderCreateInput = from_body(body)?;
            let row = business_api::create_todo_reminder(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "reminder.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            business_api::delete_todo_reminder(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "reminder.poll" => {
            let pool = take_pool()?;
            let now = Local::now().timestamp_millis();
            let reminders = todo_api::list_due_reminders(&pool, now, 86_400_000, 100)
                .await
                .map_err(|e| e.to_string())?;
            // 先记账、再按 core 规则续排（持续提醒原地顺延 / 重复任务续排）。
            for row in &reminders {
                let payload = json!({
                    "remind_at": row.remind_at,
                    "is_constant": row.is_constant,
                    "constant_interval_ms": row.constant_interval_ms,
                })
                .to_string();
                if let Err(error) = notification_log_api::log_notification(
                    &pool,
                    "reminder_due",
                    Some(row.task_id),
                    &row.title,
                    Some(row.id),
                    &payload,
                )
                .await
                {
                    log::warn!("记录提醒通知日志失败：{error}");
                }
                if let Err(error) = todo_api::advance_fired_reminder(&pool, row).await {
                    log::warn!("推进到期提醒失败：{error}");
                }
            }
            Ok(json!({ "reminders": reminders }))
        }
        "reminder.snooze" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoReminderCreateInput = from_field(&body, "input")?;
            business_api::delete_todo_reminder(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            let row = business_api::create_todo_reminder(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            let payload =
                json!({"remind_at": row.remind_at, "snooze_until": row.remind_at}).to_string();
            let _ = notification_log_api::log_notification(
                &pool,
                "snooze",
                Some(row.task_id),
                "",
                Some(row.id),
                &payload,
            )
            .await;
            Ok(json!(row))
        }

        // ─────────── 模板 / 保存筛选器 ───────────
        "template.create" => {
            let pool = take_pool()?;
            let input: TodoTemplateCreateInput = from_body(body)?;
            let row = template_api::create_template(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "template.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoTemplateUpdateInput = from_field(&body, "input")?;
            let row = template_api::update_template(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "template.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            template_api::delete_template(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "filter.create" => {
            let pool = take_pool()?;
            let input: TodoSavedFilterCreateInput = from_body(body)?;
            let row = saved_filter_api::create_saved_filter(&pool, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "filter.update" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let input: TodoSavedFilterUpdateInput = from_field(&body, "input")?;
            let row = saved_filter_api::update_saved_filter(&pool, id, &input)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "filter.delete" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            saved_filter_api::delete_saved_filter(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }

        // ─────────── 云同步：加密会话 / 配置 / 连接测试 / 立即同步 / 历史 ───────────
        "sync.crypto.status" => {
            let svc = sync_crypto(&service().data_dir);
            Ok(json!({
                "hasPassword": svc.has_sync_password(),
                "unlocked": svc.is_unlocked(),
                "version": svc.meta_version().ok().flatten(),
            }))
        }
        "sync.crypto.init" => {
            let password = str_field(&body, "password");
            if password.is_empty() {
                return Err("同步密码不能为空".to_string());
            }
            let dir = service().data_dir.clone();
            sync_crypto(&dir)
                .init(&password)
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            attach_engine_password(&password);
            crate::keystore::cache_sync_password(&password);
            Ok(json!({"ok": true}))
        }
        "sync.crypto.unlock" => {
            let password = str_field(&body, "password");
            let dir = service().data_dir.clone();
            sync_crypto(&dir)
                .unlock(&password)
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            attach_engine_password(&password);
            crate::keystore::cache_sync_password(&password);
            Ok(json!({"ok": true}))
        }
        "sync.crypto.forget" => {
            crate::keystore::clear_cached_sync_password();
            Ok(json!({"ok": true}))
        }
        "keystore.selftest" => {
            crate::keystore::self_test().map_err(|e| format!("[keystore] {e}"))?;
            Ok(json!({"ok": true}))
        }
        "sync.crypto.lock" => {
            let dir = service().data_dir.clone();
            sync_crypto(&dir).lock();
            if let Some(engine) = SYNC_ENGINE.get() {
                engine.clear_sync_password();
            }
            if let Ok(mut slot) = SYNC_SESSION_PASSWORD.lock() {
                *slot = None;
            }
            Ok(json!({"ok": true}))
        }
        "sync.crypto.change" => {
            let old_password = str_field(&body, "old_password");
            let new_password = str_field(&body, "new_password");
            if new_password.trim().is_empty() {
                return Err("新同步密码不能为空".to_string());
            }
            let dir = service().data_dir.clone();
            let svc = sync_crypto(&dir);
            let is_v2 = svc
                .meta_version()
                .map(|v| v.as_deref() == Some(orbit_core::sync_crypto::KEY_DERIVATION_V2))
                .unwrap_or(false);
            if !is_v2 {
                // v1：换包装（Data Key 不变），同时更新云端 crypto/config；
                // 更新失败回滚本机密码，避免本机与云端配置分叉。
                svc.change_sync_password(&old_password, &new_password)
                    .map_err(|e| format!("[sync_crypto] {e}"))?;
                attach_engine_password(&new_password);
                if let Ok(pool) = take_pool()
                    && let Ok(Some(record)) = sync_config_record(&pool).await
                    && let Some(config) =
                        full_sync_backup_api::engine_config_from_record(&record)
                {
                    let engine = sync_engine(&pool, &dir)?;
                    if let Err(e) = cloud_sync_api::upload_crypto_bundle(&engine, &config).await {
                        if svc
                            .change_sync_password(&new_password, &old_password)
                            .is_ok()
                        {
                            attach_engine_password(&old_password);
                        }
                        return Err(format!(
                            "[{}] v1 改密后更新云端配置失败，已回滚本机密码：{e}",
                            e.category_tag()
                        ));
                    }
                }
                crate::keystore::cache_sync_password(&new_password);
                return Ok(json!({"ok": true}));
            }
            // v2：改密即换 Key —— 内部编排 rekey 全量重传，失败回滚本机 meta
            let pool = take_pool()?;
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| {
                    "[config] v2 改密需要重传云端数据：尚未配置云同步，请先配置连接信息".to_string()
                })?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] v2 改密需要重传云端数据：当前为本地同步配置".to_string())?;
            let engine = sync_engine(&pool, &dir)?;
            svc.change_sync_password(&old_password, &new_password)
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            attach_engine_password(&new_password);
            let device_id = orbit_core::context::require_device_id()?;
            let attachments = dir.join("attachments").to_string_lossy().into_owned();
            if let Err(e) = cloud_sync_api::rekey_cloud(
                &engine,
                &config,
                orbit_core::cloud_sync::progress::SyncOrigin::Manual,
                &device_id,
                &attachments,
            )
            .await
            {
                let rollback = svc.change_sync_password(&new_password, &old_password);
                match rollback {
                    Ok(_) => attach_engine_password(&old_password),
                    Err(rb) => {
                        log::error!(
                            "[sync-crypto] v2 改密回滚失败（本机与云端 Key 可能不一致，\
                             建议在恢复页「以本机为准」重置云端）: {rb}"
                        );
                    }
                }
                return Err(format!(
                    "[{}] v2 改密后全量重传失败，已回滚本机密码：{}",
                    e.category_tag(),
                    e
                ));
            }
            crate::keystore::cache_sync_password(&new_password);
            Ok(json!({"ok": true}))
        }
        "sync.crypto.upgrade_v2" => {
            let password = str_field(&body, "sync_password");
            let dir = service().data_dir.clone();
            let svc = sync_crypto(&dir);
            if svc
                .meta_version()
                .map(|v| v.as_deref() == Some(orbit_core::sync_crypto::KEY_DERIVATION_V2))
                .unwrap_or(false)
            {
                return Err("[sync_crypto] 当前已是 v2 密钥方案，无需迁移".to_string());
            }
            if !svc.has_sync_password() {
                return Err("[not_initialized] 尚未设置同步密码".to_string());
            }
            let pool = take_pool()?;
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| "[config] 迁移需要重传云端数据：尚未配置云同步".to_string())?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] 迁移需要重传云端数据：当前为本地同步配置".to_string())?;
            svc.upgrade_to_v2(&password)
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            attach_engine_password(&password);
            crate::keystore::cache_sync_password(&password);
            let engine = sync_engine(&pool, &dir)?;
            let device_id = orbit_core::context::require_device_id()?;
            let attachments = dir.join("attachments").to_string_lossy().into_owned();
            if let Err(e) = cloud_sync_api::rekey_cloud(
                &engine,
                &config,
                orbit_core::cloud_sync::progress::SyncOrigin::Manual,
                &device_id,
                &attachments,
            )
            .await
            {
                return Err(format!(
                    "[{}] 本机已升级 v2，但云端全量重传失败：下次同步会进入 KeyMismatch 恢复页，\
                     请选择「以本机为准」完成重传；其他设备在此期间请勿同步",
                    e.category_tag(),
                ));
            }
            Ok(json!({"ok": true}))
        }
        "sync.crypto.bundle.export" => {
            let dir = service().data_dir.clone();
            let bundle = sync_crypto(&dir)
                .export_crypto_bundle()
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            Ok(json!(bundle))
        }
        "sync.crypto.bundle.import" => {
            let dir = service().data_dir.clone();
            let bundle: orbit_core::sync_crypto::SyncCryptoMeta = from_field(&body, "bundle")?;
            let password = str_field(&body, "password");
            let force = body.get("force").and_then(Value::as_bool).unwrap_or(false);
            sync_crypto(&dir)
                .import_crypto_bundle(&bundle, &password, force)
                .map_err(|e| format!("[sync_crypto] {e}"))?;
            attach_engine_password(&password);
            crate::keystore::cache_sync_password(&password);
            Ok(json!({"ok": true}))
        }
        "sync.config.get" => {
            let pool = take_pool()?;
            let record = sync_config_record(&pool).await?;
            Ok(record.as_ref().map(sync_config_view).unwrap_or(Value::Null))
        }
        "sync.config.save" => {
            let pool = take_pool()?;
            let record = save_sync_config(&pool, &body).await?;
            Ok(sync_config_view(&record))
        }
        "sync.test" => {
            let pool = take_pool()?;
            let count = sync_test_connection(&pool, &body).await?;
            Ok(json!({"files": count}))
        }
        "sync.now" => {
            let mode = str_field(&body, "mode");
            let mode = if mode.is_empty() { "now".to_string() } else { mode };
            let origin = parse_sync_origin(&str_field(&body, "origin"));
            let wait = body
                .get("wait_for_idle_ms")
                .and_then(Value::as_u64)
                .unwrap_or(3000);
            run_sync_action(&mode, origin, wait).await
        }
        "sync.push_only" => {
            let origin = parse_sync_origin(&str_field(&body, "origin"));
            run_sync_action("push_only", origin, 0).await
        }
        "sync.pull_then_push" => {
            let origin = parse_sync_origin(&str_field(&body, "origin"));
            run_sync_action("pull_then_push", origin, 0).await
        }
        "sync.force" => {
            let origin = parse_sync_origin(&str_field(&body, "origin"));
            let wait = body
                .get("wait_for_idle_ms")
                .and_then(Value::as_u64)
                .unwrap_or(3000);
            run_sync_action("force", origin, wait).await
        }
        "sync.cancel" => {
            let cancelled = match SYNC_ENGINE.get() {
                Some(engine) => engine.request_cancel(),
                None => false,
            };
            Ok(json!({"cancelled": cancelled}))
        }
        "sync.progress" => Ok(sync_progress_json()),
        "sync.status" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let engine = sync_engine(&pool, &dir)?;
            let running = cloud_sync_api::is_running(&engine);
            let state = match cloud_sync_api::get_state(&engine) {
                Ok(s) => cloud_sync_api::state_to_json(&s)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok()),
                Err(_) => None,
            };
            Ok(json!({"running": running, "state": state}))
        }
        "sync.rekey" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| "[config] 尚未配置云同步".to_string())?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] 当前配置不支持云同步".to_string())?;
            let engine = sync_engine(&pool, &dir)?;
            let device_id = orbit_core::context::require_device_id()?;
            let attachments = dir.join("attachments").to_string_lossy().into_owned();
            let result = cloud_sync_api::rekey_cloud(
                &engine,
                &config,
                orbit_core::cloud_sync::progress::SyncOrigin::Manual,
                &device_id,
                &attachments,
            )
            .await
            .map_err(|e| format!("[{}] {e}", e.category_tag()))?;
            Ok(json!(result))
        }
        "sync.history" => {
            let pool = take_pool()?;
            let scope = body.get("scope").and_then(Value::as_str).unwrap_or("all");
            let limit = body.get("limit").and_then(Value::as_i64).unwrap_or(20);
            let rows = cloud_sync_api::incremental_history(&pool, scope, limit)
                .await
                .map_err(|e| format!("[sync] 读取同步历史失败：{e}"))?;
            Ok(json!(rows))
        }
        "sync.disconnect" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            if let Some(record) = sync_config_record(&pool).await? {
                SyncConfigRepo::new(pool.clone())
                    .soft_delete_config(record.id)
                    .await
                    .map_err(|e| format!("[database] 断开同步失败：{e}"))?;
            }
            orbit_core::cloud_sync::state::SyncStateStore::new(&dir)
                .clear()
                .map_err(|e| format!("[other] 清空同步状态失败：{e}"))?;
            // P2-19：清除本机缓存凭据与引擎密码
            crate::keystore::clear_cached_sync_password();
            if let Some(engine) = SYNC_ENGINE.get() {
                engine.clear_sync_password();
            }
            Ok(json!({"ok": true}))
        }

        // ─────────── 全量备份 ───────────
        "backup.list" => {
            let mut entries = full_sync_backup_api::list_backups(&service().data_dir)
                .await
                .map_err(|e| format!("[backup] 列出备份失败：{e}"))?;
            entries.truncate(50);
            Ok(json!(entries))
        }
        "backup.prefs.get" => {
            let prefs = full_sync_backup_api::get_backup_prefs(&service().data_dir)
                .await
                .map_err(|e| format!("[backup] 读取备份偏好失败：{e}"))?;
            Ok(json!(prefs))
        }
        "backup.prefs.save" => {
            let mut prefs: orbit_core::full_sync_backup::backup_prefs::BackupPrefs =
                from_body(body)?;
            prefs.next_backup_at =
                if prefs.schedule_type == orbit_core::full_sync_backup::backup_prefs::ScheduleType::Off
                {
                    0
                } else {
                    full_sync_backup_api::calculate_next_backup(
                        chrono::Utc::now().timestamp(),
                        &prefs,
                    )
                };
            full_sync_backup_api::save_backup_prefs(&service().data_dir, &prefs)
                .await
                .map_err(|e| format!("[backup] 保存备份偏好失败：{e}"))?;
            Ok(json!(prefs))
        }
        "backup.tick" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let mut prefs = full_sync_backup_api::get_backup_prefs(&dir)
                .await
                .map_err(|e| format!("[backup] 读取备份偏好失败：{e}"))?;
            if prefs.schedule_type
                == orbit_core::full_sync_backup::backup_prefs::ScheduleType::Off
            {
                return Ok(json!({"ran": false, "reason": "off"}));
            }
            let now_ts = chrono::Utc::now().timestamp();
            if prefs.next_backup_at == 0 {
                prefs.next_backup_at =
                    full_sync_backup_api::calculate_next_backup(now_ts, &prefs);
                let _ = full_sync_backup_api::save_backup_prefs(&dir, &prefs).await;
                return Ok(json!({"ran": false, "reason": "initialized"}));
            }
            if now_ts < prefs.next_backup_at || prefs.validate_schedule().is_err() {
                return Ok(json!({"ran": false, "reason": "not_due"}));
            }
            let svc = sync_crypto(&dir);
            if !svc.is_unlocked() {
                // 未解锁不是故障：不推进 next，解锁后下一个 tick 立即补跑
                return Ok(json!({"ran": false, "reason": "locked"}));
            }
            let cloud_config = if prefs.cloud_backup_enabled {
                full_sync_backup_api::get_active_cloud_config_from_db(&pool)
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            };
            let result = full_sync_backup_api::export_full_sync_backup(
                &pool,
                &dir,
                &svc,
                full_sync_backup_api::BackupOrigin::Auto,
                cloud_config,
                true,
            )
            .await;
            match result {
                Ok(r) => {
                    let local_failed =
                        prefs.local_backup_enabled && r.local_error.is_some();
                    if local_failed {
                        if let Ok(mut p) =
                            full_sync_backup_api::get_backup_prefs(&dir).await
                        {
                            p.next_backup_at =
                                full_sync_backup_api::calculate_next_backup(now_ts, &p);
                            let _ = full_sync_backup_api::save_backup_prefs(&dir, &p).await;
                        }
                    } else {
                        let _ = full_sync_backup_api::update_scheduler_state_after_trigger(
                            &dir, now_ts,
                        )
                        .await;
                    }
                    Ok(json!({
                        "ran": true,
                        "ok": !local_failed,
                        "local_path": r.local_path,
                        "local_error": r.local_error,
                        "cloud_uploaded": r.cloud_uploaded,
                        "cloud_error": r.cloud_error,
                        "error": if local_failed { r.local_error.clone() } else { None },
                    }))
                }
                Err(e) => {
                    if let Ok(mut p) = full_sync_backup_api::get_backup_prefs(&dir).await {
                        p.next_backup_at =
                            full_sync_backup_api::calculate_next_backup(now_ts, &p);
                        let _ = full_sync_backup_api::save_backup_prefs(&dir, &p).await;
                    }
                    Ok(json!({"ran": true, "ok": false, "error": e.to_string()}))
                }
            }
        }
        "backup.create" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let svc = sync_crypto(&dir);
            let upload_cloud = body
                .get("upload_cloud")
                .or_else(|| body.get("uploadCloud"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let cloud_config = if upload_cloud {
                Some(
                    full_sync_backup_api::get_active_cloud_config_from_db(&pool)
                        .await
                        .map_err(|e| format!("[backup] {e}"))?
                        .ok_or_else(|| "[config] 尚未配置云同步，无法上传云端副本".to_string())?,
                )
            } else {
                None
            };
            let result = full_sync_backup_api::export_full_sync_backup(
                &pool,
                &dir,
                &svc,
                full_sync_backup_api::BackupOrigin::Manual,
                cloud_config,
                upload_cloud,
            )
            .await
            .map_err(|e| format!("[backup] 导出失败：{e}"))?;
            Ok(json!({
                "path": result.local_path.clone().unwrap_or_else(|| result.file_path.clone()),
                "bytes": result.file_size,
            }))
        }
        "backup.preview" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let path = PathBuf::from(str_field(&body, "path"));
            ensure_backup_path_allowed(&dir, &path)?;
            let preview = full_sync_backup_api::peek_backup_preview_from_path(
                &pool,
                &sync_crypto(&dir),
                &path,
            )
            .await
            .map_err(|e| format!("[backup] 预览失败：{e}"))?;
            Ok(json!(preview))
        }
        "backup.restore" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let path = PathBuf::from(str_field(&body, "path"));
            ensure_backup_path_allowed(&dir, &path)?;
            let ignore = body
                .get("ignore_schema_mismatch")
                .or_else(|| body.get("ignoreSchemaMismatch"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let result = full_sync_backup_api::import_full_sync_backup_from_path(
                &pool,
                &sync_crypto(&dir),
                &path,
                ignore,
            )
            .await
            .map_err(|e| format!("[backup] 恢复失败：{e}"))?;
            Ok(json!(result))
        }
        "backup.delete" => {
            let dir = service().data_dir.clone();
            let path = PathBuf::from(str_field(&body, "path"));
            ensure_backup_path_allowed(&dir, &path)?;
            full_sync_backup_api::delete_backup(&path)
                .await
                .map_err(|e| format!("[backup] 删除失败：{e}"))?;
            Ok(json!({"ok": true}))
        }
        "backup.cloud.list" => {
            let pool = take_pool()?;
            let config = full_sync_backup_api::get_active_cloud_config_from_db(&pool)
                .await
                .map_err(|e| format!("[backup] {e}"))?
                .ok_or_else(|| "[config] 尚未配置云同步，无法列出云端备份".to_string())?;
            let adapter = orbit_core::sync::engine::create_adapter(&config)
                .map_err(|e| format!("[backup] 创建云适配器失败：{e}"))?;
            let files = full_sync_backup_api::list_cloud_backups(&*adapter, &config.base_path)
                .await
                .map_err(|e| format!("[backup] 列出云端备份失败：{e}"))?;
            let entries: Vec<Value> = files
                .into_iter()
                .map(|file| {
                    json!({
                        "name": file.name,
                        "cloud_path": format!(
                            "{}/backups/{}",
                            config.base_path.trim_end_matches('/'),
                            file.name
                        ),
                        "size_bytes": file.size,
                        "modified_at": file.last_modified,
                    })
                })
                .collect();
            Ok(json!(entries))
        }
        "backup.cloud.preview" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let cloud_path = str_field(&body, "cloud_path");
            let config = full_sync_backup_api::get_active_cloud_config_from_db(&pool)
                .await
                .map_err(|e| format!("[backup] {e}"))?
                .ok_or_else(|| "[config] 尚未配置云同步，无法读取云端备份".to_string())?;
            let adapter = orbit_core::sync::engine::create_adapter(&config)
                .map_err(|e| format!("[backup] 创建云适配器失败：{e}"))?;
            let bytes = full_sync_backup_api::download_cloud_backup(&*adapter, &cloud_path)
                .await
                .map_err(|e| format!("[backup] 下载云端备份失败：{e}"))?;
            let preview =
                full_sync_backup_api::peek_backup_preview(&pool, &sync_crypto(&dir), &bytes)
                    .await
                    .map_err(|e| format!("[backup] 预览失败：{e}"))?;
            Ok(json!(preview))
        }
        "backup.cloud.restore" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let cloud_path = str_field(&body, "cloud_path");
            let ignore_schema_mismatch = body
                .get("ignore_schema_mismatch")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let config = full_sync_backup_api::get_active_cloud_config_from_db(&pool)
                .await
                .map_err(|e| format!("[backup] {e}"))?
                .ok_or_else(|| "[config] 尚未配置云同步，无法读取云端备份".to_string())?;
            let adapter = orbit_core::sync::engine::create_adapter(&config)
                .map_err(|e| format!("[backup] 创建云适配器失败：{e}"))?;
            let bytes = full_sync_backup_api::download_cloud_backup(&*adapter, &cloud_path)
                .await
                .map_err(|e| format!("[backup] 下载云端备份失败：{e}"))?;
            let result = full_sync_backup_api::import_full_sync_backup(
                &pool,
                &sync_crypto(&dir),
                &bytes,
                ignore_schema_mismatch,
            )
            .await
            .map_err(|e| format!("[backup] 云端恢复失败：{e}"))?;
            Ok(json!(result))
        }

        // ─────────── 导出（ICS / 明文 JSON / 明文 CSV）───────────
        "export.ics" => {
            let pool = take_pool()?;
            let result = ics_export_api::export_ics(&pool)
                .await
                .map_err(|e| format!("[export] ICS 导出失败：{e}"))?;
            let path = match export_target(&body) {
                Some(target) => {
                    if let Some(parent) = target.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    orbit_core::fs_util::write_atomic(&target, result.content.as_bytes())
                        .map_err(|error| format!("[export] 写入导出文件失败：{error}"))?;
                    target.to_string_lossy().into_owned()
                }
                None => write_export(
                    &service().data_dir,
                    &result.suggested_filename,
                    &result.content,
                )?,
            };
            Ok(json!({
                "path": path,
                "bytes": result.content.len(),
                "counts": result.table_counts,
            }))
        }
        "export.plaintext" => {
            let pool = take_pool()?;
            let format = body.get("format").and_then(Value::as_str).unwrap_or("json");
            let exclude_deleted = body
                .get("exclude_deleted")
                .or_else(|| body.get("excludeDeleted"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
            let (content, filename) = if format == "csv" {
                let result = plaintext_export_api::export_plaintext_csv(&pool, exclude_deleted)
                    .await
                    .map_err(|e| format!("[export] 明文 CSV 导出失败：{e}"))?;
                (result, format!("orbit-plaintext-{stamp}.csv"))
            } else {
                let result = plaintext_export_api::export_plaintext_json(&pool, exclude_deleted)
                    .await
                    .map_err(|e| format!("[export] 明文 JSON 导出失败：{e}"))?;
                (result, format!("orbit-plaintext-{stamp}.json"))
            };
            let path = match export_target(&body) {
                Some(target) => {
                    if let Some(parent) = target.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    orbit_core::fs_util::write_atomic(&target, content.content.as_bytes())
                        .map_err(|error| format!("[export] 写入导出文件失败：{error}"))?;
                    target.to_string_lossy().into_owned()
                }
                None => write_export(&service().data_dir, &filename, &content.content)?,
            };
            Ok(json!({
                "path": path,
                "bytes": content.content.len(),
                "counts": content.table_counts,
            }))
        }

        // ─────────── 导入（CSV / ICS 预览、可取消任务）───────────
        "import.limits" => Ok(json!(csv_import_api::import_limits())),
        "import.csv.preview" => {
            let content = str_field(&body, "content");
            let preset = body
                .get("preset")
                .and_then(Value::as_str)
                .unwrap_or("orbit");
            let preview = csv_import_api::preview_csv_import(&content, preset, 20)
                .await
                .map_err(|e| format!("[import] 预览失败：{e}"))?;
            Ok(json!(preview))
        }
        "import.csv.start" => {
            let pool = take_pool()?;
            let content = str_field(&body, "content");
            let preset = body
                .get("preset")
                .and_then(Value::as_str)
                .unwrap_or("orbit");
            let job_id = csv_import_api::start_csv_import_job(pool, content, preset.to_string())
                .map_err(|e| format!("[import] 启动失败：{e}"))?;
            Ok(json!({"job_id": job_id}))
        }
        "import.csv.status" => {
            let job_id = str_field(&body, "job_id");
            let status = csv_import_api::csv_import_job_status(&job_id)
                .map_err(|e| format!("[import] {e}"))?;
            Ok(json!(status))
        }
        "import.csv.cancel" => {
            let job_id = str_field(&body, "job_id");
            csv_import_api::csv_import_job_cancel(&job_id)
                .map_err(|e| format!("[import] 取消失败：{e}"))?;
            Ok(json!({"ok": true}))
        }
        "import.csv.drop" => {
            let job_id = str_field(&body, "job_id");
            csv_import_api::csv_import_job_drop(&job_id);
            Ok(json!({"ok": true}))
        }

        // ─────────── 通知历史 ───────────
        "notification.list" => {
            let pool = take_pool()?;
            let rows = notification_log_api::list_notification_log(&pool, None, Some(50))
                .await
                .map_err(|e| format!("[notification] 读取通知历史失败：{e}"))?;
            Ok(json!(rows))
        }
        "notification.clear" => {
            let pool = take_pool()?;
            let purged = notification_log_api::clear_notification_log(&pool)
                .await
                .map_err(|e| format!("[notification] 清空通知历史失败：{e}"))?;
            Ok(json!({"purged": purged}))
        }

        // ─────────── 附件（内容寻址；字节经 base64 过 JSON 桥）───────────
        "attachment.add" => {
            let pool = take_pool()?;
            let task_id = id_of(&body)?;
            let name = body.get("name").and_then(Value::as_str).unwrap_or("附件");
            let mime = body
                .get("mime")
                .and_then(Value::as_str)
                .unwrap_or("application/octet-stream");
            let data_b64 = str_field(&body, "data_base64");
            let data = base64::engine::general_purpose::STANDARD
                .decode(data_b64.as_bytes())
                .map_err(|e| format!("附件数据不是合法 base64：{e}"))?;
            let attachments = service().data_dir.join("attachments");
            let view = asset_api::add_task_attachment(
                &pool,
                &attachments.to_string_lossy(),
                task_id,
                name,
                mime,
                &data,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!(view))
        }
        "attachment.add_path" => {
            let pool = take_pool()?;
            let task_id = id_of(&body)?;
            let raw_path = str_field(&body, "path");
            if raw_path.trim().is_empty() {
                return Err("attachment.add_path 缺少 path".to_string());
            }
            let source = PathBuf::from(raw_path.trim_start_matches("file://"));
            let default_name = source
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("附件")
                .to_string();
            let name = body
                .get("name")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or(default_name);
            let mime = body
                .get("mime")
                .and_then(Value::as_str)
                .unwrap_or("application/octet-stream");
            let attachments = service().data_dir.join("attachments");
            let view = asset_api::add_task_attachment_from_path(
                &pool,
                &attachments.to_string_lossy(),
                task_id,
                &name,
                mime,
                &source,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!(view))
        }
        "task.attachments" => {
            let pool = take_pool()?;
            let task_id = id_of(&body)?;
            let rows = asset_api::get_task_attachments(&pool, task_id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        "attachment.read" => {
            let pool = take_pool()?;
            let hash = str_field(&body, "hash");
            let attachments = service().data_dir.join("attachments");
            let bytes =
                asset_api::read_task_attachment(&pool, &attachments.to_string_lossy(), &hash)
                    .await
                    .map_err(|e| e.to_string())?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Ok(json!({"bytes": bytes.len(), "data_base64": encoded}))
        }
        "attachment.remove" => {
            let pool = take_pool()?;
            let link_id = body
                .get("link_id")
                .and_then(Value::as_i64)
                .ok_or_else(|| "attachment.remove 缺少 link_id".to_string())?;
            asset_api::remove_task_attachment(&pool, link_id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "attachment.export" => {
            let pool = take_pool()?;
            let hash = str_field(&body, "hash");
            let raw_name = body
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("attachment");
            let base = Path::new(raw_name)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("attachment");
            let target = match body.get("target").and_then(Value::as_str) {
                Some(target) if !target.trim().is_empty() => PathBuf::from(target.trim()),
                _ => {
                    let exports = service().data_dir.join("exports");
                    std::fs::create_dir_all(&exports).map_err(|error| {
                        format!("[export] 创建导出目录失败：{error}")
                    })?;
                    exports.join(base)
                }
            };
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let attachments = service().data_dir.join("attachments");
            let bytes = asset_api::export_task_attachment(
                &pool,
                &attachments.to_string_lossy(),
                &hash,
                &target,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!({"path": target.to_string_lossy(), "bytes": bytes}))
        }

        // ─────────── 节假日 / 规划今天 / 周回顾 / 摘要 ───────────
        "holiday.list" => {
            let pool = take_pool()?;
            Ok(json!(
                holiday_api::list_holidays(&pool)
                    .await
                    .map_err(|e| e.to_string())?
            ))
        }
        "holiday.meta" => {
            let pool = take_pool()?;
            Ok(json!(
                holiday_api::holiday_meta(&pool)
                    .await
                    .map_err(|e| e.to_string())?
            ))
        }
        "holiday.auto.set" => {
            let pool = take_pool()?;
            let enabled = body.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            holiday_api::set_holiday_auto_enabled(&pool, enabled)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "holiday.update" => {
            let pool = take_pool()?;
            let meta = holiday_api::update_holidays(&pool)
                .await
                .map_err(|e| format!("[holiday] 更新失败：{e}"))?;
            Ok(json!(meta))
        }
        "holiday.year" => {
            let pool = take_pool()?;
            let year = body
                .get("year")
                .and_then(Value::as_i64)
                .ok_or_else(|| "holiday.year 缺少 year".to_string())? as i32;
            let outcome = holiday_api::fetch_holiday_year(&pool, year)
                .await
                .map_err(|e| format!("[holiday] 拉取失败：{e}"))?;
            Ok(json!(outcome))
        }
        "holiday.fetch_range" => {
            let pool = take_pool()?;
            let start = body
                .get("start")
                .and_then(Value::as_i64)
                .ok_or_else(|| "holiday.fetch_range 缺少 start".to_string())?
                as i32;
            let end = body
                .get("end")
                .and_then(Value::as_i64)
                .ok_or_else(|| "holiday.fetch_range 缺少 end".to_string())?
                as i32;
            // 旁路订阅 core 进度广播：fetch 轮询让出时立刻转发事件，结束后排空队列收尾。
            begin_holiday_progress();
            let mut rx = holiday_api::subscribe_holiday_progress();
            let fetch = holiday_api::fetch_holiday_range(&pool, start, end);
            tokio::pin!(fetch);
            let result = loop {
                tokio::select! {
                    res = &mut fetch => break res,
                    evt = rx.recv() => {
                        if let Ok(progress) = evt {
                            apply_holiday_progress(&progress);
                        }
                    }
                }
            };
            while let Ok(progress) = rx.try_recv() {
                apply_holiday_progress(&progress);
            }
            match result {
                Ok(summary) => {
                    finish_holiday_progress(Some(&summary));
                    Ok(json!(summary))
                }
                Err(e) => {
                    finish_holiday_progress(None);
                    Err(format!("[holiday] 拉取失败：{e}"))
                }
            }
        }
        "holiday.progress" => Ok(holiday_progress_json()),
        "holiday.cancel_fetch" => {
            holiday_api::cancel_holiday_range_fetch();
            Ok(json!({"ok": true}))
        }
        "holiday.auto_update" => {
            let pool = take_pool()?;
            let updated = holiday_api::auto_update_holidays(&pool)
                .await
                .map_err(|e| format!("[holiday] 自动更新失败：{e}"))?;
            Ok(json!({"updated": updated}))
        }
        "holiday.is_on" => {
            let pool = take_pool()?;
            let date = str_field(&body, "date");
            let result = holiday_api::is_holiday_on(&pool, &date)
                .await
                .map_err(|e| format!("[holiday] 查询失败：{e}"))?;
            Ok(json!({"isHoliday": result}))
        }
        "planner.prefs.get" => {
            let pool = take_pool()?;
            Ok(json!(
                day_planner_api::get_day_plan_prefs(&pool)
                    .await
                    .map_err(|e| e.to_string())?
            ))
        }
        "planner.prefs.set" => {
            let pool = take_pool()?;
            let prefs: day_planner_api::DayPlanPrefs = from_body(body)?;
            let saved = day_planner_api::set_day_plan_prefs(&pool, &prefs)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(saved))
        }
        "planner.plan" => {
            let pool = take_pool()?;
            let prefs = day_planner_api::get_day_plan_prefs(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let now_ms = body
                .get("now_ms")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| Local::now().timestamp_millis());
            let plan = day_planner_api::plan_day(&pool, &prefs, now_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(plan))
        }
        "planner.apply" => {
            let pool = take_pool()?;
            let day_start_ms = body
                .get("day_start_ms")
                .and_then(Value::as_i64)
                .ok_or_else(|| "planner.apply 缺少 day_start_ms".to_string())?;
            let slots: Vec<day_planner_api::ApplySlotInput> = from_field(&body, "slots")?;
            let result = day_planner_api::apply_day_plan(&pool, day_start_ms, &slots)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "review.list" => {
            let pool = take_pool()?;
            let now_ms = body
                .get("now_ms")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| Local::now().timestamp_millis());
            let rows = project_review_api::list_projects_due_for_review(&pool, now_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        "review.mark" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let row = project_review_api::mark_project_reviewed(&pool, id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "review.snooze" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let days = body.get("days").and_then(Value::as_i64).unwrap_or(7);
            let now_ms = body
                .get("now_ms")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| Local::now().timestamp_millis());
            let row = project_review_api::snooze_project_review(&pool, id, days, now_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "review.interval" => {
            let pool = take_pool()?;
            let id = id_of(&body)?;
            let days = body.get("days").and_then(Value::as_i64);
            let row = project_review_api::set_project_review_interval(&pool, id, days)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(row))
        }
        "digest.prefs.get" => {
            let pool = take_pool()?;
            Ok(json!(
                digest_api::digest_prefs(&pool)
                    .await
                    .map_err(|e| e.to_string())?
            ))
        }
        "digest.prefs.set" => {
            let pool = take_pool()?;
            let enabled = body
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let hour = body.get("hour").and_then(Value::as_i64).unwrap_or(9);
            let minute = body.get("minute").and_then(Value::as_i64).unwrap_or(0);
            digest_api::set_digest_prefs(&pool, enabled, hour, minute)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "digest.summary" => {
            let pool = take_pool()?;
            let now_ms = body
                .get("now_ms")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| Local::now().timestamp_millis());
            let summary = digest_api::digest_summary(&pool, now_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "due_today": summary.due_today,
                "overdue": summary.overdue,
                "done_today": summary.done_today,
                "body": digest_api::summary_body(&summary),
            }))
        }
        "digest.take" => {
            let pool = take_pool()?;
            let now_ms = body
                .get("now_ms")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| Local::now().timestamp_millis());
            let summary = digest_api::take_due_digest(&pool, now_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(summary))
        }

        // ─────────── 诊断 / 维护 / 附件清理 / 回收站 TTL ───────────
        "diagnostics.snapshot" => {
            let pool = take_pool()?;
            let attachments = service().data_dir.join("attachments");
            let snapshot =
                diagnostics_api::diagnostics_snapshot(&pool, &attachments.to_string_lossy())
                    .await
                    .map_err(|e| e.to_string())?;
            Ok(json!(snapshot))
        }
        "maintenance.run" => {
            let pool = take_pool()?;
            let attachments = service().data_dir.join("attachments");
            let result = db_maintenance_api::db_maintenance(&pool, &attachments.to_string_lossy())
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        // 启动后的空闲轻维护（WAL checkpoint / 孤儿附件 / 缓存 LRU / 日志 TTL，不含 VACUUM）
        "maintenance.routine" => {
            let pool = take_pool()?;
            let attachments = service().data_dir.join("attachments");
            let result =
                db_maintenance_api::db_maintenance_routine(&pool, &attachments.to_string_lossy())
                    .await
                    .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "maintenance.logs.prune" => {
            let pool = take_pool()?;
            let activity_days = body
                .get("activity_days")
                .and_then(Value::as_i64)
                .unwrap_or(90);
            let notification_days = body
                .get("notification_days")
                .and_then(Value::as_i64)
                .unwrap_or(90);
            let activity = activity_log_api::prune_old(&pool, activity_days)
                .await
                .map_err(|e| e.to_string())?;
            let notifications = notification_log_api::prune_old(&pool, notification_days)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"activity": activity, "notifications": notifications}))
        }
        "maintenance.assets.list" => {
            let pool = take_pool()?;
            let rows = asset_api::list_unused_attachments(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(rows))
        }
        "maintenance.assets.delete" => {
            let pool = take_pool()?;
            let attachments = service().data_dir.join("attachments");
            let hashes: Vec<String> = from_field(&body, "hashes")?;
            let cleaned = asset_api::delete_unused_attachments(
                &pool,
                &attachments.to_string_lossy(),
                &hashes,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!({"cleaned": cleaned}))
        }
        "maintenance.assets.gc" => {
            let pool = take_pool()?;
            let attachments = service().data_dir.join("attachments");
            let cleaned = asset_api::gc_local_attachments(&pool, &attachments.to_string_lossy())
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"cleaned": cleaned}))
        }
        "maintenance.cloud.scan" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| "[config] 尚未配置云同步".to_string())?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] 当前配置不支持云同步".to_string())?;
            let engine = sync_engine(&pool, &dir)?;
            let result = cloud_sync_api::cloud_unused_attachments_scan(&engine, &config)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "maintenance.cloud.delete" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| "[config] 尚未配置云同步".to_string())?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] 当前配置不支持云同步".to_string())?;
            let engine = sync_engine(&pool, &dir)?;
            let hashes: Vec<String> = from_field(&body, "hashes")?;
            let epoch = body
                .get("epoch")
                .and_then(Value::as_u64)
                .ok_or_else(|| "maintenance.cloud.delete 缺少 epoch".to_string())?;
            let attachments = dir.join("attachments").to_string_lossy().into_owned();
            let result = cloud_sync_api::cloud_unused_attachments_delete(
                &engine,
                &config,
                &attachments,
                hashes,
                epoch,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "maintenance.cloud.gc" => {
            let pool = take_pool()?;
            let dir = service().data_dir.clone();
            let record = sync_config_record(&pool)
                .await?
                .ok_or_else(|| "[config] 尚未配置云同步".to_string())?;
            let config = full_sync_backup_api::engine_config_from_record(&record)
                .ok_or_else(|| "[config] 当前配置不支持云同步".to_string())?;
            let engine = sync_engine(&pool, &dir)?;
            let result = cloud_sync_api::cloud_orphan_chunks_gc(&engine, &config)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "trash.retention.set" => {
            let pool = take_pool()?;
            let days = body
                .get("days")
                .and_then(Value::as_i64)
                .ok_or_else(|| "trash.retention.set 缺少 days".to_string())?;
            trash_api::set_trash_retention_days(&pool, days)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({"ok": true}))
        }
        "trash.purge_expired" => {
            let pool = take_pool()?;
            let stats = trash_api::maybe_purge_expired(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(stats))
        }

        // ─────────── 测试数据（DEV-only：release 构建拒绝；与 Tauri/Rune 同口径）───────────
        "dev.seed_demo" => {
            if !cfg!(debug_assertions) {
                return Err("测试数据仅在开发构建可用".to_string());
            }
            let pool = take_pool()?;
            let plan = match body.get("tasks").and_then(Value::as_i64) {
                Some(tasks) => dev_seed_api::DevSeedPlan { tasks },
                None => dev_seed_api::DevSeedPlan::default(),
            };
            let result = dev_seed_api::seed_demo_data(&pool, &plan)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }
        "dev.clear_demo" => {
            if !cfg!(debug_assertions) {
                return Err("测试数据仅在开发构建可用".to_string());
            }
            let pool = take_pool()?;
            let result = dev_seed_api::clear_demo_data(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!(result))
        }

        // ─────────── 版本日志 / 任务行角标 ───────────
        "changelog.versions" => Ok(json!(changelog_api::changelog_versions())),
        "oss_components" => Ok(json!(oss_components_api::oss_components())),
        "task.flags" => {
            let pool = take_pool()?;
            let attachments = todo_api::task_attachment_flags(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let open_subtasks = todo_api::task_open_subtask_flags(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let dependencies = todo_api::task_dependency_flags(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let described = todo_api::task_description_flags(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({
                "attachments": attachments,
                "openSubtasks": open_subtasks,
                "dependencies": dependencies,
                "described": described,
            }))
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

/// 首屏快照线格式：任务用强类型直接序列化（20k 行省掉逐行 Value 树），
/// 其余小集合转 Value 占位（几百行量级）；字段名与旧 `json!` 输出逐字一致。
#[derive(serde::Serialize)]
struct SnapshotPayload {
    #[serde(rename = "dataDir")]
    data_dir: String,
    tasks: Vec<TodoTaskListItem>,
    #[serde(rename = "tasksTruncated")]
    tasks_truncated: bool,
    projects: Value,
    #[serde(rename = "archivedProjects")]
    archived_projects: Value,
    labels: Value,
    templates: Value,
    #[serde(rename = "savedFilters")]
    saved_filters: Value,
    #[serde(rename = "taskLabels")]
    task_labels: Value,
    #[serde(rename = "taskReminders")]
    task_reminders: Value,
    counts: Value,
    #[serde(rename = "todayZero")]
    today_zero: i64,
}

/// 首屏热路径（boot/unlock）紧凑线格式：任务按固定列序打成数组，
/// 去掉每行重复的字段名（20k 行 JSON 7.7MB → 3.07MB）；v2 再把可空列落
/// 0 / "" 哨兵、状态编码为数字（→ 2.65MB，-13.6%），JS 侧 `snapshot_wire.ts`
/// `decodeCompactTasks` 按 `taskColumns` 还原对象；`snapshot` 路由仍走旧对象格式
/// 兼容测试/刷新。
const COMPACT_TASK_COLUMNS: &[&str] = &[
    "id",
    "title",
    "description",
    "project_id",
    "priority",
    "status",
    "done",
    "done_at",
    "due_date",
    "start_date",
    "repeat_mode",
    "position",
    "is_favorite",
    "my_day_date",
    "duration_minutes",
    "created_at",
    "updated_at",
];

struct CompactTask<'a>(&'a TodoTaskListItem);

impl serde::Serialize for CompactTask<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeTuple;
        let task = self.0;
        // 紧凑 v2：可空列为 null 时落 0 / "" 哨兵（毫秒时间戳与自增 id 永不为 0），
        // 状态编码为 0 待办 / 1 进行中 / 2 已完成；JS 解码按原语义还原。
        let status = match task.status.as_str() {
            "doing" => 1,
            "done" => 2,
            _ => 0,
        };
        let mut tuple = serializer.serialize_tuple(COMPACT_TASK_COLUMNS.len())?;
        tuple.serialize_element(&task.id)?;
        tuple.serialize_element(&task.title)?;
        tuple.serialize_element(task.description.as_deref().unwrap_or(""))?;
        tuple.serialize_element(&task.project_id.unwrap_or(0))?;
        tuple.serialize_element(&task.priority)?;
        tuple.serialize_element(&status)?;
        tuple.serialize_element(&task.done)?;
        tuple.serialize_element(&task.done_at.unwrap_or(0))?;
        tuple.serialize_element(&task.due_date.unwrap_or(0))?;
        tuple.serialize_element(&task.start_date.unwrap_or(0))?;
        tuple.serialize_element(&task.repeat_mode)?;
        tuple.serialize_element(&task.position)?;
        tuple.serialize_element(&task.is_favorite)?;
        tuple.serialize_element(&task.my_day_date.unwrap_or(0))?;
        tuple.serialize_element(&task.duration_minutes.unwrap_or(0))?;
        tuple.serialize_element(&task.created_at)?;
        tuple.serialize_element(&task.updated_at)?;
        tuple.end()
    }
}

struct CompactTasks<'a>(&'a [TodoTaskListItem]);

impl serde::Serialize for CompactTasks<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for task in self.0 {
            seq.serialize_element(&CompactTask(task))?;
        }
        seq.end()
    }
}

#[derive(serde::Serialize)]
struct CompactSnapshotPayload<'a> {
    #[serde(rename = "dataDir")]
    data_dir: &'a str,
    #[serde(rename = "taskColumns")]
    task_columns: &'static [&'static str],
    tasks: CompactTasks<'a>,
    #[serde(rename = "tasksTruncated")]
    tasks_truncated: bool,
    projects: &'a Value,
    #[serde(rename = "archivedProjects")]
    archived_projects: &'a Value,
    labels: &'a Value,
    templates: &'a Value,
    #[serde(rename = "savedFilters")]
    saved_filters: &'a Value,
    #[serde(rename = "taskLabels")]
    task_labels: &'a Value,
    #[serde(rename = "taskReminders")]
    task_reminders: &'a Value,
    counts: &'a Value,
    #[serde(rename = "todayZero")]
    today_zero: i64,
}

#[derive(Clone, Copy)]
struct SnapshotMeta {
    tasks: usize,
    tasks_ms: u64,
    aux_ms: u64,
    total_ms: u64,
}

async fn boot_json() -> Result<String, String> {
    let svc = service();
    let started = Instant::now();
    let device_id = ensure_device_id(&svc.data_dir);
    let _ = orbit_core::context::set_device_id(device_id);
    if lifecycle::has_master_auth(&svc.data_dir) {
        return serde_json::to_string(&json!({
            "unlockRequired": true,
            "dataDir": svc.data_dir.to_string_lossy(),
        }))
        .map_err(|e| e.to_string());
    }
    let pool = init_pool_unencrypted(&lifecycle::db_path(&svc.data_dir))
        .await
        .map_err(|e| format!("数据库初始化失败：{e}"))?;
    let open_ms = started.elapsed().as_millis() as u64;
    store_pool(pool.clone());
    let snapshot_started = Instant::now();
    let result = compact_snapshot_json(&pool).await;
    restore_sync_session(&svc.data_dir);
    if perf_probe_enabled() {
        let tasks = result.as_ref().map(|(_, meta)| meta.tasks).unwrap_or(0);
        let _ = write_perf_json(
            "perf-boot.json",
            &json!({
                "openMs": open_ms,
                "snapshotMs": snapshot_started.elapsed().as_millis() as u64,
                "tasks": tasks,
            }),
        );
    }
    result.map(|(json, _)| json)
}

async fn unlock_json(password: &str) -> Result<String, String> {
    let svc = service();
    let started = Instant::now();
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
    let open_ms = started.elapsed().as_millis() as u64;
    store_pool(pool.clone());
    let snapshot_started = Instant::now();
    let result = compact_snapshot_json(&pool).await;
    restore_sync_session(&svc.data_dir);
    if perf_probe_enabled() {
        let tasks = result.as_ref().map(|(_, meta)| meta.tasks).unwrap_or(0);
        let _ = write_perf_json(
            "perf-boot.json",
            &json!({
                "openMs": open_ms,
                "snapshotMs": snapshot_started.elapsed().as_millis() as u64,
                "tasks": tasks,
                "unlock": true,
            }),
        );
    }
    result.map(|(json, _)| json)
}

/// 首屏快照：任务单次查询（硬上限 200k，updated_at DESC, id DESC）+ 项目/标签/模板/
/// 筛选器/投影/计数；超过上限截断并在 `tasksTruncated` 显式标记。
async fn snapshot_payload(pool: &SqlitePool) -> Result<(SnapshotPayload, SnapshotMeta), String> {
    let snapshot_started = Instant::now();
    let task_filter = ListFilter {
        sort_key: Some("updated".to_string()),
        sort_dir: Some("desc".to_string()),
        ..Default::default()
    };
    let today_zero = local_today_zero();
    let today_end = today_zero + 86_400_000;
    let week_end = today_end + 6 * 86_400_000;

    // 三段读互不依赖（任务主表 / 辅助小表 / 全库计数聚合）：并行执行，把辅助查询
    // 与计数藏进任务扫描的等待窗口（池上限 3，恰好一人一条连接）。
    let tasks_handle = {
        let pool = pool.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            let raw = business_api::list_todo_tasks_snapshot_with_description(
                &pool,
                &task_filter,
                SNAPSHOT_TASK_LIMIT.saturating_add(1) as u32,
            )
            .await
            .map_err(|e| format!("任务加载失败：{e}"))?;
            let mut tasks = raw;
            let tasks_truncated = tasks.len() > SNAPSHOT_TASK_LIMIT;
            if tasks_truncated {
                tasks.truncate(SNAPSHOT_TASK_LIMIT);
            }
            Ok::<_, String>((tasks, tasks_truncated, started.elapsed().as_millis() as u64))
        })
    };
    let aux_handle = {
        let pool = pool.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            let projects = business_api::list_todo_projects(
                &pool,
                &ListFilter {
                    page: 1,
                    page_size: 1000,
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| format!("项目加载失败：{e}"))?;
            let archived = business_api::list_archived_todo_projects(&pool)
                .await
                .map_err(|e| format!("归档项目加载失败：{e}"))?;
            let labels = business_api::list_todo_labels(
                &pool,
                &ListFilter {
                    page: 1,
                    page_size: 1000,
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| format!("标签加载失败：{e}"))?;
            let templates = template_api::list_templates(&pool)
                .await
                .map_err(|e| format!("模板加载失败：{e}"))?;
            let saved_filters = saved_filter_api::list_saved_filters(&pool)
                .await
                .map_err(|e| format!("筛选器加载失败：{e}"))?;
            let task_labels = todo_api::task_labels_projection(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let task_reminders = todo_api::task_reminders_projection(&pool)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((
                projects,
                archived,
                labels,
                templates,
                saved_filters,
                task_labels,
                task_reminders,
                started.elapsed().as_millis() as u64,
            ))
        })
    };
    let counts_handle = {
        let pool = pool.clone();
        tokio::spawn(async move {
            // 计数走全库 SQL 聚合：首屏快照超过 200k 会截断任务列表，但侧栏/状态栏
            // 计数必须仍反映整库（与旧任务循环口径逐项一致：未完成才计 today/week/
            // favorite/myDay/inbox/planned）。
            sqlx::query_as::<_, (i64, i64, i64, i64, i64, i64, i64, i64, i64)>(
                "SELECT COUNT(*), \
                        COALESCE(SUM(CASE WHEN done = 0 THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done != 0 THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND due_date IS NOT NULL AND due_date < ? THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND due_date IS NOT NULL AND due_date < ? THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND is_favorite != 0 THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND my_day_date IS NOT NULL AND my_day_date >= ? AND my_day_date < ? THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND project_id IS NULL THEN 1 ELSE 0 END), 0), \
                        COALESCE(SUM(CASE WHEN done = 0 AND due_date IS NOT NULL THEN 1 ELSE 0 END), 0) \
                 FROM todo_tasks WHERE is_deleted = 0",
            )
            .bind(today_end)
            .bind(week_end)
            .bind(today_zero)
            .bind(today_end)
            .fetch_one(&pool)
            .await
            .map_err(|e| format!("任务计数失败：{e}"))
        })
    };

    let (tasks, tasks_truncated, tasks_ms) = tasks_handle
        .await
        .map_err(|e| format!("任务加载失败：{e}"))??;
    let (
        projects,
        archived,
        labels,
        templates,
        saved_filters,
        task_labels,
        task_reminders,
        aux_ms,
    ) = aux_handle
        .await
        .map_err(|e| format!("辅助数据加载失败：{e}"))??;
    let (all_count, undone, done, today, week, favorite, my_day, inbox, planned) =
        counts_handle
            .await
            .map_err(|e| format!("任务计数失败：{e}"))??;

    let payload = SnapshotPayload {
        data_dir: service().data_dir.to_string_lossy().into_owned(),
        tasks_truncated,
        tasks,
        projects: serde_json::to_value(&projects).map_err(|e| e.to_string())?,
        archived_projects: serde_json::to_value(&archived).map_err(|e| e.to_string())?,
        labels: serde_json::to_value(&labels).map_err(|e| e.to_string())?,
        templates: serde_json::to_value(&templates).map_err(|e| e.to_string())?,
        saved_filters: serde_json::to_value(&saved_filters).map_err(|e| e.to_string())?,
        task_labels: serde_json::to_value(&task_labels).map_err(|e| e.to_string())?,
        task_reminders: serde_json::to_value(&task_reminders).map_err(|e| e.to_string())?,
        counts: json!({
            "all": all_count,
            "undone": undone,
            "done": done,
            "today": today,
            "week": week,
            "favorite": favorite,
            "myDay": my_day,
            "inbox": inbox,
            "planned": planned,
        }),
        today_zero,
    };
    let meta = SnapshotMeta {
        tasks: payload.tasks.len(),
        tasks_ms,
        aux_ms,
        total_ms: snapshot_started.elapsed().as_millis() as u64,
    };
    if perf_probe_enabled() {
        let _ = write_perf_json(
            "perf-snapshot.json",
            &json!({
                "pages": 1,
                "mode": "single-query",
                "tasks": meta.tasks,
                "tasksMs": meta.tasks_ms,
                "auxMs": meta.aux_ms,
                "totalMs": meta.total_ms,
            }),
        );
    }
    Ok((payload, meta))
}

/// 快照 JSON 字符串（snapshot 路由 / 测试兼容路径；对象数组格式）。
async fn snapshot_json(pool: &SqlitePool) -> Result<(String, SnapshotMeta), String> {
    let (payload, meta) = snapshot_payload(pool).await?;
    let json = serde_json::to_string(&payload).map_err(|e| format!("快照序列化失败：{e}"))?;
    Ok((json, meta))
}

/// 首屏热路径紧凑快照（boot/unlock）：任务列式数组 + taskColumns 表头。
async fn compact_snapshot_json(pool: &SqlitePool) -> Result<(String, SnapshotMeta), String> {
    let (payload, meta) = snapshot_payload(pool).await?;
    let compact = CompactSnapshotPayload {
        data_dir: &payload.data_dir,
        task_columns: COMPACT_TASK_COLUMNS,
        tasks: CompactTasks(&payload.tasks),
        tasks_truncated: payload.tasks_truncated,
        projects: &payload.projects,
        archived_projects: &payload.archived_projects,
        labels: &payload.labels,
        templates: &payload.templates,
        saved_filters: &payload.saved_filters,
        task_labels: &payload.task_labels,
        task_reminders: &payload.task_reminders,
        counts: &payload.counts,
        today_zero: payload.today_zero,
    };
    let json =
        serde_json::to_string(&compact).map_err(|e| format!("快照序列化失败：{e}"))?;
    Ok((json, meta))
}

/// 快照 Value（master.init/master.clear 等低频路径）。
async fn snapshot(pool: &SqlitePool) -> Result<Value, String> {
    let (payload, _) = snapshot_payload(pool).await?;
    serde_json::to_value(payload).map_err(|e| e.to_string())
}

// ═════════════════════ 同步 / 备份 辅助（与 Rune 壳 service 同口径）═════════════════════

fn str_field(body: &Value, key: &str) -> String {
    body.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// 性能探针开关：外部探针以 `ORBIT_PERF_PROBE=1` 启动打包版时才落盘标记/报告。
fn perf_probe_enabled() -> bool {
    std::env::var("ORBIT_PERF_PROBE").is_ok_and(|value| value == "1")
        || service().data_dir.join("perf-probe.flag").exists()
}

/// 把探针 JSON 写到当前数据目录（附带写入时刻，便于外部对流程归因）。
fn write_perf_json(name: &str, body: &Value) -> Result<(), String> {
    let dir = &service().data_dir;
    std::fs::create_dir_all(dir).map_err(|e| format!("perf 目录创建失败：{e}"))?;
    let mut payload = body.clone();
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "writtenAt".into(),
            json!(Local::now().timestamp_millis()),
        );
    }
    std::fs::write(dir.join(name), payload.to_string())
        .map_err(|e| format!("perf 写入 {name} 失败：{e}"))
}

/// 进程内同步加密服务（Data Key 内存态跨路由存活；目录切换时重建）。
fn sync_crypto(data_dir: &Path) -> orbit_core::sync_crypto::SyncCryptoService {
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

/// 进程内同步引擎（互斥锁/取消令牌/状态缓存跨调用持久）。
fn sync_engine(
    pool: &SqlitePool,
    data_dir: &Path,
) -> Result<orbit_core::cloud_sync::engine::SyncEngine, String> {
    if let Some(engine) = SYNC_ENGINE.get() {
        return Ok(engine.clone());
    }
    let engine = cloud_sync_api::create_engine(
        pool.clone(),
        sync_crypto(data_dir),
        data_dir,
        Arc::new(NshProgressSender),
    );
    let engine = SYNC_ENGINE.get_or_init(|| engine).clone();
    // 静默恢复（keyring 缓存）后引擎惰性创建：把会话密码补挂上。
    if let Some(password) = SYNC_SESSION_PASSWORD
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
    {
        engine.set_sync_password(password);
    }
    Ok(engine)
}

/// 引擎已创建时挂载同步密码（同步前自动备份的数据源）；并记入内存副本供惰性创建。
fn attach_engine_password(password: &str) {
    if let Ok(mut slot) = SYNC_SESSION_PASSWORD.lock() {
        *slot = Some(password.to_string());
    }
    if let Some(engine) = SYNC_ENGINE.get() {
        engine.set_sync_password(password.to_string());
    }
}

/// 启动静默恢复同步会话：已设密码但内存未解锁时用系统凭据库缓存解锁。
///
/// 失败（改密后的旧缓存）清掉缓存并退化为手动输入；与 Rune/GPUI 同口径。
fn restore_sync_session(data_dir: &Path) {
    let svc = sync_crypto(data_dir);
    if !svc.has_sync_password() || svc.is_unlocked() {
        return;
    }
    let Some(password) = crate::keystore::read_cached_sync_password() else {
        return;
    };
    if let Err(error) = svc.unlock(&password) {
        log::warn!("[sync_crypto] 缓存密码恢复失败，清除缓存: {error}");
        crate::keystore::clear_cached_sync_password();
    } else {
        attach_engine_password(&password);
    }
}

fn parse_sync_origin(origin: &str) -> orbit_core::cloud_sync::progress::SyncOrigin {
    match origin {
        "background" => orbit_core::cloud_sync::progress::SyncOrigin::Background,
        "exit" => orbit_core::cloud_sync::progress::SyncOrigin::Exit,
        _ => orbit_core::cloud_sync::progress::SyncOrigin::Manual,
    }
}

/// 同步执行公共骨架：配置 + 引擎 + 解锁校验 + 动作分派。
async fn run_sync_action(
    mode: &str,
    origin: orbit_core::cloud_sync::progress::SyncOrigin,
    wait_ms: u64,
) -> Result<Value, String> {
    let pool = take_pool()?;
    let dir = service().data_dir.clone();
    let record = sync_config_record(&pool)
        .await?
        .ok_or_else(|| "[config] 尚未配置云同步".to_string())?;
    let config = full_sync_backup_api::engine_config_from_record(&record)
        .ok_or_else(|| "[config] 当前配置不支持云同步".to_string())?;
    let engine = sync_engine(&pool, &dir)?;
    if !sync_crypto(&dir).is_unlocked() {
        return Err("[not_unlocked] 同步加密未解锁，请先输入同步密码".to_string());
    }
    let device_id = orbit_core::context::require_device_id()?;
    let attachments = dir.join("attachments").to_string_lossy().into_owned();
    if !cloud_sync_api::is_running(&engine) {
        reset_sync_progress();
    }
    let result = match mode {
        "push_only" => {
            cloud_sync_api::push_only(&engine, &config, origin, &device_id, &attachments).await
        }
        "pull_then_push" => {
            cloud_sync_api::pull_then_push(&engine, &config, origin, &device_id, &attachments).await
        }
        "force" => {
            cloud_sync_api::force_sync(
                &engine,
                &config,
                origin,
                &device_id,
                &attachments,
                wait_ms,
            )
            .await
        }
        _ => cloud_sync_api::sync_now(&engine, &config, origin, &device_id, &attachments).await,
    }
    .map_err(|e| format!("[{}] {e}", e.category_tag()))?;
    Ok(json!(result))
}

async fn sync_config_record(pool: &SqlitePool) -> Result<Option<SyncConfigRecord>, String> {
    SyncConfigRepo::new(pool.clone())
        .get_active_config()
        .await
        .map_err(|error| format!("[database] 读取同步配置失败：{error}"))
}

/// 前端展示视图（凭据打码，字段口径对齐 Tauri `SyncConfigView`）。
fn sync_config_view(record: &SyncConfigRecord) -> Value {
    json!({
        "id": record.id,
        "engine": record.protocol,
        "endpoint": record.endpoint,
        "bucket": record.bucket,
        "region": record.region,
        "username": record.device_id,
        "password_set": !record.credential.is_empty(),
        "base_path": record.path,
        "interval_minutes": record.sync_interval,
        "auto_sync_enabled": record.is_auto_sync != 0,
        "sync_on_change": record.sync_on_change != 0,
        "skip_tls_verify": record.skip_tls_verify != 0,
        "timeout_seconds": if record.timeout == 0 { 30 } else { record.timeout },
        "session_token_set": !record.session_token.is_empty(),
        "last_synced_at": record.last_synced_at,
    })
}

/// 保存同步配置（保留既有 id 与未回显凭据，激活互斥交仓储层）。
async fn save_sync_config(pool: &SqlitePool, body: &Value) -> Result<SyncConfigRecord, String> {
    let engine = str_field(body, "engine").to_lowercase();
    if engine != "webdav" && engine != "s3" {
        return Err("[config] 不支持的引擎类型，仅支持 webdav/s3".to_string());
    }
    let endpoint = str_field(body, "endpoint");
    if endpoint.trim().is_empty() {
        return Err("[config] 服务器地址不能为空".to_string());
    }
    let bucket = str_field(body, "bucket");
    if engine == "s3" && bucket.trim().is_empty() {
        return Err("[config] S3 存储桶不能为空".to_string());
    }
    let existing = sync_config_record(pool).await?;
    let credential = {
        let typed = str_field(body, "password");
        if typed.is_empty() {
            existing
                .as_ref()
                .map(|record| record.credential.clone())
                .unwrap_or_default()
        } else {
            typed
        }
    };
    let session_token = {
        let typed = str_field(body, "session_token");
        if typed.is_empty() {
            existing
                .as_ref()
                .map(|record| record.session_token.clone())
                .unwrap_or_default()
        } else {
            typed
        }
    };
    let input = SyncConfigSaveInput {
        id: existing.as_ref().map(|record| record.id),
        protocol: engine,
        endpoint: endpoint.trim().to_string(),
        bucket: bucket.trim().to_string(),
        region: str_field(body, "region").trim().to_string(),
        path: str_field(body, "base_path")
            .trim()
            .trim_matches('/')
            .to_string(),
        device_id: str_field(body, "username"),
        credential,
        encryption_key_id: String::new(),
        merge_strategy: "lww".to_string(),
        sync_mode: "two_way".to_string(),
        max_update_age_hours: 0,
        is_encrypted: 1,
        is_active: 1,
        is_auto_sync: bool_field(body, "auto_sync_enabled") as i64,
        sync_interval: body
            .get("interval_minutes")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .clamp(0, 24 * 60),
        sync_on_change: bool_field(body, "sync_on_change") as i64,
        concurrent_reqs: 8,
        timeout: body
            .get("timeout_seconds")
            .and_then(Value::as_i64)
            .unwrap_or(30)
            .clamp(0, 600),
        skip_tls_verify: bool_field(body, "skip_tls_verify") as i64,
        session_token,
        targets: "todo".to_string(),
        local_path: None,
        schedule_type: "interval".to_string(),
        schedule_time: None,
        schedule_weekday: None,
        sync_scope: "all".to_string(),
        full_sync_interval: 0,
        history_keep_count: 5,
        notify_progress: 1,
    };
    SyncConfigRepo::new(pool.clone())
        .save_config(&input)
        .await
        .map_err(|error| format!("[database] 保存同步配置失败：{error}"))
}

fn bool_field(body: &Value, key: &str) -> bool {
    body.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// 测试连接：validate → 建适配器 → 列文件（不落盘；空凭据回落已存配置）。
async fn sync_test_connection(pool: &SqlitePool, body: &Value) -> Result<usize, String> {
    let engine = str_field(body, "engine").to_lowercase();
    if engine != "webdav" && engine != "s3" {
        return Err("[config] 不支持的引擎类型，仅支持 webdav/s3".to_string());
    }
    let saved = sync_config_record(pool).await?;
    let mut username = str_field(body, "username").trim().to_string();
    let mut password = str_field(body, "password").trim().to_string();
    let mut session_token = str_field(body, "session_token");
    if let Some(record) = saved.as_ref()
        && record.protocol.eq_ignore_ascii_case(&engine)
    {
        if username.is_empty() {
            username = record.device_id.clone();
        }
        if password.is_empty() {
            password = record.credential.clone();
        }
        // P2-17：会话令牌同样留空沿用已存值（前端不回显令牌）
        if session_token.is_empty() {
            session_token = record.session_token.clone();
        }
    }
    if username.is_empty() || password.is_empty() {
        return Err("[config] 请填写用户名与密码".to_string());
    }
    let config = orbit_core::sync::engine::SyncConfig {
        adapter_type: engine,
        endpoint: str_field(body, "endpoint").trim().to_string(),
        bucket: str_field(body, "bucket").trim().to_string(),
        region: str_field(body, "region").trim().to_string(),
        access_key: username,
        secret_key: password,
        base_path: String::new(),
        device_id: "test-device".to_string(),
        device_name: "test".to_string(),
        timeout_secs: body
            .get("timeout_seconds")
            .and_then(Value::as_i64)
            .unwrap_or(30)
            .max(0) as u64,
        skip_tls_verify: bool_field(body, "skip_tls_verify"),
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
    Ok(files.len())
}

/// 导出文本写入 `<dataDir>/exports/`（文件名只取 basename，防目录穿越）。
fn write_export(dir: &Path, filename: &str, content: &str) -> Result<String, String> {
    let exports = dir.join("exports");
    std::fs::create_dir_all(&exports)
        .map_err(|error| format!("[export] 创建导出目录失败：{error}"))?;
    let base = Path::new(filename)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "orbit-export.txt".to_string());
    let path = exports.join(base);
    orbit_core::fs_util::write_atomic(&path, content.as_bytes())
        .map_err(|error| format!("[export] 写入导出文件失败：{error}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// 可选的目标路径（系统保存对话框选定；空/缺失走默认 exports 目录）。
fn export_target(body: &Value) -> Option<PathBuf> {
    body.get("target")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// 备份路径白名单：只允许数据目录/备份目录与配置的自定义本地路径。
fn ensure_backup_path_allowed(data_dir: &Path, path: &Path) -> Result<(), String> {
    let text = path.to_string_lossy().replace('\\', "/");
    let data = data_dir.to_string_lossy().replace('\\', "/");
    if text.starts_with(&data) {
        return Ok(());
    }
    let prefs = orbit_core::full_sync_backup::load_prefs(data_dir).ok();
    if let Some(local) = prefs.and_then(|pref| pref.local_path) {
        let local = local.replace('\\', "/");
        if !local.is_empty() && text.starts_with(&local) {
            return Ok(());
        }
    }
    Err("[backup] 路径不在允许的备份目录内".to_string())
}
