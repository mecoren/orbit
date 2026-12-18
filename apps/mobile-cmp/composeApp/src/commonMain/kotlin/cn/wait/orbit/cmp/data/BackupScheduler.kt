package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.data.model.BackupPrefs
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.TransitionHandler
import kotlinx.datetime.toInstant
import kotlinx.datetime.toLocalDateTime
import kotlin.time.Instant

/**
 * 自动备份下一次触发时刻（本地时区挂钟；对齐 Flutter scheduler.rs）。
 *
 * off / 未启用 → 0；hourly 取下一个指定分钟（跨小时顺延）；weekly 的
 * weekday 0=周日；monthly/yearly 的日期固定 1–28（避免短月越界）。
 */
fun nextBackupAt(
    prefs: BackupPrefs,
    nowMs: Long,
    zone: TimeZone = TimeZoneContext.System.currentTimeZone(),
): Long {
    if (!prefs.enabled || prefs.scheduleType.equals("off", ignoreCase = true)) return 0L
    val now = Instant.fromEpochMilliseconds(nowMs).toLocalDateTime(zone)
    val hour = prefs.hour.coerceIn(0, 23)
    val minute = prefs.minute.coerceIn(0, 59)
    // 旧数据只有 minute；新数据 hourly 档落 scheduleMinute（可空，0 分也是有效值）。
    val hourlyMinute = (prefs.scheduleMinute ?: prefs.minute).coerceIn(0, 59)

    fun at(date: LocalDate, h: Int, m: Int): Long =
        LocalDateTime(date.year, date.month.number, date.day, h, m)
            .toInstant(zone, TransitionHandler.USE_OFFSET_BEFORE)
            .toEpochMilliseconds()

    fun plusDays(days: Int): LocalDate = LocalDate.fromEpochDays(now.date.epochDay().toLong() + days)

    return when (prefs.scheduleType.lowercase()) {
        "hourly" -> {
            val candidate = at(now.date, now.hour, hourlyMinute)
            if (candidate > nowMs) candidate else candidate + 3_600_000L
        }
        "daily" -> {
            val candidate = at(now.date, hour, minute)
            if (candidate > nowMs) candidate else at(plusDays(1), hour, minute)
        }
        "weekly" -> {
            val targetIso = if (prefs.weekday % 7 == 0) 7 else prefs.weekday % 7
            var delta = (targetIso - now.date.dayOfWeek.isoDayNumber + 7) % 7
            var candidate = at(plusDays(delta), hour, minute)
            if (delta == 0 && candidate <= nowMs) {
                delta = 7
                candidate = at(plusDays(delta), hour, minute)
            }
            candidate
        }
        "monthly" -> {
            val day = prefs.dayOfMonth.coerceIn(1, 28)
            val candidate = at(LocalDate(now.year, now.month.number, day), hour, minute)
            if (candidate > nowMs) {
                candidate
            } else {
                val nextMonth = if (now.month.number == 12) 1 else now.month.number + 1
                val nextYear = if (now.month.number == 12) now.year + 1 else now.year
                at(LocalDate(nextYear, nextMonth, day), hour, minute)
            }
        }
        "yearly" -> {
            val month = prefs.month.coerceIn(1, 12)
            val day = prefs.dayOfMonth.coerceIn(1, 28)
            val candidate = at(LocalDate(now.year, month, day), hour, minute)
            if (candidate > nowMs) candidate else at(LocalDate(now.year + 1, month, day), hour, minute)
        }
        else -> 0L
    }
}
