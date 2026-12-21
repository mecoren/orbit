package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.datetime.LocalDate

/**
 * 重复规则引擎（对齐 Flutter repeat_logic.dart / core todo_api）。
 *
 * 新规则用 `repeatMode + repeatAfter` 描述（每天/每周/每月/每年），支持
 * 周几掩码、每月第 N 个星期、结束日期/次数；`repeatMode == 0` 时仍走旧的
 * `repeatDays` 等间隔语义，保证存量数据不丢。所有日期运算在本地日界
 * epochDay 整数域完成。
 */
object RepeatMode {
    const val NONE = 0
    const val DAILY = 1
    const val WEEKLY = 2
    const val MONTHLY = 3
    const val YEARLY = 4
}

object RepeatEnd {
    const val NEVER = 0
    const val ON_DATE = 1
    const val AFTER_COUNT = 2
}

/** 重复编辑器草稿（UI ↔ 模型的中转；normalized 保证扩展字段与模式一致）。 */
data class RepeatDraft(
    val mode: Int = 0,
    val after: Int = 1,
    val weekdays: Int = 0,
    val monthMode: Int = 0,
    val nthWeek: Int = 0,
    val endType: Int = 0,
    val endParam: Int = 0,
    val fromDone: Boolean = false,
) {
    fun normalized(): RepeatDraft {
        if (mode == RepeatMode.NONE) return RepeatDraft()
        val afterN = after.coerceAtLeast(1)
        val monthlyNth = mode == RepeatMode.MONTHLY && monthMode == 1 &&
            nthWeek in 1..6 && weekdays.countOneBits() == 1
        val weekdaysN = when {
            mode == RepeatMode.WEEKLY -> weekdays
            monthlyNth -> weekdays
            else -> 0
        }
        val monthModeN = if (monthlyNth) 1 else 0
        val nthN = if (monthlyNth) nthWeek else 0
        val endValid = when (endType) {
            RepeatEnd.ON_DATE -> endParam > 0
            RepeatEnd.AFTER_COUNT -> endParam >= 1
            else -> false
        }
        return copy(
            after = afterN,
            weekdays = weekdaysN,
            monthMode = monthModeN,
            nthWeek = nthN,
            endType = if (endValid) endType else RepeatEnd.NEVER,
            endParam = if (endValid) endParam else 0,
        )
    }

    companion object {
        /** 从任务还原（旧版 repeatDays 语义映射到最近的新模式，编辑即升级）。 */
        fun fromTask(task: Task): RepeatDraft {
            if (task.repeatMode != RepeatMode.NONE) {
                return RepeatDraft(
                    mode = task.repeatMode,
                    after = task.repeatAfter.coerceAtLeast(1),
                    weekdays = task.repeatWeekdays,
                    monthMode = task.repeatMonthMode,
                    nthWeek = task.repeatNthWeek,
                    endType = task.repeatEndType,
                    endParam = task.repeatEndParam,
                    fromDone = task.repeatFromDone,
                )
            }
            val (mode, after) = when {
                task.repeatWeekdays != 0 -> RepeatMode.WEEKLY to 1
                task.repeatDays == 1 -> RepeatMode.DAILY to 1
                task.repeatDays == 7 -> RepeatMode.WEEKLY to 1
                task.repeatDays == 30 -> RepeatMode.MONTHLY to 1
                task.repeatDays > 0 -> RepeatMode.DAILY to task.repeatDays
                else -> RepeatMode.NONE to 1
            }
            return RepeatDraft(
                mode = mode,
                after = after,
                weekdays = if (mode == RepeatMode.WEEKLY) task.repeatWeekdays else 0,
                fromDone = task.repeatFromDone,
            )
        }
    }
}

/** 旧版等间隔/星期掩码引擎（保留给 `repeatMode == 0` 的存量任务）。 */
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

/**
 * 下一次重复日期；null = 不再生成（未开启、无截止日或已到结束条件）。
 * 语义对齐 core `plan_next_recurring_instance`：
 * - 无 `dueDate` 的重复任务不派生；
 * - 结束判定看**当前** due 是否已越过结束日 / 剩余次数 <= 1（不预判下一期）；
 * - 非「按完成日」模式从原 due 推进序列并快进到 `> today`（长期逾期落在最近未来序列点）；
 * - 「按完成日」模式从 today 起推进一个完整步长，不做快进。
 */
