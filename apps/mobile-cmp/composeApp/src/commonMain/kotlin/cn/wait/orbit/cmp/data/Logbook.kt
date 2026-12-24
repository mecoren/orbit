package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/** Logbook 顶部摘要：累计完成数、活跃天数、最近完成日（epochDay；无完成记 null）。 */
data class LogbookSummary(
    val total: Int,
    val activeDays: Int,
    val latestDay: Int?,
)

/**
 * Logbook 纯过滤：只保留已完成且未进回收站的任务；项目/时间范围可叠加。
 * 完成日口径与 [TaskGrouping.groupDoneByDay] 一致（doneAt 优先，缺省回 createdAt）。
 */
fun filterLogbook(
    tasks: List<Task>,
    todayDay: Int,
    rangeDays: Int? = null,
    projectId: Long? = null,
): List<Task> {
    val since = rangeDays?.let { todayDay - it.coerceAtLeast(1) + 1 }
    return tasks.filter { task ->
        task.done &&
            !task.inTrash &&
            (projectId == null || task.projectId == projectId) &&
            (since == null || task.doneDay() >= since)
    }
}

fun summarizeLogbook(tasks: List<Task>): LogbookSummary {
    val days = tasks.mapTo(HashSet()) { it.doneDay() }
    return LogbookSummary(
        total = tasks.size,
        activeDays = days.size,
        latestDay = days.maxOrNull(),
    )
}

private fun Task.doneDay(): Int = doneAt ?: createdAt
