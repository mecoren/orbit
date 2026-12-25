package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.SettingsScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertEquals

private class InteractionMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十二轮：参考 c001apk / Melox 的交互升级 UI 断言。 */
@OptIn(ExperimentalTestApi::class)
class Round42InteractionUiTest {
    @Test
    fun taskExpansionReopensAfterBackWithStableSource() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(InteractionMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            repeat(2) {
                onAllNodesWithText("写移动端对齐方案").onFirst().performClick()
                waitForIdle()
                onNodeWithText("任务详情").assertExists()
                onAllNodesWithText("写移动端对齐方案").fetchSemanticsNodes().let { nodes ->
                    check(nodes.size == 1) { "详情页打开后任务标题应只在当前页可见，实际 ${nodes.size}" }
                }
                onNodeWithContentDescription("返回").performClick()
                waitForIdle()
                onNodeWithText("任务详情").assertDoesNotExist()
                onNodeWithText("每日容量").assertExists()
            }
        }

    @Test
    fun settingsSearchFiltersAndNavigatesToSubpage() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(InteractionMemoryStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(Modifier.fillMaxSize()) {
                                SettingsScreen(state)
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            waitForIdle()

            onNode(hasSetTextAction()).performTextInput("纯黑")
            waitForIdle()
            onNodeWithText("外观设置").assertExists()
            onNodeWithText("外观设置").performClick()
            waitForIdle()
            assertEquals(Screen.Appearance, state.currentScreen)

            onNode(hasSetTextAction()).performTextInput("zzz不存在")
            waitForIdle()
            onNodeWithText("没有匹配「zzz不存在」的设置项；可试试「同步」「外观」「备份」「标签」。").assertExists()
            onNodeWithContentDescription("清除设置搜索").performClick()
            waitForIdle()
            onNodeWithText("同步").assertExists()
        }
}
