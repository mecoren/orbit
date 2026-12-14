package cn.wait.orbit.cmp

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.previewCsvImport
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.sheets.CsvImportPreviewSheet
import kotlinx.serialization.json.Json
import org.junit.Test
import top.yukonga.miuix.kmp.basic.Scaffold
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class CsvPreviewStorage(var text: String? = null) : OrbitStorage {
    override fun read(): String? = text
    override fun write(text: String) { this.text = text }
}

/** 导入预览弹层：统计/前 N 行 + 确认后整批落库。 */
@OptIn(ExperimentalTestApi::class)
class CsvImportSheetTest {

    @Test
    fun previewThenImportCreatesTask() = runSkikoComposeUiTest(size = Size(412f, 915f)) {
        val repo = OrbitRepository(
            CsvPreviewStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())),
        )
        val state = OrbitAppState(repo)
        val overlay = OrbitOverlayState()
        val content = "title,description,project,priority,dueDate,dueTime,myDay,repeatDays,labels,status\n" +
            "\"导入任务\",\"说明\",工作,2,,,,,标签A,pending"
        val preview = previewCsvImport(content, CsvImportPreset.ORBIT)

        overlay.show { CsvImportPreviewSheet(state, overlay, content, preview, "orbit.csv") }
        setContent {
            OrbitTheme(darkTheme = false) {
                Scaffold(
                    containerColor = Color.Transparent,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) {
                    CompositionLocalProvider(LocalOverlay provides overlay) {
                        OrbitOverlayHost(overlay)
                    }
                }
            }
        }
        waitForIdle()

        onNodeWithText("导入预览").assertExists()
        onNodeWithText("待导入 1 项 · 跳过 0 项").assertExists()
        onNodeWithText("导入任务").assertExists()
        capture("01c-csv-import-preview")

        onNodeWithText("导入 1 项").performClick()
        waitForIdle()
        val task = repo.activeTasks.single()
        assertEquals("导入任务", task.title)
        assertEquals(2, task.priority)
        assertEquals(repo.projects.single().id, task.projectId)
        assertEquals(1, repo.labels.size)
    }

    private fun ComposeUiTest.capture(name: String) {
        val dir = File(System.getProperty("orbit.screenshotDir") ?: "../docs/screenshots")
        dir.mkdirs()
        val image = onRoot().captureToImage().toAwtImage()
        val file = File(dir, "$name.png")
        ImageIO.write(image, "png", file)
        assertTrue(file.length() > 10_000, "screenshot too small: ${file.length()} bytes")
        println("SCREENSHOT_OK ${file.absolutePath} ${file.length()} bytes")
    }
}
