package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import kotlinx.datetime.LocalDate
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold

/** 第五十五轮交互：年份步进跨越年代后，年代网格必须跟随当前年份。 */
@OptIn(ExperimentalTestApi::class)
class Round55DatePickerDecadeUiTest {
    @Test
    fun yearArrowsKeepDecadeGridInSyncWithSelectedYear() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(modifier = Modifier.fillMaxSize().background(Color.White)) {
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            showDatePicker(overlay, LocalDate(2027, 1, 15).epochDay(), null) { _, _ -> }
            waitForIdle()

            onNodeWithText("2027年1月").performClick()
            waitForIdle()
            repeat(5) {
                onNodeWithContentDescription("下一年").performClick()
                waitForIdle()
            }
            onNodeWithText("2032 年").assertExists()
            onNodeWithText("2032 年").performClick()
            waitForIdle()

            onNodeWithText("2030 – 2041").assertExists()
            onNodeWithText("2032").assertExists()
        }
}
