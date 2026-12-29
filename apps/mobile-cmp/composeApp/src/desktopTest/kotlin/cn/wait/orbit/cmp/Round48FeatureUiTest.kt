package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class Round48UiStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十八轮交互：外观触感反馈开关落库 + 页头双击回顶。 */
@OptIn(ExperimentalTestApi::class)
class Round48FeatureUiTest {
    @Test
    fun appearanceHapticFeedbackSwitchPersists() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val storage = Round48UiStorage()
            val repo = OrbitRepository(storage)
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("更多").performClick()
            waitForIdle()
            onNodeWithText("设置").performClick()
            waitForIdle()
            onNode(hasVerticalScrollAction).performScrollToNode(hasText("外观设置"))
            waitForIdle()
            onNodeWithText("外观设置").performClick()
            waitForIdle()

            onNodeWithText("触感反馈").performScrollTo().assertExists()
            onNodeWithText("勾选、拖拽与滚动尽头等操作轻震；关闭后不再触发任何触感").assertExists()
            onNodeWithText("触感反馈").performScrollTo().performClick()
            waitForIdle()
            assertFalse(repo.settings.hapticFeedback)

            // 本机外观偏好随设置落盘，重新加载仓库后保持关闭。
            val reloaded = OrbitRepository(storage)
            assertFalse(reloaded.settings.hapticFeedback)
        }

    @Test
    fun doubleTapHeaderScrollsBackToTop() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round48UiStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("更多").performClick()
            waitForIdle()
            onNodeWithText("设置").performClick()
            waitForIdle()

            onNode(hasVerticalScrollAction).performScrollToNode(hasText("关于"))
            waitForIdle()
            assertTrue(
                onAllNodesWithText("同步").fetchSemanticsNodes().isEmpty(),
                "滚到底部后顶部同步分组应离开视口",
            )

            onNodeWithText("设置").performTouchInput { doubleClick() }
            waitUntil("双击页头回到顶部", 5_000) {
                onAllNodesWithText("同步").fetchSemanticsNodes().isNotEmpty()
            }
        }
}
