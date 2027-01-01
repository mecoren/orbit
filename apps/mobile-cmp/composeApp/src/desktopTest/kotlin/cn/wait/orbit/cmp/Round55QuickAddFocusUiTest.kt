package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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

private class QuickAddFocusStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十五轮交互：命令面板接力打开快速添加后，选择器关闭仍要把焦点还给输入框。 */
@OptIn(ExperimentalTestApi::class)
class Round55QuickAddFocusUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun pickerFromPaletteLaunchedQuickAddRestoresInputFocus() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(QuickAddFocusStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("新建任务")
            waitForIdle()
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Enter)
                keyUp(Key.Enter)
            }
            waitForIdle()
            onNodeWithContentDescription("命令面板").assertDoesNotExist()

            onNode(hasSetTextAction()).performTextInput("面板接力")
            waitForIdle()
            onNodeWithContentDescription("提醒").performClick()
            waitForIdle()
            onNodeWithText("截止前 1 小时").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).assertIsFocused()
        }
}
