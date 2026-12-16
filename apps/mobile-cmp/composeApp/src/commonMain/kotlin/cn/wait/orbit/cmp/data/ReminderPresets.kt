package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dayAndMinutesToMillis
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.formatMinutes
import cn.wait.orbit.cmp.core.time.millisToDayAndMinutes

/** 提醒快捷档（label + 绝对毫秒时刻）。 */
data class ReminderPreset(val label: String, val remindAt: Long)

/**
 * 提醒快捷预设（对齐 Flutter `reminderPresets` / `reminderEndMs`）。
 *
 * - 有明确结束时刻（开始+时长且开始带时刻，或截止带时刻）→ 组首「结束时 HH:mm」；
 * - 有截止日 → 截止当天 09:00 / 截止前 1 小时 / 30 分钟 / 15 分钟；
 * - 无截止日 → 今天 09:00 / 明天 09:00；
 * - 同刻去重（保留首个标签，结束时优先）；过期档不过滤。
 */
object ReminderPresets {
    const val PRESET_HOUR: Int = 9

    fun endAt(
        dueDate: Int?,
        dueTime: Int?,
        startDate: Int?,
        startTime: Int?,
        durationMinutes: Int?,
    ): Long? {
        val startHasTime = startTime != null && startTime != 0
        if (startDate != null && startHasTime && durationMinutes != null && durationMinutes > 0) {
            return dayAndMinutesToMillis(startDate, startTime!!) + durationMinutes * 60_000L
        }
        val dueHasTime = dueTime != null && dueTime != 0
        if (dueDate != null && dueHasTime) return dayAndMinutesToMillis(dueDate, dueTime!!)
        return null
    }

    fun presets(
        dueDate: Int?,
        dueTime: Int?,
        startDate: Int?,
        startTime: Int?,
        durationMinutes: Int?,
        nowMs: Long,
    ): List<ReminderPreset> {
        val out = mutableListOf<ReminderPreset>()
        endAt(dueDate, dueTime, startDate, startTime, durationMinutes)?.let { end ->
            val minutes = millisToDayAndMinutes(end).second
            out += ReminderPreset("结束时 ${formatMinutes(minutes)}", end)
        }
        if (dueDate != null) {
            val dueMs = dayAndMinutesToMillis(dueDate, dueTime ?: 0)
            out += ReminderPreset(
                "截止当天 ${formatMinutes(PRESET_HOUR * 60)}",
                dayAndMinutesToMillis(dueDate, PRESET_HOUR * 60),
            )
            out += ReminderPreset("截止前 1 小时", dueMs - 60 * 60_000L)
            out += ReminderPreset("截止前 30 分钟", dueMs - 30 * 60_000L)
            out += ReminderPreset("截止前 15 分钟", dueMs - 15 * 60_000L)
        } else {
            val today = epochDayOfMillis(nowMs)
            out += ReminderPreset(
                "今天 ${formatMinutes(PRESET_HOUR * 60)}",
                dayAndMinutesToMillis(today, PRESET_HOUR * 60),
            )
            out += ReminderPreset(
                "明天 ${formatMinutes(PRESET_HOUR * 60)}",
                dayAndMinutesToMillis(today + 1, PRESET_HOUR * 60),
            )
        }
        val seen = mutableSetOf<Long>()
        return out.filter { seen.add(it.remindAt) }
    }
}
