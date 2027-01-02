package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class ListFeatureStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 第六十一轮：命令面板「切换隐藏已完成」与列表「已完成」折叠卡同源生效
 * （此前只改未消费的 hideCompleted 偏好，当前列表无任何变化）。
 */
@OptIn(ExperimentalTestApi::class)
class Round61FeatureUiTest {
    @After
    fun clean() {
        PendingShortcuts.consume()
    }

    @Test
    fun paletteToggleHideCompletedExpandsAndCollapsesFooterLive() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(ListFeatureStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            assertFalse(repo.settings.doneSectionOpen, "默认已完成折叠卡收起")
            onNodeWithText("整理桌面").assertDoesNotExist()

            fun runToggle() {
                PendingShortcuts.emit(AppShortcut.PALETTE)
                waitForIdle()
                onNode(hasSetTextAction()).performTextInput("隐藏已完成")
                waitForIdle()
                onNodeWithContentDescription("命令: 切换隐藏已完成").performClick()
                waitForIdle()
                mainClock.advanceTimeBy(400)
                waitForIdle()
            }

            runToggle()
            assertTrue(repo.settings.doneSectionOpen, "命令应展开已完成折叠卡")
            assertFalse(repo.settings.hideCompleted, "hideCompleted 偏好应与展开态同步")
            onNodeWithText("整理桌面").assertExists()

            runToggle()
            assertFalse(repo.settings.doneSectionOpen, "再次执行应收起已完成折叠卡")
            assertTrue(repo.settings.hideCompleted, "hideCompleted 偏好应同步回隐藏")
            onNodeWithText("整理桌面").assertDoesNotExist()
        }
}
