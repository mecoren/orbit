package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.timelineBlocksForDay
import kotlin.test.Test
import kotlin.test.assertEquals

/** 时间轴：start 优先、截止倒推、30 分钟兜底、夹零、车道与回收站过滤。 */
class CalendarTimelineTest {

    private fun task(
        id: Long,
        due: Int? = null,
        time: Int? = null,
        start: Int? = null,
        startTime: Int? = null,
        duration: Int? = null,
        deleted: Boolean = false,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = TaskStatus.PENDING,
        dueDate = due,
        dueTime = time,
        startDate = start,
        startTime = startTime,
        durationMinutes = duration,
        createdAt = 1,
        updatedAt = 1,
        deletedAt = if (deleted) 1 else null,
    )

    @Test
    fun startsAtDueMinusDuration() {
        val tasks = listOf(
            task(1, due = 10, time = 600, duration = 90),   // 10:00 截止，08:30 起
            task(2, due = 10, time = 540),                  // 无时长 → 30 分钟兜底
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
        assertEquals(510, blocks[2].startMinute)
        assertEquals(540, blocks[2].endMinute)
    }

    @Test
    fun explicitStartWinsAndOverlapsShareLanes() {
        val tasks = listOf(
            task(1, due = 10, time = 600, start = 10, startTime = 540, duration = 60),
            task(2, due = 10, time = 560, duration = 30),  // 08:50-09:20 与 1 重叠
            task(3, due = 10, time = 700, duration = 30),  // 11:10-11:40 不重叠
        )
        val blocks = timelineBlocksForDay(tasks, day = 10)
        assertEquals(listOf(2L, 1L, 3L), blocks.map { it.task.id })
        assertEquals(530, blocks[0].startMinute)
        assertEquals(2, blocks[0].laneCount)
        assertEquals(0, blocks[0].lane)
        assertEquals(540, blocks[1].startMinute)
        assertEquals(1, blocks[1].lane)
        assertEquals(0, blocks[2].lane)
        // startDate 非当天的块不渲染在当天
        val elsewhere = timelineBlocksForDay(
            listOf(task(4, start = 11, startTime = 600, duration = 60)),
            day = 10,
        )
        assertEquals(emptyList(), elsewhere)
    }
}
