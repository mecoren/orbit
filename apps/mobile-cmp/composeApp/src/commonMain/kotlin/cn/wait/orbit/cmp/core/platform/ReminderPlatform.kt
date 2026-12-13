package cn.wait.orbit.cmp.core.platform

import kotlinx.serialization.Serializable

@Serializable
data class ReminderSchedule(
    val reminderId: Long,
    val taskId: Long,
    val atMillis: Long,
    val title: String,
    val body: String,
)

/**
 * 系统提醒调度端口。
 *
 * Android：AlarmManager 闹钟 + NotificationReceiver（应用被杀仍触发；
 * 为免特殊权限使用 setAndAllowWhileIdle，可能有分钟级延迟；重启后由
 * BootReceiver 从本地闹钟表恢复）。桌面/iOS：foreground 调度器用轻提示兜底。
 */
expect object ReminderPlatform {
    val showsSystemNotifications: Boolean
    fun schedule(item: ReminderSchedule)
    fun cancel(reminderId: Long)
    fun rescheduleAll(items: List<ReminderSchedule>)
}
