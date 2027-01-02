package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.sheets.PlanDaySheet
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import cn.wait.orbit.cmp.ui.sheets.showDurationPicker
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class Round62GateStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十二轮：日期/时长/排程作息确认钮退场窗提交闸，连点不重复回调且不摘掉下层弹层。 */
@OptIn(ExperimentalTestApi::class)
class Round62SheetGateUiTest {
    @Test
    fun datePickerDoubleConfirmPicksOnceAndKeepsLowerSheet() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val overlay = OrbitOverlayState()
            var picks = 0
            setContent { overlayHarness(overlay) }
            overlay.show {
                OrbitSheet(title = "下层弹层", onDismiss = {}) {}
            }
            showDatePicker(overlay, initialDay = null, initialTime = null) { _, _ -> picks++ }
            waitForIdle()

            mainClock.autoAdvance = false
            val confirm = onNodeWithText("确定")
            confirm.performClick()
            confirm.performClick()
            mainClock.advanceTimeByFrame()
            mainClock.autoAdvance = true
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()

            assertEquals(1, picks, "日期确认在退场窗内连点只应回调一次")
            assertEquals(1, overlay.depth, "日期弹层退出后下层弹层应保留")
            onNodeWithText("下层弹层").assertExists()
        }

    @Test
    fun durationPickerDoubleConfirmPicksOnce() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val overlay = OrbitOverlayState()
            val picks = mutableListOf<Int>()
            setContent { overlayHarness(overlay) }
            showDurationPicker(overlay, 30) { picks += it }
            waitForIdle()

            mainClock.autoAdvance = false
            val confirm = onNodeWithText("确定")
            confirm.performClick()
            confirm.performClick()
            mainClock.advanceTimeByFrame()
            mainClock.autoAdvance = true
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()

            assertEquals(listOf(30), picks, "时长确认连点只应回调一次")
            assertEquals(0, overlay.depth, "退场完成后时长弹层应摘除")
        }

    @Test
    fun planPrefsDoubleSaveKeepsPlanDaySheet() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round62GateStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent { overlayHarness(overlay) }
            overlay.show { PlanDaySheet(state, overlay) }
            waitForIdle()

            onNodeWithText("排程作息").performClick()
            waitForIdle()
            onNodeWithText("保存作息").assertExists()

            mainClock.autoAdvance = false
            val save = onNodeWithText("保存作息")
            save.performClick()
            save.performClick()
            mainClock.advanceTimeByFrame()
            mainClock.autoAdvance = true
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()

            assertEquals(1, overlay.depth, "保存作息连点不应把下层规划今天一起关掉")
            onNodeWithText("规划今天").assertExists()
        }
}