fun nextRepeatDue(task: Task, today: Int): Int? {
    if (task.repeatMode == RepeatMode.NONE && task.repeatDays == 0 && task.repeatWeekdays == 0) {
        return null
    }
    val due = task.dueDate ?: return null
    if (task.repeatEndType == RepeatEnd.ON_DATE && due > task.repeatEndParam) return null
    if (task.repeatEndType == RepeatEnd.AFTER_COUNT && task.repeatEndParam <= 1) return null
    fun step(base: Int): Int? = if (task.repeatMode == RepeatMode.NONE) {
        nextRepeatDue(base, task.repeatDays, task.repeatWeekdays)
    } else {
        nextByMode(
            base = base,
            mode = task.repeatMode,
            after = task.repeatAfter.coerceAtLeast(1),
            weekdays = task.repeatWeekdays,
            monthMode = task.repeatMonthMode,
            nthWeek = task.repeatNthWeek,
        )
    }
    return if (task.repeatFromDone) {
        step(today)
    } else {
        var candidate = step(due) ?: return null
        var guard = 0
        while (candidate <= today && guard < 5000) {
            candidate = step(candidate) ?: return null
            guard++
        }
        if (candidate <= today) null else candidate
    }
}

private fun nextByMode(
    base: Int,
    mode: Int,
    after: Int,
    weekdays: Int,
    monthMode: Int,
    nthWeek: Int,
): Int? = when (mode) {
    RepeatMode.DAILY -> base + after
    RepeatMode.WEEKLY -> nextWeekly(base, after, weekdays)
    RepeatMode.MONTHLY -> nextMonthly(base, after, monthMode, nthWeek, weekdays)
    RepeatMode.YEARLY -> plusMonthsClamped(base, after * 12)
    else -> null
}

/** 周重复：掩码为空 = 每 N 周的同一星期；掩码非空 = 满足周序号同余的首个命中日。 */
private fun nextWeekly(base: Int, after: Int, weekdays: Int): Int {
    if (weekdays == 0) return base + 7 * after
    val baseWeekStart = dateFromEpochDay(base).startOfWeek().epochDay()
    var day = base + 1
    repeat(5000) {
        val bit = 1 shl (dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1)
        if (weekdays and bit != 0) {
            val weeks = (dateFromEpochDay(day).startOfWeek().epochDay() - baseWeekStart) / 7
            if (weeks >= 0 && weeks % after == 0) return day
        }
        day++
    }
    return base + 7 * after
}

/** 月重复：日号模式按日历月进位并截断到月末；第 N 星期模式跳过不存在该星期的月份。 */
private fun nextMonthly(
    base: Int,
    after: Int,
    monthMode: Int,
    nthWeek: Int,
    weekdays: Int,
): Int? {
    val nthValid = monthMode == 1 && nthWeek in 1..6 && weekdays.countOneBits() == 1
    if (nthValid) {
        val weekdayIndex = weekdays.countTrailingZeroBits()
        val baseDate = dateFromEpochDay(base)
        for (step in 1..5000) {
            val total = baseDate.year * 12 + (baseDate.month.number - 1) + step * after
            val year = total / 12
            val month = total % 12 + 1
            val candidate = nthWeekdayOfMonth(year, month, nthWeek, weekdayIndex)
            if (candidate != null && candidate > base) return candidate
        }
        return null
    }
    return plusMonthsClamped(base, after)
}

/** 月末截断的加月：1/31 → 2/28，之后的重复以截断后的日期为新基准。 */
internal fun plusMonthsClamped(base: Int, months: Int): Int {
    val date = dateFromEpochDay(base)
    val total = date.year * 12 + (date.month.number - 1) + months
    val year = total / 12
    val month = total % 12 + 1
    val lastDay = if (month == 12) {
        31
    } else {
        (LocalDate(year, month + 1, 1).epochDay() - LocalDate(year, month, 1).epochDay())
    }
    return LocalDate(year, month, minOf(date.day, lastDay)).epochDay()
}

/** 当月第 nth 个星期 [weekdayIndex]（0=周一…6=周日）；nth=6 表示最后一个。 */
internal fun nthWeekdayOfMonth(year: Int, month: Int, nth: Int, weekdayIndex: Int): Int? {
    val first = LocalDate(year, month, 1)
    val last = LocalDate(year, month, 1 + daysInMonthOf(year, month) - 1)
    return if (nth == 6) {
        val offset = (last.dayOfWeek.isoDayNumber - 1 - weekdayIndex + 7) % 7
        (last.epochDay() - offset).takeIf { it >= first.epochDay() }
    } else {
        val firstOffset = (weekdayIndex + 1 - first.dayOfWeek.isoDayNumber + 7) % 7
        val day = 1 + firstOffset + (nth - 1) * 7
        if (day > daysInMonthOf(year, month)) null else LocalDate(year, month, day).epochDay()
    }
}

