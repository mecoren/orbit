package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class LogMemStorage(initial: String? = null) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

private fun logRepo(): OrbitRepository =
    OrbitRepository(LogMemStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

/** 通知历史：本地轨迹有界、按类型筛选、清空，且不进云同步载荷。 */
class NotificationLogTest {

    @Test
    fun logIsBoundedAndFilterable() {
        val repo = logRepo()
        val taskId = repo.createTask(TaskDraft(title = "喝水"))
        repeat(OrbitRepository.NOTIFICATION_LOG_LIMIT + 7) { index ->
            repo.logNotification("reminder_due", taskId, "喝水", 1_000L + index)
        }
        assertEquals(OrbitRepository.NOTIFICATION_LOG_LIMIT, repo.notificationLogCount())
        assertEquals("喝水", repo.notificationLog(null, 5).first().taskTitle)
        assertEquals(1_000L + OrbitRepository.NOTIFICATION_LOG_LIMIT + 6, repo.notificationLog(null, 1).first().createdAt)

        repo.logNotification("snooze", taskId, "喝水", 9_000L)
        assertEquals(1, repo.notificationLog("snooze", 50).size)
        assertEquals(0, repo.notificationLog("complete", 50).size)
        assertEquals(OrbitRepository.NOTIFICATION_LOG_LIMIT, repo.notificationLogCount())

        assertEquals(repo.notificationLogCount(), repo.clearNotificationLog())
        assertEquals(0, repo.notificationLogCount())
    }

    @Test
    fun syncPayloadDropsLocalTraceButBackupKeepsIt() {
        val repo = logRepo()
        val taskId = repo.createTask(TaskDraft(title = "任务"))
        repo.logNotification("reminder_due", taskId, "任务", 1_234L)

        assertTrue(repo.exportJson().contains("notificationLog"))
        val syncJson = repo.exportSyncJson()
        assertFalse(syncJson.contains("reminder_due"), "同步载荷不应携带本地通知轨迹")

        val restored = logRepo()
        restored.importJson(repo.exportJson())
        assertEquals(1, restored.notificationLogCount())
    }
}
