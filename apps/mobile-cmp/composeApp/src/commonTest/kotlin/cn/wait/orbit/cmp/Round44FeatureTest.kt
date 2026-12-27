package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.Activity
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import cn.wait.orbit.cmp.navigation.OrbitAppState
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** 第四十四轮功能覆盖：批量复制、命令面板 2.0（目录扩容与最近命令持久化）。 */
class Round44FeatureTest {
    private val todayDate = LocalDate(2026, 12, 27)
    private val today = todayDate.toEpochDays().toInt()

    private class MemoryStorage : OrbitStorage {
        private var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun seedData(): OrbitData =
        OrbitData(
            tasks =
                listOf(
                    Task(
                        id = 1,
                        uuid = "t1",
                        title = "原始任务一",
                        description = "描述",
                        projectId = 1,
                        priority = 3,
                        status = TaskStatus.PENDING,
                        favorite = true,
                        myDayDate = today,
                        labelIds = listOf(1),
                        subtasks =
                            listOf(
                                Subtask(11, "子项 A", done = true, position = 0),
                                Subtask(12, "子项 B", done = false, position = 1),
                            ),
                        reminders = emptyList(),
                        comments = listOf(Comment(21, "评论", 1_700_000_000_000L)),
                        position = 10,
                        createdAt = today - 2,
                        updatedAt = 1_700_000_000_000L,
                        activities = listOf(Activity(1_700_000_000_000L, "create", "创建", 1_700_000_000_000L)),
                    ),
                    Task(
                        id = 2,
                        uuid = "t2",
                        title = "已完成任务二",
                        projectId = null,
                        status = TaskStatus.DONE,
                        doneAt = today - 1,
                        doneAtMs = 1_700_000_000_000L,
                        percentDone = 100,
                        position = 20,
                        createdAt = today - 3,
                        updatedAt = 1_700_000_001_000L,
                    ),
                    Task(
                        id = 3,
                        uuid = "t3",
                        title = "任务三",
                        projectId = 1,
                        priority = 5,
                        status = TaskStatus.DOING,
                        position = 30,
                        createdAt = today - 4,
                        updatedAt = 1_700_000_002_000L,
                    ),
                ),
            projects = listOf(Project(1, "p1", "工作", sortOrder = 1)),
            nextId = 100L,
        )

    private fun repoOf(data: OrbitData): OrbitRepository {
        val raw =
            kotlinx.serialization.json
                .Json {
                    encodeDefaults = true
                    ignoreUnknownKeys = true
                }.encodeToString(OrbitData.serializer(), data)
        return OrbitRepository(MemoryStorage(), initialRaw = raw, asyncPersist = true)
    }

    @Test
    fun duplicateTasksCopiesBatchInOneMutationAndPreservesSingleSemantics() {
        val repo = repoOf(seedData())
        val beforeCount = repo.data.tasks.size
        val copies = repo.duplicateTasks(listOf(1L, 2L, 3L, 999L))
        assertEquals(3, copies.size, "不存在的 id 应跳过，其余三条各复制一份")
        assertEquals(beforeCount + 3, repo.data.tasks.size)
        val copy1 = repo.task(copies[0])
        assertNotNull(copy1)
        assertEquals("原始任务一（副本）", copy1.title)
        assertEquals(TaskStatus.PENDING, copy1.status)
        assertEquals(null, copy1.doneAt)
        assertEquals(null, copy1.doneAtMs)
        assertEquals(0, copy1.percentDone)
        assertEquals(false, copy1.favorite)
        assertEquals(null, copy1.myDayDate)
        assertEquals(null, copy1.deletedAt)
        assertTrue(copy1.reminders.isEmpty() && copy1.comments.isEmpty())
        assertEquals(2, copy1.subtasks.size)
        assertTrue(copy1.subtasks.none { it.done }, "副本子任务应恢复为未完成")
        assertTrue(copy1.subtasks.none { it.id == 11L || it.id == 12L }, "子任务 id 应重新分配")
        assertTrue(copy1.activities.any { it.detail == "复制自任务" })
        assertTrue(copy1.id !in listOf(1L, 2L, 3L))

        val copy2 = repo.task(copies[1])!!
        assertEquals("已完成任务二（副本）", copy2.title)
        assertEquals(TaskStatus.PENDING, copy2.status)
        assertEquals(null, copy2.doneAt)

        // 副本统一置顶且 position 严格递减（互不冲突）。
        assertEquals(
            copies.map { it },
            repo.data.tasks
                .take(3)
                .map { it.id },
        )
        val positions = copies.map { repo.task(it)!!.position }
        assertEquals(positions.sortedDescending(), positions)
        assertEquals(positions.size, positions.toSet().size)

        // 单条复制委托同一实现，行为保持。
        val single = repo.duplicateTask(3L)
        assertNotNull(single)
        assertEquals("任务三（副本）", repo.task(single)!!.title)
        assertTrue(repo.duplicateTasks(emptyList()).isEmpty())
        assertTrue(repo.duplicateTask(999) == null)
        runBlocking { repo.flush() }
    }

    @Test
    fun commandCatalogCoversAllIdsAndNewSettingsDirectDestinations() {
        val ids = CommandCatalog.all.map { it.id }
        assertEquals(ids.size, ids.toSet().size, "命令目录 id 不允许重复")
        assertEquals(CommandId.entries.toSet(), ids.toSet(), "每条 CommandId 都必须登记目录")
        assertTrue(CommandCatalog.all.size >= 31, "第四十四轮后命令数应 >= 31，实际 ${CommandCatalog.all.size}")

        val labels = CommandCatalog.search("标签")
        assertTrue(labels.any { it.first.id == CommandId.GO_LABELS })
        val review = CommandCatalog.search("回顾")
        assertTrue(review.any { it.first.id == CommandId.GO_REVIEW_CENTER })
        val triage = CommandCatalog.search("分诊")
        assertTrue(triage.any { it.first.id == CommandId.GO_TRIAGE })
        val holiday = CommandCatalog.search("节假日")
        assertTrue(holiday.any { it.first.id == CommandId.GO_HOLIDAY_CACHE })
        val modules = CommandCatalog.search("模块")
        assertTrue(modules.any { it.first.id == CommandId.GO_NAV_MODULES })
        val about = CommandCatalog.search("about")
        assertTrue(about.any { it.first.id == CommandId.GO_ABOUT })
        assertTrue(CommandCatalog.search("zzz-no-such").isEmpty())
    }

    @Test
    fun recentCommandsPersistAcrossRestartAndIgnoreUnknownNames() {
        val repo = repoOf(seedData())
        repo.updateSettings {
            it.copy(recentCommands = listOf("GO_ABOUT", "NOT_A_COMMAND", "GO_LABELS", "GO_ABOUT"))
        }
        val first = OrbitAppState(repo)
        assertEquals(listOf(CommandId.GO_ABOUT, CommandId.GO_LABELS), first.recentCommands())

        repeat(8) { index ->
            first.rememberCommand(CommandId.entries[index])
        }
        val expected = CommandId.entries.subList(2, 8).reversed()
        assertEquals(expected, first.recentCommands())
        assertEquals(expected.map { it.name }, repo.settings.recentCommands)

        // 模拟重启：新 AppState 从设置恢复同一份最近命令。
        val restarted = OrbitAppState(repo)
        assertEquals(expected, restarted.recentCommands())
        restarted.rememberCommand(CommandId.GO_ABOUT)
        assertEquals(CommandId.GO_ABOUT, restarted.recentCommands().first())
        assertEquals(6, restarted.recentCommands().size)
        runBlocking { repo.flush() }
    }
}
