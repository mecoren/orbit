package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class Round47UiStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十七轮外观底栏样式 UI：外观行切换落库 + 悬浮/经典两档渲染与页签导航。 */
@OptIn(ExperimentalTestApi::class)
class Round47FeatureUiTest {
    @Test
    fun appearanceBottomBarStyleRowPersistsSelection() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val storage = Round47UiStorage()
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

            onNodeWithText("底栏样式").performScrollTo().assertExists()
            onNodeWithText("底栏样式").performClick()
            waitForIdle()
            onNodeWithText("悬浮").performClick()
            waitForIdle()
            assertEquals("FLOATING", repo.settings.bottomBarStyle)

            onNodeWithText("底栏样式").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("经典").performClick()
            waitForIdle()
            assertEquals("CLASSIC", repo.settings.bottomBarStyle)

            // 本机外观偏好随设置落盘，重新加载仓库后保持。
            val reloaded = OrbitRepository(storage)
            assertEquals("CLASSIC", reloaded.settings.bottomBarStyle)
        }

    @Test
    fun floatingBottomBarRendersAndNavigates() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round47UiStorage())
            repo.updateSettings { it.copy(bottomBarStyle = "FLOATING") }
            setContent { OrbitApp(repo) }
            waitForIdle()

            // 悬浮档纯图标胶囊：读屏描述可定位并点击切换模块。
            onNodeWithContentDescription("清单").assertExists()
            onNodeWithContentDescription("清单").performClick()
            waitForIdle()
            onNodeWithText("未分组").assertExists()
        }

    @Test
    fun classicBottomBarRendersAndNavigates() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round47UiStorage())
            repo.updateSettings { it.copy(bottomBarStyle = "CLASSIC") }
            setContent { OrbitApp(repo) }
            waitForIdle()

            // 经典档贴边实心栏：带图标 + 文案，点击切换模块。
            onNodeWithText("更多").assertExists()
            onNodeWithContentDescription("清单").performClick()
            waitForIdle()
            onNodeWithText("未分组").assertExists()
        }
}
