package cn.wait.orbit.cmp.core.platform

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.os.Build
import androidx.core.app.NotificationCompat
import cn.wait.orbit.cmp.data.AndroidAppContext
import cn.wait.orbit.cmp.data.ConstantInterval
import kotlinx.serialization.json.Json

actual object ReminderPlatform {
    actual val showsSystemNotifications: Boolean = true

    private fun alarmManager(): AlarmManager =
        AndroidAppContext.context.getSystemService(Context.ALARM_SERVICE) as AlarmManager

    private fun pendingIntent(item: ReminderSchedule, flags: Int): PendingIntent {
        val intent = Intent(AndroidAppContext.context, ReminderReceiver::class.java).apply {
            putExtra("task_id", item.taskId)
            putExtra("reminder_id", item.reminderId)
            putExtra("title", item.title)
            putExtra("body", item.body)
            putExtra("interval_ms", item.intervalMs)
        }
        return PendingIntent.getBroadcast(
            AndroidAppContext.context,
            item.reminderId.toInt(),
            intent,
            flags or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    actual fun schedule(item: ReminderSchedule) {
        if (item.atMillis <= System.currentTimeMillis()) return
        ReminderAlarmStore.upsert(item)
        runCatching {
            val pi = pendingIntent(item, PendingIntent.FLAG_UPDATE_CURRENT)
            val manager = alarmManager()
            // 对齐 Flutter：有精确闹钟权限走 setAlarmClock（免 Doze 延迟），
            // 否则回落 setAndAllowWhileIdle（可能延迟数分钟，但不崩）。
            val canExact = Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()
            if (canExact) {
                manager.setAlarmClock(AlarmManager.AlarmClockInfo(item.atMillis, pi), pi)
            } else {
                manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, item.atMillis, pi)
            }
        }
    }

    actual fun cancel(reminderId: Long) {
        ReminderAlarmStore.remove(reminderId)
        val intent = Intent(AndroidAppContext.context, ReminderReceiver::class.java)
        val pi = PendingIntent.getBroadcast(
            AndroidAppContext.context,
            reminderId.toInt(),
            intent,
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE,
        )
        if (pi != null) {
            alarmManager().cancel(pi)
            pi.cancel()
        }
    }

    actual fun rescheduleAll(items: List<ReminderSchedule>) {
        items.forEach { schedule(it) }
    }

    actual fun consumeFiredLogs(): List<FiredReminderLog> = ReminderLogStore.drain()

    actual fun cancelAll() {
        ReminderAlarmStore.all().forEach { cancel(it.reminderId) }
        ReminderAlarmStore.clear()
    }
}

/** 闹钟表：应用被杀/重启后由 BootReceiver 恢复。 */
object ReminderAlarmStore {
    private const val PREFS = "orbit_reminder_alarms"
    private const val KEY = "items"
    private val json = Json { ignoreUnknownKeys = true }

    private fun prefs(context: Context = AndroidAppContext.context) =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun all(context: Context = AndroidAppContext.context): List<ReminderSchedule> = runCatching {
        json.decodeFromString(ListSerializer, prefs(context).getString(KEY, "[]").orEmpty())
    }.getOrElse { emptyList() }

    private fun save(items: List<ReminderSchedule>, context: Context = AndroidAppContext.context) {
        prefs(context).edit().putString(KEY, json.encodeToString(ListSerializer, items)).apply()
    }

    fun upsert(item: ReminderSchedule) {
        val items = all().filterNot { it.reminderId == item.reminderId } + item
        save(items)
    }

    fun remove(reminderId: Long) {
        save(all().filterNot { it.reminderId == reminderId })
    }

    fun clear() {
        prefs().edit().remove(KEY).apply()
    }

    private val ListSerializer = kotlinx.serialization.builtins.ListSerializer(ReminderSchedule.serializer())
}

/**
 * 后台已触发提醒轨迹：广播接收器只写 SharedPreferences（不打开加密仓库），
 * 应用启动或进入通知历史页时由 ReminderPlatform.consumeFiredLogs 取走导入。
 */
object ReminderLogStore {
    private const val PREFS = "orbit_reminder_fired"
    private const val KEY = "items"
    private const val LIMIT = 200
    private val json = Json { ignoreUnknownKeys = true }
    private val serializer = kotlinx.serialization.builtins.ListSerializer(FiredReminderLog.serializer())

    private fun prefs(context: Context = AndroidAppContext.context) =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun append(context: Context, taskId: Long, title: String, atMillis: Long) {
        val items = runCatching {
            json.decodeFromString(serializer, prefs(context).getString(KEY, "[]").orEmpty())
        }.getOrElse { emptyList() }
        val next = (items + FiredReminderLog(taskId, title, atMillis)).takeLast(LIMIT)
        prefs(context).edit().putString(KEY, json.encodeToString(serializer, next)).apply()
    }

    fun drain(context: Context = AndroidAppContext.context): List<FiredReminderLog> {
        val raw = prefs(context).getString(KEY, "[]").orEmpty()
        if (raw == "[]" || raw.isBlank()) return emptyList()
        prefs(context).edit().remove(KEY).apply()
        return runCatching {
            json.decodeFromString(serializer, raw)
        }.getOrElse { emptyList() }
    }
}

object ReminderNotifications {
    private const val CHANNEL_ID = "orbit_reminders"

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT < 26) return
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, "任务提醒", NotificationManager.IMPORTANCE_HIGH).apply {
                    description = "循迹任务的到期提醒"
                },
            )
        }
    }

    fun notify(context: Context, reminderId: Long, taskId: Long, title: String, body: String) {
        ensureChannel(context)
        if (Build.VERSION.SDK_INT >= 33 &&
            context.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val contentIntent = PendingIntent.getActivity(
            context,
            taskId.toInt(),
            Intent().setClassName(context.packageName, "cn.wait.orbit.cmp.MainActivity")
                .putExtra("task_id", taskId)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        fun actionIntent(action: String): PendingIntent = PendingIntent.getActivity(
            context,
            reminderId.toInt() * 10 + action.hashCode(),
            Intent().setClassName(context.packageName, "cn.wait.orbit.cmp.MainActivity")
                .putExtra("task_id", taskId)
                .putExtra("reminder_id", reminderId)
                .putExtra("notification_action", action)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_popup_reminder)
            .setContentTitle(title)
            .setContentText(body)
            .setAutoCancel(true)
            .setContentIntent(contentIntent)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .addAction(0, "完成", actionIntent("complete"))
            .addAction(0, "推迟 10 分钟", actionIntent("snooze10"))
            .addAction(0, "推迟 30 分钟", actionIntent("snooze30"))
            .addAction(0, "推迟 1 小时", actionIntent("snooze60"))
            .build()
        (context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
            .notify(reminderId.toInt(), notification)
    }
}

class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        // 进程可能由闹钟冷启动：必须先注入 Application context，
        // 否则 ReminderAlarmStore / ReminderPlatform 的 lateinit 会崩。
        if (!AndroidAppContext.isInitialized()) {
            AndroidAppContext.context = context.applicationContext
        }
        val reminderId = intent.getLongExtra("reminder_id", 0L)
        val taskId = intent.getLongExtra("task_id", 0L)
        val title = intent.getStringExtra("title") ?: "任务提醒"
        val body = intent.getStringExtra("body") ?: "提醒时间到"
        val intervalMs = intent.getLongExtra("interval_ms", 0L)
        ReminderNotifications.notify(context.applicationContext, reminderId, taskId, title, body)
        ReminderLogStore.append(context.applicationContext, taskId, title, System.currentTimeMillis())
        ReminderAlarmStore.remove(reminderId)
        // 持续提醒：应用被杀期间由接收器自行续排下一次（否则只响一次）。
        if (intervalMs > 0) {
            val next = System.currentTimeMillis() + ConstantInterval.normalize(intervalMs)
            ReminderPlatform.schedule(
                ReminderSchedule(reminderId, taskId, next, title, body, intervalMs),
            )
        }
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        // 开机、应用更新、部分 OEM 快速启动：都按同一套恢复逻辑重排闹钟。
        val action = intent.action
        if (action != Intent.ACTION_BOOT_COMPLETED &&
            action != Intent.ACTION_MY_PACKAGE_REPLACED &&
            action != "android.intent.action.QUICKBOOT_POWERON" &&
            action != "com.htc.intent.action.QUICKBOOT_POWERON"
        ) {
            return
        }
        if (!AndroidAppContext.isInitialized()) {
            AndroidAppContext.context = context.applicationContext
        }
        val now = System.currentTimeMillis()
        ReminderAlarmStore.all(context.applicationContext)
            .filter { it.atMillis > now }
            .forEach { ReminderPlatform.schedule(it) }
        runCatching { DigestPlatform.rescheduleFromPrefs(context.applicationContext) }
    }
}
