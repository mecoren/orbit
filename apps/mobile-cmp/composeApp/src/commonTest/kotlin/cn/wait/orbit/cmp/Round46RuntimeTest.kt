package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.REVIEW_STALL_DAYS
import cn.wait.orbit.cmp.data.RelationIndex
import cn.wait.orbit.cmp.data.SearchCandidates
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.TaskFilterIndex
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.collectWeeklyReview
import cn.wait.orbit.cmp.data.filterLogbook
import cn.wait.orbit.cmp.data.groupTasksByDay
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.serialization.json.Json
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * 第四十六轮运行时：日历/Logbook/周回顾/保存筛选器/提醒/关联候选剪枝、搜索命中
 * 快路径与写入定位替换的语义对拍（与旧全量扫描/映射实现逐项一致）。
 */
class Round46RuntimeTest {
    private val today = todayLocal().epochDay()
    private val todayDate = dateFromEpochDay(today)
    private val json =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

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
        val random = Random(46)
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
                val updatedDay = today - random.nextInt(0, 14)
                val done = id % 4 == 0L
                val inTrash = id % 37 == 0L
                val due = if (id % 9 == 0L) null else today + (id % 15).toInt() - 5
                Task(
                    id = id,
                    uuid = "r46-$id",
                    title = if (id % 3 == 0L) "$word 任务 $id" else "$word$extra#$id",
                    description = if (id % 6 == 0L) "描述 $word $extra $id" else null,
                    projectId =
                        when (id % 7) {
                            0L -> null
                            1L, 2L -> 1L
                            3L -> 2L
                            4L -> 3L
                            else -> 1L
                        },
                    priority = (id % 6).toInt(),
                    status =
                        when {
                            done -> TaskStatus.DONE
                            id % 5 == 0L -> TaskStatus.DOING
                            else -> TaskStatus.PENDING
                        },
                    doneAt = if (done) today - (id % 10).toInt() else null,
                    doneAtMs = if (done) epochDayStartMillis(today) + id else null,
                    dueDate = due,
                    dueTime = if (due != null && id % 3 == 0L) 9 * 60 + (id % 60).toInt() else null,
                    startDate = if (id % 11 == 0L) today - 1 else null,
                    startTime = if (id % 11 == 0L) 10 * 60 else null,
                    durationMinutes = if (id % 4 == 0L) 30 else null,
                    favorite = id % 7 == 0L,
                    myDayDate = if (id % 5 == 0L) today else null,
                    position = (count - id).toInt(),
                    createdAt = today - 30,
                    updatedAt = epochDayStartMillis(updatedDay) + (id % 17) * 60_000L,
                    deletedAt = if (inTrash) today - 1 else null,
                    labelIds =
                        when (id % 4) {
                            0L -> listOf(5L)
                            1L -> listOf(6L)
                            2L -> listOf(5L, 6L)
                            else -> emptyList()
                        },
                    reminders =
                        if (id % 6 == 0L) {
                            listOf(
                                Reminder(id * 10, epochDayStartMillis(today) + (id % 24) * 3_600_000L, notified = id % 12 == 0L),
                            )
                        } else {
                            emptyList()
                        },
                    subtasks =
                        if (id % 8 == 0L) {
                            listOf(
                                Subtask(id * 100 + 1, "子项 $word $id", done = id % 16 == 0L),
                                Subtask(id * 100 + 2, "子项二 $word $id", done = false),
                            )
                        } else {
                            emptyList()
                        },
                )
            }
        return OrbitData(tasks = tasks, projects = projects, labels = labels, nextId = 100_000L)
    }

    private fun repoWith(data: OrbitData = seedData()): OrbitRepository {
        val repo = OrbitRepository(MemoryStorage())
        repo.restore(data)
        return repo
    }

    private fun repoFromSnapshot(repo: OrbitRepository): OrbitRepository {
        val storage = MemoryStorage()
        storage.write(json.encodeToString(OrbitData.serializer(), repo.data))
        return OrbitRepository(storage)
    }

    private fun churn(repo: OrbitRepository) {
        val random = Random(460)
        val ids = repo.tasks.map { it.id }
        repeat(360) { step ->
            val id = ids[random.nextInt(ids.size)]
            val source = repo.task(id) ?: return@repeat
            when (step % 12) {
                0 -> repo.setDue(id, if (step % 24 == 0) null else today + random.nextInt(-4, 8), random.nextInt(0, 1440))
                1 -> repo.setPriority(id, random.nextInt(0, 6))
                2 -> repo.setStatus(id, TaskStatus.entries[random.nextInt(3)])
                3 -> repo.toggleLabel(id, if (step % 2 == 0) 5L else 6L)
                4 -> repo.toggleFavorite(id)
                5 -> repo.setMyDay(id, step % 2 == 0)
                6 -> if (source.done) repo.toggleDone(id) else repo.toggleDone(id)
                7 -> repo.setProject(id, listOf(null, 1L, 2L, 3L)[random.nextInt(4)])
                8 -> repo.setDescription(id, if (step % 2 == 0) "更新描述 step-$step" else "")
                9 -> {
                    val pid = 1L + random.nextInt(0, 2)
                    repo.addSubtask(id, "变更子项 $step", if (step % 2 == 0) null else pid)
                }
                10 ->
                    if (source.reminders.isEmpty()) {
                        repo.addReminder(id, epochDayStartMillis(today) + random.nextInt(-6, 12) * 3_600_000L)
                    } else {
                        repo.deleteReminder(id, source.reminders.first().id)
                    }
                else -> {
                    if (source.deletedAt != null) repo.restoreTask(id) else repo.softDelete(id)
                }
            }
        }
    }

    private fun assertSameTasks(
        label: String,
        actual: List<Task>,
        expected: List<Task>,
    ) {
        assertEquals(expected.map { it.id }, actual.map { it.id }, "$label 任务 id/顺序应与旧扫描一致")
    }

    @Test
    fun listAndSavedFilterCandidatesMatchFullScanAfterChurn() {
        val repo = repoWith()
        // 先用候选索引跑一轮，再施加跨 overlay 折叠的大量结构/字段变更。
        repo.taskList(TaskListSpec(title = "全部", quickView = QuickView.TODAY), TaskListOptions(hideCompleted = true))
        repo.savedFilterTasks(TaskFilterConditions(favoriteOnly = true), today)
        churn(repo)
        val active = repo.activeTasks

        val quickViews =
            listOf(
                null,
                QuickView.MY_DAY,
                QuickView.TODAY,
                QuickView.UPCOMING,
                QuickView.NEXT_7_DAYS,
                QuickView.ALL,
                QuickView.OPEN,
                QuickView.DONE,
                QuickView.FAVORITE,
                QuickView.NO_DATE,
            )
        val statuses = listOf(emptySet(), setOf(TaskStatus.DONE), setOf(TaskStatus.PENDING, TaskStatus.DOING))
        val priorities = listOf(emptySet(), setOf(2, 4), setOf(0))
        val labels = listOf(emptySet(), setOf(5L), setOf(5L, 6L))
        val keywords = listOf("", "Alpha", "任务 2", "qz")
        val sorts = listOf(TaskListOptions(hideCompleted = false).sortKey, TaskListOptions(hideCompleted = true).sortKey)
        for (view in quickViews) {
            for (status in statuses) {
                for (priority in priorities) {
                    for (label in labels) {
                        for (keyword in keywords) {
                            val spec = TaskListSpec(title = "组合", quickView = view)
                            val options =
                                TaskListOptions(
                                    hideCompleted = (status != setOf(TaskStatus.DONE)),
                                    sortKey = sorts[(status.size + priority.size) % sorts.size],
                                    statusFilter = status,
                                    priorityFilter = priority,
                                    labelFilter = label,
                                    keyword = keyword,
                                )
                            val actual = repo.taskList(spec, options)
                            val expected = TaskQuery.filter(active, spec, options, emptySet())
                            assertSameTasks(
                                "quickView=$view status=$status priority=$priority label=$label keyword=$keyword",
                                actual,
                                expected,
                            )
                        }
                    }
                }
            }
        }

        val conditions =
            listOf(
                TaskFilterConditions(),
                TaskFilterConditions(statuses = setOf(TaskStatus.DOING)),
                TaskFilterConditions(statuses = setOf(TaskStatus.DONE), doneFromMs = epochDayStartMillis(today - 6)),
                TaskFilterConditions(priorities = setOf(3, 5)),
                TaskFilterConditions(priorityMin = 4),
                TaskFilterConditions(projectIds = setOf(1L, 2L)),
                TaskFilterConditions(labelIds = setOf(5L)),
                TaskFilterConditions(favoriteOnly = true),
                TaskFilterConditions(myDayOnly = true),
                TaskFilterConditions(dueOverdue = true),
                TaskFilterConditions(dueWithinDays = 3),
                TaskFilterConditions(dueFromMs = epochDayStartMillis(today - 2), dueUntilMs = epochDayStartMillis(today + 4)),
                TaskFilterConditions(hasReminder = true),
                TaskFilterConditions(hasOpenSubtask = true),
                TaskFilterConditions(keyword = "Alpha"),
                TaskFilterConditions(keyword = "qz"),
                TaskFilterConditions(
                    statuses = setOf(TaskStatus.PENDING),
                    projectIds = setOf(1L),
                    priorityMin = 2,
                    hasReminder = false,
                    dueWithinDays = 6,
                ),
            )
        for (c in conditions) {
            val expected = active.filter { TaskQuery.matchesConditions(it, c, today) }
            assertSameTasks("conditions $c", repo.savedFilterTasks(c, today), expected)
            assertEquals(expected.size, repo.savedFilterCount(c, today), "conditions 计数 $c")
            val spec = TaskListSpec(title = "保存筛选", conditions = c)
            val options = TaskListOptions(hideCompleted = false)
            assertSameTasks("conditions list $c", repo.taskList(spec, options), TaskQuery.filter(active, spec, options, emptySet()))
        }

        // 结构彻底重建（新仓库 + 全量索引）后同一查询仍需逐项一致。
        val fresh = repoFromSnapshot(repo)
        for (c in conditions.take(8)) {
            assertSameTasks(
                "fresh conditions $c",
                fresh.savedFilterTasks(c, today),
                active.filter { TaskQuery.matchesConditions(it, c, today) },
            )
        }
    }

    @Test
    fun calendarLogbookWeeklyReviewRemindersAndRelationsMatchLegacyScans() {
        val repo = repoWith()
        repo.tasksDueBetween(today - 5, today + 5)
        repo.logbookTasks(today, 30, null)
        repo.weeklyReview(today)
        repo.dueReminders(epochDayStartMillis(today) + 12 * 3_600_000L)
        churn(repo)
        repo.relationsOf(1L)
        repo.relationCount(1L)
        val active = repo.activeTasks

        // 日历：某日 / 区间 / 时间轴候选（含开始日）与旧 groupTasksByDay / filter 扫描一致。
        assertSameTasks("tasksDueOn", repo.tasksDueOn(today), active.filter { it.dueDate == today })
        assertSameTasks(
            "tasksDueBetween",
            repo.tasksDueBetween(today - 3, today + 4),
            active.filter {
                it.dueDate != null &&
                    it.dueDate!! in (today - 3)..(today + 4)
            },
        )
        assertSameTasks(
            "tasksForCalendarDay",
            repo.tasksForCalendarDay(today),
            active.filter { it.dueDate == today || it.startDate == today },
        )
        assertEquals(
            groupTasksByDay(active, today - 3, today + 4).map { it.day to it.tasks.map(Task::id) },
            groupTasksByDay(repo.tasksDueBetween(today - 3, today + 4), today - 3, today + 4).map { it.day to it.tasks.map(Task::id) },
            "日历区间分组应与旧全表分组一致",
        )
        assertEquals(emptyList<Task>(), repo.tasksDueBetween(today + 400, today + 430), "无截止任务区间应直接空")
        assertSameTasks(
            "tasksDueBetween empty",
            repo.tasksDueBetween(today + 400, today + 430),
            active.filter {
                it.dueDate != null &&
                    it.dueDate!! in (today + 400)..(today + 430)
            },
        )

        // Logbook：全量 / 时间档 / 项目档与旧 filterLogbook 一致。
        for (range in listOf(null, 7, 30, 90)) {
            for (pid in listOf(null, 1L, 2L, 3L, 999L)) {
                assertSameTasks(
                    "logbook range=$range pid=$pid",
                    repo.logbookTasks(today, range, pid),
                    filterLogbook(active, today, range, pid),
                )
            }
        }

        // 周回顾：三组与旧 collectWeeklyReview 一致（含 overlay 折叠后）。
        val expectedReview = collectWeeklyReview(active, today)
        val review = repo.weeklyReview(today)
        assertSameTasks("review overdue", review.overdue, expectedReview.overdue)
        assertSameTasks("review undated", review.undated, expectedReview.undated)
        assertSameTasks("review stalled", review.stalled, expectedReview.stalled)
        // 项目范围仍走旧口径。
        val projectScoped = repo.weeklyReview(today, projectId = 1L)
        assertSameTasks(
            "review project",
            projectScoped.overdue,
            collectWeeklyReview(
                repo.allActiveTasks.filter {
                    it.projectId == 1L
                },
                today,
            ).overdue,
        )
        assertTrue(REVIEW_STALL_DAYS == 7)

        // 提醒：到期/未来扫描与旧 flatMap 语义一致（含顺序）。
        val now = epochDayStartMillis(today) + 5 * 3_600_000L
        val legacyDuePairs =
            active
                .flatMap { task ->
                    if (task.done) return@flatMap emptyList()
                    task.reminders.filter { !it.notified && it.remindAt <= now }.map { task to it }
                }.sortedBy { it.second.remindAt }
        val legacyPendingPairs =
            active.flatMap { task ->
                if (task.done) return@flatMap emptyList()
                task.reminders.filter { !it.notified && it.remindAt > now }.map { task to it }
            }
        assertEquals(
            legacyDuePairs.map {
                it.first.id to it.second.id
            },
            repo.dueReminders(now).map { it.first.id to it.second.id },
            "dueReminders 顺序",
        )
        assertEquals(
            legacyPendingPairs.map {
                it.first.id to it.second.id
            },
            repo.pendingReminders(now).map { it.first.id to it.second.id },
            "pendingReminders 顺序",
        )
        assertEquals(legacyPendingPairs.map { it.second.remindAt }, repo.pendingReminders(now).map { it.second.remindAt })

        // 关联索引：与全表 filter 一致，增删后缓存失效。
        val a = active.firstOrNull { it.deletedAt == null } ?: error("no task")
        val b = active.lastOrNull { it.id != a.id && it.deletedAt == null } ?: error("no second task")
        repo.addRelation(a.id, b.id)
        assertTrue(repo.addRelation(a.id, b.id).not())
        val legacyRelations = repo.data.relations.filter { it.taskId == a.id && it.deletedAt == null }
        assertEquals(legacyRelations.map { it.id }, repo.relationsOf(a.id).map { it.id })
        assertEquals(legacyRelations.size, repo.relationCount(a.id))
        repo.deleteRelation(legacyRelations.first().id)
        assertEquals(
            repo.data.relations
                .filter { it.taskId == a.id && it.deletedAt == null }
                .map { it.id },
            repo.relationsOf(a.id).map { it.id },
        )
        assertEquals(repo.relationsOf(a.id).size, repo.relationCount(a.id))
        // 纯索引类直接对拍（含墓碑过滤与顺序）。
        val relations = repo.data.relations
        val index = RelationIndex(relations)
        for (taskId in listOf(a.id, b.id, 99999L)) {
            assertEquals(relations.filter { it.taskId == taskId && it.deletedAt == null }.map { it.id }, index.of(taskId).map { it.id })
            assertEquals(relations.count { it.taskId == taskId && it.deletedAt == null }, index.count(taskId))
        }
    }

    @Test
    fun searchHitCandidatesAndWriteReplacementPreserveSemantics() {
        val repo = repoWith()
        val active = repo.activeTasks

        // 稀有词命中走候选 id 路径：与全量桶序扫描结果（含子任务/描述）逐项一致。
        fun docMatches(
            task: Task,
            term: String,
        ): Boolean =
            task.title.contains(term, true) ||
                task.description?.contains(term, true) == true ||
                task.subtasks.any { it.title.contains(term, true) }
        val rareTerms = listOf("AlphaBeta", "任务 2", "描述 设计", "Alpha 任务 12", "Gamma 子项")
        for (term in rareTerms) {
            val baseline = active.filter { docMatches(it, term) }
            val result = repo.search(term)
            val expectedIds =
                baseline
                    .sortedWith(compareByDescending<Task> { it.updatedAt }.thenBy { active.indexOf(it) })
                    .take(20)
                    .map { it.id }
            assertEquals(expectedIds, result.tasks.map { it.id }, "搜索命中顺序 term=$term")
        }
        // 命中评论：评论计入 comments 段，任务段不因评论命中。
        val commentTask = active.first { it.deletedAt == null }
        repo.addComment(commentTask.id, "候选搜索评论 关键词 unique-comment-46")
        val commentResult = repo.search("unique-comment-46")
        assertEquals(listOf("候选搜索评论 关键词 unique-comment-46"), commentResult.comments.map { it.second.content })
        assertEquals(
            commentTask.id,
            commentResult.comments
                .first()
                .first.id,
        )
        assertTrue(commentResult.tasks.isEmpty())

        // 写入定位替换：评论/子任务/提醒/附件/批量/计划应用与旧 map 语义一致。
        val before = repo.task(commentTask.id) ?: error("missing")
        repo.addComment(commentTask.id, "  写入样本  ")
        val afterComment = repo.task(commentTask.id) ?: error("missing")
        assertEquals(before.comments.size + 1, afterComment.comments.size)
        assertEquals("写入样本", afterComment.comments.last().content)
        assertEquals(afterComment.updatedAt, afterComment.comments.last().createdAt)

        repo.addSubtask(commentTask.id, "写入子任务")
        val afterSub = repo.task(commentTask.id) ?: error("missing")
        assertTrue(afterSub.subtasks.any { it.title == "写入子任务" })
        val subId = afterSub.subtasks.first { it.title == "写入子任务" }.id
        repo.toggleSubtask(commentTask.id, subId)
        assertTrue(
            repo
                .task(commentTask.id)
                ?.subtasks
                ?.first { it.id == subId }
                ?.done == true,
        )
        repo.deleteSubtask(commentTask.id, subId)
        assertTrue(repo.task(commentTask.id)?.subtasks?.none { it.id == subId } == true)

        val at = epochDayStartMillis(today) + 3_600_000L
        repo.addReminder(commentTask.id, at)
        val rem = repo.task(commentTask.id)?.reminders?.firstOrNull { it.remindAt == at } ?: error("reminder missing")
        repo.updateReminder(commentTask.id, rem.id, at + 60_000L, isConstant = true, intervalMs = 300_000L)
        val updatedRem = repo.task(commentTask.id)?.reminders?.first { it.id == rem.id }
        assertEquals(at + 60_000L, updatedRem?.remindAt)
        assertEquals(true, updatedRem?.isConstant)
        repo.snoozeReminder(commentTask.id, rem.id, 10, baseMillis = at)
        assertEquals(
            at + 600_000L,
            repo
                .task(commentTask.id)
                ?.reminders
                ?.first { it.id == rem.id }
                ?.remindAt,
        )
        repo.setReminderConstant(commentTask.id, rem.id, false)
        assertEquals(
            false,
            repo
                .task(commentTask.id)
                ?.reminders
                ?.first { it.id == rem.id }
                ?.isConstant,
        )
        repo.markReminderNotified(commentTask.id, rem.id, now = at)
        assertEquals(
            true,
            repo
                .task(commentTask.id)
                ?.reminders
                ?.first { it.id == rem.id }
                ?.notified,
        )
        repo.deleteReminder(commentTask.id, rem.id)
        assertTrue(repo.task(commentTask.id)?.reminders?.none { it.id == rem.id } == true)

        val addedAttachment = repo.addAttachment(commentTask.id, "a.txt", "text/plain", "YQ==")
        assertTrue(addedAttachment)
        val attId =
            repo
                .task(commentTask.id)
                ?.attachments
                ?.lastOrNull { it.fileName == "a.txt" }
                ?.id ?: error("attachment missing")
        repo.deleteAttachment(commentTask.id, attId)
        assertTrue(repo.task(commentTask.id)?.attachments?.none { it.id == attId } == true)

        // 批量写与重排：只改目标任务，其余引用/内容保持不变；顺序与 position 重写正确。
        val ids = repo.activeTasks.take(5).map { it.id }
        val beforeUnrelated = repo.activeTasks.drop(5).map { it.id to it.updatedAt }
        repo.batchUpdate(ids) { it.copy(priority = 5) }
        for (id in ids) {
            assertEquals(5, repo.task(id)?.priority)
        }
        assertEquals(beforeUnrelated, repo.activeTasks.drop(5).map { it.id to it.updatedAt })
        val ordered =
            repo.activeTasks
                .take(4)
                .reversed()
                .map { it.id }
        repo.reorderTasks(ordered)
        for ((index, id) in ordered.withIndex()) {
            assertEquals(index, repo.task(id)?.position)
        }

        // 误改校验：任务不在表中时 transform 不应产生副作用。
        val compactRepo = repoWith(seedData(20))
        val beforeIds = compactRepo.tasks.map { it.id }
        compactRepo.batchUpdate(listOf(999_999L)) { it.copy(title = "不应出现") }
        compactRepo.reorderTasks(listOf(999_999L))
        assertEquals(beforeIds, compactRepo.tasks.map { it.id })
        assertTrue(compactRepo.tasks.none { it.title == "不应出现" })
    }

    @Test
    fun churnAfterOverlayFoldKeepsQueriesIdenticalToRebuild() {
        val repo = repoWith(seedData(120))
        repo.tasksDueBetween(today - 5, today + 5)
        repo.savedFilterTasks(TaskFilterConditions(favoriteOnly = true), today)
        churn(repo)
        // 继续推进到超过 overlay 上限，确认折叠重建后语义稳定。
        churn(repo)
        val fresh = repoFromSnapshot(repo)
        // 变更后快照与「初始数据 + 同序套用变化」结果间的权威口径是整个仓库数据；
        // 这里以 fresh 重建索引与 repo 增量索引对拍同一批查询。
        val queries =
            listOf(
                TaskListSpec(title = "全部", quickView = QuickView.OPEN),
                TaskListSpec(title = "今天", quickView = QuickView.TODAY),
                TaskListSpec(title = "收藏", quickView = QuickView.FAVORITE),
                TaskListSpec(title = "无日期", quickView = QuickView.NO_DATE),
            )
        val options = TaskListOptions(hideCompleted = true, keyword = "")
        for (spec in queries) {
            assertSameTasks("rebuild ${spec.title}", repo.taskList(spec, options), fresh.taskList(spec, options))
        }
        assertSameTasks(
            "rebuild saved",
            repo.savedFilterTasks(TaskFilterConditions(projectIds = setOf(1L, 2L), statuses = setOf(TaskStatus.DOING)), today),
            fresh.savedFilterTasks(TaskFilterConditions(projectIds = setOf(1L, 2L), statuses = setOf(TaskStatus.DOING)), today),
        )
        assertSameTasks("rebuild due", repo.tasksDueBetween(today - 4, today + 4), fresh.tasksDueBetween(today - 4, today + 4))
        assertSameTasks("rebuild logbook", repo.logbookTasks(today, 30, null), fresh.logbookTasks(today, 30, null))
        assertSameTasks("rebuild review overdue", repo.weeklyReview(today).overdue, fresh.weeklyReview(today).overdue)

        // 结构化搜索与过滤索引交叉验证（101 次分桶/query 语义保持）。
        val q = SearchQuery.parse("project:工作 tag:重要 is:open priority:>=2")
        assertSameTasks("searchQuery", repo.searchQuery(q, today).result.tasks, fresh.searchQuery(q, today).result.tasks)
        // 索引本身可重复构建且候选语义一致。
        val idx = TaskFilterIndex.build(repo.activeTasks)
        val direct = idx.conditionsCandidates(TaskFilterConditions(labelIds = setOf(5L), favoriteOnly = true), today)
        val full =
            repo.activeTasks.filter {
                TaskQuery.matchesConditions(it, TaskFilterConditions(labelIds = setOf(5L), favoriteOnly = true), today)
            }
        if (direct is SearchCandidates.Ids) {
            assertTrue(full.all { it.id in direct.ids }, "候选必须包含命中全集")
        }
        assertTrue(epochDayOfMillis(epochDayStartMillis(today)) == today)
    }
}
