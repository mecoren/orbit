package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.formatRelativeTime
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.ReviewFormat
import cn.wait.orbit.cmp.data.SyncLockedException
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.descendantProjectIds
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

private class Round27Storage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十七轮回归：Next-week 语义 / 项目回顾展示纯函数 / 项目子孙聚合 / 默认档位对齐 Flutter。 */
class Round27LogicTest {

    @Test
    fun nextMondayAlwaysMovesToUpcomingMonday() {
        // 2026-12-16 是周三 → 下周一 2026-12-21
        assertEquals(LocalDate(2026, 12, 21), LocalDate(2026, 12, 16).nextMonday())
        // 2026-12-21 是周一 → 取下一个周一 2026-12-28（不是今天）
        assertEquals(LocalDate(2026, 12, 28), LocalDate(2026, 12, 21).nextMonday())
        // 2026-12-20 是周日 → 次日周一 2026-12-21
        assertEquals(LocalDate(2026, 12, 21), LocalDate(2026, 12, 20).nextMonday())
    }

    @Test
    fun reviewFormatMatchesFlutterLabels() {
        assertEquals("每天", ReviewFormat.intervalLabel(1))
        assertEquals("每周", ReviewFormat.intervalLabel(7))
        assertEquals("每两周", ReviewFormat.intervalLabel(14))
        assertEquals("每月", ReviewFormat.intervalLabel(30))
        assertEquals("每 5 天", ReviewFormat.intervalLabel(5))
        assertEquals("关闭", ReviewFormat.intervalLabel(null))
        assertEquals("关闭", ReviewFormat.intervalLabel(0))

        assertEquals("今天到期", ReviewFormat.overdueLabel(0))
        assertEquals("已逾期 1 天", ReviewFormat.overdueLabel(1))
        assertEquals("已逾期 4 天", ReviewFormat.overdueLabel(4))
        assertEquals(0, ReviewFormat.overdueDays(7, null, 100))
        assertEquals(3, ReviewFormat.overdueDays(7, 90, 100))
        assertEquals(0, ReviewFormat.overdueDays(7, 95, 100))

        assertEquals("从未回顾", ReviewFormat.lastReviewedLabel(null, 100))
        assertEquals("今天回顾过", ReviewFormat.lastReviewedLabel(100, 100))
        assertEquals("昨天回顾过", ReviewFormat.lastReviewedLabel(99, 100))
        assertEquals("5 天前回顾", ReviewFormat.lastReviewedLabel(95, 100))
        assertEquals("2026/9/1 回顾", ReviewFormat.lastReviewedLabel(LocalDate(2026, 9, 1).epochDay(), LocalDate(2026, 12, 1).epochDay()))

        assertEquals(
            "每周 · 昨天回顾过 · 2 件未完成",
            ReviewFormat.rowMeta(7, LocalDate(2026, 12, 15).epochDay(), LocalDate(2026, 12, 16).epochDay(), 2),
        )
        assertEquals(
            "每周 · 从未回顾",
            ReviewFormat.rowMeta(7, null, LocalDate(2026, 12, 16).epochDay(), 0),
        )
    }

    @Test
    fun projectListAggregatesDescendantProjects() {
        val repo = OrbitRepository(Round27Storage())
        val parent = repo.createProject("父项目", "#3B82F6")
        val child = repo.createProject("子项目", "#F59E0B", parent)
        val grandChild = repo.createProject("孙项目", "#22C55E", child)
        val other = repo.createProject("其它项目", "#8B5CF6")
        repo.createTask(TaskDraft(title = "父任务", projectId = parent))
        repo.createTask(TaskDraft(title = "子任务", projectId = child))
        repo.createTask(TaskDraft(title = "孙任务", projectId = grandChild))
        repo.createTask(TaskDraft(title = "其它任务", projectId = other))

        val projects = repo.projects
        val scope = setOf(parent) + descendantProjectIds(projects, parent)
        assertEquals(setOf(parent, child, grandChild), scope)

        val filtered = TaskQuery.filter(
            repo.activeTasks,
            TaskListSpec(title = "父项目", projectId = parent),
            TaskListOptions(),
            scope,
        )
        assertEquals(setOf("父任务", "子任务", "孙任务"), filtered.map { it.title }.toSet())

        // 空 scope 兼容旧调用口径：仅等值匹配本项目
        val directOnly = TaskQuery.filter(
            repo.activeTasks,
            TaskListSpec(title = "父项目", projectId = parent),
            TaskListOptions(),
            emptySet(),
        )
        assertEquals(setOf("父任务"), directOnly.map { it.title }.toSet())
    }

