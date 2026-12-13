package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/** 时间轴块：截止时刻倒推时长得到起点（无时长时起点=截止）。 */
data class TimelineBlock(
    val task: Task,
    val startMinute: Int,
    val endMinute: Int,
)

/**
 * 某一天的时段块（只收有截止时刻、未软删的任务）。
 *
 * start = dueTime - durationMinutes（夹到 0 点）；无/非正时长时 start=due，
 * 由 UI 作为零长度点显示。按起点升序，同刻按 id。
 */
fun timelineBlocksForDay(tasks: List<Task>, day: Int): List<TimelineBlock> =
    tasks.asSequence()
        .filter { !it.inTrash && it.dueDate == day && it.dueTime != null }
        .map { task ->
            val due = task.dueTime!!.coerceIn(0, 1439)
            val duration = (task.durationMinutes ?: 0).coerceAtLeast(0)
            TimelineBlock(task, (due - duration).coerceAtLeast(0), due)
        }
        .sortedWith(compareBy({ it.startMinute }, { it.task.id }))
        .toList()
