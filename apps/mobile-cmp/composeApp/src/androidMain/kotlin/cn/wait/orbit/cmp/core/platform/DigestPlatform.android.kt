package cn.wait.orbit.cmp.core.platform

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import cn.wait.orbit.cmp.data.AndroidAppContext
import java.util.Calendar

actual object DigestPlatform {
    private const val REQUEST_CODE = 90_001
    private const val CHANNEL_ID = "orbit_reminder"
    private const val NOTIFICATION_ID = 90_001

    private fun pendingIntent(hour: Int, minute: Int): PendingIntent {
        val intent = Intent(AndroidAppContext.context, DigestReceiver::class.java).apply {
            putExtra("hour", hour)
            putExtra("minute", minute)
        }
        return PendingIntent.getBroadcast(
            AndroidAppContext.context,
            REQUEST_CODE,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    actual fun schedule(enabled: Boolean, hour: Int, minute: Int) {
        if (!AndroidAppContext.isInitialized()) return
        digestPrefs().edit()
            .putBoolean("enabled", enabled)
            .putInt("hour", hour)
            .putInt("minute", minute)
            .apply()
        val manager = AndroidAppContext.context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val pi = pendingIntent(hour, minute)
        manager.cancel(pi)
        if (!enabled) {
            pi.cancel()
            return
        }
        val next = Calendar.getInstance().apply {
            set(Calendar.HOUR_OF_DAY, hour.coerceIn(0, 23))
            set(Calendar.MINUTE, minute.coerceIn(0, 59))
            set(Calendar.SECOND, 0)
            set(Calendar.MILLISECOND, 0)
            if (timeInMillis <= System.currentTimeMillis()) add(Calendar.DAY_OF_YEAR, 1)
        }
        manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.timeInMillis, pi)
    }

    private fun digestPrefs() = AndroidAppContext.context
        .getSharedPreferences("orbit_digest", Context.MODE_PRIVATE)

    /** 开机恢复：读上次保存的摘要配置重新排闹钟。 */
    fun rescheduleFromPrefs(context: Context) {
        AndroidAppContext.context = context.applicationContext
        val prefs = digestPrefs()
        schedule(prefs.getBoolean("enabled", false), prefs.getInt("hour", 9), prefs.getInt("minute", 0))
    }

    fun notifyAndReschedule(context: Context, hour: Int, minute: Int) {
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_ID, "任务提醒", NotificationManager.IMPORTANCE_DEFAULT),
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
            .setContentTitle("今日待办")
            .setContentText("打开循迹查看今天要完成的事")
            .setAutoCancel(true)
            .setContentIntent(contentIntent)
            .build()
        manager.notify(NOTIFICATION_ID, notification)
        // 播完立即排下一天（闹钟表不持久化摘要；应用启动时会重新校准）。
        AndroidAppContext.context = context.applicationContext
        schedule(true, hour, minute)
    }
}

class DigestReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val hour = intent.getIntExtra("hour", 9)
        val minute = intent.getIntExtra("minute", 0)
        DigestPlatform.notifyAndReschedule(context.applicationContext, hour, minute)
    }
}
