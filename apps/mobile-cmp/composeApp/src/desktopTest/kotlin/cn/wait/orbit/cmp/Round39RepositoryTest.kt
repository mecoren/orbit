package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.AppInsightsCalc
import cn.wait.orbit.cmp.data.DigestLogic
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.model.Attachment
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** 第三十九轮仓库级搜索/统计/投影缓存与根摘要回归。 */
class Round39RepositoryTest {
    private val json =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }
    private val todayDate = LocalDate(2026, 12, 24)
    private val today = todayDate.toEpochDays().toInt()

    private class MemoryStorage(
        var text: String? = null,
    ) : OrbitStorage {
        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private fun makeData(): OrbitData {
        val projects =
            (1L..4L).map { Project(it, "p-$it", "项目 $it", sortOrder = it.toInt()) }
        val tasks =
            (1L..300L).map { id ->
                val done = id % 4 == 0L
                Task(
                    id = id,
                    uuid = "repo-$id",
                    title = if (id % 10 == 0L) "Alpha 任务 $id" else "普通任务 $id",
                    description = if (id % 7 == 0L) "Contains SecretKeyword $id" else null,
                    projectId = (id % 4) + 1,
                    priority = (id % 6).toInt(),
                    status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
                    doneAt = if (done) today - (id % 30).toInt() else null,
                    dueDate = if (id % 5 == 0L) null else today + (id % 20).toInt() - 5,
                    position = id.toInt(),
                    subtasks = if (id % 9 == 0L) listOf(Subtask(id * 10, "子任务 Needle $id")) else emptyList(),
                    comments =
                        if (id % 13 == 0L) {
                            listOf(
                                Comment(id * 100, "评论 CommentMatch $id", id),
                                Comment(id * 100 + 1, "second comment $id", 1_000L + id),
                            )
                        } else {
                            emptyList()
                        },
                    createdAt = today - 30,
                    updatedAt = epochDayStartMillis(today - (id % 12).toInt()),
                )
            }
        return OrbitData(tasks = tasks, projects = projects, nextId = 10_000L)
    }

    private fun referenceSearch(
        repo: OrbitRepository,
        keyword: String,
    ): OrbitRepository.SearchResult {
        val q = keyword.trim()
        val active = repo.activeTasks
        val projects = repo.projects
        return OrbitRepository.SearchResult(
            tasks =
                active
                    .asSequence()
                    .filter {
                        it.title.contains(q, true) ||
                            it.description?.contains(q, true) == true ||
                            it.subtasks.any { sub -> sub.title.contains(q, true) }
                    }.sortedByDescending { it.updatedAt }
                    .take(20)
                    .toList(),
            projects =
                projects
                    .asSequence()
                    .filter { it.title.contains(q, true) }
                    .sortedBy { it.sortOrder }
                    .take(20)
                    .toList(),
            comments =
                active
                    .asSequence()
                    .flatMap { task ->
                        task.comments
                            .asSequence()
                            .filter { it.content.contains(q, true) }
                            .map { task to it }
                    }.sortedByDescending { it.second.createdAt }
                    .take(20)
                    .toList(),
        )
    }

    @Test
    fun indexedSearchMatchesReferenceAcrossEditsAndStructuralChanges() {
        val data = makeData()
        val repo = OrbitRepository(MemoryStorage(json.encodeToString(OrbitData.serializer(), data)))
        val queries = listOf("Alpha", "alpha 任务 1", "secretkeyword", "NEEDLE 90", "CommentMatch", "项目 2", "不存在")
        for (q in queries) assertEquals(referenceSearch(repo, q), repo.search(q), "初始查询不一致: $q")

        val id = 2L
        repo.updateTask(id) {
            it.copy(
                title = "改名后的 Alpha 任务",
                description = "Fresh SecretKeyword",
                subtasks = listOf(Subtask(99, "新子任务 Needle X")),
                comments = listOf(Comment(500, "updated CommentMatch text", 9_999L)),
            )
        }
        for (q in listOf("Alpha", "rename", "改名后的", "secretkeyword", "needle x", "commentmatch")) {
            assertEquals(referenceSearch(repo, q), repo.search(q), "更新后查询不一致: $q")
        }
        val doneBefore = repo.task(1L)!!.done
        repo.toggleDone(1L)
        assertEquals(doneBefore, !repo.task(1L)!!.done)
        for (q in queries) assertEquals(referenceSearch(repo, q), repo.search(q), "勾选后查询不一致: $q")

        // 新建任务走结构兜底，搜索索引下次查询重建。
        repo.createTask(
            cn.wait.orbit.cmp.data.model
                .TaskDraft(title = "全新 Alpha 任务", description = "needle 新建"),
        )
        for (q in listOf("Alpha", "needle 新建")) assertEquals(referenceSearch(repo, q), repo.search(q), "新建后查询不一致: $q")
    }

    @Test
    fun statsCacheMatchesPureAggregateBeforeAndAfterMutationsAndRestore() {
        val data = makeData()
        val repo = OrbitRepository(MemoryStorage(json.encodeToString(OrbitData.serializer(), data)))
        val first = repo.stats(2026, todayDate)
        val expected = StatsCalc.aggregate(repo.activeTasks, repo.projects, 2026, todayDate)
        assertEquals(expected.total, first.total)
        assertEquals(expected.done, first.done)
        assertEquals(expected.pending, first.pending)
        assertEquals(expected.heatmap, first.heatmap)
        assertEquals(expected.streak, first.streak)
        assertEquals(expected.bestStreak, first.bestStreak)
        assertEquals(expected.priorityDist, first.priorityDist)
        assertEquals(expected.weekdayDist, first.weekdayDist)
        assertEquals(expected.projectDist.sortedBy { it.label }, first.projectDist.sortedBy { it.label })
        assertSame(first, repo.stats(2026, todayDate), "同 revision 应命中摘要缓存")

        val pendingId = data.tasks.first { !it.done }.id
        repo.toggleDone(pendingId)
        val after = repo.stats(2026, todayDate)
        assertNotEquals(first.done, after.done)
        val expectedAfter = StatsCalc.aggregate(repo.activeTasks, repo.projects, 2026, todayDate)
        assertEquals(expectedAfter.done, after.done)
        assertEquals(expectedAfter.pending, after.pending)
        assertEquals(expectedAfter.streak, after.streak)
        assertEquals(expectedAfter.doneLast7, after.doneLast7)
        assertEquals(expectedAfter.projectDist.sortedBy { it.label }, after.projectDist.sortedBy { it.label })

        repo.restore(data)
        val restored = repo.stats(2026, todayDate)
        assertEquals(expected.done, restored.done)
        assertEquals(expected.pending, restored.pending)
    }

    @Test
    fun structuredSearchQueryFiltersByProjectTagStatusDuePriorityAndContent() {
        val p1 = Project(1, "p1", "工作", sortOrder = 1)
        val p2 = Project(2, "p2", "工作子项目", sortOrder = 2, parentId = 1)
        val p3 = Project(3, "p3", "个人", sortOrder = 3)
        val labels = listOf(Label(5, "重要", "#EF4444"), Label(6, "会议", "#8B5CF6"))
        val tasks =
            listOf(
                Task(
                    1, "t1", "Alpha 写方案", projectId = 1, priority = 4, labelIds = listOf(5),
                    dueDate = today - 1, subtasks = listOf(Subtask(11, "子任务")),
                    reminders = listOf(Reminder(12, 1_000L)),
                    attachments = listOf(Attachment(13, "a.txt", "text/plain", 1, "YQ==", 1)),
                    createdAt = today - 5, updatedAt = 10,
                ),
                Task(
                    2, "t2", "Beta 开会", projectId = 2, priority = 2, labelIds = listOf(6),
                    dueDate = today + 2, createdAt = today - 5, updatedAt = 20,
                ),
                Task(
                    3, "t3", "Gamma 私人", projectId = 3, priority = 1,
                    dueDate = today, createdAt = today - 5, updatedAt = 30,
                ),
                Task(
                    4, "t4", "已删除 Alpha", projectId = 1, priority = 5,
                    deletedAt = today, createdAt = today - 5, updatedAt = 40,
                ),
            )
        val data = OrbitData(tasks = tasks, projects = listOf(p1, p2, p3), labels = labels, nextId = 100)
        val repo = OrbitRepository(MemoryStorage(json.encodeToString(OrbitData.serializer(), data)))

        // 项目含子孙项目范围；按 updatedAt 降序、同更新时刻保持列表稳定顺序。
        val projectOpen = repo.searchQuery(SearchQuery.parse("project:工作 is:open"), today)
        assertEquals(listOf(2L, 1L), projectOpen.result.tasks.map { it.id })
        assertTrue(projectOpen.unmatched.isEmpty())
        assertEquals(listOf(1L), repo.searchQuery(SearchQuery.parse("project:工作 tag:重要"), today).result.tasks.map { it.id })
        assertEquals(listOf(1L), repo.searchQuery(SearchQuery.parse("due:overdue"), today).result.tasks.map { it.id })
        assertEquals(listOf(3L), repo.searchQuery(SearchQuery.parse("due:today"), today).result.tasks.map { it.id })
        assertEquals(listOf(1L), repo.searchQuery(SearchQuery.parse("priority:>=3"), today).result.tasks.map { it.id })
        assertEquals(listOf(1L), repo.searchQuery(SearchQuery.parse("has:subtask has:reminder has:attachment"), today).result.tasks.map { it.id })
        assertEquals(emptyList(), repo.searchQuery(SearchQuery.parse("Alpha -写方案"), today).result.tasks)
        assertEquals(emptyList(), repo.searchQuery(SearchQuery.parse("is:done"), today).result.tasks)
        // 回收站条目永不进入查询结果。
        assertTrue(repo.searchQuery(SearchQuery.parse("Alpha"), today).result.tasks.none { it.id == 4L })

        val unknown = repo.searchQuery(SearchQuery.parse("project:不存在 tag:没有"), today)
        assertTrue(unknown.result.tasks.isEmpty())
        assertEquals(2, unknown.unmatched.size)
        assertTrue(unknown.unmatched.any { it.contains("不存在") })

        // 无操作符时委托旧搜索口径（含项目/评论三路段）。
        assertEquals(repo.search("Alpha"), repo.searchQuery(SearchQuery.parse("Alpha"), today).result)
    }

    @Test
    fun taskListAndInsightsCachesReuseAndInvalidateByRevision() {
        val data = makeData()
        val repo = OrbitRepository(MemoryStorage(json.encodeToString(OrbitData.serializer(), data)))
        val spec = TaskListSpec(title = "未完成", quickView = QuickView.OPEN)
        val options = TaskListOptions(hideCompleted = true)
        val first = repo.taskList(spec, options)
        assertEquals(225, first.size)
        assertSame(first, repo.taskList(spec, options))
        val pendingId = first.first().id
        repo.toggleDone(pendingId)
        val second = repo.taskList(spec, options)
        assertNotEquals(first, second)
        assertEquals(224, second.size)
        assertEquals(
            second,
            cn.wait.orbit.cmp.data.TaskQuery
                .filter(repo.activeTasks, spec, options, emptySet()),
        )

        val insights = repo.insights(today)
        val expected = AppInsightsCalc.compute(repo.activeTasks, today)
        assertEquals(expected.todayActionCount, insights.todayActionCount)
        assertEquals(expected.digestBody, insights.digestBody)
        assertEquals(expected.widgetSnapshot, insights.widgetSnapshot)
        assertEquals(DigestLogic.body(repo.activeTasks, today), insights.digestBody)
        assertSame(insights, repo.insights(today))

        // 删除进回收站/恢复：摘要与缓存均随 revision 变更。
        repo.softDelete(pendingId)
        assertEquals(AppInsightsCalc.compute(repo.activeTasks, today).widgetSnapshot, repo.insights(today).widgetSnapshot)

        // 命令面板最近记录：会话内有界 LRU（6 项，最新在前，去重）。
        val state = cn.wait.orbit.cmp.navigation.OrbitAppState(repo)
        cn.wait.orbit.cmp.navigation.CommandId.entries.take(9).forEach(state::rememberCommand)
        assertEquals(6, state.recentCommands().size)
        assertEquals(cn.wait.orbit.cmp.navigation.CommandId.entries[8], state.recentCommands().first())
        state.rememberCommand(cn.wait.orbit.cmp.navigation.CommandId.entries[4])
        assertEquals(cn.wait.orbit.cmp.navigation.CommandId.entries[4], state.recentCommands().first())
        assertEquals(6, state.recentCommands().size)
    }
}
