package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals

private class ResidualStorage : OrbitStorage {
    private var text: String = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String = text
    override fun write(text: String) { this.text = text }
}

/** 第十一轮登记残余的清零回归：搜索上限/开始时间排序/截止含时刻。 */
class ResidualParityTest {
    private fun task(
        id: Long,
        dueDate: Int? = null,
        dueTime: Int? = null,
        startDate: Int? = null,
        startTime: Int? = null,
        position: Int = 0,
    ) = Task(
        id = id,
        uuid = "r-$id",
        title = "任务$id",
        status = TaskStatus.PENDING,
        dueDate = dueDate,
        dueTime = dueTime,
        startDate = startDate,
        startTime = startTime,
        position = position,
        createdAt = id.toInt(),
        updatedAt = id.toLong(),
    )

    @Test
    fun searchCapsEachTypeAtTwentyLikeFlutter() {
        val repo = OrbitRepository(ResidualStorage())
        repeat(25) { index ->
            repo.createTask(cn.wait.orbit.cmp.data.model.TaskDraft(title = "关键词任务$index"))
        }
        assertEquals(20, repo.search("关键词").tasks.size)
    }

    @Test
    fun startDateSortPutsUndatedLastAndUsesStartTime() {
        val tasks = listOf(
            task(1, startDate = 100, startTime = 9 * 60),
            task(2, startDate = null),
            task(3, startDate = 100, startTime = 8 * 60),
            task(4, startDate = 90),
        )
        val spec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val sorted = TaskQuery.filter(
            tasks,
            spec,
            TaskListOptions(sortKey = SortKey.START_DATE, sortDirection = null),
            emptySet(),
        )
        assertEquals(listOf(4L, 3L, 1L, 2L), sorted.map { it.id })
    }

    @Test
    fun dueSortBreaksTiesByDueTimeAndHonorsDirection() {
        val tasks = listOf(
            task(1, dueDate = 100, dueTime = 18 * 60),
            task(2, dueDate = 100),
            task(3, dueDate = 100, dueTime = 9 * 60),
            task(4, dueDate = null),
        )
        val spec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val asc = TaskQuery.filter(tasks, spec, TaskListOptions(sortKey = SortKey.DUE, sortDirection = null), emptySet())
        assertEquals(listOf(2L, 3L, 1L, 4L), asc.map { it.id })
        val desc = TaskQuery.filter(
            tasks,
            spec,
            TaskListOptions(sortKey = SortKey.DUE, sortDirection = SortDirection.DESC),
            emptySet(),
        )
        // 无截止恒沉底，方向只翻主键。
        assertEquals(listOf(1L, 3L, 2L, 4L), desc.map { it.id })
    }
}
