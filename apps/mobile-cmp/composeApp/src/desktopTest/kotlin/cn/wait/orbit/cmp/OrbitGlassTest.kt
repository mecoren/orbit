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
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitSaltTheme
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import com.moriafly.salt.ui.UnstableSaltUiApi
import com.moriafly.salt.ui.material.GlassEffect
import com.moriafly.salt.ui.material.glass
import com.moriafly.salt.ui.material.glassSource
import com.moriafly.salt.ui.material.rememberGlassSource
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
 * SaltUI 原生玻璃与壳层几何回归（第十四轮）。
 *
 * 1. 玻璃采样：离屏渲染彩色内容 + `Modifier.glass` 底栏，断言栏体区域像素
 *    随背后内容变化（若退化为实色面，标准差会接近 0）。
 * 2. 壳层 1:1 几何：底栏项高 54、左右 12、下 12；FAB 56 且位于底栏上方；
 *    玻璃 FAB/底栏仍可被语义定位与点击。
 */
@OptIn(ExperimentalTestApi::class, UnstableSaltUiApi::class)
class OrbitGlassTest {
    @Test
    fun saltGlassSamplesContentBehindBar() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        setContent { GlassProbe() }
        waitForIdle()
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "probe-salt-glass.png")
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
        // 底栏 54 高、左右 12、下 12（无系统栏 inset 的测试环境）。
        assertTrue(kotlin.math.abs(today.height - 54f) < 0.6f, "底栏项高应 54，实际 ${today.height}")
        assertTrue(kotlin.math.abs(today.bottom - (915f - 12f)) < 0.6f, "底栏底边应距屏底 12，实际 ${today.bottom}")
        assertTrue(kotlin.math.abs(today.left - 20f) < 0.6f, "底栏首项应距屏左 20（12 留白 + 8 内边距），实际 ${today.left}")
        assertTrue(kotlin.math.abs(more.right - (412f - 20f)) < 0.6f, "底栏末项应距屏右 20，实际 ${more.right}")
        // 5 项等分：栏宽 388 - 16 内边距 = 372 / 5 = 74.4（对齐 Flutter MiuixGlassNavigationBar）。
        assertTrue(kotlin.math.abs(today.width - 74.4f) < 0.8f, "底栏项宽应 74.4，实际 ${today.width}")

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

        // 根页面无返回钮：标题起点 = 页头左右 16dp。
        val rootTitle = onNodeWithText("设置").fetchSemanticsNode().boundsInRoot
        assertTrue(kotlin.math.abs(rootTitle.left - 16f) < 1.5f, "设置页标题 left 应 16，实际 ${rootTitle.left}")

        // 推入页有返回钮（48）：标题起点 = 16 + 48 = 64dp。
        onNode(hasScrollAction()).performScrollToNode(hasText("外观设置"))
        waitForIdle()
        onNodeWithText("外观设置").performClick()
        waitForIdle()
        val pushedTitle = onNodeWithText("外观").fetchSemanticsNode().boundsInRoot
        assertTrue(kotlin.math.abs(pushedTitle.left - 64f) < 1.5f, "外观页标题 left 应 64，实际 ${pushedTitle.left}")
    }

    @Composable
    private fun GlassProbe() {
        OrbitTheme(darkTheme = false) {
            OrbitSaltTheme {
                val colors = OrbitTheme.colors
                val source = rememberGlassSource()
                Box(Modifier.fillMaxSize().background(colors.background)) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .glassSource(source)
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
                                    "玻璃采样行 ${index + 1} · SaltUI Haze",
                                    color = if (index % 2 == 0) colors.onAccent else colors.titleText,
                                    fontSize = 15.sp,
                                )
                            }
                        }
                    }
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(bottom = 20.dp)
                            .width(360.dp)
                            .height(58.dp)
                            .glass(source, RoundedCornerShape(29.dp), GlassEffect.Regular()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("SaltUI Glass Bottom Bar", color = colors.titleText, fontSize = 14.sp)
                    }
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(end = 24.dp, bottom = 96.dp)
                            .size(56.dp)
                            .glass(source, CircleShape, GlassEffect.Regular()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("+", color = colors.accent, fontSize = 26.sp)
                    }
                }
            }
        }
    }
}
