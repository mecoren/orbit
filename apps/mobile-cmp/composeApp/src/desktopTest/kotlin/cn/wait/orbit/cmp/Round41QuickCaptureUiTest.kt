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
import cn.wait.orbit.cmp.core.time.dayAndMinutesToMillis
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class CaptureMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十一轮阶段四：快速添加实时解析预览、扩展字段落库与手动选择优先。 */
@OptIn(ExperimentalTestApi::class)
class Round41QuickCaptureUiTest {
    @Test
    fun previewChipsAndExtendedFieldsCreateTask() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(CaptureMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput(
                "明天下午3点到4点半 提前10分钟提醒 每周一三五 !2 #工作 @重要 解析演示",
            )
            waitForIdle()

            onNodeWithText("90 分钟").assertExists()
            onNodeWithText("提前10分钟提醒").assertExists()
            onNodeWithText("每周一三五").assertExists()
            onNodeWithText("P2").assertExists()
            onNodeWithText("#工作").assertExists()
            onNodeWithText("@重要").assertExists()
            onNodeWithContentDescription("清除解析结果").assertExists()

            onNodeWithContentDescription("创建任务").performClick()
            waitForIdle()

            val task = repo.activeTasks.firstOrNull { it.title == "解析演示" }
            assertNotNull(task, "解析后的标题应剥离全部生效 token")
            val tomorrow = todayLocal().epochDay() + 1
            assertEquals(tomorrow, task.dueDate)
            assertEquals(15 * 60, task.dueTime)
            assertEquals(90, task.durationMinutes)
            assertEquals(2, task.priority)
            assertEquals("工作", repo.project(task.projectId)?.title)
            assertTrue(repo.labelsOf(task).any { it.title == "重要" })
            assertEquals(2, task.repeatMode)
            assertEquals(1, task.repeatAfter)
            assertEquals((1 shl 0) or (1 shl 2) or (1 shl 4), task.repeatWeekdays)
            val reminder = task.reminders.firstOrNull()
            assertNotNull(reminder, "提前提醒应生成提醒记录")
            assertEquals(
                dayAndMinutesToMillis(tomorrow, 15 * 60) - 10 * 60_000L,
                reminder.remindAt,
            )
        }

    @Test
    fun manualPriorityWinsAndClearParsedResetsFields() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(CaptureMemoryStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            // 手动优先级锁定后，文本里的 !5 留在标题里且不覆盖手动档位。
            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("明天 !5 手动优先演示")
            waitForIdle()
            onNodeWithText("P5").assertExists()
            onNodeWithContentDescription("优先级").performClick()
            waitForIdle()
            onNodeWithText("高").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).assertIsFocused()
            onNodeWithContentDescription("创建任务").performClick()
            waitForIdle()
            val manualTask = repo.activeTasks.firstOrNull { it.title == "!5 手动优先演示" }
            assertNotNull(manualTask, "被手动选择锁定的 !5 token 应保留在标题中")
            assertEquals(3, manualTask.priority)

            // 一键清除解析结果：标题收敛为纯文本，解析字段全部不再生效。
            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("明天 30分钟 清除解析演示")
            waitForIdle()
            onNodeWithText("30 分钟").assertExists()
            onNodeWithContentDescription("清除解析结果").performClick()
            waitForIdle()
            onNodeWithText("30 分钟").assertDoesNotExist()
            onNodeWithContentDescription("创建任务").performClick()
            waitForIdle()
            val cleared = repo.activeTasks.firstOrNull { it.title == "清除解析演示" }
            assertNotNull(cleared)
            assertTrue(cleared.dueDate != todayLocal().epochDay() + 1, "清除解析后不应再应用文本里的「明天」")
            assertEquals(null, cleared.durationMinutes)
        }
}
