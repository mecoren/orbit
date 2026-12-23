//! 系统通知：与 Tauri/GPUI 壳同源（`notify-rust` 4.18）。
//!
//! 行为对齐 `apps/desktop-gpui/src/reminder.rs`：
//! - 到期提醒弹系统通知，带「完成」与三档推迟（10/30/60 分钟）动作；
//! - 持续提醒（`is_constant`）标注间隔与停止条件；
//! - 点击正文 = 打开任务详情（请求经 `take_open_request` 交 UI 线程消费）；
//! - 完成 / 推迟写回 core 并补 `notification_log` 留痕。
//!
//! `wait_for_response` 是阻塞 API，且 `Timeout::Never` 下要等用户动作才返回：
//! 这里用**单 worker 串行 show + 按提醒 id 去重的等待线程**，避免持续提醒每
//! N 分钟再到期时线程/WinRT 句柄无界累积（2026-12-15 性能审计：原实现约
//! 288 线程/天/条）。队列有界（64，满则丢弃并记日志）；活动集合按提醒行 id
//! 去重，直到用户动作/系统收起才释放——数据天然有界。
//! 通知失败只记日志，不影响应用内 toast 与提醒轮询。

use std::sync::atomic::{AtomicI64, Ordering};

use sqlx::SqlitePool;
use tokio::runtime::Handle;

const COMPLETE_ACTION: &str = "complete";
const SNOOZE_ACTIONS: [(&str, i64); 3] = [("snooze_10", 10), ("snooze_30", 30), ("snooze_60", 60)];

/// 通知正文点击后要打开的任务 id（swap 语义，天然去重）。
static OPEN_TASK_REQUEST: AtomicI64 = AtomicI64::new(0);

/// 取走一次「打开任务」请求。
pub fn take_open_request() -> Option<i64> {
    match OPEN_TASK_REQUEST.swap(0, Ordering::SeqCst) {
        0 => None,
        id => Some(id),
    }
}

/// 通知任务（UI 线程只投递；`show` 与等待都在后台线程）。
struct NotifyJob {
    handle: Handle,
    pool: SqlitePool,
    row: orbit_core::api::todo_api::DueReminderRow,
}

/// 有界通知队列（容量 64；持续提醒高峰时丢弃并记日志，不堆积内存）。
static NOTIFY_TX: std::sync::OnceLock<std::sync::mpsc::SyncSender<NotifyJob>> =
    std::sync::OnceLock::new();
/// 仍挂着等待用户动作的提醒行 id（每个 id 至多一条通知/一个等待线程）。
// bounded-by-data: 条目数 ≤ 当前到期提醒行数；动作/收起后立即移除。
static ACTIVE_NOTIFICATIONS: std::sync::Mutex<std::collections::BTreeSet<i64>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

fn notify_channel() -> &'static std::sync::mpsc::SyncSender<NotifyJob> {
    NOTIFY_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<NotifyJob>(64);
        let _ = std::thread::Builder::new()
            .name("orbit-notify".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    show_and_wait(job);
                }
            });
        tx
    })
}

/// 展示一条到期提醒系统通知（不阻塞调用线程）。
pub fn notify_due(
    handle: Handle,
    pool: SqlitePool,
    row: orbit_core::api::todo_api::DueReminderRow,
) {
    if notify_channel()
        .try_send(NotifyJob { handle, pool, row })
        .is_err()
    {
        log::debug!("notify: queue full, dropped one reminder");
    }
}

