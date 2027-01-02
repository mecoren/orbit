package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.showLabelPicker
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class Round59SheetStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十九轮：通用单行表单桌面快捷键与标签就地新建去重/回车提交。 */
@OptIn(ExperimentalTestApi::class)
class Round59SheetShortcutUiTest {
    @Test
    fun singleLineInputSheetCtrlEnterSavesOnce() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val overlay = OrbitOverlayState()
            val saved = mutableListOf<String>()
            setContent { overlayHarness(overlay) }
            showTextInputSheet(overlay, "编辑标题", "", "任务标题") { saved += it }
            waitForIdle()

            onNode(hasSetTextAction()).performTextInput("新标题")
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                repeat(2) {
                    keyDown(Key.CtrlLeft)
                    keyDown(Key.Enter)
                    keyUp(Key.Enter)
                    keyUp(Key.CtrlLeft)
                }
            }
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()

            assertEquals(listOf("新标题"), saved, "单行输入弹层 Ctrl+Enter 应提交且只提交一次")
            assertEquals(0, overlay.depth, "提交后退场应收干净")
        }

    @Test
    fun labelPickerReusesExistingLabelAndEnterCreatesNew() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round59SheetStorage())
            val taskId = repo.createTask(TaskDraft(title = "贴标签"))
            val existing = repo.createLabel("Work", "#3B82F6")
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent { overlayHarness(overlay) }
            showLabelPicker(state, overlay, taskId)
            waitForIdle()

            val field = onNode(hasSetTextAction())
            field.performClick()
            field.performTextInput("  work ")
            waitForIdle()
            field.performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()

            assertEquals(1, repo.labels.size, "大小写/空白不同的同名标签应复用而非重复创建")
            assertTrue(existing in repo.task(taskId)!!.labelIds, "复用标签应挂到当前任务")

            field.performClick()
            field.performTextInput("NewTag")
            waitForIdle()
            field.performKeyInput {
                keyDown(Key.CtrlLeft)
                keyDown(Key.Enter)
                keyUp(Key.Enter)
                keyUp(Key.CtrlLeft)
            }
            waitForIdle()

            assertEquals(2, repo.labels.size, "新标签应创建一次")
            val created = repo.labels.first { it.title == "NewTag" }
            assertTrue(created.id in repo.task(taskId)!!.labelIds, "新标签应创建即选中")
        }
}
