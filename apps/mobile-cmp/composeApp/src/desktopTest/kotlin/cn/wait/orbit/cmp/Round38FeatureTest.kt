package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.TableSortColumn
import cn.wait.orbit.cmp.data.TableSortState
import cn.wait.orbit.cmp.data.filterLogbook
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.nextTableSort
import cn.wait.orbit.cmp.data.parseTableSort
import cn.wait.orbit.cmp.data.sortTableTasks
import cn.wait.orbit.cmp.data.summarizeLogbook
import cn.wait.orbit.cmp.ui.screens.BoardDropAction
import cn.wait.orbit.cmp.ui.screens.BoardGroupBy
import cn.wait.orbit.cmp.ui.screens.resolveBoardDrop
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class FeatureMemStorage(
    data: OrbitData,
) : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), data)

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十八轮功能覆盖：Logbook 纯逻辑/入口恢复、看板跨列解析/拖拽把手、表格排序/持久化。 */
@OptIn(ExperimentalTestApi::class)
class Round38FeatureTest {
    private fun task(
        id: Long,
        title: String,
        done: Boolean = false,
        doneAt: Int? = null,
        projectId: Long? = null,
        dueDate: Int? = null,
        dueTime: Int? = null,
        durationMinutes: Int? = null,
        labelIds: List<Long> = emptyList(),
        deletedAt: Int? = null,
    ) = Task(
        id = id,
        uuid = "feature-$id",
        title = title,
        projectId = projectId,
        status = if (done) TaskStatus.DONE else TaskStatus.PENDING,
        doneAt = doneAt,
        dueDate = dueDate,
        dueTime = dueTime,
        durationMinutes = durationMinutes,
        labelIds = labelIds,
        createdAt = 50 + id.toInt(),
        updatedAt = 100,
        deletedAt = deletedAt,
    )

    @Test
    fun logbookFilterAndSummaryFollowCompletionDayAndProject() {
        val tasks =
            listOf(
                task(1, "今日完成", done = true, doneAt = 100, projectId = 1),
                task(2, "近七天内完成", done = true, doneAt = 95, projectId = 2),
                task(3, "很早以前", done = true, doneAt = 80, projectId = 1),
                task(4, "其它项目今日", done = true, doneAt = 100, projectId = 2),
                task(5, "待办", done = false),
                task(6, "回收站已完成", done = true, doneAt = 100, projectId = 1, deletedAt = 99),
            )
        val recent = filterLogbook(tasks, todayDay = 100, rangeDays = 7)
        assertEquals(setOf(1L, 2L, 4L), recent.map { it.id }.toSet())
        assertEquals(setOf(1L), filterLogbook(recent, todayDay = 100, projectId = 1).map { it.id }.toSet())
        assertEquals(setOf(1L, 2L, 4L), filterLogbook(recent, todayDay = 100, rangeDays = 7, projectId = null).map { it.id }.toSet())
        assertEquals(emptyList(), filterLogbook(recent, todayDay = 100, rangeDays = 30, projectId = 99))

        val all = filterLogbook(tasks, todayDay = 100)
        val summary = summarizeLogbook(all)
        assertEquals(4, summary.total)
        assertEquals(3, summary.activeDays)
        assertEquals(100, summary.latestDay)
    }

    @Test
    fun boardDropResolvesAllFiveGroupModes() {
        val today = 100
        val base = task(1, "看板卡", projectId = 1, labelIds = listOf(5, 9, 12), dueDate = 100)
        assertEquals(BoardDropAction.SetProject(2), resolveBoardDrop(BoardGroupBy.PROJECT, base, "p1", "p2", today))
        assertEquals(BoardDropAction.SetProject(null), resolveBoardDrop(BoardGroupBy.PROJECT, base, "p1", "none", today))
        assertNull(resolveBoardDrop(BoardGroupBy.PROJECT, base, "p1", "p1", today))

        assertEquals(
            BoardDropAction.SetStatus(TaskStatus.DOING),
            resolveBoardDrop(BoardGroupBy.STATUS, base, "PENDING", "DOING", today),
        )
        assertEquals(
            BoardDropAction.SetStatus(TaskStatus.DONE),
            resolveBoardDrop(BoardGroupBy.STATUS, base, "PENDING", "DONE", today),
        )
        assertNull(resolveBoardDrop(BoardGroupBy.STATUS, base, "PENDING", "PENDING", today))

        assertEquals(
            BoardDropAction.SetPriority(3),
            resolveBoardDrop(BoardGroupBy.PRIORITY, base, "pri:0", "pri:3", today),
        )
        assertNull(resolveBoardDrop(BoardGroupBy.PRIORITY, base, "pri:0", "pri:0", today))

        // 标签跨列 = 换主标签：移除源最小 id（5），保留其余（9/12），挂目标 7。
        assertEquals(
            BoardDropAction.SetLabels(listOf(9, 12, 7)),
            resolveBoardDrop(BoardGroupBy.LABEL, base, "lbl:5", "lbl:7", today),
        )
        assertEquals(
            BoardDropAction.SetLabels(listOf(9, 12)),
            resolveBoardDrop(BoardGroupBy.LABEL, base, "lbl:5", "lbl:none", today),
        )
        // 拖到已是次标签的列：移除主标签后去重，不重复挂载。
        assertEquals(
            BoardDropAction.SetLabels(listOf(9, 12)),
            resolveBoardDrop(BoardGroupBy.LABEL, base, "lbl:5", "lbl:9", today),
        )
        assertNull(resolveBoardDrop(BoardGroupBy.LABEL, base, "lbl:5", "lbl:5", today))

        assertEquals(
            BoardDropAction.SetDue(99, 18 * 60),
            resolveBoardDrop(BoardGroupBy.DUE, base, "due:today", "due:overdue", today),
        )
        assertEquals(
            BoardDropAction.SetDue(103, 18 * 60),
            resolveBoardDrop(BoardGroupBy.DUE, base, "due:today", "due:week", today),
        )
        assertEquals(
            BoardDropAction.SetDue(114, 18 * 60),
            resolveBoardDrop(BoardGroupBy.DUE, base, "due:today", "due:later", today),
        )
        assertEquals(
            BoardDropAction.SetDue(null, null),
            resolveBoardDrop(BoardGroupBy.DUE, base, "due:today", "due:none", today),
        )
        assertNull(resolveBoardDrop(BoardGroupBy.DUE, base, "due:today", "due:today", today))
    }

