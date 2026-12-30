//! 后台调度器（与 Tauri 壳的 5 个 60s 守护同口径）：
//! 节假日自动更新 / 回收站 TTL + 日志 TTL / 每日摘要 / 定时全量备份 /
//! 定时云同步（另含「修改后立即同步」5s 防抖）。
//!
//! 统一 60s tick；各 tick 内部按各自判据（每月一次 / 每日一次 / 到点）决定
//! 是否真正执行。云同步未解锁、备份密码未解锁时静默跳过，不打扰用户。

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering};
use std::time::Duration;

use orbit_core::api::{
    cloud_sync_api, digest_api, full_sync_backup_api, holiday_api, notification_log_api, trash_api,
};
use orbit_core::cloud_sync::engine::SyncEngine;
use orbit_core::cloud_sync::progress::SyncOrigin;
use orbit_core::full_sync_backup::backup_prefs::ScheduleType;
use orbit_core::full_sync_backup::scheduler::calculate_next_backup_at;
use orbit_core::models::sync_config::SyncConfigRecord;
use orbit_core::sync_crypto::SyncCryptoService;
use sqlx::SqlitePool;

const TICK_SECS: u64 = 60;
const LOG_TTL_DAYS: i64 = 30;
/// 自动同步失败退避上限（60s → 120s → … → 15min）。
const BACKOFF_MAX_MS: i64 = 15 * 60 * 1000;

/// 调度器依赖（启动时从 CoreService 取一份克隆，任务内独立持有）。
#[derive(Clone)]
pub struct Deps {
    pub pool: SqlitePool,
    pub data_dir: PathBuf,
    pub crypto: SyncCryptoService,
    pub engine: Option<SyncEngine>,
}

static SCHEDULER_STARTED: AtomicBool = AtomicBool::new(false);
static ON_CHANGE_STARTED: AtomicBool = AtomicBool::new(false);
static BACKUP_RUNNING: AtomicBool = AtomicBool::new(false);
/// 后台同步命中 KeyMismatch 的一次性请求：主线程轮询后打开恢复浮层。
static KEY_MISMATCH_PENDING: AtomicBool = AtomicBool::new(false);
static NEXT_SYNC_ATTEMPT_MS: AtomicI64 = AtomicI64::new(0);
static CONSECUTIVE_SYNC_FAILURES: AtomicU8 = AtomicU8::new(0);
static LAST_SEEN_SYNC_MS: AtomicI64 = AtomicI64::new(0);

/// 取走一次「后台同步需要密钥恢复」请求（跨线程安全）。
pub fn take_key_mismatch() -> bool {
    KEY_MISMATCH_PENDING.swap(false, Ordering::SeqCst)
}

/// 启动 60s 调度器（幂等；数据库与引擎就绪后调用）。
pub fn start(handle: tokio::runtime::Handle, deps: Deps) {
    if SCHEDULER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    handle.spawn(async move {
        loop {
            tick(&deps).await;
            tokio::time::sleep(Duration::from_secs(TICK_SECS)).await;
        }
    });
}

async fn tick(deps: &Deps) {
    // 隐藏期探针/排障用：每 60s 一条，确认调度器在窗口不可见时仍持续运行。
    log::debug!("[scheduler] tick");
    if let Err(error) = holiday_api::auto_update_holidays(&deps.pool).await {
        // 网络失败只记账，下轮重试；不打扰用户。
        log::debug!("[scheduler] holiday auto update failed: {error}");
    }
    if let Err(error) = trash_api::maybe_purge_expired(&deps.pool).await {
        log::warn!("[scheduler] trash TTL purge failed: {error}");
    }
    if let Err(error) = notification_log_api::prune_old(&deps.pool, LOG_TTL_DAYS).await {
        log::debug!("[scheduler] notification log prune failed: {error}");
    }
    if let Err(error) = orbit_core::api::activity_log_api::prune_old(&deps.pool, LOG_TTL_DAYS).await
    {
        log::debug!("[scheduler] activity log prune failed: {error}");
    }

    digest_tick(deps).await;
    backup_tick(deps).await;
    sync_tick(deps).await;
}

