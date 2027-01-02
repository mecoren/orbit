package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.navigation.ToastState
import cn.wait.orbit.cmp.ui.components.OrbitToastHost
import org.junit.Test
import kotlin.test.assertEquals

/** 第六十二轮：撤销后紧接发布的「重做」提示在同一位置，双击不应误触重做；退场旧层动作失效。 */
@OptIn(ExperimentalTestApi::class)
class Round62ToastActionGuardUiTest {
    @Test
    fun doubleTapUndoDoesNotTriggerFreshRedoToast() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            var undos = 0
            var redos = 0
            val toast = mutableStateOf<ToastState?>(null)
            toast.value = ToastState(
                id = 1L,
                text = "已删除任务",
                actionLabel = "撤销",
                onAction = {
                    undos++
                    toast.value = ToastState(
                        id = 2L,
                        text = "已撤销",
                        actionLabel = "重做",
                        onAction = { redos++ },
                    )
                },
            )
            setContent {
                OrbitTheme(darkTheme = false) {
                    Box(Modifier.fillMaxSize()) {
                        OrbitToastHost(toast.value, onDismiss = { toast.value = null })
                    }
                }
            }
            waitForIdle()

            onNodeWithText("撤销").performClick()
            waitForIdle()
            assertEquals(1, undos)
            onNodeWithText("重做").assertExists()

            onNodeWithText("重做").performClick()
            waitForIdle()
            assertEquals(0, redos, "双击撤销后紧接落在重做钮上的第二下应被防抖窗拦截")
        }
}
