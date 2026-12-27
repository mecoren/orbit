package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.LongHashSet
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchCandidates
import cn.wait.orbit.cmp.data.SearchIndex
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.coroutines.runBlocking
import kotlinx.datetime.LocalDate
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** 第四十四轮运行时：搜索二元组倒排剪枝、结构变更日期桶增量与热路径快路径对拍。 */
class Round44RuntimeTest {
    private val todayDate = LocalDate(2026, 12, 27)
    private val today = todayDate.toEpochDays().toInt()

    private class MemoryStorage : OrbitStorage {
        private var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }

        override val supportsJournal: Boolean = true

        override fun appendJournal(line: String) {}

        override fun clearJournal() {}

        override fun writeJournal(text: String) {}
    }

    private fun seedData(count: Int = 240): OrbitData {
        val random = Random(44)
        val projects =
            listOf(
                Project(1, "p-1", "工作 Work", sortOrder = 1, updatedAt = epochDayStartMillis(today)),
                Project(2, "p-2", "生活 Life", sortOrder = 2, updatedAt = epochDayStartMillis(today)),
                Project(3, "p-3", "归档 Archive", sortOrder = 3, archived = true, updatedAt = epochDayStartMillis(today)),
            )
        val words = listOf("Alpha", "Beta", "Gamma", "设计", "方案", "评审", "测试", "发布", "会议", "文档")
        val tasks =
            (1L..count.toLong()).map { id ->
                val word = words[(id % words.size).toInt()]
                val extra = words[((id * 7) % words.size).toInt()]
                val updatedDay = today - random.nextInt(0, 10)
                val inTrash = id % 29 == 0L
                val done = id % 4 == 0L
                Task(
                    id = id,
                    uuid = "r44-$id",
                    title = if (id % 3 == 0L) "$word 任务 $id" else "$word$extra#$id",
                    description = if (id % 5 == 0L) "描述 $word $extra $id" else null,
                    projectId =
                        when (id % 6) {
                            0L -> null
                            1L, 2L -> 1L
                            3L -> 2L
                            else -> 3L
                        },
                    priority = (id % 6).toInt(),
                    status = if (done) cn.wait.orbit.cmp.data.model.TaskStatus.DONE else cn.wait.orbit.cmp.data.model.TaskStatus.PENDING,
                    doneAt = if (done) today - (id % 30).toInt() else null,
                    doneAtMs = if (done) 1_700_000_000_000L + id else null,
                    dueDate = if (id % 7 == 0L) null else today + (id % 15).toInt() - 5,
                    position = (count - id).toInt(),
                    createdAt = today - 20,
                    updatedAt = epochDayStartMillis(updatedDay) + (id % 23) * 60_000L,
                    deletedAt = if (inTrash) today - 1 else null,
                    subtasks =
                        if (id % 8 == 0L) {
                            listOf(Subtask(id * 100 + 1, "子项 $word $id"), Subtask(id * 100 + 2, "子项 $extra"))
                        } else {
                            emptyList()
                        },
                    comments =
                        if (id % 6 == 0L) {
                            listOf(
                                Comment(id * 100 + 11, "评论 $word $extra", 1_700_000_100_000L + id),
                                Comment(id * 100 + 12, "Long ${word.lowercase()} Comment", 1_700_000_200_000L + id),
                            )
                        } else {
                            emptyList()
                        },
                )
            }
        return OrbitData(tasks = tasks, projects = projects, nextId = count + 1000L)
    }

    private fun repoOf(data: OrbitData): OrbitRepository {
        val raw =
            kotlinx.serialization.json
                .Json {
                    encodeDefaults = true
                    ignoreUnknownKeys = true
                }.encodeToString(OrbitData.serializer(), data)
        return OrbitRepository(MemoryStorage(), initialRaw = raw, asyncPersist = true)
    }

    private fun referenceSearch(
        repo: OrbitRepository,
        query: String,
    ): Triple<List<Long>, List<Long>, List<Long>> {
        val q = query.trim()
        val qLower = q.lowercase()
        val active = repo.activeTasks
        val taskHits =
            active
                .withIndex()
                .sortedWith(
                    compareByDescending<IndexedValue<Task>> { it.value.updatedAt }.thenBy { it.index },
                ).filter { (_, task) ->
                    task.title.lowercase().contains(qLower) ||
                        task.description?.lowercase()?.contains(qLower) == true ||
                        task.subtasks.any { it.title.lowercase().contains(qLower) }
                }.take(20)
                .map { it.value.id }
        val comments =
            active
                .withIndex()
                .flatMap { (taskIndex, task) ->
                    task.comments.mapIndexed { ci, comment ->
                        CommentHitRef(taskIndex, ci, comment) to task
                    }
                }.filter { (hit, _) ->
                    hit.comment.content
                        .lowercase()
                        .contains(qLower)
                }.sortedWith(
                    compareByDescending<Pair<CommentHitRef, Task>> { it.first.comment.createdAt }
                        .thenBy { it.first.taskIndex }
                        .thenBy { it.first.commentIndex },
                ).take(20)
                .map { (hit, task) -> task.id to hit.comment.id }
        val projectIds =
            repo.projects
                .filter { it.title.contains(q, true) }
                .sortedBy { it.sortOrder }
                .take(20)
                .map { it.id }
        return Triple(taskHits, comments.map { it.second }, projectIds)
    }

    private data class CommentHitRef(
        val taskIndex: Int,
        val commentIndex: Int,
        val comment: Comment,
    )

    private fun assertSearchMatchesReference(
        repo: OrbitRepository,
        queries: List<String>,
    ) {
        for (q in queries) {
            val result = repo.search(q)
            val (expectedTasks, expectedComments, expectedProjects) = referenceSearch(repo, q)
            assertEquals(expectedTasks, result.tasks.map { it.id }, "任务命中不一致：$q")
            assertEquals(expectedComments, result.comments.map { it.second.id }, "评论命中不一致：$q")
            assertEquals(expectedProjects, result.projects.map { it.id }, "项目命中不一致：$q")
        }
    }

    @Test
    fun searchGramCandidatesStayEquivalentAcrossQueriesAndMutations() {
        val repo = repoOf(seedData())
        val queries =
            listOf(
                "a",
                "Alpha",
                "beta",
                "Gamma 设计",
                "方案",
                "不存在的关键词",
                "zz-not-found",
                "子项",
                "评论",
                "Long",
                "任务 23",
                "工作",
            )
        assertSearchMatchesReference(repo, queries)

        // 内容编辑：改标题/加评论/加子任务后倒排 overlay 追加仍与全量语义一致。
        val edited = repo.task(5)!!
        repo.updateTask(edited.id, "改标题", "edit") { it.copy(title = "唯一新词 TokioX 5") }
        repo.addComment(6, "新评论 UniqueComment")
        repo.addSubtask(7, "子项 UniqueSubtask")
        assertSearchMatchesReference(repo, queries + listOf("TokioX", "UniqueComment", "UniqueSubtask"))

        // 结构变更：新建/软删/恢复/复制/回收站再恢复。
        val created = repo.createTask(TaskDraft(title = "新建 UniqueCreate 任务", projectId = 1L))
        val duplicate = repo.duplicateTask(created)!!
        val victim = repo.activeTasks.first { it.id % 2 != 0L && it.id > 20 }
        repo.softDelete(victim.id)
        assertSearchMatchesReference(repo, queries + listOf("UniqueCreate", "副本", "TokioX"))
        repo.restoreTask(victim.id)
        repo.softDelete(duplicate)
        assertSearchMatchesReference(repo, queries + listOf("UniqueCreate", "副本"))

        // 超过 overlay 折叠阈值：连续改标题触发折叠重建倒排，语义仍一致。
        val editable = repo.activeTasks.filter { it.id > 100 && it.id % 4 != 0L }.take(140)
        editable.forEachIndexed { index, task ->
            repo.updateTask(task.id, "批量改标题", "edit") { it.copy(title = "折叠词 Fold${index % 7} ${task.id}") }
        }
        assertSearchMatchesReference(repo, queries + listOf("折叠词", "Fold3", "UniqueCreate"))
        runBlocking { repo.flush() }
    }

    @Test
    fun searchCandidatesReturnNoneForMissingBigramAndIdsForRareToken() {
        val repo = repoOf(seedData())
        repo.search("Alpha") // 首次搜索懒建索引
        val index = repo.data // 仅确保数据可访问；候选路径经仓库查询验证
        assertTrue(index.tasks.isNotEmpty())

        val unique = repo.createTask(TaskDraft(title = "唯一稀有词 QianyuToken", projectId = 1L))
        val result = repo.search("QianyuToken")
        assertEquals(listOf(unique), result.tasks.map { it.id })

        // 同首字符但后一字符不同 → bigram 不命中，走 None 提前返回。
        assertTrue(repo.search("QianyuTokenX").tasks.isEmpty())
        assertTrue(repo.search("zzzz-not-exist").comments.isEmpty())

        // 直接验证索引候选分类：单字符回落、稀有词 Ids、缺失 bigram None。
        val active = repo.activeTasks
        val built = SearchIndex.build(active)
        assertIs<SearchCandidates.Sequential>(built.candidates("a"))
        assertIs<SearchCandidates.None>(built.candidates("zzzz-not-exist"))
        val rare = built.candidates("qianyutoken")
        assertIs<SearchCandidates.Ids>(rare)
        assertTrue(unique in rare.ids)
        built.forEachTaskInOrder(active) { _, task -> task.id != unique }
        assertTrue(LongHashSet().add(42L))
        val set = LongHashSet(4)
        assertTrue(set.add(7L))
        assertTrue(!set.add(7L))
        assertTrue(7L in set)
        assertTrue(8L !in set)
    }

    @Test
    fun structuralSearchBucketsMatchFullRebuildOnInsertRemoveAndRestore() {
        val repo = repoOf(seedData(count = 160))
        val initial = repo.activeTasks
        val built = SearchIndex.build(initial)

        fun orderedIds(
            index: SearchIndex,
            tasks: List<Task>,
        ): List<Long> {
            val out = ArrayList<Long>(tasks.size)
            index.forEachTaskInOrder(tasks) { _, task ->
                out += task.id
                true
            }
            return out
        }
        assertEquals(orderedIds(SearchIndex.build(initial), initial), orderedIds(built, initial))

        // 队首插入（新建 prepend）：结构变更平移桶索引。
        val newTask =
            Task(
                id = 999_001,
                uuid = "new",
                title = "新建前置任务",
                position = -1,
                createdAt = today,
                updatedAt = epochDayStartMillis(today) + 5_000,
            )
        val afterInsert = listOf(newTask) + initial
        val indexedInsert = built.withChanges(initial, afterInsert, mapOf(newTask.id to newTask), true, false)
        assertTrue(indexedInsert != null)
        assertEquals(
            orderedIds(SearchIndex.build(afterInsert), afterInsert),
            orderedIds(indexedInsert, afterInsert),
            "队首插入后桶顺序应与全量重建一致",
        )

        // 队尾追加（复制/创建 append）。
        val tailTask =
            Task(
                id = 999_002,
                uuid = "tail",
                title = "尾部任务",
                position = 999,
                createdAt = today,
                updatedAt = epochDayStartMillis(today) + 9_000,
            )
        val afterAppend = afterInsert + tailTask
        val indexedAppend =
            indexedInsert.withChanges(afterInsert, afterAppend, mapOf(tailTask.id to tailTask), true, false)
        assertTrue(indexedAppend != null)
        assertEquals(
            orderedIds(SearchIndex.build(afterAppend), afterAppend),
            orderedIds(indexedAppend, afterAppend),
            "队尾追加后桶顺序应与全量重建一致",
        )

        // 中间摘除（软删）再按原位置恢复。
        val removeIndex = afterAppend.indexOfFirst { it.id == 37L }
        val removed = afterAppend[removeIndex]
        val afterRemove = afterAppend.filterNot { it.id == removed.id }
        val indexedRemove = indexedAppend.withChanges(afterAppend, afterRemove, emptyMap(), true, false)
        assertTrue(indexedRemove != null)
        assertEquals(
            orderedIds(SearchIndex.build(afterRemove), afterRemove),
            orderedIds(indexedRemove, afterRemove),
            "中间摘除后桶顺序应与全量重建一致",
        )
        val restoredTask = removed.copy(deletedAt = null, updatedAt = removed.updatedAt + 120_000L)
        val afterRestoreMiddle = afterRemove.subList(0, removeIndex) + restoredTask + afterRemove.subList(removeIndex, afterRemove.size)
        val indexedRestore =
            indexedRemove.withChanges(afterRemove, afterRestoreMiddle, mapOf(restoredTask.id to restoredTask), true, true)
        assertTrue(indexedRestore != null)
        assertEquals(
            orderedIds(SearchIndex.build(afterRestoreMiddle), afterRestoreMiddle),
            orderedIds(indexedRestore, afterRestoreMiddle),
            "中间恢复后桶顺序应与全量重建一致",
        )
        // 恢复/新插入文档可检索。
        val hits = ArrayList<Long>()
        indexedRestore.forEachTaskInOrder(afterRestoreMiddle) { i, task ->
            if (indexedRestore.docAt(i, task).matches("新建前置")) hits += task.id
            true
        }
        assertEquals(listOf(999_001L), hits)
    }

    @Test
    fun warmMemoPathsStayCorrectAcrossMutations() {
        val repo = repoOf(seedData(count = 80))
        val spec =
            cn.wait.orbit.cmp.data.model
                .TaskListSpec(title = "全部", quickView = cn.wait.orbit.cmp.data.model.QuickView.OPEN)
        val options =
            cn.wait.orbit.cmp.data.model
                .TaskListOptions(hideCompleted = false)
        val first = repo.taskList(spec, options)
        val second = repo.taskList(spec, options)
        assertTrue(first === second, "同 revision 列表投影应命中单槽快路径返回同一实例")
        val stats1 = repo.stats(2026, todayDate)
        val stats2 = repo.stats(2026, todayDate)
        assertTrue(stats1 === stats2, "同 revision 统计摘要应命中单槽快路径")
        val insights1 = repo.insights(today)
        val insights2 = repo.insights(today)
        assertTrue(insights1 === insights2, "同 revision 根摘要应命中单槽快路径")

        val target = repo.activeTasks.first { !it.done }
        repo.toggleDone(target.id)
        val afterToggle = repo.taskList(spec, options)
        assertEquals(first.size - 1, afterToggle.size, "勾选后列表投影应随 revision 更新")
        val statsAfter = repo.stats(2026, todayDate)
        assertTrue(statsAfter !== stats1, "写后统计应失效重算并反映新状态")
        assertTrue(afterToggle.none { it.id == target.id })
        runBlocking { repo.flush() }
    }
}
