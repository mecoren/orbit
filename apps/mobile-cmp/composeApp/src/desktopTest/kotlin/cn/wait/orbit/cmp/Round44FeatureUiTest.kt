package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class FeatureUiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十四轮功能覆盖 UI：搜索行内动作、批量复制与命令面板直达/最近使用。 */
@OptIn(ExperimentalTestApi::class)
class Round44FeatureUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun searchResultRowTogglesCompletesDeletesAndLongPressMenu() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(FeatureUiStorage())
            val a = repo.createTask(TaskDraft(title = "搜索内联 Alpha 任务", projectId = 1L))
            val b = repo.createTask(TaskDraft(title = "搜索内联 Beta 任务", projectId = 1L))
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("搜索内联")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("搜索内联 Alpha 任务").assertExists()
            onNodeWithText("搜索内联 Beta 任务").assertExists()

            // 行内勾选直接完成（不经详情）；结果随 tasksRevision 自动刷新为「恢复为待办」。
            onAllNodesWithContentDescription("标记完成").onFirst().performClick()
            waitForIdle()
            assertEquals(1, listOf(a, b).count { repo.task(it)?.done == true }, "搜索行内勾选应完成一条任务")
            assertTrue(
                onAllNodesWithContentDescription("恢复为待办").fetchSemanticsNodes().isNotEmpty(),
                "完成后结果行勾选框语义应切换为恢复为待办",
            )

            // 行内删除进回收站并给撤销轻提示。
            onAllNodesWithContentDescription("删除任务").onFirst().performClick()
            waitForIdle()
            assertEquals(1, repo.trashTasks.size, "搜索行内删除应移入回收站")
            onNodeWithText("已移入回收站").assertExists()
            onNodeWithText("撤销").performClick()
            waitForIdle()
            assertEquals(0, repo.trashTasks.size, "撤销应恢复刚删除的任务")
            assertTrue(repo.activeTasks.any { it.id == a } && repo.activeTasks.any { it.id == b })

            // 长按调用任务动作菜单（复制/详情等），不直接进详情。
            onAllNodesWithText("搜索内联 Alpha 任务").onFirst().performTouchInput { longClick() }
            waitForIdle()
            onNodeWithText("任务详情").assertExists()
            onNodeWithText("复制任务").assertExists()
        }

    @Test
    fun batchToolbarDuplicatesSelectedTasksWithUndoToast() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(FeatureUiStorage())
            val today = todayLocal().epochDay()
            val id = repo.createTask(TaskDraft(title = "批量复制任务", projectId = 1L, dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("批量复制任务").assertExists()
            onNodeWithText("批量复制任务").performTouchInput { longClick() }
            waitForIdle()
            onNodeWithText("多选").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("已选 1 项").assertExists()
            onNodeWithText("复制").performScrollTo().performSemanticsAction(SemanticsActions.OnClick)
            waitForIdle()

            val copies = repo.activeTasks.filter { it.title == "批量复制任务（副本）" }
            assertEquals(1, copies.size, "批量工具条复制应生成一份副本：${repo.data.tasks.map { it.title }} / selected-mode=${repo.data.tasks.size}")
            assertTrue(copies.first().id != id)
            onNodeWithText("已复制 1 个任务").assertExists()
        }

    @Test
    fun commandPaletteDirectDestinationAndRecentPersistence() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(FeatureUiStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("标签管理")
            waitForIdle()
            onNodeWithContentDescription("命令: 标签管理").performClick()
            waitForIdle()
            onNodeWithText("标签管理").assertExists()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
            assertTrue(repo.settings.recentCommands.contains("GO_LABELS"))

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithText("最近使用").assertExists()
            assertTrue(onAllNodesWithContentDescription("命令: 标签管理").fetchSemanticsNodes().isNotEmpty())
        }
}
