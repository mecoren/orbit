package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.number

/**
 * 项目回顾节奏展示层纯函数（对齐 Flutter `logic/project_review.dart`）。
 *
 * 到期/逾期真值按本地日界 epochDay 计算；天数唯一真值，label 仅展示映射。
 */
object ReviewFormat {
    /** 回顾周期四档（顺序与 Flutter `reviewIntervalPresets` 一致）。 */
    val presets: List<Pair<Int, String>> = listOf(
        1 to "每天",
        7 to "每周",
        14 to "每两周",
        30 to "每月",
    )

    /** 周期天数 → 档位标签；null/≤0 = 关闭，非档位天数回落「每 N 天」。 */
    fun intervalLabel(days: Int?): String {
        if (days == null || days <= 0) return "关闭"
        return presets.firstOrNull { it.first == days }?.second ?: "每 $days 天"
    }

    /**
     * 逾期天数：0 = 今天到期；从未回顾按「今天刚好到期」处理；
     * [snoozeUntil] 只往后推（到期取 max(周期到期, 暂缓日)，对齐 core `review_due_day_index`）。
     */
    fun overdueDays(
        intervalDays: Int,
        lastReviewedDay: Int?,
        todayDay: Int,
        snoozeUntil: Int? = null,
    ): Int {
        val base = (lastReviewedDay ?: (todayDay - intervalDays)) + intervalDays
        val dueDay = if (snoozeUntil != null) maxOf(base, snoozeUntil) else base
        return (todayDay - dueDay).coerceAtLeast(0)
    }

    /** 逾期天数 → 行内文案（0 = 今天到期；core overdue_days 同口径）。 */
    fun overdueLabel(days: Int): String = when {
        days <= 0 -> "今天到期"
        days == 1 -> "已逾期 1 天"
        else -> "已逾期 $days 天"
    }

    /** 上次回顾时间 → 相对文案（从未 / 今天 / 昨天 / N 天前 / 日期）。 */
    fun lastReviewedLabel(lastReviewedDay: Int?, todayDay: Int): String {
        if (lastReviewedDay == null) return "从未回顾"
        val diff = todayDay - lastReviewedDay
        return when {
            diff <= 0 -> "今天回顾过"
            diff == 1 -> "昨天回顾过"
            diff < 30 -> "$diff 天前回顾"
            else -> {
                val d = dateFromEpochDay(lastReviewedDay)
                "${d.year}/${d.month.number}/${d.day} 回顾"
            }
        }
    }

    /** 行内元信息（周期 · 上次回顾 · 未完成数）；未完成数为 0 时省略。 */
    fun rowMeta(intervalDays: Int, lastReviewedDay: Int?, todayDay: Int, openCount: Int): String =
        listOfNotNull(
            intervalLabel(intervalDays),
            lastReviewedLabel(lastReviewedDay, todayDay),
            if (openCount > 0) "$openCount 件未完成" else null,
        ).joinToString(" · ")
}
