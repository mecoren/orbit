package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class ViewsMemStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 看板/表格 1:1 回归（第十七轮）：五档分组（含按截止日期）、表格六列、
 * 星标行内开关与视图档持久化，对齐 Flutter `kanban_view.dart`/`table_view.dart`。
 */
@OptIn(ExperimentalTestApi::class)
class ViewModesParityTest {

    @Test
    fun boardGroupsAndTableColumnsMatchFlutter() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(ViewsMemStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNode(hasScrollAction()).performScrollToNode(hasText("全部任务"))
        onNodeWithText("全部任务").performClick()
        waitForIdle()

        // 看板：切到看板视图（默认按项目分组，对齐 Flutter todo_kanban_group_by 默认 project）
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("看板").performClick()
        waitForIdle()
        assertTrue(onAllNodesWithText("工作").fetchSemanticsNodes().isNotEmpty(), "看板默认应按项目分组（工作列头缺失）")
        // 切「按状态」：状态三列常驻（含空列）
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("按状态").performScrollTo().performClick()
        waitForIdle()
        // 状态列常驻（顶部筛选芯片也有同名文案，按节点存在判）
        listOf("待办", "进行中", "已完成").forEach { label ->
            assertTrue(onAllNodesWithText(label).fetchSemanticsNodes().size >= 2, "看板列头缺失：$label")
        }

        // 看板分组：按截止日期五桶
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("按截止日期").performScrollTo().performClick()
        waitForIdle()
        listOf("逾期", "今天", "本周", "以后", "无截止日期").forEach { label ->
            assertTrue(onAllNodesWithText(label).fetchSemanticsNodes().isNotEmpty(), "截止分桶列头缺失：$label")
        }
        assertEquals("DUE", repo.settings.kanbanGroupBy)

        // 表格：六列表头 + 星标行内开关 + 视图档持久化
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("表格").performClick()
        waitForIdle()
        listOf("标题", "项目", "标签", "截止", "时长").forEach { label ->
            assertTrue(onAllNodesWithText(label).fetchSemanticsNodes().isNotEmpty(), "表格列头缺失：$label")
        }
        assertEquals("TABLE", repo.settings.taskViewMode)

        val before = repo.activeTasks.count { it.favorite }
        onAllNodesWithContentDescription("收藏").onFirst().performClick()
        waitForIdle()
        assertEquals(before + 1, repo.activeTasks.count { it.favorite })
        mainClock.advanceTimeBy(4_000)
        waitForIdle()

        // 矩阵视图档：列表上下文内复用四象限板面
        onNodeWithContentDescription("列表选项").performClick()
        waitForIdle()
        onNodeWithText("矩阵").performClick()
        waitForIdle()
        listOf("重要且紧急", "重要不紧急", "不重要但紧急", "不重要不紧急").forEach { label ->
            assertTrue(onAllNodesWithText(label).fetchSemanticsNodes().isNotEmpty(), "列表矩阵视图缺象限：$label")
        }
        assertEquals("MATRIX", repo.settings.taskViewMode)
    }

    @Test
    fun searchScreenAlignsFlutterEmptyAndResult() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(ViewsMemStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNode(hasScrollAction()).performScrollToNode(hasText("搜索"))
        onNodeWithText("搜索").performClick()
        waitForIdle()
        onNodeWithText("输入关键词，搜索任务、项目或评论").assertExists()
        onNode(hasSetTextAction()).performTextInput("季度")
        mainClock.advanceTimeBy(500)
        waitForIdle()
        onNodeWithText("任务").assertExists()
        assertTrue(onAllNodesWithText("提交季度项目复盘").fetchSemanticsNodes().isNotEmpty())
    }
}
