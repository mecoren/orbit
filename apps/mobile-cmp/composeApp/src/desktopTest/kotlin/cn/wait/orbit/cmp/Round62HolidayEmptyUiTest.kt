package cn.wait.orbit.cmp

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.HolidayCacheScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class Round62HolidayStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十二轮：节假日缓存被清空后仍可从缓存页重新拉取，空态不落空且让过页头。 */
@OptIn(ExperimentalTestApi::class)
class Round62HolidayEmptyUiTest {
    @Test
    fun emptyHolidayCacheKeepsUpdateActionsAndClearsHeader() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round62HolidayStorage())
            repo.clearHolidays()
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        HolidayCacheScreen(state)
                    }
                }
            }
            waitForIdle()

            onNodeWithText("立即更新").assertExists()
            onNodeWithText("按年份范围获取").assertExists()
            onNodeWithText("暂无节假日缓存").assertExists()
            onNodeWithText("缓存概览").assertExists()

            val headerBottom = onNodeWithText("节假日数据缓存").fetchSemanticsNode().boundsInRoot.bottom
            val overviewTop = onNodeWithText("缓存概览").fetchSemanticsNode().boundsInRoot.top
            assertTrue(overviewTop >= headerBottom, "空缓存页内容应让过玻璃页头（overview=$overviewTop, header=$headerBottom）")
        }
}
