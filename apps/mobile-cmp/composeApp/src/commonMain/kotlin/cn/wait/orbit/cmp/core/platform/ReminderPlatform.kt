package cn.wait.orbit.cmp.core.platform

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.serialization.Serializable

@Serializable
data class ReminderSchedule(
    val reminderId: Long,
    val taskId: Long,
    val atMillis: Long,
    val title: String,
    val body: String,
    /** 持续提醒的间隔毫秒；0 = 单次。后台触发后按它自动续排下一次。 */
    val intervalMs: Long = 0L,
)

/** 后台已触发的提醒轨迹（Android 广播接收器无法打开仓库，先落本地，启动时导入）。 */
@Serializable
data class FiredReminderLog(
    val taskId: Long,
    val title: String,
    val atMillis: Long,
)

/**
 * 通知动作后台队列项：通知按钮（完成/推迟）走广播入队，应用解锁/回到前台后落库。
 * 与 Flutter `SnoozeSpool` 同思路，并同时覆盖「完成」动作（锁屏/杀进程不再丢）。
 */
@Serializable
data class PendingReminderAction(
    val taskId: Long,
    val reminderId: Long,
    val action: String,
    val atMillis: Long,
)

/** 通知动作队列回前台信号（Android Activity.onResume 触发根装配消费）。 */
object ReminderActionEvents {
    val resumptions = MutableStateFlow(0)

    fun notifyResume() {
        resumptions.value += 1
    }
}

/**
 * 系统提醒调度端口。
 *
 * Android：AlarmManager 闹钟 + NotificationReceiver（应用被杀仍触发；
 * 为免特殊权限使用 setAndAllowWhileIdle，可能有分钟级延迟；重启后由
 * BootReceiver 从本地闹钟表恢复）。桌面：foreground 轮询兜底并优先走系统托盘通知；
 * iOS：UNUserNotificationCenter 调度。
 */
expect object ReminderPlatform {
    val showsSystemNotifications: Boolean
    fun schedule(item: ReminderSchedule)
    fun cancel(reminderId: Long)
    fun rescheduleAll(items: List<ReminderSchedule>)

    /** 取走后台已触发轨迹（取出即清空）；无系统通知的端恒为空。 */
    fun consumeFiredLogs(): List<FiredReminderLog>

    /** 取走后台通知动作队列（完成/推迟；取出即清空）；桌面/iOS 恒为空。 */
    fun consumePendingActions(): List<PendingReminderAction>

    /** 关闭提醒总开关时撤销全部闹钟并清空本地闹钟表。 */
    fun cancelAll()

    /** 前台轮询命中到期提醒时的即时系统提示（桌面走托盘通知；Android/iOS 恒 no-op，由系统调度兜底）。 */
    fun notifyNow(title: String, body: String)
}
