package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder
import cn.wait.orbit.cmp.data.AppInsightsCalc
import cn.wait.orbit.cmp.data.BoundedProjectionCache
import cn.wait.orbit.cmp.data.DigestLogic
import cn.wait.orbit.cmp.data.SearchDoc
import cn.wait.orbit.cmp.data.SearchIndex
import cn.wait.orbit.cmp.data.SearchTopK
import cn.wait.orbit.cmp.data.StatsAccumulator
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第三十九轮运行时派生索引/缓存纯逻辑回归。 */
class Round39RuntimeLogicTest {
    private val todayDate = LocalDate(2026, 12, 24)
    private val today = todayDate.toEpochDays().toInt()

    private fun projects(): List<Project> = (1L..4L).map { Project(it, "p-$it", "项目 $it", hexColor = "#3B82F6", sortOrder = it.toInt()) }

    private fun task(
        id: Long,
        r: Random,
    ): Task {
        val done = r.nextInt(3) == 0
        return Task(
            id = id,
            uuid = "t-$id",
            title = "任务 $id ${if (id % 2 == 0L) "Alpha" else "beta"}",
            description = if (id % 5 == 0L) "描述 ${id % 7}" else null,
            projectId = if (id % 6 == 0L) null else (id % 4) + 1,
            priority = (id % 6).toInt(),
            status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
            doneAt = if (done) today - r.nextInt(0, 80) else null,
            doneAtMs = if (done) 1_700_000_000_000L + id else null,
            dueDate = if (id % 5 == 0L) null else today + r.nextInt(-10, 15),
            position = id.toInt(),
            createdAt = today - 30,
            updatedAt = epochDayStartMillis(today - r.nextInt(0, 10)),
            deletedAt = if (id % 17 == 0L) today - 1 else null,
        )
    }

    @Test
    fun statsAccumulatorTracksAggregateAcrossRandomMutations() {
        val random = Random(39)
        val projects = projects()
        var tasks = (1L..120L).map { task(it, random) }
        var accumulator = StatsAccumulator.fromTasks(tasks)
        repeat(80) { step ->
            val index = random.nextInt(tasks.size)
            val before = tasks[index]
            val mutated =
                when (step % 4) {
                    0 -> {
                        val nowDone = !before.done
                        before.copy(
                            status = if (nowDone) TaskStatus.DONE else TaskStatus.PENDING,
                            doneAt = if (nowDone) today - (step % 40) else null,
                            doneAtMs = if (nowDone) 1_700_000_000_000L + step else null,
                        )
                    }
                    1 -> before.copy(projectId = if (before.projectId == null) 1L else null)
                    2 -> before.copy(priority = (before.priority + 1) % 6, dueDate = today + step % 20)
                    else -> before.copy(deletedAt = if (before.deletedAt == null) today else null)
                }
            tasks = tasks.toMutableList().also { it[index] = mutated }
            accumulator = accumulator.applyDelta(listOf(before), listOf(mutated))
            val actual = accumulator.toSummary(projects, 2026, todayDate)
            val expected = StatsCalc.aggregate(tasks, projects, 2026, todayDate)
            assertEquals(expected.total, actual.total)
            assertEquals(expected.done, actual.done)
            assertEquals(expected.pending, actual.pending)
            assertEquals(expected.doneLast7, actual.doneLast7)
            assertEquals(expected.doneLast30, actual.doneLast30)
            assertEquals(expected.streak, actual.streak)
            assertEquals(expected.bestStreak, actual.bestStreak)
            assertEquals(expected.doneToday, actual.doneToday)
            assertEquals(expected.availableYears, actual.availableYears)
            assertEquals(expected.heatmap, actual.heatmap)
            assertEquals(expected.priorityDist, actual.priorityDist)
            assertEquals(expected.weekdayDist, actual.weekdayDist)
            assertEquals(
                expected.projectDist.sortedBy { it.label },
                actual.projectDist.sortedBy { it.label },
            )
        }
    }