    @Test
    fun tableSortCoversAllColumnsNullSinkAndPersistenceState() {
        val tasks =
            listOf(
                task(1, "bravo", projectId = 2, dueDate = 102, dueTime = 600, durationMinutes = 30, labelIds = listOf(2)),
                task(2, "alpha", projectId = 1, dueDate = null, durationMinutes = null, labelIds = emptyList()),
                task(3, "charlie", projectId = null, dueDate = 101, durationMinutes = 90, labelIds = listOf(1)),
            )
        val projectTitle: (Task) -> String? = { t -> mapOf(1L to "Beta", 2L to "Alpha")[t.projectId] }
        val labelText: (Task) -> String? = { t -> if (t.id == 2L) null else "lbl-${t.labelIds.firstOrNull()}" }

        assertEquals(
            listOf("alpha", "bravo", "charlie"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.TITLE, SortDirection.ASC), projectTitle, labelText).map { it.title },
        )
        assertEquals(
            listOf("charlie", "bravo", "alpha"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.TITLE, SortDirection.DESC), projectTitle, labelText).map { it.title },
        )
        // 项目：Alpha(bravo) < Beta(alpha)，无项目 charlie 沉底。
        assertEquals(
            listOf("bravo", "alpha", "charlie"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.PROJECT, SortDirection.ASC), projectTitle, labelText).map { it.title },
        )
        // 截止：101 < 102，无截止沉底。
        assertEquals(
            listOf("charlie", "bravo", "alpha"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.DUE, SortDirection.ASC), projectTitle, labelText).map { it.title },
        )
        // 时长：30 < 90，无时长沉底。
        assertEquals(
            listOf("bravo", "charlie", "alpha"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.DURATION, SortDirection.ASC), projectTitle, labelText).map { it.title },
        )
        // 标签：lbl-1(charlie) < lbl-2(bravo)，无标签沉底。
        assertEquals(
            listOf("charlie", "bravo", "alpha"),
            sortTableTasks(tasks, TableSortState(TableSortColumn.LABELS, SortDirection.ASC), projectTitle, labelText).map { it.title },
        )

        val parsed = parseTableSort("TITLE", "DESC")
        assertEquals(TableSortColumn.TITLE, parsed.column)
        assertEquals(SortDirection.DESC, parsed.direction)
        val toggled = nextTableSort(parsed, TableSortColumn.TITLE)
        assertEquals(SortDirection.ASC, toggled.direction)
        val switched = nextTableSort(toggled, TableSortColumn.DUE)
        assertEquals(TableSortColumn.DUE, switched.column)
        assertEquals(SortDirection.ASC, switched.direction)
        assertNull(parseTableSort("", "ASC").column)
    }

    @Test
    fun logbookEntryRestoresCompletedTaskWithUndo() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo =
                OrbitRepository(
                    FeatureMemStorage(
                        OrbitData(
                            tasks =
                                listOf(
                                    task(1, "历史已完成", done = true, doneAt = 100),
                                    task(2, "还在待办"),
                                ),
                            nextId = 10,
                        ),
                    ),
                )
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("更多").performClick()
            waitForIdle()
            onNodeWithText("完成历史").performClick()
            waitForIdle()

            onNodeWithText("完成历史").assertExists()
            onNodeWithText("历史已完成").assertExists()
            onNodeWithContentDescription("恢复为待办").performClick()
            waitForIdle()
            assertTrue(!repo.task(1)!!.done, "Logbook 恢复应把任务改回待办")
        }

    @Test
    fun tableHeaderClickPersistsSortKeyAndDirection() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val today = todayLocal().epochDay()
            val repo =
                OrbitRepository(
                    FeatureMemStorage(
                        OrbitData(
                            tasks =
                                listOf(
                                    task(1, "乙任务", dueDate = today),
                                    task(2, "甲任务", dueDate = today),
                                ),
                            settings = AppSettings(taskViewMode = "TABLE"),
                            nextId = 10,
                        ),
                    ),
                )
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("按标题排序").performClick()
            waitForIdle()
            assertEquals("TITLE", repo.settings.tableSortKey)
            assertEquals("ASC", repo.settings.tableSortDir)
            onNodeWithContentDescription("按标题排序").performClick()
            waitForIdle()
            assertEquals("DESC", repo.settings.tableSortDir)
        }

    @Test
    fun boardShowsDragHandleForCrossColumnDrag() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val today = todayLocal().epochDay()
            val repo =
                OrbitRepository(
                    FeatureMemStorage(
                        OrbitData(
                            tasks = listOf(task(1, "看板可拖任务", dueDate = today)),
                            settings = AppSettings(taskViewMode = "BOARD", kanbanGroupBy = "STATUS"),
                            nextId = 10,
                        ),
                    ),
                )
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("拖拽卡片").assertExists()
            onNodeWithText("看板可拖任务").assertExists()
        }
}
