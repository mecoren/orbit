package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus

/**
 * 任务过滤事实（第五轮运行时 3.0 / 第四十六轮扩展）：只保留结构化检索/视图计数/
 * 日历/Logbook/周回顾/保存筛选器真正用到的字段，用于构建倒排 posting；不持有 Task
 * 引用，避免索引延长整库生命周期。
 */
internal data class TaskFilterFacts(
    val projectId: Long?,
    val labelIds: List<Long>,
    val done: Boolean,
    val status: TaskStatus,
    val favorite: Boolean,
    val myDayDate: Int?,
    val priority: Int,
    val dueDate: Int?,
    val startDate: Int?,
    val hasReminder: Boolean,
    val hasAttachment: Boolean,
    val hasSubtask: Boolean,
    val hasOpenSubtask: Boolean,
    val doneDay: Int?,
) {
    companion object {
        fun from(task: Task): TaskFilterFacts =
            TaskFilterFacts(
                projectId = task.projectId,
                labelIds = task.labelIds,
                done = task.done,
                status = task.status,
                favorite = task.favorite,
                myDayDate = task.myDayDate,
                priority = task.priority,
                dueDate = task.dueDate,
                startDate = task.startDate,
                hasReminder = task.reminders.isNotEmpty(),
                hasAttachment = task.attachments.isNotEmpty(),
                hasSubtask = task.subtasks.isNotEmpty(),
                hasOpenSubtask = task.subtasks.any { !it.done },
                // Logbook 口径：doneAt 缺省回退 createdAt（见 Logbook.doneDay）。
                doneDay = if (task.done) (task.doneAt ?: task.createdAt) else null,
            )

        /** 仅比较会被倒排索引消费的字段；仅改标题/描述/updatedAt 时无需追加 posting。 */
        fun changed(
            before: Task,
            after: Task,
        ): Boolean =
            before.projectId != after.projectId ||
                before.labelIds != after.labelIds ||
                before.done != after.done ||
                before.status != after.status ||
                before.favorite != after.favorite ||
                before.myDayDate != after.myDayDate ||
                before.priority != after.priority ||
                before.dueDate != after.dueDate ||
                before.startDate != after.startDate ||
                before.reminders.isNotEmpty() != after.reminders.isNotEmpty() ||
                before.attachments.isNotEmpty() != after.attachments.isNotEmpty() ||
                before.subtasks.isNotEmpty() != after.subtasks.isNotEmpty() ||
                before.subtasks.any { !it.done } != after.subtasks.any { !it.done } ||
                epochDayOfMillis(before.updatedAt) != epochDayOfMillis(after.updatedAt) ||
                (if (before.done) (before.doneAt ?: before.createdAt) else null) !=
                (if (after.done) (after.doneAt ?: after.createdAt) else null)
    }
}

/**
 * 结构化过滤倒排索引（第四十五轮；第四十六轮扩展为通用派生检索底座）：
 * 项目/标签/完成态/优先级/截止日/开始日/提醒/附件/子任务/完成日/状态/收藏/
 * 我的一天/未完成子任务 posting，供 `searchQuery` 候选剪枝、列表条件筛选、
 * 保存筛选器、日历/Logbook/周回顾/提醒候选与视图摘要查询使用。
 *
 * 与 [SearchIndex] 一致，旧 posting 只作为安全超集保留：精确匹配仍由调用方
 * 基于当前 Task 对象校验；累计 128 次变更后折叠重建，避免陈旧 posting 长期膨胀。
 * 调用方保证本索引只在派生索引增量路径内被替换（不可变对象、@Volatile 发布）。
 */
