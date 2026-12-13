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
