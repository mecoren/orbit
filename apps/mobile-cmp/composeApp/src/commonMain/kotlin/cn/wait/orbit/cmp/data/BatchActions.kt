package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.data.model.Task

/** 批量改期快捷档（对齐 Flutter `BatchReschedule`）。 */
enum class BatchReschedule(
    val label: String,
) {
    TODAY("今天"),
    TOMORROW("明天"),
    NEXT_WEEK("下周"),
    CLEAR("清除截止"),
}

/**
 * 批量操作的纯函数口径（对齐 Flutter `batch_actions.dart`）：
 * 完成 / 状态 / 我的一天 / 收藏都是双向动作，目标值由选中集当前态一次算定；
 * 改期快捷档统一落本地 18:00（避免改完立刻重新标红）。
 */
object BatchActions {
    /** 批量改期统一落在当日 18:00（与 Flutter `viewDueHour` 同口径）。 */
    const val DUE_TIME_MINUTES = 18 * 60

    fun toggleDoneTarget(tasks: Collection<Task>): Boolean = tasks.any { !it.done }

    fun statusToDoingTarget(tasks: Collection<Task>): Boolean = tasks.any { !it.done }

    fun myDayJoinTarget(
        tasks: Collection<Task>,
        today: Int,
    ): Boolean = !tasks.all { it.myDayDate == today }

    fun favoriteTarget(tasks: Collection<Task>): Boolean = !tasks.all { it.favorite }

    /** 改期档 → 目标 epochDay；清除截止返回 null。 */
    fun rescheduleDay(
        choice: BatchReschedule,
        today: Int,
    ): Int? =
        when (choice) {
            BatchReschedule.TODAY -> today
            BatchReschedule.TOMORROW -> today + 1
            BatchReschedule.NEXT_WEEK -> dateFromEpochDay(today).nextMonday().epochDay()
            BatchReschedule.CLEAR -> null
        }
}
