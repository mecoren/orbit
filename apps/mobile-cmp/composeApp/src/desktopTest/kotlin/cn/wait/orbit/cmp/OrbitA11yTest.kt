package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import androidx.compose.ui.unit.dp
import org.junit.Test
import kotlin.test.assertTrue

/**
 * 无障碍最小门禁：图标钮必须有 contentDescription 且点击热区 ≥48dp；
 * 勾选框同样是 48dp 热区（视觉 22dp 不缩热区）。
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
    fun checkboxKeeps48DpTouchTarget() = runSkikoComposeUiTest(size = Size(200f, 200f)) {
        setContent {
            OrbitTheme(darkTheme = false) {
                OrbitCheckbox(checked = false, onClick = {})
            }
        }
        onNode(hasClickAction())
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
    }
}
