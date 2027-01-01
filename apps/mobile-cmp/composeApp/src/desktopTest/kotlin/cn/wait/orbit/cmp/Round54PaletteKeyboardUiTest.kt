package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class PaletteKeyboardStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十四轮交互：命令面板键盘导航（↑↓ 高亮 / 滚动跟随 / Enter 执行 / Esc 关闭）。 */
@OptIn(ExperimentalTestApi::class)
class Round54PaletteKeyboardUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    private val selectedCommand =
        SemanticsMatcher("选中的命令") { node ->
            node.config.getOrNull(SemanticsProperties.Selected) == true &&
                node.config
                    .getOrNull(SemanticsProperties.ContentDescription)
                    ?.any { it.startsWith("命令: ") } == true
        }

    private fun SemanticsNodeInteractionsProvider.selectedTitle(): String {
        val nodes = onAllNodes(selectedCommand, useUnmergedTree = false).fetchSemanticsNodes()
        assertEquals(1, nodes.size, "命令面板应恰有一条高亮命令")
        return nodes
            .single()
            .config[SemanticsProperties.ContentDescription]
            .first()
            .removePrefix("命令: ")
    }

    @Test
    fun arrowKeysNavigateScrollIntoViewAndEnterExecutesSelectedCommand() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(PaletteKeyboardStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertExists()
            assertEquals(CommandCatalog.all[0].title, selectedTitle(), "打开时应高亮首条命令")

            // 连续 ↓ 12 条：高亮应跟随到第 13 条命令，且列表自动滚动让选中行可见。
            val targetIndex = 12
            onNode(hasSetTextAction()).performKeyInput {
                repeat(targetIndex) {
                    keyDown(Key.DirectionDown)
                    keyUp(Key.DirectionDown)
                }
            }
            waitForIdle()
            assertEquals(
                CommandCatalog.all[targetIndex].title,
                selectedTitle(),
                "↓ 应把高亮移动到第 ${targetIndex + 1} 条命令",
            )
            onNode(selectedCommand).assertIsDisplayed()

            // ↑ 回退一条：高亮回到上一条命令。
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.DirectionUp)
                keyUp(Key.DirectionUp)
            }
            waitForIdle()
            assertEquals(
                CommandCatalog.all[targetIndex - 1].title,
                selectedTitle(),
                "↑ 应把高亮回退一条",
            )

            // Enter 执行当前高亮（↑ 后为第 12 条 = 完成历史导航），面板关闭并切到对应页面。
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Enter)
                keyUp(Key.Enter)
            }
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
            assertTrue(
                onAllNodesWithText("完成历史").fetchSemanticsNodes().isNotEmpty(),
                "Enter 应执行高亮命令（前往完成历史）",
            )
        }

    @Test
    fun filteredResultsKeepKeyboardSelectionAndScrollToTop() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(PaletteKeyboardStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                repeat(4) {
                    keyDown(Key.DirectionDown)
                    keyUp(Key.DirectionDown)
                }
            }
            waitForIdle()
            assertEquals(CommandCatalog.all[4].title, selectedTitle())

            // 输入筛选词后高亮复位到首条命中，结果仍可由方向键选择并执行。
            onNode(hasSetTextAction()).performTextInput("明暗")
            waitForIdle()
            assertTrue(
                selectedTitle().contains("主题"),
                "筛选后高亮应复位到首条命中（主题切换命令），实际：${selectedTitle()}",
            )
            val beforeMode = repo.settings.themeMode
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Enter)
                keyUp(Key.Enter)
            }
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
            assertTrue(
                repo.settings.themeMode != beforeMode,
                "Enter 应执行筛选后的主题切换命令",
            )
        }
}
