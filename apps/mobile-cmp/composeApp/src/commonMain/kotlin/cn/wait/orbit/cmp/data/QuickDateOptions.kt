package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.dayAndMinutesToMillis
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.formatMinutes
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.millisToDayAndMinutes
import cn.wait.orbit.cmp.core.time.weekdayText

/** 任务长按菜单「日期」快捷档（对齐 Flutter `quickDateTimeOptions`）。 */
data class QuickDateOption(val key: String, val label: String, val hint: String, val ms: Long)

object QuickDateOptions {
    private const val ReminderPresetHour = 9

    fun options(nowMs: Long): List<QuickDateOption> {
        val nowDay = epochDayOfMillis(nowMs)
        val nowMinutes = millisToDayAndMinutes(nowMs).second
        val out = mutableListOf<QuickDateOption>()
        val in1h = nowMs + 60 * 60_000L
        out += QuickDateOption("in1h", "一小时后", formatMinutes(millisToDayAndMinutes(in1h).second), in1h)
        // 今天晚些时候 = 当日 22:00（仅当前未到 22:00）。
        if (nowMinutes < 22 * 60) {
            out += QuickDateOption("tonight", "今天晚些时候", "22:00", dayAndMinutesToMillis(nowDay, 22 * 60))
        }
        val tomorrow9 = dayAndMinutesToMillis(nowDay + 1, ReminderPresetHour * 60)
        out += QuickDateOption(
            "tomorrow",
            "明天",
            "${dateFromEpochDay(nowDay + 1).weekdayText()}, ${formatMinutes(ReminderPresetHour * 60)}",
            tomorrow9,
        )
        // 下周 = 下周一 09:00（今天为周一也取下周一）。
        val jsDay = dateFromEpochDay(nowDay).dayOfWeek.isoDayNumber % 7
        val delta = (8 - jsDay) % 7
        val nextMondayDelta = if (delta == 0) 7 else delta
        val nextMonday = nowDay + nextMondayDelta
        out += QuickDateOption(
            "nextWeek",
            "下周",
            "${dateFromEpochDay(nextMonday).weekdayText()}, ${formatMinutes(ReminderPresetHour * 60)}",
            dayAndMinutesToMillis(nextMonday, ReminderPresetHour * 60),
        )
        return out
    }
}
