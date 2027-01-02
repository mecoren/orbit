package cn.wait.orbit.cmp

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.DetailScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class Round62DetailStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十二轮：详情内联子任务/评论表单 Ctrl/Cmd+Enter 提交与 5000 字上限。 */
@OptIn(ExperimentalTestApi::class)
class Round62DetailFormUiTest {
    @Test
    fun subtaskAndCommentSubmitWithCtrlEnterAndRespectMaxLength() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round62DetailStorage())
            val taskId = repo.createTask(TaskDraft(title = "详情表单任务"))
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        DetailScreen(state, taskId)
                    }
                }
            }
            waitForIdle()

            onNode(hasVerticalScrollAction).performScrollToNode(hasText("添加子任务"))
            onNodeWithText("添加子任务").performClick()
            waitForIdle()

            val subtaskField = onNode(hasSetTextAction())
            subtaskField.performClick()
            subtaskField.performTextInput("买牛奶")
            subtaskField.performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()

            val subtasks = repo.task(taskId)!!.subtasks
            assertEquals(1, subtasks.size, "子任务输入框 Ctrl+Enter 应提交一次")
            assertEquals("买牛奶", subtasks.single().title)

            onNode(hasVerticalScrollAction).performScrollToNode(hasText("评论"))
            waitForIdle()
            val commentField = onNode(hasSetTextAction())
            commentField.performClick()
            commentField.performTextInput("x".repeat(5005))
            commentField.performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()

            val comments = repo.task(taskId)!!.comments
            assertEquals(1, comments.size, "评论输入框 Ctrl+Enter 应提交一次")
            assertEquals(5000, comments.single().content.length, "内联评论应遵守 5000 字上限")
        }
}
