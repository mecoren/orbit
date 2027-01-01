package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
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
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import kotlinx.serialization.json.Json
import org.junit.After
import org.junit.Test
import kotlin.test.assertEquals

private class DataFixUiStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十七轮：保存筛选器「今天」条件落库为 1 天窗口（半开区间命中当天截止）。 */
@OptIn(ExperimentalTestApi::class)
class Round57DataFixUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun savedFilterTodayChipWritesOneDayWindowAndMatchesOnlyToday() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(DataFixUiStorage())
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

            onAllNodes(hasSetTextAction()).onFirst().performTextInput("仅今天")
            val sheetScroll = onAllNodes(hasVerticalScrollAction).onLast()
            sheetScroll.performScrollToNode(hasText("今天"))
            waitForIdle()
            onNodeWithText("今天").performClick()
            waitForIdle()
            sheetScroll.performScrollToNode(hasText("保存"))
            waitForIdle()
            onNodeWithText("保存").performClick()
            waitForIdle()

            val saved = repo.savedFilters.last()
            assertEquals("仅今天", saved.name)
            assertEquals(1, saved.conditions.dueWithinDays, "「今天」应落 1 天半开窗口，不能写 0 导致恒无命中")
        }
}
