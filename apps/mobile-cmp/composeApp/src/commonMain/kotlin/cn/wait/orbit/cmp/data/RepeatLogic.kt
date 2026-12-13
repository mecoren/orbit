package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber

/**
 * 重复任务下一次截止日（本地日界整数域）。
 *
 * - `repeatWeekdays` 非 0 时按位掩码（bit0=周一 … bit6=周日）取 base 之后
 *   首个命中的星期；14 天兜底保证非法掩码也有结果。
 * - 否则按 `repeatDays` 等间隔顺延。
 * 返回 null 表示不重复。
 */
fun nextRepeatDue(base: Int, repeatDays: Int, repeatWeekdays: Int): Int? {
    if (repeatWeekdays != 0) {
        var day = base + 1
        repeat(14) {
            val bit = 1 shl (dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1)
            if (repeatWeekdays and bit != 0) return day
            day++
        }
        return base + 7
    }
    return if (repeatDays > 0) base + repeatDays else null
}
