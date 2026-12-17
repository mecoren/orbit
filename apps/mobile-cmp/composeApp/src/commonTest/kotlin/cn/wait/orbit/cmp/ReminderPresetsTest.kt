package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dayAndMinutesToMillis
import cn.wait.orbit.cmp.data.ReminderPresets
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** 提醒快捷档：无截止 / 有截止 / 结束时刻 / 同刻去重。 */
class ReminderPresetsTest {

    private val day = 20_000
    private val now = dayAndMinutesToMillis(day, 15 * 60 + 30)

    @Test
    fun withoutDueOffersTodayAndTomorrowNine() {
        val presets = ReminderPresets.presets(null, null, null, null, null, now)
        assertEquals(listOf("今天 09:00", "明天 09:00"), presets.map { it.label })
        assertEquals(dayAndMinutesToMillis(day, 9 * 60), presets[0].remindAt)
        assertEquals(dayAndMinutesToMillis(day + 1, 9 * 60), presets[1].remindAt)
    }

    @Test
    fun withDueOffersDayNineAndOffsets() {
        val dueDay = day + 2
        val presets = ReminderPresets.presets(dueDay, null, null, null, null, now)
        assertEquals(
            listOf("截止当天 09:00", "截止前 1 小时", "截止前 30 分钟", "截止前 15 分钟"),
            presets.map { it.label },
        )
        val dueMidnight = dayAndMinutesToMillis(dueDay, 0)
        assertEquals(dayAndMinutesToMillis(dueDay, 9 * 60), presets[0].remindAt)
        assertEquals(dueMidnight - 3_600_000L, presets[1].remindAt)
        assertEquals(dueMidnight - 1_800_000L, presets[2].remindAt)
        assertEquals(dueMidnight - 900_000L, presets[3].remindAt)
    }

    @Test
    fun endTimeComesFirstAndDedupesSameInstant() {
        val dueDay = day + 1
        // 截止 09:00 → 结束时 09:00 与 截止当天 09:00 同刻，保留组首「结束时」。
        val presets = ReminderPresets.presets(dueDay, 9 * 60, null, null, null, now)
        assertEquals("结束时 09:00", presets.first().label)
        assertEquals(dayAndMinutesToMillis(dueDay, 9 * 60), presets.first().remindAt)
        assertEquals(1, presets.count { it.remindAt == dayAndMinutesToMillis(dueDay, 9 * 60) })

        // 开始带时刻 + 时长 → 结束时 = 开始 + 时长。
        val startPresets = ReminderPresets.presets(
            dueDate = dueDay,
            dueTime = 18 * 60,
            startDate = dueDay,
            startTime = 14 * 60,
            durationMinutes = 90,
            nowMs = now,
        )
        assertEquals("结束时 15:30", startPresets.first().label)
        assertEquals(dayAndMinutesToMillis(dueDay, 15 * 60 + 30), startPresets.first().remindAt)
    }

    @Test
    fun endAtRequiresTimePartAndPositiveDuration() {
        assertNull(ReminderPresets.endAt(day, null, day, 0, 30))
        assertNull(ReminderPresets.endAt(day, null, day, 60, 0))
        assertEquals(
            dayAndMinutesToMillis(day, 9 * 60),
            ReminderPresets.endAt(day, 9 * 60, null, null, null),
        )
    }
}
