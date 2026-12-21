package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsToggleable
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitColorSwatches
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import androidx.compose.ui.unit.dp
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * 无障碍门禁：图标钮/勾选框/页头返回钮/色板色点必须有读屏语义且点击热区 ≥48dp；
 * 勾选框暴露 toggleable 语义（对齐 Flutter a11y_test 的读屏与 48dp 口径）。
 */
@OptIn(ExperimentalTestApi::class)
class OrbitA11yTest {

    @Test
    fun iconButtonExposesDescriptionAnd48DpTarget() = runSkikoComposeUiTest(size = Size(200f, 200f)) {
        var clicked = false
        setContent {
            OrbitTheme(darkTheme = false) {
                OrbitIconButton(
                    icon = OrbitIconName.plus,
                    contentDescription = "添加任务",
                    onClick = { clicked = true },
                )
            }
        }
        onNodeWithContentDescription("添加任务").assertExists()
        onNode(hasClickAction())
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        assertTrue(clicked)
    }

    @Test
    fun checkboxKeeps48DpTouchTargetAndToggleSemantics() = runSkikoComposeUiTest(size = Size(200f, 200f)) {
        var clicked = false
        setContent {
            OrbitTheme(darkTheme = false) {
                OrbitCheckbox(checked = false, onClick = { clicked = true })
            }
        }
        onNode(hasClickAction())
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .assertIsToggleable()
            .performClick()
        assertTrue(clicked)
    }

    @Test
    fun pageHeaderBackButtonExposesDescriptionAnd48DpTarget() = runSkikoComposeUiTest(size = Size(400f, 200f)) {
        var backed = false
        setContent {
            OrbitTheme(darkTheme = false) {
                OrbitPageHeader(title = "详情", onBack = { backed = true }, glass = false)
            }
        }
        onNodeWithContentDescription("返回").assertExists()
        onNode(hasClickAction())
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        assertTrue(backed)
    }

    @Test
    fun colorSwatchesKeep48DpTargetsAndSelectOnTap() = runSkikoComposeUiTest(size = Size(400f, 200f)) {
        var selected = ""
        setContent {
            OrbitTheme(darkTheme = false) {
                OrbitColorSwatches(
                    hexes = listOf("#EF4444", "#3B82F6"),
                    selectedHex = "#EF4444",
                    onSelected = { selected = it },
                )
            }
        }
        onAllNodes(hasClickAction()).assertCountEquals(2)
        onAllNodes(hasClickAction()).onFirst()
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        assertEquals("#EF4444", selected)
    }
}
