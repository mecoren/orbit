package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class SyncHardeningUiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十七轮：冲突清空总数/可用性与同步会话解锁态即时刷新。 */
@OptIn(ExperimentalTestApi::class)
class Round57SyncHardeningUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun conflictsClearUsesTotalCountAndWorksWithOnlyHandledRows() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SyncHardeningUiStorage())
        val today = todayLocal().epochDay()
        fun dayMs(day: Int): Long = epochDayStartMillis(day)
        val taskId = repo.createTask(TaskDraft(title = "本地标题"))
        repo.restore(
            repo.data.copy(
                tasks = repo.data.tasks.map { if (it.id == taskId) it.copy(updatedAt = dayMs(today - 2)) else it },
            ),
        )
        repo.mergeFromRemote(
            repo.data.copy(
                tasks = repo.data.tasks.map {
                    if (it.id == taskId) it.copy(title = "远端标题", updatedAt = dayMs(today - 1)) else it
                },
            ),
            baselineMs = dayMs(today - 5),
        )
        val conflict = repo.listConflicts("unresolved", 10).first()
        assertTrue(repo.dismissConflict(conflict.id))
        assertEquals(0, repo.countConflicts("unresolved"))
        assertEquals(1, repo.countConflicts(null))

        setContent { OrbitApp(repo) }
        waitForIdle()
        PendingShortcuts.emit(AppShortcut.PALETTE)
        waitForIdle()
        onNode(hasSetTextAction()).performTextInput("同步冲突")
        onNode(hasSetTextAction()).performKeyInput {
            keyDown(Key.Enter)
            keyUp(Key.Enter)
        }
        waitForIdle()

        onNodeWithText("待处理 0 条").assertExists()
        onNodeWithText("清空").assertIsEnabled()
        onNodeWithText("清空").performClick()
        waitForIdle()
        onNodeWithText(
            "将删除全部 1 条本地冲突记录（含已处置），此操作不可撤销。记录仅存于本机，不影响任务数据与云同步。",
        ).assertExists()
        onAllNodes(androidx.compose.ui.test.hasText("清空")).onLast().performClick()
        waitForIdle()
        assertEquals(0, repo.countConflicts(null), "待处理为空时仍应能清空全部（含已处置）冲突记录")
    }

    @Test
    fun unlockingSyncSessionRefreshesSidebarCloudIndicator() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SyncHardeningUiStorage())
        repo.setSyncPassword("secret-123")
        repo.updateSettings {
            it.copy(
                syncConfig = SyncConfig(
                    serverUrl = "https://example.com",
                    remotePath = "orbit/orbit-sync.enc",
                    autoSyncEnabled = false,
                ),
            )
        }
        repo.lockSyncPassword()

        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNodeWithContentDescription("云同步（已锁定）").assertExists()

        repo.unlockSyncPassword("secret-123")
        waitForIdle()
        onNodeWithContentDescription("云同步").assertExists()
        onNodeWithContentDescription("云同步（已锁定）").assertDoesNotExist()
    }
}
