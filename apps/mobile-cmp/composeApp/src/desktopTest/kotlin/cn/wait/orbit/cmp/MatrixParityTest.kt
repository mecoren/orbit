package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.onAllNodesWithContentDescription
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
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class MatrixMemStorage(private val initial: OrbitData) : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), initial)
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 四象限 1:1 回归（第十六轮）：2×2 常驻满视口、格内自滚、象限语义着色、
 * 行内勾选/星标/长按，对齐 Flutter `matrix_view.dart`。
 */
@OptIn(ExperimentalTestApi::class)
class MatrixParityTest {

    @Test
    fun emptyMatrixShowsFourQuadrantsCenteredWithoutPageScroll() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(MatrixMemStorage(OrbitData()))
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("四象限").performClick()
        waitForIdle()

        val labels = listOf("重要且紧急", "重要不紧急", "不重要但紧急", "不重要不紧急")
        labels.forEach { onNodeWithText(it).assertExists() }
        assertEquals(4, onAllNodesWithText("没有任务").fetchSemanticsNodes().size)
        // 2×2 常驻满视口：整页无可滚动容器（空象限无格内列表）
        assertEquals(0, onAllNodes(hasScrollAction()).fetchSemanticsNodes().size)
        // 第四象限也在视口内（不靠整页滚动才能看到）
        val bottom = onNodeWithText("不重要不紧急").fetchSemanticsNode().boundsInRoot.bottom
        assertTrue(bottom < 915f, "第四象限应在首屏内：bottom=$bottom")
    }

    @Test
    fun quadrantRowTogglesDoneAndFavorite() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(MatrixMemStorage(SeedData.build()))
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("四象限").performClick()
        waitForIdle()

        // 首象限首行 = 优先级最高且最逾期（提交季度项目复盘）
        val first = repo.activeTasks.first { it.title == "提交季度项目复盘" }
        onNodeWithText("提交季度项目复盘").assertExists()
        onAllNodes(isToggleable()).onFirst().performClick()
        waitForIdle()
        assertTrue(repo.task(first.id)!!.done, "象限行勾选应完成对应任务")
        mainClock.advanceTimeBy(4_000)
        waitForIdle()

        // 星标收藏：点第一枚「收藏」开关，收藏总数 +1
        val favoritesBefore = repo.activeTasks.count { it.favorite }
        onAllNodesWithContentDescription("收藏").onFirst().performClick()
        waitForIdle()
        assertEquals(favoritesBefore + 1, repo.activeTasks.count { it.favorite })
        mainClock.advanceTimeBy(4_000)
        waitForIdle()
    }
}
