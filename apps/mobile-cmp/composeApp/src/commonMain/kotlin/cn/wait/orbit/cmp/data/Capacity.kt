package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/** 每日容量默认预算（分钟；对齐 Flutter capacity.dart）。 */
const val CAPACITY_DEFAULT_BUDGET = 480

/** 偏紧阈值：已排 / 预算 ≥ 0.8 提示偏紧。 */
const val CAPACITY_TIGHT_RATIO = 0.8f

enum class CapacityLevel { OK, TIGHT, OVER, UNKNOWN }

/** 今日上下文摘要（今日完成数 + 今日已排时长；仓库增量累加器 O(1) 产出）。 */
data class TodaySummary(
    val doneToday: Int,
    val loadMinutes: Int,
)

/**
 * 今日排程量（分钟）：只累计今日截止且未完成的 durationMinutes；
 * 逾期任务不计，未设/非正时长跳过（与 Flutter todayLoadMinutes 同口径）。
 */
fun todayLoadMinutes(tasks: List<Task>, todayEpochDay: Int): Int =
    tasks.asSequence()
        .filter { !it.done && it.dueDate == todayEpochDay }
        .sumOf { (it.durationMinutes ?: 0).coerceAtLeast(0) }

/** 容量判定：预算为空/非正 → unknown；排满即 over（真实日程需要缓冲）。 */
fun capacityLevel(loadMinutes: Int, budgetMinutes: Int?): CapacityLevel {
    if (budgetMinutes == null || budgetMinutes <= 0) return CapacityLevel.UNKNOWN
    if (loadMinutes >= budgetMinutes) return CapacityLevel.OVER
    return if (loadMinutes.toFloat() / budgetMinutes >= CAPACITY_TIGHT_RATIO) {
        CapacityLevel.TIGHT
    } else {
        CapacityLevel.OK
    }
}

/** 分钟 → 短文案（480→8h，510→8h30m，45→45m）。 */
fun formatMinutesShort(minutes: Int): String {
    val m = minutes.coerceAtLeast(0)
    val h = m / 60
    val rest = m % 60
    return when {
        h == 0 -> "${rest}m"
        rest == 0 -> "${h}h"
        else -> "${h}h${rest}m"
    }
}

/** 容量提示文案（双端同一措辞）：超载/排满/预算/未设预算四档。 */
fun capacityHint(loadMinutes: Int, budgetMinutes: Int?): String {
    val load = formatMinutesShort(loadMinutes)
    return when (capacityLevel(loadMinutes, budgetMinutes)) {
        CapacityLevel.UNKNOWN -> "今日已排 $load"
        CapacityLevel.OVER -> {
            val over = loadMinutes - (budgetMinutes ?: 0)
            if (over > 0) "今日已排 $load · 超出 ${formatMinutesShort(over)}" else "今日已排 $load · 已排满"
        }
        else -> "今日已排 $load / 预算 ${formatMinutesShort(budgetMinutes ?: 0)}"
    }
}
