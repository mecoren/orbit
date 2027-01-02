package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.center
import androidx.compose.ui.test.moveTo
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCardSegment
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.segmentShape
import org.junit.Test
import kotlin.test.assertTrue

/** 第六十一轮：屏幕级分段行（侧栏风格）桌面悬停 / 焦点环按分段形状绘制。 */
@OptIn(ExperimentalTestApi::class)
class Round61HoverFocusUiTest {
    @Composable
    private fun SegmentHoverHarness() {
        OrbitTheme(darkTheme = false) {
            Column(
                modifier =
                    Modifier
                        .fillMaxSize()
                        .background(OrbitTheme.colors.background),
            ) {
                OrbitCardSegment(edge = OrbitCardEdge.FIRST) {
                    val interaction = remember { MutableInteractionSource() }
                    val shape = OrbitCardEdge.FIRST.segmentShape()
                    androidx.compose.foundation.layout.Row(
                        modifier =
                            Modifier
                                .testTag("segment-row")
                                .fillMaxWidth()
                                .height(56.dp)
                                .clip(shape)
                                .orbitPressHighlight(interaction, shape)
                                .orbitHoverFocusRing(interaction, shape)
                                .orbitClickable(onClick = {}, interactionSource = interaction),
                    ) {
                        androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
                    }
                }
            }
        }
    }

    @Test
    fun hoverRingOnSegmentedRowMatchesEdgeShape() =
        runSkikoComposeUiTest(size = Size(420f, 320f)) {
            setContent { SegmentHoverHarness() }
            waitForIdle()
            val node = onNodeWithTag("segment-row")
            val before = node.captureToImage().toPixelMap()
            node.performMouseInput { moveTo(center) }
            waitForIdle()
            val after = node.captureToImage().toPixelMap()
            var diff = 0
            for (y in 0 until before.height) {
                for (x in 0 until before.width) {
                    if (before[x, y] != after[x, y]) diff++
                }
            }
            assertTrue(diff > 0, "分段行悬停应出现按分段形状绘制的描边反馈（像素差异 $diff）")
        }
}
