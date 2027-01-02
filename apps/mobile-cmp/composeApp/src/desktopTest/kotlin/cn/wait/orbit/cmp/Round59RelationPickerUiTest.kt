package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.showRelationPicker
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class Round59RelationStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十九轮：关联筛选表单——改词清旧结果、桌面 Ctrl/Cmd+Enter 提交、点行单次提交。 */
@OptIn(ExperimentalTestApi::class)
class Round59RelationPickerUiTest {
    @Test
    fun relationPickerSearchClearsStaleHitsAndSubmitsOnce() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round59RelationStorage())
            val source = repo.createTask(TaskDraft(title = "关联源任务"))
            val alpha = repo.createTask(TaskDraft(title = "目标甲"))
            val beta = repo.createTask(TaskDraft(title = "目标乙"))
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent { overlayHarness(overlay) }
            showRelationPicker(state, overlay, source)
            waitForIdle()

            onNodeWithText("添加关联").assertExists()
            onNode(hasSetTextAction()).performTextInput("目标")
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()
            onNodeWithText("目标甲").assertExists()
            onNodeWithText("目标乙").assertExists()

            // 改词后旧候选立即失效，不得把上一关键词结果当成新命中。
            onNode(hasSetTextAction()).performTextReplacement("乙")
            waitForIdle()
            assertTrue(
                onAllNodesWithText("目标甲").fetchSemanticsNodes().isEmpty(),
                "改词后应清空上一关键词的候选",
            )
            onNodeWithText("还没有搜索").assertExists()

            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()
            onNodeWithText("目标乙").assertExists()
            onNodeWithText("目标甲").assertDoesNotExist()

            // 退场窗内连点两次只提交一次，第二次不得覆写为「该任务已关联」。
            mainClock.autoAdvance = false
            val row = onNodeWithText("目标乙")
            row.performClick()
            row.performClick()
            mainClock.advanceTimeByFrame()
            mainClock.autoAdvance = true
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()

            assertEquals(1, repo.relationsOf(source).size, "只应建立一条关联")
            assertEquals(beta, repo.relationsOf(source).single().otherTaskId)
            assertTrue(repo.relationsOf(source).none { it.otherTaskId == alpha })
            assertEquals("已添加关联", state.toast?.text, "重复点击应被提交闸拦截")
            assertNull(state.toast?.actionLabel)
        }
}
