//! sync_scheduler — 定时同步守护（06 任务 3.5，03 文档 §八「引擎与调度」）
//!
//! 60s tick 轮询（与 wait-home 桌面版口径一致）：
//! - DB 未就绪 / 未配置 / 总开关关 / interval=0 → 静默跳过
//! - 同步加密未解锁 → 跳过（CryptoLocked 语义前置）
//! - `距上次自动同步 ≥ sync_interval 分钟` 才触发（S13：账本持久化——
//!   上次同步时间读 DB `sync_configs.last_synced_at`，此前进程内静态
//!   重启归零导致频繁重启用户每启必跑完整同步；成功后由 tick 回写，
//!   失败不回写保留下轮快速重试窗口）
//! - 引擎忙（is_running）→ 本轮跳过，下轮再试
//! - 触发即调 cloud_sync_api::sync_now(Background)；进度经 TauriProgressSender
//!   emit("sync-progress") 推送；key_mismatch 时 emit("sync-key-mismatch") 引导恢复页

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering};

use tauri::{AppHandle, Emitter, Manager};

use orbit_core::api::cloud_sync_api;
use orbit_core::cloud_sync::progress::SyncOrigin;
use orbit_core::context;

use crate::AppState;
use crate::commands::data_dir::resolve_app_data_dir;
use crate::commands::sync_runtime;

/// tick 周期：60s（03 文档 §八 判据之一）
const TICK_SECS: u64 = 60;

static SCHEDULER_STARTED: AtomicBool = AtomicBool::new(false);

/// 自动同步失败退避（2026-11-10 实测整改）
///
/// 失败时 `sync_configs.last_synced_at` 按设计不推进（保留下轮快速重试窗口），
/// 代价是确定性错误（如服务端方言不支持的 400）会让 60s tick 每轮重跑、
/// 半小时刷出 20+ 条同因 `failed`。这里按进程内连续失败次数做指数退避，
/// 上限 15 分钟；手动同步成功后 `last_synced_at` 推进即自动解除退避，
/// 不会把「用户修好配置」卡在长等待里。
static NEXT_ATTEMPT_MS: AtomicI64 = AtomicI64::new(0);
static CONSECUTIVE_FAILURES: AtomicU8 = AtomicU8::new(0);
static LAST_SEEN_SYNC_MS: AtomicI64 = AtomicI64::new(0);

/// 退避上限：15 分钟
const BACKOFF_MAX_MS: i64 = 15 * 60 * 1000;

/// 启动定时同步守护（幂等；lib.rs setup 阶段调用）
pub fn sync_scheduler_start(app: AppHandle) {
    if SCHEDULER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tick(&app).await;
            tokio::time::sleep(std::time::Duration::from_secs(TICK_SECS)).await;
        }
    });
}

// ============================================================================
// 修改后立即同步（sync_on_change）
// ============================================================================

/// 启动 on-change 监听任务（幂等由 AtomicBool 保证；lib.rs setup 调用）
///
/// 订阅 EVENT_BUS 业务变更事件：5s 防抖合并连续编辑后，若配置开启
/// sync_on_change 且已解锁 → push_only(Background)。pull 合并产生的
/// db-change 也会触发 push，但指纹未变时引擎秒级跳过，无放大效应。
static ON_CHANGE_STARTED: AtomicBool = AtomicBool::new(false);

const ON_CHANGE_DEBOUNCE_SECS: u64 = 5;

