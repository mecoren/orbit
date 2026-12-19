package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.ProjectEditScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class Round28UiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

private class Round28SeedStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第二十八轮 UI 回归：计划内折叠持久化 + 议程切换自动定位今天 + 项目编辑预览卡/页头菜单。 */
@OptIn(ExperimentalTestApi::class)
class Round28InteractionUiTest {
    @Test
    fun plannedGroupCollapsePersistsToSettings() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28UiStorage())
            val today = todayLocal().epochDay()
            repo.createTask(TaskDraft(title = "今天折叠任务", dueDate = today))
            repo.createTask(TaskDraft(title = "明天折叠任务", dueDate = today + 1))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("清单").performClick()
            waitForIdle()
            onNode(hasScrollAction()).performScrollToNode(hasText("计划内"))
            onNodeWithText("计划内").performClick()
            waitForIdle()

            onNodeWithText("今天折叠任务").assertExists()
            assertTrue(onAllNodesWithText("今天").fetchSemanticsNodes().isNotEmpty(), "计划内应有今天分组头")
            onAllNodesWithText("今天")[0].performClick()
            waitForIdle()
            assertTrue(onAllNodesWithText("今天折叠任务").fetchSemanticsNodes().isEmpty(), "折叠后今天组任务应隐藏")
            assertTrue(onAllNodesWithText("明天折叠任务").fetchSemanticsNodes().isNotEmpty(), "其他组不受影响")
            assertEquals("today", repo.settings.plannedCollapsed)
        }

    @Test
    fun projectEditShowsFourPreviewCardsAndHeaderMenu() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28SeedStorage())
            val project = repo.projects.first { it.title == "工作" }
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        // 与 OrbitRoot 同构：Miuix Scaffold 提供 OverlayBottomSheet 弹层宿主。
                        Scaffold(
                            modifier = Modifier.fillMaxSize(),
                            containerColor = Color.Transparent,
                            contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        ) {
                            Box(Modifier.fillMaxSize()) {
                                ProjectEditScreen(state, project.id)
                                OrbitOverlayHost(overlay)
                            }
                        }
                    }
                }
            }
            waitForIdle()

            listOf("列表视图", "看板视图", "表格视图", "矩阵视图").forEach { label ->
                onNodeWithText(label).assertExists()
            }
            onNodeWithText("看板视图").performClick()
            waitForIdle()
            // 项目编辑四张预览卡 + 页头 ⋮（归档/删除），无底部重复动作卡。
            onNodeWithContentDescription("更多操作").performClick()
            waitForIdle()
            onNodeWithText("归档项目").assertExists()
            onNodeWithText("删除项目").assertExists()
            onNodeWithText("归档项目").performClick()
            waitForIdle()
            onNodeWithText("归档").performClick()
            waitForIdle()
            assertTrue(repo.projects.first { it.title == "工作" }.archived, "页头 ⋮ 归档应落库")
        }

    @Test
    fun agendaModeScrollsToTodayGroup() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28UiStorage())
            val today = todayLocal().epochDay()
            // 在当月今天之前铺足够多的带截止任务，确保今天分组初始位于视口之外。
            for (offset in 1..18) {
                val day = today - offset
                if (dateFromEpochDay(day).month != dateFromEpochDay(today).month) {
                    continue
                }
                repeat(2) { idx ->
                    repo.createTask(TaskDraft(title = "议程垫片 $offset-$idx", dueDate = day))
                }
            }
            repo.createTask(TaskDraft(title = "今日议程锚点", dueDate = today))
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNodeWithContentDescription("日历").performClick()
            waitForIdle()
            onNodeWithContentDescription("切换日历视图", substring = true).performClick()
            waitForIdle()
            onNodeWithText("议程").performClick()
            waitForIdle()

            val anchor = onNodeWithText("今日议程锚点").fetchSemanticsNode()
            assertTrue(anchor.boundsInRoot.top < 915f, "议程切档后应自动滚动到今天分组")
            assertTrue(anchor.boundsInRoot.bottom > 0f, "今天分组锚点不应停在视口上方")
            assertEquals(1, onAllNodesWithContentDescription("日历").fetchSemanticsNodes().size)
        }

    @Test
    fun largeListWindowsInitialPageAndLoadsMore() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round28UiStorage())
            val today = todayLocal().epochDay()
            repeat(230) { repo.createTask(TaskDraft(title = "窗口任务 $it", dueDate = today)) }
            setContent { OrbitApp(repo) }
            waitForIdle()
            onNode(hasScrollAction()).performScrollToNode(hasText("加载更多", substring = true))
            onNodeWithText("已显示 200 / 230 条 · 加载更多").assertExists()
            onNodeWithText("已显示 200 / 230 条 · 加载更多").performClick()
            waitForIdle()
            assertTrue(
                onAllNodesWithText("加载更多", substring = true).fetchSemanticsNodes().isEmpty(),
                "加载完最后一页后尾部按钮应消失",
            )
        }
}
