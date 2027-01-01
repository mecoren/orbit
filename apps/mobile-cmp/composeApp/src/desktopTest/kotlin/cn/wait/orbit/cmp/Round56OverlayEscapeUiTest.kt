package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test

private class EscLayerStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十六轮：命令面板上叠帮助浮层时，Esc 每次只关闭一层（单一归属由窗口冒泡兜底保证）。 */
@OptIn(ExperimentalTestApi::class)
class Round56OverlayEscapeUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun escapeClosesHelpThenPaletteOneLayerAtATime() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(EscLayerStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("快捷键")
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Enter)
                keyUp(Key.Enter)
            }
            waitForIdle()
            onNodeWithContentDescription("快捷键与查询语法").assertExists()
            onNodeWithContentDescription("命令面板").assertExists()

            // 第一次 Esc：只关帮助浮层，命令面板保留。
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Escape)
                keyUp(Key.Escape)
            }
            waitForIdle()
            onNodeWithContentDescription("快捷键与查询语法").assertDoesNotExist()
            onNodeWithContentDescription("命令面板").assertExists()

            // 第二次 Esc：再关命令面板。
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Escape)
                keyUp(Key.Escape)
            }
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()
        }
}
