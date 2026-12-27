package cn.wait.orbit.cmp.core.time

import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.DayOfWeek
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.Month
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.plus
import kotlinx.datetime.toLocalDateTime
import kotlin.time.Clock
import kotlin.time.Instant

/**
 * 本地时区日期工具。
 *
 * kotlinx-datetime 0.8 起 epochDay 为 Long、Month/DayOfWeek 不再暴露
 * number/isoDayNumber；这里统一收口成 Int epochDay 与 1 基序号扩展，
 * 全项目按本地日界分桶（不用 UTC 毫秒天）。
 */
fun todayLocal(): LocalDate = Clock.System.now()
    .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    .date

fun nowLocalDateTime(): LocalDateTime = Clock.System.now()
    .toLocalDateTime(TimeZoneContext.System.currentTimeZone())

/** 当前时刻毫秒时间戳（全项目 `updatedAt` / `doneAtMs` 等毫秒语义统一入口）。 */
fun nowEpochMillis(): Long = Clock.System.now().toEpochMilliseconds()

/**
 * 旧版 CMP 的 `updatedAt` 是本地日序号（epochDay，量级 1e4）；2026-12-27 起改为毫秒时间戳
 * （量级 1e12，对齐 Flutter/core）。低于该阈值（约 1973-03-03）的非零值一律视为旧日序号。
 */
const val LEGACY_UPDATED_AT_MS_THRESHOLD = 100_000_000_000L

/** 是否旧版日粒度 `updatedAt`（0 表示历史未知，保持 0 不换算）。 */
fun isLegacyUpdatedAtMs(value: Long): Boolean = value in 1 until LEGACY_UPDATED_AT_MS_THRESHOLD

/** 旧日粒度 `updatedAt` → 本地当日零点毫秒；已是毫秒或 0 原样返回（幂等）。 */
fun normalizeUpdatedAtMs(value: Long): Long = if (isLegacyUpdatedAtMs(value)) epochDayStartMillis(value.toInt()) else value

fun dateFromEpochDay(day: Int): LocalDate = LocalDate.fromEpochDays(day.toLong())

fun LocalDate.epochDay(): Int = toEpochDays().toInt()

/** 下周一（今天为周一也取下一个周一，对齐 Flutter `nextMonday` 语义）。 */
fun LocalDate.nextMonday(): LocalDate = plus(8 - dayOfWeek.isoDayNumber, DateTimeUnit.DAY)

/** 月份 1..12（kotlinx 0.8 移除了 Month.number）。 */
val Month.number: Int get() = ordinal + 1

/** 周一=1 … 周日=7（kotlinx 0.8 移除了 DayOfWeek.isoDayNumber）。 */
val DayOfWeek.isoDayNumber: Int get() = ordinal + 1

/** 「12月13日」；跨年场景由调用方决定是否带年份。 */
fun LocalDate.monthDayText(): String = "${month.number}月${day}日"

fun LocalDate.fullDateText(): String = "${year}年${month.number}月${day}日"

fun LocalDate.weekdayText(): String = when (dayOfWeek.isoDayNumber) {
    1 -> "周一"
    2 -> "周二"
    3 -> "周三"
    4 -> "周四"
    5 -> "周五"
    6 -> "周六"
    else -> "周日"
}

fun LocalDate.weekdayShort(): String = weekdayText().removePrefix("周")

/** 相对日期文案（对齐 Flutter formatDueLabel：仅今天/明天/昨天相对，其余同日历年月日）。 */
fun LocalDate.relativeText(today: LocalDate = todayLocal()): String {
    val diff = epochDay() - today.epochDay()
    return when (diff) {
        0 -> "今天"
        1 -> "明天"
        -1 -> "昨天"
        else -> if (year == today.year) monthDayText() else "${year}年${monthDayText()}"
    }
}

/** 截止文案（对齐 Flutter formatDueShort）：相对口径 + 非零时刻才补 HH:mm。 */
fun dueDateText(epochDay: Int?, dueTime: Int?, today: LocalDate = todayLocal()): String? {
    if (epochDay == null) return null
    val base = dateFromEpochDay(epochDay).relativeText(today)
    return if (dueTime != null && dueTime != 0) "$base ${formatMinutes(dueTime)}" else base
}

fun formatMinutes(minutes: Int): String {
    val h = minutes / 60
    val m = minutes % 60
    return "${h.toString().padStart(2, '0')}:${m.toString().padStart(2, '0')}"
}

/** 提醒时间戳 → 本地「M月d日 HH:mm」。 */
fun formatReminderAt(epochMillis: Long): String {
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    val h = dt.hour.toString().padStart(2, '0')
    val m = dt.minute.toString().padStart(2, '0')
    return "${dt.month.number}月${dt.day}日 $h:$m"
}

