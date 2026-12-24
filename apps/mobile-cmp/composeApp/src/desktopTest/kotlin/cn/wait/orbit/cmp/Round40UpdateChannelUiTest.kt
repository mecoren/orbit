package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.AboutScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertEquals

private class ChannelMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十轮阶段二：关于页更新通道选择、持久化与全量导入保留本机通道。 */
@OptIn(ExperimentalTestApi::class)
class Round40UpdateChannelUiTest {
    @Test
    fun aboutUpdateChannelDropdownPersistsSelection() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ChannelMemoryStorage())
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
                                AboutScreen(state)
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            waitForIdle()
            onNodeWithText("更新通道").performScrollTo().assertExists()
            onNodeWithText("仅接收正式版更新").assertExists()
            onNodeWithText("更新通道").performClick()
            waitForIdle()
            onNodeWithText("预览版").performClick()
            waitForIdle()
            assertEquals("BETA", repo.settings.updateChannel)
            onNodeWithText("接收 main 预览构建（可能不稳定）").assertExists()

            // 切回稳定版
            onNodeWithText("更新通道").performClick()
            waitForIdle()
            onNodeWithText("稳定版").performClick()
            waitForIdle()
            assertEquals("STABLE", repo.settings.updateChannel)
        }

    @Test
    fun importJsonKeepsLocalUpdateChannel() {
        val source = OrbitRepository(ChannelMemoryStorage())
        source.updateSettings { it.copy(updateChannel = "STABLE") }
        val backup = source.exportJson()
        val target = OrbitRepository(ChannelMemoryStorage())
        target.updateSettings { it.copy(updateChannel = "BETA") }
        target.importJson(backup)
        assertEquals("BETA", target.settings.updateChannel, "全量备份导入不应覆盖本机更新通道")
    }
}
