package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.TaskRow
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class RowMemoryStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 任务行卡片化回归（第十五轮）：
 * - 右侧列：截止短标签（昨天/今天/明天…+时刻）+ 我的一天/收藏两枚可写开关；
 * - 左侧列：标题 + 标签/项目/元信息；卡片分段枚举与 Flutter 同口径。
 */
@OptIn(ExperimentalTestApi::class)
class OrbitTaskRowTest {

    @Test
    fun cardEdgeMatchesFlutterSegments() {
        assertEquals(OrbitCardEdge.SINGLE, OrbitCardEdge.of(0, 1))
        assertEquals(OrbitCardEdge.FIRST, OrbitCardEdge.of(0, 3))
        assertEquals(OrbitCardEdge.MIDDLE, OrbitCardEdge.of(1, 3))
        assertEquals(OrbitCardEdge.LAST, OrbitCardEdge.of(2, 3))
    }

    @Test
    fun taskRowShowsRightColumnDueDateAndStateToggles() = runSkikoComposeUiTest(size = Size(412f, 300f)) {
        val repo = OrbitRepository(RowMemoryStorage())
        val today = todayLocal()
        val task = Task(
            id = 9001,
            uuid = "row-test",
            title = "卡片行测试任务",
            dueDate = today.epochDay() - 1,
            dueTime = 10 * 60,
            priority = 3,
            createdAt = 0,
            updatedAt = 0,
        )
        var favoriteClicked = false
        var myDayClicked = false
        var opened = false
        setContent {
            OrbitTheme(darkTheme = false) {
                Box(Modifier.fillMaxSize()) {
                    TaskRow(
                        task = task,
                        repo = repo,
                        onToggle = {},
                        onOpen = { opened = true },
                        onLongPress = {},
                        edge = OrbitCardEdge.SINGLE,
                        onToggleFavorite = { favoriteClicked = true },
                        onToggleMyDay = { myDayClicked = true },
                    )
                }
            }
        }
        // 昨天带时刻 → 「昨天 10:00」（对齐 Flutter formatDueShort）。
        onNodeWithText("昨天 10:00").assertExists()
        onNodeWithText("卡片行测试任务").assertExists()
        onNodeWithContentDescription("收藏").performClick()
        onNodeWithContentDescription("加入我的一天").performClick()
        assertTrue(favoriteClicked, "点收藏开关应触发 onToggleFavorite")
        assertTrue(myDayClicked, "点我的一天开关应触发 onToggleMyDay")
        // 行点击仍打开详情（空白区域）。
        onNodeWithText("卡片行测试任务").performClick()
        assertTrue(opened, "点标题应触发 onOpen")
    }

    @Test
    fun doneTogglePlaysStrikethroughWithoutLosingTextNode() = runSkikoComposeUiTest(size = Size(412f, 160f)) {
        val repo = OrbitRepository(RowMemoryStorage())
        val task = Task(
            id = 9002,
            uuid = "row-strike-test",
            title = "完成态划线测试任务",
            createdAt = 0,
            updatedAt = 0,
        )
        val doneState = androidx.compose.runtime.mutableStateOf(false)
        setContent {
            OrbitTheme(darkTheme = false) {
                Box(Modifier.fillMaxSize()) {
                    TaskRow(
                        task = task.copy(
                            status = if (doneState.value) TaskStatus.DONE else TaskStatus.PENDING,
                        ),
                        repo = repo,
                        onToggle = {},
                        onOpen = {},
                        onLongPress = {},
                        edge = OrbitCardEdge.SINGLE,
                    )
                }
            }
        }
        onNodeWithText("完成态划线测试任务").assertExists()
        // 翻转完成态：删除线 260ms 绘制期间与结束后文字节点始终存在（真实 Text）。
        doneState.value = true
        waitForIdle()
        onNodeWithText("完成态划线测试任务").assertExists()
        doneState.value = false
        waitForIdle()
        onNodeWithText("完成态划线测试任务").assertExists()
    }
}
