//! Windows 计划通知（托盘退出后的离线提醒）。
//!
//! 场景：从托盘「退出」应用后进程结束，20s 提醒轮询随之死亡——未来提醒全部静默。
//! 退出前把未来 24h 内的提醒注册进 Windows 系统 Toast 调度器
//! （`ScheduledToastNotification`），到点由操作系统直接弹出，不依赖进程存活；
//! 下次启动时清除全部计划，防止与运行中的轮询通道双弹。
//!
//! 口径与 GPUI 壳 `scheduled_toast.rs` / Tauri `commands/scheduled_toast.rs` 一致：
//! AUMID 复用 [`crate::aumid::APP_ID`]，WinRT `DateTime` 为 1601 元年 100ns 刻度。

/// 计划窗口：只注册未来 24h 内的提醒（与轮询通道的 24h 补扫上限对齐）。
pub const SCHEDULE_WINDOW_MS: i64 = 86_400_000;

/// Unix epoch ms → WinRT DateTime（1601 元年起 100ns 刻度）。
///
/// 11644473600000 = 1970 − 1601 的毫秒差；纯函数便于单测。
pub fn winrt_datetime(unix_ms: i64) -> i64 {
    (unix_ms + 11_644_473_600_000) * 10_000
}

/// 计划提醒的 toast XML（ToastGeneric 两行：任务标题 + 提醒时刻）。
pub fn scheduled_toast_xml(title: &str, time_label: &str) -> String {
    format!(
        r#"<toast scenario="reminder">
            <visual>
                <binding template="ToastGeneric">
                    <text>{}</text>
                    <text>{}</text>
                </binding>
            </visual>
            <audio src="ms-winsoundevent:Notification.Reminder"/>
        </toast>"#,
        xml_escape(title),
        xml_escape(time_label)
    )
}

/// 最小 XML 文本转义（& < > " '）。
pub fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// 退出前：把 DB 未来 24h 内未删提醒全部注册进系统调度器。
///
/// DB 查询经调用方 tokio Handle `block_on`（退出时 UI 线程不在运行时上下文里，
/// 允许阻塞）；WinRT 调用放独立 MTA 线程并 join，保证进程关闭前排程完成。
/// 失败静默——DB 未就绪或系统 API 拒绝都不应打断退出流程。
#[cfg(target_os = "windows")]
pub fn schedule_all_on_quit(handle: &tokio::runtime::Handle, pool: &sqlx::SqlitePool) {
    let now_ms = chrono::Utc::now().timestamp_millis();
    // bounded-by-lifecycle: 退出前 24h 窗口内一次性排进系统调度器后释放。
    let rows = handle.block_on(async {
        sqlx::query_as::<_, (String, i64)>(
            "SELECT t.title, r.remind_at \
             FROM todo_reminders r \
             JOIN todo_tasks t ON t.id = r.task_id \
             WHERE r.is_deleted = 0 AND t.is_deleted = 0 \
               AND r.remind_at > ?1 AND r.remind_at <= ?2 \
             ORDER BY r.remind_at ASC",
        )
        .bind(now_ms)
        .bind(now_ms + SCHEDULE_WINDOW_MS)
        .fetch_all(pool)
        .await
    });
    let Ok(rows) = rows else {
        return;
    };
    if rows.is_empty() {
        return;
    }
    let scheduled = std::thread::spawn(move || {
        // SAFETY: 新线程首次初始化 COM；S_FALSE（已初始化）同样可继续。
        unsafe {
            windows_sys::Win32::System::Com::CoInitializeEx(
                std::ptr::null(),
                windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
            );
        }
        let mut scheduled = 0usize;
        for (title, remind_at) in rows {
            if add_to_schedule(&title, remind_at).is_ok() {
                scheduled += 1;
            } else {
                log::warn!("scheduled toast: 注册失败（{remind_at}）");
            }
        }
        scheduled
    })
    .join()
    .unwrap_or(0);
    // 只有真的排进系统才留标记：启动时见标记才初始化 WinRT 清理
    // （无提醒用户不为系统通知库付常驻内存）。
    if scheduled > 0 {
        let path = marker_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, scheduled.to_string());
    }
}

