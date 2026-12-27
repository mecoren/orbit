package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.startOfWeek
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.WeeklyReviewSheet
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class ReviewStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 周回顾三步向导：顺延/排期/唤醒写库，步骤推进与完成提示。 */
@OptIn(ExperimentalTestApi::class)
class WeeklyReviewSheetTest {

    @Test
    fun threeStepsApplyActions() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(ReviewStorage())
        val state = OrbitAppState(repo)
        val overlay = OrbitOverlayState()
        val today = todayLocal().epochDay()
        val overdueId = repo.createTask(TaskDraft(title = "逾期的事", dueDate = today - 1))
        val undatedId = repo.createTask(TaskDraft(title = "没日期的事", dueDate = null))
        val stalledId = repo.createTask(TaskDraft(title = "停着的事", dueDate = today + 5))
        repo.restore(
            repo.data.copy(
                tasks = repo.data.tasks.map {
                    if (it.id == stalledId) it.copy(updatedAt = epochDayStartMillis(today - 10)) else it
                },
            ),
        )

        setContent {
            OrbitTheme(darkTheme = false) {
                // 与 App.kt 根装配同构：Miuix Scaffold 提供 OverlayBottomSheet 的弹层宿主。
                Scaffold(
                    containerColor = Color.Transparent,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        WeeklyReviewSheet(state, overlay)
                    }
                }
            }
        }
        waitForIdle()

        // 第 1 步：逾期 → 明天
        onNodeWithText("周回顾 · 逾期任务").assertExists()
        onNodeWithText("逾期的事").assertExists()
        onAllNodesWithText("明天")[0].performClick()
        waitForIdle()
        assertEquals(today + 1, repo.task(overdueId)?.dueDate)

        onNodeWithText("下一步").performClick()
        waitForIdle()

        // 第 2 步：无日期 → 下周（下周一）
        onNodeWithText("周回顾 · 无日期任务").assertExists()
        val nextMonday = dateFromEpochDay(today).startOfWeek().toEpochDays().toInt() + 7
        onAllNodesWithText("下周")[0].performClick()
        waitForIdle()
        assertEquals(nextMonday, repo.task(undatedId)?.dueDate)

        onNodeWithText("下一步").performClick()
        waitForIdle()

        // 第 3 步：停滞 → 动一动（刷新 updatedAt）
        onNodeWithText("周回顾 · 停滞任务").assertExists()
        onAllNodesWithText("动一动")[0].performClick()
        waitForIdle()
        assertEquals(today, epochDayOfMillis(repo.task(stalledId)!!.updatedAt))

        onNodeWithText("完成回顾").performClick()
        waitForIdle()
        assertTrue(state.toast?.text?.contains("周回顾完成") == true)
    }
}
