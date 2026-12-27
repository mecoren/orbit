package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 保存筛选器绝对日期：区间左闭右开、created/done 下限、done 隐含已完成。 */
class SavedFilterDateTest {

    private fun task(
        id: Long,
        dueDate: Int? = null,
        createdAt: Int = 1,
        done: Boolean = false,
        doneAt: Int? = null,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        doneAt = doneAt,
        dueDate = dueDate,
        createdAt = createdAt,
        updatedAt = createdAt.toLong(),
    )

    @Test
    fun dueRangeIsHalfOpen() {
        val from = epochDayStartMillis(101)
        val until = epochDayStartMillis(103)
        val conditions = TaskFilterConditions(dueFromMs = from, dueUntilMs = until)

        assertFalse(TaskQuery.matchesConditions(task(1, dueDate = 100), conditions))
        assertTrue(TaskQuery.matchesConditions(task(2, dueDate = 101), conditions))
        assertTrue(TaskQuery.matchesConditions(task(3, dueDate = 102), conditions))
        assertFalse(TaskQuery.matchesConditions(task(4, dueDate = 103), conditions))
        assertFalse(TaskQuery.matchesConditions(task(5, dueDate = null), conditions))
    }

    @Test
    fun createdAndDoneLowerBounds() {
        val from = epochDayStartMillis(50)
        assertFalse(TaskQuery.matchesConditions(task(1, createdAt = 49), TaskFilterConditions(createdFromMs = from)))
        assertTrue(TaskQuery.matchesConditions(task(2, createdAt = 50), TaskFilterConditions(createdFromMs = from)))

        val done = TaskFilterConditions(doneFromMs = from)
        assertFalse(TaskQuery.matchesConditions(task(3, done = false, doneAt = null), done), "未完成恒不命中 done 维")
        assertFalse(TaskQuery.matchesConditions(task(4, done = true, doneAt = 49), done))
        assertTrue(TaskQuery.matchesConditions(task(5, done = true, doneAt = 50), done))
    }
}
