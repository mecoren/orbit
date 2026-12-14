package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.DigestLogic
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlin.test.Test
import kotlin.test.assertEquals

/** 每日摘要正文口径（对齐 core digest_api::summary_body）。 */
class DigestLogicTest {
    private fun task(
        id: Long,
        due: Int? = null,
        status: TaskStatus = TaskStatus.PENDING,
        doneAt: Int? = null,
        deletedAt: Int? = null,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = "任务$id",
        status = status,
        doneAt = doneAt,
        dueDate = due,
        createdAt = 0,
        updatedAt = 0,
        deletedAt = deletedAt,
    )

    @Test
    fun emptyDayUsesRestMessage() {
        val today = 20_000
        assertEquals("今天没有待办，休息一下吧", DigestLogic.body(emptyList(), today))
        assertEquals("今天没有待办，休息一下吧", DigestLogic.body(listOf(task(1, due = today - 1, status = TaskStatus.DONE)), today))
    }

    @Test
    fun bodyCombinesDueOverdueAndDoneCounts() {
        val today = 20_000
        val tasks = listOf(
            task(1, due = today),
            task(2, due = today),
            task(3, due = today - 3),
            task(4, status = TaskStatus.DONE, doneAt = today),
            task(5, due = today + 1),
            task(6, due = today, deletedAt = today),
        )
        assertEquals("今日 2 项 · 逾期 1 项 · 已完成 1 项", DigestLogic.body(tasks, today))
        val counts = DigestLogic.counts(tasks, today)
        assertEquals(2, counts.dueToday)
        assertEquals(1, counts.overdue)
        assertEquals(1, counts.doneToday)
    }

    @Test
    fun overdueOnlyKeepsZeroToday() {
        val today = 20_000
        assertEquals("今日 0 项 · 逾期 2 项", DigestLogic.body(listOf(task(1, due = today - 1), task(2, due = today - 9)), today))
    }
}
