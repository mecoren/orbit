package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.data.model.Task

/**
 * 任务搜索文档：缓存小写投影，查询时避免逐字符 ignoreCase 扫描与额外分配。
 *
 * 只挂在内存派生索引上；文档按任务 id 存储，与 activeTasks 顺序解耦，因此首尾
 * 增删或回收站移入移出时无需重建全量文档。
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
 * 增量搜索索引：按任务 id 持有基础搜索文档 + 变更 overlay，日期桶保存当前
 * activeTasks 顺序下的索引，查询时按 updatedAt 毫秒降序、同刻按 active 顺序稳定遍历。
 *
 * 同序字段更新只叠加变更文档；新建/软删/恢复/跨日更新等结构或日期变化只需
 * 扫描原始 int 重建日期桶，不重建 10 万条小写文档。只有增删、重排等无法用
 * 增量表达的操作才整体重建（[build]）。
 */
internal class SearchIndex private constructor(
    val source: List<Task>,
    private val docs: Map<Long, SearchDoc>,
    private val overlays: Map<Long, SearchDoc>?,
    private val buckets: List<DayBucket>,
) {
    private class DayBucket(
        val day: Int,
        val indices: IntArray,
    )

    private fun docOf(task: Task): SearchDoc = overlays?.get(task.id) ?: docs[task.id] ?: SearchDoc.from(task)

    fun docAt(
        index: Int,
        task: Task,
    ): SearchDoc = docOf(task)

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

    /** 通用同序更新（不看旧值）：供纯逻辑测试/调用方逐项对齐；结构变化返回 null。 */
    fun updated(
        previous: List<Task>,
        next: List<Task>,
    ): SearchIndex? {
        if (source !== previous) return null
        if (next === previous) return this
        if (next.size != previous.size) return null
        val updates = LinkedHashMap<Long, Task>()
        var dayChanged = false
        for (i in next.indices) {
            val before = previous[i]
            val after = next[i]
            when {
                after === before -> Unit
                after.id != before.id -> return null
                else -> {
                    updates[after.id] = after
                    if (after.updatedAt != before.updatedAt) dayChanged = true
                }
            }
        }
        if (updates.isEmpty()) return null
        return withUpdates(previous, next, updates, dayChanged)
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
        return withChanges(previous, next, updates, structural = false, updatedAtChanged = updatedAtChanged)
    }

    /**
     * 结构变更（首尾增删、回收站移入移出）与字段更新共用入口：[updates] 包含
     * 所有新增/更新的 active 任务；[structural] 为真或 updatedAt 变化时只重建
     * 日期桶索引，文档仍复用基础表与 overlay。桶键为本地日序号（epochDayOfMillis），
     * 桶内按 updatedAt 毫秒倒序、同刻按 active 顺序稳定排列，与全量排序语义一致。
     */
    fun withChanges(
        previous: List<Task>,
        next: List<Task>,
        updates: Map<Long, Task>,
        structural: Boolean,
        updatedAtChanged: Boolean,
    ): SearchIndex? {
        if (source !== previous) return null
        val merged = HashMap<Long, SearchDoc>((overlays?.size ?: 0) + updates.size + 1)
        overlays?.let(merged::putAll)
        for ((id, task) in updates) merged[id] = SearchDoc.from(task)
        val nextBuckets =
            when {
                structural -> buildBuckets(next)
                updatedAtChanged -> updateBuckets(buckets, previous, next) ?: buildBuckets(next)
                else -> buckets
            }
        if (merged.size >= OVERLAY_LIMIT) {
            val folded = HashMap<Long, SearchDoc>(next.size * 2)
            for (task in next) {
                folded[task.id] = merged[task.id] ?: docs[task.id] ?: SearchDoc.from(task)
            }
            return SearchIndex(next, folded, null, nextBuckets)
        }
        return SearchIndex(next, docs, merged.ifEmpty { null }, nextBuckets)
    }

    companion object {
        private const val OVERLAY_LIMIT = 128

        fun build(tasks: List<Task>): SearchIndex {
            val docs = HashMap<Long, SearchDoc>(tasks.size * 2)
            for (task in tasks) docs[task.id] = SearchDoc.from(task)
            return SearchIndex(tasks, docs, null, buildBuckets(tasks))
        }

        private fun buildBuckets(tasks: List<Task>): List<DayBucket> {
            if (tasks.isEmpty()) return emptyList()
            // 按本地日界分桶：原始 int 开放定址表统计计数（避免 10 万次装箱），
            // 再一趟填充各桶索引，桶内按 updatedAt 毫秒倒序、同刻 active 顺序稳定排列。
            val table = IntCountTable()
            for (i in tasks.indices) table.increment(epochDayOfMillis(tasks[i].updatedAt))
            val distinct = table.distinctKeys()
            distinct.sortDescending()
            val arrays = Array(distinct.size) { dayIndex -> IntArray(table.get(distinct[dayIndex])) }
            val fill = IntArray(distinct.size)
            for (i in tasks.indices) {
                val pos = indexDescending(distinct, epochDayOfMillis(tasks[i].updatedAt))
                if (pos >= 0) arrays[pos][fill[pos]++] = i
            }
            for (arr in arrays) sortBucket(arr, tasks)
            return distinct.indices.map { DayBucket(distinct[it], arrays[it]) }.filter { it.indices.isNotEmpty() }
        }

        /** 桶内稳定排序：updatedAt 毫秒倒序、同刻 index 升序（原始 int 归并排序，避免装箱）。 */
        private fun sortBucket(arr: IntArray, tasks: List<Task>) {
            if (arr.size < 2) return
            val tmp = IntArray(arr.size)
            var width = 1
            while (width < arr.size) {
                var i = 0
                while (i < arr.size) {
                    val mid = minOf(i + width, arr.size)
                    val right = minOf(i + width * 2, arr.size)
                    var l = i
                    var r = mid
                    var k = i
                    while (l < mid && r < right) {
                        val a = arr[l]
                        val b = arr[r]
                        if (bucketBefore(a, b, tasks)) {
                            tmp[k++] = a
                            l++
                        } else {
                            tmp[k++] = b
                            r++
                        }
                    }
                    while (l < mid) tmp[k++] = arr[l++]
                    while (r < right) tmp[k++] = arr[r++]
                    i = right
                }
                for (j in arr.indices) arr[j] = tmp[j]
                width *= 2
            }
        }

        private fun bucketBefore(a: Int, b: Int, tasks: List<Task>): Boolean {
            val sa = tasks[a].updatedAt
            val sb = tasks[b].updatedAt
            return if (sa != sb) sa > sb else a < b
        }

        /**
         * 同序更新且只有一个任务 updatedAt 变化时，仅把该索引从旧桶搬到新桶
         * （同桶则桶内重排），不重建 10 万任务的日期桶表。多个变化/跨桶异常返回 null
         * 由调用方走全量重建，保证增量与全量排序逐项一致。
         */
        private fun updateBuckets(
            existing: List<DayBucket>,
            previous: List<Task>,
            next: List<Task>,
        ): List<DayBucket>? {
            if (previous.size != next.size) return null
            var changedIndex = -1
            for (i in next.indices) {
                val before = previous[i]
                val after = next[i]
                if (before.updatedAt == after.updatedAt) continue
                if (before.id != after.id) return null
                if (changedIndex >= 0) return null
                changedIndex = i
            }
            if (changedIndex < 0) return existing
            val byDay = HashMap<Int, IntArray>(existing.size * 2)
            for (bucket in existing) byDay[bucket.day] = bucket.indices
            val before = previous[changedIndex]
            val after = next[changedIndex]
            val oldDay = epochDayOfMillis(before.updatedAt)
            val newDay = epochDayOfMillis(after.updatedAt)
            val oldArr = byDay[oldDay] ?: return null
            val oldPos = binarySearchBucket(oldArr, previous, before.updatedAt, changedIndex)
            if (oldPos < 0) return null
            if (oldArr.size == 1) {
                byDay.remove(oldDay)
            } else {
                val remaining = IntArray(oldArr.size - 1)
                for (j in 0 until oldPos) remaining[j] = oldArr[j]
                for (j in oldPos until remaining.size) remaining[j] = oldArr[j + 1]
                byDay[oldDay] = remaining
            }
            val newArr = byDay[newDay] ?: IntArray(0)
            val insertAt = insertionPoint(newArr, next, after.updatedAt, changedIndex)
            val grown = IntArray(newArr.size + 1)
            for (j in 0 until insertAt) grown[j] = newArr[j]
            grown[insertAt] = changedIndex
            for (j in insertAt until newArr.size) grown[j + 1] = newArr[j]
            byDay[newDay] = grown
            return byDay.keys.sortedDescending().map { DayBucket(it, byDay.getValue(it)) }.filter { it.indices.isNotEmpty() }
        }

        /** 在有序桶内按 (updatedAt 倒序, index 升序) 精确定位索引。 */
        private fun binarySearchBucket(
            arr: IntArray,
            tasks: List<Task>,
            stamp: Long,
            index: Int,
        ): Int {
            var low = 0
            var high = arr.size - 1
            while (low <= high) {
                val mid = (low + high) ushr 1
                val m = arr[mid]
                val ms = tasks[m].updatedAt
                if (m == index && ms == stamp) return mid
                val targetBefore = stamp > ms || (stamp == ms && index < m)
                if (targetBefore) high = mid - 1 else low = mid + 1
            }
            return -1
        }

        /** 有序桶内插入点（updatedAt 倒序、同刻 index 升序）。 */
        private fun insertionPoint(
            arr: IntArray,
            tasks: List<Task>,
            stamp: Long,
            index: Int,
        ): Int {
            var low = 0
            var high = arr.size
            while (low < high) {
                val mid = (low + high) ushr 1
                val m = arr[mid]
                val ms = tasks[m].updatedAt
                val before = stamp > ms || (stamp == ms && index < m)
                if (before) high = mid else low = mid + 1
            }
            return low
        }

        private fun binarySearch(
            array: IntArray,
            target: Int,
        ): Int {
            var low = 0
            var high = array.size - 1
            while (low <= high) {
                val mid = (low + high) ushr 1
                val value = array[mid]
                if (value == target) return mid
                if (value < target) low = mid + 1 else high = mid - 1
            }
            return -(low + 1)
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
