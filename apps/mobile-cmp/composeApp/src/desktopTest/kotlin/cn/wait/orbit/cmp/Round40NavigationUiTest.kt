package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test

private class NavMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十轮：Miuix 原生 NavDisplay 页面栈（紧凑/中屏/减弱动态/返回）。 */
@OptIn(ExperimentalTestApi::class)
class Round40NavigationUiTest {
    @Test
    fun compactNavigationHidesCoveredSemanticsAndReturnsToRoot() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(NavMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()

            onNodeWithText("任务详情").assertExists()
            onNodeWithContentDescription("返回").assertExists()
            // 被详情覆盖的根页保留组合（视差/状态），但语义必须屏蔽，读屏/查询只见当前页。
            onNodeWithText("每日容量").assertDoesNotExist()
            onAllNodesWithText("写移动端对齐方案").fetchSemanticsNodes().let { nodes ->
                check(nodes.size == 1) { "详情页打开后任务标题应只在当前页可见，实际 ${nodes.size}" }
            }

            onNodeWithContentDescription("返回").performClick()
            waitForIdle()
            onNodeWithText("任务详情").assertDoesNotExist()
            onNodeWithText("每日容量").assertExists()
            onAllNodesWithText("写移动端对齐方案").onFirst().assertExists()
        }

    @Test
    fun mediumWidthUsesNavDisplayStackWithBackToMaster() =
        runSkikoComposeUiTest(size = Size(900f, 800f)) {
            val repo = OrbitRepository(NavMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()
            onNodeWithText("任务详情").assertExists()
            onNodeWithContentDescription("任务详情栏").assertDoesNotExist()
            onNodeWithContentDescription("返回").performClick()
            waitForIdle()
            onNodeWithText("任务详情").assertDoesNotExist()
            onNodeWithText("每日容量").assertExists()
        }

    @Test
    fun reduceMotionNavigatesWithTerminalState() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(NavMemoryStorage())
            repo.updateSettings { it.copy(reduceMotion = true) }
            setContent { OrbitApp(repo) }
            waitForIdle()

            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()
            onNodeWithText("任务详情").assertExists()
            onNodeWithContentDescription("返回").performClick()
            waitForIdle()
            onNodeWithText("每日容量").assertExists()
        }
}
