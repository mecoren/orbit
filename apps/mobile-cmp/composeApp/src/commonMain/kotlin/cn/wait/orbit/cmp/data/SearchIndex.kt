package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task

/**
 * 任务搜索文档：缓存小写投影，查询时避免逐字符 ignoreCase 扫描与额外分配。
 *
 * 只挂在内存派生索引上，与 activeTasks 同序对齐；任务更新时仅重建变更项。
 */
internal class SearchDoc(
    private val titleLower: String,
    private val descriptionLower: String?,
    private val subtaskTitlesLower: List<String>,
    val commentContentsLower: List<String>,
) {
    fun matches(queryLower: String): Boolean {
        if (titleLower.contains(queryLower)) return true
        if (descriptionLower != null && descriptionLower.contains(queryLower)) return true
        return subtaskTitlesLower.any { it.contains(queryLower) }
    }

    companion object {
        fun from(task: Task): SearchDoc =
            SearchDoc(
                titleLower = task.title.lowercase(),
                descriptionLower = task.description?.lowercase(),
                subtaskTitlesLower = task.subtasks.map { it.title.lowercase() },
                commentContentsLower = task.comments.map { it.content.lowercase() },
            )
    }
}

/**
 * 增量搜索索引：与 activeTasks 同序的基础搜索文档 + updatedAt 降序桶。
 *
 * 同序任务更新只把新文档叠加到 id→SearchDoc overlay（不复制 100k 文档数组），
 * 叠加层超过阈值才折叠重建；`updatedAt` 真正变化时重建日期桶。日期桶内索引
 * 天然按 active 顺序递增，命中上限后可直接提前结束，与全表稳定排序结果一致。
 * 增删/重排返回 null，由仓库下次查询重建。
 */
internal class SearchIndex private constructor(
    val source: List<Task>,
    private val docs: List<SearchDoc>,
    private val overlays: Map<Long, SearchDoc>?,
    private val buckets: List<DayBucket>,
) {
    private class DayBucket(
        val indices: IntArray,
    )

    fun docAt(
        index: Int,
        task: Task,
    ): SearchDoc = overlays?.get(task.id) ?: docs[index]

    fun forEachTaskInOrder(
        tasks: List<Task>,
        onVisit: (index: Int, task: Task) -> Boolean,
    ) {
        if (tasks !== source) return
        for (bucket in buckets) {
            for (index in bucket.indices) {
                if (!onVisit(index, tasks[index])) return
            }
        }
    }

    /** 通用同序更新（不看旧值）：供纯逻辑测试/调用方逐项对齐。 */
    fun updated(
        previous: List<Task>,
        next: List<Task>,
    ): SearchIndex? {
        if (source !== previous) return null
        if (next === previous) return this
        if (next.size != previous.size) return null
        val nextDocs = ArrayList<SearchDoc>(next.size)
        var dayChanged = false
        for (i in next.indices) {
            val before = previous[i]
            val after = next[i]
            when {
                after === before -> nextDocs += docs[i]
                after.id != before.id -> return null
                else -> {
                    nextDocs += SearchDoc.from(after)
                    if (after.updatedAt != before.updatedAt) dayChanged = true
                }
            }
        }
        val nextBuckets = if (dayChanged) buildBuckets(next) else buckets
        return SearchIndex(next, nextDocs, null, nextBuckets)
    }

    /**
     * 派生索引已算出的少量任务更新：overlay 只存变更文档；调用方保证 [updates]
     * 的 id 都在 [previous]/[next] 且顺序一致。
     */
    fun withUpdates(
        previous: List<Task>,
        next: List<Task>,
        updates: Map<Long, Task>,
        updatedAtChanged: Boolean,
    ): SearchIndex? {
        if (source !== previous) return null
        if (updates.isEmpty()) return if (next === previous) this else null
        if (next.size != previous.size) return null
        val merged = HashMap<Long, SearchDoc>((overlays?.size ?: 0) + updates.size)
        overlays?.let(merged::putAll)
        for ((id, task) in updates) merged[id] = SearchDoc.from(task)
        // 跨日编辑会改变 updatedAt：只重建日期桶顺序，基础文档仍复用 overlay，
        // 避免为少量变更重建 10 万条小写搜索文档。
        val nextBuckets = if (updatedAtChanged) buildBuckets(next) else buckets
        if (merged.size >= OVERLAY_LIMIT) {
            val nextDocs = ArrayList<SearchDoc>(next.size)
            for (i in next.indices) {
                val task = next[i]
                nextDocs += merged[task.id] ?: docs[i]
            }
            return SearchIndex(next, nextDocs, null, nextBuckets)
        }
        return SearchIndex(next, docs, merged, nextBuckets)
    }

    companion object {
        private const val OVERLAY_LIMIT = 128

        fun build(tasks: List<Task>): SearchIndex = SearchIndex(tasks, tasks.map(SearchDoc::from), null, buildBuckets(tasks))

        private fun buildBuckets(tasks: List<Task>): List<DayBucket> {
            if (tasks.isEmpty()) return emptyList()
            // 按 updatedAt 分桶：原始 int 开放定址表统计计数（避免 10 万次装箱），
            // 再一趟填充各桶索引，保持桶内索引按 active 顺序升序。
            val table = IntCountTable()
            for (i in tasks.indices) table.increment(tasks[i].updatedAt)
            val distinct = table.distinctKeys()
            distinct.sortDescending()
            val arrays = Array(distinct.size) { dayIndex -> IntArray(table.get(distinct[dayIndex])) }
            val fill = IntArray(distinct.size)
            for (i in tasks.indices) {
                val pos = indexDescending(distinct, tasks[i].updatedAt)
                if (pos >= 0) arrays[pos][fill[pos]++] = i
            }
            return distinct.indices.map { DayBucket(arrays[it]) }.filter { it.indices.isNotEmpty() }
        }

        private fun indexDescending(
            days: IntArray,
            target: Int,
        ): Int {
            var low = 0
            var high = days.lastIndex
            while (low <= high) {
                val mid = (low + high) ushr 1
                val value = days[mid]
                if (value == target) return mid
                if (value > target) low = mid + 1 else high = mid - 1
            }
            return -1
        }
    }
}

