package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitModalPresence
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import kotlin.test.assertEquals

/** 第四十九轮交互：程序化关闭弹层也走 Miuix 退场动画，不瞬间摘层。 */
@OptIn(ExperimentalTestApi::class)
class Round49InteractionUiTest {
    @Test
    fun programmaticSheetDismissKeepsLayerUntilExitAnimationFinishes() =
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
            overlay.show {
                OrbitSheet(title = "确认操作", onDismiss = overlay::dismiss) {
                    Text("弹层正文")
                }
            }
            waitForIdle()
            onNodeWithText("确认操作").assertExists()

            mainClock.autoAdvance = false
            overlay.dismiss()
            assertEquals(1, overlay.depth, "程序化关闭应保留层直到退场动画结束")
            mainClock.advanceTimeByFrame()
            onNodeWithText("确认操作").assertExists()
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            assertEquals(0, overlay.depth, "退场动画结束后应收口摘层")
            onNodeWithText("确认操作").assertDoesNotExist()
        }

    @Test
    fun sheetDismissThenNewLayerKeepsNewTopLayer() =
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
            overlay.show {
                OrbitSheet(title = "旧弹层", onDismiss = overlay::dismiss) {
                    Text("旧正文")
                }
            }
            waitForIdle()
            onNodeWithText("旧弹层").assertExists()

            mainClock.autoAdvance = false
            overlay.dismiss()
            overlay.show {
                OrbitSheet(title = "新弹层", onDismiss = overlay::dismiss) {
                    Text("新正文")
                }
            }
            mainClock.advanceTimeByFrame()
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            assertEquals(1, overlay.depth, "旧层收尾只摘自己，不得误弹新压入的层")
            onNodeWithText("旧弹层").assertDoesNotExist()
            onNodeWithText("新弹层").assertExists()
        }

    @Test
    fun centeredOverlayPresenceAnimatesOutBeforeRemoval() =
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
            overlay.show {
                OrbitModalPresence { presence ->
                    Box(modifier = Modifier.fillMaxSize().graphicsLayer { alpha = presence() }) {
                        Text("居中浮层")
                    }
                }
            }
            waitForIdle()
            onNodeWithText("居中浮层").assertExists()

            mainClock.autoAdvance = false
            overlay.dismiss()
            assertEquals(1, overlay.depth, "居中浮层应先播退场动画")
            mainClock.advanceTimeByFrame()
            onNodeWithText("居中浮层").assertExists()
            mainClock.advanceTimeBy(800)
            mainClock.advanceTimeByFrame()
            assertEquals(0, overlay.depth, "退场动画结束后应摘层")
            onNodeWithText("居中浮层").assertDoesNotExist()
        }

    @Test
    fun sequentialDismissClosesTopThenNextSheetInSameFrame() =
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
            overlay.show {
                OrbitSheet(title = "下层弹层", onDismiss = overlay::dismiss) {
                    Text("下层正文")
                }
            }
            overlay.show {
                OrbitSheet(title = "上层弹层", onDismiss = overlay::dismiss) {
                    Text("上层正文")
                }
            }
            waitForIdle()
            onNodeWithText("上层弹层").assertExists()
            onNodeWithText("下层弹层").assertExists()

            mainClock.autoAdvance = false
            overlay.dismiss()
            overlay.dismiss()
            mainClock.advanceTimeByFrame()
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            assertEquals(0, overlay.depth, "连续两次 dismiss 应与同步栈口径一致关闭两层")
            onNodeWithText("上层弹层").assertDoesNotExist()
            onNodeWithText("下层弹层").assertDoesNotExist()
        }
}
