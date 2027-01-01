package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.ui.components.TimePresetRow
import org.junit.Test
import kotlin.test.assertEquals

/** 第五十六轮：日期选择器展开「自定义」时刻不覆盖已有预设时间。 */
@OptIn(ExperimentalTestApi::class)
class Round56TimePresetUiTest {
    @Test
    fun openingCustomTimeKeepsExistingPresetValue() =
        runSkikoComposeUiTest(size = Size(412f, 320f)) {
            var selected: Int? = 18 * 60
            setContent {
                OrbitTheme(darkTheme = false) {
                    Column(
                        modifier =
                            Modifier
                                .fillMaxSize()
                                .background(OrbitTheme.colors.background)
                                .padding(16.dp),
                    ) {
                        TimePresetRow(selectedMinutes = selected, onSelect = { selected = it })
                    }
                }
            }
            waitForIdle()

            onNodeWithText("自定义").performClick()
            waitForIdle()
            assertEquals(18 * 60, selected, "点开自定义只应展开滚轮，不得把已有 18:00 覆盖为 09:00")
        }
}
