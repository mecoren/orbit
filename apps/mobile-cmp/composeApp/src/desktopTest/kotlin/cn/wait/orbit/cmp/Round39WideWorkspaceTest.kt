package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.ThemeMode
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertTrue

private class WideMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十九轮阶段二：Expanded 主从分栏、任务替换、缩窄/扩宽状态保持与视觉守卫。 */
@OptIn(ExperimentalTestApi::class)
class Round39WideWorkspaceTest {
    @Test
    fun expandedWorkspaceKeepsMasterAndOpensEmbeddedDetail() =
        runSkikoComposeUiTest(size = Size(1200f, 800f)) {
            val repo = OrbitRepository(WideMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()

            onNodeWithText("任务详情").assertExists()
            onNodeWithContentDescription("任务列表主栏").assertExists()
            onNodeWithContentDescription("任务详情栏").assertExists()
            onNodeWithContentDescription("关闭详情").assertExists()
            // 宽屏分栏保留导航轨；紧凑/中屏才是底栏。
            onNodeWithContentDescription("视图").assertExists()

            val root = onRoot().fetchSemanticsNode().boundsInRoot
            val master = onNodeWithContentDescription("任务列表主栏").fetchSemanticsNode().boundsInRoot
            val detail = onNodeWithContentDescription("任务详情栏").fetchSemanticsNode().boundsInRoot
            assertTrue(master.width > detail.width, "主栏应保留更大阅读区域：master=${master.width} detail=${detail.width}")
            assertTrue(detail.width >= root.width * 0.27f, "详情栏不应塌陷：detail=${detail.width} root=${root.width}")
            assertTrue(master.right <= detail.left + 1f, "主栏与详情栏不得重叠")
            assertTrue(detail.right <= root.right + 1f, "详情栏不得溢出窗口")
            onNodeWithContentDescription("关闭详情")
                .assertWidthIsAtLeast(48.dp)
                .assertHeightIsAtLeast(48.dp)

            // 已打开详情时点另一任务：原地替换右栏而不是叠第二层。
            onNodeWithText("回复客户邮件").performClick()
            waitForIdle()
            val replies = onAllNodesWithText("回复客户邮件").fetchSemanticsNodes()
            assertTrue(replies.size >= 2, "新任务应同时出现在主栏与详情栏")
            onNodeWithContentDescription("任务列表主栏").assertExists()
            onNodeWithContentDescription("任务详情栏").assertExists()

            // 关闭右栏回到主栏，主栏保持可见。
            onNodeWithContentDescription("关闭详情").performClick()
            waitForIdle()
            onNodeWithContentDescription("任务详情栏").assertDoesNotExist()
            onNodeWithContentDescription("任务列表主栏").assertDoesNotExist()
            onNodeWithContentDescription("视图").assertExists()
            onNodeWithText("写移动端对齐方案").assertExists()
        }

    @Test
    fun narrowingAndReexpandingPreservesDetailAndMasterStack() =
        runSkikoComposeUiTest(size = Size(1200f, 800f)) {
            val repo = OrbitRepository(WideMemoryStorage())
            var containerWidth by mutableStateOf(1200.dp)
            setContent {
                Box(modifier = Modifier.width(containerWidth).fillMaxHeight()) {
                    OrbitApp(repo)
                }
            }
            waitForIdle()
            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()
            onNodeWithContentDescription("任务详情栏").assertExists()

            // 缩窄到 Medium：保持同一详情页，改为全屏 + 返回。
            runOnIdle { containerWidth = 900.dp }
            waitForIdle()
            onNodeWithContentDescription("任务详情栏").assertDoesNotExist()
            onNodeWithContentDescription("任务列表主栏").assertDoesNotExist()
            onNodeWithContentDescription("关闭详情").assertDoesNotExist()
            onNodeWithContentDescription("返回").assertExists()
            onNodeWithText("任务详情").assertExists()
            capture("39-medium-detail")

            // 重新扩宽：恢复主从分栏，详情与主栏仍保留。
            runOnIdle { containerWidth = 1200.dp }
            waitForIdle()
            onNodeWithContentDescription("任务列表主栏").assertExists()
            onNodeWithContentDescription("任务详情栏").assertExists()
            onNodeWithContentDescription("关闭详情").assertExists()
            onNodeWithText("任务详情").assertExists()

            // 返回键（Esc/系统返回同链路）关闭详情栏并回到主栏。
            onNodeWithContentDescription("关闭详情").performClick()
            waitForIdle()
            onNodeWithContentDescription("任务详情栏").assertDoesNotExist()
            onNodeWithContentDescription("视图").assertExists()
        }

    @Test
    fun expandedWorkspaceScreenshotsLightAndDark() =
        runSkikoComposeUiTest(size = Size(1200f, 800f)) {
            val repo = OrbitRepository(WideMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()
            onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
            waitForIdle()
            capture("39-wide-workspace-light")

            repo.updateSettings { it.copy(themeMode = ThemeMode.DARK) }
            waitForIdle()
            onNodeWithContentDescription("任务详情栏").assertExists()
            capture("39-wide-workspace-dark", minNonDarkPercent = 2)
        }

    private fun ComposeUiTest.capture(
        name: String,
        minNonDarkPercent: Int = 5,
    ) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "$name.png")
        ImageIO.write(image, "png", file)
        assertTrue(file.length() > 10_000, "screenshot too small: ${file.length()} bytes")
        val colors = HashSet<Int>()
        var nonDark = 0
        var samples = 0
        var y = 0
        while (y < image.height) {
            var x = 0
            while (x < image.width) {
                val rgb = image.getRGB(x, y)
                colors += rgb and 0x00ffffff
                val r = (rgb shr 16) and 0xff
                val g = (rgb shr 8) and 0xff
                val b = rgb and 0xff
                if (r + g + b > 120) nonDark++
                samples++
                x += 16
            }
            y += 16
        }
        assertTrue(colors.size >= 4, "screenshot $name 颜色数过少：${colors.size}")
        assertTrue(nonDark * 100 / samples >= minNonDarkPercent, "screenshot $name 非暗像素过少：$nonDark/$samples")
    }
}
