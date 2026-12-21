@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package cn.wait.orbit.cmp.core.platform

import platform.Foundation.*
import platform.UserNotifications.*

/**
 * iOS 系统提醒：UNUserNotificationCenter。单次提醒用 UNTimeIntervalNotificationTrigger
 * 绝对延迟，持续提醒用 >=60s 重复间隔；每次重排先清掉带前缀的待发提醒。
 */
actual object ReminderPlatform {
    private const val PREFIX = "orbit-reminder-"
    actual val showsSystemNotifications: Boolean = true

    private fun center() = UNUserNotificationCenter.currentNotificationCenter()

    private fun ensureAuth() {
        center().requestAuthorizationWithOptions(
            UNAuthorizationOptionAlert or UNAuthorizationOptionSound or UNAuthorizationOptionBadge,
        ) { _, _ -> }
    }

    private fun scheduleNow(item: ReminderSchedule) {
        val nowMs = NSDate().timeIntervalSince1970 * 1000.0
        val content = UNMutableNotificationContent()
        content.setTitle(item.title)
        content.setBody(item.body)
        content.setSound(UNNotificationSound.defaultSound)
        val trigger = if (item.intervalMs > 0L) {
            val seconds = (item.intervalMs / 1000.0).coerceAtLeast(60.0)
            UNTimeIntervalNotificationTrigger.triggerWithTimeInterval(seconds, repeats = true)
        } else {
            val delay = ((item.atMillis - nowMs).coerceAtLeast(1000.0)) / 1000.0
            UNTimeIntervalNotificationTrigger.triggerWithTimeInterval(delay, repeats = false)
        }
        val request = UNNotificationRequest.requestWithIdentifier(
            identifier = "$PREFIX${item.reminderId}",
            content = content,
            trigger = trigger,
        )
        center().addNotificationRequest(request, withCompletionHandler = null)
    }

    actual fun schedule(item: ReminderSchedule) {
        ensureAuth()
        scheduleNow(item)
    }

    actual fun cancel(reminderId: Long) {
        center().removePendingNotificationRequestsWithIdentifiers(listOf("$PREFIX$reminderId"))
    }

    actual fun rescheduleAll(items: List<ReminderSchedule>) {
        ensureAuth()
        center().getPendingNotificationRequestsWithCompletionHandler { requests ->
            val existing = requests.orEmpty().mapNotNull { (it as? UNNotificationRequest)?.identifier }
                .filter { it.startsWith(PREFIX) }
            if (existing.isNotEmpty()) {
                center().removePendingNotificationRequestsWithIdentifiers(existing)
            }
            items.forEach { scheduleNow(it) }
        }
    }

    actual fun consumeFiredLogs(): List<FiredReminderLog> = emptyList()

    actual fun consumePendingActions(): List<PendingReminderAction> = emptyList()

    actual fun cancelAll() {
        center().getPendingNotificationRequestsWithCompletionHandler { requests ->
            val existing = requests.orEmpty().mapNotNull { (it as? UNNotificationRequest)?.identifier }
                .filter { it.startsWith(PREFIX) }
            if (existing.isNotEmpty()) {
                center().removePendingNotificationRequestsWithIdentifiers(existing)
            }
        }
    }

    actual fun notifyNow(title: String, body: String) = Unit
}