/// worker 内串行执行业务：先按提醒 id 去重，再 show 并起等待线程。
fn show_and_wait(job: NotifyJob) {
    let NotifyJob { handle, pool, row } = job;
    let reminder_id = row.id;
    if !crate::aumid::identity_available() {
        log::debug!("notify: skip system toast (notification identity unavailable)");
        return;
    }
    {
        let Ok(mut active) = ACTIVE_NOTIFICATIONS.lock() else {
            return;
        };
        if !active.insert(reminder_id) {
            // 同一提醒仍挂着：持续提醒的下一档不再重复弹（也避免线程累积）。
            return;
        }
    }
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
    let mut notification = notification
        .summary(&row.title)
        .body(&body)
        .timeout(notify_rust::Timeout::Never);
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
        log::debug!("notify: show failed");
        if let Ok(mut active) = ACTIVE_NOTIFICATIONS.lock() {
            active.remove(&reminder_id);
        }
        return;
    };

    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel::<notify_rust::NotificationResponse>();
        let responded = notification_handle
            .wait_for_response(move |response: &notify_rust::NotificationResponse| {
                let _ = tx.send(response.clone());
            })
            .is_ok();
        let response = if responded { rx.recv().ok() } else { None };
        if let Some(response) = response {
            handle_response(handle, pool, row, response);
        }
        // 动作/收起后释放该提醒的占用（下一次到期可再弹）。
        if let Ok(mut active) = ACTIVE_NOTIFICATIONS.lock() {
            active.remove(&reminder_id);
        }
    });
}

fn handle_response(
    handle: Handle,
    pool: SqlitePool,
    row: orbit_core::api::todo_api::DueReminderRow,
    response: notify_rust::NotificationResponse,
) {
    match response {
        notify_rust::NotificationResponse::Default => {
            // 先唤起主窗再看详情：通知点击时窗口可能已隐藏/最小化。
            crate::focus_main_window();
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
                    let _ =
                        handle.block_on(orbit_core::api::notification_log_api::log_notification(
                            &pool,
                            "complete",
                            Some(row.task_id),
                            &row.title,
                            Some(row.id),
                            "{}",
                        ));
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
            let next_at = crate::logic::snooze_target_ms(
                row.remind_at,
                chrono::Local::now().timestamp_millis(),
                minutes,
            );
            let snoozed = handle.block_on(async {
                if orbit_core::api::business_api::delete_todo_reminder(&pool, row.id)
                    .await
                    .is_err()
                {
                    return false;
                }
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
                let _ = handle.block_on(orbit_core::api::notification_log_api::log_notification(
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
}

fn fmt_time(ms: i64) -> String {
    use chrono::TimeZone as _;
    chrono::Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// 每日摘要系统通知（正文由 core `summary_body` 生成；失败只记日志）。
pub fn notify_digest(body: &str) {
    if !crate::aumid::identity_available() {
        log::debug!("notify: skip digest toast (notification identity unavailable)");
        return;
    }
    let mut notification = notify_rust::Notification::new();
    #[cfg(target_os = "windows")]
    {
        notification.app_id("cn.wait.orbit");
    }
    #[cfg(not(target_os = "windows"))]
    {
        notification.appname("循迹");
    }
    let handle = match notification
        .summary("今日待办摘要")
        .body(body)
        .timeout(notify_rust::Timeout::Default)
        .show()
    {
        Ok(handle) => handle,
        Err(error) => {
            log::debug!("digest notification failed: {error}");
            return;
        }
    };
    // 正文点击（Default）唤起主窗；等待线程随通知生命周期自然结束（每日至多一次）。
    let _ = std::thread::Builder::new()
        .name("orbit-digest-notify".into())
        .spawn(move || {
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
                crate::focus_main_window();
            }
        });
}

/// 首次收进托盘的一次性系统提示（此后只有托盘图标可恢复；退出走托盘菜单）。
pub fn notify_tray_hint() {
    if !crate::aumid::identity_available() {
        log::debug!("notify: skip tray hint (notification identity unavailable)");
        return;
    }
    let mut notification = notify_rust::Notification::new();
    #[cfg(target_os = "windows")]
    {
        notification.app_id("cn.wait.orbit");
    }
    #[cfg(not(target_os = "windows"))]
    {
        notification.appname("循迹");
    }
    if let Err(error) = notification
        .summary("Orbit 仍在后台运行")
        .body("窗口已收进托盘，点击托盘图标可恢复；托盘菜单可退出。")
        .timeout(notify_rust::Timeout::Milliseconds(4000))
        .show()
    {
        log::debug!("tray hint notification failed: {error}");
    }
}
