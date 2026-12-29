package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.pinyin.Pinyin
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.data.model.Task
import kotlin.concurrent.Volatile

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

    /** 可检索文本是否逐字段一致（仅 updatedAt/done 等元数据变化时无需重建文档与倒排）。 */
    fun sameSearchableContent(other: SearchDoc): Boolean =
        titleLower == other.titleLower &&
            descriptionLower == other.descriptionLower &&
            subtaskTitlesLower == other.subtaskTitlesLower &&
            commentContentsLower == other.commentContentsLower

    /** 本文档所有字段的小写字符二元组（去重升序，供倒排构建与增量追加）。 */
    fun bigramKeys(): IntArray {
        val buffer = IntBuffer()
        appendBigrams(titleLower, buffer)
        descriptionLower?.let { appendBigrams(it, buffer) }
        for (title in subtaskTitlesLower) appendBigrams(title, buffer)
        for (content in commentContentsLower) appendBigrams(content, buffer)
        return buffer.sortedUnique()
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
 * 拼音/首字母按需缓存（第四十六轮；第四十八轮增候选倒排）：只对含汉字的标题/评论建投影，
 * 不参与精确检索倒排（避免给常规索引增加常驻体积）；第四十八轮起在构建投影时同步建立
 * 全拼/首字母的二元组与单字符 posting（标题 + 评论合并，任务 id 级），查询先按候选 id
 * 精确校验，命中档不再遍历任务表；候选过大或无元组时回落全表扫描。
 * 标题投影按 source 演出并行数组存储，避免为每个任务分配包装对象。
 */
internal class SearchPinyinCache private constructor(
    private val source: List<Task>,
    private val titleFull: Array<String?>,
    private val titleInitials: Array<String?>,
    private val commentFull: Map<Long, Array<String?>>,
    private val commentInitials: Map<Long, Array<String?>>,
    private val bigrams: HashSet<Int>,
    private val gramPostings: Map<Int, IntArray>,
    private val charPostings: Map<Int, IntArray>,
) {
    /** 查询词任一 bigram 不在全语料拼音投影中即可确定无拼音命中（长度 < 2 不剪枝）。 */
    fun canMatch(queryLower: String): Boolean {
        if (queryLower.length < 2) return true
        for (i in 0 until queryLower.length - 1) {
            if (SearchGramIndex.gramKey(queryLower[i], queryLower[i + 1]) !in bigrams) return false
        }
        return true
    }

    /**
     * 拼音候选剪枝（第四十八轮）：长度 ≥2 取查询各 bigram posting 中最稀有的一个作候选超集
     * （首字母前缀命中必然包含全部查询 bigram，全拼子串命中同理），单字符查字符 posting；
     * 任一元组缺失即 [SearchCandidates.None]，候选过大回落 [SearchCandidates.Sequential]。
     * 返回值只保证是真实命中的超集，最终仍由 [taskMatches]/[commentMatches] 精确校验。
     */
    fun candidates(queryLower: String): SearchCandidates {
        if (queryLower.isEmpty()) return SearchCandidates.Sequential
        if (queryLower.length == 1) {
            val posting = charPostings[queryLower[0].code] ?: return SearchCandidates.None
            return postingToCandidates(posting)
        }
        var rarest: IntArray? = null
        for (i in 0 until queryLower.length - 1) {
            val posting =
                gramPostings[SearchGramIndex.gramKey(queryLower[i], queryLower[i + 1])]
                    ?: return SearchCandidates.None
            if (rarest == null || posting.size < rarest.size) rarest = posting
        }
        val chosen = rarest ?: return SearchCandidates.None
        return postingToCandidates(chosen)
    }

    private fun postingToCandidates(posting: IntArray): SearchCandidates {
        if (posting.isEmpty()) return SearchCandidates.None
        if (posting.size > PINYIN_CANDIDATE_LIMIT) return SearchCandidates.Sequential
        val set = LongHashSet(posting.size + 1)
        posting.forEach { index ->
            if (index in source.indices) set.add(source[index].id)
        }
        return SearchCandidates.Ids(set)
    }

    /** 粗略常驻字节估算（index posting 4B/项 + 哈希桶），供记分板上限观测。 */
    fun estimatedBytes(): Long {
        var bytes = 0L
        for (posting in gramPostings.values) bytes += posting.size * 4L + 64L
        for (posting in charPostings.values) bytes += posting.size * 4L + 64L
        return bytes
    }

    /** 按 source 下标校验标题拼音命中（无汉字标题不入缓存，返回 false）。 */
    fun taskMatches(
        index: Int,
        queryLower: String,
    ): Boolean {
        if (index !in source.indices) return false
        val full = titleFull[index] ?: return false
        val initials = titleInitials[index] ?: return false
        return initials.startsWith(queryLower) || full.contains(queryLower)
    }

    fun commentMatches(
        task: Task,
        commentIndex: Int,
        queryLower: String,
    ): Boolean {
        val full = commentFull[task.id]?.getOrNull(commentIndex) ?: return false
        val initials = commentInitials[task.id]?.getOrNull(commentIndex) ?: return false
        return initials.startsWith(queryLower) || full.contains(queryLower)
    }

    companion object {
        private const val PINYIN_CANDIDATE_LIMIT = 4096

        fun build(tasks: List<Task>): SearchPinyinCache {
            val fulls = arrayOfNulls<String>(tasks.size)
            val initials = arrayOfNulls<String>(tasks.size)
            var commentFulls: HashMap<Long, Array<String?>>? = null
            var commentInitialsMap: HashMap<Long, Array<String?>>? = null
            val bigrams = HashSet<Int>()
            val gramBuilder = PinyinPostingBuilder()
            val charBuilder = PinyinPostingBuilder()

            fun addBigrams(text: String) {
                for (i in 0 until text.length - 1) {
                    bigrams.add(SearchGramIndex.gramKey(text[i], text[i + 1]))
                }
            }

            fun addPostings(
                index: Int,
                full: String,
                init: String,
            ) {
                for (ch in full) charBuilder.add(ch.code, index)
                if (init.isNotEmpty()) charBuilder.add(init[0].code, index)
                for (i in 0 until full.length - 1) {
                    gramBuilder.add(SearchGramIndex.gramKey(full[i], full[i + 1]), index)
                }
                for (i in 0 until init.length - 1) {
                    gramBuilder.add(SearchGramIndex.gramKey(init[i], init[i + 1]), index)
                }
            }

            for (index in tasks.indices) {
                val task = tasks[index]
                val titleProjection = Pinyin.project(task.title)
                if (titleProjection != null) {
                    fulls[index] = titleProjection.full
                    initials[index] = titleProjection.initials
                    addBigrams(titleProjection.full)
                    addBigrams(titleProjection.initials)
                    addPostings(index, titleProjection.full, titleProjection.initials)
                }
                if (task.comments.isNotEmpty()) {
                    val commentFull = arrayOfNulls<String>(task.comments.size)
                    val commentInit = arrayOfNulls<String>(task.comments.size)
                    var hasAny = false
                    for (ci in task.comments.indices) {
                        val projection = Pinyin.project(task.comments[ci].content) ?: continue
                        hasAny = true
                        commentFull[ci] = projection.full
                        commentInit[ci] = projection.initials
                        addBigrams(projection.full)
                        addBigrams(projection.initials)
                        addPostings(index, projection.full, projection.initials)
                    }
                    if (hasAny) {
                        val cf = commentFulls ?: HashMap<Long, Array<String?>>().also { commentFulls = it }
                        val ci = commentInitialsMap ?: HashMap<Long, Array<String?>>().also { commentInitialsMap = it }
                        cf[task.id] = commentFull
                        ci[task.id] = commentInit
                    }
                }
            }
            return SearchPinyinCache(
                source = tasks,
                titleFull = fulls,
                titleInitials = initials,
                commentFull = commentFulls ?: emptyMap(),
                commentInitials = commentInitialsMap ?: emptyMap(),
                bigrams = bigrams,
                gramPostings = gramBuilder.build(),
                charPostings = charBuilder.build(),
            )
        }
    }
}

/** 拼音 posting 构建器：存 source 下标（4B/项），同一任务连续写入同一键时只保留一次（标题/评论共用）。 */
private class PinyinPostingBuilder {
    private class Entry {
        var values = IntArray(4)
        var size = 0
        var lastIndex = -1

        fun add(index: Int) {
            if (lastIndex == index) return
            lastIndex = index
            if (size == values.size) values = values.copyOf(values.size * 2)
            values[size++] = index
        }
    }

    private val map = HashMap<Int, Entry>()

    fun add(
        key: Int,
        index: Int,
    ) {
        map.getOrPut(key) { Entry() }.add(index)
    }

    fun build(): Map<Int, IntArray> {
        val out = HashMap<Int, IntArray>(map.size * 2)
        for ((key, entry) in map) out[key] = entry.values.copyOf(entry.size)
        return out
    }
}

/**
 * 搜索文档二元组倒排索引（第四十四轮）：键为小写投影的相邻字符对（UTF-16 打包 int），
 * 值为任务 id 列表；只用于查询候选剪枝，最终仍由 [SearchDoc.matches] 精确校验，
 * 因此更新/删除后保留的旧 posting 只是安全超集，不会产生误命中。
 *
 * 查询 ≥2 字符时取最稀有 bigram 的 posting 作为候选集；任一 bigram 在所有 posting
 * 中都不存在时可确定无命中（O(查询长度) 提前返回，与全量扫描对拍一致）。
 */
internal class SearchGramIndex private constructor(
    private val postings: Map<Int, LongArray>,
    val docCount: Int,
    val entryCount: Long,
) {
    fun posting(key: Int): LongArray? = postings[key]

    /** 粗略常驻字节估算（posting 数组 + 哈希桶），供记分板上限观测。 */
    fun estimatedBytes(): Long = entryCount * 8L + postings.size * 64L

    companion object {
        fun gramKey(
            a: Char,
            b: Char,
        ): Int = (a.code shl 16) or b.code

        fun build(docs: Map<Long, SearchDoc>): SearchGramIndex {
            val builder = GramPostingBuilder()
            for ((id, doc) in docs) {
                for (gram in doc.bigramKeys()) builder.add(gram, id)
            }
            var entries = 0L
            val postings = builder.toMap()
            for (array in postings.values) entries += array.size
            return SearchGramIndex(postings, docs.size, entries)
        }
    }
}

/** 查询候选剪枝结果：Sequential = 维持原有全表按桶遍历；None = 可确定无命中。 */
internal sealed interface SearchCandidates {
    data object Sequential : SearchCandidates

    data object None : SearchCandidates

    class Ids(
        val ids: LongHashSet,
    ) : SearchCandidates
}

/** 原始 long 键开放定址集合（候选 id 成员判定零装箱）。 */
internal class LongHashSet(
    initialCapacity: Int = 16,
) {
    private var keys = LongArray(tableSize(initialCapacity))
    private var used = BooleanArray(keys.size)
    private var mask = keys.size - 1
    var size = 0
        private set

    fun add(key: Long): Boolean {
        if ((size + 1) * 2 >= keys.size) grow()
        var slot = slotOf(key)
        while (used[slot]) {
            if (keys[slot] == key) return false
            slot = (slot + 1) and mask
        }
        used[slot] = true
        keys[slot] = key
        size++
        return true
    }

    operator fun contains(key: Long): Boolean {
        var slot = slotOf(key)
        while (used[slot]) {
            if (keys[slot] == key) return true
            slot = (slot + 1) and mask
        }
        return false
    }

    /** 遍历集合内全部已占用键（顺序不保证，供候选剪枝后精确校验）。 */
    inline fun forEach(action: (Long) -> Unit) {
        for (i in keys.indices) {
            if (used[i]) action(keys[i])
        }
    }

    private fun slotOf(key: Long): Int {
        var h = key * -7046029254386353131L
        h = h xor (h ushr 33)
        h *= -49064778989728563L
        h = h xor (h ushr 33)
        return h.toInt() and mask
    }

    private fun grow() {
        val oldKeys = keys
        val oldUsed = used
        keys = LongArray(oldKeys.size * 2)
        used = BooleanArray(keys.size)
        mask = keys.size - 1
        size = 0
        for (i in oldKeys.indices) {
            if (oldUsed[i]) add(oldKeys[i])
        }
    }

    private companion object {
        fun tableSize(initialCapacity: Int): Int {
            var cap = 16
            while (cap < initialCapacity * 2) cap = cap shl 1
            return cap
        }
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
    private val grams: SearchGramIndex,
    private val gramOverlay: Map<Int, LongArray>?,
) {
    private class DayBucket(
        val day: Int,
        val indices: IntArray,
    )

    @Volatile
    private var pinyinCache: SearchPinyinCache? = null

    /** 拼音/首字母投影按需构建（首次拼音查询才付出构建成本与常驻体积）。 */
    fun pinyinCache(): SearchPinyinCache {
        pinyinCache?.let { return it }
        val built = SearchPinyinCache.build(source)
        pinyinCache = built
        return built
    }

    private fun docOf(task: Task): SearchDoc = overlays?.get(task.id) ?: docs[task.id] ?: SearchDoc.from(task)

    fun docAt(
        index: Int,
        task: Task,
    ): SearchDoc = docOf(task)

    /**
     * 查询候选剪枝：≥2 字符取最稀有 bigram 的 posting（基础 + 增量 overlay 合并）作为
     * 候选集合；任一 bigram 无 posting 直接判定无命中；候选过大的常见词回落原有按桶
     * 早停遍历。返回值只保证是真实命中的超集，最终仍逐条 [SearchDoc.matches] 校验。
     */
    fun candidates(queryLower: String): SearchCandidates {
        val length = queryLower.length
        if (length < 2) return SearchCandidates.Sequential
        var bestSize = Int.MAX_VALUE
        var bestBase: LongArray? = null
        var bestOverlay: LongArray? = null
        for (i in 0 until length - 1) {
            val key = SearchGramIndex.gramKey(queryLower[i], queryLower[i + 1])
            val base = grams.posting(key)
            val extra = gramOverlay?.get(key)
            if (base == null && extra == null) return SearchCandidates.None
            val size = (base?.size ?: 0) + (extra?.size ?: 0)
            if (size < bestSize) {
                bestSize = size
                bestBase = base
                bestOverlay = extra
            }
        }
        if (bestSize == 0) return SearchCandidates.None
        if (bestSize > CANDIDATE_LIMIT) return SearchCandidates.Sequential
        val set = LongHashSet(bestSize + 1)
        bestBase?.forEach { set.add(it) }
        bestOverlay?.forEach { set.add(it) }
        return SearchCandidates.Ids(set)
    }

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
        changedActiveIndex: Int? = null,
    ): SearchIndex? {
        if (source !== previous) return null
        val merged = HashMap<Long, SearchDoc>((overlays?.size ?: 0) + updates.size + 1)
        overlays?.let(merged::putAll)
        val addedGrams = HashMap<Int, ArrayList<Long>>()
        for ((id, task) in updates) {
            val nextDoc = SearchDoc.from(task)
            val oldDoc = overlays?.get(id) ?: docs[id]
            if (oldDoc != null && oldDoc.sameSearchableContent(nextDoc)) {
                // 勾选/改截止等仅元数据变更：跳过文档 overlay 与倒排追加，保持热路径轻量。
                continue
            }
            merged[id] = nextDoc
            for (gram in nextDoc.bigramKeys()) {
                addedGrams.getOrPut(gram) { ArrayList(2) }.add(id)
            }
        }
        val nextBuckets =
            when {
                structural -> incrementalBuckets(previous, next, buckets) ?: buildBuckets(next)
                updatedAtChanged -> updateBuckets(buckets, previous, next, changedActiveIndex) ?: buildBuckets(next)
                else -> buckets
            }
        val nextGramOverlay = mergeGramOverlay(gramOverlay, addedGrams)
        if (merged.size >= OVERLAY_LIMIT) {
            val folded = HashMap<Long, SearchDoc>(next.size * 2)
            for (task in next) {
                folded[task.id] = merged[task.id] ?: docs[task.id] ?: SearchDoc.from(task)
            }
            return SearchIndex(next, folded, null, nextBuckets, SearchGramIndex.build(folded), null)
        }
        return SearchIndex(
            next,
            docs,
            merged.ifEmpty { null },
            nextBuckets,
            grams,
            nextGramOverlay,
        )
    }

    private fun mergeGramOverlay(
        existing: Map<Int, LongArray>?,
        additions: Map<Int, ArrayList<Long>>,
    ): Map<Int, LongArray>? {
        if (additions.isEmpty()) return existing
        val merged = HashMap<Int, LongArray>((existing?.size ?: 0) + additions.size + 1)
        existing?.let(merged::putAll)
        for ((key, ids) in additions) {
            val added = LongArray(ids.size) { ids[it] }
            val previous = merged[key]
            merged[key] = if (previous == null) added else previous + added
        }
        return merged
    }

    companion object {
        private const val OVERLAY_LIMIT = 128
        private const val CANDIDATE_LIMIT = 4096

        fun build(tasks: List<Task>): SearchIndex {
            val docs = HashMap<Long, SearchDoc>(tasks.size * 2)
            for (task in tasks) docs[task.id] = SearchDoc.from(task)
            return SearchIndex(
                tasks,
                docs,
                null,
                buildBuckets(tasks),
                SearchGramIndex.build(docs),
                null,
            )
        }

        /** 诊断/记分板：构建完整索引（文档 + 倒排 + 日期桶）的常驻估算与倒排条目数。 */
        fun gramStats(index: SearchIndex): Pair<Long, Long> = index.grams.estimatedBytes() to index.grams.entryCount

        /**
         * 单元素结构变更（新建 prepend / 软删 / 恢复）的日期桶增量维护：
         * 旧桶索引整体平移 O(n)，仅把新增元素按 (updatedAt 倒序, index 升序) 插入
         * 对应本地日桶（或从旧桶摘除）；不重建/不重排 10 万任务。非单元素差异返回
         * null 由调用方回落 [buildBuckets]。
         */
        private fun incrementalBuckets(
            previous: List<Task>,
            next: List<Task>,
            buckets: List<DayBucket>,
        ): List<DayBucket>? {
            val diff = next.size - previous.size
            if (diff == 1) {
                val boundary = previous.size
                var insertAt = 0
                while (insertAt < boundary && previous[insertAt].id == next[insertAt].id) insertAt++
                if (insertAt < boundary) {
                    for (i in insertAt until boundary) {
                        if (previous[i].id != next[i + 1].id) return null
                    }
                }
                return insertIntoBuckets(buckets, insertAt, next) ?: return null
            }
            if (diff == -1) {
                val boundary = next.size
                var removeAt = 0
                while (removeAt < boundary && previous[removeAt].id == next[removeAt].id) removeAt++
                if (removeAt < boundary) {
                    for (i in removeAt until boundary) {
                        if (previous[i + 1].id != next[i].id) return null
                    }
                }
                return removeFromBuckets(buckets, removeAt)
            }
            return null
        }

        private fun insertIntoBuckets(
            buckets: List<DayBucket>,
            insertedIndex: Int,
            next: List<Task>,
        ): List<DayBucket>? {
            val stamp = next[insertedIndex].updatedAt
            val day = epochDayOfMillis(stamp)
            val out = ArrayList<DayBucket>(buckets.size + 1)
            var inserted = false
            for (bucket in buckets) {
                var indices = bucket.indices
                var shifted = false
                for (value in indices) {
                    if (value >= insertedIndex) {
                        shifted = true
                        break
                    }
                }
                if (shifted) {
                    val nextIndices = IntArray(indices.size)
                    for (i in indices.indices) {
                        val value = indices[i]
                        nextIndices[i] = if (value >= insertedIndex) value + 1 else value
                    }
                    indices = nextIndices
                }
                if (bucket.day == day) {
                    val at = insertionPoint(indices, next, stamp, insertedIndex)
                    val grown = IntArray(indices.size + 1)
                    for (i in 0 until at) grown[i] = indices[i]
                    grown[at] = insertedIndex
                    for (i in at until indices.size) grown[i + 1] = indices[i]
                    indices = grown
                    inserted = true
                }
                out += DayBucket(bucket.day, indices)
            }
            if (!inserted) {
                var position = 0
                while (position < out.size && out[position].day > day) position++
                out.add(position, DayBucket(day, intArrayOf(insertedIndex)))
            }
            return out
        }

        private fun removeFromBuckets(
            buckets: List<DayBucket>,
            removedIndex: Int,
        ): List<DayBucket>? {
            val out = ArrayList<DayBucket>(buckets.size)
            var found = false
            for (bucket in buckets) {
                val indices = bucket.indices
                var contains = false
                var needsShift = false
                for (value in indices) {
                    if (value == removedIndex) contains = true
                    if (value > removedIndex) needsShift = true
                }
                if (contains) found = true
                if (!contains && !needsShift) {
                    out += bucket
                    continue
                }
                val remaining = IntArray(indices.size - if (contains) 1 else 0)
                var outIndex = 0
                for (value in indices) {
                    if (value == removedIndex) continue
                    remaining[outIndex++] = if (value > removedIndex) value - 1 else value
                }
                if (remaining.isNotEmpty()) out += DayBucket(bucket.day, remaining)
            }
            return if (found) out else null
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
        private fun sortBucket(
            arr: IntArray,
            tasks: List<Task>,
        ) {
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

        private fun bucketBefore(
            a: Int,
            b: Int,
            tasks: List<Task>,
        ): Boolean {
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
            changedActiveIndex: Int? = null,
        ): List<DayBucket>? {
            if (previous.size != next.size) return null
            var changedIndex = -1
            if (changedActiveIndex != null) {
                if (changedActiveIndex !in next.indices) return null
                val before = previous[changedActiveIndex]
                val after = next[changedActiveIndex]
                if (before.id != after.id) return null
                if (before.updatedAt != after.updatedAt) changedIndex = changedActiveIndex
            } else {
                for (i in next.indices) {
                    val before = previous[i]
                    val after = next[i]
                    if (before.updatedAt == after.updatedAt) continue
                    if (before.id != after.id) return null
                    if (changedIndex >= 0) return null
                    changedIndex = i
                }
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
            return byDay.keys
                .sortedDescending()
                .map { DayBucket(it, byDay.getValue(it)) }
                .filter { it.indices.isNotEmpty() }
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

private fun appendBigrams(
    text: String,
    out: IntBuffer,
) {
    if (text.length < 2) return
    for (i in 0 until text.length - 1) {
        out.add(SearchGramIndex.gramKey(text[i], text[i + 1]))
    }
}

/** 原始 int 动态数组（每文档 bigram 去重排序用，避免装箱）。 */
private class IntBuffer(
    initial: Int = 16,
) {
    private var values = IntArray(initial)
    private var size = 0

    fun add(value: Int) {
        if (size == values.size) values = values.copyOf(values.size * 2)
        values[size++] = value
    }

    fun sortedUnique(): IntArray {
        if (size == 0) return IntArray(0)
        val copy = values.copyOf(size)
        copy.sort()
        var unique = 1
        for (i in 1 until copy.size) {
            if (copy[i] != copy[unique - 1]) {
                copy[unique++] = copy[i]
            }
        }
        return if (unique == copy.size) copy else copy.copyOf(unique)
    }
}

/** bigram → 任务 id 列表的构建器（开放定址 int 键 + 原始 long 列表，避免逐条装箱）。 */
private class GramPostingBuilder {
    private var keys = IntArray(64)
    private var slots = IntArray(64) { -1 }
    private var mask = 63
    private var count = 0
    private val lists = ArrayList<LongBuffer>()

    fun add(
        key: Int,
        id: Long,
    ) {
        if ((count + 1) * 2 >= keys.size) grow()
        var slot = slotOf(key)
        while (slots[slot] != -1) {
            if (keys[slot] == key) {
                lists[slots[slot]].add(id)
                return
            }
            slot = (slot + 1) and mask
        }
        keys[slot] = key
        slots[slot] = count
        val list = LongBuffer()
        list.add(id)
        lists.add(list)
        count++
    }

    fun toMap(): Map<Int, LongArray> {
        val out = HashMap<Int, LongArray>(count * 2)
        for (slot in slots.indices) {
            val index = slots[slot]
            if (index >= 0) out[keys[slot]] = lists[index].toArray()
        }
        return out
    }

    private fun slotOf(key: Int): Int {
        var h = key * -1640531527
        h = h xor (h ushr 16)
        return h and mask
    }

    private fun grow() {
        val oldKeys = keys
        val oldSlots = slots
        keys = IntArray(oldKeys.size * 2)
        slots = IntArray(keys.size) { -1 }
        mask = keys.size - 1
        for (i in oldKeys.indices) {
            val index = oldSlots[i]
            if (index < 0) continue
            var slot = slotOf(oldKeys[i])
            while (slots[slot] != -1) slot = (slot + 1) and mask
            keys[slot] = oldKeys[i]
            slots[slot] = index
        }
    }
}

private class LongBuffer(
    initial: Int = 8,
) {
    private var values = LongArray(initial)
    private var size = 0

    fun add(value: Long) {
        if (size == values.size) values = values.copyOf(values.size * 2)
        values[size++] = value
    }

    fun toArray(): LongArray = values.copyOf(size)
}
