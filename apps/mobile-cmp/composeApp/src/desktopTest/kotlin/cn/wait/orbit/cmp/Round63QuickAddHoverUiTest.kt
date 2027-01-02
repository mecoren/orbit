package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.center
import androidx.compose.ui.test.moveTo
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class Round63QuickAddStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十三轮：快速添加工具栏（工具档 / 更多 / 创建）悬停出现同源描边反馈。 */
@OptIn(ExperimentalTestApi::class)
class Round63QuickAddHoverUiTest {
    @Test
    fun quickAddToolbarButtonsShowHoverRing() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round63QuickAddStorage())
            setContent { OrbitApp(repo) }
            waitForIdle()

            onNodeWithContentDescription("新建任务").performClick()
            waitForIdle()

            for (tag in listOf("提醒", "更多操作")) {
                val node = onNodeWithContentDescription(tag)
                val before = node.captureToImage().toPixelMap()
                node.performMouseInput { moveTo(center) }
                waitForIdle()
                val after = node.captureToImage().toPixelMap()
                var diff = 0
                for (y in 0 until before.height) {
                    for (x in 0 until before.width) {
                        if (before[x, y] != after[x, y]) diff++
                    }
                }
                assertTrue(diff > 0, "$tag 悬停应出现描边/按压高亮反馈（像素差异 $diff）")
            }
        }
}
