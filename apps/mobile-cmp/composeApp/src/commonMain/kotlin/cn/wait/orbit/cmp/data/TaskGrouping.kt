package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.data.model.Task

/** 列表分组：逾期 / 今天 / 明天 / 本周 / 以后 / 无日期 / 已完成。 */
data class TaskGroup(val title: String, val tasks: List<Task>)

object TaskGrouping {
    fun group(tasks: List<Task>): List<TaskGroup> {
        val today = todayLocal().epochDay()
        val weekEnd = today + (7 - todayLocal().dayOfWeek.isoDayNumber + 1)
        val buckets = linkedMapOf(
            "逾期" to mutableListOf<Task>(),
            "今天" to mutableListOf<Task>(),
            "明天" to mutableListOf<Task>(),
            "本周" to mutableListOf<Task>(),
            "以后" to mutableListOf<Task>(),
            "无日期" to mutableListOf<Task>(),
            "已完成" to mutableListOf<Task>(),
        )
        tasks.forEach { task ->
            when {
                task.done -> buckets.getValue("已完成") += task
                task.dueDate == null -> buckets.getValue("无日期") += task
                task.dueDate < today -> buckets.getValue("逾期") += task
                task.dueDate == today -> buckets.getValue("今天") += task
                task.dueDate == today + 1 -> buckets.getValue("明天") += task
                task.dueDate <= weekEnd -> buckets.getValue("本周") += task
                else -> buckets.getValue("以后") += task
            }
        }
        return buckets.map { (title, list) ->
            TaskGroup(title, list.sortedWith(compareBy({ it.done }, { it.dueTime ?: Int.MAX_VALUE }, { it.position })))
        }.filter { it.tasks.isNotEmpty() }
    }
}
