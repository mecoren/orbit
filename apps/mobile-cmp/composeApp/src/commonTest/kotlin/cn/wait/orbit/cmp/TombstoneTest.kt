package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.Tombstones
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class TombstoneStorage(initial: String) : OrbitStorage {
    private var text: String = initial
    override fun read(): String = text
    override fun write(text: String) { this.text = text }
}

private fun tombstoneRepo(): OrbitRepository =
    OrbitRepository(TombstoneStorage(Json.encodeToString(OrbitData.serializer(), OrbitData())))

/**
 * 删除墓碑：项目/标签/模板/筛选器删除后保留墓碑参与同步合并，
 * 同一天内「删除 vs 旧编辑」删除胜出，更新日的编辑可复活。
 */
class TombstoneTest {
    @Test
    fun projectDeleteLeavesTombstoneAndStaleRemoteCannotResurrect() {
        val repo = tombstoneRepo()
        val id = repo.createProject("项目A", "#123456")
        val before = repo.projects.single()
        assertTrue(repo.deleteProject(id))
        assertEquals(0, repo.projects.size)
        assertNotNull(repo.data.projects.single().deletedAt)

        // 旧设备同一天把项目改名后上传：墓碑胜出，不复活。
        repo.mergeFromRemote(
            OrbitData(projects = listOf(before.copy(title = "旧设备改名")), nextId = 10),
        )
        assertEquals(0, repo.projects.size)

        // 次日编辑晚于删除：按 LWW 复活。
        repo.mergeFromRemote(
            OrbitData(projects = listOf(before.copy(title = "次日改名", updatedAt = epochDayStartMillis(todayLocal().epochDay() + 1))), nextId = 20),
        )
        assertEquals(listOf("次日改名"), repo.projects.map { it.title })
    }

    @Test
    fun labelTemplateAndFilterDeletesCarryTombstones() {
        val repo = tombstoneRepo()
        val labelId = repo.createLabel("标签A", "#111111")
        val templateId = repo.createTemplate(TaskTemplate(0, "模板A", "任务"))
        val filterId = repo.createSavedFilter("筛选器A", TaskFilterConditions())

        val labelBefore = repo.labels.single()
        val templateBefore = repo.templates.single()
        val filterBefore = repo.savedFilters.single()

        repo.deleteLabel(labelId)
        repo.deleteTemplate(templateId)
        repo.deleteSavedFilter(filterId)
        assertTrue(repo.labels.isEmpty() && repo.templates.isEmpty() && repo.savedFilters.isEmpty())
        assertNotNull(repo.data.labels.single().deletedAt)
        assertNotNull(repo.data.templates.single().deletedAt)
        assertNotNull(repo.data.savedFilters.single().deletedAt)

        // 远端旧快照（同日）不能把三张表复活。
        repo.mergeFromRemote(
            OrbitData(
                labels = listOf(labelBefore),
                templates = listOf(templateBefore),
                savedFilters = listOf(filterBefore),
                nextId = 30,
            ),
        )
        assertTrue(repo.labels.isEmpty() && repo.templates.isEmpty() && repo.savedFilters.isEmpty())

        // 更新日的远端编辑逐表复活。
        val nextDay = epochDayStartMillis(todayLocal().epochDay() + 1)
        repo.mergeFromRemote(
            OrbitData(
                labels = listOf(labelBefore.copy(updatedAt = nextDay)),
                templates = listOf(templateBefore.copy(name = "模板B", updatedAt = nextDay)),
                savedFilters = listOf(filterBefore.copy(updatedAt = nextDay)),
                nextId = 40,
            ),
        )
        assertEquals(1, repo.labels.size)
        assertEquals("模板B", repo.templates.single().name)
        assertEquals(1, repo.savedFilters.size)
    }

    @Test
    fun plainExportDropsTombstonesButSyncPayloadKeepsThem() {
        val repo = tombstoneRepo()
        val labelId = repo.createLabel("待删标签", "#222222")
        repo.deleteLabel(labelId)
        val plain = Json.decodeFromString(OrbitData.serializer(), repo.exportJson(includeDeleted = false))
        assertTrue(plain.labels.isEmpty())
        val sync = Json.decodeFromString(OrbitData.serializer(), repo.exportSyncJson())
        assertEquals(1, sync.labels.count { it.deletedAt != null })
    }

    @Test
    fun pruneDropsOnlyExpiredTombstones() {
        val today = todayLocal().epochDay()
        val data = OrbitData(
            projects = listOf(
                Project(1, "p-expired", "旧墓碑", deletedAt = today - Tombstones.RETENTION_DAYS - 1),
                Project(2, "p-fresh", "新墓碑", deletedAt = today - 1),
                Project(3, "p-alive", "活项目"),
            ),
        )
        val pruned = Tombstones.prune(data, today)
        assertEquals(listOf("新墓碑", "活项目"), pruned.projects.map { it.title })
    }
}