internal class TaskFilterIndex private constructor(
    val source: List<Task>,
    private val postings: Map<FilterPostingKey, LongArray>,
    private val overlay: Map<FilterPostingKey, ArrayList<Long>>?,
    val mutationCount: Int,
) {
    fun posting(key: FilterPostingKey): LongArray? = postings[key]

    fun overlayPosting(key: FilterPostingKey): List<Long>? = overlay?.get(key)

    /** 某键的全部候选：基础 posting + 增量 overlay 合并；无任何条目返回 null。 */
    fun candidateIds(key: FilterPostingKey): SearchCandidates {
        val base = postings[key]
        val extra = overlay?.get(key)
        if (base == null && extra == null) return SearchCandidates.None
        val size = (base?.size ?: 0) + (extra?.size ?: 0)
        if (size == 0) return SearchCandidates.None
        if (size > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        val set = LongHashSet(size + 1)
        base?.forEach { set.add(it) }
        extra?.forEach { set.add(it) }
        return SearchCandidates.Ids(set)
    }

    /**
     * 结构化查询候选剪枝：收集全部可索引约束（项目范围/标签/完成态/截止/优先级/
     * 提醒附件子任务），任一约束无 posting 直接判定无命中；取最小候选集合返回，
     * 候选过大回落 [SearchCandidates.Sequential] 保持旧的按桶扫描路径。
     */
    fun candidates(
        query: SearchQuery,
        projectScope: Set<Long>,
        labelId: Long?,
        today: Int,
    ): SearchCandidates {
        val constraints = ArrayList<List<Long>>()
        if (query.projectName != null) {
            val ids = ArrayList<Long>()
            var missing = true
            for (pid in projectScope) {
                val base = postings[FilterPostingKey.project(pid)]
                val extra = overlay?.get(FilterPostingKey.project(pid))
                if (base == null && extra == null) continue
                missing = false
                base?.forEach { ids += it }
                extra?.forEach { ids += it }
            }
            if (missing || ids.isEmpty()) return SearchCandidates.None
            constraints += ids
        }
        if (query.tagName != null) {
            val target = labelId ?: return SearchCandidates.None
            val base = postings[FilterPostingKey.label(target)]
            val extra = overlay?.get(FilterPostingKey.label(target))
            if (base == null && extra == null) return SearchCandidates.None
            val ids = ArrayList<Long>((base?.size ?: 0) + (extra?.size ?: 0))
            base?.forEach { ids += it }
            extra?.forEach { ids += it }
            if (ids.isEmpty()) return SearchCandidates.None
            constraints += ids
        }
        query.done?.let { done ->
            val key = if (done) FilterPostingKey.DONE else FilterPostingKey.OPEN
            val candidate = candidateList(key) ?: return SearchCandidates.None
            constraints += candidate
        }
        query.due?.let { due ->
            val candidate =
                when (due) {
                    SearchDue.NONE -> candidateList(FilterPostingKey.NO_DUE) ?: return SearchCandidates.None
                    SearchDue.TODAY -> candidateList(FilterPostingKey.dueDay(today)) ?: return SearchCandidates.None
                    SearchDue.WEEK -> {
                        val ids = ArrayList<Long>()
                        for (day in today..(today + 6)) {
                            val base = postings[FilterPostingKey.dueDay(day)]
                            val extra = overlay?.get(FilterPostingKey.dueDay(day))
                            base?.forEach { ids += it }
                            extra?.forEach { ids += it }
                        }
                        if (ids.isEmpty()) return SearchCandidates.None
                        ids
                    }
                    SearchDue.OVERDUE -> {
                        val ids = ArrayList<Long>()
                        for ((key, base) in postings) {
                            if (key.kind == FilterPostingKey.KIND_DUE_DAY && key.value < today) {
                                base.forEach { ids += it }
                            }
                        }
                        overlay?.forEach { (key, extra) ->
                            if (key.kind == FilterPostingKey.KIND_DUE_DAY && key.value < today) {
                                extra.forEach { ids += it }
                            }
                        }
                        if (ids.isEmpty()) return SearchCandidates.None
                        ids
                    }
                }
            constraints += candidate
        }
        query.priorityExact?.let { exact ->
            constraints += candidateList(FilterPostingKey.priority(exact)) ?: return SearchCandidates.None
        }
        query.priorityMin?.let { min ->
            val ids = ArrayList<Long>()
            for (level in 0..5) {
                if (level < min) continue
                postings[FilterPostingKey.priority(level)]?.forEach { ids += it }
                overlay?.get(FilterPostingKey.priority(level))?.forEach { ids += it }
            }
            if (ids.isEmpty()) return SearchCandidates.None
            constraints += ids
        }
        if (query.hasReminder) constraints += candidateList(FilterPostingKey.REMINDER) ?: return SearchCandidates.None
        if (query.hasAttachment) constraints += candidateList(FilterPostingKey.ATTACHMENT) ?: return SearchCandidates.None
        if (query.hasSubtask) constraints += candidateList(FilterPostingKey.SUBTASK) ?: return SearchCandidates.None
        val smallest = constraints.minByOrNull { it.size } ?: return SearchCandidates.Sequential
        if (smallest.size > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        val set = LongHashSet(smallest.size + 1)
        smallest.forEach { set.add(it) }
        return SearchCandidates.Ids(set)
    }

    /** 完成日 posting 候选（今日完成/年度完成列表用）；无条目返回 None。 */
    fun doneOn(day: Int): SearchCandidates = candidateIds(FilterPostingKey.doneDay(day))

    /** 截止日 posting 候选（某日到期的任务；日历选中日/议程日）。 */
    fun dueOn(day: Int): SearchCandidates = candidateIds(FilterPostingKey.dueDay(day))

    /** 日历某日候选：dueDate == day 或 startDate == day 的并集（时间轴块/日历格）。 */
    fun calendarDay(day: Int): SearchCandidates = unionOfKeys(listOf(FilterPostingKey.dueDay(day), FilterPostingKey.startDay(day)))

    /** 截止日区间 posting 并集（月历/周档/议程区间，闭区间）。 */
    fun dueBetween(
        start: Int,
        end: Int,
    ): SearchCandidates = rangeCandidates(FilterPostingKey.KIND_DUE_DAY, start, end)

    /** 完成日区间 posting 并集（Logbook 时间范围，闭区间；完成日缺省回退 createdAt）。 */
    fun doneBetween(
        start: Int,
        end: Int,
    ): SearchCandidates = rangeCandidates(FilterPostingKey.KIND_DONE_DAY, start, end)

    /** 未完成且无截止日候选（NO_DUE / OPEN 取较小集，精确校验交给调用方）。 */
    fun openNoDue(): SearchCandidates = pickSmallest(listOf(candidateIds(FilterPostingKey.NO_DUE), candidateIds(FilterPostingKey.OPEN)))

    /** 未完成且截止 <= today 候选（今天/近 7 天视图/周回顾逾期，精确校验交给调用方）。 */
    fun openDueLe(today: Int): SearchCandidates =
        pickSmallest(
            listOf(
                rangeCandidates(FilterPostingKey.KIND_DUE_DAY, null, today),
                candidateIds(FilterPostingKey.OPEN),
            ),
        )

    /** 未完成且截止 < today 候选（周回顾逾期）。 */
    fun openOverdue(today: Int): SearchCandidates =
        pickSmallest(
            listOf(
                rangeCandidates(FilterPostingKey.KIND_DUE_DAY, null, today - 1),
                candidateIds(FilterPostingKey.OPEN),
            ),
        )

    /** 提醒候选（任务带提醒的 posting；调度/到期扫描用）。 */
    fun reminderCandidates(): SearchCandidates = candidateIds(FilterPostingKey.REMINDER)

    /** 周回顾停滞候选：未完成且最后修改本地日 <= threshold（updatedDay posting 剪枝）。 */
    fun stalledOpenCandidates(thresholdDay: Int): SearchCandidates =
        pickSmallest(
            listOf(
                rangeCandidates(FilterPostingKey.KIND_UPDATED_DAY, null, thresholdDay),
                candidateIds(FilterPostingKey.OPEN),
            ),
        )

    /** 多个 AND 约束收敛最小候选（外部索引/仓储组合检索入口；与内部 pickSmallest 同口径）。 */
    fun combineAnd(constraints: List<SearchCandidates>): SearchCandidates = pickSmallest(constraints)

    /**
     * 列表筛选候选剪枝（第四十六轮）：把视图/项目/未分组/页内筛选/保存筛选器条件
     * 全量约束收敛成最小 posting 候选；任一约束无 posting 直接 None。调用方保证
     * 传入的 spec 不带 projectId（项目视图需要放行已归档项目任务，走仓库原路径）。
     */
    fun listCandidates(
        spec: TaskListSpec,
        options: TaskListOptions,
        projectScope: Set<Long>,
        today: Int,
    ): SearchCandidates {
        val constraints = ArrayList<SearchCandidates>()
        fun add(candidate: SearchCandidates): Boolean {
            if (candidate === SearchCandidates.None) return false
            if (candidate is SearchCandidates.Ids) constraints.add(candidate)
            return true
        }
        if (spec.ungrouped && !add(candidateIds(FilterPostingKey.project(FilterPostingKey.NO_PROJECT)))) {
            return SearchCandidates.None
        }
        if (spec.projectId != null && projectScope.isNotEmpty() && !add(projectCandidates(projectScope))) {
            return SearchCandidates.None
        }
        spec.quickView?.let { view ->
            val candidate =
                when (view) {
                    QuickView.MY_DAY -> pickSmallest(listOf(myDayCandidates(today), candidateIds(FilterPostingKey.OPEN)))
                    QuickView.TODAY -> openDueLe(today)
                    QuickView.UPCOMING -> candidateIds(FilterPostingKey.OPEN)
                    QuickView.NEXT_7_DAYS -> openDueLe(today + 6)
                    QuickView.ALL -> SearchCandidates.Sequential
                    QuickView.OPEN -> candidateIds(FilterPostingKey.OPEN)
                    QuickView.DONE -> candidateIds(FilterPostingKey.DONE)
                    QuickView.FAVORITE -> candidateIds(FilterPostingKey.FAVORITE)
                    QuickView.NO_DATE -> openNoDue()
                }
            if (!add(candidate)) return SearchCandidates.None
        }
        spec.conditions?.let { conditions ->
            if (!add(conditionsCandidates(conditions, today))) return SearchCandidates.None
        }
        if (options.statusFilter.isNotEmpty() && !add(statusCandidates(options.statusFilter))) {
            return SearchCandidates.None
        }
        if (options.priorityFilter.isNotEmpty() && !add(priorityCandidates(options.priorityFilter))) {
            return SearchCandidates.None
        }
        if (options.labelFilter.isNotEmpty() && !add(labelCandidates(options.labelFilter))) {
            return SearchCandidates.None
        }
        val hideCompleted = spec.quickView != QuickView.DONE && options.hideCompleted
        if (hideCompleted && !add(candidateIds(FilterPostingKey.OPEN))) return SearchCandidates.None
        return pickSmallest(constraints)
    }

    /**
     * 保存筛选器 / 自定义条件候选剪枝（第四十六轮）：与 [TaskQuery.matchesConditions]
     * 的 AND 维度一一对应；`keyword` 与 `hasOpenSubtask == false` 等无 posting 维度
     * 交回精确校验（不损失语义）。
     */
    fun conditionsCandidates(
        c: TaskFilterConditions,
        today: Int,
    ): SearchCandidates {
        val constraints = ArrayList<SearchCandidates>()
        fun add(candidate: SearchCandidates): Boolean {
            if (candidate === SearchCandidates.None) return false
            if (candidate is SearchCandidates.Ids) constraints.add(candidate)
            return true
        }
        if (c.statuses.isNotEmpty() && !add(statusCandidates(c.statuses))) return SearchCandidates.None
        if (c.priorities.isNotEmpty() && !add(priorityCandidates(c.priorities))) return SearchCandidates.None
        if (c.priorityMin > 0) {
            val floors = c.priorityMin.coerceAtMost(6).let { min -> (min..5).toSet() }
            if (!add(priorityCandidates(floors))) return SearchCandidates.None
        }
        if (c.projectIds.isNotEmpty() && !add(projectCandidates(c.projectIds))) return SearchCandidates.None
        if (c.labelIds.isNotEmpty() && !add(labelCandidates(c.labelIds))) return SearchCandidates.None
        if (c.favoriteOnly && !add(candidateIds(FilterPostingKey.FAVORITE))) return SearchCandidates.None
        if (c.myDayOnly && !add(myDayCandidates(today))) return SearchCandidates.None
        if (c.dueOverdue) {
            if (!add(openOverdue(today))) return SearchCandidates.None
        }
        c.dueWithinDays?.let { days ->
            if (days <= 0) return SearchCandidates.None
            if (!add(rangeCandidates(FilterPostingKey.KIND_DUE_DAY, today, today + days - 1))) {
                return SearchCandidates.None
            }
        }
        var minDueDay: Long? = null
        var maxDueDay: Long? = null
        c.dueFromMs?.let { from ->
            val day = epochDayOfMillis(from)
            val minDay = if (epochDayStartMillis(day) < from) day + 1 else day
            minDueDay = minDay.toLong()
        }
        c.dueUntilMs?.let { until ->
            maxDueDay = epochDayOfMillis(until - 1).toLong()
        }
        if (minDueDay != null || maxDueDay != null) {
            val min = minDueDay ?: Int.MIN_VALUE.toLong()
            val max = maxDueDay ?: Int.MAX_VALUE.toLong()
            if (min > max) return SearchCandidates.None
            val start = min.coerceIn(Int.MIN_VALUE.toLong(), Int.MAX_VALUE.toLong()).toInt()
            val end = max.coerceIn(Int.MIN_VALUE.toLong(), Int.MAX_VALUE.toLong()).toInt()
            if (!add(rangeCandidates(FilterPostingKey.KIND_DUE_DAY, start, end))) return SearchCandidates.None
        }
        c.doneFromMs?.let { from ->
            val day = epochDayOfMillis(from)
            val minDay = if (epochDayStartMillis(day) < from) day + 1 else day
            val doneRange = rangeCandidates(FilterPostingKey.KIND_DONE_DAY, minDay, null)
            if (!add(doneRange)) return SearchCandidates.None
            if (doneRange !is SearchCandidates.Ids && !add(candidateIds(FilterPostingKey.DONE))) {
                return SearchCandidates.None
            }
        }
        if (c.hasReminder == true && !add(candidateIds(FilterPostingKey.REMINDER))) return SearchCandidates.None
        if (c.hasAttachment == true && !add(candidateIds(FilterPostingKey.ATTACHMENT))) return SearchCandidates.None
        if (c.hasOpenSubtask == true && !add(candidateIds(FilterPostingKey.OPEN_SUBTASK))) {
            return SearchCandidates.None
        }
        return pickSmallest(constraints)
    }

    private fun statusCandidates(statuses: Set<TaskStatus>): SearchCandidates = unionOfKeys(statuses.map { FilterPostingKey.status(it) })

    private fun priorityCandidates(levels: Set<Int>): SearchCandidates =
        unionOfKeys(levels.filter { it in 0..5 }.map { FilterPostingKey.priority(it) })

    private fun projectCandidates(projectIds: Set<Long>): SearchCandidates = unionOfKeys(projectIds.map { FilterPostingKey.project(it) })

    private fun labelCandidates(labelIds: Set<Long>): SearchCandidates = unionOfKeys(labelIds.map { FilterPostingKey.label(it) })

    private fun myDayCandidates(day: Int): SearchCandidates = candidateIds(FilterPostingKey.myDay(day))

    /** 多个 posting 键取并集；任一键存在即「有候选」，总数超限回落 Sequential。 */
    private fun unionOfKeys(keys: List<FilterPostingKey>): SearchCandidates {
        var total = 0
        var found = false
        for (key in keys) {
            val base = postings[key]
            val extra = overlay?.get(key)
            if (base == null && extra == null) continue
            found = true
            total += (base?.size ?: 0) + (extra?.size ?: 0)
            if (total > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        }
        if (!found || total == 0) return SearchCandidates.None
        val set = LongHashSet(total + 1)
        for (key in keys) {
            postings[key]?.forEach { set.add(it) }
            overlay?.get(key)?.forEach { set.add(it) }
        }
        if (set.size == 0) return SearchCandidates.None
        return SearchCandidates.Ids(set)
    }

    /** 某 kind posting 在 [minDay, maxDay] 区间（闭区间，null 表示无界）的并集。 */
    private fun rangeCandidates(
        kind: Int,
        minDay: Int?,
        maxDay: Int?,
    ): SearchCandidates {
        val min = minDay?.toLong() ?: Long.MIN_VALUE
        val max = maxDay?.toLong() ?: Long.MAX_VALUE
        if (min > max) return SearchCandidates.None

        fun inRange(value: Long): Boolean = value in min..max
        var total = 0
        var found = false
        for ((key, base) in postings) {
            if (key.kind != kind || !inRange(key.value)) continue
            found = true
            total += base.size
            if (total > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        }
        if (overlay != null) {
            for ((key, ids) in overlay) {
                if (key.kind != kind || !inRange(key.value)) continue
                found = true
                total += ids.size
                if (total > CANDIDATE_LIMIT) return SearchCandidates.Sequential
            }
        }
        if (!found || total == 0) return SearchCandidates.None
        val set = LongHashSet(total + 1)
        for ((key, base) in postings) {
            if (key.kind == kind && inRange(key.value)) base.forEach { set.add(it) }
        }
        if (overlay != null) {
            for ((key, ids) in overlay) {
                if (key.kind == kind && inRange(key.value)) ids.forEach { set.add(it) }
            }
        }
        if (set.size == 0) return SearchCandidates.None
        return SearchCandidates.Ids(set)
    }

    /** 多个 AND 约束取最小候选集（任一 None 即 None；无 Ids 回落 Sequential）。 */
    private fun pickSmallest(constraints: List<SearchCandidates>): SearchCandidates {
        var best: LongHashSet? = null
        for (candidate in constraints) {
            when (candidate) {
                SearchCandidates.None -> return SearchCandidates.None
                SearchCandidates.Sequential -> Unit
                is SearchCandidates.Ids ->
                    if (best == null || candidate.ids.size < best.size) best = candidate.ids
            }
        }
        val set = best ?: return SearchCandidates.Sequential
        if (set.size > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        return SearchCandidates.Ids(set)
    }

    /** 未分组未完成任务候选（分诊收件箱）：NO_PROJECT 与 OPEN posting 交集。 */
    fun ungroupedOpenCandidates(): SearchCandidates {
        val projectKey = FilterPostingKey.project(FilterPostingKey.NO_PROJECT)
        val projectBase = postings[projectKey]
        val projectExtra = overlay?.get(projectKey)
        if (projectBase == null && projectExtra == null) return SearchCandidates.None
        val openBase = postings[FilterPostingKey.OPEN]
        val openExtra = overlay?.get(FilterPostingKey.OPEN)
        if (openBase == null && openExtra == null) return SearchCandidates.None
        val projectSize = (projectBase?.size ?: 0) + (projectExtra?.size ?: 0)
        val openSize = (openBase?.size ?: 0) + (openExtra?.size ?: 0)
        if (projectSize == 0 || openSize == 0) return SearchCandidates.None
        val projectIsSmall = projectSize <= openSize
        val largeBase = if (projectIsSmall) openBase else projectBase
        val largeExtra = if (projectIsSmall) openExtra else projectExtra
        val smallBase = if (projectIsSmall) projectBase else openBase
        val smallExtra = if (projectIsSmall) projectExtra else openExtra
        val largeSize = maxOf(projectSize, openSize)
        val smallSize = minOf(projectSize, openSize)
        val large = LongHashSet(largeSize + 1)
        largeBase?.forEach { large.add(it) }
        largeExtra?.forEach { large.add(it) }
        val out = LongHashSet(smallSize + 1)
        smallBase?.forEach { if (it in large) out.add(it) }
        smallExtra?.forEach { if (it in large) out.add(it) }
        if (out.size == 0) return SearchCandidates.None
        return SearchCandidates.Ids(out)
    }

    private fun candidateList(key: FilterPostingKey): List<Long>? {
        val base = postings[key]
        val extra = overlay?.get(key)
        if (base == null && extra == null) return null
        val size = (base?.size ?: 0) + (extra?.size ?: 0)
        if (size == 0) return null
        val out = ArrayList<Long>(size)
        base?.forEach { out += it }
        extra?.forEach { out += it }
        return out
    }

    /**
     * 增量更新：仅把事实上发生变化的 active 任务追加到 overlay posting；累计变更达到
     * 128 次或结构变更过大时从 [next] 全量折叠重建。旧 posting 不删除，作为超集仍由
     * 调用方精确校验；[changed] 为本次新增/更新 active 任务中过滤事实有变化的集合。
     */
    fun withChanges(
        next: List<Task>,
        changed: List<Task>,
        structural: Boolean,
    ): TaskFilterIndex {
        if (changed.isEmpty() && !structural) {
            return if (source === next) this else TaskFilterIndex(next, postings, overlay, mutationCount)
        }
        if (structural && changed.size > REBUILD_CHANGED_LIMIT) {
            return build(next)
        }
        val mutations = mutationCount + 1
        if (mutations >= OVERLAY_LIMIT) return build(next)
        val additions = HashMap<FilterPostingKey, ArrayList<Long>>()
        for (task in changed) addPostings(additions, task)
        val merged = HashMap<FilterPostingKey, ArrayList<Long>>((overlay?.size ?: 0) + additions.size + 1)
        overlay?.forEach { (key, ids) -> merged[key] = ArrayList(ids) }
        for ((key, ids) in additions) {
            val existing = merged[key]
            if (existing == null) merged[key] = ids else existing.addAll(ids)
        }
        return TaskFilterIndex(
            source = next,
            postings = postings,
            overlay = merged.ifEmpty { null },
            mutationCount = mutations,
        )
    }

    /** 诊断/记分板：估算 posting + overlay 常驻字节。 */
    fun estimatedBytes(): Long {
        var entries = 0L
        for (array in postings.values) entries += array.size
        overlay?.forEach { (_, ids) -> entries += ids.size }
        return entries * 8L + (postings.size + (overlay?.size ?: 0)) * 64L
    }

    companion object {
        private const val OVERLAY_LIMIT = 128
        private const val REBUILD_CHANGED_LIMIT = 128
        private const val CANDIDATE_LIMIT = 16_384

        fun build(tasks: List<Task>): TaskFilterIndex {
            val builder = HashMap<FilterPostingKey, ArrayList<Long>>(128)
            for (task in tasks) addPostings(builder, task)
            val postings = HashMap<FilterPostingKey, LongArray>(builder.size * 2)
            for ((key, ids) in builder) postings[key] = LongArray(ids.size) { ids[it] }
            return TaskFilterIndex(tasks, postings, null, 0)
        }

        fun changed(
            before: Task,
            after: Task,
        ): Boolean = TaskFilterFacts.changed(before, after)

        /** 两个候选集的 AND 交集（任一 None → None；Sequential 退化为另一方）。 */
        fun intersect(
            a: SearchCandidates,
            b: SearchCandidates,
        ): SearchCandidates =
            when {
                a === SearchCandidates.None || b === SearchCandidates.None -> SearchCandidates.None
                a === SearchCandidates.Sequential -> b
                b === SearchCandidates.Sequential -> a
                a is SearchCandidates.Ids && b is SearchCandidates.Ids -> {
                    val small = if (a.ids.size <= b.ids.size) a.ids else b.ids
                    val large = if (a.ids.size <= b.ids.size) b.ids else a.ids
                    val out = LongHashSet(small.size + 1)
                    small.forEach { if (it in large) out.add(it) }
                    if (out.size == 0) SearchCandidates.None else SearchCandidates.Ids(out)
                }
                else -> SearchCandidates.Sequential
            }

        private fun addPostings(
            out: MutableMap<FilterPostingKey, ArrayList<Long>>,
            task: Task,
        ) {
            fun add(key: FilterPostingKey) {
                out.getOrPut(key) { ArrayList(2) }.add(task.id)
            }
            add(FilterPostingKey.project(task.projectId ?: FilterPostingKey.NO_PROJECT))
            for (labelId in task.labelIds) add(FilterPostingKey.label(labelId))
            add(if (task.done) FilterPostingKey.DONE else FilterPostingKey.OPEN)
            add(FilterPostingKey.status(task.status))
            if (task.favorite) add(FilterPostingKey.FAVORITE)
            task.myDayDate?.let { add(FilterPostingKey.myDay(it)) }
            add(FilterPostingKey.priority(task.priority))
            task.dueDate?.let { add(FilterPostingKey.dueDay(it)) } ?: add(FilterPostingKey.NO_DUE)
            task.startDate?.let { add(FilterPostingKey.startDay(it)) }
            if (task.reminders.isNotEmpty()) add(FilterPostingKey.REMINDER)
            if (task.attachments.isNotEmpty()) add(FilterPostingKey.ATTACHMENT)
            if (task.subtasks.isNotEmpty()) add(FilterPostingKey.SUBTASK)
            if (task.subtasks.any { !it.done }) add(FilterPostingKey.OPEN_SUBTASK)
            add(FilterPostingKey.updatedDay(epochDayOfMillis(task.updatedAt)))
            if (task.done) add(FilterPostingKey.doneDay(task.doneAt ?: task.createdAt))
        }
    }
}

/** 过滤 posting 键：kind + long 值（无额外对象；小集合直接用 data class 哈希）。 */
internal data class FilterPostingKey(
    val kind: Int,
    val value: Long,
) {
    companion object {
        const val NO_PROJECT = Long.MIN_VALUE
        const val KIND_PROJECT = 1
        const val KIND_LABEL = 2
        const val KIND_OPEN = 3
        const val KIND_DONE = 4
        const val KIND_PRIORITY = 5
        const val KIND_DUE_DAY = 6
        const val KIND_NO_DUE = 7
        const val KIND_REMINDER = 8
        const val KIND_ATTACHMENT = 9
        const val KIND_SUBTASK = 10
        const val KIND_DONE_DAY = 11
        const val KIND_STATUS = 12
        const val KIND_FAVORITE = 13
        const val KIND_MY_DAY = 14
        const val KIND_OPEN_SUBTASK = 15
        const val KIND_START_DAY = 16
        const val KIND_UPDATED_DAY = 17

        val OPEN = FilterPostingKey(KIND_OPEN, 0)
        val DONE = FilterPostingKey(KIND_DONE, 0)
        val NO_DUE = FilterPostingKey(KIND_NO_DUE, 0)
        val REMINDER = FilterPostingKey(KIND_REMINDER, 0)
        val ATTACHMENT = FilterPostingKey(KIND_ATTACHMENT, 0)
        val SUBTASK = FilterPostingKey(KIND_SUBTASK, 0)
        val FAVORITE = FilterPostingKey(KIND_FAVORITE, 0)
        val OPEN_SUBTASK = FilterPostingKey(KIND_OPEN_SUBTASK, 0)

        fun project(id: Long): FilterPostingKey = FilterPostingKey(KIND_PROJECT, id)

        fun label(id: Long): FilterPostingKey = FilterPostingKey(KIND_LABEL, id)

        fun priority(level: Int): FilterPostingKey = FilterPostingKey(KIND_PRIORITY, level.toLong())

        fun dueDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_DUE_DAY, day.toLong())

        fun doneDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_DONE_DAY, day.toLong())

        fun status(status: TaskStatus): FilterPostingKey = FilterPostingKey(KIND_STATUS, status.ordinal.toLong())

        fun myDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_MY_DAY, day.toLong())

        fun startDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_START_DAY, day.toLong())

        fun updatedDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_UPDATED_DAY, day.toLong())
    }
}
