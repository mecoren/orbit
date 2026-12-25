package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.QuickField
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.Project
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第四十一轮阶段四：快速添加解析扩展（时间段/提前提醒/重复增强/相对日期/字段锁定）。 */
class Round41QuickParseTest {
    private val today = LocalDate(2026, 8, 26) // 周三
    private val projects = listOf(Project(1, "p-1", "工作", sortOrder = 1))
    private val labels = listOf(Label(1, "重要", "#EF4444"))

    private fun parse(
        input: String,
        nowMinutes: Int = 0,
        locked: Set<QuickField> = emptySet(),
    ) = QuickParse.parse(input, today, projects, labels, nowMinutes, locked)

    private fun day(
        y: Int,
        m: Int,
        d: Int,
    ): Int = LocalDate(y, m, d).toEpochDays().toInt()

    @Test
    fun parsesTimeRangesIntoStartAndDuration() {
        val colon = parse("明天9:30-11:00 开会")
        assertEquals("开会", colon.title)
        assertEquals(day(2026, 8, 27), colon.dueDate)
        assertEquals(9 * 60 + 30, colon.dueTime)
        assertEquals(90, colon.durationMinutes)

        val point = parse("周五9点到11点半 评审")
        assertEquals("评审", point.title)
        assertEquals(day(2026, 8, 28), point.dueDate)
        assertEquals(9 * 60, point.dueTime)
        assertEquals(150, point.durationMinutes)

        val period = parse("下午3点到4点半 讨论")
        assertEquals("讨论", period.title)
        assertEquals(day(2026, 8, 26), period.dueDate)
        assertEquals(15 * 60, period.dueTime)
        assertEquals(90, period.durationMinutes)

        val invalid = parse("25:00-26:00 开会")
        assertNull(invalid.dueTime)
        assertNull(invalid.durationMinutes)
        assertTrue(invalid.title.contains("25:00-26:00"))
    }

    @Test
    fun parsesReminderLeadOnlyWithDateAndTime() {
        val withTime = parse("明天下午3点 提前10分钟提醒 开会")
        assertEquals("开会", withTime.title)
        assertEquals(day(2026, 8, 27), withTime.dueDate)
        assertEquals(15 * 60, withTime.dueTime)
        assertEquals(10, withTime.reminderLeadMinutes)

        val hour = parse("提前1小时 9:30 站会")
        assertEquals("站会", hour.title)
        assertEquals(day(2026, 8, 26), hour.dueDate)
        assertEquals(9 * 60 + 30, hour.dueTime)
        assertEquals(60, hour.reminderLeadMinutes)

        val half = parse("提前半小时提醒 明天15:00 对齐")
        assertEquals("对齐", half.title)
        assertEquals(30, half.reminderLeadMinutes)

        val noTime = parse("提前10分钟 开会")
        assertNull(noTime.reminderLeadMinutes)
        assertNull(noTime.durationMinutes)
        assertTrue(noTime.title.contains("提前10分钟"))

        val noClock = parse("明天 提前10分钟 开会")
        assertNull(noClock.reminderLeadMinutes)
        assertNull(noClock.dueTime)
        assertTrue(noClock.title.contains("提前10分钟"))
    }

