package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.daysInMonth
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.firstDayOffsetOfMonth
import cn.wait.orbit.cmp.core.time.relativeText
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.data.EisenhowerQuadrant
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.StatsCalc
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.groupEisenhower
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class MemoryStorage(initial: String? = null) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

private fun emptyRepo(): OrbitRepository {
    val json = Json.encodeToString(OrbitData.serializer(), OrbitData())
    return OrbitRepository(MemoryStorage(json))
}

private fun task(
    id: Long,
    title: String,
    dueDate: Int? = null,
    done: Boolean = false,
    projectId: Long? = null,
    priority: Int = 0,
    labels: List<Long> = emptyList(),
): Task = Task(
    id = id,
    uuid = "t-$id",
    title = title,
    projectId = projectId,
    priority = priority,
    status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
    doneAt = if (done) LocalDate(2026, 12, 13).epochDay() else null,
    dueDate = dueDate,
    labelIds = labels,
    createdAt = 1,
    updatedAt = 1,
)

class DateLogicTest {
    private val today = LocalDate(2026, 12, 13)

    @Test
    fun monthGeometry() {
        assertEquals(31, daysInMonth(2026, 12))
        assertEquals(28, daysInMonth(2026, 2))
        assertEquals(1, firstDayOffsetOfMonth(2026, 12)) // 2026-12-01 是周二
    }

    @Test
    fun relativeAndWeekdayText() {
        assertEquals("今天", today.relativeText(today))
        assertEquals("明天", LocalDate(2026, 12, 14).relativeText(today))
        assertEquals("昨天", LocalDate(2026, 12, 12).relativeText(today))
        assertEquals("周日", today.weekdayText())
        assertEquals("12月20日", LocalDate(2026, 12, 20).relativeText(today))
        assertEquals("2027年1月3日", LocalDate(2027, 1, 3).relativeText(today))
    }

    @Test
    fun dueTextKeepsAbsoluteDateWhenOverdue() {
        val overdueDay = today.epochDay() - 2
        assertEquals("12月11日", dueDateText(overdueDay, null, today))
        assertEquals("今天 18:00", dueDateText(today.epochDay(), 18 * 60, today))
        assertEquals("明天", dueDateText(today.epochDay() + 1, null, today))
        assertNull(dueDateText(null, null, today))
    }
}

class QuickParseTest {
    private val today = LocalDate(2026, 12, 13)
    private val projects = listOf(Project(1, "u1", "工作", hexColor = "#3B82F6"))
    private val labels = listOf(Label(2, "重要", "#EF4444"))

    @Test
    fun parsesRelativeDateAndTitle() {
        val parsed = QuickParse.parse("明天写周报", today, projects, labels)
        assertEquals("写周报", parsed.title)
        assertEquals(today.epochDay() + 1, parsed.dueDate)
    }

    @Test
    fun parsesTimePriorityProjectAndLabel() {
        val parsed = QuickParse.parse("今天 15:00 !3 #工作 @重要 开周会", today, projects, labels)
        assertEquals("开周会", parsed.title)
        assertEquals(today.epochDay(), parsed.dueDate)
        assertEquals(15 * 60, parsed.dueTime)
        assertEquals(3, parsed.priority)
        assertEquals(1L, parsed.projectId)
        assertEquals(listOf(2L), parsed.labelIds)
    }

    @Test
    fun parsesNextWeekAsNextMonday() {
        val parsed = QuickParse.parse("下周一 提交报告", today, projects, labels)
        assertEquals(LocalDate(2026, 12, 14).epochDay(), parsed.dueDate)
        assertEquals("提交报告", parsed.title)
    }

    @Test
    fun parsesRepeatAndAbsoluteDate() {
        val parsed = QuickParse.parse("3月1日 每周 检查账单", today, projects, labels)
        assertEquals(LocalDate(2027, 3, 1).epochDay(), parsed.dueDate)
        assertEquals(7, parsed.repeatDays)
        assertEquals("检查账单", parsed.title)
    }

    @Test
    fun tokenOnlyLeavesBlankTitle() {
        // 对齐 Flutter：纯触发词剥离后标题为空，由调用方拒绝创建或回退原文。
        assertEquals("", QuickParse.parse("明天", today, projects, labels).title)
    }

    @Test
    fun timeOnlyImpliesToday() {
        val parsed = QuickParse.parse("18:30 下班", today, projects, labels)
        assertEquals(today.epochDay(), parsed.dueDate)
        assertEquals(18 * 60 + 30, parsed.dueTime)
    }
}

