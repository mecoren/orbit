package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class HistoryMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十一轮阶段二：多步撤销/重做 UI 链路（轻提示、快捷键、列表菜单、命令面板）。 */
@OptIn(ExperimentalTestApi::class)
class Round41UndoHistoryUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun undoRedoWorksFromToastShortcutMenuAndPalette() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(HistoryMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("撤销测试任务")
            waitForIdle()
            onNodeWithContentDescription("创建任务").performClick()
            waitForIdle()
            assertNotNull(repo.activeTasks.firstOrNull { it.title == "撤销测试任务" })

            // 轻提示撤销 → 出现「重做」→ 恢复任务。
            onNodeWithText("撤销").performClick()
            waitForIdle()
            assertTrue(repo.activeTasks.none { it.title == "撤销测试任务" })
            onNodeWithText("重做").performClick()
            waitForIdle()
            assertNotNull(repo.activeTasks.firstOrNull { it.title == "撤销测试任务" })

            // 桌面临时快捷键：Ctrl/Cmd+Z 撤销，Ctrl/Cmd+Shift+Z 重做。
            PendingShortcuts.emit(AppShortcut.UNDO)
            waitForIdle()
            assertTrue(repo.activeTasks.none { it.title == "撤销测试任务" })
            PendingShortcuts.emit(AppShortcut.REDO)
            waitForIdle()
            assertNotNull(repo.activeTasks.firstOrNull { it.title == "撤销测试任务" })

            // 先让轻提示自动收起，避免顶部浮卡挡住页头动作槽的鼠标命中区域。
            mainClock.advanceTimeBy(4_500)
            waitForIdle()

            // 列表 ⋮ 菜单可发现入口：撤销上一步并显示操作名称。
            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("撤销上一步").assertExists()
            onNodeWithText("撤销上一步").performClick()
            waitForIdle()
            assertTrue(repo.activeTasks.none { it.title == "撤销测试任务" })

            mainClock.advanceTimeBy(4_500)
            waitForIdle()

            // 命令面板命令：重做并显示最近一步名称。
            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("重做")
            waitForIdle()
            onNodeWithContentDescription("命令: 重做").assertExists()
            onNodeWithContentDescription("命令: 重做").performClick()
            waitForIdle()
            assertNotNull(repo.activeTasks.firstOrNull { it.title == "撤销测试任务" })
        }
}
