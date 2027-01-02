package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.DetailScreen
import kotlinx.serialization.json.Json
import org.junit.Test

private class PreviewStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 图片附件：详情行点按打开全屏预览，点按任意处关闭。 */
@OptIn(ExperimentalTestApi::class)
class AttachmentPreviewTest {

    @Test
    fun imageAttachmentOpensAndClosesOverlay() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(PreviewStorage())
        val taskId = repo.createTask(TaskDraft(title = "带附件的任务"))
        repo.addAttachment(taskId, "dot.png", "image/png", ONE_PIXEL_PNG)

        val overlay = OrbitOverlayState()
        val state = OrbitAppState(repo)
        setContent {
            OrbitTheme(darkTheme = false) {
                CompositionLocalProvider(LocalOverlay provides overlay) {
                    Box(Modifier.fillMaxSize()) {
                        DetailScreen(state, taskId)
                        OrbitOverlayHost(overlay)
                    }
                }
            }
        }
        waitForIdle()

        onNode(hasVerticalScrollAction).performScrollToNode(hasText("dot.png"))
        onNodeWithText("dot.png").assertExists()
        onNodeWithText("dot.png").performClick()
        waitForIdle()

        // 缩略图 + 全屏预览各一份，说明图片已解码进预览层。
        onAllNodesWithContentDescription("dot.png").assertCountEquals(2)
        onNodeWithText("无法预览该图片").assertDoesNotExist()

        onRoot().performTouchInput { click(Offset(206f, 457f)) }
        waitForIdle()
        onAllNodesWithContentDescription("dot.png").assertCountEquals(1)
    }

    private companion object {
        /** 1x1 透明 PNG（最小合法图片）。 */
        const val ONE_PIXEL_PNG =
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
    }
}