private fun daysInMonthOf(year: Int, month: Int): Int =
    if (month == 12) 31 else (LocalDate(year, month + 1, 1).epochDay() - LocalDate(year, month, 1).epochDay())

/**
 * 重复编辑器「下次」预览日（对齐 Flutter `nextRepeatLabel`，本地日粒度）：
 * 无规则/无锚点返回 null；按完成日从今天起算一个完整步长，否则从锚点推进并
 * 快进到严格晚于今天（长期逾期落在最近未来序列点）。非法月配置回落日号语义。
 */
fun previewNextRepeatDay(
    draft: RepeatDraft,
    anchorDay: Int?,
    today: Int = todayLocal().epochDay(),
): Int? {
    val normalized = draft.normalized()
    if (normalized.mode == RepeatMode.NONE || anchorDay == null) return null
    val after = normalized.after.coerceAtLeast(1)
    fun step(base: Int): Int? =
        nextByMode(base, normalized.mode, after, normalized.weekdays, normalized.monthMode, normalized.nthWeek)
    if (normalized.fromDone) return step(today)
    var candidate = step(anchorDay) ?: return null
    var guard = 0
    while (candidate <= today && guard < 5000) {
        candidate = step(candidate) ?: return null
        guard++
    }
    return candidate.takeIf { it > today }
}

/** 重复摘要（详情/行内元信息共用）：模式标签 + 结束/按完成日后缀。 */
fun repeatLabel(task: Task): String {
    if (task.repeatMode == RepeatMode.NONE && task.repeatDays == 0 && task.repeatWeekdays == 0) {
        return "不重复"
    }
    val base = when (task.repeatMode) {
        RepeatMode.NONE -> legacyRepeatText(task.repeatDays)
        RepeatMode.DAILY -> if (task.repeatAfter <= 1) "每天" else "每 ${task.repeatAfter} 天"
        RepeatMode.WEEKLY -> weeklyLabel(task)
        RepeatMode.MONTHLY -> monthlyLabel(task)
        RepeatMode.YEARLY -> if (task.repeatAfter <= 1) "每年" else "每 ${task.repeatAfter} 年"
        else -> "不重复"
    }
    val suffix = buildList {
        if (task.repeatFromDone) add("按完成日")
        when (task.repeatEndType) {
            RepeatEnd.ON_DATE -> {
                val end = dateFromEpochDay(task.repeatEndParam)
                add("至 ${end.year}/${end.month.number}/${end.day}")
            }
            RepeatEnd.AFTER_COUNT -> if (task.repeatEndParam > 0) add("剩 ${task.repeatEndParam} 次")
        }
    }
    return if (suffix.isEmpty()) base else "$base（${suffix.joinToString("，")}）"
}

private fun weeklyLabel(task: Task): String {
    val prefix = if (task.repeatAfter <= 1) "每周" else "每 ${task.repeatAfter} 周"
    if (task.repeatWeekdays == 0) return prefix
    val names = listOf("一", "二", "三", "四", "五", "六", "日")
    val picked = names.filterIndexed { index, _ -> task.repeatWeekdays and (1 shl index) != 0 }
    return prefix + picked.joinToString("")
}

private fun monthlyLabel(task: Task): String {
    val prefix = if (task.repeatAfter <= 1) "每月" else "每 ${task.repeatAfter} 个月"
    if (task.repeatMonthMode == 1 && task.repeatNthWeek in 1..6 && task.repeatWeekdays != 0) {
        val names = listOf("一", "二", "三", "四", "五", "六", "日")
        val weekday = names.getOrNull(task.repeatWeekdays.countTrailingZeroBits()) ?: ""
        val nth = if (task.repeatNthWeek == 6) "最后一个" else "第 ${task.repeatNthWeek} 个"
        return "$prefix${nth}周$weekday"
    }
    return prefix
}

private fun legacyRepeatText(days: Int): String = when (days) {
    1 -> "每天"
    7 -> "每周"
    30 -> "每月"
    else -> "每 $days 天"
}
