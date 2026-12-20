package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.ui.components.OrbitGlassPanel
import cn.wait.orbit.cmp.ui.components.rememberOrbitGlassSource
import top.yukonga.miuix.kmp.blur.layerBackdrop
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.math.sqrt
import kotlin.test.assertTrue
import top.yukonga.miuix.kmp.basic.Text

private class GlassMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * Miuix OS4 玻璃与壳层几何回归（GlassTopAppBar 渐进模糊 + GlassNavigationBar 胶囊底栏；
 * 勾选与开关统一走 Miuix 原生组件）。
 *
 * 1. 玻璃采样：离屏渲染彩色内容 + `OrbitGlassPanel`（`textureBlur`）底栏，断言
 *    栏体区域像素随背后内容变化（若退化为实色面，标准差会接近 0）。
 * 2. 壳层 1:1 几何：底栏项高 54、左右 12、下 12；FAB 56 且位于底栏上方；
 *    玻璃 FAB/底栏仍可被语义定位与点击。
 */
@OptIn(ExperimentalTestApi::class)
class OrbitGlassTest {
    @Test
    fun miuixBlurGlassSamplesContentBehindBar() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        setContent { GlassProbe() }
        waitForIdle()
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "probe-miuix-glass.png")
        ImageIO.write(image, "png", file)
        assertTrue(file.length() > 10_000, "screenshot too small: ${file.length()} bytes")
        // 底栏位于距底 20..78px 的中段；背后是蓝/白交替的 52dp 行，玻璃模糊后
        // 仍应保留明显的亮暗变化。标准差低于 8 说明采样失效（退化成实色面）。
        val imageW = image.width
        val barTop = image.height - 78
        val barBottom = image.height - 20
        var sum = 0.0
        var sumSq = 0.0
        var n = 0
        for (y in barTop until barBottom) {
            for (x in 60 until imageW - 60) {
                val rgb = image.getRGB(x, y)
                val lum = (((rgb shr 16) and 0xFF) * 0.299 + ((rgb shr 8) and 0xFF) * 0.587 + (rgb and 0xFF) * 0.114)
                sum += lum
                sumSq += lum * lum
                n++
            }
        }
        val mean = sum / n
        val sd = sqrt((sumSq / n - mean * mean).coerceAtLeast(0.0))
        assertTrue(sd > 8.0, "玻璃栏背后无模糊内容（标准差 $sd）")
    }

    @Test
    fun shellBottomNavAndFabFollowFlutterGeometry() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(GlassMemoryStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        val today = onNodeWithContentDescription("视图").fetchSemanticsNode().boundsInRoot
        val more = onNodeWithContentDescription("更多").fetchSemanticsNode().boundsInRoot
        // OS4 底栏：胶囊高 54、项内容区高 42、外距 24 + 内容 8 + 指示过冲 5、距屏底 32 + 6。
        assertTrue(kotlin.math.abs(today.height - 42f) < 0.8f, "底栏项高应 42，实际 ${today.height}")
        assertTrue(kotlin.math.abs(today.bottom - (915f - 38f)) < 0.8f, "底栏项底边应距屏底 38（32 留白 + 6 内距），实际 ${today.bottom}")
        assertTrue(kotlin.math.abs(today.left - 37f) < 0.8f, "底栏首项内容应距屏左 37（24 + 8 + 5 过冲），实际 ${today.left}")
        assertTrue(kotlin.math.abs(more.right - (412f - 37f)) < 0.8f, "底栏末项内容应距屏右 37，实际 ${more.right}")
        // 5 项等分：胶囊宽 412 - 48 = 364，内容宽 348 / 5 = 69.6，扣过冲 10 = 59.6。
        assertTrue(kotlin.math.abs(today.width - 59.6f) < 0.8f, "底栏项宽应 59.6，实际 ${today.width}")

        val fab = onNodeWithContentDescription("新建任务").fetchSemanticsNode().boundsInRoot
        assertTrue(kotlin.math.abs(fab.width - 56f) < 0.6f && kotlin.math.abs(fab.height - 56f) < 0.6f, "FAB 应为 56")
        assertTrue(kotlin.math.abs(fab.right - (412f - 16f)) < 0.6f, "FAB 右边距应 16，实际 ${fab.right}")
        assertTrue(fab.bottom < today.top - 4f, "FAB 应悬浮在底栏上方（FAB bottom=${fab.bottom}, 栏 top=${today.top}）")

        // 底栏与玻璃 FAB 都走 selectable/clickable 语义，仍可被读屏定位。
        onNodeWithContentDescription("更多").assertExists()
        onNodeWithContentDescription("新建任务").assertExists()
    }

    @Test
    fun sidebarRootUsesOs4CenteredHeader() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(GlassMemoryStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()

        // 对齐 Flutter 清单根页 OS4 形态：标题+日期居中、左云同步、右设置，搜索
        // 不再挤在页头动作槽（在列表功能行里）。
        val title = onNodeWithText("循迹").fetchSemanticsNode().boundsInRoot
        val centerX = (title.left + title.right) / 2f
        assertTrue(kotlin.math.abs(centerX - 206f) < 2f, "OS4 页头标题应水平居中，实际 centerX=$centerX")
        onNodeWithContentDescription("云同步").assertExists()
        onNodeWithContentDescription("设置").assertExists()
        onNodeWithText("今天").assertExists()
        val today = todayLocal()
        onNodeWithText("${today.month.number}月${today.day}日 ${today.weekdayText()}").assertExists()
    }

    @Test
    fun nonOs4HeaderFollowsFlutterHorizontalGeometry() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(GlassMemoryStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()

        // OS4 玻璃页头标题居中（空间足够时在左右控件之间居中）。
        val rootTitle = onNodeWithText("设置").fetchSemanticsNode().boundsInRoot
        val rootCenter = (rootTitle.left + rootTitle.right) / 2f
        assertTrue(kotlin.math.abs(rootCenter - 206f) < 2f, "设置页 OS4 标题应居中，实际 centerX=$rootCenter")

        onNode(hasVerticalScrollAction).performScrollToNode(hasText("外观设置"))
        waitForIdle()
        onNodeWithText("外观设置").performClick()
        waitForIdle()
        // 外观页有页头「外观」与卡外分组标题「外观」两处：取最上方（页头）节点。
        val pushedTitle = onAllNodesWithText("外观").fetchSemanticsNodes().minBy { it.boundsInRoot.top }.boundsInRoot
        val pushedCenter = (pushedTitle.left + pushedTitle.right) / 2f
        assertTrue(kotlin.math.abs(pushedCenter - 206f) < 2f, "外观页 OS4 标题应居中，实际 centerX=$pushedCenter")
        assertTrue(pushedTitle.left > 60f, "返回钮不应与居中标题重叠，标题 left=${pushedTitle.left}")
    }

    @Composable
    private fun GlassProbe() {
        OrbitTheme(darkTheme = false) {
            val colors = OrbitTheme.colors
            val source = rememberOrbitGlassSource()
            Box(Modifier.fillMaxSize().background(colors.background)) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .layerBackdrop(source)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    repeat(18) { index ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(52.dp)
                                .background(
                                    if (index % 2 == 0) colors.accent else colors.surface,
                                    RoundedCornerShape(14.dp),
                                )
                                .padding(horizontal = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                "玻璃采样行 ${index + 1} · Miuix Blur",
                                color = if (index % 2 == 0) colors.onAccent else colors.titleText,
                                fontSize = 15.sp,
                            )
                        }
                    }
                }
                OrbitGlassPanel(
                    source = source,
                    shape = RoundedCornerShape(29.dp),
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 20.dp)
                        .width(360.dp)
                        .height(58.dp),
                ) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("Miuix Blur Bottom Bar", color = colors.titleText, fontSize = 14.sp)
                    }
                }
                OrbitGlassPanel(
                    source = source,
                    shape = RoundedCornerShape(28.dp),
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 24.dp, bottom = 96.dp)
                        .size(56.dp),
                ) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("+", color = colors.accent, fontSize = 26.sp)
                    }
                }
            }
        }
    }
}
