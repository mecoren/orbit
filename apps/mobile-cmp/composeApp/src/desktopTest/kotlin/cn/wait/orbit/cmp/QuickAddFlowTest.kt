package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class QuickAddStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 快速添加主链路：输入 + 工具栏设提醒 + 发送。 */
@OptIn(ExperimentalTestApi::class)
class QuickAddFlowTest {

    @Test
    fun createsTaskWithReminderFromToolbar() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(QuickAddStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("新建任务").performClick()
        waitForIdle()
        onNode(hasSetTextAction()).performTextInput("买牛奶")
        waitForIdle()
        onNode(hasSetTextAction()).assertIsFocused()
        onNodeWithContentDescription("提醒").performClick()
        waitForIdle()
        // 今天视图默认截止 18:00 → 快捷档锚定截止（截止前 1 小时）。
        onNodeWithText("截止前 1 小时").performClick()
        waitForIdle()
        // 工具栏弹层关闭后焦点必须回到输入框（IME 不能先收再弹）。
        onNode(hasSetTextAction()).assertIsFocused()
        onNodeWithContentDescription("创建任务").performClick()
        waitForIdle()

        val task = repo.activeTasks.firstOrNull { it.title.contains("买牛奶") }
        assertNotNull(task)
        assertTrue(task.reminders.isNotEmpty(), "快速添加应带上提醒")
    }
}
