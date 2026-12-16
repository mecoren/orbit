//! 待办提醒轮询守护（与 Tauri 壳 `notification_scheduler` 同口径）。
//!
//! - 每 20 秒扫一轮 `todo_api::list_due_reminders`（24h 补扫 + 任务未完成过滤）；
//! - 进程内去重键 `(提醒 id, remind_at)`：持续提醒顺延后 remind_at 变化，照常再弹；
//! - 启动首轮跳过过期超过 5 分钟的「历史遗留」，避免重启补弹轰炸；
//! - 触达：`notify-rust` 系统通知（带「完成」/三档推迟按钮）+ 点击唤起主窗；
//! - 到期处置下沉 core `advance_fired_reminder`（持续提醒原地顺延 / 重复任务续排）。
//!
//! 通知响应在每条通知的独立阻塞线程里等待；写库经服务层 tokio runtime
//! `block_on`（线程不是 UI 线程，符合「UI 线程禁止 block_on」的边界）。

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use sqlx::SqlitePool;

const POLL_INTERVAL: Duration = Duration::from_secs(20);
const BATCH_LIMIT: i64 = 100;
const DAY_MS: i64 = 86_400_000;
/// 启动首轮视为「历史遗留」的过期阈值。
const STALE_SKIP_MS: i64 = 5 * 60_000;
/// 去重集合上界（24h 窗口内单机远小于此；超限丢最小键）。
const NOTIFIED_MAX: usize = 5000;

const COMPLETE_ACTION: &str = "complete";
const SNOOZE_ACTIONS: &[(&str, i64)] = &[("snooze_10", 10), ("snooze_30", 30), ("snooze_60", 60)];

static POLLER_STARTED: AtomicBool = AtomicBool::new(false);
static FIRST_ROUND_DONE: AtomicBool = AtomicBool::new(false);
/// 通知响应请求打开的任务（0 = 无请求；GPUI 轮询取走后调用 reveal_task）。
static OPEN_TASK_REQUEST: AtomicI64 = AtomicI64::new(0);

/// 已通知去重集合（bounded: NOTIFIED_MAX 条，超限丢最小键）。
static NOTIFIED: Mutex<BTreeSet<(i64, i64)>> = Mutex::new(BTreeSet::new());

/// 窗口可见时的站内 Toast 队列（bounded: 4 条，超限丢最旧；UI 轮询取走）。
static DUE_TOASTS: Mutex<Vec<orbit_core::api::todo_api::DueReminderRow>> = Mutex::new(Vec::new());

const DUE_TOAST_MAX: usize = 4;

fn due_toast_guard()
-> std::sync::MutexGuard<'static, Vec<orbit_core::api::todo_api::DueReminderRow>> {
    DUE_TOASTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn push_due_toast(row: orbit_core::api::todo_api::DueReminderRow) {
    let mut guard = due_toast_guard();
    if guard.len() >= DUE_TOAST_MAX {
        guard.remove(0);
    }
    guard.push(row);
}

/// 取走一条待展示的到期提醒（窗口可见时由 UI 轮询）。
pub fn take_due_toast() -> Option<orbit_core::api::todo_api::DueReminderRow> {
    let mut guard = due_toast_guard();
    if guard.is_empty() {
        None
    } else {
        Some(guard.remove(0))
    }
}

fn notified_guard() -> std::sync::MutexGuard<'static, BTreeSet<(i64, i64)>> {
    NOTIFIED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn insert_notified(key: (i64, i64)) {
    let mut guard = notified_guard();
    guard.insert(key);
    while guard.len() > NOTIFIED_MAX {
        let Some(first) = guard.first().copied() else {
            break;
        };
        guard.remove(&first);
    }
}

/// 取走一次「通知点击 → 打开任务」请求（0 = 无）。
pub fn take_open_task_request() -> Option<i64> {
    match OPEN_TASK_REQUEST.swap(0, Ordering::SeqCst) {
        0 => None,
        id => Some(id),
    }
}

