package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.AttachmentLimits
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class QueryMem : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 侧栏单遍计数 = 逐视图计数；仓库派生索引在 mutation 后刷新。 */
class QueryAndLimitsTest {

    private fun task(id: Long, done: Boolean = false, due: Int? = null, favorite: Boolean = false): Task =
        Task(
            id = id,
            uuid = "q-$id",
            title = "t$id",
            status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
            dueDate = due,
            favorite = favorite,
            createdAt = 1,
            updatedAt = 1,
        )

    @Test
    fun countAllMatchesPerViewCounts() {
        val today = 20_000
        val tasks = listOf(
            task(1, due = today - 1),
            task(2, due = today),
            task(3, due = today + 2),
            task(4, favorite = true),
            task(5, done = true),
            task(6),
        )
        val views = QuickView.entries
        val all = TaskQuery.countAll(views, tasks, today)
        for (view in views) {
            assertEquals(TaskQuery.countFor(view, tasks, today), all[view], "view=$view")
        }
    }

    @Test
    fun repositoryCachesRefreshAfterWrite() {
        val repo = OrbitRepository(QueryMem())
        val pid = repo.createProject("缓存项目", "#3B82F6")
        val before = repo.activeTasks.size
        val id = repo.createTask(TaskDraft(title = "缓存刷新", projectId = pid))
        assertEquals(before + 1, repo.activeTasks.size)
        assertNotNull(repo.task(id))
        assertEquals(1, repo.openCount(pid))
        assertEquals(1, repo.projectTaskCount(pid))
        repo.toggleDone(id)
        assertEquals(0, repo.openCount(pid))
    }

    @Test
    fun attachmentLimitsEnforced() {
        var count = 0
        var bytes = 0L
        repeat(AttachmentLimits.MAX_PER_TASK) {
            assertTrue(AttachmentLimits.canAdd(count, bytes, 1024))
            count++
            bytes += 1024
        }
        assertFalse(AttachmentLimits.canAdd(count, bytes, 1024))
        assertFalse(
            AttachmentLimits.canAdd(
                1,
                AttachmentLimits.MAX_BYTES_PER_TASK - 10,
                11,
            ),
        )
        assertTrue(AttachmentLimits.canAdd(1, AttachmentLimits.MAX_BYTES_PER_TASK - 10, 10))
    }
}

/** 批量写、状态筛选与星期顺延。 */
class BatchAndRepeatTest {

    private fun repoWithTasks(): Pair<OrbitRepository, List<Long>> {
        val repo = OrbitRepository(QueryMem())
        val ids = (1..5).map { repo.createTask(TaskDraft(title = "批量 $it", priority = 1)) }
        return repo to ids
    }

    @Test
    fun batchUpdateAppliesAll() {
        val (repo, ids) = repoWithTasks()
        repo.batchUpdate(ids) { it.copy(priority = 5, favorite = true) }
        ids.forEach { id ->
            assertEquals(5, repo.task(id)?.priority)
            assertTrue(repo.task(id)?.favorite == true)
        }
        repo.batchPostpone(ids, 20_000)
        ids.forEach { assertEquals(20_000, repo.task(it)?.dueDate) }
    }

    @Test
    fun statusFilterNarrowsResults() {
        val (repo, ids) = repoWithTasks()
        repo.setStatus(ids[0], TaskStatus.DOING)
        repo.setStatus(ids[1], TaskStatus.DONE)
        val options = cn.wait.orbit.cmp.data.model.TaskListOptions(
            hideCompleted = false,
            statusFilter = setOf(TaskStatus.DOING),
        )
        val filtered = TaskQuery.filter(
            repo.activeTasks,
            cn.wait.orbit.cmp.data.model.TaskListSpec(title = "全部", quickView = QuickView.ALL),
            options,
            emptySet(),
        )
        assertEquals(listOf(ids[0]), filtered.map { it.id })
    }

    @Test
    fun repeatWeekdayPicksNextMatchingDay() {
        // 2026-12-14 是周一（epochDay 20_733 附近）；周三 = bit2。
        val monday = java.time.LocalDate.of(2026, 12, 14).toEpochDay().toInt()
        val next = cn.wait.orbit.cmp.data.nextRepeatDue(monday, repeatDays = 7, repeatWeekdays = 1 shl 2)
        assertEquals(monday + 2, next)
        assertEquals(monday + 3, cn.wait.orbit.cmp.data.nextRepeatDue(monday, repeatDays = 3, repeatWeekdays = 0))
    }
}
