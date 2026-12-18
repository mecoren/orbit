package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.datetime.LocalDate

data class DistributionSlice(
    val label: String,
    /** 未完成数（双段条的弱化段）。 */
    val value: Int,
    val colorHex: String,
    /** 已完成数（双段条的实心段）。 */
    val done: Int = 0,
)

data class StatsSummary(
    val total: Int,
    val done: Int,
    val pending: Int,
    val doneLast7: Int,
    val doneLast30: Int,
    val streak: Int,
    val bestStreak: Int,
    val doneToday: Boolean,
    val year: Int,
    val availableYears: List<Int>,
    val heatmap: Map<Int, Int>,
    /** 热力图窗口（当前年 = 今天往前 364 天滚动窗；历史年 = 自然年，对齐 Flutter）。 */
    val heatmapStart: Int,
    val heatmapEnd: Int,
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
 * 历史最长按全部完成日的最长连续段计算；分布卡同时给出「已完成/未完成」
 * 双段（项目色/优先级色为行色）。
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
        // 当前年是「今天往前 364 天」的滚动窗口（可能跨到上一年），历史年是完整自然年。
        val heatmapStart = if (year == today.year) todayDay - 364 else LocalDate(year, 1, 1).epochDay()
        val heatmapEnd = if (year == today.year) todayDay else LocalDate(year + 1, 1, 1).epochDay() - 1
        doneTasks.forEach { task ->
            val day = task.doneAt ?: return@forEach
            if (day in heatmapStart..heatmapEnd) heatmap[day] = (heatmap[day] ?: 0) + 1
        }

        val doneDays = doneTasks.mapNotNull { it.doneAt }.toSet()
        var cursor = todayDay
        if (cursor !in doneDays) cursor -= 1
        var streak = 0
        while (cursor in doneDays) {
            streak++
            cursor--
        }

        var bestStreak = 0
        var run = 0
        var previous: Int? = null
        for (day in doneDays.sorted()) {
            run = if (previous != null && day == previous + 1) run + 1 else 1
            bestStreak = maxOf(bestStreak, run)
            previous = day
        }

        // 有完成记录的年份 + 当前年（热力图年份选择只给有意义且可回看的年份）。
        val availableYears = (doneDays.map { dateFromEpochDay(it).year } + today.year)
            .distinct()
            .sorted()

        // 项目分布：已完成与未完成都要计入（Flutter 双段条口径）。
        val projectIds = (openTasks.map { it.projectId } + doneTasks.map { it.projectId }).distinct()
        val byProject = projectIds.map { projectId ->
            val project = projects.firstOrNull { it.id == projectId }
            DistributionSlice(
                label = project?.title ?: "未分组",
                value = openTasks.count { it.projectId == projectId },
                colorHex = project?.hexColor ?: "#9CA3AF",
                done = doneTasks.count { it.projectId == projectId },
            )
        }
            .filter { it.value + it.done > 0 }
            .sortedByDescending { it.value + it.done }

        val priorityDist = (0..5).map { level ->
            DistributionSlice(
                label = Priority.labels[level],
                value = openTasks.count { it.priority == level },
                colorHex = Priority.colors[level],
                done = doneTasks.count { it.priority == level },
            )
        }

        val weekdayNames = listOf("周一", "周二", "周三", "周四", "周五", "周六", "周日")
        val weekdayDist = weekdayNames.mapIndexed { index, name ->
            DistributionSlice(
                label = name,
                value = 0,
                colorHex = "#3B82F6",
                done = doneTasks.count { task ->
                    task.doneAt?.let { dateFromEpochDay(it).dayOfWeek.isoDayNumber == index + 1 } == true
                },
            )
        }

        return StatsSummary(
            total = alive.size,
            done = doneTasks.size,
            pending = openTasks.size,
            doneLast7 = doneTasks.count { it.doneAt != null && it.doneAt in (todayDay - 6)..todayDay },
            doneLast30 = doneTasks.count { it.doneAt != null && it.doneAt in (todayDay - 29)..todayDay },
            streak = streak,
            bestStreak = bestStreak,
            doneToday = todayDay in doneDays,
            year = year,
            availableYears = availableYears.ifEmpty { listOf(today.year) },
            heatmap = heatmap,
            heatmapStart = heatmapStart,
            heatmapEnd = heatmapEnd,
            projectDist = byProject,
            priorityDist = priorityDist,
            weekdayDist = weekdayDist,
        )
    }
}
