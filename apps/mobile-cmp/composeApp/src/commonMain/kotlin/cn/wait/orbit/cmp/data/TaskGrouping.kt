package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.datetime.LocalDate

/**
 * 列表分组：逾期 / 今天 / 明天 / 本周 / 以后 / 无日期 / 已完成。
 *
 * 「计划内」用 [groupPlanned]（先前/今天/明天/稍后），「已完成」用
 * [groupDoneByDay]（按完成日倒序分组）；其他视图用 [group]。
 */
data class TaskGroup(val title: String, val tasks: List<Task>)

/** 计划内四段折叠键（对齐 Flutter `todo_planned_collapsed`：逗号分隔枚举名，默认全展开）。 */
object PlannedGroups {
    data class Bucket(val key: String, val title: String)

    val buckets = listOf(
        Bucket("earlier", "先前"),
        Bucket("today", "今天"),
        Bucket("tomorrow", "明天"),
        Bucket("later", "稍后"),
    )

    fun keyForTitle(title: String): String? = buckets.firstOrNull { it.title == title }?.key

    fun parse(raw: String): Set<String> {
        val valid = buckets.map { it.key }.toSet()
        return raw.split(',').map { it.trim() }.filter { it in valid }.toSet()
    }

    fun encode(keys: Set<String>): String = buckets.map { it.key }.filter { it in keys }.joinToString(",")

    fun toggle(raw: String, key: String): String {
        val current = parse(raw)
        val next = if (key in current) current - key else current + key
        return encode(next)
    }
}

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

    /**
     * 计划内四桶（Flutter `paged_query` 口径）：先前（逾期）/ 今天 / 明天 / 稍后。
     * 空桶省略，固定顺序；组内按「截止日+时刻」复合键升序、position 升序、创建日倒序。
     */
    fun groupPlanned(tasks: List<Task>, today: Int = todayLocal().epochDay()): List<TaskGroup> {
        val buckets = linkedMapOf(
            "先前" to mutableListOf<Task>(),
            "今天" to mutableListOf<Task>(),
            "明天" to mutableListOf<Task>(),
            "稍后" to mutableListOf<Task>(),
        )
        tasks.filter { !it.done && it.dueDate != null }.forEach { task ->
            val due = task.dueDate!!
            when {
                due < today -> buckets.getValue("先前") += task
                due == today -> buckets.getValue("今天") += task
                due == today + 1 -> buckets.getValue("明天") += task
                else -> buckets.getValue("稍后") += task
            }
        }
        return buckets.map { (title, list) ->
            TaskGroup(
                title,
                list.sortedWith(
                    compareBy<Task> { task ->
                        task.dueDate?.let { it * 1440 + (task.dueTime ?: 0) } ?: Int.MAX_VALUE
                    }
                        .thenBy { it.position }
                        .thenByDescending { it.createdAt },
                ),
            )
        }.filter { it.tasks.isNotEmpty() }
    }

    /**
     * 已完成按本地完成日分组（Flutter Logbook 口径）：组按日期倒序，
     * 组内按完成时间倒序；标题为「今天」或「M月D日 周X」。
     */
    fun groupDoneByDay(tasks: List<Task>, today: LocalDate = todayLocal()): List<TaskGroup> {
        return tasks.filter { it.done }
            .groupBy { it.doneAt ?: it.createdAt }
            .toSortedMap(compareByDescending { it })
            .map { (day, list) ->
                val date = dateFromEpochDay(day)
                val title = if (day == today.epochDay()) {
                    "今天"
                } else {
                    "${date.month.number}月${date.day}日 ${date.weekdayText()}"
                }
                TaskGroup(
                    title,
                    list.sortedWith(
                        compareByDescending<Task> { it.doneAt ?: 0 }.thenByDescending { it.createdAt },
                    ),
                )
            }
    }
}
