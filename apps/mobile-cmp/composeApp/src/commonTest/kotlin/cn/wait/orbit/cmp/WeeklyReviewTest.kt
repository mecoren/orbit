package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.collectWeeklyReview
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlin.test.Test
import kotlin.test.assertEquals

/** 周回顾归集：逾期边界/无日期/停滞阈值/组间重叠。 */
class WeeklyReviewTest {

    private fun task(
        id: Long,
        dueDate: Int? = null,
        updatedAt: Long = epochDayStartMillis(100),
        done: Boolean = false,
        deleted: Boolean = false,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        dueDate = dueDate,
        updatedAt = updatedAt,
        createdAt = 1,
        deletedAt = if (deleted) 1 else null,
    )

    @Test
    fun bucketsUseTodayBoundaryAndSevenDayStall() {
        val today = 100
        val tasks = listOf(
            task(1, dueDate = 99),                    // 逾期
            task(2, dueDate = 100),                   // 今天到期：不算逾期
            task(3, dueDate = null),                  // 无日期
            task(4, updatedAt = epochDayStartMillis(92)),                  // 停滞（< 100-7）
            task(5, updatedAt = epochDayStartMillis(94)),                  // 未停滞（= today-6）
            task(6, dueDate = 99, done = true),       // 已完成不收
            task(7, dueDate = 99, deleted = true),    // 回收站不收
        )
        val buckets = collectWeeklyReview(tasks, today)
        assertEquals(listOf(1L), buckets.overdue.map { it.id })
        assertEquals(listOf(3L, 4L, 5L), buckets.undated.map { it.id })
        assertEquals(listOf(4L), buckets.stalled.map { it.id })
    }

    @Test
    fun overlapIsAllowedAndEmptyIsDetected() {
        val tasks = listOf(task(1, dueDate = 1, updatedAt = epochDayStartMillis(1)))
        val buckets = collectWeeklyReview(tasks, todayEpochDay = 100)
        assertEquals(listOf(1L), buckets.overdue.map { it.id })
        assertEquals(listOf(1L), buckets.stalled.map { it.id })

        assertEquals(true, collectWeeklyReview(emptyList(), 100).isEmpty)
    }
}
