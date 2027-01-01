package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class QuickAddSubmitStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十五轮交互：快速添加退场窗内重复提交不产生重复任务。 */
@OptIn(ExperimentalTestApi::class)
class Round55QuickAddSubmitUiTest {
    @Test
    fun repeatedCtrlEnterBeforeSheetExitCreatesSingleTask() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(QuickAddSubmitStorage())
            val before = repo.activeTasks.size
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("重复提交防护")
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

            assertEquals(before + 1, repo.activeTasks.size, "退场窗内重复 Ctrl+Enter 只应创建一条任务")
            assertEquals(1, repo.activeTasks.count { it.title == "重复提交防护" })
        }
}
