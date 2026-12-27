package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.EditHistory
import cn.wait.orbit.cmp.data.IncrementalJournal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 第四十一轮阶段二：多步编辑历史（增量差分撤销/重做、上限、快照回退与日志落盘）。 */
class Round41UndoHistoryTest {
    private val today = LocalDate(2026, 12, 25).toEpochDays().toInt()

    private class CountingJournalStorage : OrbitStorage {
        var snapshotWrites = 0
            private set
        var journalAppends = 0
            private set
        var writtenBytes = 0L
            private set

        override fun read(): String? = null

        override fun write(text: String) {
            snapshotWrites += 1
            writtenBytes += text.encodeToByteArray().size.toLong()
        }

        override val supportsJournal: Boolean = true

        override fun appendJournal(line: String) {
            journalAppends += 1
            writtenBytes += line.encodeToByteArray().size.toLong() + 1
        }

        override fun clearJournal() {}

        override fun writeJournal(text: String) {}

        fun reset() {
            snapshotWrites = 0
            journalAppends = 0
            writtenBytes = 0L
        }
    }

    private fun seed(): OrbitData =
        OrbitData(
            tasks =
                listOf(
                    Task(
                        id = 1,
                        uuid = "u-1",
                        title = "Alpha 种子任务",
                        projectId = 1L,
                        priority = 2,
                        position = 2,
                        createdAt = today - 2,
                        updatedAt = epochDayStartMillis(today - 1),
                    ),
                    Task(
                        id = 2,
                        uuid = "u-2",
                        title = "Beta 种子任务",
                        position = 1,
                        createdAt = today - 2,
                        updatedAt = epochDayStartMillis(today - 1),
                    ),
                ),
            projects = listOf(Project(1, "p-1", "工作", sortOrder = 1)),
            nextId = 100,
        )

    @Test
    fun multiStepUndoRedoRestoresStatesAndRejectsStaleRedo() {
        val repo =
            OrbitRepository(
                CountingJournalStorage(),
                initialRaw = IncrementalJournal.encodeSnapshot(seed(), 0),
                asyncPersist = true,
            )
        repo.activeTasks
        repo.search("Alpha")
        repo.stats(2026, LocalDate(2026, 12, 25))
        val history = EditHistory(20)
        val states = ArrayList<OrbitData>()
        states += repo.data

        fun record(
            label: String,
            block: () -> Unit,
        ) {
            val before = repo.data
            block()
            assertTrue(history.record(label, before, repo.data), "操作应可记录：$label")
            states += repo.data
        }

        var createdId = 0L
        record("已创建任务") {
            createdId = repo.createTask(TaskDraft(title = "新建 Alpha 历史任务", projectId = 1L))
        }
        record("已完成") {
            assertNotNull(repo.toggleDone(createdId))
        }
        record("已更新任务") {
            repo.updateTask(1L, "编辑") { it.copy(priority = 4, title = "改过的标题") }
        }
        assertEquals(states[3], repo.data)

        // 连续撤销三步：数据逐步回到初始状态。
        for (index in 2 downTo 0) {
            val step = history.undo()
            assertNotNull(step)
            step.delta?.let(repo::applyHistoryDelta) ?: repo.restore(step.snapshot!!)
            assertEquals(states[index], repo.data, "撤销到第 $index 步")
        }
        assertTrue(repo.search("新建 Alpha").tasks.isEmpty())
        assertTrue(repo.search("改过的标题").tasks.isEmpty())
        assertTrue(repo.search("Alpha").tasks.isNotEmpty())
        assertNull(history.undo())

        // 连续重做三步：回到终态。
        for (index in 1..3) {
            val step = history.redo()
            assertNotNull(step)
            step.delta?.let(repo::applyHistoryDelta) ?: repo.restore(step.snapshot!!)
            assertEquals(states[index], repo.data, "重做到第 $index 步")
        }
        assertEquals(
            createdId,
            repo.data.tasks
                .first { it.title == "新建 Alpha 历史任务" }
                .id,
        )
        assertTrue(repo.search("Alpha").tasks.any { it.id == createdId })

        // 撤销一步后执行新操作：重做栈清空，旧重做不可用。
        val undoStep = history.undo()
        assertNotNull(undoStep)
        undoStep.delta?.let(repo::applyHistoryDelta) ?: repo.restore(undoStep.snapshot!!)
        assertTrue(history.canRedo)
        record("新操作") {
            repo.updateTask(2L, "编辑") { it.copy(title = "Beta 新标题") }
        }
        assertTrue(!history.canRedo)
        assertNull(history.redo())
        runBlocking { repo.flush() }
    }