class TaskQueryTest {
    // 视图分组依赖真实「今天」，固定日期会在跨天后假红。
    private val today = todayLocal().epochDay()
    private val tasks = listOf(
        task(1, "逾期", dueDate = today - 1, priority = 4),
        task(2, "今天高", dueDate = today, priority = 3),
        task(3, "今天低", dueDate = today, priority = 1),
        task(4, "未来", dueDate = today + 10),
        task(5, "无日期"),
        task(6, "已完成", dueDate = today, done = true),
        task(7, "项目 A", dueDate = today, projectId = 9),
    )

    @Test
    fun todayViewIncludesOverdueAndExcludesDone() {
        val spec = TaskListSpec(title = "今天", quickView = QuickView.TODAY)
        val result = TaskQuery.filter(tasks, spec, TaskListOptions(hideCompleted = true), setOf(9))
        assertEquals(setOf(1L, 2L, 3L, 7L), result.map { it.id }.toSet())
        val (overdue, current) = TaskQuery.splitToday(result)
        assertEquals(listOf(1L), overdue.map { it.id })
        assertEquals(3, current.size)
    }

    @Test
    fun projectAndUngroupedFilters() {
        val projectSpec = TaskListSpec(title = "A", projectId = 9)
        assertEquals(listOf(7L), TaskQuery.filter(tasks, projectSpec, TaskListOptions(), setOf(9)).map { it.id })
        val ungrouped = TaskListSpec(title = "未分组", ungrouped = true)
        val ids = TaskQuery.filter(tasks, ungrouped, TaskListOptions(), setOf(9)).map { it.id }
        assertTrue(7L !in ids)
    }

    @Test
    fun prioritySortAndFilter() {
        val spec = TaskListSpec(title = "全部", quickView = QuickView.OPEN)
        val options = TaskListOptions(hideCompleted = true, sortKey = SortKey.PRIORITY, priorityFilter = setOf(3, 4, 5))
        val result = TaskQuery.filter(tasks, spec, options, emptySet())
        assertEquals(listOf(1L, 2L), result.map { it.id })
    }

    @Test
    fun countsAlignWithViews() {
        assertEquals(1, TaskQuery.countFor(QuickView.DONE, tasks))
        assertEquals(1, TaskQuery.countFor(QuickView.NO_DATE, tasks))
        // 计划内含逾期/今天（全部有截止的未完成：#1 #2 #3 #4 #7），与列表匹配一致。
        assertEquals(5, TaskQuery.countFor(QuickView.UPCOMING, tasks))
    }

    @Test
    fun groupingBuckets() {
        val groups = TaskGrouping.group(tasks.filter { !it.done })
        assertEquals(listOf("逾期", "今天", "以后", "无日期"), groups.map { it.title })
        assertEquals(1, groups.first().tasks.size)
    }

    @Test
    fun eisenhowerAxis() {
        val grouped = groupEisenhower(tasks)
        assertTrue(grouped.getValue(EisenhowerQuadrant.URGENT_IMPORTANT).any { it.id == 1L })
        assertTrue(grouped.getValue(EisenhowerQuadrant.URGENT_IMPORTANT).any { it.id == 2L })
        assertTrue(grouped.getValue(EisenhowerQuadrant.URGENT_NOT_IMPORTANT).any { it.id == 3L })
        assertTrue(grouped.getValue(EisenhowerQuadrant.NEITHER).none { it.done })
    }

    @Test
    fun priorityPaletteMatchesFlutter() {
        assertEquals("#D1D5DB", Priority.color(0))
        assertEquals("#DC2626", Priority.color(5))
        assertEquals("立即处理", Priority.label(5))
        assertNull(Priority.ringColor(0))
    }
}

class StatsCalcTest {
    private val today = LocalDate(2026, 12, 13)
    private val tasks = listOf(
        task(1, "a", done = true),
        task(2, "b", done = true),
        task(3, "c", dueDate = today.epochDay()),
    ).mapIndexed { index, t ->
        if (t.done) t.copy(doneAt = today.epochDay() - (if (index == 0) 0 else 1)) else t
    }

    @Test
    fun overviewAndStreak() {
        val stats = StatsCalc.aggregate(tasks, emptyList(), 2026, today)
        assertEquals(3, stats.total)
        assertEquals(2, stats.done)
        assertEquals(1, stats.pending)
        assertEquals(2, stats.streak)
        assertEquals(2, stats.doneLast7)
        assertEquals(2, stats.heatmap.values.sum())
        assertEquals(66, stats.completionRate)
    }

    @Test
    fun heatmapOnlyContainsSelectedYear() {
        val stats = StatsCalc.aggregate(tasks, emptyList(), 2025, today)
        assertEquals(0, stats.heatmap.values.sum())
    }
}

