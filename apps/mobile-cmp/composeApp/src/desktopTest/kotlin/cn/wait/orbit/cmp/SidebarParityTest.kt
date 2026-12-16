package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SeedData
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class SidebarMemStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), SeedData.build())
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 侧栏 1:1 回归（第十六轮）：项目卡/功能卡/未分组结构对齐 Flutter
 * `sidebar_screen.dart`，项目重排落 `sortOrder`。
 */
@OptIn(ExperimentalTestApi::class)
class SidebarParityTest {

    @Test
    fun sidebarStructureMatchesFlutterProjectCardAndUngrouped() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(SidebarMemStorage())
        setContent { OrbitApp(repo) }
        waitForIdle()
        onNodeWithContentDescription("清单").performClick()
        waitForIdle()

        // 功能卡四行；未分组不再是功能卡行（独立单段卡在项目段之后）。
        onNode(hasScrollAction()).performScrollToNode(hasText("项目"))
        onNodeWithText("项目").assertExists()
        onNode(hasScrollAction()).performScrollToNode(hasText("新建项目"))
        onNodeWithText("新建项目").assertExists()
        // 项目行拖拽把手（每个项目一个）+ 已归档/未分组独立卡
        assertEquals(4, onAllNodesWithContentDescription("拖动排序").fetchSemanticsNodes().size)
        onNode(hasScrollAction()).performScrollToNode(hasText("未分组"))
        onNodeWithText("未分组").assertExists()
        // 点击未分组进入「未分组」任务列表
        onNodeWithText("未分组").performClick()
        waitForIdle()
        onNodeWithContentDescription("列表选项").assertExists()
    }

    @Test
    fun reorderProjectsPersistsSortOrder() {
        val repo = OrbitRepository(SidebarMemStorage())
        val before = repo.sortedProjects().map { it.id }
        val reversed = before.reversed()
        repo.reorderProjects(reversed)
        assertEquals(reversed, repo.sortedProjects().map { it.id })
        assertTrue(repo.data.projects.all { it.updatedAt >= 0 })
    }
}