/// 非 Windows 平台：无系统调度器，空实现。
#[cfg(not(target_os = "windows"))]
pub fn schedule_all_on_quit(_handle: &tokio::runtime::Handle, _pool: &sqlx::SqlitePool) {}

/// 上次退出排程标记文件：存在才说明系统调度器里可能有本应用的旧计划。
#[cfg(target_os = "windows")]
fn marker_path() -> std::path::PathBuf {
    crate::service::resolve_data_dir()
        .join("cache")
        .join("scheduled-toasts.marker")
}

/// 启动时：清除本应用名下全部计划通知（运行中由轮询通道接管，防双弹）。
///
/// 只有上次退出确实排过程（标记文件存在）才初始化 WinRT：ToastNotificationManager
/// 会常驻加载系统通知库，无提醒用户不应为此付内存代价。失败静默。
pub fn clear_schedule_on_startup() {
    #[cfg(target_os = "windows")]
    {
        let path = marker_path();
        if !path.exists() {
            return;
        }
        if let Err(error) = clear_scheduled_toasts() {
            log::warn!("scheduled toast: 清理旧计划失败：{error}");
        }
        let _ = std::fs::remove_file(path);
    }
}

/// 启动清理的后台入口：WinRT（COM + ToastNotificationManager）初始化会阻塞
/// 首帧，投独立线程并在该线程显式初始化 MTA；无标记时线程内立即返回。
pub fn clear_schedule_on_startup_async() {
    #[cfg(target_os = "windows")]
    {
        std::thread::spawn(|| {
            // SAFETY: 新线程首次初始化 COM；S_FALSE（已初始化）同样可继续。
            unsafe {
                windows_sys::Win32::System::Com::CoInitializeEx(
                    std::ptr::null(),
                    windows_sys::Win32::System::Com::COINIT_MULTITHREADED as u32,
                );
            }
            clear_schedule_on_startup();
        });
    }
    #[cfg(not(target_os = "windows"))]
    clear_schedule_on_startup();
}

#[cfg(target_os = "windows")]
fn clear_scheduled_toasts() -> windows::core::Result<()> {
    use windows::UI::Notifications::ToastNotificationManager;
    use windows::core::HSTRING;

    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(crate::aumid::APP_ID))?;
    let schedule = notifier.GetScheduledToastNotifications()?;
    for scheduled in schedule {
        notifier.RemoveFromSchedule(&scheduled)?;
    }
    Ok(())
}

/// 注册单条计划通知（任务标题 + 到点时刻）。
#[cfg(target_os = "windows")]
fn add_to_schedule(title: &str, remind_at_ms: i64) -> windows::core::Result<()> {
    use chrono::TimeZone as _;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::DateTime;
    use windows::UI::Notifications::{ScheduledToastNotification, ToastNotificationManager};
    use windows::core::HSTRING;

    let time_label = chrono::Local
        .timestamp_millis_opt(remind_at_ms)
        .single()
        .map(|time| time.format("%m-%d %H:%M").to_string())
        .unwrap_or_default();
    let xml = scheduled_toast_xml(title, &format!("待办提醒 · {time_label}"));
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(&xml))?;
    let toast = ScheduledToastNotification::CreateScheduledToastNotification(
        &doc,
        DateTime {
            UniversalTime: winrt_datetime(remind_at_ms),
        },
    )?;
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(crate::aumid::APP_ID))?;
    notifier.AddToSchedule(&toast)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winrt_epoch_and_xml_are_stable() {
        assert_eq!(winrt_datetime(0), 116_444_736_000_000_000);
        let xml = scheduled_toast_xml("a<b & c", "待办提醒 · 12-13 18:00");
        assert!(xml.contains("a&lt;b &amp; c"));
        assert!(xml.contains("scenario=\"reminder\""));
        assert!(xml.contains("ms-winsoundevent:Notification.Reminder"));
    }
}
