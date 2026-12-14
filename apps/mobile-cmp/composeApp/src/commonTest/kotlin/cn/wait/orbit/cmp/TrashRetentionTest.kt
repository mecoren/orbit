package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals

private class TrashStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 回收站保留档：0=永久不清，正数按 TTL 清理。 */
class TrashRetentionTest {
    @Test
    fun permanentRetentionNeverPurges() {
        val repo = OrbitRepository(TrashStorage())
        val id = repo.createTask(TaskDraft(title = "旧任务"))
        repo.updateTask(id) { it.copy(deletedAt = todayLocal().toEpochDays().toInt() - 365) }
        repo.updateSettings { it.copy(trashRetentionDays = 0) }
        assertEquals(0, repo.purgeExpired())
        assertEquals(1, repo.trashTasks.size)
    }

    @Test
    fun ttlPurgesOnlyExpiredTasks() {
        val repo = OrbitRepository(TrashStorage())
        val old = repo.createTask(TaskDraft(title = "过期"))
        val fresh = repo.createTask(TaskDraft(title = "新删"))
        val today = todayLocal().toEpochDays().toInt()
        repo.updateTask(old) { it.copy(deletedAt = today - 40) }
        repo.updateTask(fresh) { it.copy(deletedAt = today - 2) }
        repo.updateSettings { it.copy(trashRetentionDays = 30) }
        assertEquals(1, repo.purgeExpired())
        assertEquals(listOf(fresh), repo.trashTasks.map { it.id })
    }
}
