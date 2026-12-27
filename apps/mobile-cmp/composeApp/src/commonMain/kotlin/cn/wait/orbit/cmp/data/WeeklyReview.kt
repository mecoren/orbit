package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.data.model.Task

/** 停滞阈值：超过 7 天没动过（对齐 Flutter kReviewStallDays）。 */
const val REVIEW_STALL_DAYS = 7

/** 周回顾三步：逾期 / 无日期 / 停滞（三组可重叠，只收未完成）。 */
data class WeeklyReviewBuckets(
    val overdue: List<Task>,
    val undated: List<Task>,
    val stalled: List<Task>,
) {
    val isEmpty: Boolean get() = overdue.isEmpty() && undated.isEmpty() && stalled.isEmpty()
}

/**
 * 归集周回顾候选（只收未完成、未软删）。
 *
 * 逾期边界是今天零点（今天到期不算逾期）；停滞按 updatedAt 毫秒时间戳换算本地日序号
 * <=「今天 - 7 天」（恰 7 天前更新即停滞，对齐 Flutter nowMs - 7 天）。
 * 组内保持传入顺序，不重复。
 */
fun collectWeeklyReview(tasks: List<Task>, todayEpochDay: Int): WeeklyReviewBuckets {
    val open = tasks.filter { !it.done && !it.inTrash }
    return WeeklyReviewBuckets(
        overdue = open.filter { it.dueDate != null && it.dueDate < todayEpochDay },
        undated = open.filter { it.dueDate == null },
        stalled = open.filter { epochDayOfMillis(it.updatedAt) <= todayEpochDay - REVIEW_STALL_DAYS },
    )
}