async fn digest_tick(deps: &Deps) {
    let now = chrono::Utc::now().timestamp_millis();
    let summary = match digest_api::take_due_digest(&deps.pool, now).await {
        Ok(Some(summary)) => summary,
        Ok(None) => return,
        Err(error) => {
            log::debug!("[scheduler] digest check failed: {error}");
            return;
        }
    };
    let body = digest_api::summary_body(&summary);
    notify_digest(&body);
    let payload = format!(
        r#"{{"due_today":{},"overdue":{},"done_today":{}}}"#,
        summary.due_today, summary.overdue, summary.done_today
    );
    let _ = notification_log_api::log_notification(
        &deps.pool,
        "digest",
        None,
        "每日摘要",
        None,
        &payload,
    )
    .await;
}

fn notify_digest(body: &str) {
    let mut notification = notify_rust::Notification::new();
    #[cfg(target_os = "windows")]
    {
        notification.app_id("cn.wait.orbit");
    }
    #[cfg(not(target_os = "windows"))]
    {
        notification.appname("循迹");
    }
    let Ok(handle) = notification.summary("今日待办摘要").body(body).show() else {
        return;
    };
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel::<notify_rust::NotificationResponse>();
        if handle
            .wait_for_response(move |response: &notify_rust::NotificationResponse| {
                let _ = tx.send(response.clone());
            })
            .is_err()
        {
            return;
        }
        if let Ok(notify_rust::NotificationResponse::Default) = rx.recv() {
            crate::single_instance::activate_existing_window();
        }
    });
}

async fn backup_tick(deps: &Deps) {
    let mut prefs = match full_sync_backup_api::get_backup_prefs(&deps.data_dir).await {
        Ok(prefs) => prefs,
        Err(error) => {
            log::debug!("[scheduler] read backup prefs failed: {error}");
            return;
        }
    };
    if prefs.schedule_type == ScheduleType::Off {
        return;
    }

    let now_ts = chrono::Utc::now().timestamp();
    if prefs.next_backup_at == 0 {
        prefs.next_backup_at = calculate_next_backup_at(now_ts, &prefs);
        let _ = full_sync_backup_api::save_backup_prefs(&deps.data_dir, &prefs).await;
        return;
    }
    if now_ts < prefs.next_backup_at || prefs.validate_schedule().is_err() {
        return;
    }
    if BACKUP_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    // 未解锁同步密码：未就绪而非故障，不推进 next（解锁后下一轮补跑）。
    if !deps.crypto.is_unlocked() {
        BACKUP_RUNNING.store(false, Ordering::SeqCst);
        return;
    }

    let cloud_config = if prefs.cloud_backup_enabled {
        full_sync_backup_api::get_active_cloud_config_from_db(&deps.pool)
            .await
            .unwrap_or(None)
    } else {
        None
    };

    let result = full_sync_backup_api::export_full_sync_backup(
        &deps.pool,
        &deps.data_dir,
        &deps.crypto,
        full_sync_backup_api::BackupOrigin::Auto,
        cloud_config,
        true,
    )
    .await;
    match result {
        Ok(export) => {
            let local_failed = prefs.local_backup_enabled && export.local_error.is_some();
            if local_failed {
                log::warn!(
                    "[scheduler] automatic backup local write failed: {}",
                    export.local_error.as_deref().unwrap_or("unknown")
                );
                prefs.next_backup_at = calculate_next_backup_at(now_ts, &prefs);
                let _ = full_sync_backup_api::save_backup_prefs(&deps.data_dir, &prefs).await;
            } else {
                let _ = full_sync_backup_api::update_scheduler_state_after_trigger(
                    &deps.data_dir,
                    now_ts,
                )
                .await;
            }
        }
        Err(error) => {
            log::warn!("[scheduler] automatic backup failed: {error}");
            prefs.next_backup_at = calculate_next_backup_at(now_ts, &prefs);
            let _ = full_sync_backup_api::save_backup_prefs(&deps.data_dir, &prefs).await;
        }
    }
    BACKUP_RUNNING.store(false, Ordering::SeqCst);
}

