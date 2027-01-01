package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitConfirmSheet
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import kotlin.time.Clock
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class InteractionFixStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十七轮交互审计修复：确认弹层退场窗提交闸与桌面启动到期提醒送达。 */
@OptIn(ExperimentalTestApi::class)
class Round57InteractionFixUiTest {

    @Test
    fun confirmSheetDoubleTapRunsCallbackOnceAndKeepsLowerSheet() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val overlay = OrbitOverlayState()
            var confirms = 0
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(modifier = Modifier.fillMaxSize().background(Color.White)) {
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            overlay.show {
                OrbitSheet(title = "下层弹层", onDismiss = {}) { Text("下层正文") }
            }
            overlay.show {
                OrbitConfirmSheet(
                    title = "确认删除？",
                    message = "此操作不可撤销。",
                    confirmLabel = "删除",
                    destructive = true,
                    onConfirm = { confirms++ },
                    onDismiss = overlay::dismiss,
                )
            }
            waitForIdle()
            onNodeWithText("删除").assertExists()
            mainClock.autoAdvance = false
            val confirmNode = onNodeWithText("删除")
            confirmNode.performClick()
            confirmNode.performClick()
            mainClock.advanceTimeByFrame()
            mainClock.autoAdvance = true
            mainClock.advanceTimeBy(1_500)
            mainClock.advanceTimeByFrame()
            waitForIdle()
            assertEquals(1, confirms, "退场窗内重复点击确认只能执行一次业务回调")
            assertEquals(1, overlay.depth, "确认层退出后下层弹层应保留，不得被二次摘层")
            onNodeWithText("下层弹层").assertExists()
        }

    @Test
    fun desktopStartupDeliversPastDueReminderInsteadOfSilentlySwallowingIt() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(InteractionFixStorage())
            val id = repo.createTask(TaskDraft(title = "过期提醒任务"))
            val past = Clock.System.now().toEpochMilliseconds() - 60_000
            repo.addReminder(id, past)

            setContent { OrbitApp(repo) }
            waitForIdle()

            assertTrue(
                repo.data.notificationLog.any { it.kind == "reminder_due" && it.taskId == id },
                "桌面启动时应立即送达关闭期间到期的提醒并写入通知历史",
            )
            assertTrue(
                repo.task(id)!!.reminders.all { it.notified },
                "到期提醒应标记为已通知，避免轮询重复触发",
            )
        }
}