    @Test
    fun boundedHistoryDropsOldestAndSnapshotFallbackRoundTrips() {
        val history = EditHistory(limit = 3)
        var data = OrbitData()
        repeat(5) { index ->
            val next = data.copy(nextId = index + 2L)
            assertTrue(history.record("操作${index + 1}", data, next))
            data = next
        }
        assertEquals(3, history.undoSize)
        assertEquals(listOf("操作5", "操作4", "操作3"), (1..3).map { history.undo()?.label })
        assertNull(history.undo())

        // 重排（列表顺序变化）无法差分：回退整份快照项仍可撤销/重做。
        val repo =
            OrbitRepository(
                CountingJournalStorage(),
                initialRaw = IncrementalJournal.encodeSnapshot(seed(), 0),
                asyncPersist = true,
            )
        val before = repo.data
        val reordered = before.copy(tasks = before.tasks.reversed())
        repo.restore(reordered)
        val snapshotHistory = EditHistory(5)
        assertTrue(snapshotHistory.record("重排", before, repo.data))
        val undone = snapshotHistory.undo()
        assertNotNull(undone)
        assertNull(undone.delta)
        assertEquals(before, undone.snapshot)
        val redone = snapshotHistory.redo()
        assertNotNull(redone)
        assertEquals(reordered, redone.snapshot)
        runBlocking { repo.flush() }
    }

    @Test
    fun undoAndRedoAppendJournalFramesWithoutSnapshotRewrite() {
        val storage = CountingJournalStorage()
        val repo =
            OrbitRepository(
                storage,
                initialRaw = IncrementalJournal.encodeSnapshot(seed(), 0),
                asyncPersist = true,
            )
        repo.activeTasks
        repo.search("Alpha")
        runBlocking { repo.flush() }

        val history = EditHistory(20)
        val before = repo.data
        val createdId = repo.createTask(TaskDraft(title = "日志帧撤销任务", projectId = 1L))
        assertTrue(history.record("已创建任务", before, repo.data))
        repo.toggleDone(createdId)
        runBlocking { repo.flush() }

        storage.reset()
        val undoStep = history.undo()
        assertNotNull(undoStep)
        assertNotNull(undoStep.delta, "字段更新应可用增量差分撤销")
        repo.applyHistoryDelta(undoStep.delta)
        runBlocking { repo.flush() }
        assertEquals(0, storage.snapshotWrites, "撤销不得重写完整快照")
        assertEquals(1, storage.journalAppends, "撤销只追加 1 帧日志")
        assertTrue(storage.writtenBytes < 2_000, "撤销日志应为小帧，实际 ${storage.writtenBytes}B")

        storage.reset()
        val redoStep = history.redo()
        assertNotNull(redoStep)
        assertNotNull(redoStep.delta)
        repo.applyHistoryDelta(redoStep.delta)
        runBlocking { repo.flush() }
        assertEquals(0, storage.snapshotWrites, "重做不得重写完整快照")
        assertEquals(1, storage.journalAppends, "重做只追加 1 帧日志")
        assertTrue(storage.writtenBytes < 2_000, "重做日志应为小帧，实际 ${storage.writtenBytes}B")
    }
}
