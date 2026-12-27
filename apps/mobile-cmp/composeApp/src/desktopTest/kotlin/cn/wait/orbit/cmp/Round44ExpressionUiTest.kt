package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class ExpressionPhaseStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十四轮 UI 表现力：方向感知揭示下视图切换/日历翻页内容可达 + 完成反馈联动。 */
@OptIn(ExperimentalTestApi::class)
class Round44ExpressionUiTest {
    @Test
    fun listViewSwitchAndCalendarPagingKeepContentReachable() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ExpressionPhaseStorage())
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "表现力任务甲", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithText("表现力任务甲").assertExists()

            // 列表 → 看板：方向揭示结束（waitForIdle 推进动画）后看板列头可见。
            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("看板").performScrollTo().performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("未分组").fetchSemanticsNodes().isNotEmpty(), "看板未分组列头应可见")
            onNodeWithText("表现力任务甲").assertExists()

            // 看板 → 列表：回到列表仍能见到任务行。
            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("列表").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("表现力任务甲").assertExists()

            // 日历翻页与视图切换：方向揭示后内容仍可操作。
            onNodeWithContentDescription("日历").performClick()
            waitForIdle()
            onNodeWithContentDescription("下一页").performClick()
            waitForIdle()
            onNodeWithContentDescription("上一页").performClick()
            waitForIdle()
            onNodeWithContentDescription("切换日历视图（当前：月历）").performClick()
            waitForIdle()
            onNodeWithText("周").performClick()
            waitForIdle()
            onNodeWithContentDescription("切换日历视图（当前：周）").assertExists()
        }

    @Test
    fun completionTogglePlaysFeedbackAndUpdatesState() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ExpressionPhaseStorage())
            val today = todayLocal().epochDay()
            val id = repo.createTask(TaskDraft(title = "表现力完成反馈", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithText("表现力完成反馈").assertExists()

            onAllNodes(isToggleable()).onFirst().performClick()
            waitForIdle()
            assertTrue(repo.task(id)?.done == true, "勾选应完成对应任务")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            assertTrue(repo.task(id)?.done == true)
        }
}
