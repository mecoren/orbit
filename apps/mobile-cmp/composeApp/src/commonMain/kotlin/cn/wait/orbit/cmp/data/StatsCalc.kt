package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.datetime.LocalDate

data class DistributionSlice(
    val label: String,
    val value: Int,
    val colorHex: String,
)

data class StatsSummary(
    val total: Int,
    val done: Int,
    val pending: Int,
    val doneLast7: Int,
    val doneLast30: Int,
    val streak: Int,
    val year: Int,
    val heatmap: Map<Int, Int>,
    val projectDist: List<DistributionSlice>,
    val priorityDist: List<DistributionSlice>,
    val weekdayDist: List<DistributionSlice>,
) {
    val completionRate: Int get() = if (total == 0) 0 else done * 100 / total
}

/**
 * 统计聚合纯函数（只读，不 emit 事件）。
 *
 * 与 Flutter statsAggregate 口径一致：全部数字按本地日界分桶；连续完成
 * 以「今天或昨天有完成」为活动起点向前数，避免早上还没打卡就显示 0。
 */
object StatsCalc {

    fun aggregate(
        tasks: List<Task>,
        projects: List<Project>,
        year: Int,
        today: LocalDate = cn.wait.orbit.cmp.core.time.todayLocal(),
    ): StatsSummary {
        val alive = tasks.filter { !it.inTrash }
        val doneTasks = alive.filter { it.done && it.doneAt != null }
        val openTasks = alive.filter { !it.done }
        val todayDay = today.epochDay()

        val heatmap = HashMap<Int, Int>()
        val yearStart = LocalDate(year, 1, 1).epochDay()
        val yearEnd = LocalDate(year + 1, 1, 1).epochDay() - 1
        doneTasks.forEach { task ->
            val day = task.doneAt ?: return@forEach
            if (day in yearStart..yearEnd) heatmap[day] = (heatmap[day] ?: 0) + 1
        }

        val doneDays = doneTasks.mapNotNull { it.doneAt }.toSet()
        var cursor = todayDay
        if (cursor !in doneDays) cursor -= 1
        var streak = 0
        while (cursor in doneDays) {
            streak++
            cursor--
        }

        val byProject = openTasks
            .groupBy { it.projectId }
            .map { (projectId, list) ->
                val project = projects.firstOrNull { it.id == projectId }
                DistributionSlice(
                    label = project?.title ?: "未分组",
                    value = list.size,
                    colorHex = project?.hexColor ?: "#9CA3AF",
                )
            }
            .filter { it.value > 0 }
            .sortedByDescending { it.value }

        val priorityDist = (0..5).map { level ->
            DistributionSlice(
                label = Priority.labels[level],
                value = openTasks.count { it.priority == level },
                colorHex = Priority.colors[level],
            )
        }

        val weekdayNames = listOf("周一", "周二", "周三", "周四", "周五", "周六", "周日")
        val weekdayDist = weekdayNames.mapIndexed { index, name ->
            DistributionSlice(
                label = name,
                value = doneTasks.count { task ->
                    task.doneAt?.let { dateFromEpochDay(it).dayOfWeek.isoDayNumber == index + 1 } == true
                },
                colorHex = "#3B82F6",
            )
        }

        return StatsSummary(
            total = alive.size,
            done = doneTasks.size,
            pending = openTasks.size,
            doneLast7 = doneTasks.count { it.doneAt != null && it.doneAt in (todayDay - 6)..todayDay },
            doneLast30 = doneTasks.count { it.doneAt != null && it.doneAt in (todayDay - 29)..todayDay },
            streak = streak,
            year = year,
            heatmap = heatmap,
            projectDist = byProject,
            priorityDist = priorityDist,
            weekdayDist = weekdayDist,
        )
    }
}
