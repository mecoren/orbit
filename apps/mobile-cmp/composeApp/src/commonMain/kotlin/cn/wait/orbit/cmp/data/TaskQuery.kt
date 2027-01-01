package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.baseDirection
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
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
            // 项目列表聚合父项目 + 全部子孙任务（对齐 Flutter projectIdsWithDescendants）；
            // 调用方传入 scope（含自身）；空集合兼容旧调用口径回落等值匹配。
            val scope = if (projectIds.isNotEmpty()) projectIds else setOf(spec.projectId)
            if (task.projectId == null || task.projectId !in scope) return false
        } else if (spec.ungrouped) {
            // 未分组 = 真正无项目（对齐 Flutter project_id IS NULL）：
            // 归档项目或已删项目下的任务不算未分组。
            if (task.projectId != null) return false
        }
        val view = spec.quickView ?: return true
        return matchesView(task, view, today)
    }

    /** 快捷视图谓词（单点口径：列表过滤、侧栏计数、保存筛选器共用）。 */
    private fun matchesView(task: Task, view: QuickView, today: Int): Boolean = when (view) {
        QuickView.MY_DAY -> !task.done && task.myDayDate == today
        QuickView.TODAY -> !task.done && task.dueDate != null && task.dueDate <= today
        // 计划内：所有有截止日的未完成任务（含逾期与今天），按 先前/今天/明天/稍后 分组。
        QuickView.UPCOMING -> !task.done && task.dueDate != null
        // 近 7 天 = 截止 <= 今天+6（含逾期，对齐 Flutter dueTo: weekEnd，不设下界）。
        QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null &&
            task.dueDate <= today + 6
        QuickView.ALL -> true
        QuickView.OPEN -> !task.done
        QuickView.DONE -> task.done
        QuickView.FAVORITE -> !task.done && task.favorite
        QuickView.NO_DATE -> !task.done && task.dueDate == null
    }

    /**
     * 列表筛选：单趟循环完成全部谓词（替代 7 层 Sequence 链，20k 任务下减少
     * 大量迭代器与 lambda 分配），谓词判定与旧链式实现逐条等价；最后统一排序。
     */
    fun filter(
        tasks: List<Task>,
        spec: TaskListSpec,
        options: TaskListOptions,
        projectIds: Set<Long>,
    ): List<Task> = filterInternal(tasks, spec, options, projectIds, null)

    /**
     * 仓库内部：带倒排候选集（仅保证超集，最终仍走完整精确校验）。候选集可来自
     * 关键词倒排或列表结构化过滤倒排（第四十六轮），入口统一为前置成员判定。
     */
    internal fun filterWithCandidates(
        tasks: List<Task>,
        spec: TaskListSpec,
        options: TaskListOptions,
        projectIds: Set<Long>,
        allowedIds: LongHashSet,
    ): List<Task> = filterInternal(tasks, spec, options, projectIds, allowedIds)

    private fun filterInternal(
        tasks: List<Task>,
        spec: TaskListSpec,
        options: TaskListOptions,
        projectIds: Set<Long>,
        allowedIds: LongHashSet?,
    ): List<Task> {
        val today = todayLocal().epochDay()
        val conditions = spec.conditions
        val view = spec.quickView
        val hideCompleted = view != QuickView.DONE && options.hideCompleted
        val statusFilter = options.statusFilter
        val priorityFilter = options.priorityFilter
        val labelFilter = options.labelFilter
        val keyword = options.keyword
        val hasKeyword = keyword.isNotBlank()
        val projectScope = if (spec.projectId != null && projectIds.isEmpty()) setOf(spec.projectId) else projectIds
        val out = ArrayList<Task>(tasks.size)
        for (task in tasks) {
            if (task.inTrash) continue
            if (allowedIds != null && task.id !in allowedIds) continue
            if (spec.projectId != null) {
                if (task.projectId == null || task.projectId !in projectScope) continue
            } else if (spec.ungrouped) {
                if (task.projectId != null) continue
            }
            if (view != null && !matchesView(task, view, today)) continue
            if (conditions != null && !matchesConditions(task, conditions, today)) continue
            if (hideCompleted && task.done) continue
            if (statusFilter.isNotEmpty() && task.status !in statusFilter) continue
            if (priorityFilter.isNotEmpty() && task.priority !in priorityFilter) continue
            if (labelFilter.isNotEmpty() && task.labelIds.none(labelFilter::contains)) continue
            if (hasKeyword) {
                if (!task.title.contains(keyword, ignoreCase = true) &&
                    task.description?.contains(keyword, ignoreCase = true) != true
                ) {
                    continue
                }
            }
            out += task
        }
        out.sortWith(comparator(spec, options, today))
        return out
    }

    /**
     * 排序比较器（对齐 Flutter `sortTasks`）：方向只翻转主键，回落键方向不变；
     * due/start 无值恒沉底（与方向无关）；同值落回创建时间降序；manual 忽略方向。
     */
    private fun comparator(spec: TaskListSpec, options: TaskListOptions, today: Int): Comparator<Task> {
        if (spec.quickView == QuickView.TODAY) {
            // 今天视图固定分组：逾期在前、今天在后，组内按优先级/时刻。
            return compareBy<Task> { it.dueDate ?: Int.MAX_VALUE }
                .thenBy { it.done }
                .thenByDescending { it.priority }
                .thenBy { it.dueTime ?: Int.MAX_VALUE }
                .thenBy { it.position }
        }
        if (spec.quickView == QuickView.DONE) {
            return compareByDescending<Task> { it.doneAt ?: 0 }.thenBy { it.title }
        }
        val desc = (options.sortDirection ?: options.sortKey.baseDirection()) == SortDirection.DESC
        return when (options.sortKey) {
            SortKey.MANUAL -> compareBy<Task> { it.position }.thenByDescending { it.createdAt }
            // 截止/开始按「日 + 当日分钟」复合键，排序天然含时刻。
            SortKey.DUE -> primary(desc) { task -> task.dueDate?.let { it * 1440 + (task.dueTime ?: 0) } }
            SortKey.START_DATE -> primary(desc) { task -> task.startDate?.let { it * 1440 + (task.startTime ?: 0) } }
            SortKey.PRIORITY -> Comparator { a, b ->
                val c = if (desc) b.priority.compareTo(a.priority) else a.priority.compareTo(b.priority)
                when {
                    c != 0 -> c
                    a.position != b.position -> a.position.compareTo(b.position)
                    else -> b.createdAt.compareTo(a.createdAt)
                }
            }
            SortKey.TITLE -> Comparator { a, b ->
                // 对齐 Dart `String.compareTo`（码元序、大小写敏感）。
                val c = a.title.compareTo(b.title)
                if (desc) -c else c
            }
            SortKey.CREATED -> Comparator { a, b ->
                val c = a.createdAt.compareTo(b.createdAt)
                if (desc) -c else c
            }
        }
    }

    /** 单一主键 + 空值沉底 + 同值回创建时间降序（Flutter 回落口径）。 */
    private fun <K : Comparable<K>> primary(desc: Boolean, sel: (Task) -> K?): Comparator<Task> =
        Comparator { a, b ->
            val av = sel(a)
            val bv = sel(b)
            when {
                av == null && bv == null -> b.createdAt.compareTo(a.createdAt)
                av == null -> 1
                bv == null -> -1
                av == bv -> b.createdAt.compareTo(a.createdAt)
                else -> {
                    val c = av.compareTo(bv)
                    if (desc) -c else c
                }
            }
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
        if (c.priorityMin > 0 && task.priority < c.priorityMin) return false
        if (c.priorities.isNotEmpty() && task.priority !in c.priorities) return false
        if (c.dueOverdue && (task.dueDate == null || task.dueDate >= today || task.done)) return false
        if (c.projectIds.isNotEmpty() && task.projectId !in c.projectIds) return false
        if (c.labelIds.isNotEmpty() && task.labelIds.none(c.labelIds::contains)) return false
        if (c.favoriteOnly && !task.favorite) return false
        if (c.myDayOnly && task.myDayDate != today) return false
        c.hasReminder?.let { want ->
            if (task.reminders.isNotEmpty() != want) return false
        }
        c.hasAttachment?.let { want ->
            if (task.attachments.isNotEmpty() != want) return false
        }
        c.hasOpenSubtask?.let { want ->
            if (task.subtasks.any { !it.done } != want) return false
        }
        val days = c.dueWithinDays
        if (days != null) {
            // Flutter due_within_days：today <= due < today+days（左闭右开，不含逾期）。
            val due = task.dueDate ?: return false
            if (due < today || due >= today + days) return false
        }
        // 绝对日期区间：due_from 含 / due_until 不含；created/done 为下限（对齐 Flutter）。
        // Flutter 直接比较毫秒时间戳；CMP 日粒度字段按本地日首毫秒换算比较，
        // 使非午夜边界（如 10:00）与 Flutter 口径一致。
        c.dueFromMs?.let { from ->
            val due = task.dueDate ?: return false
            if (epochDayStartMillis(due) < from) return false
        }
        c.dueUntilMs?.let { until ->
            val due = task.dueDate ?: return false
            if (epochDayStartMillis(due) >= until) return false
        }
        c.createdFromMs?.let { from ->
            if (epochDayStartMillis(task.createdAt) < from) return false
        }
        c.doneFromMs?.let { from ->
            if (!task.done) return false
            val doneAt = task.doneAt ?: return false
            if (epochDayStartMillis(doneAt) < from) return false
        }
        if (!c.includeNoDate && task.dueDate == null && c.dueWithinDays != null) return false
        return true
    }

    /**
     * 列表当前筛选态 → 保存筛选器条件（「保存为筛选器」预填）。
     * 携带当前快捷视图语义（收藏/我的一天）、关键字、状态/优先级/标签筛选与所属项目。
     */
    fun savedConditionsFromList(spec: TaskListSpec, options: TaskListOptions): TaskFilterConditions =
        TaskFilterConditions(
            keyword = options.keyword,
            statuses = options.statusFilter,
            priorities = options.priorityFilter,
            labelIds = options.labelFilter,
            projectIds = spec.projectId?.let { setOf(it) } ?: emptySet(),
            favoriteOnly = spec.quickView == QuickView.FAVORITE,
            myDayOnly = spec.quickView == QuickView.MY_DAY,
        )

    fun countFor(view: QuickView, tasks: List<Task>, today: Int = todayLocal().epochDay()): Int {
        return tasks.count { task ->
            if (task.inTrash) return@count false
            when (view) {
                QuickView.MY_DAY -> !task.done && task.myDayDate == today
                QuickView.TODAY -> !task.done && task.dueDate != null && task.dueDate <= today
                // 计划内计数含逾期/今天（与列表匹配口径一致）；全部任务只计未完成。
                QuickView.UPCOMING -> !task.done && task.dueDate != null
                QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null && task.dueDate <= today + 6
                QuickView.ALL -> !task.done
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
                    QuickView.UPCOMING -> !task.done && task.dueDate != null
                    QuickView.NEXT_7_DAYS -> !task.done && task.dueDate != null && task.dueDate <= today + 6
                    QuickView.ALL -> !task.done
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
    URGENT_IMPORTANT("重要且紧急", "#F44336"),
    IMPORTANT_NOT_URGENT("重要不紧急", "#F59E0B"),
    URGENT_NOT_IMPORTANT("不重要但紧急", "#3B82F6"),
    NEITHER("不重要不紧急", "#22C55E"),
}

fun groupEisenhower(
    tasks: List<Task>,
    today: Int = todayLocal().epochDay(),
): Map<EisenhowerQuadrant, List<Task>> {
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
