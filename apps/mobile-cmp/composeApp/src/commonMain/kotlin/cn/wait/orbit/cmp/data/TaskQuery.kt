package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus

/**
 * 任务列表筛选/排序纯函数（对齐 Flutter `task_logic.dart` 口径）。
 *
 * 今天是「逾期 + 今天到期 + 我的一天」的合并视图；已完成任务默认隐藏，
 * 但「已完成」快捷视图强制只看完成项。排序在过滤之后进行，手动档按
 * position 升序，其余档位以截止日期为稳定兜底。
 */
object TaskQuery {

    fun matchesSpec(
        task: Task,
        spec: TaskListSpec,
        projectIds: Set<Long>,
        today: Int = todayLocal().epochDay(),
    ): Boolean {
        if (task.inTrash) return false
        if (spec.projectId != null) {
            if (task.projectId != spec.projectId) return false
        } else if (spec.ungrouped) {
            if (task.projectId != null && task.projectId in projectIds) return false
        }
        val view = spec.quickView ?: return true
        return when (view) {
            QuickView.MY_DAY -> !task.done && task.myDayDate == today
            QuickView.TODAY -> !task.done && task.dueDate != null && task.dueDate <= today
            // 计划内：所有有截止日的未完成任务（含逾期与今天），按 先前/今天/明天/稍后 分组。
            QuickView.UPCOMING -> !task.done && task.dueDate != null
            QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null &&
                task.dueDate in today..(today + 6)
            QuickView.ALL -> true
            QuickView.OPEN -> !task.done
            QuickView.DONE -> task.done
            QuickView.FAVORITE -> !task.done && task.favorite
            QuickView.NO_DATE -> !task.done && task.dueDate == null
        }
    }

    fun filter(tasks: List<Task>, spec: TaskListSpec, options: TaskListOptions, projectIds: Set<Long>): List<Task> {
        val today = todayLocal().epochDay()
        return tasks.asSequence()
            .filter { matchesSpec(it, spec, projectIds, today) }
            .filter { spec.conditions == null || matchesConditions(it, spec.conditions, today) }
            .filter { task ->
                when {
                    spec.quickView == QuickView.DONE -> true
                    !options.hideCompleted -> true
                    else -> !task.done
                }
            }
            .filter { options.statusFilter.isEmpty() || it.status in options.statusFilter }
            .filter { options.priorityFilter.isEmpty() || it.priority in options.priorityFilter }
            .filter { options.labelFilter.isEmpty() || it.labelIds.any(options.labelFilter::contains) }
            .filter { options.keyword.isBlank() || it.title.contains(options.keyword, ignoreCase = true) }
            .sortedWith(comparator(spec, options, today))
            .toList()
    }

    private fun comparator(spec: TaskListSpec, options: TaskListOptions, today: Int): Comparator<Task> {
        val direction = if (options.sortDirection == SortDirection.DESC) -1 else 1
        if (spec.quickView == QuickView.TODAY) {
            // 今天视图固定分组：逾期在前、今天在后，组内按优先级/时刻。
            return compareBy<Task> { it.dueDate ?: Int.MAX_VALUE }
                .thenBy { it.done }
                .thenByDescending { it.priority }
                .thenBy { it.dueTime ?: Int.MAX_VALUE }
                .thenBy { it.position }
        }
        val base: Comparator<Task> = when (options.sortKey) {
            SortKey.MANUAL -> compareBy { it.position }
            SortKey.DUE -> compareBy<Task> { it.dueDate == null }.thenBy { it.dueDate ?: Int.MAX_VALUE }
            SortKey.PRIORITY -> compareByDescending<Task> { it.priority }
            SortKey.TITLE -> compareBy { it.title.lowercase() }
            SortKey.CREATED -> compareBy { it.createdAt }
        }
        val themed = base.thenBy { it.done }
        if (spec.quickView == QuickView.DONE) {
            return compareByDescending<Task> { it.doneAt ?: 0 }.thenBy { it.title }
        }
        if (options.sortKey == SortKey.MANUAL) return base
        return if (direction < 0) themed.reversed() else themed.thenBy { it.position }
    }

    /** 今天视图分两段：逾期 / 今天（含无日期但「我的一天」）。 */
    fun splitToday(tasks: List<Task>, today: Int = todayLocal().epochDay()): Pair<List<Task>, List<Task>> {
        val overdue = tasks.filter { !it.done && it.dueDate != null && it.dueDate < today }
        val todayTasks = tasks.filter {
            !it.done && ((it.dueDate != null && it.dueDate >= today) || it.myDayDate == today)
        }
        return overdue to todayTasks
    }

