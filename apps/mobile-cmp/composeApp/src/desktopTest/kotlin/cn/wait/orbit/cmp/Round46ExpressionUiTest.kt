package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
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
import kotlin.test.assertTrue

private class Round46ExpressionStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十六轮 UI 表现力 UI：chip 选中语义、月历日格语义、命令面板选中语义、Toast 播报与 48dp 动作钮。 */
@OptIn(ExperimentalTestApi::class)
class Round46ExpressionUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun selectedChipAndCalendarDayExposeAccessibleState() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46ExpressionStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("日历").performClick()
            waitForIdle()
            onNodeWithContentDescription("下一页").assertExists()
            val today = todayLocal()
            val dayLabel = "${today.year}年${today.month.number}月${today.day}日"
            onNodeWithContentDescription(dayLabel)
                .assertExists()
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.Selected, true))

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onNodeWithText("未完成").performClick()
            waitForIdle()
            onNodeWithText("状态: 未完成 ×")
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.Selected, true))
        }

    @Test
    fun commandPaletteMarksSelectedRowForAccessibility() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46ExpressionStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNodeWithContentDescription("命令: 新建任务")
                .assertExists()
                .assert(SemanticsMatcher.expectValue(SemanticsProperties.Selected, true))
        }

    @Test
    fun toastAnnouncesPolitelyHas48dpActionAndSurvivesReduceMotion() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round46ExpressionStorage())
            repo.updateSettings { it.copy(reduceMotion = true) }
            val today = todayLocal().epochDay()
            val taskId = repo.createTask(TaskDraft(title = "反馈样本", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("反馈样本")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onAllNodesWithContentDescription("标记完成").onFirst().performClick()
            waitForIdle()
            assertTrue(repo.task(taskId)?.done == true, "减弱动态下仍可完成任务")
            onNode(
                hasText("已完成") and
                    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite),
            ).assertExists()
            onNodeWithText("撤销").assertExists().assertHeightIsAtLeast(48.dp)
        }
}
