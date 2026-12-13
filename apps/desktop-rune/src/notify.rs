//! 系统通知：与 Tauri/GPUI 壳同源（`notify-rust` 4.18）。
//!
//! 行为对齐 `apps/desktop-gpui/src/reminder.rs`：
//! - 到期提醒弹系统通知，带「完成」与三档推迟（10/30/60 分钟）动作；
//! - 持续提醒（`is_constant`）标注间隔与停止条件；
//! - 点击正文 = 打开任务详情（请求经 `take_open_request` 交 UI 线程消费）；
//! - 完成 / 推迟写回 core 并补 `notification_log` 留痕。
//!
//! `wait_for_response` 是阻塞 API：每条通知一个守护线程，动作完成后自然退出。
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

/// 展示一条到期提醒系统通知（不阻塞调用线程）。
pub fn notify_due(
    handle: Handle,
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
        return;
    };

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
                let next_at = row.remind_at + minutes * 60_000;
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

/// 每日摘要系统通知（正文由 core `summary_body` 生成；失败只记日志）。
pub fn notify_digest(body: &str) {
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
        .summary("今日待办摘要")
        .body(body)
        .timeout(notify_rust::Timeout::Default)
        .show()
    {
        log::debug!("digest notification failed: {error}");
    }
}

/// 首次收进托盘的一次性系统提示（此后只有托盘图标可恢复；退出走托盘菜单）。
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
    if let Err(error) = notification
        .summary("Orbit 仍在后台运行")
        .body("窗口已收进托盘，点击托盘图标可恢复；托盘菜单可退出。")
        .timeout(notify_rust::Timeout::Milliseconds(4000))
        .show()
    {
        log::debug!("tray hint notification failed: {error}");
    }
}
