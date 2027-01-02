package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertFalse

private class OverlayShortcutStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第六十一轮：弹层打开时全局快捷键与列表键盘不穿透
 * （此前 Ctrl+N/P/F/设置 可在现有弹层上再叠一层或切走底层模块；列表 j/k/Enter/Space
 * 也会落到弹层背后的列表上）。
 */
@OptIn(ExperimentalTestApi::class)
class Round61OverlayShortcutUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun globalShortcutsYieldWhileOverlayOpenAndBackStillCloses() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(OverlayShortcutStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("视图菜单").assertExists()

            PendingShortcuts.emit(AppShortcut.NEW_TASK)
            waitForIdle()
            onNodeWithContentDescription("更多操作").assertExists()

            // 弹层打开期间：命令面板 / 搜索 / 设置都应让位，不再叠层或切模块。
            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onAllNodesWithContentDescription("命令面板").assertCountEquals(0)
            onNodeWithContentDescription("更多操作").assertExists()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onAllNodesWithText("输入关键词，搜索任务、项目或评论").assertCountEquals(0)
            onNodeWithContentDescription("更多操作").assertExists()

            PendingShortcuts.emit(AppShortcut.SETTINGS)
            waitForIdle()
            onNodeWithContentDescription("更多操作").assertExists()

            // Esc / BACK 仍然逐层关闭弹层，底层页面保持原模块。
            PendingShortcuts.emit(AppShortcut.BACK)
            waitForIdle()
            onAllNodesWithContentDescription("更多操作").assertCountEquals(0)
            onNodeWithContentDescription("视图菜单").assertExists()
            onAllNodesWithText("输入关键词，搜索任务、项目或评论").assertCountEquals(0)
        }

    @Test
    fun listKeysDoNotLeakBehindTaskActionsSheet() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(OverlayShortcutStorage())
            val id = repo.createTask(TaskDraft(title = "穿透守卫任务", dueDate = todayLocal().epochDay()))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("穿透守卫任务").performTouchInput { longClick() }
            waitForIdle()
            onNodeWithText("复制任务").assertExists()

            // 弹层聚焦前列表仍持焦点：Space 不得把背后光标行标记完成。
            onRoot().performKeyInput { pressKey(Key.Spacebar) }
            waitForIdle()
            assertFalse(repo.task(id)?.done == true, "弹层打开时 Space 不应穿透完成列表任务")
            onNodeWithText("复制任务").assertExists()
        }
}
