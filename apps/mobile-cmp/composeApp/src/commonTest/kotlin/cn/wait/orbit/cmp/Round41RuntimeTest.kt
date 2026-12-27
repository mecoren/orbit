package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.IncrementalJournal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.Label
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
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** 第四十一轮运行时引擎：结构变更增量派生索引与搜索索引对拍。 */
class Round41RuntimeTest {
    private val todayDate = LocalDate(2026, 12, 25)
    private val today = todayDate.toEpochDays().toInt()

    private class NoopStorage : OrbitStorage {
        override fun read(): String? = null

        override fun write(text: String) {}

        override val supportsJournal: Boolean = true

        override fun appendJournal(line: String) {}

        override fun clearJournal() {}

        override fun writeJournal(text: String) {}
    }

    private fun seedData(count: Int = 320): OrbitData {
        val random = Random(41)
        val projects =
            listOf(
                Project(1, "p-1", "工作", sortOrder = 1),
                Project(2, "p-2", "生活", sortOrder = 2),
                Project(3, "p-3", "归档项目", sortOrder = 3, archived = true),
            )
        val labels = listOf(Label(1, "l-1", "重要", "#EF4444"))
        val tasks =
            (1L..count.toLong()).map { id ->
                val done = id % 4 == 0L
                val inTrash = id % 23 == 0L
                Task(
                    id = id,
                    uuid = "seed-$id",
                    title = if (id % 2 == 0L) "Alpha 任务 $id" else "Beta 任务 $id",
                    description = if (id % 5 == 0L) "描述 Alpha $id" else null,
                    projectId =
                        when (id % 5) {
                            0L -> null
                            1L, 2L -> 1L
                            3L -> 2L
                            else -> 3L
                        },
                    priority = (id % 6).toInt(),
                    status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
                    doneAt = if (done) today - (id % 60).toInt() else null,
                    doneAtMs = if (done) 1_700_000_000_000L + id else null,
                    dueDate = if (id % 7 == 0L) null else today + (id % 15).toInt() - 5,
                    position = (count - id).toInt(),
                    createdAt = today - 20,
                    updatedAt = epochDayStartMillis(today - random.nextInt(0, 12)),
                    deletedAt = if (inTrash) today - 1 else null,
                    labelIds = if (id % 6 == 0L) listOf(1L) else emptyList(),
                    subtasks =
                        if (id % 9 == 0L) {
                            listOf(
                                cn.wait.orbit.cmp.data.model
                                    .Subtask(id * 100, "子任务 Alpha $id", position = 0),
                            )
                        } else {
                            emptyList()
                        },
                )
            }
        return OrbitData(
            tasks = tasks,
            projects = projects,
            labels = labels,
            nextId = count.toLong() + 10_000L,
        )
    }

    private fun repoOf(data: OrbitData): OrbitRepository =
        OrbitRepository(
            NoopStorage(),
            initialRaw = IncrementalJournal.encodeSnapshot(data, 0),
            asyncPersist = true,
        )

    private fun matches(
        task: Task,
        q: String,
    ): Boolean {
        val lower = q.lowercase()
        return task.title.lowercase().contains(lower) ||
            task.description?.lowercase()?.contains(lower) == true ||
            task.subtasks.any { it.title.lowercase().contains(lower) }
    }

    private fun assertConsistent(repo: OrbitRepository) {
        val data = repo.data
        val archivedIds =
            data.projects
                .filter { it.deletedAt == null && it.archived }
                .map { it.id }
                .toSet()

        fun expectedActive(task: Task) = !task.inTrash && (task.projectId == null || task.projectId !in archivedIds)

        assertEquals(
            data.tasks.filter { !it.inTrash }.map { it.id },
            repo.allActiveTasks.map { it.id },
            "allActiveTasks 顺序/成员应与任务表一致",
        )
        assertEquals(
            data.tasks.filter(::expectedActive).map { it.id },
            repo.activeTasks.map { it.id },
            "activeTasks 顺序/成员应与任务表一致",
        )
        assertEquals(
            data.tasks.filter { it.inTrash }.map { it.id },
            repo.trashTasks.map { it.id },
            "trashTasks 顺序/成员应与任务表一致",
        )
        for (task in data.tasks) {
            assertEquals(task, repo.task(task.id), "任务 ${task.id} 查找表应与任务表一致")
        }

        val active = repo.activeTasks
        for (project in repo.projects) {
            assertEquals(active.count { it.projectId == project.id }, repo.projectTaskCount(project.id))
            assertEquals(active.count { it.projectId == project.id && !it.done }, repo.openCount(project.id))
        }
        assertEquals(active.count { !it.done && it.projectId != null }, repo.allOpenTaskCount())

        val expectedStats = StatsCalc.aggregate(active, repo.projects, 2026, todayDate)
        assertEquals(expectedStats, repo.stats(2026, todayDate), "统计摘要应与全量聚合一致")

        for (q in listOf("任务", "Alpha", "不存在的关键字 zzz")) {
            val actual = repo.search(q).tasks.map { it.id }
            val expected =
                active
                    .filter { matches(it, q) }
                    .sortedWith(compareByDescending<Task> { it.updatedAt })
                    .take(20)
                    .map { it.id }
            assertEquals(expected, actual, "搜索「$q」应与全量排序一致")
        }

        val expectedList = TaskQuery.filter(active, TaskListSpec(title = "全部", quickView = QuickView.OPEN), TaskListOptions(), emptySet())
        assertEquals(
            expectedList.map { it.id },
            repo.taskList(TaskListSpec(title = "全部", quickView = QuickView.OPEN), TaskListOptions(), emptySet()).map { it.id },
        )
    }

