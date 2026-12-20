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
        val todayDay = today.epochDay()
        val heatmap = HashMap<Int, Int>()
        // 当前年是「今天往前 364 天」的滚动窗口（可能跨到上一年），历史年是完整自然年。
        val heatmapStart = if (year == today.year) todayDay - 364 else LocalDate(year, 1, 1).epochDay()
        val heatmapEnd = if (year == today.year) todayDay else LocalDate(year + 1, 1, 1).epochDay() - 1

        // 单遍聚合：任务/项目/优先级/星期/近 7·30 天与热力图同时累计，避免
        // 之前按项目/优先级/星期反复扫描整表（20k 任务下主线程超帧预算）。
        val aliveCount = tasks.count { !it.inTrash }
        var doneCount = 0
        var openCount = 0
        val projectCounts = LinkedHashMap<Long?, IntArray>()
        val priorityOpen = IntArray(6)
        val priorityDone = IntArray(6)
        val weekdayDone = IntArray(7)
        val doneDays = HashSet<Int>()
        var doneLast7 = 0
        var doneLast30 = 0
        for (task in tasks) {
            if (task.inTrash) continue
            if (!task.done) {
                openCount++
                projectCounts.getOrPut(task.projectId) { IntArray(2) }[0]++
                if (task.priority in 0..5) priorityOpen[task.priority]++
                continue
            }
            doneCount++
            projectCounts.getOrPut(task.projectId) { IntArray(2) }[1]++
            if (task.priority in 0..5) priorityDone[task.priority]++
            val day = task.doneAt ?: continue
            doneDays += day
            if (day in heatmapStart..heatmapEnd) heatmap[day] = (heatmap[day] ?: 0) + 1
            if (day in (todayDay - 6)..todayDay) doneLast7++
            if (day in (todayDay - 29)..todayDay) doneLast30++
            val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
            if (weekday in 0..6) weekdayDone[weekday]++
        }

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

        // 有完成记录的年份 + 当前年（对齐 core：限制 1900..=当前年，过滤脏/未来年份）。
        val availableYears = (doneDays.map { dateFromEpochDay(it).year } + today.year)
            .filter { it in 1900..today.year }
            .distinct()
            .sorted()

        // 项目分布：已完成与未完成都要计入（Flutter 双段条口径）。
        val projectsById = projects.associateBy { it.id }
        val byProject = projectCounts.map { (projectId, counts) ->
            val project = projectsById[projectId]
            DistributionSlice(
                label = project?.title ?: "未分组",
                value = counts[0],
                colorHex = project?.hexColor ?: "#9CA3AF",
                done = counts[1],
            )
        }
            .filter { it.value + it.done > 0 }
            .sortedByDescending { it.value + it.done }

        val priorityDist = (0..5).map { level ->
            DistributionSlice(
                label = Priority.labels[level],
                value = priorityOpen[level],
                colorHex = Priority.colors[level],
                done = priorityDone[level],
            )
        }

        val weekdayNames = listOf("周一", "周二", "周三", "周四", "周五", "周六", "周日")
        val weekdayDist = weekdayNames.mapIndexed { index, name ->
            DistributionSlice(
                label = name,
                value = 0,
                colorHex = "#3B82F6",
                done = weekdayDone[index],
            )
        }

        return StatsSummary(
            total = aliveCount,
            done = doneCount,
            pending = openCount,
            doneLast7 = doneLast7,
            doneLast30 = doneLast30,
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
