package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.PlanDaySheet
import kotlinx.datetime.LocalDateTime
import kotlinx.serialization.json.Json
import org.junit.Test
import java.io.File
import javax.imageio.ImageIO
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class PlanSheetStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/**
 * 规划今天弹层：作息选档落库后按新工作窗重算，勾选应用写开始时刻/我的一天
 * 且不动截止日期。`now` 固定注入，用例不随墙钟漂移。
 */
@OptIn(ExperimentalTestApi::class)
class PlanDaySheetTest {

    @Test
    fun prefsThenApplyWritesStartAndMyDay() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(PlanSheetStorage())
        val state = OrbitAppState(repo)
        val overlay = OrbitOverlayState()
        val today = todayLocal().epochDay()
        val overdueId = repo.createTask(
            TaskDraft(title = "逾期的事", dueDate = today - 1, durationMinutes = 30),
        )
        val todayId = repo.createTask(
            TaskDraft(title = "今天的事", dueDate = today, durationMinutes = 30),
        )
        val now = LocalDateTime(
            todayLocal().year,
            todayLocal().month.number,
            todayLocal().day,
            8,
            0,
        )

        overlay.show { PlanDaySheet(state, overlay, now) }
        setContent {
            OrbitTheme(darkTheme = false) {
                Scaffold(
                    containerColor = Color.Transparent,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        OrbitOverlayHost(overlay)
                    }
                }
            }
        }
        waitForIdle()

        onNodeWithText("规划今天").assertExists()
        onNodeWithText("逾期的事").assertExists()
        onNodeWithText("应用到 2 条任务").assertExists()
        capture("01b-plan-day")

        // 作息：工作开始改到 10:00
        onNodeWithText("排程作息").performClick()
        waitForIdle()
        onNodeWithText("工作开始").performClick()
        waitForIdle()
        onAllNodesWithText("10:00")[0].performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("保存作息").performClick()
        waitForIdle()
        assertEquals(10 * 60, repo.dayPlanPrefs().workStartMinute)

        // 应用：逾期 10:00-10:30，今天 10:30-11:00
        onNodeWithText("应用到 2 条任务").performClick()
        waitForIdle()
        assertEquals(today, repo.task(overdueId)?.myDayDate)
        assertEquals(10 * 60, repo.task(overdueId)?.startTime)
        assertEquals(today, repo.task(overdueId)?.startDate)
        assertEquals(today, repo.task(todayId)?.startDate)
        assertEquals(10 * 60 + 30, repo.task(todayId)?.startTime)
        assertEquals(today, repo.task(todayId)?.dueDate, "不得修改截止日期")

        // 第五十九轮：应用后按钮锁存为「已应用」，防止连点重复写库/覆盖撤销快照；
        // 改选勾选后解除锁存可再次应用。
        onNodeWithText("已应用").assertExists()
        onNodeWithText("今天的事").performClick()
        waitForIdle()
        onNodeWithText("应用到 1 条任务").assertExists()
    }

    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "$name.png")
        ImageIO.write(image, "png", file)
        assertTrue(file.length() > 10_000, "screenshot too small: ${file.length()} bytes")
        println("SCREENSHOT_OK ${file.absolutePath} ${file.length()} bytes")
    }
}
