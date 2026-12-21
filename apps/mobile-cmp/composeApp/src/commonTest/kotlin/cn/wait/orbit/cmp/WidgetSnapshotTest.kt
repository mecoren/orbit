package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json

private class WidgetStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 小组件数据面：只取今日截止 + 逾期未完成，行数截断但计数保留。 */
class WidgetSnapshotTest {

    private val today = todayLocal().epochDay()

    @Test
    fun includesDueTodayAndOverdueOnly() {
        val repo = OrbitRepository(WidgetStorage())
        repo.createTask(TaskDraft(title = "逾期", dueDate = today - 2))
        repo.createTask(TaskDraft(title = "今天", dueDate = today))
        repo.createTask(TaskDraft(title = "明天", dueDate = today + 1))
        repo.createTask(TaskDraft(title = "无日期"))
        val doneId = repo.createTask(TaskDraft(title = "已完成", dueDate = today))
        repo.toggleDone(doneId)

        val snapshot = WidgetSnapshotBuilder.build(repo.activeTasks, today, now = 123L)
        assertEquals(2, snapshot.count)
        assertEquals(setOf("逾期", "今天"), snapshot.items.map { it.title }.toSet())
        assertEquals(123L, snapshot.updatedAt)
        assertTrue(snapshot.items.none { it.done })
    }

    @Test
    fun priorityFirstThenDue() {
        val repo = OrbitRepository(WidgetStorage())
        repo.createTask(TaskDraft(title = "今天低", dueDate = today, priority = 1))
        repo.createTask(TaskDraft(title = "今天高", dueDate = today, priority = 5))
        repo.createTask(TaskDraft(title = "昨天", dueDate = today - 1, priority = 0))

        val items = WidgetSnapshotBuilder.build(repo.activeTasks, today).items
        // 对齐 core widget_api：priority DESC, due_date ASC, id ASC。
        assertEquals(listOf("今天高", "今天低", "昨天"), items.map { it.title })
    }

    @Test
    fun capsRowsAtSevenButKeepsCount() {
        val repo = OrbitRepository(WidgetStorage())
        repeat(8) { repo.createTask(TaskDraft(title = "任务$it", dueDate = today)) }
        val snapshot = WidgetSnapshotBuilder.build(repo.activeTasks, today)
        assertEquals(8, snapshot.count)
        assertEquals(7, snapshot.items.size)
        assertEquals(7, WidgetSnapshotBuilder.LIMIT)
    }
}
