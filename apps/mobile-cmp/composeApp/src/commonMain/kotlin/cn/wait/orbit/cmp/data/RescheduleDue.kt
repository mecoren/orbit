package cn.wait.orbit.cmp.data

/**
 * 改期时间语义（对齐 Flutter `rescheduleDueMs` / 桌面 `reschedule-due.ts`）：
 * - 目标日与原截止日相同 → null（无变化不写库，先判同日再判零点）；
 * - 无截止或原截止为零点（无时刻）→ 目标日 18:00；
 * - 原截止带时刻 → 保留原时刻只换日期。
 */
object RescheduleDue {
    const val VIEW_DUE_HOUR_MINUTES: Int = 18 * 60

    fun target(originalDue: Int?, originalTime: Int?, targetDay: Int): Pair<Int, Int?>? {
        if (originalDue == targetDay) return null
        val time = if (originalDue == null || originalTime == null || originalTime == 0) {
            VIEW_DUE_HOUR_MINUTES
        } else {
            originalTime
        }
        return targetDay to time
    }
}
