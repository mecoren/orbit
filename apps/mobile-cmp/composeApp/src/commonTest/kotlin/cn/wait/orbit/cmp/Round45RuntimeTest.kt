package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.Attachment
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.todayLoadMinutes
import kotlinx.serialization.json.Json
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第四十五轮运行时：结构化过滤索引、关键词候选剪枝、摘要直方图与写路径语义对拍。 */
class Round45RuntimeTest {
    private val today = todayLocal().epochDay()
    private val todayDate = dateFromEpochDay(today)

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

    private fun seedData(count: Int = 260): OrbitData {
        val random = Random(45)
        val projects =
            listOf(
                Project(1, "p-1", "工作", sortOrder = 1, updatedAt = epochDayStartMillis(today)),
                Project(2, "p-2", "生活", sortOrder = 2, updatedAt = epochDayStartMillis(today)),
                Project(3, "p-3", "归档", sortOrder = 3, archived = true, updatedAt = epochDayStartMillis(today)),
            )
        val labels =
            listOf(
                Label(5, "重要", "#3B82F6", uuid = "l-5", updatedAt = epochDayStartMillis(today)),
                Label(6, "会议", "#10B981", uuid = "l-6", updatedAt = epochDayStartMillis(today)),
            )
        val words = listOf("Alpha", "Beta", "Gamma", "设计", "方案", "评审", "测试", "发布", "会议", "文档")
        val tasks =
            (1L..count.toLong()).map { id ->
                val word = words[(id % words.size).toInt()]
                val extra = words[((id * 7) % words.size).toInt()]
                val updatedDay = today - random.nextInt(0, 9)
                val done = id % 4 == 0L
                val inTrash = id % 29 == 0L
                Task(
                    id = id,
                    uuid = "r45-$id",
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
                    status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
                    doneAt = if (done) today - (id % 12).toInt() else null,
                    doneAtMs = if (done) 1_700_000_000_000L + id else null,
                    dueDate = if (id % 9 == 0L) null else today + (id % 13).toInt() - 4,
                    durationMinutes = if (id % 2 == 0L) 30 else null,
                    favorite = id % 7 == 0L,
                    myDayDate = if (id % 5 == 0L) today else null,
                    position = (count - id).toInt(),
                    createdAt = today - 20,
                    updatedAt = epochDayStartMillis(updatedDay) + (id % 17) * 60_000L,
                    deletedAt = if (inTrash) today - 1 else null,
                    labelIds =
                        when (id % 4) {
                            0L -> listOf(5L)
                            1L -> listOf(6L)
                            2L -> listOf(5L, 6L)
                            else -> emptyList()
                        },
                    reminders = if (id % 5 == 0L) listOf(Reminder(id * 10, 1_700_000_500_000L + id)) else emptyList(),
                    attachments =
                        if (id % 11 == 0L) {
                            listOf(Attachment(id * 10 + 1, "a.txt", "text/plain", 1, "YQ==", 1_700_000_000_000L))
                        } else {
                            emptyList()
                        },
                    subtasks =
                        if (id % 8 == 0L) {
                            listOf(Subtask(id * 100 + 1, "子项 $word $id"))
                        } else {
                            emptyList()
                        },
                )
            }
        return OrbitData(
            tasks = tasks,
            projects = projects,
            labels = labels,
            nextId = count + 2000L,
        )
    }

    private fun repoOf(data: OrbitData): OrbitRepository {
        val raw =
            Json {
                encodeDefaults = true
                ignoreUnknownKeys = true
            }.encodeToString(OrbitData.serializer(), data)
        return OrbitRepository(MemoryStorage(), initialRaw = raw, asyncPersist = true)
    }

    private fun referenceStructured(
        repo: OrbitRepository,
        query: SearchQuery,
        today: Int,
    ): List<Long> {
        val active = repo.activeTasks
        val project = query.projectName?.let { name -> repo.projects.firstOrNull { it.title.equals(name, true) } }
        val label = query.tagName?.let { name -> repo.labels.firstOrNull { it.title.equals(name, true) } }
        val scope =
            if (project == null) {
                emptySet()
            } else {
                setOf(project.id) +
                    cn.wait.orbit.cmp.data
                        .descendantProjectIds(repo.projects, project.id)
            }
        return active
            .withIndex()
            .sortedWith(
                compareByDescending<IndexedValue<Task>> { it.value.updatedAt }.thenBy { it.index },
            ).filter { (_, task) -> query.matches(task, today, scope, label?.id) }
            .take(20)
            .map { it.value.id }
    }

