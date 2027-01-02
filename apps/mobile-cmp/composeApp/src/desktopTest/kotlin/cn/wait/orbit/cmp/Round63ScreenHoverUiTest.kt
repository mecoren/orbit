package cn.wait.orbit.cmp

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.center
import androidx.compose.ui.test.moveTo
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.AboutContent
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.ChangelogScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class Round63ScreenHoverStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十三轮：关于页分段列表行桌面悬停出现同源描边反馈。 */
@OptIn(ExperimentalTestApi::class)
class Round63ScreenHoverUiTest {
    @Test
    fun changelogRowShowsHoverRing() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val repo = OrbitRepository(Round63ScreenHoverStorage())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        ChangelogScreen(state)
                    }
                }
            }
            waitForIdle()

            val first = AboutContent.changelog.first()
            val row = onNodeWithText("v${first.version}")
            val before = onRoot().captureToImage().toPixelMap()
            row.performMouseInput { moveTo(center) }
            waitForIdle()
            val after = onRoot().captureToImage().toPixelMap()
            var diff = 0
            for (y in 0 until before.height) {
                for (x in 0 until before.width) {
                    if (before[x, y] != after[x, y]) diff++
                }
            }
            assertTrue(diff > 0, "更新日志行悬停应出现描边反馈（像素差异 $diff）")
        }
}
