package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class SheetSubmitStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十六轮：通用输入/评论弹层退场窗内重复 Ctrl+Enter 只提交一次。 */
@OptIn(ExperimentalTestApi::class)
class Round56SheetSubmitUiTest {
    @Test
    fun commentSheetDoubleCtrlEnterAddsSingleComment() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(SheetSubmitStorage())
            val id = repo.createTask(TaskDraft(title = "评论去重", projectId = 1L, dueDate = todayLocal().epochDay()))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("评论去重").performTouchInput { longClick() }
            waitForIdle()
            onNodeWithText("添加评论").performScrollTo().performClick()
            waitForIdle()

            onNode(hasSetTextAction()).performTextInput("唯一评论")
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                repeat(2) {
                    keyDown(Key.CtrlLeft)
                    keyDown(Key.Enter)
                    keyUp(Key.Enter)
                    keyUp(Key.CtrlLeft)
                }
            }
            waitForIdle()

            assertEquals(1, repo.task(id)?.comments?.size, "退场窗内重复 Ctrl+Enter 只应追加一条评论")
        }
}
