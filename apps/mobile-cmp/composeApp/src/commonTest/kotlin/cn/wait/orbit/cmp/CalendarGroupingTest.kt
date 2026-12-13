package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.groupTasksByDay
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 日历周/议程分桶：区间闭区间、空日不生成、桶内未完成优先按时刻。 */
class CalendarGroupingTest {

    private fun task(
        id: Long,
        due: Int? = null,
        time: Int? = null,
        done: Boolean = false,
        deleted: Boolean = false,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        dueDate = due,
        dueTime = time,
        updatedAt = 1,
        createdAt = 1,
        deletedAt = if (deleted) 1 else null,
    )

    @Test
    fun groupsOnlyRangeAndSortsInside() {
        val tasks = listOf(
            task(1, due = 10, time = 600),
            task(2, due = 10, time = 540),
            task(3, due = 10, time = 480, done = true),
            task(4, due = 12),
            task(5, due = 9),                       // 区间外
            task(6, due = null),                    // 无日期
            task(7, due = 11, deleted = true),      // 回收站
        )
        val groups = groupTasksByDay(tasks, start = 10, end = 12)
        assertEquals(listOf(10, 12), groups.map { it.day })
        assertEquals(listOf(2L, 1L, 3L), groups[0].tasks.map { it.id })
    }

    @Test
    fun emptyRangeYieldsNoGroups() {
        assertTrue(groupTasksByDay(listOf(task(1, due = 10)), start = 20, end = 30).isEmpty())
    }
}
