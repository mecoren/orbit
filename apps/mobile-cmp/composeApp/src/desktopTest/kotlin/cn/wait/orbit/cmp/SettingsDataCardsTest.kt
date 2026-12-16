package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class DataCardsStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 设置主页数据操作三卡回归：
 * - 明文导出三入口 + 二次确认弹层（排除回收站开关）；
 * - 数据库维护可执行并在卡内展示量化结果、不改任务数据；
 * - 导入迁移卡四档预设与选文件入口。
 */
@OptIn(ExperimentalTestApi::class)
class SettingsDataCardsTest {

    @Test
    fun settingsDataCardsExportMaintenanceAndImport() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(DataCardsStorage())
        val taskTitles = repo.data.tasks.map { it.title }
        setContent { OrbitApp(repo) }
        waitForIdle()

        onNodeWithContentDescription("更多").performClick()
        waitForIdle()
        onNodeWithText("设置").performClick()
        waitForIdle()

        fun scrollTo(label: String) {
            onNode(hasScrollAction()).performScrollToNode(hasText(label))
            waitForIdle()
        }

        scrollTo("数据导出（明文）")
        onNodeWithText("导出 JSON").assertExists()
        onNodeWithText("导出 CSV").assertExists()
        onNodeWithText("导出日历（ICS）").assertExists()

        onNodeWithText("导出 JSON").performClick()
        waitForIdle()
        onNodeWithText("导出明文数据").assertExists()
        onNodeWithText("排除已删除条目").assertExists()
        onNodeWithText("继续").assertExists()
        onNodeWithText("取消").performClick()
        waitForIdle()
        onNodeWithText("继续").assertDoesNotExist()

        scrollTo("数据库维护")
        // performScrollToNode 可能把按钮停在悬浮底栏下方；上滑露出卡片中段再点。
        onNode(hasScrollAction()).performTouchInput { swipeUp() }
        waitForIdle()
        onNodeWithText("立即维护").assertExists()
        onNodeWithText("立即维护").performClick()
        waitForIdle()
        waitUntil("维护结果回显", 5_000) {
            onAllNodesWithText("快照已重写", substring = true).fetchSemanticsNodes().isNotEmpty()
        }
        onNodeWithText("通知日志清理", substring = true).assertExists()
        assertEquals(taskTitles, repo.data.tasks.map { it.title }, "维护不得改动业务任务")

        scrollTo("导入文件（迁移）")
        onNodeWithText("Orbit 导出格式").assertExists()
        onNodeWithText("Todoist 模板").assertExists()
        onNodeWithText("TickTick 模板").assertExists()
        onNodeWithText("ICS 日历").assertExists()
        onNodeWithText("选择文件并预览导入").assertExists()

        capture("19-settings-data-cards")
    }

    private fun androidx.compose.ui.test.ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        ImageIO.write(image, "png", File(dir, "$name.png"))
        assertTrue(File(dir, "$name.png").length() > 10_000)
    }
}
