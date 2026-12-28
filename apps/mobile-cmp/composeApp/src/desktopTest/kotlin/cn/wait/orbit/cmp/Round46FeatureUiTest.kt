package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextClearance
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.withKeyDown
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

private class Round46FeatureStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十六轮功能覆盖 UI：拼音搜索提示与命中、列表键盘工作流、表格优先级/开始列。 */
@OptIn(ExperimentalTestApi::class)
class Round46FeatureUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun searchSupportsPinyinInitialsAndFullPinyin() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46FeatureStorage())
            repo.createTask(TaskDraft(title = "工作总结"))
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onNodeWithText("支持拼音与首字母：gzzj → 工作总结、gongzuo → 工作…").assertExists()
            onNode(hasSetTextAction()).performTextInput("gzzj")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("工作总结").assertExists()
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNode(hasSetTextAction()).performTextClearance()
            onNode(hasSetTextAction()).performTextInput("gongzuo")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("工作总结").assertExists()
        }

    @Test
    fun keyboardWorkflowNavigatesSelectsCompletesAndOpensHelp() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46FeatureStorage())
            val today = todayLocal().epochDay()
            val first = repo.createTask(TaskDraft(title = "键盘甲", dueDate = today))
            val second = repo.createTask(TaskDraft(title = "键盘乙", dueDate = today))
            val third = repo.createTask(TaskDraft(title = "键盘丙", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            // 初始光标落在列表首行（新建顺序倒排 → 键盘丙）。
            onNodeWithContentDescription("键盘光标：键盘丙").assertExists()
            onRoot().performKeyInput { pressKey(Key.J) }
            waitForIdle()
            onNodeWithContentDescription("键盘光标：键盘乙").assertExists()

            // x 勾选光标行；Shift+J 以锚点扩选到下一行。
            onRoot().performKeyInput { pressKey(Key.X) }
            waitForIdle()
            onNodeWithText("已选 1 项").assertExists()
            onRoot().performKeyInput {
                withKeyDown(Key.ShiftLeft) { pressKey(Key.J) }
            }
            waitForIdle()
            onNodeWithText("已选 2 项").assertExists()
            onRoot().performKeyInput { pressKey(Key.Escape) }
            waitForIdle()
            assertTrue(onAllNodesWithText("已选 2 项").fetchSemanticsNodes().isEmpty(), "Esc 应清空多选")
            assertTrue(onAllNodesWithContentDescription("退出多选").fetchSemanticsNodes().isEmpty())

            // Space 完成当前光标行（Shift+J 后光标停在 键盘甲）；其余未完成不受影响。
            onRoot().performKeyInput { pressKey(Key.Spacebar) }
            waitForIdle()
            assertTrue(repo.task(first)?.done == true, "Space 应完成光标任务 键盘甲")
            assertTrue(repo.task(second)?.done == false && repo.task(third)?.done == false)

            // Shift+/ 打开快捷键与查询语法帮助浮层。
            onRoot().performKeyInput {
                withKeyDown(Key.ShiftLeft) { pressKey(Key.Slash) }
            }
            waitForIdle()
            onNodeWithText("快捷键与查询语法").assertExists()
        }

    @Test
    fun tableViewHasPriorityAndStartColumnsAndSortsByPriority() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46FeatureStorage())
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "表格低优先", priority = 1, startDate = today, dueDate = today))
            repo.createTask(TaskDraft(title = "表格高优先", priority = 5, startDate = today + 1, dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("表格").performScrollTo().performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("优先级").fetchSemanticsNodes().isNotEmpty(), "表格应显示优先级列头")
            assertTrue(onAllNodesWithText("开始").fetchSemanticsNodes().isNotEmpty(), "表格应显示开始列头")
            onNodeWithText("P5").assertExists()
            onNodeWithText("P1").assertExists()
            onNodeWithContentDescription("按优先级排序").performScrollTo().performClick()
            waitForIdle()
            assertEquals("PRIORITY", repo.settings.tableSortKey)
            assertEquals("ASC", repo.settings.tableSortDir)
        }
}
