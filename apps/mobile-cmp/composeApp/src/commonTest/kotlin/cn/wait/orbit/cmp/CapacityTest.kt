package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.CapacityLevel
import cn.wait.orbit.cmp.data.capacityHint
import cn.wait.orbit.cmp.data.capacityLevel
import cn.wait.orbit.cmp.data.formatMinutesShort
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.todayLoadMinutes
import kotlin.test.Test
import kotlin.test.assertEquals

/** 今日容量：排程量口径 / 三档判定 / 文案（对齐 Flutter capacity.dart）。 */
class CapacityTest {

    private fun task(
        id: Long,
        dueDate: Int? = 100,
        duration: Int? = null,
        done: Boolean = false,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "t$id",
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        doneAt = if (done) dueDate else null,
        dueDate = dueDate,
        durationMinutes = duration,
        createdAt = 1,
        updatedAt = 1,
    )

    @Test
    fun loadOnlyCountsTodayOpenTasks() {
        val tasks = listOf(
            task(1, dueDate = 100, duration = 60),
            task(2, dueDate = 100, duration = 30, done = true),
            task(3, dueDate = 99, duration = 120), // 逾期不计
            task(4, dueDate = 101, duration = 45), // 明天不计
            task(5, dueDate = 100, duration = 0),
            task(6, dueDate = 100, duration = null),
        )
        assertEquals(60, todayLoadMinutes(tasks, todayEpochDay = 100))
    }

    @Test
    fun levelHasTightAndOverBoundaries() {
        assertEquals(CapacityLevel.UNKNOWN, capacityLevel(200, null))
        assertEquals(CapacityLevel.UNKNOWN, capacityLevel(200, 0))
        assertEquals(CapacityLevel.OK, capacityLevel(100, 480))
        assertEquals(CapacityLevel.TIGHT, capacityLevel(384, 480))
        assertEquals(CapacityLevel.OVER, capacityLevel(480, 480))
        assertEquals(CapacityLevel.OVER, capacityLevel(510, 480))
    }

    @Test
    fun hintMatchesFlutterWording() {
        assertEquals("今日已排 45m", capacityHint(45, null))
        assertEquals("今日已排 7h / 预算 8h", capacityHint(480 - 60, 480))
        assertEquals("今日已排 8h · 已排满", capacityHint(480, 480))
        assertEquals("今日已排 8h30m · 超出 30m", capacityHint(510, 480))
        assertEquals("8h30m", formatMinutesShort(510))
        assertEquals("45m", formatMinutesShort(45))
    }
}
