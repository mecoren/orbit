package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.ReviewFormat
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
import kotlin.test.assertEquals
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
