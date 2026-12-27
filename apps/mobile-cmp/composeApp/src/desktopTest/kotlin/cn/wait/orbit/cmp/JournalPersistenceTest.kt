package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.data.IncrementalJournal
import cn.wait.orbit.cmp.data.OrbitDelta
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.WrongPasswordException
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 增量日志 + 快照持久化的往返、崩溃恢复、加密与派生索引差分回归。 */
class JournalPersistenceTest {
    private val json =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

    private class JournalStorage(
        initial: String? = null,
    ) : OrbitStorage {
        var snapshot: String? = initial
        var journal: String? = null
        var snapshotWrites = 0
        var journalAppends = 0
        var journalBytes = 0L
        var failAppend = false

        override val supportsJournal: Boolean get() = true

        override fun read(): String? = snapshot

        override fun write(text: String) {
            snapshot = text
            snapshotWrites++
        }

        override fun readJournal(): String? = journal

        override fun appendJournal(line: String) {
            if (failAppend) error("disk full")
            journal = (journal ?: "") + line + "\n"
            journalAppends++
            journalBytes += line.encodeToByteArray().size + 1
        }

        override fun writeJournal(text: String) {
            journal = text
        }

        override fun clearJournal() {
            journal = null
        }
    }

    private fun buildTasks(
        count: Int,
        today: Int,
    ): List<Task> =
        (1..count).map { i ->
            Task(
                id = i.toLong(),
                uuid = "journal-$i",
                title = "日志任务 $i",
                projectId = (i % 4).toLong(),
                priority = i % 6,
                status = if (i % 5 == 0) TaskStatus.DONE else TaskStatus.PENDING,
                doneAt = if (i % 5 == 0) today else null,
                dueDate = today + (i % 20) - 5,
                position = i,
                createdAt = today - 10,
                updatedAt = epochDayStartMillis(today),
            )
        }

    private fun seedData(count: Int = 80): OrbitData {
        val today = LocalDate(2026, 12, 24).toEpochDays().toInt()
        val projects =
            listOf(
                Project(1, "p1", "项目一", sortOrder = 1),
                Project(2, "p2", "项目二", sortOrder = 2),
                Project(3, "p3", "项目三", sortOrder = 3, archived = true),
                Project(4, "p4", "项目四", sortOrder = 4),
            )
        return OrbitData(tasks = buildTasks(count, today), projects = projects, nextId = 1000L)
    }

    private fun encoded(data: OrbitData): String = json.encodeToString(OrbitData.serializer(), data)

