package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.platform.WidgetItem
import cn.wait.orbit.cmp.core.platform.WidgetSnapshot
import cn.wait.orbit.cmp.data.model.Task

/** 根装配多路摘要：今日角标、每日摘要正文、桌面小组件快照，一次扫描产出。 */
data class AppInsights(
    val todayActionCount: Int,
    val digestBody: String,
    val widgetSnapshot: WidgetSnapshot,
)

/** 根装配 O(1) 计数/摘要（第四十八轮）：由 [StatsAccumulator] 直方图直接产出，不扫描任务表。 */
data class HomeSummary(
    val todayActionCount: Int,
    val digestBody: String,
    val dueToday: Int,
    val overdue: Int,
    val doneToday: Int,
)

object AppInsightsCalc {
    /** 每日摘要正文（全表扫描与增量直方图共用同一文案口径）。 */
    fun digestBody(
        dueToday: Int,
        overdue: Int,
        doneToday: Int,
    ): String =
        if (dueToday == 0 && overdue == 0) {
            "今天没有待办，休息一下吧"
        } else {
            buildString {
                append("今日 ").append(dueToday).append(" 项")
                if (overdue > 0) append(" · 逾期 ").append(overdue).append(" 项")
                if (doneToday > 0) append(" · 已完成 ").append(doneToday).append(" 项")
            }
        }

    fun compute(
        tasks: List<Task>,
        today: Int,
    ): AppInsights {
        var dueToday = 0
        var overdue = 0
        var doneToday = 0
        var todayActionCount = 0
        val widgetDue = ArrayList<Task>(8)
        for (task in tasks) {
            if (task.inTrash) continue
            if (task.done) {
                if (task.doneAt == today) doneToday++
                continue
            }
            val due = task.dueDate ?: continue
            if (due <= today) {
                todayActionCount++
                offerWidget(widgetDue, task)
                if (due == today) dueToday++ else overdue++
            }
        }
        val body = digestBody(dueToday, overdue, doneToday)
        return AppInsights(
            todayActionCount = todayActionCount,
            digestBody = body,
            widgetSnapshot =
                WidgetSnapshot(
                    updatedAt = 0L,
                    count = todayActionCount,
                    items =
                        widgetDue.map {
                            WidgetItem(id = it.id, title = it.title, priority = it.priority, done = it.done)
                        },
                ),
        )
    }

    private fun offerWidget(
        current: ArrayList<Task>,
        task: Task,
    ) {
        if (current.size >= cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder.LIMIT &&
            compareWidget(task, current.last()) >= 0
        ) {
            return
        }
        var index = 0
        while (index < current.size && compareWidget(current[index], task) <= 0) index++
        current.add(index, task)
        if (current.size > cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder.LIMIT) {
            current.removeAt(current.size - 1)
        }
    }

    private fun compareWidget(
        a: Task,
        b: Task,
    ): Int {
        if (a.priority != b.priority) return b.priority.compareTo(a.priority)
        val ad = a.dueDate ?: Int.MAX_VALUE
        val bd = b.dueDate ?: Int.MAX_VALUE
        if (ad != bd) return ad.compareTo(bd)
        return a.id.compareTo(b.id)
    }
}