    @Test
    fun structuredSearchAndKeywordFilterMatchFullScanAcrossMutations() {
        val data = seedData()
        val repo = repoOf(data)
        val queries =
            listOf(
                "project:工作 is:open",
                "project:工作 is:done due:overdue",
                "project:生活 tag:重要 has:reminder",
                "project:工作 tag:会议 has:attachment",
                "is:open due:none p:>=3",
                "has:subtask -Gamma",
                "project:工作 \"Alpha 任务\" priority:>=2",
                "tag:重要 is:open due:week has:subtask",
                "is:done due:today",
            )
        val specs =
            listOf(
                TaskListSpec(title = "全部", quickView = QuickView.OPEN),
                TaskListSpec(title = "今天", quickView = QuickView.TODAY),
                TaskListSpec(title = "收藏", quickView = QuickView.FAVORITE),
                TaskListSpec(title = "近7天", quickView = QuickView.NEXT_7_DAYS),
            )
        val keywords = listOf("qz", "Alpha", "任务 19", "Gamma#")

        fun assertAll(label: String) {
            for (raw in queries) {
                val query = SearchQuery.parse(raw)
                val actual =
                    repo
                        .searchQuery(query, today)
                        .result.tasks
                        .map { it.id }
                val expected = referenceStructured(repo, query, today)
                assertEquals(expected, actual, "$label 结构化查询不一致：$raw")
            }
            for (spec in specs) {
                for (keyword in keywords) {
                    val options = TaskListOptions(hideCompleted = false, keyword = keyword)
                    val actual = repo.taskList(spec, options).map { it.id }
                    val expected =
                        TaskQuery
                            .filter(repo.activeTasks, spec, options, emptySet())
                            .map { it.id }
                    assertEquals(expected, actual, "$label 关键词筛选不一致：${spec.title}/$keyword")
                }
            }
        }
        assertAll("初始")

        // 混合变更：勾选/编辑项目、标签、优先级、截止、提醒/附件/子任务、删除/恢复/新建。
        val ids = data.tasks.map { it.id }
        repeat(180) { step ->
            val id = ids[(step * 7 + 3) % ids.size]
            when (step % 12) {
                0 -> repo.toggleDone(id)
                1 -> repo.setProject(id, listOf(1L, 2L, null)[step % 3])
                2 -> repo.toggleLabel(id, if (step % 2 == 0) 5L else 6L)
                3 -> repo.setPriority(id, step % 6)
                4 -> repo.setDue(id, if (step % 3 == 0) null else today + (step % 11) - 3, 9 * 60)
                5 ->
                    repo.updateTask(id) { task ->
                        task.copy(
                            reminders = if (task.reminders.isEmpty()) listOf(Reminder(id * 10 + 3, 1_700_000_000_000L)) else emptyList(),
                            attachments =
                                if (task.attachments.isEmpty()) {
                                    listOf(Attachment(id * 10 + 4, "b.txt", "text/plain", 1, "YQ==", 1L))
                                } else {
                                    emptyList()
                                },
                            subtasks = if (task.subtasks.isEmpty()) listOf(Subtask(id * 100 + 9, "动态子项")) else emptyList(),
                        )
                    }
                6 -> if (repo.task(id)?.inTrash == true) repo.restoreTask(id) else repo.softDelete(id)
                7 -> repo.createTask(TaskDraft(title = "动态 Alpha $step", projectId = 1L, priority = step % 6, dueDate = today + step % 4))
                8 -> repo.updateTask(id) { it.copy(title = "改名 Alpha-Gamma-$step", description = "新描述 Beta $step") }
                9 -> if (repo.task(id)?.done == true) repo.toggleDone(id) else repo.toggleDone(id)
                10 -> repo.setMyDay(id, step % 2 == 0)
                11 -> repo.setDescription(id, if (step % 2 == 0) "" else "过滤描述 $step")
            }
            if (step % 25 == 0 || step == 179) assertAll("第 $step 步")
        }
    }

