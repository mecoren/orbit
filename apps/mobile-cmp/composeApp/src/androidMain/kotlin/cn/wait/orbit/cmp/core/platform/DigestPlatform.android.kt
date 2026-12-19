package cn.wait.orbit.cmp.core.platform

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import cn.wait.orbit.cmp.data.AndroidAppContext
import java.util.Calendar

private const val DIGEST_DEFAULT_BODY = "今天没有待办，休息一下吧"

actual object DigestPlatform {
    private const val REQUEST_CODE = 90_001
    private const val CHANNEL_ID = "todo_digest"
    private const val NOTIFICATION_ID = 90_001

    private fun pendingIntent(hour: Int, minute: Int, body: String): PendingIntent {
        val intent = Intent(AndroidAppContext.context, DigestReceiver::class.java).apply {
            putExtra("hour", hour)
            putExtra("minute", minute)
            putExtra("body", body)
        }
        return PendingIntent.getBroadcast(
            AndroidAppContext.context,
            REQUEST_CODE,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    actual fun schedule(enabled: Boolean, hour: Int, minute: Int, body: String) {
        if (!AndroidAppContext.isInitialized()) return
        val safeHour = hour.coerceIn(0, 23)
        val safeMinute = minute.coerceIn(0, 59)
        digestPrefs().edit()
            .putBoolean("enabled", enabled)
            .putInt("hour", safeHour)
            .putInt("minute", safeMinute)
            .putString("body", body)
            .apply()
        val manager = AndroidAppContext.context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val pi = pendingIntent(safeHour, safeMinute, body)
        manager.cancel(pi)
        // 对齐 Flutter：通知权限未授予时不排闹钟（下次进前台重新调用本函数校准）。
        val granted = NotificationManagerCompat.from(AndroidAppContext.context).areNotificationsEnabled()
        if (!enabled || !granted) {
            pi.cancel()
            return
        }
        val next = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, safeHour)
            set(Calendar.MINUTE, safeMinute)
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
            if (timeInMillis <= System.currentTimeMillis()) add(Calendar.DAY_OF_YEAR, 1)
        }
        // 对齐 Flutter：有 exact alarm 权限时用精确闹钟，否则回退允许待机延迟的普通闹钟。
        val exactAllowed = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || manager.canScheduleExactAlarms()
        if (exactAllowed) {
            manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.timeInMillis, pi)
        } else {
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.timeInMillis, pi)
        }
    }

    private fun digestPrefs() = AndroidAppContext.context
        .getSharedPreferences("orbit_digest", Context.MODE_PRIVATE)

    /** 开机恢复：读上次保存的摘要配置重新排闹钟。 */
    fun rescheduleFromPrefs(context: Context) {
        AndroidAppContext.context = context.applicationContext
        val prefs = digestPrefs()
        schedule(
            prefs.getBoolean("enabled", false),
            prefs.getInt("hour", 8),
            prefs.getInt("minute", 0),
            prefs.getString("body", DIGEST_DEFAULT_BODY) ?: DIGEST_DEFAULT_BODY,
        )
    }

    fun notifyAndReschedule(context: Context, hour: Int, minute: Int, body: String) {
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, "每日摘要", NotificationManager.IMPORTANCE_DEFAULT),
        )
        val contentIntent = PendingIntent.getActivity(
            context,
            REQUEST_CODE,
            Intent().setClassName(context.packageName, "cn.wait.orbit.cmp.MainActivity")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_popup_reminder)
            .setContentTitle("今日待办摘要")
            .setContentText(body.ifBlank { DIGEST_DEFAULT_BODY })
            .setAutoCancel(true)
            .setContentIntent(contentIntent)
            .build()
        manager.notify(NOTIFICATION_ID, notification)
        // 播完立即排下一天（正文沿用排程快照；应用启动/写数据时会重新校准）。
        AndroidAppContext.context = context.applicationContext
        schedule(true, hour, minute, body)
    }
}

class DigestReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val hour = intent.getIntExtra("hour", 8)
        val minute = intent.getIntExtra("minute", 0)
        val body = intent.getStringExtra("body") ?: DIGEST_DEFAULT_BODY
        DigestPlatform.notifyAndReschedule(context.applicationContext, hour, minute, body)
    }
}
