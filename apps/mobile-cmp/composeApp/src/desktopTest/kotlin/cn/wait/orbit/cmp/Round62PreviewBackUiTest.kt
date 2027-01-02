package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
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

private class Round62PreviewStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十二轮：图片附件预览接入根 Overlay 栈，Esc/返回先关预览且不退出详情。 */
@OptIn(ExperimentalTestApi::class)
class Round62PreviewBackUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun backClosesImagePreviewWithoutLeavingDetail() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round62PreviewStorage())
            val taskId =
                repo.createTask(TaskDraft(title = "图片预览任务", dueDate = todayLocal().epochDay()))
            repo.addAttachment(taskId, "dot.png", "image/png", ONE_PIXEL_PNG)
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("图片预览任务").performClick()
            waitForIdle()
            onNodeWithText("任务详情").assertExists()

            onNode(hasVerticalScrollAction).performScrollToNode(hasText("dot.png"))
            onNodeWithText("dot.png").performClick()
            waitForIdle()
            onAllNodesWithContentDescription("dot.png").assertCountEquals(2)

            PendingShortcuts.emit(AppShortcut.BACK)
            waitForIdle()
            onAllNodesWithContentDescription("dot.png").assertCountEquals(1)
            onNodeWithText("任务详情").assertExists()
        }

    private companion object {
        const val ONE_PIXEL_PNG =
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
    }
}
