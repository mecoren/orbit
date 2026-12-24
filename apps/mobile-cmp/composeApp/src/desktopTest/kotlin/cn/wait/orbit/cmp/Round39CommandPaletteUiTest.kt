package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextClearance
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
import kotlin.test.assertTrue

private class PaletteMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十九轮阶段三：命令面板（快捷键/过滤/执行/帮助/最近使用）与结构化搜索 UI 链路。 */
@OptIn(ExperimentalTestApi::class)
class Round39CommandPaletteUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun paletteShortcutFiltersRunsCommandsShowsHelpAndRecent() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(PaletteMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertExists()
            onNodeWithContentDescription("关闭命令面板").assertExists()

            onNode(hasSetTextAction()).performTextInput("统计")
            waitForIdle()
            onNodeWithContentDescription("命令: 前往统计").assertExists()
            onNodeWithContentDescription("命令: 前往统计").performClick()
            waitForIdle()
            onNodeWithText("连续完成").assertExists()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()

            // 最近使用：重开命令面板在顶部出现。
            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithText("最近使用").assertExists()
            onNodeWithText("前往统计").assertExists()

            // 帮助层：进入后返回只关帮助，命令面板仍在；再返回关面板。
            onNode(hasSetTextAction()).performTextInput("快捷键")
            waitForIdle()
            onNodeWithContentDescription("命令: 快捷键与查询语法").performClick()
            waitForIdle()
            onNodeWithText("搜索查询语法").assertExists()
            onNodeWithText("Ctrl/Cmd + Shift + P").assertExists()
            onNodeWithText("project:名称 / 项目:名称").assertExists()
            PendingShortcuts.emit(AppShortcut.BACK)
            waitForIdle()
            onNodeWithText("搜索查询语法").assertDoesNotExist()
            onNodeWithContentDescription("命令面板").assertExists()
            PendingShortcuts.emit(AppShortcut.BACK)
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()

            // 新建任务命令关闭面板并打开快速添加入口。
            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("新建任务")
            waitForIdle()
            onNodeWithContentDescription("命令: 新建任务").performClick()
            waitForIdle()
            onNodeWithContentDescription("更多操作").assertExists()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
        }

    @Test
    fun paletteOpensProjectAndTodoAndRunsThemeToggle() =
        runSkikoComposeUiTest(size = Size(1200f, 800f)) {
            val repo = OrbitRepository(PaletteMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            // 宽屏导航轨可见入口。
            onNodeWithContentDescription("打开命令面板").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("工作")
            waitForIdle()
            onNodeWithContentDescription("命令: 工作").performClick()
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
            // 项目清单页（按项目打开）标题可见。
            assertTrue(onAllNodesWithText("工作").fetchSemanticsNodes().isNotEmpty())

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("切换明暗主题")
            waitForIdle()
            onNodeWithContentDescription("命令: 切换明暗主题").performClick()
            waitForIdle()
            assertTrue(repo.settings.themeMode == cn.wait.orbit.cmp.data.model.ThemeMode.DARK)
            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithText("最近使用").assertExists()
            onNodeWithContentDescription("命令: 切换明暗主题").assertExists()
        }

    @Test
    fun structuredSearchShowsChipsFiltersAndUnmatchedHint() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(PaletteMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            val input = onNode(hasSetTextAction())
            input.performTextInput("project:工作 is:open")
            mainClock.advanceTimeBy(450)
            waitForIdle()

            onNodeWithText("项目: 工作 ×").assertExists()
            onNodeWithText("状态: 未完成 ×").assertExists()
            onNodeWithText("清除筛选").assertExists()
            // 结构化结果只出任务段，不出现项目/评论段。
            assertTrue(onAllNodesWithText("任务").fetchSemanticsNodes().isNotEmpty())

            // 点 chip 移除项目条件，保留 is:open。
            onNodeWithText("项目: 工作 ×").performClick()
            waitForIdle()
            onNodeWithText("项目: 工作 ×").assertDoesNotExist()
            onNodeWithText("状态: 未完成 ×").assertExists()

            // 未知项目引用：空态给出未命中引用提示。
            onNode(hasSetTextAction()).performTextClearance()
            onNode(hasSetTextAction()).performTextInput("project:不存在")
            mainClock.advanceTimeBy(450)
            waitForIdle()
            onNodeWithText("项目: 不存在 ×").assertExists()
            onNodeWithText("没有找到相关内容").assertExists()
            onNodeWithText("未找到项目「不存在」").assertExists()
        }
}