    @Test
    fun singleEditAppendsSmallFrameWithoutSnapshotRewrite() =
        runBlocking {
            val data = seedData(120)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            val snapshotBytes = storage.snapshot!!.encodeToByteArray().size
            storage.snapshotWrites = 0
            storage.journalBytes = 0
            val targetId = data.tasks.first { !it.done }.id

            repo.toggleDone(targetId)
            repo.flush()

            assertTrue(storage.snapshotWrites == 0, "单条更新不应整库重写")
            assertEquals(1, storage.journalAppends)
            assertTrue(storage.journalBytes < snapshotBytes / 20, "帧 ${storage.journalBytes}B 应远小于快照 ${snapshotBytes}B")
            assertTrue(storage.journal!!.contains("\"enc\":false") || !storage.journal!!.contains("\"enc\":true"))

            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.task(targetId)!!.done)
            assertEquals(repo.data.tasks.size, reloaded.data.tasks.size)
            assertEquals(repo.data.nextId, reloaded.data.nextId)
        }

    @Test
    fun multipleFramesReplayAndCompactToSnapshot() =
        runBlocking {
            val data = seedData()
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            storage.snapshotWrites = 0
            val pending = data.tasks.filter { !it.done }.take(5)
            repo.toggleDone(pending[0].id)
            repo.flush()
            repo.toggleDone(pending[1].id)
            repo.flush()
            pending.drop(2).forEach { repo.toggleDone(it.id) }
            repo.updateSettings { it.copy(hideCompleted = false) }
            repo.flush()
            assertEquals(3, storage.journalAppends)
            assertEquals(0, storage.snapshotWrites)

            val reloaded = OrbitRepository(storage)
            for (task in pending) assertTrue(reloaded.task(task.id)!!.done)
            assertEquals(false, reloaded.settings.hideCompleted)

            repo.compact()
            assertEquals(1, storage.snapshotWrites)
            assertNull(storage.journal)
            val compacted = OrbitRepository(storage)
            for (task in pending) assertTrue(compacted.task(task.id)!!.done)
            assertEquals(false, compacted.settings.hideCompleted)
        }

    @Test
    fun truncatedOrCorruptTailRecoversValidPrefixAndRepairsJournal() =
        runBlocking {
            val data = seedData()
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            val first = data.tasks[1].id
            val second = data.tasks[2].id
            repo.toggleDone(first)
            repo.flush()
            val validPrefix = storage.journal!!
            repo.toggleDone(second)
            repo.flush()
            // 模拟崩溃截断最后一行并追加坏尾。
            val lines = storage.journal!!.trimEnd('\n').split('\n')
            storage.journal = lines.dropLast(1).joinToString("\n") + "\n" + lines.last().take(10)

            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.task(first)!!.done)
            assertTrue(!reloaded.task(second)!!.done, "截断帧不应被应用")
            assertNotNull(reloaded.loadError)
            assertTrue(storage.journal == validPrefix, "恢复后日志应重写为完整有效前缀")

            // 修复后继续追加新帧，仍可正常重放。
            val third = data.tasks[3].id
            reloaded.toggleDone(third)
            reloaded.flush()
            val again = OrbitRepository(storage)
            assertTrue(again.task(first)!!.done)
            assertTrue(again.task(third)!!.done)
            assertTrue(!again.task(second)!!.done)
        }

    @Test
    fun staleFramesBeforeSnapshotSeqAreSkipped() =
        runBlocking {
            val data = seedData()
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            val first = data.tasks[1].id
            repo.toggleDone(first)
            repo.flush()
            val oldFrame = storage.journal!!.trimEnd('\n')
            repo.compact()
            val compactSnapshot = storage.snapshot!!
            // 压缩后崩溃残留旧帧；再追加新帧。
            storage.journal = oldFrame + "\n"
            val second = data.tasks.first { !it.done && it.id != first }.id
            repo.toggleDone(second)
            repo.flush()
            assertEquals(compactSnapshot, storage.snapshot)

            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.task(first)!!.done, "first toggle 应保留")
            assertTrue(reloaded.task(second)!!.done, "snapshot 之后的有效帧应重放")
        }

    @Test
    fun legacyRawSnapshotUpgradesToJournalOnFirstEdit() =
        runBlocking {
            val data = seedData(30)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            storage.snapshotWrites = 0
            val target = data.tasks[0].id
            repo.toggleDone(target)
            repo.flush()
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.task(target)!!.done)
        }

    @Test
    fun encryptedJournalRoundTripsAndRejectsWrongPassword() =
        runBlocking {
            val data = seedData(40)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            repo.enableEncryption("correct-horse")
            val target = data.tasks.first { !it.done }.id
            storage.snapshotWrites = 0
            storage.journalAppends = 0
            repo.toggleDone(target)
            repo.flush()
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            assertTrue(storage.journal!!.contains("\"enc\":true"))
            assertTrue(!storage.journal!!.contains("日志任务"))

            val unlocked = OrbitRepository(storage, password = "correct-horse")
            assertTrue(unlocked.task(target)!!.done)
            var wrong = false
            try {
                OrbitRepository(storage, password = "wrong-password")
            } catch (e: WrongPasswordException) {
                wrong = true
            }
            assertTrue(wrong)
        }

    @Test
    fun reorderFallsBackToFullSnapshotAndClearsJournal() =
        runBlocking {
            val data = seedData(20)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            val target = data.tasks.first { !it.done }.id
            repo.toggleDone(target)
            repo.flush()
            assertEquals(1, storage.journalAppends)
            storage.snapshotWrites = 0

            // 顺序反转无法用首尾增删表达 → 整库快照兜底并清日志。
            repo.restore(repo.data.copy(tasks = repo.data.tasks.reversed()))
            repo.flush()
            assertEquals(1, storage.snapshotWrites)
            assertNull(storage.journal)
            val reloaded = OrbitRepository(storage)
            assertEquals(repo.data.tasks.map { it.id }, reloaded.data.tasks.map { it.id })
            assertTrue(reloaded.task(target)!!.done)
        }

    @Test
    fun failedJournalAppendFallsBackToSnapshot() =
        runBlocking {
            val data = seedData(15)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            storage.snapshotWrites = 0
            storage.failAppend = true
            val target = data.tasks.first { !it.done }.id
            repo.toggleDone(target)
            repo.flush()
            assertTrue(storage.snapshotWrites == 1)
            assertNull(storage.journal)
            assertNull(repo.lastPersistError)
            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.task(target)!!.done)
        }

    @Test
    fun directDeltaApplyMatchesModelForUpdatesAndListEdges() {
        val base = seedData(12)
        val created =
            base.copy(
                tasks =
                    listOf(
                        Task(base.nextId, "new", "新任务", createdAt = 1, updatedAt = 1),
                    ) + base.tasks,
                nextId = base.nextId + 1,
            )
        val delta = IncrementalJournal.diff(base, created)
        assertNotNull(delta)
        assertEquals(created, IncrementalJournal.apply(base, delta))

        val updatedTasks =
            created.tasks.mapIndexed { i, t ->
                if (i == 3) t.copy(title = "改名", doneAt = 9) else t
            }
        val updated = created.copy(tasks = updatedTasks, settings = created.settings.copy(hideCompleted = false))
        val delta2 = IncrementalJournal.diff(created, updated)
        assertNotNull(delta2)
        assertEquals(updated, IncrementalJournal.apply(created, delta2))

        val removed = updated.copy(tasks = updated.tasks.filterIndexed { i, _ -> i != 2 })
        val delta3 = IncrementalJournal.diff(updated, removed)
        assertNotNull(delta3)
        assertEquals(removed, IncrementalJournal.apply(updated, delta3))

        val appended = removed.copy(tasks = removed.tasks + Task(999, "tail", "尾部", createdAt = 1, updatedAt = 1))
        val delta4 = IncrementalJournal.diff(removed, appended)
        assertNotNull(delta4)
        assertEquals(appended, IncrementalJournal.apply(removed, delta4))
    }

    @Test
    fun incrementalDerivedIndexesMatchFullRebuildAcrossMutations() =
        runBlocking {
            val data = seedData(400)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            // 先触发一次完整索引构建。
            assertEquals(400, repo.allActiveTasks.size)
            val pending = data.tasks.filter { !it.done }.map { it.id }
            // 勾选、改优先级/截止、同归属项目移动均走增量快速路径。
            pending.take(25).forEachIndexed { i, id ->
                repo.toggleDone(id)
                if (i % 3 == 0) repo.updateTask(id, "优先级", "update") { it.copy(priority = (it.priority + 2) % 6) }
                if (i % 4 == 0) repo.updateTask(id, "改期", "update") { it.copy(dueDate = it.dueDate?.plus(3)) }
                if (i % 5 == 0) repo.updateTask(id, "换项目", "update") { it.copy(projectId = if (it.projectId == 1L) 2L else 1L) }
                verifyDerived(repo)
            }
            // 归档项目、移入回收站、创建任务走全量兜底，同样校验口径。
            repo.updateTask(pending[26]) { it.copy(deletedAt = 100) }
            verifyDerived(repo)
            repo.restoreTask(pending[26])
            verifyDerived(repo)
            repo.createTask(TaskDraft(title = "新任务"))
            verifyDerived(repo)
            repo.archiveProject(1L)
            verifyDerived(repo)
            repo.flush()
        }

    @Test
    fun batchDoneWritesCompactFrameAndReplaysExactTasks() =
        runBlocking {
            val data = seedData(4_000)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            storage.snapshotWrites = 0
            storage.journalAppends = 0
            storage.journalBytes = 0
            val ids = data.tasks.filter { !it.done }.take(2_000).map { it.id }

            val result = repo.batchSetDone(ids)
            repo.flush()
            assertTrue(result.changed >= 2_000)
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            assertTrue(storage.journalBytes < 12_000, "批量帧 ${storage.journalBytes}B 应小于 12KB")
            assertTrue(storage.journal!!.contains("\"batchDone\""))
            val afterDone = OrbitRepository(storage)
            assertEquals(repo.data.tasks, afterDone.data.tasks)
            assertEquals(repo.data.nextId, afterDone.data.nextId)

            storage.snapshotWrites = 0
            storage.journalAppends = 0
            repo.batchSetDone(ids)
            repo.flush()
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            val afterReopen = OrbitRepository(storage)
            assertEquals(repo.data.tasks, afterReopen.data.tasks)
            assertEquals(repo.data.nextId, afterReopen.data.nextId)
        }

    @Test
    fun batchUpdateWritesSharedFieldFrameAndReplaysExactTasks() =
        runBlocking {
            val data = seedData(600)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            storage.snapshotWrites = 0
            storage.journalAppends = 0
            storage.journalBytes = 0
            val ids = data.tasks.take(300).map { it.id }
            val due = LocalDate(2026, 12, 24).toEpochDays().toInt() + 3
            repo.batchUpdate(ids) { it.copy(priority = 4, dueDate = due) }
            repo.flush()
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            assertTrue(
                storage.journalBytes < 6_000,
                "批量字段帧 ${storage.journalBytes}B 过大: ${storage.journal!!.take(900)}",
            )
            assertTrue(storage.journal!!.contains("\"batchFields\""))
            val reloaded = OrbitRepository(storage)
            assertEquals(repo.data.tasks, reloaded.data.tasks)
        }

    @Test
    fun legacyV1JournalFrameDecodesWithLegacyAad() {
        val data = seedData(4)
        val updated =
            data.copy(
                tasks = data.tasks.mapIndexed { index, task ->
                    if (index == 0) task.copy(title = "旧帧更新", doneAt = 9) else task
                },
            )
        val delta = IncrementalJournal.diff(data, updated)
        assertNotNull(delta)
        val payload = json.encodeToString(OrbitDelta.serializer(), delta)
        val plainLine = """{"seq":1,"enc":false,"payload":$payload}"""
        val decoded = IncrementalJournal.decodeFrame(plainLine, null)
        assertEquals(1L, decoded.seq)
        assertEquals(updated, IncrementalJournal.apply(data, decoded.delta))

        val key = OrbitCrypto.sha256("journal-key".encodeToByteArray())
        val nonce = ByteArray(12) { (it + 1).toByte() }
        val cipher = OrbitCrypto.encryptAad(key, payload.encodeToByteArray(), nonce, "orbit-cmp-journal-v1:1".encodeToByteArray())
        val encLine =
            """{"v":1,"seq":1,"enc":true,"nonce":"${nonce.b64()}","payload":"${cipher.b64()}"}"""
        val decodedEnc = IncrementalJournal.decodeFrame(encLine, key)
        assertEquals(updated, IncrementalJournal.apply(data, decodedEnc.delta))
    }

    @Test
    fun encryptedBatchDoneFrameRoundTripsWithoutPlaintext() =
        runBlocking {
            val data = seedData(200)
            val storage = JournalStorage(encoded(data))
            val repo = OrbitRepository(storage, asyncPersist = true)
            repo.flush()
            repo.enableEncryption("batch-secret")
            val ids = data.tasks.filter { !it.done }.take(120).map { it.id }
            storage.snapshotWrites = 0
            storage.journalAppends = 0
            repo.batchSetDone(ids)
            repo.flush()
            assertEquals(0, storage.snapshotWrites)
            assertEquals(1, storage.journalAppends)
            assertTrue(storage.journal!!.contains("\"enc\":true"))
            assertTrue(!storage.journal!!.contains("日志任务"))
            val unlocked = OrbitRepository(storage, password = "batch-secret")
            assertEquals(repo.data.tasks, unlocked.data.tasks)
        }

    private fun verifyDerived(repo: OrbitRepository) {
        val data = repo.data
        val aliveProjects = data.projects.filter { it.deletedAt == null }
        val archivedIds = aliveProjects.filter { it.archived }.map { it.id }.toHashSet()
        val active = ArrayList<Task>()
        val allActive = ArrayList<Task>()
        val trash = ArrayList<Task>()
        val open = HashMap<Long, Int>()
        val totals = HashMap<Long, Int>()
        var allOpen = 0
        for (task in data.tasks) {
            if (task.inTrash) {
                trash += task
            } else {
                allActive += task
                val pid = task.projectId
                if (pid != null && pid in archivedIds) continue
                active += task
                if (pid == null) continue
                totals[pid] = (totals[pid] ?: 0) + 1
                if (!task.done) {
                    open[pid] = (open[pid] ?: 0) + 1
                    allOpen++
                }
            }
        }
        assertEquals(active, repo.activeTasks)
        assertEquals(allActive, repo.allActiveTasks)
        assertEquals(trash, repo.trashTasks)
        assertEquals(allOpen, repo.allOpenTaskCount())
        for (project in data.projects) {
            assertEquals(totals[project.id] ?: 0, repo.projectTaskCount(project.id))
            assertEquals(open[project.id] ?: 0, repo.openCount(project.id))
        }
        for (task in data.tasks) assertEquals(task, repo.task(task.id))
    }
}
