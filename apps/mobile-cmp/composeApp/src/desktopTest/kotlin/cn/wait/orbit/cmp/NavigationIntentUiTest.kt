package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.NavIntent
import cn.wait.orbit.cmp.navigation.PendingNavigation
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class IntentStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

private class CountingStorage(initial: String) : OrbitStorage {
    var text: String? = initial
    var writes: Int = 0
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
        writes++
    }
}

/** 存活期外部意图：StateFlow 写入后已组合的 UI 必须立即响应（热进程通知点击）。 */
@OptIn(ExperimentalTestApi::class)
class NavigationIntentUiTest {

    @After
    fun clean() {
        PendingNavigation.consume()
        PendingShortcuts.consume()
    }

    @Test
    fun liveOpenTaskIntentNavigatesToDetail() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(IntentStorage())
        val taskId = repo.activeTasks.first { !it.done }.id
        setContent { OrbitApp(repo) }
        waitForIdle()

        PendingNavigation.emit(NavIntent.OpenTask(taskId))
        waitForIdle()

        onNodeWithText("任务详情").assertExists()
        assertEquals(taskId, repo.task(taskId)?.id)
    }

    @Test
    fun desktopShortcutEventsDriveSearchQuickAddSettingsAndBack() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(IntentStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()

        PendingShortcuts.emit(AppShortcut.SEARCH)
        waitForIdle()
        onNodeWithText("输入关键词，搜索任务、项目或评论").assertExists()

        PendingShortcuts.emit(AppShortcut.BACK)
        waitForIdle()
        // 模块历史回到今天页签根（视图菜单标题存在）。
        onNodeWithContentDescription("视图菜单").assertExists()

        PendingShortcuts.emit(AppShortcut.NEW_TASK)
        waitForIdle()
        onNodeWithContentDescription("更多操作").assertExists()

        PendingShortcuts.emit(AppShortcut.BACK)
        waitForIdle()
        onAllNodesWithContentDescription("更多操作").assertCountEquals(0)

        PendingShortcuts.emit(AppShortcut.SETTINGS)
        waitForIdle()
        onNodeWithText("设置").assertExists()
    }

    @Test
    fun liveReminderCompleteActionApplies() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(IntentStorage())
        val taskId = repo.activeTasks.first { !it.done }.id
        setContent { OrbitApp(repo) }
        waitForIdle()

        PendingNavigation.emit(NavIntent.ReminderAction(taskId, "complete"))
        waitForIdle()

        assertTrue(repo.task(taskId)?.done == true)
    }
}

/** 后台单飞落盘：高频 mutation 合并写、最终快照完整。 */
class AsyncPersistTest {

    @Test
    fun coalescesWritesAndFlushesLatestSnapshot() = runBlocking {
        val storage = CountingStorage(Json.encodeToString(OrbitData.serializer(), OrbitData()))
        val repo = OrbitRepository(storage, asyncPersist = true)
        repeat(50) { repo.createTask(TaskDraft(title = "批量任务 $it")) }

        repo.flush()

        val saved = Json.decodeFromString(OrbitData.serializer(), storage.text!!)
        assertEquals(50, saved.tasks.size)
        assertTrue(storage.writes <= 10, "后台写盘应合并，实际 ${storage.writes} 次")
    }
}
