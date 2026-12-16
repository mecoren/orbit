@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package cn.wait.orbit.cmp.core.platform

import platform.Foundation.*
import platform.UserNotifications.*

/** iOS 每日摘要：UNCalendarNotificationTrigger 每日重复通知（标识 orbit-digest）。 */
actual object DigestPlatform {
    private const val ID = "orbit-digest"

    actual fun schedule(enabled: Boolean, hour: Int, minute: Int, body: String) {
        val center = UNUserNotificationCenter.currentNotificationCenter()
        center.removePendingNotificationRequestsWithIdentifiers(listOf(ID))
        if (!enabled) return
        center.requestAuthorizationWithOptions(
            UNAuthorizationOptionAlert or UNAuthorizationOptionSound,
        ) { _, _ -> }
        val content = UNMutableNotificationContent()
        content.setTitle("今日待办")
        content.setBody(body)
        content.setSound(UNNotificationSound.defaultSound)
        val comps = NSDateComponents()
        comps.hour = hour.toLong()
        comps.minute = minute.toLong()
        val trigger = UNCalendarNotificationTrigger.triggerWithDateMatchingComponents(comps, repeats = true)
        val request = UNNotificationRequest.requestWithIdentifier(
            identifier = ID,
            content = content,
            trigger = trigger,
        )
        center.addNotificationRequest(request, withCompletionHandler = null)
    }
}
