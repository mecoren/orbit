package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.ActivityFormat
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class Round34Storage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十四轮：列表/分组/保存筛选器/活动文案/截止日期语义对齐 Flutter。 */
class Round34LogicTest {

    private fun task(
        id: Long,
        title: String,
        description: String? = null,
        dueDate: Int? = null,
        dueTime: Int? = null,
        position: Int = 0,
        createdAt: Int = 1,
        done: Boolean = false,
        doneAt: Int? = null,
    ) = Task(
        id = id,
        uuid = "t-$id",
        title = title,
        description = description,
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        doneAt = doneAt,
        dueDate = dueDate,
        dueTime = dueTime,
        position = position,
        createdAt = createdAt,
        updatedAt = createdAt,
    )

    @Test
    fun listKeywordMatchesTitleAndDescription() {
        val tasks = listOf(
            task(1, "普通任务", description = "描述里有关键字"),
            task(2, "关键字标题"),
            task(3, "无关任务", description = "别的内容"),
        )
        val spec = TaskListSpec(title = "全部", quickView = QuickView.ALL)
        val options = TaskListOptions(hideCompleted = true, keyword = "关键字")
        assertEquals(setOf(1L, 2L), TaskQuery.filter(tasks, spec, options, emptySet()).map { it.id }.toSet())
    }

    @Test
    fun titleSortUsesDartCodeUnitOrder() {
        val tasks = listOf(task(1, "apple"), task(2, "Banana"))
        val spec = TaskListSpec(title = "全部", quickView = QuickView.ALL)
        val options =
            TaskListOptions(
                hideCompleted = true,
                sortKey = SortKey.TITLE,
                sortDirection = SortDirection.ASC,
            )
        assertEquals(listOf(2L, 1L), TaskQuery.filter(tasks, spec, options, emptySet()).map { it.id })
    }

    @Test
    fun plannedGroupOrdersSameDayByDueTimeBeforePosition() {
        val today = todayLocal().epochDay()
        val late = task(1, "晚", dueDate = today, dueTime = 18 * 60, position = 0)
        val early = task(2, "早", dueDate = today, dueTime = 9 * 60, position = 1)
        val group = TaskGrouping.groupPlanned(listOf(late, early), today).first()
        assertEquals("今天", group.title)
        assertEquals(listOf(early.id, late.id), group.tasks.map { it.id })
    }

    @Test
    fun savedFilterTimestampBoundsUseLocalDayStartMillis() {
        val from = epochDayStartMillis(101) + 10 * 3_600_000L
        val dueFrom = TaskFilterConditions(dueFromMs = from)
        assertFalse(TaskQuery.matchesConditions(task(1, "t", dueDate = 101), dueFrom))
        assertTrue(TaskQuery.matchesConditions(task(2, "t", dueDate = 102), dueFrom))

        val until = epochDayStartMillis(102) + 10 * 3_600_000L
        val dueUntil = TaskFilterConditions(dueUntilMs = until)
        assertTrue(TaskQuery.matchesConditions(task(3, "t", dueDate = 102), dueUntil))
        assertFalse(TaskQuery.matchesConditions(task(4, "t", dueDate = 103), dueUntil))

        val createdFrom = TaskFilterConditions(createdFromMs = epochDayStartMillis(50) + 10 * 3_600_000L)
        assertFalse(TaskQuery.matchesConditions(task(5, "t", createdAt = 50), createdFrom))
        assertTrue(TaskQuery.matchesConditions(task(6, "t", createdAt = 51), createdFrom))
    }

    @Test
    fun activityFormatFallsBackWithoutLeakingRawDetail() {
        assertEquals("unknown_action", ActivityFormat.describe("unknown_action", "raw"))
        assertEquals("更新", ActivityFormat.describe("update", "not-json"))
        assertEquals("编辑了任务", ActivityFormat.describe("edit", "编辑了任务"))
    }

    @Test
    fun reselectingActiveModulePopsToRoot() {
        val state = OrbitAppState(OrbitRepository(Round34Storage()))
        state.selectModule(NavModule.SIDEBAR)
        state.navigate(Screen.TaskList(TaskListSpec(title = "项目", projectId = 1L)))
        assertTrue(state.canGoBack)
        state.selectModule(NavModule.SIDEBAR)
        assertEquals(Screen.Sidebar, state.currentScreen)
        assertFalse(state.canGoBack)
    }

    @Test
    fun dueDateTextMatchesFlutterRelativeAndSkipsMidnightClock() {
        val today = LocalDate(2026, 12, 13)
        val day = today.epochDay()
        assertEquals("昨天", dueDateText(day - 1, null, today))
        assertEquals("明天", dueDateText(day + 1, null, today))
        assertEquals("12月15日", dueDateText(day + 2, null, today))
        assertEquals("今天", dueDateText(day, 0, today))
        assertEquals("今天 18:00", dueDateText(day, 18 * 60, today))
    }
}
