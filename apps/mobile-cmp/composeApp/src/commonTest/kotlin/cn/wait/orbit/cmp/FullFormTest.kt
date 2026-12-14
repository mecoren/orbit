package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class FormStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 完整表单：状态与自定义时长可随创建落库。 */
class FullFormTest {
    @Test
    fun createWithStatusAndCustomDuration() {
        val repo = OrbitRepository(FormStorage())
        val doing = repo.createTask(
            TaskDraft(title = "进行中任务", status = TaskStatus.DOING, durationMinutes = 45),
        )
        assertEquals(TaskStatus.DOING, repo.task(doing)!!.status)
        assertEquals(45, repo.task(doing)!!.durationMinutes)

        val done = repo.createTask(
            TaskDraft(title = "已完成任务", status = TaskStatus.DONE, durationMinutes = 90),
        )
        val doneTask = repo.task(done)!!
        assertTrue(doneTask.done)
        assertNotNull(doneTask.doneAt)
        assertEquals(90, doneTask.durationMinutes)
    }
}