class RepositoryTest {
    @Test
    fun createToggleUndoAndTrash() {
        val repo = emptyRepo()
        val before = repo.data
        val id = repo.createTask(TaskDraft(title = "买牛奶", priority = 2))
        assertEquals(1, repo.activeTasks.size)
        val result = assertNotNull(repo.toggleDone(id))
        assertTrue(result.nowDone)
        assertEquals(TaskStatus.DONE, repo.task(id)!!.status)
        repo.restore(before)
        assertNull(repo.task(id))
        val id2 = repo.createTask(TaskDraft(title = "买牛奶"))
        repo.softDelete(id2)
        assertEquals(1, repo.trashTasks.size)
        repo.restoreTask(id2)
        assertEquals(1, repo.activeTasks.size)
        repo.purgeTask(id2)
        assertNull(repo.task(id2))
    }

    @Test
    fun repeatTaskSpawnsNextInstance() {
        val repo = emptyRepo()
        val today = todayLocal().epochDay() // 用当前本地日，避免固定日期成逾期任务被引擎快进
        val id = repo.createTask(TaskDraft(title = "写周报", dueDate = today))
        repo.setRepeat(id, 7)
        val result = assertNotNull(repo.toggleDone(id))
        val spawned = assertNotNull(result.spawned)
        assertEquals(today + 7, spawned.dueDate)
        assertFalse(spawned.done)
        assertEquals(2, repo.activeTasks.size)
        assertTrue(repo.activeTasks.any { it.id == spawned.id })
    }

    @Test
    fun projectDeletionProtectedByOpenTasks() {
        val repo = emptyRepo()
        val projectId = repo.createProject("工作", "#3B82F6")
        val taskId = repo.createTask(TaskDraft(title = "任务", projectId = projectId))
        assertFalse(repo.deleteProject(projectId))
        repo.toggleDone(taskId)
        assertTrue(repo.deleteProject(projectId))
        // 对齐 core：删项目不级联/不清任务归属，只留项目墓碑。
        assertEquals(projectId, repo.task(taskId)!!.projectId)
        assertTrue(repo.projects.isEmpty())
    }

    @Test
    fun labelDeletionKeepsTombstoneAndTaskRefs() {
        val repo = emptyRepo()
        val labelId = repo.createLabel("重要", "#EF4444")
        val taskId = repo.createTask(TaskDraft(title = "任务", labelIds = listOf(labelId)))
        assertEquals(listOf(labelId), repo.task(taskId)!!.labelIds)
        repo.deleteLabel(labelId)
        // 对齐 core：标签只软删，不摘任务关联；读路径过滤已删标签。
        assertTrue(repo.labels.isEmpty())
        assertEquals(listOf(labelId), repo.task(taskId)!!.labelIds)
    }

    @Test
    fun subtaskProgressAndComments() {
        val repo = emptyRepo()
        val id = repo.createTask(TaskDraft(title = "父任务"))
        repo.addSubtask(id, "子 1")
        repo.addSubtask(id, "子 2")
        val subId = repo.task(id)!!.subtasks.first().id
        repo.toggleSubtask(id, subId)
        assertEquals(50, repo.task(id)!!.percentDone)
        repo.addComment(id, "备注")
        assertEquals(1, repo.task(id)!!.comments.size)
        repo.deleteSubtask(id, subId)
        assertEquals(1, repo.task(id)!!.subtasks.size)
        // 对齐 core：删除子任务不重算 percent_done（下次勾选时修正）。
        assertEquals(50, repo.task(id)!!.percentDone)
    }

    @Test
    fun persistenceRoundTrip() {
        val storage = MemoryStorage(Json.encodeToString(OrbitData.serializer(), OrbitData()))
        val repo = OrbitRepository(storage)
        val id = repo.createTask(TaskDraft(title = "持久化"))
        val restored = OrbitRepository(storage)
        assertEquals("持久化", restored.task(id)!!.title)
    }

    @Test
    fun searchCoversTasksProjectsAndComments() {
        val repo = emptyRepo()
        val projectId = repo.createProject("工作台", "#3B82F6")
        val id = repo.createTask(TaskDraft(title = "写方案", projectId = projectId))
        repo.addComment(id, "方案里补充图表")
        val result = repo.search("方案")
        assertEquals(1, result.tasks.size)
        assertEquals(1, result.comments.size)
        assertTrue(repo.search("工作").projects.isNotEmpty())
    }

    @Test
    fun seedDataIsDeterministicAndHasAllSegments() {
        val data = cn.wait.orbit.cmp.data.SeedData.build()
        assertTrue(data.tasks.size > 100)
        assertTrue(data.projects.size >= 4)
        assertTrue(data.labels.size >= 4)
        // 种子数据按 todayLocal() 生成；断言基准必须同为当天，写死日期会随日历翻篇假红。
        val today = todayLocal().epochDay()
        assertTrue(data.tasks.any { it.dueDate == today })
        assertTrue(data.tasks.any { it.dueDate != null && it.dueDate < today })
        assertTrue(data.tasks.any { it.dueDate != null && it.dueDate > today })
    }
}
