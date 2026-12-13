package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.flattenSubtasks
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

private class SubMem : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

class SubtaskTreeTest {

    @Test
    fun flattenBuildsDfsWithDepth() {
        val rows = flattenSubtasks(
            listOf(
                Subtask(1, "a", position = 0),
                Subtask(2, "b", position = 1),
                Subtask(3, "a-1", position = 0, parentId = 1),
                Subtask(4, "a-1-x", position = 0, parentId = 3),
                Subtask(5, "orphan", position = 2, parentId = 99),
            ),
        )
        assertEquals(listOf(1L, 3L, 4L, 2L, 5L), rows.map { it.subtask.id })
        assertEquals(listOf(0, 1, 2, 0, 0), rows.map { it.depth })
    }

    @Test
    fun promoteAndCascadeDelete() {
        val repo = OrbitRepository(SubMem())
        val taskId = repo.createTask(TaskDraft(title = "父任务"))
        repo.addSubtask(taskId, "A")
        val a = repo.task(taskId)!!.subtasks.first()
        repo.addSubtask(taskId, "A-1", parentId = a.id)
        val a1 = repo.task(taskId)!!.subtasks.first { it.parentId == a.id }

        val promoted = repo.promoteSubtask(taskId, a.id)
        assertNotNull(promoted)
        assertEquals("A", repo.task(promoted)?.title)
        assertNull(repo.task(taskId)?.subtasks?.firstOrNull { it.id == a.id })
        assertEquals(null, repo.task(taskId)?.subtasks?.firstOrNull { it.id == a1.id }?.parentId)

        repo.deleteSubtask(taskId, a1.id)
        assertEquals(0, repo.task(taskId)?.subtasks?.size)
    }
}
