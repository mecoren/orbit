package cn.wait.orbit.cmp

import androidx.compose.ui.geometry.Size
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runSkikoComposeUiTest
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Task
import kotlinx.serialization.json.Json
import org.junit.Test
import kotlin.test.assertTrue

private class LargeProjectionStorage(
    initial: String,
) : OrbitStorage {
    private var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** 大数据集（≥2000）列表投影走工作线程后，任务变更仍能收敛到最新列表。 */
@OptIn(ExperimentalTestApi::class)
class Round38ProjectionUiTest {
    @Test
    fun largeTaskListRefreshesProjectionOnMutation() =
        runSkikoComposeUiTest(size = Size(412f, 915f)) {
            val today = todayLocal().epochDay()
            val tasks =
                (1..2_100).map { i ->
                    Task(
                        id = i.toLong(),
                        uuid = "large-$i",
                        title = if (i == 1) "大列表首项" else "大列表任务 $i",
                        dueDate = today,
                        position = i,
                        createdAt = today,
                        updatedAt = today.toLong(),
                    )
                }
            val raw =
                Json {
                    encodeDefaults = true
                }.encodeToString(OrbitData.serializer(), OrbitData(tasks = tasks, nextId = 3_000L))
            val repo = OrbitRepository(LargeProjectionStorage(raw))
            setContent { OrbitApp(repo) }
            waitUntil(timeoutMillis = 10_000) {
                onAllNodesWithText("大列表首项").fetchSemanticsNodes().isNotEmpty()
            }

            repo.updateTask(1L, "重命名", "update") { it.copy(title = "大列表更新标题") }
            waitUntil(timeoutMillis = 10_000) {
                onAllNodesWithText("大列表更新标题").fetchSemanticsNodes().isNotEmpty()
            }
            assertTrue(
                onAllNodesWithText("大列表首项").fetchSemanticsNodes().isEmpty(),
                "后台投影刷新后旧标题不应残留",
            )
        }
}
