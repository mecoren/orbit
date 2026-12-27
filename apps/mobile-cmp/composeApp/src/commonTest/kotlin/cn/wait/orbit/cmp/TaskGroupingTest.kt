package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 列表分组：计划内四桶、已完成按完成日、计划内查询含逾期/今天。 */
class TaskGroupingTest {
    private var nextId = 1L
    private val today = LocalDate(2026, 9, 10)

    private fun task(
        due: Int? = null,
        doneAt: Int? = null,
        position: Int = 0,
        createdAt: Int = 0,
    ): Task {
        val id = nextId++
        return Task(
            id = id,
            uuid = "u$id",
            title = "任务 $id",
            status = if (doneAt != null) TaskStatus.DONE else TaskStatus.PENDING,
            dueDate = due,
            doneAt = doneAt,
            position = position,
            createdAt = createdAt,
            updatedAt = createdAt.toLong(),
        )
    }

    private fun day(y: Int, m: Int, d: Int): Int = LocalDate(y, m, d).epochDay()

    @Test
    fun plannedBucketsUseLocalDayBoundaries() {
        val todayDay = today.epochDay()
        val tasks = listOf(
            task(due = todayDay - 1),
            task(due = todayDay),
            task(due = todayDay + 1),
            task(due = todayDay + 2),
        )
        val groups = TaskGrouping.groupPlanned(tasks, todayDay)
        assertEquals(listOf("先前", "今天", "明天", "稍后"), groups.map { it.title })
        assertEquals(listOf(tasks[0].id), groups[0].tasks.map { it.id })
        assertEquals(listOf(tasks[1].id), groups[1].tasks.map { it.id })
        assertEquals(listOf(tasks[2].id), groups[2].tasks.map { it.id })
        assertEquals(listOf(tasks[3].id), groups[3].tasks.map { it.id })
    }

    @Test
    fun plannedOmitsEmptyBucketsAndSortsWithinGroup() {
        val todayDay = today.epochDay()
        val later = task(due = todayDay + 5, position = 2)
        val earlierA = task(due = todayDay + 3, position = 9)
        val earlierB = task(due = todayDay + 3, position = 1)
        val groups = TaskGrouping.groupPlanned(listOf(later, earlierA, earlierB), todayDay)
        assertEquals(listOf("稍后"), groups.map { it.title })
        assertEquals(listOf(earlierB.id, earlierA.id, later.id), groups.single().tasks.map { it.id })
    }

    @Test
    fun doneGroupsSortByDayDescendingAndLabelToday() {
        val todayDay = today.epochDay()
        val doneToday = task(doneAt = todayDay)
        val doneYesterday = task(doneAt = todayDay - 1)
        val doneOld = task(doneAt = day(2026, 8, 3))
        val groups = TaskGrouping.groupDoneByDay(listOf(doneOld, doneYesterday, doneToday), today)
        assertEquals(listOf("今天", "9月9日 周三", "8月3日 周一"), groups.map { it.title })
        assertEquals(listOf(doneToday.id), groups[0].tasks.map { it.id })
    }

    @Test
    fun doneGroupsFallBackToCreatedAt() {
        val todayDay = today.epochDay()
        val legacy = task(doneAt = null, createdAt = todayDay).copy(status = TaskStatus.DONE)
        val groups = TaskGrouping.groupDoneByDay(listOf(legacy), today)
        assertEquals("今天", groups.single().title)
        assertEquals(listOf(legacy.id), groups.single().tasks.map { it.id })
    }

    @Test
    fun upcomingQueryIncludesOverdueAndToday() {
        val todayDay = today.epochDay()
        val overdue = task(due = todayDay - 2)
        val dueToday = task(due = todayDay)
        val future = task(due = todayDay + 4)
        val noDate = task()
        val done = task(due = todayDay).copy(status = TaskStatus.DONE)
        val filtered = TaskQuery.filter(
            listOf(overdue, dueToday, future, noDate, done),
            TaskListSpec(title = "计划内", quickView = QuickView.UPCOMING),
            TaskListOptions(),
            emptySet(),
        )
        assertEquals(3, filtered.size)
        assertTrue(filtered.any { it.id == overdue.id })
        assertTrue(filtered.any { it.id == dueToday.id })
        assertTrue(filtered.none { it.id == noDate.id })
    }
}
