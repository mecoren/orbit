package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class Round24UiStorage(initial: OrbitData = OrbitData()) : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), initial)
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十四轮 UI 回归：今天视图九档持久化、快速添加 NLP/默认值、回收站三秒与两段确认。 */
@OptIn(ExperimentalTestApi::class)
class Round24ParityTest {

    @Test
    fun todayViewMenuListsNineViewsAndPersists() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round24UiStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("视图选项").performClick()
        waitForIdle()
        QuickView.entries.forEach { view ->
            onAllNodesWithText(view.label)[0].assertExists()
        }
        onNodeWithText("收藏").performClick()
        waitForIdle()
        assertEquals("FAVORITE", repo.settings.todayQuickView)
        onNodeWithContentDescription("视图菜单").assertExists()

        onNodeWithContentDescription("视图菜单").performClick()
        waitForIdle()
        onAllNodesWithText("今天")[0].performClick()
        waitForIdle()
        assertEquals("TODAY", repo.settings.todayQuickView)
        onNodeWithContentDescription("视图选项").assertExists()
    }

    @Test
    fun quickAddNlpParsesDateProjectLabelAndDefaultsStartToday() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val seed = OrbitData(
            projects = listOf(Project(id = 1, uuid = "p1", title = "工作")),
            labels = listOf(Label(id = 1, title = "紧急", hexColor = "#EF4444")),
        )
        val repo = OrbitRepository(Round24UiStorage(seed))
        val today = todayLocal()
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("新建任务").performClick()
        waitForIdle()
        onNode(hasSetTextAction()).performTextInput("明晚8点 !2 #工作 @紧急 开会")
        waitForIdle()
        onNodeWithContentDescription("创建任务").performClick()
        waitForIdle()

        val task = repo.activeTasks.firstOrNull { it.title == "开会" }
        assertNotNull(task)
        assertEquals(today.epochDay() + 1, task.dueDate)
        assertEquals(20 * 60, task.dueTime)
        assertEquals(2, task.priority)
        assertEquals(1L, task.projectId)
        assertEquals(listOf(1L), task.labelIds)
        assertEquals(today.epochDay(), task.startDate, "快速添加默认开始日期今天")
    }

    @Test
    fun trashPurgeRequiresThreeSecondHoldAndClearIsTwoStep() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round24UiStorage())
        val first = repo.createTask(TaskDraft(title = "待删甲"))
        val second = repo.createTask(TaskDraft(title = "待删乙"))
        repo.softDelete(first)
        repo.softDelete(second)
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNode(hasScrollAction()).performScrollToNode(hasText("回收站"))
        waitForIdle()
        onNodeWithText("回收站").performClick()
        waitForIdle()
        onNodeWithText("待删甲").assertExists()

        // 行长按菜单 → 彻底删除（3 秒冷静期）
        onNodeWithText("待删甲").performTouchInput { longClick() }
        waitForIdle()
        onAllNodesWithText("恢复")[0].assertExists()
        // 行尾侧滑动作层也含「彻底删除」文案；长按菜单项在语义树最后。
        onAllNodesWithText("彻底删除").onLast().performClick()
        waitForIdle()
        onNodeWithText("确定要彻底删除「待删甲」吗？", substring = true).assertExists()
        mainClock.advanceTimeBy(3_200)
        waitForIdle()
        onAllNodesWithText("彻底删除").onLast().performClick()
        waitUntil("彻底删除单条", 5_000) { repo.trashTasks.none { it.id == first } }
        // 撤销轻提示贴顶部，先等它收掉再点页头「清空」。
        mainClock.advanceTimeBy(5_000)
        waitForIdle()

        // 清空：两段确认各 3 秒
        onNodeWithText("清空").performClick()
        waitForIdle()
        onNodeWithText("确定要清空回收站中的 1 个任务吗？", substring = true).assertExists()
        mainClock.advanceTimeBy(3_200)
        waitForIdle()
        onNodeWithText("继续").performClick()
        waitForIdle()
        onNodeWithText("再次确认：清空回收站").assertExists()
        onNodeWithText("即将永久删除 1 个任务", substring = true).assertExists()
        mainClock.advanceTimeBy(3_200)
        waitForIdle()
        onNodeWithText("清空回收站").performClick()
        waitUntil("清空回收站", 5_000) { repo.trashTasks.isEmpty() }
        assertTrue(repo.trashTasks.isEmpty())
    }
}
