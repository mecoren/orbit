package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class FeaturePhaseStorage : OrbitStorage {
    var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第四十五轮功能覆盖 UI：搜索 2.0 最近搜索/快捷筛选、矩阵多选批量、列表关键词筛选。 */
@OptIn(ExperimentalTestApi::class)
class Round45FeatureUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun searchRecentAndQuickFiltersWorkAndPersistAcrossRestart() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val storage = FeaturePhaseStorage()
            val repo = OrbitRepository(storage)
            repo.createTask(TaskDraft(title = "Alpha 搜索样本"))
            repo.createTask(TaskDraft(title = "Beta 搜索样本"))
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            // 空查询保留原空态标题，同时展示快捷筛选入口。
            onNodeWithText("输入关键词，搜索任务、项目或评论").assertExists()
            onNodeWithText("快捷筛选").assertExists()
            onNodeWithText("逾期").assertExists()

            onNode(hasSetTextAction()).performTextInput("Alpha")
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("Alpha 搜索样本").assertExists()
            assertEquals(listOf("Alpha"), repo.settings.recentSearches, "成功搜索应记入最近搜索")

            onNodeWithContentDescription("清除搜索").performClick()
            waitForIdle()
            onNodeWithText("最近搜索").assertExists()
            onNodeWithText("Alpha").assertExists()
            assertEquals(listOf("Alpha"), OrbitAppState(repo).recentSearches())

            // 点最近搜索回填并出结果。
            onNodeWithText("Alpha").performClick()
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("Alpha 搜索样本").assertExists()

            // 清除输入后删除最近搜索条目。
            onNodeWithContentDescription("清除搜索").performClick()
            waitForIdle()
            onNodeWithContentDescription("删除最近搜索：Alpha").performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("Alpha").fetchSemanticsNodes().isEmpty(), "删除后最近搜索不应保留")

            // 快捷筛选 chip 追加结构化 token 并触发结构化查询。
            onNodeWithText("未完成").performClick()
            mainClock.advanceTimeBy(400)
            waitForIdle()
            onNodeWithText("状态: 未完成 ×").assertExists()
            onNodeWithText("共 2 个任务 · 0 个项目 · 0 条评论").assertExists()

            // 重启语义：同一存储重新加载仓库，最近搜索读取时清洗保留。
            repo.updateSettings { it.copy(recentSearches = listOf(" Alpha ", "alpha", "Beta")) }
            val reloaded = OrbitRepository(storage)
            assertTrue(reloaded.settings.recentSearches.isNotEmpty())
            assertEquals(listOf("Alpha", "Beta"), OrbitAppState(reloaded).recentSearches())
        }

    @Test
    fun matrixViewSupportsLongPressMultiSelectAndBatchComplete() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(FeaturePhaseStorage())
            val today = todayLocal().epochDay()
            val a = repo.createTask(TaskDraft(title = "矩阵批量甲", priority = 3, dueDate = today))
            val b = repo.createTask(TaskDraft(title = "矩阵批量乙", priority = 3, dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("矩阵批量甲").assertExists()
            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("矩阵").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("矩阵批量甲").assertExists()
            onNodeWithText("矩阵批量乙").assertExists()

            // 长按进入多选（showTaskActions → 多选），再点选第二条。
            onNodeWithText("矩阵批量甲").performTouchInput { longClick() }
            waitForIdle()
            onNodeWithText("多选").performScrollTo().performClick()
            waitForIdle()
            onNodeWithText("已选 1 项").assertExists()
            onNodeWithText("矩阵批量乙").performClick()
            waitForIdle()
            onNodeWithText("已选 2 项").assertExists()

            onNodeWithText("完成").performScrollTo().performSemanticsAction(SemanticsActions.OnClick)
            waitForIdle()
            assertEquals(listOf(true, true), listOf(a, b).map { repo.task(it)?.done }, "矩阵批量完成应同时完成两条任务")
        }

    @Test
    fun listFilterSheetKeywordNarrowsAndClears() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(FeaturePhaseStorage())
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "Alpha 筛选任务", dueDate = today))
            repo.createTask(TaskDraft(title = "Beta 筛选任务", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithText("Alpha 筛选任务").assertExists()
            onNodeWithText("Beta 筛选任务").assertExists()
            onNodeWithContentDescription("列表选项").performClick()
            waitForIdle()
            onNodeWithText("筛选").performClick()
            waitForIdle()
            onNodeWithText("关键词").assertExists()
            onNode(hasSetTextAction()).performTextInput("Alpha")
            waitForIdle()

            assertTrue(onAllNodesWithText("Alpha 筛选任务").fetchSemanticsNodes().isNotEmpty())
            assertTrue(onAllNodesWithText("Beta 筛选任务").fetchSemanticsNodes().isEmpty(), "关键词应过滤掉不匹配任务")

            onNodeWithText("清除全部筛选").performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("Beta 筛选任务").fetchSemanticsNodes().isNotEmpty(), "清除筛选应恢复全部任务")
        }
}