pub fn sync_on_change_watcher_start(app: AppHandle) {
    if ON_CHANGE_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut rx = orbit_core::eventbus::EVENT_BUS.subscribe();
        loop {
            // 等待首个业务变更事件；Lagged 只丢历史不终止监听（P1-6），仅 Closed 退出
            match rx.recv().await {
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    log::warn!(
                        "[sync-scheduler] 事件总线积压，跳过 {skipped} 条事件后继续监听"
                    );
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
            // 防抖窗口：持续到来的事件不断重置等待
            loop {
                match tokio::time::timeout(
                    std::time::Duration::from_secs(ON_CHANGE_DEBOUNCE_SECS),
                    rx.recv(),
                )
                .await
                {
                    Ok(Ok(_)) => continue,
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped))) => {
                        log::warn!(
                            "[sync-scheduler] 防抖期间事件积压，跳过 {skipped} 条后继续"
                        );
                        continue;
                    }
                    Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => return,
                    Err(_) => break,
                }
            }
            run_on_change_sync(&app).await;
        }
    });
}

/// 单次 on-change push（前置条件与定时 tick 相同）
async fn run_on_change_sync(app: &AppHandle) {
    if app.try_state::<AppState>().is_none() {
        return;
    }
    let Ok(Some(record)) = sync_runtime::get_active_config(app).await else {
        return;
    };
    if record.sync_on_change == 0 || record.is_auto_sync == 0 {
        return;
    }
    let Ok(crypto) = sync_runtime::sync_crypto(app) else {
        return;
    };
    if !crypto.has_sync_password() || !crypto.is_unlocked() {
        return;
    }
    let Ok(engine) = sync_runtime::sync_engine(app) else {
        return;
    };
    if cloud_sync_api::is_running(&engine) {
        // P1-13：引擎忙时等待其空闲后再补推，而不是直接丢弃本轮修改
        if !engine.wait_idle(60_000).await {
            return;
        }
    }
    let config = match sync_runtime::engine_config_of_record(&record) {
        Ok(Some(c)) => c,
        Ok(None) => return, // 本地同步配置，不参与云端
        Err(e) => {
            log::warn!("[sync-scheduler] 同步配置不可用，跳过本轮：{e}");
            return;
        }
    };
    // 后台调度不经前端启动门控：空标识会被 core 的 push_all_impl 拦下，
    // 这里提前留痕，避免「定时同步无声无息地一直失败」。
    let Ok(device_id) = context::require_device_id() else {
        log::error!("[sync-scheduler] 设备标识未初始化，跳过本轮后台同步（请重启应用）");
        return;
    };
    let attachments = match resolve_app_data_dir(app) {
        Ok(dir) => sync_runtime::attachments_dir(&dir),
        Err(_) => return,
    };
    match cloud_sync_api::push_only(
        &engine,
        &config,
        SyncOrigin::Background,
        &device_id,
        &attachments,
    )
    .await
    {
        Ok(result) if !result.errors.is_empty() => {
            log::warn!(
                "[sync-on-change] 部分模块推送失败: {}",
                result.errors.join("；")
            );
        }
        Ok(_) => {}
        Err(e) => {
            // F35：走 log 而非 stderr——打包 GUI 丢弃 stderr，后台同步失败
            // 在 app_log.log 必须留痕（tauri-plugin-log 已注册 LogDir target）
            log::warn!("[sync-on-change] push 失败: {e}");
            if e.is_key_mismatch_error() {
                let _ = app.emit("sync-key-mismatch", ());
            }
        }
    }
}

