package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/** 日历按日分组（只含区间内、未软删且有截止日的任务）。 */
data class DayTaskGroup(
    val day: Int,
    val tasks: List<Task>,
)

/**
 * 区间 [start, end] 内按截止日分桶；桶内未完成优先、再按时刻升序，
 * 空日不生成组（周/议程列表口径）。
 */
fun groupTasksByDay(tasks: List<Task>, start: Int, end: Int): List<DayTaskGroup> =
    tasks.asSequence()
        .filter { !it.inTrash && it.dueDate != null && it.dueDate in start..end }
        .groupBy { it.dueDate!! }
        .toSortedMap()
        .map { (day, list) ->
            DayTaskGroup(
                day = day,
                tasks = list.sortedWith(compareBy<Task>({ it.done }, { it.dueTime ?: Int.MAX_VALUE })),
            )
        }
