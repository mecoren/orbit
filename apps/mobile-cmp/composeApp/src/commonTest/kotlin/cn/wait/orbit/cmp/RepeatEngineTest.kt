package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.RepeatDraft
import cn.wait.orbit.cmp.data.RepeatEnd
import cn.wait.orbit.cmp.data.RepeatMode
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.nextRepeatDue
import cn.wait.orbit.cmp.data.nthWeekdayOfMonth
import cn.wait.orbit.cmp.data.plusMonthsClamped
import cn.wait.orbit.cmp.data.repeatLabel
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private fun day(y: Int, m: Int, d: Int): Int = LocalDate(y, m, d).epochDay()

private fun repeatTask(
    due: Int? = null,
    mode: Int = RepeatMode.NONE,
    after: Int = 1,
    weekdays: Int = 0,
    monthMode: Int = 0,
    nthWeek: Int = 0,
    endType: Int = RepeatEnd.NEVER,
    endParam: Int = 0,
    fromDone: Boolean = false,
    repeatDays: Int = 0,
): Task = Task(
    id = 1,
    uuid = "u1",
    title = "重复任务",
    dueDate = due,
    createdAt = 0,
    updatedAt = 0,
    repeatMode = mode,
    repeatAfter = after,
    repeatWeekdays = weekdays,
    repeatMonthMode = monthMode,
    repeatNthWeek = nthWeek,
    repeatEndType = endType,
    repeatEndParam = endParam,
    repeatFromDone = fromDone,
    repeatDays = repeatDays,
)

/** 重复规则引擎：模式/间隔/掩码/第 N 星期/月末截断/结束条件。 */
class RepeatEngineTest {

    @Test
    fun dailyWeeklyAndYearlyIntervals() {
        val base = day(2026, 9, 7) // 周一
        assertEquals(base + 3, nextRepeatDue(repeatTask(base, RepeatMode.DAILY, after = 3), base))
        assertEquals(base + 14, nextRepeatDue(repeatTask(base, RepeatMode.WEEKLY, after = 2), base))
        assertEquals(day(2027, 9, 7), nextRepeatDue(repeatTask(base, RepeatMode.YEARLY), base))
    }

    @Test
    fun weeklyMaskPicksNextMatchingWeekday() {
        val monday = day(2026, 9, 7)
        // 周一 + 周三掩码 → 本周三
        val mask = (1 shl 0) or (1 shl 2)
        assertEquals(day(2026, 9, 9), nextRepeatDue(repeatTask(monday, RepeatMode.WEEKLY, weekdays = mask), monday))
        // 每 2 周且仅周三：本周三在锚点周内（周序号同余 0），落在 9/9
        assertEquals(
            day(2026, 9, 9),
            nextRepeatDue(repeatTask(monday, RepeatMode.WEEKLY, after = 2, weekdays = 1 shl 2), monday),
        )
    }

    @Test
    fun monthlyDayOfMonthClampsToMonthEnd() {
        val jan31 = day(2026, 1, 31)
        assertEquals(day(2026, 2, 28), nextRepeatDue(repeatTask(jan31, RepeatMode.MONTHLY), jan31))
        assertEquals(day(2026, 3, 31), plusMonthsClamped(day(2026, 1, 31), 2))
        assertEquals(day(2026, 3, 30), plusMonthsClamped(day(2026, 3, 30), 0))
    }

    @Test
    fun monthlyNthWeekdaySkipsMonthsWithoutOccurrence() {
        // 2026-01 第 5 个周一存在（1/26）；2026-02 没有第 5 个周一 → 跳到 3 月第 5 个周一（3/30）
        val jan26 = day(2026, 1, 26)
        val fifthMonday = day(2026, 3, 30)
        assertEquals(
            fifthMonday,
            nextRepeatDue(
                repeatTask(jan26, RepeatMode.MONTHLY, weekdays = 1 shl 0, monthMode = 1, nthWeek = 5),
                jan26,
            ),
        )
        // 第 2 个周二：2026-02-10
        assertEquals(day(2026, 2, 10), nthWeekdayOfMonth(2026, 2, 2, 1))
    }

    @Test
    fun leapDayYearlyTruncatesToFeb28() {
        val leap = day(2024, 2, 29)
        assertEquals(day(2025, 2, 28), nextRepeatDue(repeatTask(leap, RepeatMode.YEARLY), leap))
    }

    @Test
    fun endDateAndCountStopGeneration() {
        val base = day(2026, 9, 7)
        val endDate = day(2026, 9, 30)
        // 对齐 core：#34 结束判定看当前 due 是否已越过结束日——当前 due 在结束日前，
        // 即使下一期越过结束日也生成一次；下一期完成时由当前 due > end 收口。
        assertEquals(
            base + 30,
            nextRepeatDue(repeatTask(base, RepeatMode.DAILY, after = 30, endType = RepeatEnd.ON_DATE, endParam = endDate), base),
        )
        assertNull(
            nextRepeatDue(
                repeatTask(endDate + 1, RepeatMode.DAILY, after = 1, endType = RepeatEnd.ON_DATE, endParam = endDate),
                endDate + 1,
            ),
        )
        assertEquals(
            base + 1,
            nextRepeatDue(repeatTask(base, RepeatMode.DAILY, after = 1, endType = RepeatEnd.ON_DATE, endParam = endDate), base),
        )
        assertNull(
            nextRepeatDue(repeatTask(base, RepeatMode.DAILY, endType = RepeatEnd.AFTER_COUNT, endParam = 1), base),
        )
    }