    @Test
    fun parsesExtendedRepeatRules() {
        val everyTwoDays = parse("每2天 吃药")
        assertEquals("吃药", everyTwoDays.title)
        assertEquals(1, everyTwoDays.repeatMode)
        assertEquals(2, everyTwoDays.repeatAfter)
        assertEquals(day(2026, 8, 26), everyTwoDays.dueDate)

        val everyThreeWeeks = parse("每3周 复盘")
        assertEquals(2, everyThreeWeeks.repeatMode)
        assertEquals(3, everyThreeWeeks.repeatAfter)

        val everyTwoMonths = parse("每2个月 交房租")
        assertEquals(3, everyTwoMonths.repeatMode)
        assertEquals(2, everyTwoMonths.repeatAfter)

        val monWedFri = parse("每周一三五 晨跑")
        assertEquals("晨跑", monWedFri.title)
        assertEquals(2, monWedFri.repeatMode)
        assertEquals(1, monWedFri.repeatAfter)
        assertEquals((1 shl 0) or (1 shl 2) or (1 shl 4), monWedFri.repeatWeekdays)
        assertEquals(day(2026, 8, 26), monWedFri.dueDate)

        val weekend = parse("每周六日 休息")
        assertEquals((1 shl 5) or (1 shl 6), weekend.repeatWeekdays)
        assertEquals(day(2026, 8, 29), weekend.dueDate)

        val lastFriday = parse("每月最后一个周五 复盘")
        assertEquals("复盘", lastFriday.title)
        assertEquals(3, lastFriday.repeatMode)
        assertEquals(1, lastFriday.repeatMonthMode)
        assertEquals(6, lastFriday.repeatNthWeek)
        assertEquals(1 shl 4, lastFriday.repeatWeekdays)
        assertEquals(day(2026, 8, 28), lastFriday.dueDate)

        val secondWednesday = parse("每月第2个周三 例会")
        assertEquals("例会", secondWednesday.title)
        assertEquals(1, secondWednesday.repeatMonthMode)
        assertEquals(2, secondWednesday.repeatNthWeek)
        assertEquals(1 shl 2, secondWednesday.repeatWeekdays)
        assertEquals(day(2026, 9, 9), secondWednesday.dueDate)
    }

    @Test
    fun parsesRelativeDatesAndTwelveHourClock() {
        val afterDays = parse("3天后 复诊")
        assertEquals("复诊", afterDays.title)
        assertEquals(day(2026, 8, 29), afterDays.dueDate)

        val nextMonthDay = parse("下月5号 还款")
        assertEquals("还款", nextMonthDay.title)
        assertEquals(day(2026, 9, 5), nextMonthDay.dueDate)

        val monthEnd = parse("月末 对账")
        assertEquals("对账", monthEnd.title)
        assertEquals(day(2026, 8, 31), monthEnd.dueDate)

        val threePm = parse("3pm 开会")
        assertEquals("开会", threePm.title)
        assertEquals(day(2026, 8, 26), threePm.dueDate)
        assertEquals(15 * 60, threePm.dueTime)

        val elevenAm = parse("明天11am 站会")
        assertEquals("站会", elevenAm.title)
        assertEquals(11 * 60, elevenAm.dueTime)

        val combined = parse("每2天3pm 打卡")
        assertEquals("打卡", combined.title)
        assertEquals(1, combined.repeatMode)
        assertEquals(2, combined.repeatAfter)
        assertEquals(15 * 60, combined.dueTime)
    }

    @Test
    fun lockedFieldsStayInTitleAndManualValuesWin() {
        val fullLock =
            parse(
                "明天下午3点 !2 #工作 @重要 开会",
                locked = setOf(QuickField.DUE, QuickField.PRIORITY, QuickField.PROJECT, QuickField.LABELS),
            )
        assertEquals("明天下午3点 !2 #工作 @重要 开会", fullLock.title)
        assertNull(fullLock.dueDate)
        assertNull(fullLock.dueTime)
        assertNull(fullLock.priority)
        assertNull(fullLock.projectId)
        assertTrue(fullLock.labelIds.isEmpty())

        val dueOnlyLock =
            parse(
                "明天下午3点 !2 #工作 @重要 开会",
                locked = setOf(QuickField.DUE),
            )
        assertEquals("明天下午3点 开会", dueOnlyLock.title)
        assertNull(dueOnlyLock.dueDate)
        assertEquals(2, dueOnlyLock.priority)
        assertEquals(1L, dueOnlyLock.projectId)
        assertEquals(listOf(1L), dueOnlyLock.labelIds)

        val projectLock = parse("明天 #工作 开会", locked = setOf(QuickField.PROJECT))
        assertEquals("#工作 开会", projectLock.title)
        assertNull(projectLock.projectId)
        assertNotNull(projectLock.dueDate)

        val reminderLock = parse("明天15:00 提前10分钟提醒 开会", locked = setOf(QuickField.REMINDER))
        assertNull(reminderLock.reminderLeadMinutes)
        assertEquals(15 * 60, reminderLock.dueTime)
        assertTrue(reminderLock.title.contains("提前10分钟"), "手动提醒锁定后文本 token 应保留在标题")
    }
}
