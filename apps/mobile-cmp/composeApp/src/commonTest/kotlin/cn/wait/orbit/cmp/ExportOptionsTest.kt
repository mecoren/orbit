package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class ExportStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 明文导出：包含/排除回收站条目两档，JSON 与 CSV 同步生效。 */
class ExportOptionsTest {
    @Test
    fun jsonAndCsvCanExcludeTrashedTasks() {
        val repo = OrbitRepository(ExportStorage())
        val alive = repo.createTask(TaskDraft(title = "保留任务"))
        val trashed = repo.createTask(TaskDraft(title = "回收站任务"))
        repo.softDelete(trashed)
        repo.addRelation(alive, trashed)

        val allJson = repo.exportJson(includeDeleted = true)
        assertTrue(allJson.contains("回收站任务"))
        assertTrue(allJson.contains("relation-"))
        val leanJson = repo.exportJson(includeDeleted = false)
        assertFalse(leanJson.contains("回收站任务"))
        assertFalse(leanJson.contains("relation-"))

        val allCsv = repo.exportCsv(includeDeleted = true)
        assertTrue(allCsv.contains("回收站任务"))
        val leanCsv = repo.exportCsv(includeDeleted = false)
        assertFalse(leanCsv.contains("回收站任务"))
        assertTrue(leanCsv.contains("保留任务"))
    }
}
