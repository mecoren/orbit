package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.data.AppInsightsCalc
import cn.wait.orbit.cmp.data.DigestLogic
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.RelationIndex
import cn.wait.orbit.cmp.data.SearchIndex
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.TaskFilterIndex
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.filterLogbook
import cn.wait.orbit.cmp.data.groupEisenhower
import cn.wait.orbit.cmp.data.groupTasksByDay
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.junit.Test
import java.io.File
import kotlin.math.ceil
import kotlin.test.assertTrue

/**
 * CMP 桌面性能记分板（阶段一冻结基线，后续运行时阶段对照用）。
 *
 * 工作负载固定为 1k / 20k / 100k 任务，每项在预热后取多次样本的中位数与 p95；
 * 结果写入 `build/perf/cmp-scorecard.json`，由 `perf-metrics/cmp-scorecard.mjs` 做
 * fail-closed 门禁。断言只防数量级异常，阈值判定在脚本侧完成。
 */
class CmpScorecardTest {
    private val storageJson =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = false
        }

    private class CountingStorage(
        initial: String? = null,
    ) : OrbitStorage {
        var writtenBytes = 0L
            private set
        var writeCalls = 0
            private set
        var snapshotWrites = 0
            private set
        var journalAppends = 0
            private set
        private var text: String? = initial
        private var journal: String? = null

        override val supportsJournal: Boolean get() = true

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
            snapshotWrites += 1
            writtenBytes += text.encodeToByteArray().size.toLong()
            writeCalls += 1
        }

        override fun readJournal(): String? = journal

        override fun appendJournal(line: String) {
            journal = (journal ?: "") + line + "\n"
            journalAppends += 1
            writtenBytes += line.encodeToByteArray().size.toLong() + 1
            writeCalls += 1
        }

        override fun writeJournal(text: String) {
            journal = text
        }

        override fun clearJournal() {
            journal = null
        }

        fun resetCounters() {
            writtenBytes = 0L
            writeCalls = 0
            snapshotWrites = 0
            journalAppends = 0
        }
    }

    private fun buildTasks(count: Int): List<Task> {
        val today = LocalDate(2026, 12, 24).toEpochDays().toInt()
        return (1..count).map { i ->
            Task(
                id = i.toLong(),
                uuid = "score-$i",
                // 第四十八轮：唯一汉字标题（拼音命中基准；其余任务保持同前缀标题）。
                title = if (i == count / 2) "稀有点检专属" else "性能任务 $i",
                description =
                    when {
                        // 第四十六轮：唯一稀有词任务（搜索命中候选路径的命中基准）。
                        i == count / 2 -> "记分板样本描述 $i 稀有点检专属"
                        i % 5 == 0 -> "记分板样本描述 $i"
                        else -> ""
                    },
                projectId = (i % 8).toLong(),
                priority = i % 6,
                status = if (i % 3 == 0) TaskStatus.DONE else TaskStatus.PENDING,
                doneAt = if (i % 3 == 0) today - (i % 300) else null,
                dueDate = if (i % 7 == 0) null else today + (i % 60) - 10,
                dueTime = if (i % 4 == 0) 9 * 60 + (i % 600) else null,
                position = i,
                createdAt = today - 30,
                updatedAt = epochDayStartMillis(today),
            )
        }
    }

    private fun projects(): List<Project> =
        (1L..8L).map {
            Project(it, "p-$it", "项目 $it", sortOrder = it.toInt())
        }

    private fun median(values: List<Double>): Double {
        val sorted = values.sorted()
        val mid = sorted.size / 2
        return if (sorted.size % 2 == 1) sorted[mid] else (sorted[mid - 1] + sorted[mid]) / 2.0
    }

    private fun p95(values: List<Double>): Double {
        val sorted = values.sorted()
        val index = ceil((sorted.size - 1) * 0.95).toInt().coerceIn(0, sorted.lastIndex)
        return sorted[index]
    }

    private fun <T> sampleMs(
        warmups: Int = 1,
        runs: Int = 5,
        block: () -> T,
    ): List<Double> {
        repeat(warmups) { block() }
        return (1..runs).map {
            val start = System.nanoTime()
            block()
            (System.nanoTime() - start) / 1_000_000.0
        }
    }

    private fun round3(value: Double): Double = kotlin.math.round(value * 1000) / 1000.0

    private fun round6(value: Double): Double = kotlin.math.round(value * 1_000_000) / 1_000_000.0

    private fun heapMb(): Long {
        System.gc()
        Thread.sleep(120)
        val runtime = Runtime.getRuntime()
        return (runtime.totalMemory() - runtime.freeMemory()) / 1024 / 1024
    }

    private fun workload(count: Int): Map<String, Double> {
        val tasks = buildTasks(count)
        val projectList = projects()
        val metrics = LinkedHashMap<String, Double>()

        val heap = heapMb()
        metrics["heapMb"] = heap.toDouble()

        val spec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val options = TaskListOptions(hideCompleted = true)
        val filtered =
            measurePair {
                TaskQuery.filter(tasks, spec, options, emptySet())
            }
        assertTrue(filtered.first.isNotEmpty())
        val filterSortMedian = median(filtered.second)
        metrics["filterSortMs"] = round3(filterSortMedian)
        metrics["filterSortP95Ms"] = round3(p95(filtered.second))

        val stats =
            measurePair {
                StatsCalc.aggregate(tasks, projectList, 2026)
            }
        assertTrue(stats.first.total == count)
        metrics["statsMs"] = round3(median(stats.second))
        metrics["statsP95Ms"] = round3(p95(stats.second))

        val fullData = OrbitData(tasks = tasks, projects = projectList)
        val encoded = storageJson.encodeToString(OrbitData.serializer(), fullData)
        val fullBytes = encoded.encodeToByteArray().size.toLong()
        metrics["fullSnapshotBytes"] = fullBytes.toDouble()

        val encodeTimes =
            sampleMs(runs = 3) {
                storageJson.encodeToString(OrbitData.serializer(), fullData)
            }
        metrics["encodeMs"] = round3(median(encodeTimes))

        val decodeTimes =
            sampleMs(runs = 3) {
                storageJson.decodeFromString(OrbitData.serializer(), encoded)
            }
        metrics["decodeMs"] = round3(median(decodeTimes))

        val loadTimes =
            sampleMs(warmups = 1, runs = 3) {
                OrbitRepository(CountingStorage(encoded))
            }
        metrics["coldLoadMs"] = round3(median(loadTimes))

        // 搜索：仓库就绪后测 5 次，保留派生索引缓存的影响（与生产查询路径一致）。
        val searchRepo = OrbitRepository(CountingStorage(encoded))
        searchRepo.search("性能任务 1")
        val searchTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.search("性能任务 1")
            }
        assertTrue(searchRepo.search("性能任务 1").tasks.isNotEmpty())
        metrics["searchMs"] = round3(median(searchTimes))
        metrics["searchP95Ms"] = round3(p95(searchTimes))
        metrics["searchWarmMs"] = round3(median(searchTimes))

        // 倒排剪枝组（第四十四轮）：未命中查询的 O(查询长度) 提前返回 vs 旧全量按桶扫描基线。
        val activeForSearch = searchRepo.activeTasks
        val missQuery = "qz"
        val missLower = missQuery.lowercase()
        val indexBuildStart = System.nanoTime()
        val baselineIndex = SearchIndex.build(activeForSearch)
        val indexBuildMs = (System.nanoTime() - indexBuildStart) / 1_000_000.0
        metrics["searchIndexBuildMs"] = round3(indexBuildMs)
        val (indexBytes, gramEntries) = SearchIndex.gramStats(baselineIndex)
        metrics["searchIndexBytes"] = indexBytes.toDouble()
        metrics["searchGramEntries"] = gramEntries.toDouble()
        var baselineHits = 0
        val scanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var hits = 0
                baselineIndex.forEachTaskInOrder(activeForSearch) { i, task ->
                    if (baselineIndex.docAt(i, task).matches(missLower)) hits++
                    true
                }
                baselineHits = hits
            }
        assertTrue(baselineHits == 0, "基线全量扫描 miss 查询不应命中任务")
        val scanMedian = median(scanTimes)
        metrics["searchScanMs"] = round3(scanMedian)
        repeat(5) { searchRepo.search(missQuery) }
        val missBatch = 200
        val missSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(missBatch) { searchRepo.search(missQuery) }
                (System.nanoTime() - start) / 1_000_000.0 / missBatch
            }
        val missMedian = median(missSamples)
        assertTrue(searchRepo.search(missQuery).tasks.isEmpty() && searchRepo.search(missQuery).comments.isEmpty())
        metrics["searchMissMs"] = round6(missMedian)
        metrics["searchMissSpeedup"] =
            if (missMedian > 0.0) round3(scanMedian / missMedian) else 0.0

        // 结构化过滤与关键词筛选倒排（第四十五轮）：旧全量扫描基线 vs 倒排候选剪枝。
        val fixedTodayDay = LocalDate(2026, 12, 24).toEpochDays().toInt()
        val filterIndexBuildStart = System.nanoTime()
        val filterIndexProbe = TaskFilterIndex.build(activeForSearch)
        val filterIndexBuildMs = (System.nanoTime() - filterIndexBuildStart) / 1_000_000.0
        metrics["filterIndexBuildMs"] = round3(filterIndexBuildMs)
        metrics["filterIndexBytes"] = filterIndexProbe.estimatedBytes().toDouble()

        val structuredMissQuery = SearchQuery.parse("has:attachment")
        var structuredBaselineHits = 0
        val structuredScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var hits = 0
                baselineIndex.forEachTaskInOrder(activeForSearch) { _, task ->
                    if (structuredMissQuery.matches(task, fixedTodayDay, emptySet(), null)) hits++
                    true
                }
                structuredBaselineHits = hits
            }
        assertTrue(structuredBaselineHits == 0, "结构化基线扫描 has:attachment 不应命中任务")
        val structuredScanMedian = median(structuredScanTimes)
        metrics["searchStructuredScanMs"] = round3(structuredScanMedian)
        repeat(5) { searchRepo.searchQuery(structuredMissQuery, fixedTodayDay) }
        val structuredMissBatch = 200
        val structuredMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(structuredMissBatch) { searchRepo.searchQuery(structuredMissQuery, fixedTodayDay) }
                (System.nanoTime() - start) / 1_000_000.0 / structuredMissBatch
            }
        val structuredMissMedian = median(structuredMissSamples)
        metrics["searchStructuredMissMs"] = round6(structuredMissMedian)
        metrics["searchStructuredMissSpeedup"] =
            if (structuredMissMedian > 0.0) round3(structuredScanMedian / structuredMissMedian) else 0.0
        val structuredHitQuery = SearchQuery.parse("is:done due:none priority:3")
        repeat(2) { searchRepo.searchQuery(structuredHitQuery, fixedTodayDay) }
        assertTrue(searchRepo.searchQuery(structuredHitQuery, fixedTodayDay).result.tasks.isNotEmpty())
        val structuredHitTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.searchQuery(structuredHitQuery, fixedTodayDay)
            }
        metrics["searchStructuredHitMs"] = round3(median(structuredHitTimes))

        val keywordSpec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val keywordMissOptions = TaskListOptions(hideCompleted = false, keyword = "qz")
        val keywordScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                TaskQuery.filter(activeForSearch, keywordSpec, keywordMissOptions, emptySet())
            }
        val keywordScanMedian = median(keywordScanTimes)
        metrics["filterKeywordScanMs"] = round3(keywordScanMedian)
        repeat(5) { searchRepo.taskList(keywordSpec, keywordMissOptions, emptySet()) }
        val keywordMissBatch = 100
        val keywordMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(keywordMissBatch) { i ->
                    searchRepo.taskList(keywordSpec, keywordMissOptions.copy(keyword = "qz$i"), emptySet())
                }
                (System.nanoTime() - start) / 1_000_000.0 / keywordMissBatch
            }
        val keywordMissMedian = median(keywordMissSamples)
        metrics["filterKeywordMissMs"] = round6(keywordMissMedian)
        metrics["filterKeywordMissSpeedup"] =
            if (keywordMissMedian > 0.0) round3(keywordScanMedian / keywordMissMedian) else 0.0
        val keywordHitOptions = TaskListOptions(hideCompleted = false, keyword = "性能任务 1")
        val keywordHitBaseline = TaskQuery.filter(activeForSearch, keywordSpec, keywordHitOptions, emptySet())
        assertTrue(keywordHitBaseline.isNotEmpty(), "关键词命中基线不应为空")
        val keywordHitTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.taskList(keywordSpec, keywordHitOptions, emptySet())
            }
        val keywordHitResult = searchRepo.taskList(keywordSpec, keywordHitOptions, emptySet())
        assertTrue(keywordHitResult.map { it.id } == keywordHitBaseline.map { it.id }, "关键词命中结果应与全量过滤一致")
        metrics["filterKeywordHitMs"] = round3(median(keywordHitTimes))

        // 索引后的首次查询：包含一次同序变更的派生索引/搜索文档增量和查询本身。
        val searchEditRepo = OrbitRepository(CountingStorage(encoded))
        searchEditRepo.search("性能任务 1")
        val searchEditIds = tasks.filter { !it.done }.take(10).map { it.id }
        val searchAfterEdit =
            searchEditIds.map { id ->
                searchEditRepo.toggleDone(id)
                val start = System.nanoTime()
                val hit = searchEditRepo.search("性能任务 1")
                val ms = (System.nanoTime() - start) / 1_000_000.0
                assertTrue(hit.tasks.isNotEmpty())
                ms
            }
        metrics["searchAfterEditMs"] = round3(median(searchAfterEdit))

        val fixedToday = LocalDate(2026, 12, 24)
        val statsRepo = OrbitRepository(CountingStorage(encoded))
        statsRepo.stats(2026, fixedToday)
        val statsWarmTimes =
            sampleMs(warmups = 1, runs = 5) {
                statsRepo.stats(2026, fixedToday)
            }
        metrics["statsWarmMs"] = round3(median(statsWarmTimes))
        val statsEditIds =
            tasks
                .filter { !it.done }
                .drop(10)
                .take(10)
                .map { it.id }
        val statsAfterEdit =
            statsEditIds.map { id ->
                statsRepo.toggleDone(id)
                val start = System.nanoTime()
                val summary = statsRepo.stats(2026, fixedToday)
                val ms = (System.nanoTime() - start) / 1_000_000.0
                assertTrue(summary.total > 0)
                ms
            }
        metrics["statsAfterEditMs"] = round3(median(statsAfterEdit))

        val filterRepo = OrbitRepository(CountingStorage(encoded))
        filterRepo.taskList(spec, options, emptySet())
        val filterWarmTimes =
            sampleMs(warmups = 1, runs = 5) {
                filterRepo.taskList(spec, options, emptySet())
            }
        metrics["filterWarmMs"] = round3(median(filterWarmTimes))

        // 单槽快路径微基准：500 次命中平均微秒级耗时，与全量过滤基线算加速比。
        val warmBatch = 500
        repeat(50) { filterRepo.taskList(spec, options, emptySet()) }
        val warmUsSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(warmBatch) { filterRepo.taskList(spec, options, emptySet()) }
                (System.nanoTime() - start) / 1000.0 / warmBatch
            }
        val warmUsMedian = median(warmUsSamples)
        metrics["filterWarmAvgMs"] = round6(warmUsMedian / 1000.0)
        metrics["filterWarmSpeedup"] =
            if (warmUsMedian > 0.0) round3((filterSortMedian * 1000.0) / warmUsMedian) else 0.0

        // UI 派生摘要（第四十五轮）：旧全表扫描 vs 增量直方图 O(1)。
        val summaryViews = QuickView.entries
        var summaryBaselineSink = 0
        val summaryScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var doneToday = 0
                var load = 0
                for (task in activeForSearch) {
                    if (task.done && task.doneAt == fixedTodayDay) doneToday++
                    if (!task.done && task.dueDate == fixedTodayDay) load += (task.durationMinutes ?: 0).coerceAtLeast(0)
                }
                val counts = TaskQuery.countAll(summaryViews, activeForSearch, fixedTodayDay)
                summaryBaselineSink = doneToday + load + counts.size
            }
        assertTrue(summaryBaselineSink > 0)
        val summaryScanMedian = median(summaryScanTimes)
        metrics["summaryScanMs"] = round3(summaryScanMedian)
        val summaryRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        summaryRepo.todaySummary(fixedTodayDay)
        summaryRepo.quickViewCounts(summaryViews, fixedTodayDay)
        val summaryBatch = 500
        var summarySink = 0
        val summarySamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(summaryBatch) {
                    val todaySummary = summaryRepo.todaySummary(fixedTodayDay)
                    val counts = summaryRepo.quickViewCounts(summaryViews, fixedTodayDay)
                    summarySink += todaySummary.doneToday + todaySummary.loadMinutes + counts.size
                }
                (System.nanoTime() - start) / 1_000_000.0 / summaryBatch
            }
        assertTrue(summarySink > 0)
        val summaryMedian = median(summarySamples)
        metrics["summaryIndexedMs"] = round6(summaryMedian)
        metrics["summarySpeedup"] =
            if (summaryMedian > 0.0) round3(summaryScanMedian / summaryMedian) else 0.0
        val summaryEditIds = tasks.filter { !it.done }.drop(20).take(10).map { it.id }
        val summaryAfterEdit =
            summaryEditIds.map { id ->
                summaryRepo.toggleDone(id)
                val start = System.nanoTime()
                val todaySummary = summaryRepo.todaySummary(fixedTodayDay)
                val counts = summaryRepo.quickViewCounts(summaryViews, fixedTodayDay)
                val ms = (System.nanoTime() - start) / 1_000_000.0
                assertTrue(todaySummary.doneToday >= 0 && counts.isNotEmpty())
                ms
            }
        runBlocking { summaryRepo.flush() }
        metrics["todaySummaryAfterEditMs"] = round3(median(summaryAfterEdit))

        // 第四十六轮：搜索命中候选 id 路径（稀有词）vs 旧全表桶序校验（命中档 ≥1000×）。
        val rareQuery = "稀有点检专属"
        val rareLower = rareQuery.lowercase()
        val rareScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var hits = 0
                baselineIndex.forEachTaskInOrder(activeForSearch) { i, task ->
                    if (baselineIndex.docAt(i, task).matches(rareLower)) hits++
                    true
                }
                assertTrue(hits >= 1, "稀有词基线应命中唯一任务")
            }
        val rareScanMedian = median(rareScanTimes)
        metrics["searchHitScanMs"] = round3(rareScanMedian)
        repeat(5) { searchRepo.search(rareQuery) }
        assertTrue(searchRepo.search(rareQuery).tasks.isNotEmpty())
        val searchHitBatch = 200
        val searchHitSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(searchHitBatch) { searchRepo.search(rareQuery) }
                (System.nanoTime() - start) / 1_000_000.0 / searchHitBatch
            }
        val searchHitMedian = median(searchHitSamples)
        metrics["searchHitMs"] = round6(searchHitMedian)
        metrics["searchHitSpeedup"] =
            if (searchHitMedian > 0.0) round3(rareScanMedian / searchHitMedian) else 0.0

        // 列表结构化未命中（收藏视图空集）：倒排缺失 O(1) vs 旧全表过滤。
        val favoriteMissSpec = TaskListSpec(title = "收藏", quickView = QuickView.FAVORITE)
        val missOptions = TaskListOptions(hideCompleted = true)
        val listMissScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                TaskQuery.filter(activeForSearch, favoriteMissSpec, missOptions, emptySet())
            }
        val listMissScanMedian = median(listMissScanTimes)
        metrics["listStructuredMissScanMs"] = round3(listMissScanMedian)
        // 预热过滤倒排（若尚未构建）；每轮换 title 避开单槽/LRU 命中。
        searchRepo.taskList(favoriteMissSpec.copy(title = "收藏-预热"), missOptions, emptySet())
        val listMissBatch = 500
        val listMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(listMissBatch) { i ->
                    val spec = favoriteMissSpec.copy(title = "收藏-$i")
                    assertTrue(searchRepo.taskList(spec, missOptions, emptySet()).isEmpty())
                }
                (System.nanoTime() - start) / 1_000_000.0 / listMissBatch
            }
        val listMissMedian = median(listMissSamples)
        metrics["listStructuredMissMs"] = round6(listMissMedian)
        metrics["listStructuredMissSpeedup"] =
            if (listMissMedian > 0.0) round3(listMissScanMedian / listMissMedian) else 0.0

        // 保存筛选器未命中（收藏为空）：条件倒排候选 vs 旧全表 matchesConditions。
        val missConditions = TaskFilterConditions(favoriteOnly = true)
        val savedMissScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                activeForSearch.filter { TaskQuery.matchesConditions(it, missConditions, fixedTodayDay) }
            }
        val savedMissScanMedian = median(savedMissScanTimes)
        metrics["savedFilterMissScanMs"] = round3(savedMissScanMedian)
        assertTrue(searchRepo.savedFilterTasks(missConditions, fixedTodayDay).isEmpty())
        val savedMissBatch = 500
        val savedMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(savedMissBatch) { assertTrue(searchRepo.savedFilterCount(missConditions, fixedTodayDay) == 0) }
                (System.nanoTime() - start) / 1_000_000.0 / savedMissBatch
            }
        val savedMissMedian = median(savedMissSamples)
        metrics["savedFilterMissMs"] = round6(savedMissMedian)
        metrics["savedFilterMissSpeedup"] =
            if (savedMissMedian > 0.0) round3(savedMissScanMedian / savedMissMedian) else 0.0

        // 日历区间：空区间倒排缺失 O(1) vs 旧 groupTasksByDay 全表；命中档延迟上限。
        val calendarMissStart = fixedTodayDay + 500
        val calendarMissEnd = fixedTodayDay + 530
        val calendarMissScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                groupTasksByDay(activeForSearch, calendarMissStart, calendarMissEnd)
            }
        val calendarMissScanMedian = median(calendarMissScanTimes)
        metrics["calendarRangeMissScanMs"] = round3(calendarMissScanMedian)
        assertTrue(searchRepo.tasksDueBetween(calendarMissStart, calendarMissEnd).isEmpty())
        val calendarMissBatch = 500
        val calendarMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(calendarMissBatch) { assertTrue(searchRepo.tasksDueBetween(calendarMissStart, calendarMissEnd).isEmpty()) }
                (System.nanoTime() - start) / 1_000_000.0 / calendarMissBatch
            }
        val calendarMissMedian = median(calendarMissSamples)
        metrics["calendarRangeMissMs"] = round6(calendarMissMedian)
        metrics["calendarRangeMissSpeedup"] =
            if (calendarMissMedian > 0.0) round3(calendarMissScanMedian / calendarMissMedian) else 0.0
        val calendarHitSample = searchRepo.tasksDueBetween(fixedTodayDay - 2, fixedTodayDay + 3)
        assertTrue(calendarHitSample.isNotEmpty(), "日历命中区间应非空")
        val calendarHitTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.tasksDueBetween(fixedTodayDay - 2, fixedTodayDay + 3)
            }
        metrics["calendarRangeHitMs"] = round3(median(calendarHitTimes))

        // Logbook：不存在项目未命中 O(1) vs 旧 filterLogbook 全表；命中档延迟上限。
        val logbookMissScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                filterLogbook(activeForSearch, fixedTodayDay, 1, 999_999L)
            }
        val logbookMissScanMedian = median(logbookMissScanTimes)
        metrics["logbookMissScanMs"] = round3(logbookMissScanMedian)
        assertTrue(searchRepo.logbookTasks(fixedTodayDay, 1, 999_999L).isEmpty())
        val logbookMissBatch = 500
        val logbookMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(logbookMissBatch) { assertTrue(searchRepo.logbookTasks(fixedTodayDay, 1, 999_999L).isEmpty()) }
                (System.nanoTime() - start) / 1_000_000.0 / logbookMissBatch
            }
        val logbookMissMedian = median(logbookMissSamples)
        metrics["logbookMissMs"] = round6(logbookMissMedian)
        metrics["logbookMissSpeedup"] =
            if (logbookMissMedian > 0.0) round3(logbookMissScanMedian / logbookMissMedian) else 0.0
        assertTrue(searchRepo.logbookTasks(fixedTodayDay, 30, null).isNotEmpty(), "Logbook 近 30 天应有完成项")
        val logbookHitTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.logbookTasks(fixedTodayDay, 30, null)
            }
        metrics["logbookHitMs"] = round3(median(logbookHitTimes))

        // 提醒：无提醒任务到期扫描 O(1) vs 旧全表 flatMap；带提醒命中档延迟上限。
        val reminderNow = epochDayStartMillis(fixedTodayDay) + 86_400_000L
        val reminderScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                activeForSearch
                    .flatMap { task ->
                        if (task.done) return@flatMap emptyList()
                        task.reminders.filter { !it.notified && it.remindAt <= reminderNow }.map { task to it }
                    }.sortedBy { it.second.remindAt }
            }
        val reminderScanMedian = median(reminderScanTimes)
        metrics["reminderScanMs"] = round3(reminderScanMedian)
        assertTrue(searchRepo.dueReminders(reminderNow).isEmpty())
        val reminderBatch = 500
        val reminderSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(reminderBatch) { assertTrue(searchRepo.dueReminders(reminderNow).isEmpty()) }
                (System.nanoTime() - start) / 1_000_000.0 / reminderBatch
            }
        val reminderMedian = median(reminderSamples)
        metrics["reminderLookupMs"] = round6(reminderMedian)
        metrics["reminderLookupSpeedup"] =
            if (reminderMedian > 0.0) round3(reminderScanMedian / reminderMedian) else 0.0
        val reminderHitRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        val reminderSeedId = tasks.first { !it.done && it.id > count / 3 }.id
        reminderHitRepo.addReminder(reminderSeedId, reminderNow + 60_000L)
        assertTrue(reminderHitRepo.dueReminders(reminderNow + 120_000L).size == 1)
        val reminderHitTimes =
            sampleMs(warmups = 1, runs = 5) {
                reminderHitRepo.dueReminders(reminderNow + 120_000L)
            }
        metrics["reminderHitMs"] = round3(median(reminderHitTimes))
        runBlocking { reminderHitRepo.flush() }

        // 任务关联出边索引：100k 关系按 id 过滤 vs O(1) 分组表。
        val relationList =
            (1L..100_000L).map { rid ->
                TaskRelation(
                    id = rid,
                    uuid = "rel-$rid",
                    taskId = (rid % 10_000L) + 1L,
                    otherTaskId = (rid % 10_000L) + 2L,
                    createdAt = fixedTodayDay,
                    updatedAt = epochDayStartMillis(fixedTodayDay),
                )
            }
        val relationIndex = RelationIndex(relationList)
        val relationLookupIds = (0 until 100).map { ((it * 97) % 10_000L) + 1L }
        var relationSink = 0
        val relationScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var sum = 0
                for (id in relationLookupIds) {
                    sum += relationList.filter { it.taskId == id && it.deletedAt == null }.size
                }
                relationSink = sum
                sum
            }
        val relationLookupTimes =
            sampleMs(warmups = 1, runs = 5) {
                val rounds = 200
                var sum = 0
                repeat(rounds) {
                    var inner = 0
                    for (id in relationLookupIds) inner += relationIndex.count(id)
                    sum += inner
                }
                relationSink = sum
                sum.toDouble() / rounds
            }
        assertTrue(relationSink > 0)
        val relationScanMedian = median(relationScanTimes)
        val relationLookupMedian = median(relationLookupTimes) / 200.0
        metrics["relationScanMs"] = round3(relationScanMedian)
        metrics["relationLookupMs"] = round6(relationLookupMedian)
        metrics["relationLookupSpeedup"] =
            if (relationLookupMedian > 0.0) round3(relationScanMedian / relationLookupMedian) else 0.0

        // 周回顾延迟（命中档上限观测）与第五十八轮单槽 memo。
        assertTrue(searchRepo.weeklyReview(fixedTodayDay).overdue.isNotEmpty())
        val reviewScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                searchRepo.weeklyReviewComputed(fixedTodayDay)
            }
        val reviewScanMedian = median(reviewScanTimes)
        metrics["weeklyReviewScanMs"] = round3(reviewScanMedian)
        assertTrue(
            searchRepo.weeklyReviewComputed(fixedTodayDay) == searchRepo.weeklyReview(fixedTodayDay),
            "weeklyReview 单槽 memo 结果应与未缓存归集逐项一致",
        )
        val reviewBatch = 500
        var reviewSink = 0
        val reviewCachedSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(reviewBatch) {
                    val buckets = searchRepo.weeklyReview(fixedTodayDay)
                    reviewSink += buckets.overdue.size + buckets.undated.size + buckets.stalled.size
                }
                (System.nanoTime() - start) / 1_000_000.0 / reviewBatch
            }
        assertTrue(reviewSink > 0)
        val reviewCachedMedian = median(reviewCachedSamples)
        metrics["weeklyReviewCachedMs"] = round6(reviewCachedMedian)
        metrics["weeklyReviewSpeedup"] =
            if (reviewCachedMedian > 0.0) round3(reviewScanMedian / reviewCachedMedian) else 0.0
        val reviewTimes =
            sampleMs(warmups = 1, runs = 3) {
                searchRepo.weeklyReview(fixedTodayDay)
            }
        metrics["weeklyReviewMs"] = round3(median(reviewTimes))

        // 单任务写（评论）200 次：定位表替换替代全表 map。
        val commentRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        commentRepo.activeTasks
        commentRepo.taskList(spec, options, emptySet())
        commentRepo.search("性能任务 1")
        commentRepo.stats(2026, LocalDate(2026, 12, 24))
        val commentIds = tasks.filter { !it.done }.drop(30).take(200).map { it.id }
        commentRepo.addComment(commentIds.first(), "预热评论")
        val commentSamples = ArrayList<Double>(commentIds.size)
        for (id in commentIds) {
            val start = System.nanoTime()
            commentRepo.addComment(id, "记分板写路径样本")
            commentSamples += (System.nanoTime() - start) / 1_000_000.0
        }
        runBlocking { commentRepo.flush() }
        metrics["addCommentAvgMs"] = round3(commentSamples.average())
        metrics["addCommentP95Ms"] = round3(p95(commentSamples))

        // 单条勾选 200 次：异步落盘生产档，分别记录主线程变异耗时与单次落盘字节。
        val toggleRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        val ids = tasks.filter { !it.done }.take(200).map { it.id }
        toggleRepo.toggleDone(ids.first())
        runBlocking { toggleRepo.flush() }
        val toggleSamples = ArrayList<Double>(ids.size)
        for (id in ids) {
            val start = System.nanoTime()
            toggleRepo.toggleDone(id)
            toggleSamples += (System.nanoTime() - start) / 1_000_000.0
        }
        runBlocking { toggleRepo.flush() }
        metrics["singleToggleAvgMs"] = round3(toggleSamples.average())
        metrics["singleToggleP95Ms"] = round3(p95(toggleSamples))

        // 写索引定位（第四十五轮）：O(1) 位置表查询 vs 线性扫描 10 万任务。
        val lookupPositions = searchRepo.activePositionsSnapshot()
        val lookupIds = (0 until 100).map { tasks[(it * 97 + 1) % tasks.size].id }
        var lookupSink = 0
        val lookupScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var sum = 0
                for (id in lookupIds) sum += activeForSearch.indexOfFirst { it.id == id }
                lookupSink = sum
                sum
            }
        val lookupIndexTimes =
            sampleMs(warmups = 1, runs = 5) {
                val rounds = 200
                var sum = 0
                repeat(rounds) {
                    var inner = 0
                    for (id in lookupIds) inner += lookupPositions[id] ?: -1
                    sum += inner
                }
                lookupSink = sum
                sum.toDouble() / rounds
            }
        assertTrue(lookupSink > 0)
        val lookupScanMedian = median(lookupScanTimes)
        val lookupIndexMedian = median(lookupIndexTimes) / 200.0
        metrics["writeLookupScanMs"] = round3(lookupScanMedian)
        metrics["writeLookupIndexedMs"] = round6(lookupIndexMedian)
        metrics["writeIndexLookupSpeedup"] =
            if (lookupIndexMedian > 0.0) round3(lookupScanMedian / lookupIndexMedian) else 0.0

        val singleEditStorage = CountingStorage(encoded)
        val singleEditRepo = OrbitRepository(singleEditStorage, asyncPersist = true)
        runBlocking { singleEditRepo.flush() }
        singleEditStorage.resetCounters()
        singleEditRepo.toggleDone(ids.first())
        runBlocking { singleEditRepo.flush() }
        val singleEditBytes = singleEditStorage.writtenBytes.coerceAtLeast(0L)
        metrics["singleEditPersistBytes"] = singleEditBytes.toDouble()
        metrics["singleEditWriteCalls"] = singleEditStorage.writeCalls.toDouble()
        metrics["singleEditSnapshotWrites"] = singleEditStorage.snapshotWrites.toDouble()
        metrics["singleEditJournalAppends"] = singleEditStorage.journalAppends.toDouble()
        metrics["writeAmplificationRatio"] =
            if (singleEditBytes > 0) round3(fullBytes.toDouble() / singleEditBytes) else 0.0

        val batchRepo = OrbitRepository(CountingStorage(), asyncPersist = true)
        batchRepo.restore(fullData)
        val batchIds = tasks.filter { !it.done }.take(2_000).map { it.id }
        val batchTimes = ArrayList<Double>(3)
        repeat(4) { round ->
            val start = System.nanoTime()
            batchRepo.batchSetDone(batchIds)
            if (round > 0) batchTimes += (System.nanoTime() - start) / 1_000_000.0
            batchRepo.batchUpdate(batchIds) {
                it.copy(status = TaskStatus.PENDING, doneAt = null, doneAtMs = null)
            }
        }
        runBlocking { batchRepo.flush() }
        metrics["batchDoneMs"] = round3(median(batchTimes))

        val batchStorage = CountingStorage(encoded)
        val batchPersistRepo = OrbitRepository(batchStorage, asyncPersist = true)
        runBlocking { batchPersistRepo.flush() }
        batchStorage.resetCounters()
        val batchResult = batchPersistRepo.batchSetDone(batchIds)
        runBlocking { batchPersistRepo.flush() }
        val batchPersistBytes = batchStorage.writtenBytes.coerceAtLeast(0L)
        metrics["batchPersistBytes"] = batchPersistBytes.toDouble()
        metrics["batchSnapshotWrites"] = batchStorage.snapshotWrites.toDouble()
        metrics["batchJournalAppends"] = batchStorage.journalAppends.toDouble()
        metrics["batchWriteAmplificationRatio"] =
            if (batchPersistBytes > 0) round3(fullBytes.toDouble() / batchPersistBytes) else 0.0
        assertTrue(batchResult.changed > 0)

        // 结构变更组：新建/软删/恢复在派生索引已热时不再走全量重建，且仍只追加增量帧。
        val structuralSpec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)

        fun warmStructural(repo: OrbitRepository) {
            repo.activeTasks
            repo.taskList(structuralSpec, options, emptySet())
            repo.search("性能任务 1")
            repo.stats(2026, LocalDate(2026, 12, 24))
        }
        // JIT 预热：先跑一轮与计时同构的创建/软删/恢复（独立临时仓库，不影响测量对象），
        // 避免首个工作负载把类加载/热点编译算进结构变更延迟。
        run {
            val jitRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
            warmStructural(jitRepo)
            val jitId = jitRepo.createTask(TaskDraft(title = "JIT 预热 $count", projectId = 1L))
            jitRepo.search("JIT 预热 $count")
            jitRepo.softDelete(jitId)
            jitRepo.search("性能任务 1")
            jitRepo.restoreTask(jitId)
            jitRepo.search("JIT 预热 $count")
            runBlocking { jitRepo.flush() }
        }
        val structuralRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        warmStructural(structuralRepo)
        runBlocking { structuralRepo.flush() }
        val createSamples = ArrayList<Double>()
        val createSearchSamples = ArrayList<Double>()
        repeat(6) { round ->
            val token = "结构新建-$count-$round"
            val start = System.nanoTime()
            structuralRepo.createTask(TaskDraft(title = token, projectId = 1L))
            val createdActive = structuralRepo.activeTasks
            val createMs = (System.nanoTime() - start) / 1_000_000.0
            assertTrue(createdActive.firstOrNull()?.title == token)
            val searchStart = System.nanoTime()
            val hit = structuralRepo.search(token)
            val createSearchMs = (System.nanoTime() - searchStart) / 1_000_000.0
            assertTrue(hit.tasks.isNotEmpty())
            if (round > 0) {
                createSamples += createMs
                createSearchSamples += createSearchMs
            }
        }
        metrics["createTaskMs"] = round3(median(createSamples))
        metrics["createSearchMs"] = round3(median(createSearchSamples))

        val structuralDeleteRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        warmStructural(structuralDeleteRepo)
        runBlocking { structuralDeleteRepo.flush() }
        val deleteSamples = ArrayList<Double>()
        val deleteSearchSamples = ArrayList<Double>()
        val restoreSamples = ArrayList<Double>()
        val deleteCandidates = tasks.filter { !it.done && it.id > count / 4 }.take(7).map { it.id }
        for ((index, id) in deleteCandidates.withIndex()) {
            val start = System.nanoTime()
            structuralDeleteRepo.softDelete(id)
            val activeAfterDelete = structuralDeleteRepo.activeTasks
            val deleteMs = (System.nanoTime() - start) / 1_000_000.0
            assertTrue(activeAfterDelete.none { it.id == id })
            val searchStart = System.nanoTime()
            structuralDeleteRepo.search("性能任务 1")
            val deleteSearchMs = (System.nanoTime() - searchStart) / 1_000_000.0
            val restoreStart = System.nanoTime()
            structuralDeleteRepo.restoreTask(id)
            val activeAfterRestore = structuralDeleteRepo.activeTasks
            val restoreMs = (System.nanoTime() - restoreStart) / 1_000_000.0
            assertTrue(activeAfterRestore.any { it.id == id })
            if (index > 0) {
                deleteSamples += deleteMs
                deleteSearchSamples += deleteSearchMs
                restoreSamples += restoreMs
            }
        }
        metrics["deleteTaskMs"] = round3(median(deleteSamples))
        metrics["deleteSearchMs"] = round3(median(deleteSearchSamples))
        metrics["restoreTaskMs"] = round3(median(restoreSamples))

        val structuralPersistStorage = CountingStorage(encoded)
        val structuralPersistRepo = OrbitRepository(structuralPersistStorage, asyncPersist = true)
        warmStructural(structuralPersistRepo)
        runBlocking { structuralPersistRepo.flush() }
        structuralPersistStorage.resetCounters()
        structuralPersistRepo.createTask(TaskDraft(title = "结构新建落盘", projectId = 1L))
        warmStructural(structuralPersistRepo)
        runBlocking { structuralPersistRepo.flush() }
        val createPersistBytes = structuralPersistStorage.writtenBytes.coerceAtLeast(0L)
        metrics["createPersistBytes"] = createPersistBytes.toDouble()
        metrics["createWriteCalls"] = structuralPersistStorage.writeCalls.toDouble()
        metrics["createSnapshotWrites"] = structuralPersistStorage.snapshotWrites.toDouble()
        metrics["createJournalAppends"] = structuralPersistStorage.journalAppends.toDouble()
        metrics["createWriteAmplificationRatio"] =
            if (createPersistBytes > 0) round3(fullBytes.toDouble() / createPersistBytes) else 0.0

        structuralPersistStorage.resetCounters()
        val persistDeleteId = tasks.first { !it.done && it.id > count / 4 }.id
        structuralPersistRepo.softDelete(persistDeleteId)
        warmStructural(structuralPersistRepo)
        runBlocking { structuralPersistRepo.flush() }
        val deletePersistBytes = structuralPersistStorage.writtenBytes.coerceAtLeast(0L)
        metrics["deletePersistBytes"] = deletePersistBytes.toDouble()
        metrics["deleteWriteCalls"] = structuralPersistStorage.writeCalls.toDouble()
        metrics["deleteSnapshotWrites"] = structuralPersistStorage.snapshotWrites.toDouble()
        metrics["deleteJournalAppends"] = structuralPersistStorage.journalAppends.toDouble()
        metrics["deleteWriteAmplificationRatio"] =
            if (deletePersistBytes > 0) round3(fullBytes.toDouble() / deletePersistBytes) else 0.0

        structuralPersistStorage.resetCounters()
        structuralPersistRepo.restoreTask(persistDeleteId)
        warmStructural(structuralPersistRepo)
        runBlocking { structuralPersistRepo.flush() }
        val restorePersistBytes = structuralPersistStorage.writtenBytes.coerceAtLeast(0L)
        metrics["restorePersistBytes"] = restorePersistBytes.toDouble()
        metrics["restoreWriteCalls"] = structuralPersistStorage.writeCalls.toDouble()
        metrics["restoreSnapshotWrites"] = structuralPersistStorage.snapshotWrites.toDouble()
        metrics["restoreJournalAppends"] = structuralPersistStorage.journalAppends.toDouble()
        metrics["restoreWriteAmplificationRatio"] =
            if (restorePersistBytes > 0) round3(fullBytes.toDouble() / restorePersistBytes) else 0.0

        runBlocking {
            structuralRepo.flush()
            structuralDeleteRepo.flush()
        }

        // 第四十八轮：拼音检索倒排（命中档）：唯一汉字标题任务（count/2）首字母查询 xydjzs。
        val pinyinQuery = "xydjzs"
        val pinyinProbeStart = System.nanoTime()
        var pinyinBuilt: cn.wait.orbit.cmp.data.SearchPinyinCache? =
            cn.wait.orbit.cmp.data.SearchPinyinCache.build(activeForSearch)
        metrics["pinyinIndexBuildMs"] = round3((System.nanoTime() - pinyinProbeStart) / 1_000_000.0)
        metrics["pinyinIndexBytes"] = pinyinBuilt?.estimatedBytes()?.toDouble() ?: 0.0
        var pinyinBaselineHits = 0
        var pinyinProbeRef = pinyinBuilt
        val pinyinScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                var hits = 0
                for (i in activeForSearch.indices) {
                    if (pinyinProbeRef?.taskMatches(i, pinyinQuery) == true) hits++
                }
                pinyinBaselineHits = hits
            }
        assertTrue(pinyinBaselineHits >= 1, "拼音基线扫描应命中唯一标题任务")
        val pinyinScanMedian = median(pinyinScanTimes)
        metrics["pinyinHitScanMs"] = round3(pinyinScanMedian)
        // 释放基线投影缓存再测仓库路径，避免 100k 双份拼音索引同时常驻触发测试堆上限。
        pinyinBuilt = null
        pinyinProbeRef = null
        System.gc()
        Thread.sleep(50)
        repeat(5) { searchRepo.search(pinyinQuery) }
        val pinyinHitResult = searchRepo.search(pinyinQuery)
        assertTrue(pinyinHitResult.tasks.any { it.title == "稀有点检专属" }, "拼音命中结果应包含唯一标题任务")
        val pinyinHitBatch = 200
        val pinyinHitSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(pinyinHitBatch) { searchRepo.search(pinyinQuery) }
                (System.nanoTime() - start) / 1_000_000.0 / pinyinHitBatch
            }
        val pinyinHitMedian = median(pinyinHitSamples)
        metrics["pinyinHitMs"] = round6(pinyinHitMedian)
        metrics["pinyinHitSpeedup"] =
            if (pinyinHitMedian > 0.0) round3(pinyinScanMedian / pinyinHitMedian) else 0.0
        val pinyinMissBatch = 200
        val pinyinMissSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(pinyinMissBatch) { searchRepo.search("qzqz") }
                (System.nanoTime() - start) / 1_000_000.0 / pinyinMissBatch
            }
        metrics["pinyinMissMs"] = round6(median(pinyinMissSamples))

        // 第四十八轮：根装配摘要 O(1)（增量直方图 vs 旧全表扫描；编辑后仍为 O(1)）。
        val homeScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                AppInsightsCalc.compute(activeForSearch, fixedTodayDay)
            }
        val homeScanMedian = median(homeScanTimes)
        metrics["homeSummaryScanMs"] = round3(homeScanMedian)
        val homeRepo = OrbitRepository(CountingStorage(encoded), asyncPersist = true)
        val homeExpected = AppInsightsCalc.compute(activeForSearch, fixedTodayDay)
        homeRepo.homeSummary(fixedTodayDay)
        val homeSummaryBatch = 500
        var homeSummarySink = 0
        val homeSummarySamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(homeSummaryBatch) {
                    val summary = homeRepo.homeSummary(fixedTodayDay)
                    homeSummarySink += summary.todayActionCount + summary.digestBody.length
                }
                (System.nanoTime() - start) / 1_000_000.0 / homeSummaryBatch
            }
        assertTrue(homeSummarySink > 0)
        val homeSummaryMedian = median(homeSummarySamples)
        metrics["homeSummaryIndexedMs"] = round6(homeSummaryMedian)
        metrics["homeSummarySpeedup"] =
            if (homeSummaryMedian > 0.0) round3(homeScanMedian / homeSummaryMedian) else 0.0
        val homeSummaryProbe = homeRepo.homeSummary(fixedTodayDay)
        assertTrue(
            homeSummaryProbe.todayActionCount == homeExpected.todayActionCount &&
                homeSummaryProbe.digestBody == homeExpected.digestBody,
            "homeSummary 应与全表摘要逐项一致",
        )
        val homeEditIds = tasks.filter { !it.done }.drop(40).take(10).map { it.id }
        val homeAfterEdit =
            homeEditIds.map { id ->
                homeRepo.toggleDone(id)
                val start = System.nanoTime()
                val summary = homeRepo.homeSummary(fixedTodayDay)
                val ms = (System.nanoTime() - start) / 1_000_000.0
                assertTrue(summary.todayActionCount >= 0)
                ms
            }
        runBlocking { homeRepo.flush() }
        metrics["homeSummaryAfterEditMs"] = round3(median(homeAfterEdit))

        // 第五十轮：根装配 insights（含小组件 Top-7）增量缓存 vs 旧全表扫描。
        val insightsScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                AppInsightsCalc.compute(activeForSearch, fixedTodayDay)
            }
        val insightsScanMedian = median(insightsScanTimes)
        metrics["insightsScanMs"] = round3(insightsScanMedian)
        // 复用已装载的 homeRepo（不再新建第三份 100k 仓库，避免测试堆超限回退种子数据）。
        val insightsRepo = homeRepo
        val insightsExpected = AppInsightsCalc.compute(insightsRepo.activeTasks, fixedTodayDay)
        val insightsProbe = insightsRepo.insights(fixedTodayDay)
        assertTrue(
            insightsProbe == insightsExpected,
            "insights(count=$count) 应与全表 AppInsightsCalc.compute 逐项一致",
        )
        val insightsBatch = 500
        var insightsSink = 0
        val insightsSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(insightsBatch) {
                    val insights = insightsRepo.insights(fixedTodayDay)
                    insightsSink += insights.todayActionCount + insights.widgetSnapshot.items.size
                }
                (System.nanoTime() - start) / 1_000_000.0 / insightsBatch
            }
        assertTrue(insightsSink > 0)
        val insightsIndexedMedian = median(insightsSamples)
        metrics["insightsIndexedMs"] = round6(insightsIndexedMedian)
        metrics["insightsSpeedup"] =
            if (insightsIndexedMedian > 0.0) round3(insightsScanMedian / insightsIndexedMedian) else 0.0
        // 编辑非 Top-7 任务后读取：增量缓存 O(k) 维护，仍与全表口径逐项一致。
        val insightsTopIds = insightsRepo.insights(fixedTodayDay).widgetSnapshot.items.mapTo(HashSet()) { it.id }
        val insightsEditIds =
            insightsRepo.activeTasks.filter { !it.done && it.id !in insightsTopIds }.drop(40).take(10).map { it.id }
        val insightsAfterEdit =
            insightsEditIds.map { id ->
                insightsRepo.toggleDone(id)
                val start = System.nanoTime()
                val actual = insightsRepo.insights(fixedTodayDay)
                val ms = (System.nanoTime() - start) / 1_000_000.0
                val expected = AppInsightsCalc.compute(insightsRepo.activeTasks, fixedTodayDay)
                assertTrue(actual == expected, "insights 编辑后应与全表口径逐项一致")
                ms
            }
        runBlocking { insightsRepo.flush() }
        metrics["insightsAfterEditMs"] = round3(median(insightsAfterEdit))

        // 第五十一轮：设置页小组件刷新与每日摘要预览改走 O(1) 缓存（替代界面层全表扫描）。
        val widgetScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                WidgetSnapshotBuilder.build(homeRepo.activeTasks, fixedTodayDay, now = 42L)
            }
        val widgetScanMedian = median(widgetScanTimes)
        metrics["widgetRefreshScanMs"] = round3(widgetScanMedian)
        val widgetExpected = WidgetSnapshotBuilder.build(homeRepo.activeTasks, fixedTodayDay, now = 42L)
        val widgetProbe = homeRepo.widgetSnapshot(fixedTodayDay, now = 42L)
        assertTrue(
            widgetProbe.count == widgetExpected.count &&
                widgetProbe.items == widgetExpected.items &&
                widgetProbe.updatedAt == 42L,
            "widgetSnapshot 应与全表 WidgetSnapshotBuilder.build 逐项一致",
        )
        val widgetBatch = 500
        var widgetSink = 0
        val widgetSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(widgetBatch) {
                    val snapshot = homeRepo.widgetSnapshot(fixedTodayDay, now = 42L)
                    widgetSink += snapshot.count + snapshot.items.size
                }
                (System.nanoTime() - start) / 1_000_000.0 / widgetBatch
            }
        assertTrue(widgetSink > 0)
        val widgetIndexedMedian = median(widgetSamples)
        metrics["widgetRefreshCachedMs"] = round6(widgetIndexedMedian)
        metrics["widgetRefreshSpeedup"] =
            if (widgetIndexedMedian > 0.0) round3(widgetScanMedian / widgetIndexedMedian) else 0.0
        val digestScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                DigestLogic.body(homeRepo.activeTasks, fixedTodayDay)
            }
        val digestScanMedian = median(digestScanTimes)
        metrics["settingsDigestScanMs"] = round3(digestScanMedian)
        val digestExpected = DigestLogic.body(homeRepo.activeTasks, fixedTodayDay)
        assertTrue(
            homeRepo.digestBody(fixedTodayDay) == digestExpected,
            "digestBody 应与全表 DigestLogic.body 逐项一致",
        )
        val digestBatch = 500
        var digestSink = 0
        val digestSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(digestBatch) {
                    digestSink += homeRepo.digestBody(fixedTodayDay).length
                }
                (System.nanoTime() - start) / 1_000_000.0 / digestBatch
            }
        assertTrue(digestSink >= 0)
        val digestIndexedMedian = median(digestSamples)
        metrics["settingsDigestO1Ms"] = round6(digestIndexedMedian)
        metrics["settingsDigestSpeedup"] =
            if (digestIndexedMedian > 0.0) round3(digestScanMedian / digestIndexedMedian) else 0.0

        // 第五十二轮：四象限分桶 O(1) 缓存（矩阵页复用单槽 memo）vs 全表分组 + 全量排序。
        val matrixScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                groupEisenhower(homeRepo.activeTasks, fixedTodayDay)
            }
        val matrixScanMedian = median(matrixScanTimes)
        metrics["matrixScanMs"] = round3(matrixScanMedian)
        val matrixExpected = groupEisenhower(homeRepo.activeTasks, fixedTodayDay)
        val matrixProbe = homeRepo.eisenhowerBuckets(fixedTodayDay)
        assertTrue(
            matrixProbe == matrixExpected,
            "eisenhowerBuckets(count=$count) 应与全表 groupEisenhower 逐桶逐项一致",
        )
        val matrixBatch = 500
        var matrixSink = 0
        val matrixSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(matrixBatch) {
                    val buckets = homeRepo.eisenhowerBuckets(fixedTodayDay)
                    matrixSink += buckets.values.sumOf { it.size }
                }
                (System.nanoTime() - start) / 1_000_000.0 / matrixBatch
            }
        assertTrue(matrixSink > 0)
        val matrixCachedMedian = median(matrixSamples)
        metrics["matrixCachedMs"] = round6(matrixCachedMedian)
        metrics["matrixSpeedup"] =
            if (matrixCachedMedian > 0.0) round3(matrixScanMedian / matrixCachedMedian) else 0.0

        // 第六十轮：规划今天预览单槽 memo（同 tasksRevision/作息偏好/基准日/当分钟命中）
        // vs 未缓存全表扫描 activeTasks + 排程投影。
        val planNow = LocalDateTime(2026, 12, 24, 9, 30)
        val planPrefs = homeRepo.dayPlanPrefs()
        val planScanTimes =
            sampleMs(warmups = 1, runs = 5) {
                homeRepo.dayPlanPreviewComputed(planPrefs, planNow)
            }
        val planScanMedian = median(planScanTimes)
        metrics["planDayScanMs"] = round3(planScanMedian)
        val planExpected = homeRepo.dayPlanPreviewComputed(planPrefs, planNow)
        assertTrue(
            planExpected.slots.isNotEmpty() || planExpected.unscheduled.isNotEmpty(),
            "规划今天预览(count=$count) 应有候选任务",
        )
        val planProbe = homeRepo.dayPlanPreview(planPrefs, planNow)
        assertTrue(
            planProbe == planExpected,
            "dayPlanPreview(count=$count) 应与未缓存预览逐项一致",
        )
        val planBatch = 500
        var planSink = 0
        val planSamples =
            (1..5).map {
                val start = System.nanoTime()
                repeat(planBatch) {
                    val plan = homeRepo.dayPlanPreview(planPrefs, planNow)
                    planSink += plan.slots.size + plan.unscheduled.size
                }
                (System.nanoTime() - start) / 1_000_000.0 / planBatch
            }
        assertTrue(planSink > 0)
        val planCachedMedian = median(planSamples)
        metrics["planDayCachedMs"] = round6(planCachedMedian)
        metrics["planDaySpeedup"] =
            if (planCachedMedian > 0.0) round3(planScanMedian / planCachedMedian) else 0.0

        return metrics
    }

    private fun <T> measurePair(block: () -> T): Pair<T, List<Double>> {
        val first = block()
        block()
        val samples =
            (1..5).map {
                val start = System.nanoTime()
                block()
                (System.nanoTime() - start) / 1_000_000.0
            }
        return first to samples
    }

    @Test
    fun scorecardBaseline() {
        val allMetrics = LinkedHashMap<String, Map<String, Double>>()
        for (count in listOf(1_000, 20_000, 100_000)) {
            val metrics = workload(count)
            allMetrics[count.toString()] = metrics
            System.gc()
            Thread.sleep(100)
        }

        val root =
            buildJsonObject {
                put("schema", 1)
                put("generatedAt", System.currentTimeMillis())
                put("jvm", System.getProperty("java.version") ?: "?")
                put("os", "${System.getProperty("os.name") ?: "?"} ${System.getProperty("os.arch") ?: "?"}")
                putJsonObject("workloads") {
                    for ((count, metrics) in allMetrics) {
                        putJsonObject(count) {
                            for ((key, value) in metrics) {
                                if (key.endsWith("Bytes")) put(key, value.toLong()) else put(key, value)
                            }
                        }
                    }
                }
            }
        val out = File(System.getenv("ORBIT_SCORECARD_OUT") ?: "build/perf/cmp-scorecard.json")
        out.parentFile?.mkdirs()
        out.writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), root))

        val twentyK = allMetrics.getValue("20000")
        assertTrue(twentyK.getValue("singleEditPersistBytes") > 0.0)
        assertTrue(twentyK.getValue("coldLoadMs") < 5_000.0)
    }
}