/// 启动同步（Tauri `use-startup-sync` 同语义）：已配置且已解锁时延迟约 1.5s
/// 先拉后推一次，忽略自动同步开关与间隔，让多设备在启动即看到最新数据。
/// 失败静默（KeyMismatch 由调度器标记、宿主弹恢复浮层）。
pub fn startup_sync(handle: tokio::runtime::Handle, deps: Deps) {
    handle.spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let Some(engine) = deps.engine.as_ref() else {
            return;
        };
        if !deps.crypto.has_sync_password() || !deps.crypto.is_unlocked() {
            return;
        }
        let Ok(Some(record)) = active_sync_record(&deps.pool).await else {
            return;
        };
        let Some(config) = engine_config_of_record(&record) else {
            return;
        };
        let Ok(device_id) = orbit_core::context::require_device_id() else {
            return;
        };
        if cloud_sync_api::is_running(engine) {
            return;
        }
        let attachments = deps
            .data_dir
            .join("attachments")
            .to_string_lossy()
            .into_owned();
        let _ = cloud_sync_api::sync_now(
            engine,
            &config,
            SyncOrigin::Background,
            &device_id,
            &attachments,
        )
        .await;
    });
}

async fn sync_tick(deps: &Deps) {
    let Some(engine) = deps.engine.as_ref() else {
        return;
    };
    let Ok(record) = active_sync_record(&deps.pool).await else {
        return;
    };
    let Some(record) = record else {
        return;
    };
    if record.is_auto_sync == 0 || record.sync_interval <= 0 {
        return;
    }
    if !deps.crypto.has_sync_password() || !deps.crypto.is_unlocked() {
        return;
    }

    let now_ms = chrono::Utc::now().timestamp_millis();
    let last = record.last_synced_at.unwrap_or(0);
    if last > LAST_SEEN_SYNC_MS.load(Ordering::Relaxed) {
        LAST_SEEN_SYNC_MS.store(last, Ordering::Relaxed);
        CONSECUTIVE_SYNC_FAILURES.store(0, Ordering::Relaxed);
        NEXT_SYNC_ATTEMPT_MS.store(0, Ordering::Relaxed);
    }
    if NEXT_SYNC_ATTEMPT_MS.load(Ordering::Relaxed) > now_ms {
        return;
    }
    if last != 0 && now_ms.saturating_sub(last) < record.sync_interval * 60_000 {
        return;
    }
    if cloud_sync_api::is_running(engine) {
        return;
    }

    let Some(config) = engine_config_of_record(&record) else {
        return;
    };
    let Ok(device_id) = orbit_core::context::require_device_id() else {
        log::warn!("[scheduler] device id not initialized; skip background sync");
        return;
    };
    let attachments = deps
        .data_dir
        .join("attachments")
        .to_string_lossy()
        .into_owned();

    match cloud_sync_api::sync_now(
        engine,
        &config,
        SyncOrigin::Background,
        &device_id,
        &attachments,
    )
    .await
    {
        Ok(_) => {
            CONSECUTIVE_SYNC_FAILURES.store(0, Ordering::Relaxed);
            NEXT_SYNC_ATTEMPT_MS.store(0, Ordering::Relaxed);
        }
        Err(error) => {
            log::warn!("[scheduler] automatic sync failed: {error}");
            let failures = CONSECUTIVE_SYNC_FAILURES
                .load(Ordering::Relaxed)
                .saturating_add(1);
            CONSECUTIVE_SYNC_FAILURES.store(failures, Ordering::Relaxed);
            let shift = (failures.saturating_sub(1) as u32).min(4);
            let backoff_ms = ((TICK_SECS * 1000) << shift).min(BACKOFF_MAX_MS as u64) as i64;
            NEXT_SYNC_ATTEMPT_MS.store(now_ms.saturating_add(backoff_ms), Ordering::Relaxed);
            if error.is_key_mismatch_error() {
                KEY_MISMATCH_PENDING.store(true, Ordering::SeqCst);
                crate::single_instance::activate_existing_window();
            }
        }
    }
}

