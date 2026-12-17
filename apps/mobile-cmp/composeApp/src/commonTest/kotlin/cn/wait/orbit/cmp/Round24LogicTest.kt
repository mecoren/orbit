package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dayAndMinutesToMillis
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.QuickDateOptions
import cn.wait.orbit.cmp.data.RescheduleDue
import cn.wait.orbit.cmp.data.collectWeeklyReview
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class Round24Storage(initial: OrbitData = OrbitData()) : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), initial)
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十四轮纯逻辑回归：日期快捷档/改期语义/周回顾边界/快捷视图默认值/表单编辑保存。 */
class Round24LogicTest {

    @Test
    fun quickDateOptionsFollowNowWindow() {
        val day = 20_000
        val afternoon = QuickDateOptions.options(dayAndMinutesToMillis(day, 15 * 60 + 30))
        assertEquals(listOf("in1h", "tonight", "tomorrow", "nextWeek"), afternoon.map { it.key })
        assertEquals("一小时后", afternoon[0].label)
        assertEquals("今天晚些时候", afternoon[1].label)
        assertEquals("22:00", afternoon[1].hint)
        assertEquals(dayAndMinutesToMillis(day, 22 * 60), afternoon[1].ms)
        assertTrue(afternoon[2].hint.endsWith("09:00"))
        assertTrue(afternoon[3].hint.endsWith("09:00"))

        // 22:00 后不再出现「今天晚些时候」。
        val late = QuickDateOptions.options(dayAndMinutesToMillis(day, 22 * 60 + 30))
        assertEquals(listOf("in1h", "tomorrow", "nextWeek"), late.map { it.key })
    }

    @Test
    fun rescheduleDueKeepsTimeAndSameDayNoOps() {
        val today = 20_000
        // 同日不写库（即使无时刻也不升级 18:00）。
        assertEquals(null, RescheduleDue.target(today, null, today))
        assertEquals(null, RescheduleDue.target(today, 9 * 60, today))
        // 无截止 / 零点 → 目标日 18:00。
        assertEquals(today + 1 to 18 * 60, RescheduleDue.target(null, null, today + 1))
        assertEquals(today + 1 to 18 * 60, RescheduleDue.target(today, 0, today + 1))
        // 带时刻 → 保留原时刻，仅换日期。
        assertEquals(today + 2 to (9 * 60 + 30), RescheduleDue.target(today, 9 * 60 + 30, today + 2))
    }

    @Test
    fun weeklyReviewStalledBoundaryIsInclusiveSevenDays() {
        val today = 20_000
        fun t(id: Long, updatedAt: Int) = Task(
            id = id,
            uuid = "w-$id",
            title = "w$id",
            updatedAt = updatedAt,
            createdAt = updatedAt,
        )
        val buckets = collectWeeklyReview(
            listOf(
                t(1, today - 7), // 恰 7 天前 → 停滞
                t(2, today - 6), // 6 天前 → 不停滞
                t(3, today - 30),
            ),
            today,
        )
        assertEquals(listOf(1L, 3L), buckets.stalled.map { it.id })
    }

    @Test
    fun quickAddDefaultsFollowQuickViewContext() {
        val repo = OrbitRepository(Round24Storage())
        val state = OrbitAppState(repo)
        val today = todayLocal()
        val todayDay = today.epochDay()

        state.openTaskList(TaskListSpec(title = "我的", quickView = QuickView.MY_DAY))
        assertTrue(state.quickAddDefaults().myDay)

        state.replaceCurrent(Screen.TaskList(TaskListSpec(title = "计划内", quickView = QuickView.UPCOMING)))
        val planned = state.quickAddDefaults()
        assertEquals(todayDay, planned.dueDate)
        assertEquals(18 * 60, planned.dueTime)
        assertTrue(planned.applyViewDueHour)

        state.replaceCurrent(Screen.TaskList(TaskListSpec(title = "收藏", quickView = QuickView.FAVORITE)))
        assertTrue(state.quickAddDefaults().favorite)

        state.replaceCurrent(Screen.TaskList(TaskListSpec(title = "无日期", quickView = QuickView.NO_DATE)))
        val plain = state.quickAddDefaults()
        assertEquals(null, plain.dueDate)
        assertFalse(plain.favorite)
    }

    @Test
    fun updateTaskFromFormKeepsSubtaskIdsAndReminderConstant() {
        val repo = OrbitRepository(Round24Storage())
        val at = dayAndMinutesToMillis(todayLocal().epochDay(), 15 * 60)
        val id = repo.createTask(
            TaskDraft(
                title = "原任务",
                subtaskTitles = listOf("甲", "乙"),
                reminderAt = at,
                reminderConstant = true,
                reminderIntervalMs = 10 * 60_000L,
            ),
        )
        val created = repo.task(id)!!
        val firstSubtaskId = created.subtasks[0].id
        val reminderId = created.reminders.single().id
        assertTrue(created.reminders.single().isConstant)
        assertEquals(10 * 60_000L, created.reminders.single().intervalMs)

        repo.updateTaskFromForm(
            id,
            TaskDraft(
                title = "改后任务",
                status = TaskStatus.DOING,
                subtaskTitles = listOf("甲", "丙"),
                reminderAt = at,
                reminderConstant = false,
                reminderIntervalMs = 10 * 60_000L,
            ),
        )
        val updated = repo.task(id)!!
        assertEquals("改后任务", updated.title)
        assertEquals(TaskStatus.DOING, updated.status)
        assertEquals(firstSubtaskId, updated.subtasks[0].id, "同名子任务应复用原 id")
        assertEquals("丙", updated.subtasks[1].title)
        assertEquals(reminderId, updated.reminders.single().id)
        assertFalse(updated.reminders.single().isConstant)
        assertEquals(10 * 60_000L, updated.reminders.single().intervalMs)
    }
}