/// 启动提醒轮询（幂等；数据库就绪后调用一次）。
pub fn start(handle: tokio::runtime::Handle, pool: SqlitePool) {
    if POLLER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let poller = handle.clone();
    handle.spawn(async move {
        loop {
            poll_once(&pool, &poller).await;
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

async fn poll_once(pool: &SqlitePool, handle: &tokio::runtime::Handle) {
    // 隐藏期探针/排障用：提醒轮询与窗口可见性无关，隐藏 5 分钟应持续出心跳。
    log::debug!("[reminder] poll");
    let now = chrono::Utc::now().timestamp_millis();
    let rows = orbit_core::api::todo_api::list_due_reminders(pool, now, DAY_MS, BATCH_LIMIT).await;
    let Ok(rows) = rows else {
        return;
    };

    for row in rows {
        let key = (row.id, row.remind_at);
        if notified_guard().contains(&key) {
            continue;
        }

        // 启动首轮：过期超过 5 分钟的历史提醒静默记入去重，不补弹也不续排
        // （与 Tauri 壳一致；应用运行期间到期的提醒走正常路径）。
        if !FIRST_ROUND_DONE.load(Ordering::SeqCst) && now - row.remind_at > STALE_SKIP_MS {
            insert_notified(key);
            continue;
        }

        let _ = orbit_core::api::notification_log_api::log_notification(
            pool,
            "reminder_due",
            Some(row.task_id),
            &row.title,
            Some(row.id),
            &format!(r#"{{"remind_at":{}}}"#, row.remind_at),
        )
        .await;

        notify_system(handle.clone(), pool.clone(), row.clone());
        push_due_toast(row.clone());

        let _ = orbit_core::api::todo_api::advance_fired_reminder(pool, &row).await;
        insert_notified(key);
    }

    FIRST_ROUND_DONE.store(true, Ordering::SeqCst);
}

fn notify_system(
    handle: tokio::runtime::Handle,
    pool: SqlitePool,
    row: orbit_core::api::todo_api::DueReminderRow,
) {
    let minutes = (row.constant_interval_ms.max(60_000) / 60_000).max(1);
    let body = if row.is_constant != 0 {
        format!(
            "持续提醒 · 每 {minutes} 分钟 · 完成后停止 · {}",
            fmt_time(row.remind_at)
        )
    } else {
        format!("待办提醒 · {}", fmt_time(row.remind_at))
    };

    let mut notification = notify_rust::Notification::new();
    #[cfg(target_os = "windows")]
    {
        notification.app_id("cn.wait.orbit");
    }
    #[cfg(not(target_os = "windows"))]
    {
        notification.appname("循迹");
    }
    let notification = notification
        .summary(&row.title)
        .body(&body)
        .timeout(notify_rust::Timeout::Never);

    let mut notification = notification;
    if row.is_constant != 0 {
        notification = notification.action(COMPLETE_ACTION, "完成");
    }
    for (action_id, label) in [
        ("snooze_10", "推迟10分钟"),
        ("snooze_30", "推迟30分钟"),
        ("snooze_60", "推迟1小时"),
    ] {
        notification = notification.action(action_id, label);
    }

    let Ok(notification_handle) = notification.show() else {
        return;
    };

    // wait_for_response 是阻塞 API：每条通知一个守护线程，结束后自然退出。
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel::<notify_rust::NotificationResponse>();
        if notification_handle
            .wait_for_response(move |response: &notify_rust::NotificationResponse| {
                let _ = tx.send(response.clone());
            })
            .is_err()
        {
            return;
        }
        let Ok(response) = rx.recv() else {
            return;
        };
        match response {
            notify_rust::NotificationResponse::Default => {
                crate::single_instance::activate_existing_window();
                OPEN_TASK_REQUEST.store(row.task_id, Ordering::SeqCst);
            }
            notify_rust::NotificationResponse::Action(action) => {
                let action = action.as_str();
                if action == COMPLETE_ACTION {
                    let completed = handle.block_on(async {
                        orbit_core::api::todo_api::complete_todo_task(&pool, row.task_id)
                            .await
                            .is_ok()
                    });
                    if completed {
                        let _ = handle.block_on(
                            orbit_core::api::notification_log_api::log_notification(
                                &pool,
                                "complete",
                                Some(row.task_id),
                                &row.title,
                                Some(row.id),
                                "{}",
                            ),
                        );
                    }
                    return;
                }
                let Some(minutes) = SNOOZE_ACTIONS
                    .iter()
                    .find(|(id, _)| *id == action)
                    .map(|(_, minutes)| *minutes)
                else {
                    return;
                };
                let next_at = crate::logic::snooze_remind_at(
                    row.remind_at,
                    minutes,
                    crate::date_utils::now_ms(),
                );
                let snoozed = handle.block_on(async {
                    // 旧行可能已被续排引擎/完成清理删除：删除失败不阻断推迟新建（Tauri 同口径）。
                    let _ =
                        orbit_core::api::business_api::delete_todo_reminder(&pool, row.id).await;
                    orbit_core::api::business_api::create_todo_reminder(
                        &pool,
                        &orbit_core::models::business::TodoReminderCreateInput {
                            task_id: row.task_id,
                            remind_at: next_at,
                            is_constant: row.is_constant,
                            constant_interval_ms: row.constant_interval_ms,
                        },
                    )
                    .await
                    .is_ok()
                });
                if snoozed {
                    let _ =
                        handle.block_on(orbit_core::api::notification_log_api::log_notification(
                            &pool,
                            "snooze",
                            Some(row.task_id),
                            &row.title,
                            Some(row.id),
                            &format!(r#"{{"snooze_until":{next_at}}}"#),
                        ));
                }
            }
            _ => {}
        }
    });
}

fn fmt_time(ms: i64) -> String {
    use chrono::TimeZone as _;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// 站内提醒卡副标题：与系统通知正文同口径（持续提醒标注间隔与停止条件）。
pub fn due_toast_text(row: &orbit_core::api::todo_api::DueReminderRow) -> String {
    let time = fmt_time(row.remind_at);
    if row.is_constant != 0 {
        let minutes = (row.constant_interval_ms.max(60_000) / 60_000).max(1);
        format!("持续提醒 · 每 {minutes} 分钟 · 完成后停止 · {time}")
    } else {
        format!("待办提醒 · {time}")
    }
}

/// 首次「关闭到托盘」的系统提示（只提示一次，设置里保留说明）。
pub fn notify_tray_hint() {
    let mut notification = notify_rust::Notification::new();
    #[cfg(target_os = "windows")]
    {
        notification.app_id("cn.wait.orbit");
    }
    #[cfg(not(target_os = "windows"))]
    {
        notification.appname("循迹");
    }
    let _ = notification
        .summary("Orbit 仍在后台运行")
        .body("窗口已最小化到托盘，点击托盘图标可恢复；托盘菜单可退出。")
        .timeout(notify_rust::Timeout::Milliseconds(4000))
        .show();
}
