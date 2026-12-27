package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class ConflictStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

private fun conflictRepo(): OrbitRepository = OrbitRepository(ConflictStorage())

/** 同步冲突：真并发留档、恢复败方、忽略/清空、去重与同步载荷剥离。 */
class SyncConflictTest {

    private val today = todayLocal().epochDay()

    private fun dayMs(day: Int): Long = epochDayStartMillis(day)

    @Test
    fun trueConcurrentEditRecordsConflictAndRestoreWinsLoser() {
        val local = conflictRepo()
        val taskId = local.createTask(TaskDraft(title = "本地标题"))
        val uuid = local.task(taskId)!!.uuid
        // 本地在上次同步后改过（today-2）；远端也改过（today-1）。
        local.restore(
            local.data.copy(
                tasks = local.data.tasks.map { if (it.id == taskId) it.copy(updatedAt = dayMs(today - 2)) else it },
            ),
        )
        val remote = local.data.copy(
            tasks = local.data.tasks.map {
                if (it.id == taskId) it.copy(title = "远端标题", updatedAt = dayMs(today - 1)) else it
            },
        )
        local.mergeFromRemote(remote, baselineMs = dayMs(today - 5))

        assertEquals("远端标题", local.task(taskId)?.title, "较新 updatedAt 应胜出")
        assertEquals(1, local.countConflicts("unresolved"))
        val conflict = local.listConflicts("unresolved", 10).first()
        assertEquals("task", conflict.tableName)
        assertEquals(uuid, conflict.recordUuid)
        assertEquals("local", conflict.loserSide, "本地是被覆盖方")
        assertTrue(conflict.loserPayload.contains("本地标题"))

        // 重复合并同一远端不应重复留档。
        local.mergeFromRemote(remote, baselineMs = dayMs(today - 5))
        assertEquals(1, local.countConflicts("unresolved"))

        assertTrue(local.restoreConflict(conflict.id))
        assertEquals("本地标题", local.task(taskId)?.title)
        assertEquals(today, epochDayOfMillis(local.task(taskId)!!.updatedAt))
        assertEquals(0, local.countConflicts("unresolved"))
        assertEquals(1, local.countConflicts("restored"))
    }

    @Test
    fun onlyOneSideChangedSinceBaselineDoesNotRecord() {
        val local = conflictRepo()
        val taskId = local.createTask(TaskDraft(title = "旧"))
        local.restore(
            local.data.copy(
                tasks = local.data.tasks.map { if (it.id == taskId) it.copy(updatedAt = dayMs(today - 10)) else it },
            ),
        )
        val remote = local.data.copy(
            tasks = local.data.tasks.map { it.copy(title = "远端新", updatedAt = dayMs(today - 1)) },
        )
        local.mergeFromRemote(remote, baselineMs = dayMs(today - 5))
        assertEquals("远端新", local.task(taskId)?.title)
        assertEquals(0, local.countConflicts("unresolved"), "本地未在上次同步后修改，不算真并发")
    }

    @Test
    fun projectConflictCanBeRestoredAndDismissed() {
        val local = conflictRepo()
        val projectId = local.createProject("本地项目", "#111111")
        local.restore(
            local.data.copy(
                projects = local.data.projects.map { it.copy(updatedAt = dayMs(today - 2)) },
            ),
        )
        val remote = local.data.copy(
            projects = local.data.projects.map { it.copy(title = "远端项目", updatedAt = dayMs(today - 1)) },
        )
        local.mergeFromRemote(remote, baselineMs = dayMs(today - 5))
        val conflict = assertNotNull(
            local.listConflicts("unresolved", 10).firstOrNull { it.tableName == "project" },
        )
        assertEquals("远端项目", local.project(projectId)?.title)

        assertTrue(local.restoreConflict(conflict.id))
        assertEquals("本地项目", local.project(projectId)?.title)

        // 再制造一条并忽略。
        local.restore(
            local.data.copy(
                projects = local.data.projects.map { it.copy(updatedAt = dayMs(today - 2)) },
            ),
        )
        local.mergeFromRemote(
            local.data.copy(projects = local.data.projects.map { it.copy(title = "远端2", updatedAt = dayMs(today - 1)) }),
            baselineMs = dayMs(today - 5),
        )
        val second = local.listConflicts("unresolved", 10).first()
        assertTrue(local.dismissConflict(second.id))
        assertEquals(1, local.countConflicts("dismissed"))
        assertFalse(local.restoreConflict(second.id), "已忽略的记录不能再恢复")
    }

    @Test
    fun syncPayloadStripsConflictArchive() {
        val local = conflictRepo()
        val taskId = local.createTask(TaskDraft(title = "x"))
        local.restore(
            local.data.copy(tasks = local.data.tasks.map { it.copy(updatedAt = dayMs(today - 2)) }),
        )
        local.mergeFromRemote(
            local.data.copy(tasks = local.data.tasks.map { it.copy(title = "y", updatedAt = dayMs(today - 1)) }),
            baselineMs = dayMs(today - 5),
        )
        assertEquals(1, local.countConflicts(null))

        val payload = Json.parseToJsonElement(local.exportSyncJson()).jsonObject
        assertEquals(0, payload["syncConflicts"]?.jsonArray?.size)
        assertEquals(0, payload["notificationLog"]?.jsonArray?.size)
        assertTrue(local.exportJson().contains("syncConflicts"), "本地备份仍保留冲突留档")
        assertNotNull(local.task(taskId))
    }
}
