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
    private val doneByYear: Map<Int, Int>,
    private val openDueByDay: Map<Int, Int>,
    private val openNoDue: Int,
    private val openWithDue: Int,
    private val openFavorite: Int,
    private val openMyDayByDay: Map<Int, Int>,
    private val dueLoadByDay: Map<Int, Int>,
) {
    /** 今日上下文条：完成数与今日已排时长直接来自增量直方图，O(1)。 */
    fun todaySummary(today: Int): TodaySummary =
        TodaySummary(
            doneToday = doneDays[today] ?: 0,
            loadMinutes = dueLoadByDay[today] ?: 0,
        )

    /** 年度完成数（年视图头）：直方图 O(1)。 */
    fun doneCountInYear(year: Int): Int = doneByYear[year] ?: 0

    /** 未分组未完成数（侧栏未分组行计数）：projectOpen 直方图 O(1)。 */
    fun ungroupedOpenCount(): Int = projectOpen[null] ?: 0

    /**
     * 根装配 O(1) 摘要（第四十八轮）：今日待办数/今日完成/摘要正文只读
     * `openDueByDay` / `doneDays` 直方图（键数为截止日种类数，远小于任务数），不扫描任务表。
     */
    fun homeSummary(today: Int): HomeSummary {
        val dueToday = openDueByDay[today] ?: 0
        var overdue = 0
        for ((day, count) in openDueByDay) {
            if (day < today) overdue += count
        }
        val doneToday = doneDays[today] ?: 0
        return HomeSummary(
            todayActionCount = overdue + dueToday,
            digestBody = AppInsightsCalc.digestBody(dueToday, overdue, doneToday),
            dueToday = dueToday,
            overdue = overdue,
            doneToday = doneToday,
        )
    }

    /** 快捷视图计数：只读直方图（截止日键数级），不扫描任务表。 */
    fun quickViewCounts(
        views: List<cn.wait.orbit.cmp.data.model.QuickView>,
        today: Int,
    ): Map<cn.wait.orbit.cmp.data.model.QuickView, Int> {
        if (views.isEmpty()) return emptyMap()
        var dueLeToday = 0
        var dueLeWeek = 0
        val needsDue = views.any {
            it == cn.wait.orbit.cmp.data.model.QuickView.TODAY ||
                it == cn.wait.orbit.cmp.data.model.QuickView.NEXT_7_DAYS
        }
        if (needsDue) {
            for ((day, count) in openDueByDay) {
                if (day <= today) dueLeToday += count
                if (day <= today + 6) dueLeWeek += count
            }
        }
        val out = LinkedHashMap<cn.wait.orbit.cmp.data.model.QuickView, Int>(views.size * 2)
        for (view in views) {
            out[view] =
                when (view) {
                    cn.wait.orbit.cmp.data.model.QuickView.MY_DAY -> openMyDayByDay[today] ?: 0
                    cn.wait.orbit.cmp.data.model.QuickView.TODAY -> dueLeToday
                    cn.wait.orbit.cmp.data.model.QuickView.UPCOMING -> openWithDue
                    cn.wait.orbit.cmp.data.model.QuickView.NEXT_7_DAYS -> dueLeWeek
                    cn.wait.orbit.cmp.data.model.QuickView.ALL,
                    cn.wait.orbit.cmp.data.model.QuickView.OPEN,
                    -> openCount
                    cn.wait.orbit.cmp.data.model.QuickView.DONE -> doneCount
                    cn.wait.orbit.cmp.data.model.QuickView.FAVORITE -> openFavorite
                    cn.wait.orbit.cmp.data.model.QuickView.NO_DATE -> openNoDue
                }
        }
        return out
    }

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
        val nextDoneByYear = HashMap(doneByYear)
        val nextOpenDueByDay = HashMap(openDueByDay)
        val nextOpenMyDayByDay = HashMap(openMyDayByDay)
        val nextDueLoadByDay = HashMap(dueLoadByDay)
        var openNoDue = this.openNoDue
        var openWithDue = this.openWithDue
        var openFavorite = this.openFavorite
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
                val year = dateFromEpochDay(day).year
                nextDoneByYear[year] = (nextDoneByYear[year] ?: 0) + 1
                val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                if (weekday in 0..6) nextWeekdayDone[weekday]++
            } else {
                open++
                nextProjectOpen[pid] = (nextProjectOpen[pid] ?: 0) + 1
                if (task.priority in 0..5) nextPriorityOpen[task.priority]++
                val due = task.dueDate
                if (due == null) {
                    openNoDue++
                } else {
                    openWithDue++
                    nextOpenDueByDay[due] = (nextOpenDueByDay[due] ?: 0) + 1
                    val load = (task.durationMinutes ?: 0).coerceAtLeast(0)
                    if (load > 0) nextDueLoadByDay[due] = (nextDueLoadByDay[due] ?: 0) + load
                }
                if (task.favorite) openFavorite++
                task.myDayDate?.let { day -> nextOpenMyDayByDay[day] = (nextOpenMyDayByDay[day] ?: 0) + 1 }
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
                    val year = dateFromEpochDay(day).year
                    val yearLeft = (nextDoneByYear[year] ?: 0) - 1
                    if (yearLeft > 0) nextDoneByYear[year] = yearLeft else nextDoneByYear.remove(year)
                    val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                    if (weekday in 0..6 && nextWeekdayDone[weekday] > 0) nextWeekdayDone[weekday]--
                }
            } else {
                open--
                val left = (nextProjectOpen[pid] ?: 0) - 1
                if (left > 0) nextProjectOpen[pid] = left else nextProjectOpen.remove(pid)
                if (task.priority in 0..5 && nextPriorityOpen[task.priority] > 0) nextPriorityOpen[task.priority]--
                val due = task.dueDate
                if (due == null) {
                    openNoDue--
                } else {
                    openWithDue--
                    val dueLeft = (nextOpenDueByDay[due] ?: 0) - 1
                    if (dueLeft > 0) nextOpenDueByDay[due] = dueLeft else nextOpenDueByDay.remove(due)
                    val load = (task.durationMinutes ?: 0).coerceAtLeast(0)
                    if (load > 0) {
                        val loadLeft = (nextDueLoadByDay[due] ?: 0) - load
                        if (loadLeft > 0) nextDueLoadByDay[due] = loadLeft else nextDueLoadByDay.remove(due)
                    }
                }
                if (task.favorite && openFavorite > 0) openFavorite--
                task.myDayDate?.let { day ->
                    val dayLeft = (nextOpenMyDayByDay[day] ?: 0) - 1
                    if (dayLeft > 0) nextOpenMyDayByDay[day] = dayLeft else nextOpenMyDayByDay.remove(day)
                }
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
            doneByYear = nextDoneByYear,
            openDueByDay = nextOpenDueByDay,
            openNoDue = openNoDue,
            openWithDue = openWithDue,
            openFavorite = openFavorite,
            openMyDayByDay = nextOpenMyDayByDay,
            dueLoadByDay = nextDueLoadByDay,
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
            val doneByYear = HashMap<Int, Int>()
            val openDueByDay = HashMap<Int, Int>()
            val openMyDayByDay = HashMap<Int, Int>()
            val dueLoadByDay = HashMap<Int, Int>()
            var openNoDue = 0
            var openWithDue = 0
            var openFavorite = 0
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
                    val year = dateFromEpochDay(day).year
                    doneByYear[year] = (doneByYear[year] ?: 0) + 1
                    val weekday = dateFromEpochDay(day).dayOfWeek.isoDayNumber - 1
                    if (weekday in 0..6) weekdayDone[weekday]++
                } else {
                    open++
                    projectOpen[pid] = (projectOpen[pid] ?: 0) + 1
                    if (task.priority in 0..5) priorityOpen[task.priority]++
                    val due = task.dueDate
                    if (due == null) {
                        openNoDue++
                    } else {
                        openWithDue++
                        openDueByDay[due] = (openDueByDay[due] ?: 0) + 1
                        val load = (task.durationMinutes ?: 0).coerceAtLeast(0)
                        if (load > 0) dueLoadByDay[due] = (dueLoadByDay[due] ?: 0) + load
                    }
                    if (task.favorite) openFavorite++
                    task.myDayDate?.let { day -> openMyDayByDay[day] = (openMyDayByDay[day] ?: 0) + 1 }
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
                doneByYear = doneByYear,
                openDueByDay = openDueByDay,
                openNoDue = openNoDue,
                openWithDue = openWithDue,
                openFavorite = openFavorite,
                openMyDayByDay = openMyDayByDay,
                dueLoadByDay = dueLoadByDay,
            )
        }
    }
}
