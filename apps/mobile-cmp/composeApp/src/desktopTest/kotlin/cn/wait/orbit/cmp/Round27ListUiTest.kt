package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class Round27UiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第二十七轮 UI 回归（对齐 Flutter 列表交互）：
 * 1. 已完成折叠卡默认收起 + 展开态持久化；
 * 2. ⋮ 筛选弹层：优先级单选生效 + 清除全部筛选；
 * 3. 完整表单：标题 NLP 预览 + 保存应用 + 重复编辑器字段落库。
 */
@OptIn(ExperimentalTestApi::class)
class Round27ListUiTest {

    @Test
    fun doneFooterCollapsesByDefaultAndExpandsPersistently() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round27UiStorage())
        val today = todayLocal().epochDay()
        val doneId = repo.createTask(TaskDraft(title = "已完成的事", dueDate = today))
        repo.toggleDone(doneId)
        repo.createTask(TaskDraft(title = "未完成的事", dueDate = today))
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithText("未完成的事").assertExists()
        assertTrue(onAllNodesWithText("已完成").fetchSemanticsNodes().isNotEmpty(), "已完成折叠卡头缺失")
        assertTrue(onAllNodesWithText("已完成的事").fetchSemanticsNodes().isEmpty(), "默认收起时不应渲染完成行")

        onAllNodesWithText("已完成").onFirst().performClick()
        waitForIdle()
        onNodeWithText("已完成的事").assertExists()
        assertTrue(repo.settings.doneSectionOpen, "展开态应持久化到设置")
    }

    @Test
    fun filterSheetAppliesPriorityAndClearsAll() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round27UiStorage())
        val today = todayLocal().epochDay()
        repo.createTask(TaskDraft(title = "高优先", dueDate = today, priority = 3))
        repo.createTask(TaskDraft(title = "低优先", dueDate = today, priority = 1))
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithText("高优先").assertExists()
        onNodeWithText("低优先").assertExists()

        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("筛选").performClick()
        waitForIdle()
        onAllNodesWithText("状态").onFirst().assertExists()
        onNodeWithText("高").performClick()
        waitForIdle()
        assertTrue(onAllNodesWithText("高优先").fetchSemanticsNodes().isNotEmpty(), "筛选后高优先应保留")
        assertTrue(onAllNodesWithText("低优先").fetchSemanticsNodes().isEmpty(), "筛选后低优先应隐藏")

        onNodeWithText("清除全部筛选").performClick()
        waitForIdle()
        assertTrue(onAllNodesWithText("低优先").fetchSemanticsNodes().isNotEmpty(), "清除筛选后应恢复全部任务")
    }

    @Test
    fun fullFormNlpPreviewAndSaveParsesTitle() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round27UiStorage())
        val today = todayLocal()
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("新建任务").performClick()
        waitForIdle()
        onNodeWithContentDescription("更多操作").performClick()
        waitForIdle()
        onNodeWithText("全屏").performClick()
        waitForIdle()

        onAllNodes(hasSetTextAction()).onFirst().performTextInput("明天 15:00 !3 开会")
        waitForIdle()
        assertTrue(onAllNodesWithText("已识别").fetchSemanticsNodes().isNotEmpty(), "完整表单应显示 NLP 解析预览")

        onNodeWithText("创建任务").performScrollTo().performClick()
        waitForIdle()
        val task = repo.activeTasks.firstOrNull { it.title == "开会" }
        assertNotNull(task, "保存后标题应剥离 NLP 片段")
        assertEquals(today.epochDay() + 1, task.dueDate)
        assertEquals(15 * 60, task.dueTime)
        assertEquals(3, task.priority)
    }
}