/// 单轮判定与触发
async fn tick(app: &AppHandle) {
    // DB 未就绪静默跳过
    if app.try_state::<AppState>().is_none() {
        return;
    }

    let Ok(record) = sync_runtime::get_active_config(app).await else {
        return;
    };
    let Some(record) = record else { return };
    // 总开关关闭或未启用定时 → 跳过
    if record.is_auto_sync == 0 || record.sync_interval <= 0 {
        return;
    }

    // 同步加密未解锁 → 跳过（不弹窗打扰；手动同步时才提示解锁）
    let Ok(crypto) = sync_runtime::sync_crypto(app) else {
        return;
    };
    if !crypto.has_sync_password() || !crypto.is_unlocked() {
        return;
    }

    // 间隔判据：now - last >= interval 分钟
    // S13：账本持久化——读 DB last_synced_at 而非进程内静态（重启归零的
    // 每启必同步已消除）；last 为 NULL（从未同步过）时立即满足触发首轮
    let now_ms = chrono::Utc::now().timestamp_millis();
    let last = record.last_synced_at.unwrap_or(0);
    // 手动同步成功 → 账本时间戳推进 → 立即清零退避，用户修好配置不用等
    if last > LAST_SEEN_SYNC_MS.load(Ordering::Relaxed) {
        LAST_SEEN_SYNC_MS.store(last, Ordering::Relaxed);
        CONSECUTIVE_FAILURES.store(0, Ordering::Relaxed);
        NEXT_ATTEMPT_MS.store(0, Ordering::Relaxed);
    }
    if NEXT_ATTEMPT_MS.load(Ordering::Relaxed) > now_ms {
        return;
    }
    if last != 0 && now_ms.saturating_sub(last) < (record.sync_interval as i64) * 60_000 {
        return;
    }

    // 引擎忙 → 下轮再试（不推进账本时间戳）
    let Ok(engine) = sync_runtime::sync_engine(app) else {
        return;
    };
    if cloud_sync_api::is_running(&engine) {
        return;
    }

    // 组装并后台执行
    let config = match sync_runtime::engine_config_of_record(&record) {
        Ok(Some(c)) => c,
        Ok(None) => return, // 本地同步配置，不参与云端
        Err(e) => {
            log::warn!("[sync-scheduler] 同步配置不可用，跳过本轮：{e}");
            return;
        }
    };
    // 后台调度不经前端启动门控：空标识会被 core 的 push_all_impl 拦下，
    // 这里提前留痕，避免「定时同步无声无息地一直失败」。
    let Ok(device_id) = context::require_device_id() else {
        log::error!("[sync-scheduler] 设备标识未初始化，跳过本轮后台同步（请重启应用）");
        return;
    };
    let attachments = match resolve_app_data_dir(app) {
        Ok(dir) => sync_runtime::attachments_dir(&dir),
        Err(_) => return,
    };

    let result = cloud_sync_api::sync_now(
        &engine,
        &config,
        SyncOrigin::Background,
        &device_id,
        &attachments,
    )
    .await;
    // F24：last_synced_at 回写已收口到 core 引擎漏斗（record_incremental_history），
    // 壳层不再各自推进账本——未来的壳也不可能再忘记这个判据
    match result {
        Ok(r) if r.errors.is_empty() => {
            CONSECUTIVE_FAILURES.store(0, Ordering::Relaxed);
            NEXT_ATTEMPT_MS.store(0, Ordering::Relaxed);
        }
        other => {
            // P1-9：Ok 但 errors 非空属部分失败，同样计入退避，避免 60s 死循环
            let (message, key_mismatch) = match other {
                Ok(r) => (
                    format!("部分模块同步失败: {}", r.errors.join("；")),
                    false,
                ),
                Err(e) => {
                    let km = e.is_key_mismatch_error();
                    (e.to_string(), km)
                }
            };
            // F35：同 sync-on-change，日志落 app_log.log
            log::warn!("[sync-scheduler] 自动同步失败: {message}");
            let failures = CONSECUTIVE_FAILURES
                .load(Ordering::Relaxed)
                .saturating_add(1);
            CONSECUTIVE_FAILURES.store(failures, Ordering::Relaxed);
            // 60s → 120s → 240s → 480s → 900s 封顶
            let shift = (failures.saturating_sub(1) as u32).min(4);
            let backoff_ms = ((TICK_SECS * 1000) << shift).min(BACKOFF_MAX_MS as u64) as i64;
            NEXT_ATTEMPT_MS.store(now_ms.saturating_add(backoff_ms), Ordering::Relaxed);
            log::info!(
                "[sync-scheduler] 连续失败 {failures} 次，下轮自动同步退避 {}s",
                backoff_ms / 1000
            );
            if key_mismatch {
                let _ = app.emit("sync-key-mismatch", ());
            }
        }
    }
}