    @Test
    fun defaultsMatchFlutterListSession() {
        val repo = OrbitRepository(Round27Storage())
        assertEquals(SortKey.MANUAL, repo.settings.sortKey, "默认排序档应为拖拽顺序（manual）")
        assertEquals("PROJECT", repo.settings.kanbanGroupBy, "默认看板分组应为首选项目（project）")
        assertEquals(SortKey.MANUAL, TaskListOptions().sortKey, "TaskListOptions 默认排序档应为 manual")
    }

    @Test
    fun moduleBackReturnsToPreviousOperationWithStackIntact() {
        val repo = OrbitRepository(Round27Storage())
        val state = cn.wait.orbit.cmp.navigation.OrbitAppState(repo)
        val taskId = repo.createTask(TaskDraft(title = "任务"))
        state.openTask(taskId)
        assertEquals(cn.wait.orbit.cmp.navigation.Screen.Detail(taskId), state.currentScreen)
        // 切到设置（模块首页）→ 栈底返回应回到今天模块且保留详情页栈
        state.selectModule(cn.wait.orbit.cmp.data.model.NavModule.SETTINGS)
        assertEquals(cn.wait.orbit.cmp.data.model.NavModule.SETTINGS, state.activeModule)
        assertTrue(state.hasModuleHistory)
        assertTrue(state.back())
        assertEquals(cn.wait.orbit.cmp.data.model.NavModule.TODAY, state.activeModule)
        assertEquals(cn.wait.orbit.cmp.navigation.Screen.Detail(taskId), state.currentScreen)
        // 栈内继续返回 → 回今天根；再返回无历史 → false 交系统退出
        assertTrue(state.back())
        assertEquals(cn.wait.orbit.cmp.navigation.Screen.Today, state.currentScreen)
        assertTrue(!state.back())
        assertTrue(!state.hasModuleHistory)
    }

    @Test
    fun relativeTimeMatchesFlutterBuckets() {
        val now = 1_800_000_000_000L
        assertEquals("刚刚", formatRelativeTime(now - 30_000L, now))
        assertEquals("5分钟前", formatRelativeTime(now - 5 * 60_000L, now))
        assertEquals("3小时前", formatRelativeTime(now - 3 * 3_600_000L, now))
        assertEquals("2天前", formatRelativeTime(now - 2 * 86_400_000L, now))
        assertTrue(formatRelativeTime(now - 9 * 86_400_000L, now).matches(Regex("\\d{4}-\\d{2}-\\d{2}")))
    }

    @Test
    fun taskActivityLogIsBoundedAt100() {
        val repo = OrbitRepository(Round27Storage())
        val id = repo.createTask(TaskDraft(title = "活动上限"))
        repeat(150) { repo.updateTask(id, "编辑 $it") { task -> task } }
        val task = repo.task(id)!!
        assertEquals(100, task.activities.size)
        assertEquals("编辑 149", task.activities.last().detail)
    }

    @Test
    fun projectReviewIntervalSemanticsMatchCore() {
        val repo = OrbitRepository(Round27Storage())
        val today = todayLocal().epochDay()
        val id = repo.createProject("回顾项目", "#3B82F6")
        repo.setProjectReviewInterval(id, 7)
        val enabled = repo.projects.first { it.id == id }
        assertEquals(today, enabled.reviewLastAt, "首次开启从今天起算")
        assertEquals(null, enabled.reviewSnoozeUntil)
        assertTrue(repo.projectsDueForReview().none { it.id == id }, "刚开启不应立即到期")

        // 暂缓只往后推：到期取 max(周期到期, 暂缓日)
        repo.updateProject(id) { it.copy(reviewLastAt = today - 8, reviewSnoozeUntil = today + 7) }
        assertTrue(repo.projectsDueForReview().none { it.id == id })
        assertEquals(0, ReviewFormat.overdueDays(7, today - 8, today, today))
        repo.updateProject(id) { it.copy(reviewSnoozeUntil = today) }
        assertTrue(repo.projectsDueForReview().any { it.id == id })

        // 关闭清暂缓并保留上次回顾
        repo.updateProject(id) { it.copy(reviewSnoozeUntil = today + 3) }
        repo.setProjectReviewInterval(id, null)
        val closed = repo.projects.first { it.id == id }
        assertEquals(null, closed.reviewIntervalDays)
        assertEquals(null, closed.reviewSnoozeUntil)
        assertTrue(repo.projectsDueForReview().none { it.id == id })
    }

