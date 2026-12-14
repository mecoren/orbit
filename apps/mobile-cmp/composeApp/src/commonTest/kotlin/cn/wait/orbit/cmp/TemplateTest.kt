package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

private class TemplateStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 模板：备注/子任务字段、编辑落库与套用预填。 */
class TemplateTest {

    private fun repo() = OrbitRepository(TemplateStorage())

    @Test
    fun applyTemplatePrefillsNotesSubtasksAndOffset() {
        val repo = repo()
        val id = repo.createTemplate(
            TaskTemplate(
                id = 0,
                name = "周报",
                title = "写周报",
                priority = 2,
                dueOffsetDays = 1,
                notes = "汇总本周进展",
                subtaskTitles = listOf("收集数据", "写总结"),
            ),
        )
        val taskId = assertNotNull(repo.applyTemplate(id))
        val task = assertNotNull(repo.task(taskId))
        assertEquals("写周报", task.title)
        assertEquals("汇总本周进展", task.description)
        assertEquals(2, task.priority)
        assertEquals(todayLocal().toEpochDays().toInt() + 1, task.dueDate)
        assertEquals(listOf("收集数据", "写总结"), task.subtasks.map { it.title })
    }

    @Test
    fun updateTemplatePersistsEditedFields() {
        val repo = repo()
        val id = repo.createTemplate(TaskTemplate(id = 0, name = "旧", title = "旧标题"))
        repo.updateTemplate(id) {
            it.copy(
                name = "新",
                title = "新标题",
                notes = "编辑后的备注",
                dueOffsetDays = null,
                subtaskTitles = listOf("子项"),
            )
        }
        val saved = assertNotNull(repo.templates.firstOrNull { it.id == id })
        assertEquals("新", saved.name)
        assertEquals("编辑后的备注", saved.notes)
        assertEquals(null, saved.dueOffsetDays)
        val task = assertNotNull(repo.applyTemplate(id)?.let(repo::task))
        assertEquals("编辑后的备注", task.description)
        assertEquals(null, task.dueDate)
    }
}
