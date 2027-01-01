package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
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
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import org.junit.Test
import kotlin.test.assertTrue

/** 第五十四轮交互：桌面端共享控件悬停反馈（与任务行/图标钮同源的悬停/焦点环）。 */
@OptIn(ExperimentalTestApi::class)
class Round54HoverFocusUiTest {
    @Composable
    private fun HoverHarness() {
        OrbitTheme(darkTheme = false) {
            Column(
                modifier =
                    Modifier
                        .fillMaxSize()
                        .background(OrbitTheme.colors.background)
                        .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OrbitActionRow(
                    icon = OrbitIconName.folder,
                    title = "悬停操作行",
                    onClick = {},
                    modifier = Modifier.testTag("action-row"),
                )
                OrbitPrimaryButton(
                    "主按钮",
                    onClick = {},
                    modifier = Modifier.testTag("primary-btn"),
                )
                OrbitChip(
                    text = "筛选标签",
                    selected = false,
                    onClick = {},
                    modifier = Modifier.testTag("chip"),
                )
            }
        }
    }

    @Test
    fun hoverShowsRingOnSharedActionRowButtonAndChip() =
        runSkikoComposeUiTest(size = Size(520f, 640f)) {
            setContent { HoverHarness() }
            waitForIdle()
            for (tag in listOf("action-row", "primary-btn", "chip")) {
                val node = onNodeWithTag(tag)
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
                assertTrue(diff > 0, "$tag 悬停应出现描边反馈（像素差异 $diff）")
            }
        }
}
