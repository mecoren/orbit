package cn.wait.orbit.cmp

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.QuickActionId
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.screens.QuickActionsScreen
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class Round63QuickActionsStorage : OrbitStorage {
    private var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 第六十三轮：编辑操作预览行在 320dp 极窄屏启用全部档位时横向滚动、不越出卡片。 */
@OptIn(ExperimentalTestApi::class)
class Round63QuickActionsPreviewUiTest {
    @Test
    fun previewRowScrollsHorizontallyWhenAllActionsEnabledOnNarrowScreen() =
        runSkikoComposeUiTest(size = Size(320f, 720f)) {
            val repo = OrbitRepository(Round63QuickActionsStorage())
            repo.setQuickActions(QuickActionId.entries.toList(), emptyList())
            val state = OrbitAppState(repo)
            val overlay = OrbitOverlayState()
            setContent {
                OrbitTheme(darkTheme = false) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        QuickActionsScreen(state)
                    }
                }
            }
            waitForIdle()

            val preview = onNodeWithTag("quick-actions-preview", useUnmergedTree = true)
            preview.assert(hasScrollAction())
            val bounds = preview.fetchSemanticsNode().boundsInRoot
            assertTrue(
                bounds.left >= 0f && bounds.right <= 320f,
                "预览行应限定在 320dp 视口内（left=${bounds.left}, right=${bounds.right}）",
            )
        }
}