/** 时间戳 → 本地「MM-dd HH:mm」（通知历史行，对齐 Flutter DateFormat('MM-dd HH:mm')）。 */
fun formatMonthDayTime(epochMillis: Long): String {
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    val mo = dt.month.number.toString().padStart(2, '0')
    val d = dt.day.toString().padStart(2, '0')
    val h = dt.hour.toString().padStart(2, '0')
    val m = dt.minute.toString().padStart(2, '0')
    return "$mo-$d $h:$m"
}

/** 时间戳 → 本地「yyyy-MM-dd HH:mm」（节假日上次成功更新时间等，对齐 Flutter formatDateTime）。 */
fun formatFullDateTime(epochMillis: Long): String {
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    val mo = dt.month.number.toString().padStart(2, '0')
    val d = dt.day.toString().padStart(2, '0')
    val h = dt.hour.toString().padStart(2, '0')
    val m = dt.minute.toString().padStart(2, '0')
    return "${dt.year}-$mo-$d $h:$m"
}

/** 相对时间：刚刚 / N分钟前 / N小时前 / N天前 / yyyy-MM-dd（对齐 Flutter formatRelativeTime）。 */
fun formatRelativeTime(epochMillis: Long, nowMillis: Long = Clock.System.now().toEpochMilliseconds()): String {
    val diff = nowMillis - epochMillis
    val minute = 60_000L
    val hour = 60 * minute
    val day = 24 * hour
    if (diff < minute) return "刚刚"
    if (diff < hour) return "${diff / minute}分钟前"
    if (diff < day) return "${diff / hour}小时前"
    if (diff < 7 * day) return "${diff / day}天前"
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    val mo = dt.month.number.toString().padStart(2, '0')
    val d = dt.day.toString().padStart(2, '0')
    return "${dt.year}-$mo-$d"
}

/** 相对时间（用于提醒行，对齐 Flutter relativeFromNow）：未来给「N分钟后/小时后/天后」，过去走 [formatRelativeTime]。 */
fun relativeFromNow(epochMillis: Long, nowMillis: Long = Clock.System.now().toEpochMilliseconds()): String {
    val diff = nowMillis - epochMillis
    if (diff <= 0) {
        val ahead = -diff
        return when {
            ahead < 3_600_000L -> "${ahead / 60_000L}分钟后"
            ahead < 86_400_000L -> "${ahead / 3_600_000L}小时后"
            else -> "${ahead / 86_400_000L}天后"
        }
    }
    return formatRelativeTime(epochMillis, nowMillis)
}

/** 提醒时间戳 → 本地「HH:mm」（列表行提醒徽标用）。 */
fun formatReminderClock(epochMillis: Long): String {
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    return "${dt.hour.toString().padStart(2, '0')}:${dt.minute.toString().padStart(2, '0')}"
}

/** 毫秒时间戳 → 本地日序号（筛选器绝对日期按本地日界比较）。 */
fun epochDayOfMillis(epochMillis: Long): Int =
    Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
        .date.epochDay()

/** 本地日序号 → 当日零点毫秒（筛选器存绝对毫秒，展示/存储都按本地零点归一）。 */
fun epochDayStartMillis(epochDay: Int): Long =
    dateFromEpochDay(epochDay).atStartOfDayIn(TimeZoneContext.System.currentTimeZone()).toEpochMilliseconds()

/** 毫秒时间戳 → (本地日序号, 当日分钟数)，提醒编辑回填用。 */
fun millisToDayAndMinutes(epochMillis: Long): Pair<Int, Int> {
    val dt = Instant.fromEpochMilliseconds(epochMillis)
        .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    return dt.date.epochDay() to (dt.hour * 60 + dt.minute)
}

/** (本地日序号, 当日分钟数) → 毫秒时间戳。 */
fun dayAndMinutesToMillis(epochDay: Int, minutes: Int): Long =
    epochDayStartMillis(epochDay) + minutes * 60_000L

fun daysInMonth(year: Int, month: Int): Int {
    val first = LocalDate(year, month, 1)
    return if (month == 12) 31 else (LocalDate(year, month + 1, 1).epochDay() - first.epochDay())
}

/** 月历首格偏移（周一为 0）。 */
fun firstDayOffsetOfMonth(year: Int, month: Int): Int {
    return LocalDate(year, month, 1).dayOfWeek.isoDayNumber - 1
}

fun monthTitle(year: Int, month: Int): String = "${year}年${month}月"

fun LocalDate.startOfWeek(): LocalDate {
    val offset = dayOfWeek.isoDayNumber - 1
    return LocalDate.fromEpochDays((toEpochDays() - offset).toLong())
}