    /** 保存筛选器 / 高级筛选条件匹配（全部维度 AND）。 */
    fun matchesConditions(
        task: Task,
        c: cn.wait.orbit.cmp.data.model.TaskFilterConditions,
        today: Int = todayLocal().epochDay(),
    ): Boolean {
        if (task.inTrash) return false
        if (c.keyword.isNotBlank() && !task.title.contains(c.keyword, true) &&
            task.description?.contains(c.keyword, true) != true) return false
        if (c.statuses.isNotEmpty() && task.status !in c.statuses) return false
        if (c.priorities.isNotEmpty() && task.priority !in c.priorities) return false
        if (c.projectIds.isNotEmpty() && task.projectId !in c.projectIds) return false
        if (c.labelIds.isNotEmpty() && task.labelIds.none(c.labelIds::contains)) return false
        if (c.favoriteOnly && !task.favorite) return false
        if (c.myDayOnly && task.myDayDate != today) return false
        if (c.hasReminder && task.reminders.isEmpty()) return false
        if (c.hasAttachment && task.attachments.isEmpty()) return false
        val days = c.dueWithinDays
        if (days != null) {
            val due = task.dueDate ?: return false
            if (due > today + days) return false
        }
        // 绝对日期区间：due_from 含 / due_until 不含；created/done 为下限（对齐 Flutter）。
        c.dueFromMs?.let { from ->
            val due = task.dueDate ?: return false
            if (due < epochDayOfMillis(from)) return false
        }
        c.dueUntilMs?.let { until ->
            val due = task.dueDate ?: return false
            if (due >= epochDayOfMillis(until)) return false
        }
        c.createdFromMs?.let { from ->
            if (task.createdAt < epochDayOfMillis(from)) return false
        }
        c.doneFromMs?.let { from ->
            if (!task.done) return false
            val doneAt = task.doneAt ?: return false
            if (doneAt < epochDayOfMillis(from)) return false
        }
        if (!c.includeNoDate && task.dueDate == null && c.dueWithinDays != null) return false
        return true
    }

    fun countFor(view: QuickView, tasks: List<Task>, today: Int = todayLocal().epochDay()): Int {
        return tasks.count { task ->
            if (task.inTrash) return@count false
            when (view) {
                QuickView.MY_DAY -> !task.done && task.myDayDate == today
                QuickView.TODAY -> !task.done && task.dueDate != null && task.dueDate <= today
                QuickView.UPCOMING -> !task.done && task.dueDate != null && task.dueDate > today
                QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null && task.dueDate in today..(today + 6)
                QuickView.ALL -> true
                QuickView.OPEN -> !task.done
                QuickView.DONE -> task.status == TaskStatus.DONE
                QuickView.FAVORITE -> !task.done && task.favorite
                QuickView.NO_DATE -> !task.done && task.dueDate == null
            }
        }
    }

    /** 侧栏九视图计数：一次遍历同时累计（替代 9 次全量扫描）。 */
    fun countAll(views: List<QuickView>, tasks: List<Task>, today: Int = todayLocal().epochDay()): Map<QuickView, Int> {
        val counts = views.associateWith { 0 }.toMutableMap()
        for (task in tasks) {
            if (task.inTrash) continue
            for (view in views) {
                val hit = when (view) {
                    QuickView.MY_DAY -> !task.done && task.myDayDate == today
                    QuickView.TODAY -> !task.done && task.dueDate != null && task.dueDate <= today
                    QuickView.UPCOMING -> !task.done && task.dueDate != null && task.dueDate > today
                    QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null && task.dueDate in today..(today + 6)
                    QuickView.ALL -> true
                    QuickView.OPEN -> !task.done
                    QuickView.DONE -> task.status == TaskStatus.DONE
                    QuickView.FAVORITE -> !task.done && task.favorite
                    QuickView.NO_DATE -> !task.done && task.dueDate == null
                }
                if (hit) counts[view] = counts.getValue(view) + 1
            }
        }
        return counts
    }
}

/** 四象限分组（重要 = 优先级≥3；紧急 = 截止≤今天，对齐 Flutter groupEisenhower）。 */
enum class EisenhowerQuadrant(val label: String, val accentHex: String) {
    URGENT_IMPORTANT("重要且紧急", "#EF4444"),
    IMPORTANT_NOT_URGENT("重要不紧急", "#F59E0B"),
    URGENT_NOT_IMPORTANT("不重要但紧急", "#3B82F6"),
    NEITHER("不重要不紧急", "#22C55E"),
}

fun groupEisenhower(tasks: List<Task>): Map<EisenhowerQuadrant, List<Task>> {
    val today = todayLocal().epochDay()
    val buckets = EisenhowerQuadrant.entries.associateWith { mutableListOf<Task>() }
    tasks.filter { !it.done && !it.inTrash }.forEach { task ->
        val urgent = task.dueDate != null && task.dueDate <= today
        val important = task.priority >= 3
        val quadrant = when {
            urgent && important -> EisenhowerQuadrant.URGENT_IMPORTANT
            !urgent && important -> EisenhowerQuadrant.IMPORTANT_NOT_URGENT
            urgent -> EisenhowerQuadrant.URGENT_NOT_IMPORTANT
            else -> EisenhowerQuadrant.NEITHER
        }
        buckets.getValue(quadrant).add(task)
    }
    return buckets.mapValues { (_, list) ->
        list.sortedWith(compareByDescending<Task> { it.priority }.thenBy { it.dueDate ?: Int.MAX_VALUE })
    }
}

/** 优先级色板与文案（Flutter priorityColorHex / priorityLabel 原值）。 */
object Priority {
    val colors = listOf("#D1D5DB", "#6B7280", "#3B82F6", "#F59E0B", "#EF4444", "#DC2626")
    val labels = listOf("无", "低", "中", "高", "紧急", "立即处理")

    fun color(priority: Int): String = colors.getOrElse(priority) { colors[0] }
    fun label(priority: Int): String = labels.getOrElse(priority) { labels[0] }
    fun ringColor(priority: Int): String? = if (priority <= 0) null else color(priority)
}