/// 修改后立即同步：订阅 db-change 总线，5s 防抖后 push_only。
pub fn start_on_change_watcher(handle: tokio::runtime::Handle, deps: Deps) {
    if ON_CHANGE_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    handle.spawn(async move {
        let mut rx = orbit_core::eventbus::EVENT_BUS.subscribe();
        loop {
            match rx.recv().await {
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    log::warn!("[scheduler] 事件总线积压，跳过 {skipped} 条事件后继续监听");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
            loop {
                match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await {
                    Ok(Ok(_)) => continue,
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped))) => {
                        log::warn!("[scheduler] 防抖期间事件积压，跳过 {skipped} 条后继续");
                        continue;
                    }
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => return,
                    Err(_) => break,
                }
            }
            run_on_change_sync(&deps).await;
        }
    });
}

async fn run_on_change_sync(deps: &Deps) {
    let Some(engine) = deps.engine.as_ref() else {
        return;
    };
    let Ok(Some(record)) = active_sync_record(&deps.pool).await else {
        return;
    };
    if record.sync_on_change == 0 || record.is_auto_sync == 0 {
        return;
    }
    if !deps.crypto.has_sync_password() || !deps.crypto.is_unlocked() {
        return;
    }
    if cloud_sync_api::is_running(engine) {
        // 引擎忙时等待空闲后补推，避免丢弃本轮修改
        if !engine.wait_idle(60_000).await {
            return;
        }
    }
    let Some(config) = engine_config_of_record(&record) else {
        return;
    };
    let Ok(device_id) = orbit_core::context::require_device_id() else {
        return;
    };
    let attachments = deps
        .data_dir
        .join("attachments")
        .to_string_lossy()
        .into_owned();
    match cloud_sync_api::push_only(
        engine,
        &config,
        SyncOrigin::Background,
        &device_id,
        &attachments,
    )
    .await
    {
        Ok(result) if !result.errors.is_empty() => {
            log::warn!(
                "[scheduler] on-change partial failure: {}",
                result.errors.join("；")
            );
        }
        Ok(_) => {}
        Err(error) => log::debug!("[scheduler] on-change push failed: {error}"),
    }
}

async fn active_sync_record(pool: &SqlitePool) -> Result<Option<SyncConfigRecord>, String> {
    orbit_core::db::repository::sync_config_repo::SyncConfigRepo::new(pool.clone())
        .get_active_config()
        .await
        .map_err(|error| error.to_string())
}

/// 同步配置记录 → 引擎配置（与 Tauri 壳 `engine_config_of_record` 同口径）。
fn engine_config_of_record(
    record: &SyncConfigRecord,
) -> Option<orbit_core::sync::engine::SyncConfig> {
    let adapter_type = record.protocol.to_lowercase();
    if adapter_type == "local" || adapter_type.is_empty() {
        return None;
    }
    let device_id = orbit_core::context::require_device_id().ok()?;
    Some(orbit_core::sync::engine::SyncConfig {
        adapter_type,
        endpoint: record.endpoint.clone(),
        bucket: record.bucket.clone(),
        region: record.region.clone(),
        access_key: record.device_id.clone(),
        secret_key: record.credential.clone(),
        base_path: record.path.clone(),
        device_id: device_id.clone(),
        device_name: device_id,
        timeout_secs: record.timeout.max(0) as u64,
        skip_tls_verify: record.skip_tls_verify != 0,
        session_token: record.session_token.clone(),
    })
}