/** 原始 int 键开放定址计数表（搜索桶构建专用；键非空时计数 > 0）。 */
private class IntCountTable(
    initial: Int = 32,
) {
    private var keys = IntArray(initial)
    private var values = IntArray(initial)
    private var size = 0

    fun increment(key: Int) {
        if ((size + 1) * 2 >= keys.size) grow()
        var slot = slotOf(key)
        while (values[slot] != 0 && keys[slot] != key) slot = (slot + 1) and (keys.size - 1)
        if (values[slot] == 0) {
            keys[slot] = key
            size++
        }
        values[slot]++
    }

    fun get(key: Int): Int {
        var slot = slotOf(key)
        while (values[slot] != 0) {
            if (keys[slot] == key) return values[slot]
            slot = (slot + 1) and (keys.size - 1)
        }
        return 0
    }

    fun distinctKeys(): IntArray {
        val out = IntArray(size)
        var p = 0
        for (i in values.indices) {
            if (values[i] != 0) out[p++] = keys[i]
        }
        return out
    }

    private fun slotOf(key: Int): Int {
        var h = key * -1640531527 // 0x9E3779B9
        h = h xor (h ushr 16)
        return h and (keys.size - 1)
    }

    private fun grow() {
        val oldKeys = keys
        val oldValues = values
        keys = IntArray(oldKeys.size * 2)
        values = IntArray(oldKeys.size * 2)
        for (i in oldKeys.indices) {
            if (oldValues[i] == 0) continue
            var slot = slotOf(oldKeys[i])
            while (values[slot] != 0) slot = (slot + 1) and (keys.size - 1)
            keys[slot] = oldKeys[i]
            values[slot] = oldValues[i]
        }
    }
}

/** 有界 Top-K：更高分优先，同分按来源顺序更早优先；已满且不可能入榜时 O(1) 拒绝。 */
internal class SearchTopK<T>(
    private val limit: Int,
    private val compare: (candidate: T, existing: T) -> Int,
) {
    private val items = ArrayList<T>(limit)

    fun offer(candidate: T) {
        if (items.size >= limit && compare(candidate, items.last()) >= 0) return
        var index = 0
        while (index < items.size && compare(items[index], candidate) <= 0) index++
        items.add(index, candidate)
        if (items.size > limit) items.removeAt(limit)
    }

    /** 已满时返回当前末位（最差项）；未满返回 null，供调用方在构造候选对象前做快速拒绝。 */
    fun worst(): T? = if (items.size >= limit) items.last() else null

    fun toList(): List<T> = items
}
