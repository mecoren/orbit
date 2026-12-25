package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.AppearanceScreen
import cn.wait.orbit.cmp.ui.screens.StatsScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertTrue

private class ExpressionMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十一轮阶段三：外观主题开关与热力图交互 UI 链路。 */
@OptIn(ExperimentalTestApi::class)
class Round41ExpressionUiTest {
    @Test
    fun appearanceOledAndHighContrastSwitchesPersist() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ExpressionMemoryStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    androidx.compose.runtime.CompositionLocalProvider(
                        LocalOverlay provides overlay,
                        LocalOrbitReduceMotion provides repo.settings.reduceMotion,
                    ) {
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(Modifier.fillMaxSize()) {
                                AppearanceScreen(state)
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            waitForIdle()
            onNodeWithText("纯黑模式").performScrollTo().assertExists()
            onNodeWithText("纯黑模式").performClick()
            waitForIdle()
            assertTrue(repo.settings.oledBlack, "纯黑模式开关应持久化")
            onNodeWithText("高对比度").performScrollTo().performClick()
            waitForIdle()
            assertTrue(repo.settings.highContrast, "高对比度开关应持久化")
        }

    @Test
    fun heatmapTapShowsSelectedDayPill() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ExpressionMemoryStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    androidx.compose.runtime.CompositionLocalProvider(LocalOverlay provides overlay) {
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(Modifier.fillMaxSize()) {
                                StatsScreen(state)
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            waitForIdle()
            onAllNodes(hasVerticalScrollAction).onFirst().performScrollToNode(hasText("完成热力图"))
            waitForIdle()
            onAllNodes(hasContentDescription("热力图选中", substring = true)).fetchSemanticsNodes().let {
                assertTrue(it.isEmpty(), "初始不应有选中日期提示")
            }
            onNodeWithContentDescription("完成热力图，点按或长按拖动选择日期").performTouchInput {
                click(Offset(120f, 60f))
            }
            waitForIdle()
            assertTrue(
                onAllNodes(hasContentDescription("热力图选中", substring = true)).fetchSemanticsNodes().isNotEmpty(),
                "点选热力图格子后应显示选中日期提示",
            )
        }
}
