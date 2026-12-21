package cn.wait.orbit.cmp.core.platform

import java.awt.Color
import java.awt.Graphics2D
import java.awt.RenderingHints
import java.awt.SystemTray
import java.awt.TrayIcon
import java.awt.image.BufferedImage

actual object ReminderPlatform {
    private var tray: TrayIcon? = null

    actual val showsSystemNotifications: Boolean = false
    actual fun schedule(item: ReminderSchedule) = Unit
    actual fun cancel(reminderId: Long) = Unit
    actual fun rescheduleAll(items: List<ReminderSchedule>) = Unit
    actual fun consumeFiredLogs(): List<FiredReminderLog> = emptyList()
    actual fun consumePendingActions(): List<PendingReminderAction> = emptyList()
    actual fun cancelAll() = Unit

    /** 桌面无后台闹钟：到期提醒由前台轮询触发，优先走系统托盘气泡，无托盘环境回落轻提示。 */
    actual fun notifyNow(title: String, body: String) {
        runCatching {
            if (!SystemTray.isSupported()) return
            val icon =
                tray ?: run {
                    val image = BufferedImage(16, 16, BufferedImage.TYPE_INT_ARGB)
                    val g: Graphics2D = image.createGraphics()
                    try {
                        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                        g.color = Color(0x34, 0x82, 0xFF)
                        g.fillOval(1, 1, 14, 14)
                        g.color = Color.WHITE
                        g.fillOval(6, 6, 4, 4)
                    } finally {
                        g.dispose()
                    }
                    TrayIcon(image, "循迹 Orbit").also {
                        it.isImageAutoSize = true
                        SystemTray.getSystemTray().add(it)
                        tray = it
                    }
                }
            icon.displayMessage(title, body, TrayIcon.MessageType.INFO)
        }
    }
}
