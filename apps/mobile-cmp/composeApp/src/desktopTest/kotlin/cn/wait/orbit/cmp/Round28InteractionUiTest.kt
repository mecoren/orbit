package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class Round28UiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十八轮 UI 回归：计划内折叠持久化 + 议程切换自动定位今天。 */
@OptIn(ExperimentalTestApi::class)
class Round28InteractionUiTest {
    @Test
    fun plannedGroupCollapsePersistsToSettings() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28UiStorage())
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "今天折叠任务", dueDate = today))
            repo.createTask(TaskDraft(title = "明天折叠任务", dueDate = today + 1))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("清单").performClick()
            waitForIdle()
            onNode(hasScrollAction()).performScrollToNode(hasText("计划内"))
            onNodeWithText("计划内").performClick()
            waitForIdle()

            onNodeWithText("今天折叠任务").assertExists()
            assertTrue(onAllNodesWithText("今天").fetchSemanticsNodes().isNotEmpty(), "计划内应有今天分组头")
            onAllNodesWithText("今天")[0].performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("今天折叠任务").fetchSemanticsNodes().isEmpty(), "折叠后今天组任务应隐藏")
            assertTrue(onAllNodesWithText("明天折叠任务").fetchSemanticsNodes().isNotEmpty(), "其他组不受影响")
            assertEquals("today", repo.settings.plannedCollapsed)
        }

    @Test
    fun agendaModeScrollsToTodayGroup() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28UiStorage())
            val today = todayLocal().epochDay()
            // 在当月今天之前铺足够多的带截止任务，确保今天分组初始位于视口之外。
            for (offset in 1..18) {
                val day = today - offset
                if (dateFromEpochDay(day).month != dateFromEpochDay(today).month) {
                    continue
                }
                repeat(2) { idx ->
                    repo.createTask(TaskDraft(title = "议程垫片 $offset-$idx", dueDate = day))
                }
            }
            repo.createTask(TaskDraft(title = "今日议程锚点", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("日历").performClick()
            waitForIdle()
            onNodeWithContentDescription("切换日历视图", substring = true).performClick()
            waitForIdle()
            onNodeWithText("议程").performClick()
            waitForIdle()

            val anchor = onNodeWithText("今日议程锚点").fetchSemanticsNode()
            assertTrue(anchor.boundsInRoot.top < 915f, "议程切档后应自动滚动到今天分组")
            assertTrue(anchor.boundsInRoot.bottom > 0f, "今天分组锚点不应停在视口上方")
            assertEquals(1, onAllNodesWithContentDescription("日历").fetchSemanticsNodes().size)
        }
}
