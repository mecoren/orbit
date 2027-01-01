package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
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

private class PasswordErrorStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十六轮：主密码弹层校验错误在开始修改任一输入后立即消失。 */
@OptIn(ExperimentalTestApi::class)
class Round56PasswordErrorUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun editingPasswordFieldsClearsStaleValidationError() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(PasswordErrorStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SETTINGS)
            waitForIdle()
            val row = onNode(hasClickAction() and hasText("数据库为明文"))
            row.performScrollTo()
            row.performSemanticsAction(SemanticsActions.OnClick)
            waitForIdle()
            onNodeWithText("开启本机加密").assertExists()

            // 页面底层还有设置搜索框，弹层内两格依次为新主密码与确认密码。
            val fields = onAllNodes(hasSetTextAction())
            fields[1].performTextInput("123456")
            fields[2].performTextInput("654321")
            waitForIdle()
            onNodeWithText("开启加密").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("两次输入不一致").assertExists()

            // 修改确认密码（改为一致）即收起过期错误红字。
            fields[2].performTextReplacement("123456")
            waitForIdle()
            onNodeWithText("两次输入不一致").assertDoesNotExist()
        }
}
