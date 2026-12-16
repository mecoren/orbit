package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import kotlinx.serialization.json.Json
import org.junit.Test

@OptIn(ExperimentalTestApi::class)
class UnlockGateTest {

    private class Mem : OrbitStorage {
        var text: String? = Json.encodeToString(OrbitData.serializer(), OrbitData())
        override fun read(): String? = text
        override fun write(text: String) { this.text = text }
    }

    @Test
    fun encryptedStoreRequiresPasswordBeforeHome() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val storage = Mem()
        OrbitRepository(storage).enableEncryption("master-123")

        setContent { OrbitApp(storageOverride = storage) }
        waitUntil("加密门已展示", 5_000) {
            onAllNodesWithText("循迹已加密").fetchSemanticsNodes().isNotEmpty()
        }
        onNode(hasSetTextAction()).performTextInput("master-123")
        onNodeWithText("解锁").performClick()

        waitUntil("解锁完成", 15_000) {
            onAllNodesWithText("今天").fetchSemanticsNodes().isNotEmpty()
        }
        onNodeWithContentDescription("视图").assertExists()
    }
}
