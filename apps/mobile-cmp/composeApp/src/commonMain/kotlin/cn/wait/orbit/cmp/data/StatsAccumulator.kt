package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.isoDayNumber
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.datetime.LocalDate

/**
 * 统计增量累加器（进程内派生，不持久化、不进同步）。
 *
 * 字段口径与 [StatsCalc.aggregate] 逐项一致，供仓库在任务同序更新时 O(变更数)
 * 维护；`toSummary` 只遍历完成日直方图（通常 ≤ 数年天数）而不扫描任务表。
 */
internal class StatsAccumulator private constructor(
    val aliveCount: Int,
    val doneCount: Int,
    val openCount: Int,
    private val projectOpen: Map<Long?, Int>,
    private val projectDone: Map<Long?, Int>,
    private val projectOrder: List<Long?>,
    private val priorityOpen: IntArray,
    private val priorityDone: IntArray,
    private val weekdayDone: IntArray,
    private val doneDays: Map<Int, Int>,
) {
    fun applyDelta(
        removed: List<Task>,
        added: List<Task>,
    ): StatsAccumulator {
        if (removed.isEmpty() && added.isEmpty()) return this
        val nextProjectOpen = HashMap(projectOpen)
        val nextProjectDone = HashMap(projectDone)
        val nextProjectOrder = ArrayList(projectOrder)
        val nextPriorityOpen = priorityOpen.copyOf()
        val nextPriorityDone = priorityDone.copyOf()
        val nextWeekdayDone = weekdayDone.copyOf()
        val nextDoneDays = HashMap(doneDays)
        var alive = aliveCount
        var done = doneCount
        var open = openCount

        fun addTask(task: Task) {
            if (task.inTrash) return
            alive++
            val pid = task.projectId
            if (pid !in nextProjectOrder) nextProjectOrder += pid
            if (task.done) {
                done++
                nextProjectDone[pid] = (nextProjectDone[pid] ?: 0) + 1
                if (task.priority in 0..5) nextPriorityDone[task.priority]++
                val day = task.doneAt ?: return
                nextDoneDays[day] = (nextDoneDays[day] ?: 0) + 1
                val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                if (weekday in 0..6) nextWeekdayDone[weekday]++
            } else {
                open++
                nextProjectOpen[pid] = (nextProjectOpen[pid] ?: 0) + 1
                if (task.priority in 0..5) nextPriorityOpen[task.priority]++
            }
        }

        fun removeTask(task: Task) {
            if (task.inTrash) return
            alive--
            val pid = task.projectId
            if (task.done) {
                done--
                val left = (nextProjectDone[pid] ?: 0) - 1
                if (left > 0) nextProjectDone[pid] = left else nextProjectDone.remove(pid)
                if (task.priority in 0..5 && nextPriorityDone[task.priority] > 0) nextPriorityDone[task.priority]--
                val day = task.doneAt
                if (day != null) {
                    val daysLeft = (nextDoneDays[day] ?: 0) - 1
                    if (daysLeft > 0) nextDoneDays[day] = daysLeft else nextDoneDays.remove(day)
                    val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                    if (weekday in 0..6 && nextWeekdayDone[weekday] > 0) nextWeekdayDone[weekday]--
                }
            } else {
                open--
                val left = (nextProjectOpen[pid] ?: 0) - 1
                if (left > 0) nextProjectOpen[pid] = left else nextProjectOpen.remove(pid)
                if (task.priority in 0..5 && nextPriorityOpen[task.priority] > 0) nextPriorityOpen[task.priority]--
            }
            if (pid != null && (nextProjectOpen[pid] ?: 0) + (nextProjectDone[pid] ?: 0) == 0) {
                nextProjectOrder.remove(pid)
            }
        }

        removed.forEach(::removeTask)
        added.forEach(::addTask)
        return StatsAccumulator(
            aliveCount = alive,
            doneCount = done,
            openCount = open,
            projectOpen = nextProjectOpen,
            projectDone = nextProjectDone,
            projectOrder = nextProjectOrder,
            priorityOpen = nextPriorityOpen,
            priorityDone = nextPriorityDone,
            weekdayDone = nextWeekdayDone,
            doneDays = nextDoneDays,
        )
    }

    fun toSummary(
        projects: List<Project>,
        year: Int,
        today: LocalDate,
    ): StatsSummary {
        val todayDay = today.epochDay()
        val heatmap = HashMap<Int, Int>()
        val heatmapStart = if (year == today.year) todayDay - 364 else LocalDate(year, 1, 1).epochDay()
        val heatmapEnd = if (year == today.year) todayDay else LocalDate(year + 1, 1, 1).epochDay() - 1
        var doneLast7 = 0
        var doneLast30 = 0
        val years = HashSet<Int>()
        for ((day, count) in doneDays) {
            if (day in heatmapStart..heatmapEnd) heatmap[day] = count
            if (day in (todayDay - 6)..todayDay) doneLast7 += count
            if (day in (todayDay - 29)..todayDay) doneLast30 += count
            val y = dateFromEpochDay(day).year
            if (y in 1900..today.year) years += y
        }
        if (today.year in 1900..today.year) years += today.year

        var cursor = todayDay
        if (!doneDays.containsKey(cursor)) cursor -= 1
        var streak = 0
        while (doneDays.containsKey(cursor)) {
            streak++
            cursor--
        }
        var bestStreak = 0
        var run = 0
        var previous: Int? = null
        for (day in doneDays.keys.sorted()) {
            run = if (previous != null && day == previous + 1) run + 1 else 1
            bestStreak = maxOf(bestStreak, run)
            previous = day
        }

        val projectsById = projects.associateBy { it.id }
        val byProject =
            projectOrder
                .mapNotNull { pid ->
                    val open = projectOpen[pid] ?: 0
                    val done = projectDone[pid] ?: 0
                    if (open + done == 0) {
                        null
                    } else {
                        val project = projectsById[pid]
                        DistributionSlice(
                            label = project?.title ?: "未分组",
                            value = open,
                            colorHex = project?.hexColor ?: "#9CA3AF",
                            done = done,
                        )
                    }
                }.sortedByDescending { it.value + it.done }

        val priorityDist =
            (0..5).map { level ->
                DistributionSlice(
                    label = Priority.labels[level],
                    value = priorityOpen[level],
                    colorHex = Priority.colors[level],
                    done = priorityDone[level],
                )
            }
        val weekdayNames = listOf("周一", "周二", "周三", "周四", "周五", "周六", "周日")
        val weekdayDist =
            weekdayNames.mapIndexed { index, name ->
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
            availableYears = years.sorted().ifEmpty { listOf(today.year) },
            heatmap = heatmap,
            heatmapStart = heatmapStart,
            heatmapEnd = heatmapEnd,
            projectDist = byProject,
            priorityDist = priorityDist,
            weekdayDist = weekdayDist,
        )
    }

    companion object {
        fun fromTasks(tasks: List<Task>): StatsAccumulator {
            val projectOpen = HashMap<Long?, Int>()
            val projectDone = HashMap<Long?, Int>()
            val projectOrder = ArrayList<Long?>()
            val priorityOpen = IntArray(6)
            val priorityDone = IntArray(6)
            val weekdayDone = IntArray(7)
            val doneDays = HashMap<Int, Int>()
            var alive = 0
            var done = 0
            var open = 0
            for (task in tasks) {
                if (task.inTrash) continue
                alive++
                val pid = task.projectId
                if (pid !in projectOrder) projectOrder += pid
                if (task.done) {
                    done++
                    projectDone[pid] = (projectDone[pid] ?: 0) + 1
                    if (task.priority in 0..5) priorityDone[task.priority]++
                    val day = task.doneAt ?: continue
                    doneDays[day] = (doneDays[day] ?: 0) + 1
                    val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                    if (weekday in 0..6) weekdayDone[weekday]++
                } else {
                    open++
                    projectOpen[pid] = (projectOpen[pid] ?: 0) + 1
                    if (task.priority in 0..5) priorityOpen[task.priority]++
                }
            }
            return StatsAccumulator(
                aliveCount = alive,
                doneCount = done,
                openCount = open,
                projectOpen = projectOpen,
                projectDone = projectDone,
                projectOrder = projectOrder,
                priorityOpen = priorityOpen,
                priorityDone = priorityDone,
                weekdayDone = weekdayDone,
                doneDays = doneDays,
            )
        }
    }
}
