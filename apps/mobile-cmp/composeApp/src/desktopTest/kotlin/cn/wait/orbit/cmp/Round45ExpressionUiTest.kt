package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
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

private class Round45ExpressionStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十五轮 UI 表现力 UI：统一列表项动效下四视图/搜索可达，减弱动态直落不破坏交互。 */
@OptIn(ExperimentalTestApi::class)
class Round45ExpressionUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun tableAndSearchStayReachableWithUnifiedItemMotionAndFlash() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round45ExpressionStorage())
            val today = todayLocal().epochDay()
            val id = repo.createTask(TaskDraft(title = "动效表格任务", priority = 3, dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithText("动效表格任务").assertExists()

            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("表格").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("动效表格任务").assertExists()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("动效")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("动效表格任务").assertExists()

            onAllNodesWithContentDescription("标记完成").onFirst().performClick()
            waitForIdle()
            assertTrue(repo.task(id)?.done == true, "搜索结果行内完成应生效")
            assertTrue(onAllNodesWithContentDescription("恢复为待办").fetchSemanticsNodes().isNotEmpty())
        }

    @Test
    fun reduceMotionFallsBackWithoutBreakingViewSwitch() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round45ExpressionStorage())
            repo.updateSettings { it.copy(reduceMotion = true) }
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "减弱动态任务", priority = 3, dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithText("减弱动态任务").assertExists()

            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("看板").performScrollTo().performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("未分组").fetchSemanticsNodes().isNotEmpty(), "看板列头应可见")
            onNodeWithText("减弱动态任务").assertExists()

            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("表格").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("减弱动态任务").assertExists()
        }
}
