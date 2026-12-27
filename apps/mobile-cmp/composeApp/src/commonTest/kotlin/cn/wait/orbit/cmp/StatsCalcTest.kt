package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 统计聚合：历史最长连续、完成/未完成双段分布、可选年份。 */
class StatsBreakdownTest {
    private var nextId = 1L

    private fun task(
        day: Int? = null,
        done: Boolean = false,
        projectId: Long? = null,
        priority: Int = 0,
    ): Task {
        val id = nextId++
        return Task(
            id = id,
            uuid = "u$id",
            title = "任务 $id",
            projectId = projectId,
            priority = priority,
            status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
            doneAt = day,
            createdAt = day ?: 0,
            updatedAt = (day ?: 0).toLong(),
        )
    }

    private fun day(y: Int, m: Int, d: Int): Int = LocalDate(y, m, d).epochDay()

    @Test
    fun bestStreakAndTodayFlag() {
        val today = LocalDate(2026, 9, 10)
        val todayDay = today.epochDay()
        val tasks = listOf(
            task(todayDay - 3, done = true),
            task(todayDay - 2, done = true),
            task(todayDay - 1, done = true),
            task(todayDay, done = true),
            task(todayDay - 10, done = true),
            task(null, done = false),
        )
        val stats = StatsCalc.aggregate(tasks, emptyList(), 2026, today)
        assertEquals(4, stats.streak)
        assertEquals(4, stats.bestStreak)
        assertTrue(stats.doneToday)
        assertEquals(1, stats.pending)
        assertEquals(6, stats.total)
    }

    @Test
    fun bestStreakKeepsHistoricalRunWhenCurrentBroken() {
        val today = LocalDate(2026, 9, 10)
        val todayDay = today.epochDay()
        val tasks = listOf(
            task(todayDay - 20, done = true),
            task(todayDay - 19, done = true),
            task(todayDay - 18, done = true),
            task(todayDay - 2, done = true),
        )
        val stats = StatsCalc.aggregate(tasks, emptyList(), 2026, today)
        assertEquals(0, stats.streak)
        assertEquals(3, stats.bestStreak)
        assertTrue(!stats.doneToday)
    }

    @Test
    fun distributionsIncludeDoneAndPendingSegments() {
        val today = LocalDate(2026, 9, 10)
        val day = today.epochDay()
        val project = Project(id = 1, uuid = "p1", title = "工作", hexColor = "#3B82F6")
        val tasks = listOf(
            task(day, done = true, projectId = 1, priority = 3),
            task(day, done = true, projectId = 1, priority = 3),
            task(null, done = false, projectId = 1, priority = 3),
            task(null, done = false, projectId = null, priority = 1),
        )
        val stats = StatsCalc.aggregate(tasks, listOf(project), 2026, today)
        val work = stats.projectDist.single { it.label == "工作" }
        assertEquals(2, work.done)
        assertEquals(1, work.value)
        val p3 = stats.priorityDist.single { it.label == "高" }
        assertEquals(2, p3.done)
        assertEquals(1, p3.value)
        assertEquals(4, stats.total)
    }

    @Test
    fun availableYearsCoverDoneYearsAndCurrent() {
        val today = LocalDate(2026, 9, 10)
        val tasks = listOf(
            task(day(2023, 5, 1), done = true),
            task(day(2025, 5, 1), done = true),
        )
        val stats = StatsCalc.aggregate(tasks, emptyList(), 2025, today)
        assertEquals(listOf(2023, 2025, 2026), stats.availableYears)
    }
}
