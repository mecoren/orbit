package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals

private class Round55Storage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第五十五轮表单交互：数值字段逐字编辑不被即时钳制回写打断。 */
@OptIn(ExperimentalTestApi::class)
class Round55FormInputUiTest {
    @Test
    fun syncTimeoutFieldKeepsDraftWhileTypingAndCommitsValidRange() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round55Storage())
            val initial = repo.settings.syncConfig.timeoutSeconds
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("更多").performClick()
            waitForIdle()
            onNodeWithText("设置").performClick()
            waitForIdle()

            onAllNodes(hasVerticalScrollAction).onFirst().performScrollToNode(hasText("云同步设置"))
            waitForIdle()
            onAllNodesWithText("云同步设置")[0].performClick()
            waitForIdle()

            onAllNodes(hasVerticalScrollAction)
                .onFirst()
                .performScrollToNode(hasText("同步调度"))
            waitForIdle()

            val field = onAllNodes(hasSetTextAction()).onLast()
            val currentText = { field.fetchSemanticsNode().config[SemanticsProperties.EditableText].text }

            // 输入 "1"（低于范围下限）：草稿必须保留 "1"，不能立刻改写成 "5"。
            field.performTextReplacement("1")
            waitForIdle()
            assertEquals("1", currentText(), "输入不足下限的中间态应保留原文，避免逐字输入被打断")
            assertEquals(initial, repo.settings.syncConfig.timeoutSeconds, "未落入合法范围前不应写回配置")

            // 补成合法值后写回。
            field.performTextReplacement("120")
            waitForIdle()
            assertEquals("120", currentText())
            assertEquals(120, repo.settings.syncConfig.timeoutSeconds, "合法超时秒数应写回配置")

            // 超过上限的草稿同样保留，不能悄悄回写成 600 或旧值。
            field.performTextReplacement("700")
            waitForIdle()
            assertEquals("700", currentText())
            assertEquals(120, repo.settings.syncConfig.timeoutSeconds)

            // 下限边界合法值正常写回。
            field.performTextReplacement("5")
            waitForIdle()
            assertEquals("5", currentText())
            assertEquals(5, repo.settings.syncConfig.timeoutSeconds)
        }
}
