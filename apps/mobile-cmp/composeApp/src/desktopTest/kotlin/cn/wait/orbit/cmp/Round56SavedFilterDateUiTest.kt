package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals

private class SavedFilterDateStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十六轮：保存筛选器绝对日期按所选年月日落库，且不误清相对截止天数。 */
@OptIn(ExperimentalTestApi::class)
class Round56SavedFilterDateUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun createdFromUsesPickedYearMonthAndKeepsRelativeDueWindow() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(SavedFilterDateStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            PendingShortcuts.emit(AppShortcut.PALETTE)
            waitForIdle()
            onNode(hasSetTextAction()).performTextInput("保存筛选器")
            onNode(hasSetTextAction()).performKeyInput {
                keyDown(Key.Enter)
                keyUp(Key.Enter)
            }
            waitForIdle()
            onNodeWithContentDescription("新建筛选器").performClick()
            waitForIdle()

            onAllNodes(hasSetTextAction()).onFirst().performTextInput("日期条件")
            val sheetScroll = onAllNodes(hasVerticalScrollAction).onLast()
            sheetScroll.performScrollToNode(hasText("自定义天数（如 14）"))
            waitForIdle()
            onAllNodes(hasSetTextAction()).onLast().performTextInput("14")
            waitForIdle()

            sheetScroll.performScrollToNode(hasText("创建晚于"))
            waitForIdle()
            onNodeWithText("创建晚于").performClick()
            waitForIdle()
            sheetScroll.performScrollToNode(hasContentDescription("2027年1月15日"))
            waitForIdle()
            onNodeWithContentDescription("2027年1月15日").performClick()
            waitForIdle()

            sheetScroll.performScrollToNode(hasText("保存"))
            waitForIdle()
            onNodeWithText("保存").performClick()
            waitForIdle()

            val saved = repo.savedFilters.last()
            assertEquals("日期条件", saved.name)
            assertEquals(14, saved.conditions.dueWithinDays, "设置创建日期不应清掉相对截止窗口")
            assertEquals(
                epochDayStartMillis(LocalDate(2027, 1, 15).epochDay()),
                saved.conditions.createdFromMs,
                "创建晚于应按所选 2027-01-15 落库，而不是 1970 年的裸日号",
            )
        }
}
