package cn.wait.orbit.cmp

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.TextInputFocusGuard
import cn.wait.orbit.cmp.navigation.yieldsToTextEditing
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import org.junit.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 第五十五轮交互：桌面文本编辑期间撤销/重做让位给字段自身。 */
@OptIn(ExperimentalTestApi::class)
class Round55TextUndoGuardUiTest {
    @Test
    fun undoRedoYieldToTextEditingOnly() {
        assertTrue(AppShortcut.UNDO.yieldsToTextEditing(true))
        assertTrue(AppShortcut.REDO.yieldsToTextEditing(true))
        assertFalse(AppShortcut.SEARCH.yieldsToTextEditing(true))
        assertFalse(AppShortcut.UNDO.yieldsToTextEditing(false))
    }

    @Test
    fun orbitTextFieldRegistersFocusAndReleasesWhenDisposed() =
        runSkikoComposeUiTest(size = Size(480f, 320f)) {
            val show = mutableStateOf(true)
            setContent {
                OrbitTheme(darkTheme = false) {
                    if (show.value) {
                        OrbitTextField("草稿文本", {}, "标题")
                    }
                }
            }
            waitForIdle()
            assertFalse(TextInputFocusGuard.isEditingText(), "未聚焦时不应拦截全局快捷键")

            onNode(hasSetTextAction()).performClick()
            waitForIdle()
            assertTrue(TextInputFocusGuard.isEditingText(), "编辑框聚焦后应登记文本焦点")
            assertTrue(AppShortcut.UNDO.yieldsToTextEditing(TextInputFocusGuard.isEditingText()))

            runOnIdle { show.value = false }
            waitForIdle()
            assertFalse(TextInputFocusGuard.isEditingText(), "输入框离树必须释放焦点登记")
        }
}
