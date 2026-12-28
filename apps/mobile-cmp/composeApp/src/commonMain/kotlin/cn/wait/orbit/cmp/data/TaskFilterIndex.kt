package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/**
 * 任务过滤事实（第五轮运行时 3.0）：只保留结构化检索/视图计数真正用到的字段，
 * 用于构建倒排 posting；不持有 Task 引用，避免索引延长整库生命周期。
 */
internal data class TaskFilterFacts(
    val projectId: Long?,
    val labelIds: List<Long>,
    val done: Boolean,
    val priority: Int,
    val dueDate: Int?,
    val hasReminder: Boolean,
    val hasAttachment: Boolean,
    val hasSubtask: Boolean,
    val doneDay: Int?,
) {
    companion object {
        fun from(task: Task): TaskFilterFacts =
            TaskFilterFacts(
                projectId = task.projectId,
                labelIds = task.labelIds,
                done = task.done,
                priority = task.priority,
                dueDate = task.dueDate,
                hasReminder = task.reminders.isNotEmpty(),
                hasAttachment = task.attachments.isNotEmpty(),
                hasSubtask = task.subtasks.isNotEmpty(),
                doneDay = if (task.done) task.doneAt else null,
            )

        /** 仅比较会被倒排索引消费的字段；仅改标题/描述/updatedAt 时无需追加 posting。 */
        fun changed(
            before: Task,
            after: Task,
        ): Boolean =
            before.projectId != after.projectId ||
                before.labelIds != after.labelIds ||
                before.done != after.done ||
                before.priority != after.priority ||
                before.dueDate != after.dueDate ||
                before.reminders.isNotEmpty() != after.reminders.isNotEmpty() ||
                before.attachments.isNotEmpty() != after.attachments.isNotEmpty() ||
                before.subtasks.isNotEmpty() != after.subtasks.isNotEmpty() ||
                (if (before.done) before.doneAt else null) != (if (after.done) after.doneAt else null)
    }
}

/**
 * 结构化过滤倒排索引（第四十五轮）：项目/标签/完成态/优先级/截止日/提醒/附件/子任务
 * 与完成日 posting，供 `searchQuery` 候选剪枝、列表关键词与视图摘要查询使用。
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
            add(FilterPostingKey.priority(task.priority))
            task.dueDate?.let { add(FilterPostingKey.dueDay(it)) } ?: add(FilterPostingKey.NO_DUE)
            if (task.reminders.isNotEmpty()) add(FilterPostingKey.REMINDER)
            if (task.attachments.isNotEmpty()) add(FilterPostingKey.ATTACHMENT)
            if (task.subtasks.isNotEmpty()) add(FilterPostingKey.SUBTASK)
            if (task.done) task.doneAt?.let { add(FilterPostingKey.doneDay(it)) }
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

        val OPEN = FilterPostingKey(KIND_OPEN, 0)
        val DONE = FilterPostingKey(KIND_DONE, 0)
        val NO_DUE = FilterPostingKey(KIND_NO_DUE, 0)
        val REMINDER = FilterPostingKey(KIND_REMINDER, 0)
        val ATTACHMENT = FilterPostingKey(KIND_ATTACHMENT, 0)
        val SUBTASK = FilterPostingKey(KIND_SUBTASK, 0)

        fun project(id: Long): FilterPostingKey = FilterPostingKey(KIND_PROJECT, id)

        fun label(id: Long): FilterPostingKey = FilterPostingKey(KIND_LABEL, id)

        fun priority(level: Int): FilterPostingKey = FilterPostingKey(KIND_PRIORITY, level.toLong())

        fun dueDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_DUE_DAY, day.toLong())

        fun doneDay(day: Int): FilterPostingKey = FilterPostingKey(KIND_DONE_DAY, day.toLong())
    }
}
