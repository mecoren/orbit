package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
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

private class QuickAddSettingsStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十六轮：快速添加「更多操作 → 设置」应连关两层，不在编辑操作页上残留快加面板。 */
@OptIn(ExperimentalTestApi::class)
class Round56QuickAddSettingsUiTest {
    @Test
    fun hiddenMenuSettingsClosesQuickAddAndOpensQuickActions() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(QuickAddSettingsStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()
            onNodeWithContentDescription("创建任务").assertExists()

            onNodeWithContentDescription("更多操作").performClick()
            waitForIdle()
            onNodeWithText("设置").performClick()
            waitForIdle()

            onAllNodesWithText("编辑操作").onFirst().assertExists()
            onNodeWithContentDescription("创建任务").assertDoesNotExist()
        }
}