    @Test
    fun searchIndexUpdatesChangedDocsAndRebuildsOnStructuralChange() {
        val tasks =
            (1L..20L).map { id ->
                Task(id, "t-$id", "标题 $id", description = if (id == 3L) "Alpha detail" else null, createdAt = 1, updatedAt = 1)
            }
        val built = SearchIndex.build(tasks)
        assertTrue(built.docAt(0, tasks[0]).matches("标题 1"))
        assertTrue(built.docAt(2, tasks[2]).matches("alpha"))
        val changed = tasks.toMutableList().also { list -> list[1] = list[1].copy(description = "NEW Token") }
        val updated = built.updated(tasks, changed)
        assertNotNull(updated)
        assertTrue(updated.docAt(1, changed[1]).matches("new token"))
        assertNull(built.updated(tasks, changed + Task(99, "t-99", "追加", createdAt = 1, updatedAt = 1)))
        val doc = SearchDoc.from(changed[1])
        assertTrue(doc.matches("new"))
        assertTrue(doc.commentContentsLower.isEmpty())
    }

    @Test
    fun searchIndexWithUpdatesHandlesUpdatedAtDayChangeWithoutFullDocRebuild() {
        val tasks =
            (1L..30L).map { id ->
                Task(id, "t-$id", "标题 $id", createdAt = 1, updatedAt = 100)
            }
        val built = SearchIndex.build(tasks)
        val changed =
            tasks.toMutableList().also { list ->
                list[20] = list[20].copy(title = "更新后的标题", updatedAt = 200)
            }
        val updated = built.withUpdates(tasks, changed, mapOf(21L to changed[20]), updatedAtChanged = true)
        assertNotNull(updated)
        val order = ArrayList<Long>()
        val docsHit = ArrayList<Boolean>()
        updated.forEachTaskInOrder(changed) { index, task ->
            order += task.id
            docsHit += updated.docAt(index, task).matches("更新后的标题")
            true
        }
        assertEquals(21L, order.first())
        assertEquals(tasks.map { it.id } - 21L, order.drop(1))
        assertEquals(true, docsHit.first())
        assertTrue(docsHit.drop(1).all { !it })
    }

    @Test
    fun searchTopKIsBoundedAndStableOnTies() {
        val top = SearchTopK<Int>(3) { a, b -> a.compareTo(b) }
        listOf(5, 1, 4, 2, 3, 5).forEach(top::offer)
        assertEquals(listOf(1, 2, 3), top.toList())
    }

    @Test
    fun appInsightsMatchDigestAndWidgetBuilders() {
        val tasks =
            (1L..30L).map { id ->
                val done = id % 4 == 0L
                Task(
                    id = id,
                    uuid = "i-$id",
                    title = "摘要 $id",
                    priority = (id % 6).toInt(),
                    status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
                    doneAt = if (done) today else null,
                    dueDate =
                        when (id % 5) {
                            0L -> null
                            1L -> today
                            2L -> today - 1
                            else -> today + 2
                        },
                    createdAt = today - 1,
                    updatedAt = epochDayStartMillis(today),
                )
            }
        val actual = AppInsightsCalc.compute(tasks, today)
        val digest = DigestLogic.counts(tasks, today)
        assertEquals(DigestLogic.body(tasks, today), actual.digestBody)
        assertEquals(digest.dueToday + digest.overdue, actual.todayActionCount)
        val widget = WidgetSnapshotBuilder.build(tasks, today, 42L)
        assertEquals(widget, actual.widgetSnapshot.copy(updatedAt = 42L))
    }

    @Test
    fun projectionCacheEvictsLeastRecentlyUsedAndStaysBounded() {
        val cache = BoundedProjectionCache<String, Int>(2)
        cache.put("a", 1)
        cache.put("b", 2)
        assertEquals(1, cache.get("a"))
        cache.put("c", 3)
        assertEquals(1, cache.get("a"))
        assertNull(cache.get("b"))
        assertEquals(3, cache.get("c"))
        cache.put("d", 4)
        assertNull(cache.get("a"))
        assertEquals(3, cache.get("c"))
        assertEquals(4, cache.get("d"))
        assertEquals(4, cache.getOrPut("d") { error("不应重算") })
    }

    @Test
    fun taskCommentLowerProjectionSupportsCaseInsensitiveSearch() {
        val t =
            Task(
                id = 1,
                uuid = "c",
                title = "Write Docs",
                comments = listOf(Comment(1, "Review PR notes", 10)),
                createdAt = 1,
                updatedAt = 1,
            )
        val doc = SearchDoc.from(t)
        assertTrue(doc.matches("write docs"))
        assertTrue(doc.commentContentsLower.single().contains("pr notes"))
    }
}
