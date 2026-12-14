package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthNumber
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.PlannerTask
import cn.wait.orbit.cmp.data.dayPlanCapacityMinutes
import cn.wait.orbit.cmp.data.model.DayPlanPrefs
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.planDaySlots
import kotlinx.datetime.LocalDateTime
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class PlanStorage(var text: String? = null) : OrbitStorage {
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

private fun planRepo(): OrbitRepository =
    OrbitRepository(PlanStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

private fun plannerTask(
    id: Long,
    dueMinute: Int?,
    duration: Int? = 30,
    priority: Int = 0,
    myDay: Boolean = false,
    title: String = "t$id",
): PlannerTask = PlannerTask(id, title, priority, dueMinute, myDay, duration)

private fun prefs() = DayPlanPrefs()

/**
 * 日排程纯函数：排序/段/截止/容量口径逐条对齐 core `plan_day_slots_tests`。
 * 分钟域固定输入，不依赖墙钟。
 */
class DayPlannerTest {

    @Test
    fun placesInOrderStartingFromNow() {
        val (slots, unscheduled) = planDaySlots(
            listOf(plannerTask(1, null), plannerTask(2, null)),
            prefs(),
            8 * 60 + 50,
        )
        assertTrue(unscheduled.isEmpty())
        assertEquals(2, slots.size)
        assertEquals(9 * 60, slots[0].startMinute)
        assertEquals(9 * 60 + 30, slots[0].endMinute)
        assertEquals(9 * 60 + 30, slots[1].startMinute)
        assertEquals("顺序安排", slots[0].reason)
    }

    @Test
    fun skipsLunchAndContinuesAfter() {
        val tasks = (1L..4L).map { plannerTask(it, null, duration = 60) }
        val (slots, unscheduled) = planDaySlots(tasks, prefs(), 8 * 60)
        assertEquals(4, slots.size)
        assertEquals(13 * 60, slots[3].startMinute, "丁跨午休落到 13:00")
        assertTrue(unscheduled.isEmpty())
    }

    @Test
    fun edfOrdersByDeadlineTimeWithinToday() {
        val high = plannerTask(1, 16 * 60, priority = 4, title = "紧急")
        val low = plannerTask(2, 14 * 60, priority = 0, title = "普通")
        val (slots, _) = planDaySlots(listOf(high, low), prefs(), 8 * 60)
        assertEquals(2, slots[0].taskId, "EDF：14:00 截止先排")
        assertEquals("截止 14:00", slots[0].reason)
    }

    @Test
    fun deadlineLineUnplaceableTaskGoesUnscheduled() {
        val big = plannerTask(1, 17 * 60 + 30, duration = 60, title = "大活")
        val (slots, unscheduled) = planDaySlots(listOf(big), prefs(), 17 * 60)
        assertTrue(slots.isEmpty())
        assertEquals(1, unscheduled.size)
        assertEquals("晚于截止 17:30", unscheduled[0].reason)
    }

    @Test
    fun overdueFirstAndRespectsIncludeOverdueSwitch() {
        val overdue = plannerTask(1, -24 * 60, title = "昨天的")
        val today = plannerTask(2, 10 * 60, title = "今天的")
        val (slots, _) = planDaySlots(listOf(today, overdue), prefs(), 8 * 60)
        assertEquals(1, slots[0].taskId, "逾期最先")
        assertTrue(slots[0].reason.startsWith("已逾期"))
        assertEquals("已逾期 1 天", slots[0].reason)

        val (filtered, _) = planDaySlots(
            listOf(today, overdue),
            prefs().copy(includeOverdue = false),
            8 * 60,
        )
        assertEquals(1, filtered.size)
        assertEquals(2, filtered[0].taskId)
    }

    @Test
    fun myDayBucketBeforeUndatedWithDuration() {
        val myday = plannerTask(1, null, duration = null, myDay = true, title = "我的一天")
        val undated = plannerTask(2, null, duration = 30, title = "带时长的未排期")
        val (slots, _) = planDaySlots(listOf(undated, myday), prefs(), 8 * 60)
        assertEquals(1, slots[0].taskId)
        assertEquals("我的一天", slots[0].reason)
    }

    @Test
    fun shortTaskFillsGapAndReportsReason() {
        val long = plannerTask(1, null, duration = 60, title = "长活")
        val short = plannerTask(2, null, duration = 15, title = "短活")
        val (slots, _) = planDaySlots(listOf(long, short), prefs(), 8 * 60)
        assertEquals(2, slots[0].taskId, "同桶内短任务优先")
        assertEquals(1, slots[1].taskId)
        assertEquals("顺序安排", slots[1].reason)
    }

    @Test
    fun capacityFullReportsUnscheduledWithReason() {
        val tasks = (1L..2L).map { plannerTask(it, null, duration = 60) }
        val (slots, unscheduled) = planDaySlots(tasks, prefs(), 17 * 60)
        assertEquals(1, slots.size)
        assertEquals(1, unscheduled.size)
        assertEquals("今日时段已满", unscheduled[0].reason)
    }

    @Test
    fun afterWorkHoursEverythingUnscheduled() {
        val (slots, unscheduled) = planDaySlots(listOf(plannerTask(1, null)), prefs(), 19 * 60)
        assertTrue(slots.isEmpty())
        assertEquals("已过工作时间", unscheduled[0].reason)
    }

    @Test
    fun deterministicSameInputSameOutput() {
        val tasks = listOf(
            plannerTask(1, null, 30, 0),
            plannerTask(2, null, 30, 3),
            plannerTask(3, null, 15, 0),
            plannerTask(4, null, 30, 3),
        )
        val a = planDaySlots(tasks, prefs(), 8 * 60)
        val b = planDaySlots(tasks, prefs(), 8 * 60)
        assertEquals(
            a.first.map { it.taskId to it.startMinute },
            b.first.map { it.taskId to it.startMinute },
        )
        assertEquals(2, a.first[0].taskId, "同桶同时长：优先级高者先")
    }

    @Test
    fun zeroDurationFallsBackToDefault() {
        val (slots, _) = planDaySlots(listOf(plannerTask(1, null, duration = 0)), prefs(), 8 * 60)
        assertEquals(30, slots[0].durationMinutes)
    }

    @Test
    fun capacityExcludesLunchAndElapsedTime() {
        assertEquals(480, dayPlanCapacityMinutes(prefs(), 8 * 60))
        assertEquals(360, dayPlanCapacityMinutes(prefs(), 11 * 60))
        assertEquals(300, dayPlanCapacityMinutes(prefs(), 13 * 60))
        assertEquals(0, dayPlanCapacityMinutes(prefs(), 19 * 60))
    }
}

/**
 * 仓库集成：候选四类、应用/撤销、偏好钳制与持久化。
 * 固定 `now` 注入，避免测试随墙钟漂移。
 */
class DayPlanRepositoryTest {

    private val today = todayLocal().epochDay()
    private fun now() = LocalDateTime(todayLocal().year, todayLocal().monthNumber, todayLocal().day, 8, 0)

    @Test
    fun previewCollectsFourCandidateClasses() {
        val repo = planRepo()
        val overdue = repo.createTask(TaskDraft(title = "逾期", dueDate = today - 1, durationMinutes = 45))
        val dueToday = repo.createTask(TaskDraft(title = "今日时刻", dueDate = today, dueTime = 14 * 60, durationMinutes = 30))
        repo.createTask(TaskDraft(title = "我的一天", myDay = true))
        repo.createTask(TaskDraft(title = "未排期", durationMinutes = 60))
        val done = repo.createTask(TaskDraft(title = "已完成", dueDate = today, durationMinutes = 30))
        repo.updateTask(done) { it.copy(status = TaskStatus.DONE) }
        val deleted = repo.createTask(TaskDraft(title = "已删除", dueDate = today, durationMinutes = 30))
        repo.softDelete(deleted)

        val plan = repo.dayPlanPreview(now = now())
        assertEquals(4, plan.slots.size + plan.unscheduled.size)
        assertEquals(overdue, plan.slots[0].taskId, "逾期最先")
        assertEquals(dueToday, plan.slots[1].taskId)
        assertEquals(9 * 60, plan.slots[0].startMinute)
        assertEquals(9 * 60 + 45, plan.slots[0].endMinute)
        assertEquals(9 * 60 + 45, plan.slots[1].startMinute, "带时刻截止只设上限，尽早排")
        assertEquals(165, plan.loadMinutes)
        assertEquals(480, plan.capacityMinutes)
        assertTrue(!plan.overloaded)
    }

    @Test
    fun applyWritesStartAndMyDayButKeepsDueDate() {
        val repo = planRepo()
        val id = repo.createTask(
            TaskDraft(title = "排进去", dueDate = today, dueTime = 14 * 60, durationMinutes = 30),
        )
        val plan = repo.dayPlanPreview(now = now())
        val slot = plan.slots.single()
        assertEquals(id, slot.taskId)

        val result = repo.applyDayPlan(plan, setOf(id))
        assertEquals(1, result.applied.size)
        val applied = repo.task(id)!!
        assertEquals(today, applied.myDayDate)
        assertEquals(today, applied.startDate)
        assertEquals(slot.startMinute, applied.startTime)
        assertEquals(today, applied.dueDate, "不得修改截止日期")
        assertEquals(14 * 60, applied.dueTime)

        repo.undoDayPlan(result.applied)
        val undone = repo.task(id)!!
        assertNull(undone.myDayDate)
        assertNull(undone.startDate)
        assertNull(undone.startTime)
        assertEquals(today, undone.dueDate)
        assertEquals(14 * 60, undone.dueTime)
    }

    @Test
    fun prefsSanitizedClampedAndPersisted() {
        val storage = PlanStorage(Json.encodeToString(OrbitData.serializer(), OrbitData()))
        val repo = OrbitRepository(storage)
        val effective = repo.setDayPlanPrefs(
            DayPlanPrefs(
                workStartMinute = 1000,
                workEndMinute = 500,
                lunchStartMinute = 500,
                lunchEndMinute = 600,
                granularityMinutes = 0,
                defaultTaskMinutes = 999,
            ),
        )
        assertEquals(9 * 60, effective.workStartMinute)
        assertEquals(18 * 60, effective.workEndMinute)
        assertEquals(0, effective.lunchStartMinute)
        assertEquals(0, effective.lunchEndMinute)
        assertEquals(1, effective.granularityMinutes)
        assertEquals(480, effective.defaultTaskMinutes)

        val custom = DayPlanPrefs(
            workStartMinute = 10 * 60,
            workEndMinute = 20 * 60,
            lunchStartMinute = 12 * 60,
            lunchEndMinute = 13 * 60,
            granularityMinutes = 30,
            defaultTaskMinutes = 45,
            includeOverdue = false,
        )
        repo.setDayPlanPrefs(custom)
        val reloaded = OrbitRepository(storage).dayPlanPrefs()
        assertEquals(custom, reloaded)
    }

    @Test
    fun previewExcludesOverdueWhenSwitchDisabled() {
        val repo = planRepo()
        repo.setDayPlanPrefs(repo.dayPlanPrefs().copy(includeOverdue = false))
        repo.createTask(TaskDraft(title = "逾期", dueDate = today - 1, durationMinutes = 30))
        repo.createTask(TaskDraft(title = "今日", dueDate = today, durationMinutes = 30))
        val plan = repo.dayPlanPreview(now = now())
        assertEquals(1, plan.slots.size)
        assertEquals("今日", plan.slots[0].title)
    }
}
