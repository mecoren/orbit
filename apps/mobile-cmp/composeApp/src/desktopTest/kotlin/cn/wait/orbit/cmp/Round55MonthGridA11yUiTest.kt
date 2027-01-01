package cn.wait.orbit.cmp

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import org.junit.Test
import kotlin.test.assertEquals

/** 第五十五轮可访问性：月历日格可被键盘/读屏激活，并保留长按新建入口。 */
@OptIn(ExperimentalTestApi::class)
class Round55MonthGridA11yUiTest {
    @Test
    fun dayCellExposesClickActionAndLongPress() =
        runSkikoComposeUiTest(size = Size(520f, 640f)) {
            val selected = mutableStateOf<Int?>(null)
            val longPressed = mutableStateOf<Int?>(null)
            setContent {
                OrbitTheme(darkTheme = false) {
                    OrbitMonthGrid(
                        year = 2027,
                        month = 1,
                        selectedDay = selected.value,
                        onSelectDay = { selected.value = it },
                        onLongPressDay = { longPressed.value = it },
                    )
                }
            }
            waitForIdle()

            val cell = onNodeWithContentDescription("2027年1月2日")
            cell.assertHasClickAction()
            cell.performClick()
            waitForIdle()
            assertEquals(2, selected.value, "可访问点击应选中对应日期")

            cell.performTouchInput { longClick() }
            waitForIdle()
            assertEquals(2, longPressed.value, "长按日期仍应触发新建入口")
        }
}
