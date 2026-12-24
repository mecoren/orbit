package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.NavIntent
import cn.wait.orbit.cmp.navigation.PendingNavigation
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** 通知/快捷方式入口的意图通道：写入即可观察、消费后归零。 */
class NavIntentTest {

    @AfterTest
    fun clean() {
        PendingNavigation.consume()
        PendingShortcuts.consume()
    }

    @Test
    fun openTaskIntentIsObservableAndConsumed() {
        assertNull(PendingNavigation.intents.value)
        PendingNavigation.emit(NavIntent.OpenTask(42))
        assertEquals(NavIntent.OpenTask(42), PendingNavigation.intents.value)
        PendingNavigation.consume()
        assertNull(PendingNavigation.intents.value)
    }

    @Test
    fun shortcutAndShareIntentsRoundTrip() {
        PendingNavigation.emit(NavIntent.Shortcut("search"))
        assertEquals(NavIntent.Shortcut("search"), PendingNavigation.intents.value)
        PendingNavigation.emit(NavIntent.ShareText("分享一段文字"))
        assertEquals(NavIntent.ShareText("分享一段文字"), PendingNavigation.intents.value)
        PendingNavigation.emit(NavIntent.ShareImage("a.png", "image/png", "QUJD"))
        assertEquals(
            NavIntent.ShareImage("a.png", "image/png", "QUJD"),
            PendingNavigation.intents.value,
        )
    }

    @Test
    fun reminderActionCarriesReminderId() {
        PendingNavigation.emit(NavIntent.ReminderAction(7, "snooze", 9))
        val value = PendingNavigation.intents.value as NavIntent.ReminderAction
        assertEquals(7, value.taskId)
        assertEquals("snooze", value.action)
        assertEquals(9, value.reminderId)
    }

    @Test
    fun desktopShortcutEventsRoundTripAndConsume() {
        assertNull(PendingShortcuts.events.value)
        PendingShortcuts.emit(AppShortcut.SEARCH)
        assertEquals(AppShortcut.SEARCH, PendingShortcuts.events.value)
        PendingShortcuts.consume()
        assertNull(PendingShortcuts.events.value)
        PendingShortcuts.emit(AppShortcut.NEW_TASK)
        assertEquals(AppShortcut.NEW_TASK, PendingShortcuts.events.value)
    }
}
