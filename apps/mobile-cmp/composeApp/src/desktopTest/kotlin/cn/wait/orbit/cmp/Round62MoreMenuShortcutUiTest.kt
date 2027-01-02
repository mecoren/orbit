package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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

private class Round62MoreMenuStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十二轮：「更多」导航菜单打开时全局快捷键让位，Esc 先关菜单不返回底层页。 */
@OptIn(ExperimentalTestApi::class)
class Round62MoreMenuShortcutUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun globalShortcutsYieldWhileMoreMenuOpenAndBackClosesMenu() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round62MoreMenuStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("更多").performClick()
            waitForIdle()
            onNodeWithText("完成历史").assertExists()

            PendingShortcuts.emit(AppShortcut.NEW_TASK)
            waitForIdle()
            onAllNodesWithContentDescription("更多操作").assertCountEquals(0)
            onNodeWithText("完成历史").assertExists()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onAllNodesWithContentDescription("命令面板").assertCountEquals(0)
            onNodeWithText("完成历史").assertExists()

            PendingShortcuts.emit(AppShortcut.SEARCH)
            waitForIdle()
            onAllNodesWithText("输入关键词，搜索任务、项目或评论").assertCountEquals(0)
            onNodeWithText("完成历史").assertExists()

            PendingShortcuts.emit(AppShortcut.SETTINGS)
            waitForIdle()
            onNodeWithContentDescription("视图菜单").assertExists()
            onNodeWithText("完成历史").assertExists()

            PendingShortcuts.emit(AppShortcut.BACK)
            waitForIdle()
            onAllNodesWithText("完成历史").assertCountEquals(0)
            onNodeWithContentDescription("视图菜单").assertExists()
        }
}
