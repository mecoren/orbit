package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.timelineBlocksForDay
import kotlin.test.Test
import kotlin.test.assertEquals

/** 时间轴：按截止时刻倒推起点、夹零、过滤无时刻/回收站。 */
class CalendarTimelineTest {

    private fun task(
        id: Long,
        due: Int? = null,
        time: Int? = null,
        duration: Int? = null,
        deleted: Boolean = false,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = TaskStatus.PENDING,
        dueDate = due,
        dueTime = time,
        durationMinutes = duration,
        createdAt = 1,
        updatedAt = 1,
        deletedAt = if (deleted) 1 else null,
    )

    @Test
    fun startsAtDueMinusDuration() {
        val tasks = listOf(
            task(1, due = 10, time = 600, duration = 90),   // 10:00 截止，08:30 起
            task(2, due = 10, time = 540),                  // 无时长 → 起点=截止
            task(3, due = 10, time = 60, duration = 120),   // 跨零夹到 0
            task(4, due = 10, time = null),                 // 无时刻不收
            task(5, due = 11, time = 600),                  // 非当天
            task(6, due = 10, time = 600, deleted = true),  // 回收站不收
        )
        val blocks = timelineBlocksForDay(tasks, day = 10)
        assertEquals(listOf(3L, 1L, 2L), blocks.map { it.task.id })
        assertEquals(0, blocks[0].startMinute)
        assertEquals(60, blocks[0].endMinute)
        assertEquals(510, blocks[1].startMinute)
        assertEquals(600, blocks[1].endMinute)
        assertEquals(540, blocks[2].startMinute)
        assertEquals(540, blocks[2].endMinute)
    }
}
