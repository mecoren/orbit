package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

private class Round53Storage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十三轮交互：快速添加表单桌面键盘提交与空白标题保护。 */
@OptIn(ExperimentalTestApi::class)
class Round53InteractionUiTest {
    @Test
    fun quickAddDesktopCtrlEnterSubmitsAndDismisses() {
        runSkikoComposeUiTest(size = Size(1200f, 800f)) {
            val repo = OrbitRepository(Round53Storage())
            val before = repo.activeTasks.size
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("键盘提交的任务")
            waitForIdle()

            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()

            val created = repo.activeTasks.firstOrNull { it.title.contains("键盘提交的任务") }
            assertNotNull(created, "桌面 Ctrl+Enter 应提交快速添加表单并创建任务")
            assertEquals(before + 1, repo.activeTasks.size, "Ctrl+Enter 只应创建一条任务")
            assertEquals(0, onAllNodes(hasSetTextAction()).fetchSemanticsNodes().size, "提交后面板应关闭")
        }
    }

    @Test
    fun quickAddBlankTitleDoesNotCreateTask() {
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round53Storage())
            val before = repo.activeTasks.size
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            // 空标题点击发送（禁用态）与 Ctrl+Enter 均不得落库。
            onNodeWithContentDescription("创建任务").performTouchInput { click() }
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()
            assertEquals(before, repo.activeTasks.size, "空白标题不应创建任务")
        }
    }
}
