package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitAnimatedNumber
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitSkeletonList
import cn.wait.orbit.cmp.ui.screens.AppearanceScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertTrue

private class MotionTestStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第三十八轮 UI 动效：减弱动态落终态 + 外观偏好持久化。 */
@OptIn(ExperimentalTestApi::class)
class Round38MotionUiTest {
    @Test
    fun reduceMotionSnapsCounterAndKeepsSkeletonSemantics() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            mainClock.autoAdvance = false
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOrbitReduceMotion provides true) {
                        Column(modifier = Modifier.fillMaxSize().padding(16.dp)) {
                            OrbitAnimatedNumber(value = 42, fontSize = 24)
                            OrbitSkeletonList(rows = 2, modifier = Modifier.padding(top = 12.dp))
                        }
                    }
                }
            }
            mainClock.advanceTimeByFrame()
            onNodeWithText("42").assertExists()
            onNodeWithContentDescription("加载中").assertExists()
        }

    @Test
    fun appearanceReduceMotionSwitchPersists() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(MotionTestStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(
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
            onNodeWithText("减弱动态效果").performScrollTo().assertExists()
            onNodeWithText("减弱动态效果").performClick()
            waitForIdle()
            assertTrue(repo.settings.reduceMotion, "开关应持久化到设置")
        }
}
