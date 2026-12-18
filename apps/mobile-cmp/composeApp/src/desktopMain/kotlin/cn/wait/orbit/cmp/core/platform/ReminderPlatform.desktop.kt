package cn.wait.orbit.cmp.core.platform

actual object ReminderPlatform {
    actual val showsSystemNotifications: Boolean = false
    actual fun schedule(item: ReminderSchedule) = Unit
    actual fun cancel(reminderId: Long) = Unit
    actual fun rescheduleAll(items: List<ReminderSchedule>) = Unit
    actual fun consumeFiredLogs(): List<FiredReminderLog> = emptyList()
    actual fun consumePendingActions(): List<PendingReminderAction> = emptyList()
    actual fun cancelAll() = Unit
}