    @Test
    fun derivedSummariesMatchFullScanAcrossMutations() {
        val data = seedData()
        val repo = repoOf(data)
        val year = todayDate.year

        fun assertSummaries(label: String) {
            val active = repo.activeTasks
            val expectedToday =
                active.count { it.done && it.doneAt == today } to todayLoadMinutes(active, today)
            val actualToday = repo.todaySummary(today)
            assertEquals(expectedToday.first, actualToday.doneToday, "$label 今日完成数")
            assertEquals(expectedToday.second, actualToday.loadMinutes, "$label 今日已排时长")
            assertEquals(
                TaskQuery.countAll(QuickView.entries, active, today),
                repo.quickViewCounts(QuickView.entries, today),
                "$label 快捷视图计数",
            )
            assertEquals(
                active.count { it.done && it.doneAt != null && dateFromEpochDay(it.doneAt!!).year == year },
                repo.doneCountInYear(year),
                "$label 年度完成数",
            )
            assertEquals(
                active.count { !it.done && it.projectId == null && !it.inTrash },
                repo.ungroupedOpenCount(),
                "$label 未分组未完成数",
            )
            for (day in listOf(today, today - 1, today - 5)) {
                assertEquals(
                    active
                        .filter { it.done && it.doneAt == day }
                        .sortedByDescending { it.doneAt ?: 0 }
                        .map { it.id },
                    repo.doneTasksOn(day).map { it.id },
                    "$label 完成列表 day=$day",
                )
            }
            assertEquals(
                active
                    .filter { it.projectId == null && !it.done }
                    .sortedWith(compareByDescending<Task> { it.priority }.thenBy { it.dueDate ?: Int.MAX_VALUE })
                    .map { it.id },
                repo.ungroupedOpenTasks().map { it.id },
                "$label 分诊收件箱",
            )
        }
        assertSummaries("初始")
        val ids = data.tasks.map { it.id }
        repeat(160) { step ->
            val id = ids[(step * 11 + 5) % ids.size]
            when (step % 8) {
                0 -> repo.toggleDone(id)
                1 -> repo.setDue(id, if (step % 3 == 0) null else today + (step % 9) - 2, 60)
                2 -> repo.updateTask(id) { it.copy(durationMinutes = (step % 5) * 30, favorite = !it.favorite) }
                3 -> repo.setMyDay(id, step % 2 == 0)
                4 -> if (repo.task(id)?.inTrash == true) repo.restoreTask(id) else repo.softDelete(id)
                5 -> repo.setProject(id, listOf(1L, 2L, null)[step % 3])
                6 -> repo.createTask(TaskDraft(title = "摘要动态 $step", dueDate = today + step % 3, durationMinutes = 25))
                7 -> repo.setDescription(id, "摘要描述 $step")
            }
            if (step % 20 == 0 || step == 159) assertSummaries("第 $step 步")
        }
    }

    @Test
    fun filterIndexFoldAndStructuralChangesStayExact() {
        val data = seedData(90)
        val repo = repoOf(data)
        val query = SearchQuery.parse("project:工作 is:open has:attachment")
        val before = referenceStructured(repo, query, today)
        // 连续 150 次变更跨过 overlay 折叠阈值（128），过程中穿插新建/删除/恢复。
        val ids = data.tasks.map { it.id }
        repeat(150) { step ->
            val id = ids[step % ids.size]
            if (step % 10 == 0) {
                repo.softDelete(id)
            } else if (step % 10 == 5) {
                repo.restoreTask(id)
            } else {
                repo.updateTask(id) { it.copy(priority = step % 6, projectId = if (step % 2 == 0) 1L else 2L) }
            }
        }
        val after = referenceStructured(repo, query, today)
        assertEquals(
            after,
            repo
                .searchQuery(query, today)
                .result.tasks
                .map { it.id },
        )
        assertTrue(before.isNotEmpty() || after.isNotEmpty())
        // 同一 revision 打开文档后多次查询应与全量扫描一致（覆盖候选集合大小/超集路径）。
        val queries = listOf("is:open", "project:工作", "has:attachment", "project:工作 tag:重要 is:done")
        for (raw in queries) {
            val q = SearchQuery.parse(raw)
            assertEquals(
                referenceStructured(repo, q, today),
                repo
                    .searchQuery(q, today)
                    .result.tasks
                    .map { it.id },
                "折叠后查询不一致：$raw",
            )
        }
    }
}