    @Test
    fun structuralMutationsStayIncrementalAndMatchFullRebuild() {
        val repo = repoOf(seedData())
        assertConsistent(repo)
        val baselineRebuilds = repo.fullDerivedRebuildCount
        assertEquals(1L, baselineRebuilds)

        val created = repo.createTask(TaskDraft(title = "新建 Alpha 任务", projectId = 1L, dueDate = today))
        assertConsistent(repo)

        val createdRepeat =
            repo.createTask(
                TaskDraft(
                    title = "每日 Alpha 重复任务",
                    projectId = 2L,
                    dueDate = today,
                    repeatMode = 1,
                    repeatDays = 1,
                ),
            )
        val repeatResult = repo.toggleDone(createdRepeat)
        assertNotNull(repeatResult?.spawned)
        assertConsistent(repo)

        val duplicate = repo.duplicateTask(created)
        assertNotNull(duplicate)
        assertConsistent(repo)

        val toDelete = repo.activeTasks.first { it.id > 100 && it.status != TaskStatus.DONE && it.repeatDays == 0 }
        repo.softDelete(toDelete.id)
        assertConsistent(repo)
        repo.restoreTask(toDelete.id)
        assertConsistent(repo)

        repo.toggleDone(created)
        assertConsistent(repo)

        val batchTargets =
            repo.activeTasks
                .filter { it.repeatDays == 0 && it.priority > 0 }
                .take(8)
                .map { it.id }
        repo.batchSetDone(batchTargets)
        assertConsistent(repo)
        repo.batchUpdate(batchTargets) { it.copy(projectId = 2L, priority = 3) }
        assertConsistent(repo)

        val purgeTarget = repo.activeTasks.first { it.id > 100 && it.repeatDays == 0 }
        repo.softDelete(purgeTarget.id)
        repo.purgeTask(purgeTarget.id)
        assertConsistent(repo)

        repo.emptyTrash()
        assertConsistent(repo)

        assertEquals(
            baselineRebuilds,
            repo.fullDerivedRebuildCount,
            "新建/重复派生/软删/恢复/物理删除/批量更新均不应触发全量派生重建",
        )
        runBlocking { repo.flush() }
    }

    @Test
    fun snapshotRestoreKeepsIncrementalIndexesAndSearchConsistent() {
        val repo = repoOf(seedData(count = 600))
        assertConsistent(repo)
        val baseline = repo.fullDerivedRebuildCount
        val before = repo.data
        val created = repo.createTask(TaskDraft(title = "待撤销 Alpha 任务", projectId = 1L))
        repo.toggleDone(created)
        repo.softDelete(created)
        assertConsistent(repo)
        repo.restore(before)
        assertConsistent(repo)
        assertEquals(baseline, repo.fullDerivedRebuildCount, "快照恢复应复用增量派生与搜索桶，不触发全量重建")
        assertTrue(repo.search("待撤销").tasks.isEmpty())
        assertTrue(repo.search("Alpha").tasks.isNotEmpty())
        runBlocking { repo.flush() }
    }

    @Test
    fun largeFixtureKeepsFullRebuildCountFlatAcrossStructuralChanges() {
        val repo = repoOf(seedData(count = 4_000))
        assertConsistent(repo)
        val baseline = repo.fullDerivedRebuildCount

        repeat(16) { index ->
            val id = repo.createTask(TaskDraft(title = "批量新建 $index", projectId = (index % 2 + 1).toLong()))
            if (index % 2 == 0) {
                repo.softDelete(id)
                repo.restoreTask(id)
            }
        }
        repeat(8) { index ->
            val target = repo.activeTasks.first { it.id < 300 && it.id % 4 != 0L && (it.id % 2).toInt() == index % 2 }
            repo.softDelete(target.id)
        }
        val trashed = repo.trashTasks.take(5).map { it.id }
        trashed.forEach { repo.restoreTask(it) }

        assertConsistent(repo)
        assertEquals(baseline, repo.fullDerivedRebuildCount, "结构变更应保持增量派生，不触发全量重建")
        runBlocking { repo.flush() }
    }
}
