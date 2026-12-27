package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.timelineBlocksForDay
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.Project
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

/**
 * 性能基线（桌面 JVM，零外部依赖）：
 * - 20k 任务过滤/排序、统计聚合、JSON 持久化耗时；
 * - 20k 任务驻留堆大小。
 * 数字写入构建日志，阈值只防数量级回归（宽松），真机帧耗时另行探针。
 */
class PerformanceProbeTest {

    private fun buildTasks(count: Int): List<Task> {
        val today = LocalDate(2026, 12, 13).toEpochDays().toInt()
        return (1..count).map { i ->
            Task(
                id = i.toLong(),
                uuid = "perf-$i",
                title = "性能任务 $i",
                projectId = (i % 8).toLong(),
                priority = i % 6,
                status = if (i % 3 == 0) TaskStatus.DONE else TaskStatus.PENDING,
                doneAt = if (i % 3 == 0) today - (i % 300) else null,
                dueDate = if (i % 7 == 0) null else today + (i % 60) - 10,
                position = i,
                createdAt = today - 30,
                updatedAt = epochDayStartMillis(today),
            )
        }
    }

    private fun <T> timed(label: String, block: () -> T): Pair<T, Long> {
        // 预热一轮，避免类加载算进首测
        block()
        val start = System.nanoTime()
        val result = block()
        val ms = (System.nanoTime() - start) / 1_000_000
        println("PERF $label ${ms}ms")
        return result to ms
    }

    @Test
    fun twentyThousandTaskBaseline() {
        val tasks = buildTasks(20_000)
        val projects = (1L..8L).map { Project(it, "p-$it", "项目 $it", sortOrder = it.toInt()) }
        val spec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val options = TaskListOptions(hideCompleted = true)

        val (filtered, filterMs) = timed("filter+sort 20k") {
            TaskQuery.filter(tasks, spec, options, emptySet())
        }
        assertTrue(filtered.isNotEmpty())
        assertTrue(filterMs < 500, "20k 过滤超时 ${filterMs}ms")

        val (stats, statsMs) = timed("stats aggregate 20k") {
            StatsCalc.aggregate(tasks, projects, 2026)
        }
        assertTrue(stats.total == 20_000)
        assertTrue(statsMs < 500, "20k 统计超时 ${statsMs}ms")

        val (json, encodeMs) = timed("json encode 20k") {
            Json.encodeToString(OrbitData.serializer(), OrbitData(tasks = tasks, projects = projects))
        }
        val (decoded, decodeMs) = timed("json decode 20k") {
            Json.decodeFromString(OrbitData.serializer(), json)
        }
        assertTrue(decoded.tasks.size == 20_000)
        println("PERF json size ${json.length / 1024}KB encode=${encodeMs}ms decode=${decodeMs}ms")

        System.gc()
        Thread.sleep(200)
        val rt = Runtime.getRuntime()
        val heapMb = (rt.totalMemory() - rt.freeMemory()) / 1024 / 1024
        println("PERF heap after 20k tasks ${heapMb}MB")
        assertTrue(heapMb < 512, "20k 任务堆占用异常 ${heapMb}MB")
    }

    private class ProbeStorage : OrbitStorage {
        private var text: String? = null
        override fun read(): String? = text
        override fun write(text: String) {
            this.text = text
        }
    }

    @Test
    fun repositoryMutationProbe() {
        val tasks = buildTasks(20_000)
        val repo = OrbitRepository(ProbeStorage(), asyncPersist = true)
        repo.restore(OrbitData(tasks = tasks))
        val ids = tasks.filter { !it.done }.take(200).map { it.id }
        // 预热一轮（类加载/派生索引首次构建不计入）
        repo.toggleDone(ids.first())
        val start = System.nanoTime()
        ids.forEach { repo.toggleDone(it) }
        val ms = (System.nanoTime() - start) / 1_000_000
        println("PERF toggleDone 200/20k ${ms}ms (${ms / 200}ms/op avg)")
        assertTrue(ms < 5_000, "20k 单条勾选 200 次超时 ${ms}ms")
        kotlinx.coroutines.runBlocking { repo.flush() }
    }

    @Test
    fun largeBatchAndTimelineProbe() {
        val tasks = buildTasks(5_000)
        val today = LocalDate(2026, 12, 13).toEpochDays().toInt()
        val repo = OrbitRepository(ProbeStorage())
        repo.restore(OrbitData(tasks = tasks))
        val ids = tasks.filter { !it.done }.take(2_000).map { it.id }
        val batchStart = System.nanoTime()
        val done = repo.batchSetDone(ids)
        val batchMs = (System.nanoTime() - batchStart) / 1_000_000
        println("PERF batchSetDone 2k/5k ${batchMs}ms")
        assertTrue(done.changed > 0)
        assertTrue(batchMs < 1_500, "批量完成超时 ${batchMs}ms")

        val timelineTasks = tasks.take(1_000).mapIndexed { index, task ->
            task.copy(dueDate = today, dueTime = 9 * 60 + (index % 300))
        }
        val (blocks, timelineMs) = timed("timeline 1k") { timelineBlocksForDay(timelineTasks, today) }
        assertTrue(blocks.isNotEmpty())
        assertTrue(timelineMs < 200, "时间轴分桶超时 ${timelineMs}ms")

        val (search, searchMs) = timed("search 5k") { repo.search("性能任务 1") }
        assertTrue(search.tasks.isNotEmpty())
        assertTrue(searchMs < 500, "搜索超时 ${searchMs}ms")
    }
}
