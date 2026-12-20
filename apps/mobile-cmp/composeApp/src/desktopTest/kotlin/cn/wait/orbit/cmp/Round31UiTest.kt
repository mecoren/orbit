package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class Round31UiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 第三十一轮 UI 交互：侧栏云同步信息面板入口与设置主页同步控件。 */
@OptIn(ExperimentalTestApi::class)
class Round31UiTest {

    @Test
    fun sidebarCloudIconOpensSyncInfoSheet() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round31UiStorage())
        assertTrue(repo.setSyncPassword("secret-123"))
        repo.updateSettings {
            it.copy(syncConfig = it.syncConfig.copy(serverUrl = "https://dav.example.com", enabled = true))
        }
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("清单").performClick()
        waitForIdle()
        onNodeWithContentDescription("云同步").performClick()
        waitForIdle()

        onNodeWithText("上次同步").assertExists()
        onNodeWithText("下次自动同步").assertExists()
        onNodeWithText("云同步设置").assertExists()
        onNodeWithText("立即同步").assertExists()
    }

    @Test
    fun settingsHomeShowsSyncControlAndLockedHint() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(Round31UiStorage())
        repo.updateSettings {
            it.copy(syncConfig = it.syncConfig.copy(serverUrl = "https://dav.example.com", enabled = true))
        }
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()
        onNodeWithText("立即同步").assertExists()
        onNodeWithText("同步密码未解锁，请先到云同步设置中解锁").assertExists()
    }
}