    @Test
    fun legacyRepeatDaysStillWorks() {
        val base = day(2026, 9, 7)
        assertEquals(base + 3, nextRepeatDue(repeatTask(base, repeatDays = 3), base))
        assertEquals(base + 7, nextRepeatDue(repeatTask(base, weekdays = 1 shl 0), base))
    }

    @Test
    fun fromDoneAnchorsAtCompletionDay() {
        val due = day(2026, 9, 1)
        val completedToday = day(2026, 9, 7)
        assertEquals(
            completedToday + 2,
            nextRepeatDue(repeatTask(due, RepeatMode.DAILY, after = 2, fromDone = true), completedToday),
        )
    }

    @Test
    fun overdueSeriesFastForwardsPastTodayExceptFromDone() {
        val base = day(2026, 9, 1)
        val today = base + 7
        // 每天每 2 天：序列 9/3、5、7、9 → 首个 > today(base+7) 是 base+8。
        assertEquals(base + 8, nextRepeatDue(repeatTask(base, RepeatMode.DAILY, after = 2), today))
        // 按完成日不参与快进：从完成日推进一个完整步长。
        assertEquals(today + 2, nextRepeatDue(repeatTask(base, RepeatMode.DAILY, after = 2, fromDone = true), today))
    }

    @Test
    fun repeatWithoutDueDateNeverSpawns() {
        val today = day(2026, 9, 7)
        assertNull(nextRepeatDue(repeatTask(null, RepeatMode.DAILY), today))
        assertNull(nextRepeatDue(repeatTask(null, RepeatMode.NONE, repeatDays = 2), today))
    }

    @Test
    fun labelsDescribeRuleAndSuffixes() {
        assertEquals("每天", repeatLabel(repeatTask(mode = RepeatMode.DAILY)))
        assertEquals(
            "每 2 周二四",
            repeatLabel(repeatTask(mode = RepeatMode.WEEKLY, after = 2, weekdays = (1 shl 1) or (1 shl 3))),
        )
        assertEquals(
            "每月第 2 个周二",
            repeatLabel(repeatTask(mode = RepeatMode.MONTHLY, weekdays = 1 shl 1, monthMode = 1, nthWeek = 2)),
        )
        assertEquals(
            "每天（按完成日，剩 3 次）",
            repeatLabel(repeatTask(mode = RepeatMode.DAILY, fromDone = true, endType = RepeatEnd.AFTER_COUNT, endParam = 3)),
        )
    }

    @Test
    fun draftNormalizationDropsInconsistentFields() {
        val normalized = RepeatDraft(mode = RepeatMode.MONTHLY, monthMode = 1, nthWeek = 2, weekdays = 0).normalized()
        assertEquals(0, normalized.monthMode)
        assertEquals(0, normalized.nthWeek)
        val cleared = RepeatDraft(mode = RepeatMode.NONE, after = 5, weekdays = 3, endType = 2, endParam = 4).normalized()
        assertEquals(RepeatDraft(), cleared)
    }
}

private class RepeatStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 完成重复任务：生成下一实例并递减剩余次数。 */
class RepeatRepositoryTest {
    @Test
    fun completingSpawnsNextAndDecrementsRemainingCount() {
        val repo = OrbitRepository(RepeatStorage())
        val due = todayLocal().epochDay()
        val id = repo.createTask(
            TaskDraft(
                title = "每天打卡",
                dueDate = due,
                repeatMode = RepeatMode.DAILY,
                repeatAfter = 1,
                repeatEndType = RepeatEnd.AFTER_COUNT,
                repeatEndParam = 2,
            ),
        )
        val result = repo.toggleDone(id)!!
        assertTrue(result.nowDone)
        val spawned = result.spawned!!
        assertEquals(due + 1, spawned.dueDate)
        assertEquals(1, spawned.repeatEndParam)
        assertEquals(RepeatMode.DAILY, spawned.repeatMode)

        val second = repo.toggleDone(spawned.id)!!
        assertNull(second.spawned)
        assertEquals(1, repo.task(spawned.id)!!.repeatEndParam)
    }

    @Test
    fun repeatLabelShowsSurvivingCount() {
        val repo = OrbitRepository(RepeatStorage())
        val due = day(2026, 9, 7)
        val id = repo.createTask(
            TaskDraft(
                title = "每周复盘",
                dueDate = due,
                repeatMode = RepeatMode.WEEKLY,
                repeatWeekdays = 1 shl 4,
            ),
        )
        val label = repeatLabel(repo.task(id)!!)
        assertEquals("每周五", label)
        assertEquals(dateFromEpochDay(day(2026, 9, 11)).month.number, 9)
    }

    @Test
    fun overdueRepeatSpawnsFutureInstanceAndShiftsStartDate() {
        val repo = OrbitRepository(RepeatStorage())
        val today = todayLocal().epochDay()
        val due = today - 5
        val id = repo.createTask(
            TaskDraft(
                title = "逾期重复",
                dueDate = due,
                startDate = due - 1,
                repeatMode = RepeatMode.DAILY,
            ),
        )
        val spawned = repo.toggleDone(id)!!.spawned!!
        assertEquals(today + 1, spawned.dueDate)
        // startDate 按 due 差值（今天+1 - (今天-5) = 6 天）平移。
        assertEquals(today, spawned.startDate)
    }

    @Test
    fun repeatTaskWithoutDueDateDoesNotSpawn() {
        val repo = OrbitRepository(RepeatStorage())
        val id = repo.createTask(
            TaskDraft(title = "无截止重复", repeatMode = RepeatMode.DAILY),
        )
        assertNull(repo.toggleDone(id)!!.spawned)
    }
}
