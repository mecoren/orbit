package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.NotificationLogEntry
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.SyncHistoryEntry
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class MaintStorage(
    var text: String?,
    var failWrites: Boolean = false,
) : OrbitStorage {
    var writes = 0
    override fun read(): String? = text
    override fun write(text: String) {
        if (failWrites) error("disk full")
        writes++
        this.text = text
    }
}

/** 本机存储维护（设置页「数据库维护」）：只裁剪本地留档并重写快照，不动业务数据。 */
class MaintenanceTest {
    private fun bloated(): OrbitData {
        val base = SeedData.build()
        return base.copy(
            notificationLog = (1..600).map { NotificationLogEntry(it.toLong(), "due", 1L, "通知$it", it.toLong()) },
            syncConflicts = (1..510).map {
                SyncConflict(
                    id = it.toLong(),
                    tableName = "todo_tasks",
                    recordUuid = "u$it",
                    recordTitle = "t$it",
                    decision = "lww",
                    loserSide = "local",
                    winnerSide = "remote",
                    loserPayload = "{}",
                    winnerPayload = "{}",
                    loserUpdatedAt = it.toLong(),
                    winnerUpdatedAt = (it + 1).toLong(),
                    createdAt = it.toLong(),
                )
            },
            settings = base.settings.copy(
                syncHistory = (1..25).map { SyncHistoryEntry(at = it.toLong(), mode = "sync", protocol = "webdav", ok = true, message = "ok") },
            ),
        )
    }

    @Test
    fun trimsLocalLogsAndKeepsBusinessData() {
        val storage = MaintStorage(Json.encodeToString(OrbitData.serializer(), bloated()))
        val repo = OrbitRepository(storage)
        val tasksBefore = repo.data.tasks
        val projectsBefore = repo.data.projects
        val settingsBefore = repo.data.settings.copy(syncHistory = emptyList())

        val result = repo.maintainStorage()

        assertEquals(100, result.notificationRowsPruned)
        assertEquals(5, result.syncHistoryRowsPruned)
        assertEquals(10, result.conflictRowsPruned)
        assertEquals(115, result.prunedRows)
        assertTrue(result.persisted, "维护应成功落盘：${result.error}")
        assertTrue(result.bytesAfter < result.bytesBefore, "裁剪留档后明文字节应缩小")
        assertEquals(tasksBefore, repo.data.tasks)
        assertEquals(projectsBefore, repo.data.projects)
        assertEquals(settingsBefore, repo.data.settings.copy(syncHistory = emptyList()))
        assertEquals(OrbitRepository.NOTIFICATION_LOG_LIMIT, repo.data.notificationLog.size)
        assertEquals(20, repo.data.settings.syncHistory.size)
        assertEquals(OrbitRepository.CONFLICT_LIMIT, repo.data.syncConflicts.size)
        assertEquals(1, storage.writes)
    }

    @Test
    fun secondRunIsIdempotentAndStillRewritesSnapshot() {
        val storage = MaintStorage(Json.encodeToString(OrbitData.serializer(), bloated()))
        val repo = OrbitRepository(storage)
        repo.maintainStorage()
        val writesAfterFirst = storage.writes

        val second = repo.maintainStorage()

        assertEquals(0, second.prunedRows)
        assertEquals(0, second.reclaimedBytes)
        assertTrue(second.persisted)
        assertEquals(writesAfterFirst + 1, storage.writes, "无裁剪时也应重写一次规范快照")
    }

    @Test
    fun writeFailureIsReportedWithoutCrashing() {
        val storage = MaintStorage(Json.encodeToString(OrbitData.serializer(), bloated()), failWrites = true)
        val repo = OrbitRepository(storage)
        val result = repo.maintainStorage()
        assertTrue(!result.persisted)
        assertNotNull(result.error)
        assertEquals(100, result.notificationRowsPruned)
        assertEquals(OrbitRepository.NOTIFICATION_LOG_LIMIT, repo.data.notificationLog.size)
    }
}
