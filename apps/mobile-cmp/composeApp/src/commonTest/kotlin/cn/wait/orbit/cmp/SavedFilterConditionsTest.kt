package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Attachment
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 保存筛选器新条件维度：逾期/优先级下限/未完成子任务/天内截止边界/列表保存映射。 */
class SavedFilterConditionsTest {

    private fun task(
        id: Long,
        dueDate: Int? = null,
        priority: Int = 0,
        done: Boolean = false,
        favorite: Boolean = false,
        myDayDate: Int? = null,
        labelIds: List<Long> = emptyList(),
        subtasks: List<Subtask> = emptyList(),
        projectId: Long? = null,
    ) = Task(
        id = id,
        uuid = "s-$id",
        title = "t$id",
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        priority = priority,
        dueDate = dueDate,
        favorite = favorite,
        myDayDate = myDayDate,
        labelIds = labelIds,
        subtasks = subtasks,
        projectId = projectId,
        createdAt = 1,
        updatedAt = 1,
    )

    @Test
    fun dueWithinDaysIsHalfOpenAndExcludesOverdue() {
        val today = 500
        val c = TaskFilterConditions(dueWithinDays = 7)
        assertFalse(TaskQuery.matchesConditions(task(1, dueDate = today - 1), c, today))
        assertTrue(TaskQuery.matchesConditions(task(2, dueDate = today), c, today))
        assertTrue(TaskQuery.matchesConditions(task(3, dueDate = today + 6), c, today))
        assertFalse(TaskQuery.matchesConditions(task(4, dueDate = today + 7), c, today))
        assertFalse(TaskQuery.matchesConditions(task(5, dueDate = null), c, today))
    }

    @Test
    fun dueOverdueMatchesOnlyUndonePastDue() {
        val today = 500
        val c = TaskFilterConditions(dueOverdue = true)
        assertTrue(TaskQuery.matchesConditions(task(1, dueDate = today - 1), c, today))
        assertFalse(TaskQuery.matchesConditions(task(2, dueDate = today), c, today))
        assertFalse(TaskQuery.matchesConditions(task(3, dueDate = today - 1, done = true), c, today))
        assertFalse(TaskQuery.matchesConditions(task(4, dueDate = null), c, today))
    }

    @Test
    fun priorityMinIsInclusiveLowerBound() {
        val c = TaskFilterConditions(priorityMin = 3)
        assertFalse(TaskQuery.matchesConditions(task(1, priority = 2), c, 500))
        assertTrue(TaskQuery.matchesConditions(task(2, priority = 3), c, 500))
        assertTrue(TaskQuery.matchesConditions(task(3, priority = 5), c, 500))
        assertTrue(TaskQuery.matchesConditions(task(4, priority = 0), TaskFilterConditions(), 500))
    }

    @Test
    fun openSubtaskTriStateFilters() {
        val open = task(1, subtasks = listOf(Subtask(1, "a", done = false), Subtask(2, "b", done = true)))
        val closed = task(2, subtasks = listOf(Subtask(3, "c", done = true)))
        val none = task(3)
        val onlyOpen = TaskFilterConditions(hasOpenSubtask = true)
        val onlyNone = TaskFilterConditions(hasOpenSubtask = false)
        assertTrue(TaskQuery.matchesConditions(open, onlyOpen, 500))
        assertFalse(TaskQuery.matchesConditions(closed, onlyOpen, 500))
        assertFalse(TaskQuery.matchesConditions(none, onlyOpen, 500))
        assertFalse(TaskQuery.matchesConditions(open, onlyNone, 500))
        assertTrue(TaskQuery.matchesConditions(closed, onlyNone, 500))
        assertTrue(TaskQuery.matchesConditions(none, onlyNone, 500))
        assertTrue(TaskQuery.matchesConditions(open, TaskFilterConditions(), 500))
    }

    @Test
    fun reminderAndAttachmentTriStateFilters() {
        val withReminder = task(1).copy(reminders = listOf(Reminder(1, 1000)))
        val withAttachment = task(2).copy(
            attachments = listOf(Attachment(1, "a.png", "image/png", 10, "AA==", createdAt = 1)),
        )
        val plain = task(3)
        val onlyReminder = TaskFilterConditions(hasReminder = true)
        val noReminder = TaskFilterConditions(hasReminder = false)
        assertTrue(TaskQuery.matchesConditions(withReminder, onlyReminder, 500))
        assertFalse(TaskQuery.matchesConditions(plain, onlyReminder, 500))
        assertTrue(TaskQuery.matchesConditions(plain, noReminder, 500))
        assertFalse(TaskQuery.matchesConditions(withReminder, noReminder, 500))
        val noAttachment = TaskFilterConditions(hasAttachment = false)
        val onlyAttachment = TaskFilterConditions(hasAttachment = true)
        assertTrue(TaskQuery.matchesConditions(plain, noAttachment, 500))
        assertFalse(TaskQuery.matchesConditions(withAttachment, noAttachment, 500))
        assertTrue(TaskQuery.matchesConditions(withAttachment, onlyAttachment, 500))
        assertTrue(TaskQuery.matchesConditions(withReminder, TaskFilterConditions(), 500))
    }

    @Test
    fun savedConditionsFromListCarryViewAndFilters() {
        val spec = TaskListSpec(title = "收藏", quickView = QuickView.FAVORITE, projectId = 9)
        val options = TaskListOptions(
            keyword = "报告",
            statusFilter = setOf(TaskStatus.DOING),
            priorityFilter = setOf(3, 4),
            labelFilter = setOf(7L),
        )
        val c = TaskQuery.savedConditionsFromList(spec, options)
        assertEquals("报告", c.keyword)
        assertEquals(setOf(TaskStatus.DOING), c.statuses)
        assertEquals(setOf(3, 4), c.priorities)
        assertEquals(setOf(7L), c.labelIds)
        assertEquals(setOf(9L), c.projectIds)
        assertTrue(c.favoriteOnly)
        assertFalse(c.myDayOnly)
    }
}
