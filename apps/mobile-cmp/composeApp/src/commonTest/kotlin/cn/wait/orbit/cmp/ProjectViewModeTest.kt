package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskViewMode
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.serialization.json.Json

private class ViewModeStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 项目默认视图档：按项目持久化、跨重启保留、清除回落全局。 */
class ProjectViewModeTest {

    @Test
    fun projectViewModePersistsAcrossReload() {
        val storage = ViewModeStorage()
        val repo = OrbitRepository(storage)
        val projectId = repo.createProject("工作", "#3B82F6")
        assertNull(repo.projectViewMode(projectId), "未设置时应回落调用方默认档")

        repo.setProjectViewMode(projectId, TaskViewMode.BOARD)
        assertEquals(TaskViewMode.BOARD, repo.projectViewMode(projectId))

        // 重新从落盘 JSON 建仓库：档位仍在。
        val reloaded = OrbitRepository(ViewModeStorage(storage.text!!))
        assertEquals(TaskViewMode.BOARD, reloaded.projectViewMode(projectId))

        reloaded.clearProjectViewMode(projectId)
        assertNull(reloaded.projectViewMode(projectId))
    }

    @Test
    fun unknownStoredNameFallsBackToNull() {
        val seeded = OrbitData().let { data ->
            data.copy(settings = data.settings.copy(projectViewModes = mapOf(7L to "NOPE")))
        }
        val repo = OrbitRepository(ViewModeStorage(Json.encodeToString(OrbitData.serializer(), seeded)))
        assertNull(repo.projectViewMode(7L))
    }
}