    @Test
    fun promoteSubtaskInheritsContextAndCarriesSubtree() {
        val repo = OrbitRepository(Round27Storage())
        val today = todayLocal().epochDay()
        val project = repo.createProject("项目", "#3B82F6")
        val parentId = repo.createTask(
            TaskDraft(
                title = "父任务",
                projectId = project,
                priority = 4,
                dueDate = today + 2,
                dueTime = 600,
                favorite = true,
            ),
        )
        repo.addSubtask(parentId, "子任务")
        val sub = repo.task(parentId)!!.subtasks.first()
        repo.addSubtask(parentId, "孙任务", parentId = sub.id)
        val grand = repo.task(parentId)!!.subtasks.first { it.title == "孙任务" }
        repo.addSubtask(parentId, "曾孙任务", parentId = grand.id)
        repo.addSubtask(parentId, "另一个")
        val promotedId = repo.promoteSubtask(parentId, sub.id)!!
        val promoted = repo.task(promotedId)!!
        assertEquals(4, promoted.priority)
        assertEquals(project, promoted.projectId)
        assertEquals(today + 2, promoted.dueDate)
        assertEquals(600, promoted.dueTime)
        assertTrue(promoted.favorite)
        assertEquals(setOf("孙任务", "曾孙任务"), promoted.subtasks.map { it.title }.toSet())
        assertEquals(null, promoted.subtasks.first { it.title == "孙任务" }.parentId)
        assertEquals(
            promoted.subtasks.first { it.title == "孙任务" }.id,
            promoted.subtasks.first { it.title == "曾孙任务" }.parentId,
        )
        val parentAfter = repo.task(parentId)!!
        assertEquals(listOf("另一个"), parentAfter.subtasks.map { it.title })
        assertEquals(0, parentAfter.percentDone)
    }

    @Test
    fun syncKeyCacheFollowsUnlockLockAndRollback() {
        val repo = OrbitRepository(Round27Storage())
        repo.setSyncPassword("secret-123")
        val first = repo.requireSyncKey()
        val oldMeta = repo.settings.syncCrypto
        repo.lockSyncPassword()
        assertFailsWith<SyncLockedException> { repo.requireSyncKey() }
        assertTrue(repo.unlockSyncPassword("secret-123"))
        assertContentEquals(first, repo.requireSyncKey())
        repo.changeSyncPassword("secret-123", "secret-456")
        assertTrue(!first.contentEquals(repo.requireSyncKey()))
        repo.restoreSyncCrypto(oldMeta, "secret-123")
        assertEquals(oldMeta, repo.settings.syncCrypto)
        assertContentEquals(first, repo.requireSyncKey())
    }

    @Test
    fun quadrantColorsMatchFlutterAccents() {
        val q = listOf("URGENT_IMPORTANT", "IMPORTANT_NOT_URGENT", "URGENT_NOT_IMPORTANT", "NEITHER")
        val accents = cn.wait.orbit.cmp.data.EisenhowerQuadrant.entries.associate { it.name to it.accentHex }
        assertEquals("#F44336", accents["URGENT_IMPORTANT"])
        assertEquals("#F59E0B", accents["IMPORTANT_NOT_URGENT"])
        assertEquals("#3B82F6", accents["URGENT_NOT_IMPORTANT"])
        assertEquals("#22C55E", accents["NEITHER"])
        assertEquals(q.sorted(), accents.keys.sorted())
        assertTrue(Task(1, "u", "t", createdAt = 0, updatedAt = 0).let { true })
    }
}
