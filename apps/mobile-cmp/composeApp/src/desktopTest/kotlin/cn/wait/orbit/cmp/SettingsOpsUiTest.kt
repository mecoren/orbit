package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO

private class OpsStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第四轮新增页面的离屏渲染证据：编辑操作 / 诊断 / 存储清理 / 关于族。 */
@OptIn(ExperimentalTestApi::class)
class SettingsOpsUiTest {

    @Test
    fun rendersNewSettingsAndAboutPages() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(OpsStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()

        fun scrollTo(label: String) {
            onNode(hasScrollAction()).performScrollToNode(hasText(label))
        }

        scrollTo("编辑操作")
        onNodeWithText("编辑操作").performClick()
        waitForIdle()
        onNodeWithText("预览").assertExists()
        onNodeWithText("更多").assertExists()
        capture("12-quick-actions")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()

        scrollTo("诊断")
        onNodeWithText("诊断").performClick()
        waitForIdle()
        onNodeWithText("本地存储").assertExists()
        capture("13-diagnostics")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()

        scrollTo("存储清理")
        onNodeWithText("存储清理").performClick()
        waitForIdle()
        onNodeWithText("本地缓存").assertExists()
        capture("14-storage")
        onNodeWithContentDescription("返回").performClick()
        waitForIdle()

        scrollTo("版本")
        onNodeWithText("版本").performClick()
        waitForIdle()
        // 关于页对齐 Flutter：分组标题「更新日志」+ 行「查看历史版本」
        onNodeWithText("更新日志").assertExists()
        onNodeWithText("查看历史版本").performClick()
        waitForIdle()
        onNodeWithText("摘要").assertDoesNotExist()
        onNodeWithText("v0.1.4").assertExists()
        capture("15-changelog")
        onNodeWithText("v0.1.4").performClick()
        waitForIdle()
        onNodeWithText("摘要").assertExists()
        onNodeWithText("信息").assertExists()
        capture("16-changelog-detail")
    }

    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(dir, "$name.png"))
    }
}
