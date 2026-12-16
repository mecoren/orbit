package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.holidayUpdateScopeYears
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class DevSeedStorage(initial: String?) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十三轮：测试数据生成/清除、节假日更新范围、模板「不预填」语义。 */
class DevSeedAndHolidayTest {

    private fun repo(): Pair<OrbitRepository, DevSeedStorage> {
        val storage = DevSeedStorage(Json.encodeToString(OrbitData.serializer(), SeedData.build()))
        return OrbitRepository(storage) to storage
    }

    @Test
    fun devSeedIsIdempotentAndClearKeepsManualRows() {
        val (repo, storage) = repo()
        val manualTasks = repo.data.tasks.map { it.title }.toSet()
        val manualCount = repo.data.tasks.size

        val first = repo.devSeedDemoData(300)
        assertEquals(3, first.created.projects)
        assertEquals(8, first.created.labels)
        assertEquals(300, first.created.tasks)
        assertTrue(first.created.subtasks > 0)
        assertTrue(first.created.reminders > 0)
        assertTrue(first.created.comments > 0)
        assertTrue(first.created.taskLabels > 0)
        assertEquals(15, first.created.taskRelations)
        assertEquals(0, first.cleared.total)
        val seededTasks = repo.data.tasks.filter { it.uuid.startsWith("dev-seed-") }
        assertEquals(300, seededTasks.size)
        assertTrue(seededTasks.all { it.title.startsWith("【示例】") })
        assertEquals(manualCount + 300, repo.data.tasks.size)
        assertTrue(manualTasks.all { title -> repo.data.tasks.any { it.title == title } })
        assertTrue(storage.text.orEmpty().contains("dev-seed-task-0"))

        // 再生成会先清掉上一批（幂等，不叠数据）
        val second = repo.devSeedDemoData(50)
        assertEquals(300, second.cleared.tasks)
        assertEquals(50, second.created.tasks)
        assertEquals(manualCount + 50, repo.data.tasks.size)

        val cleared = repo.devSeedClear()
        assertEquals(50, cleared.removed.tasks)
        assertEquals(3, cleared.removed.projects)
        assertEquals(8, cleared.removed.labels)
        assertEquals(manualCount, repo.data.tasks.size)
        assertTrue(repo.data.tasks.none { it.uuid.startsWith("dev-seed-") })
        assertTrue(manualTasks.all { title -> repo.data.tasks.any { it.title == title } })
        assertTrue(!storage.text.orEmpty().contains("dev-seed-"))

        // 再清一次为空操作
        assertEquals(0, repo.devSeedClear().removed.total)
    }

    @Test
    fun holidayUpdateScopeIncludesNextYearOnlyInDecember() {
        assertEquals(listOf(2026), holidayUpdateScopeYears(2026, 11))
        assertEquals(listOf(2026, 2027), holidayUpdateScopeYears(2026, 12))
    }

    @Test
    fun templatePriorityNullMeansNotPrefilled() {
        val (repo, _) = repo()
        val id = repo.createTemplate(
            TaskTemplate(
                id = 0,
                name = "无预填优先级模板",
                title = "示例任务",
                priority = null,
                dueOffsetDays = 3,
                notes = "备注",
                subtaskTitles = listOf("子任务A"),
            ),
        )
        val template = repo.templates.firstOrNull { it.id == id }
        assertNotNull(template)
        assertEquals(null, template.priority)
        assertEquals(3, template.dueOffsetDays)
        // 序列化往返保留「不预填」（null）
        val restored = Json.decodeFromString(TaskTemplate.serializer(), Json.encodeToString(TaskTemplate.serializer(), template))
        assertEquals(null, restored.priority)
        // 直接套用模板：优先级回落默认 0（无），不写脏值
        val taskId = repo.applyTemplate(id)
        assertNotNull(taskId)
        assertEquals(0, repo.task(taskId)!!.priority)
    }
}
