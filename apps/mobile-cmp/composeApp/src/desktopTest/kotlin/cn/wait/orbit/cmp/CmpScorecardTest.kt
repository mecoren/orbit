package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchIndex
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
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
                title = "性能任务 $i",
                description = if (i % 5 == 0) "记分板样本描述 $i" else "",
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
