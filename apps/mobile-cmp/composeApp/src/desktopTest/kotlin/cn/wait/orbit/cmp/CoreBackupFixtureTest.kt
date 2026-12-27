package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.CoreBackupCodec
import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class FixtureStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/**
 * 跨语言 `.orfullsync` 夹具对拍：
 * - 读 Rust core 生成的 OFS2 备份（`core_v2_backup.orfullsync`）并按 11 表映射恢复；
 * - CMP 导出的确定性 OFS2 备份（`cmp_core_v2_backup.orfullsync`）由 Rust 集成测试
 *   `crates/orbit-core/tests/cmp_backup_interop.rs` 导入校验；本测试保证夹具与当前编码一致。
 */
class CoreBackupFixtureTest {
    private fun fixturesDir(): File {
        var dir = File(System.getProperty("user.dir")).absoluteFile
        repeat(6) {
            val candidate = File(dir, "fixtures/cross-shell")
            if (candidate.isDirectory) return candidate
            dir = dir.parentFile ?: return@repeat
        }
        error("找不到 fixtures/cross-shell（cwd=${System.getProperty("user.dir")}）")
    }

    private fun fixtureBytes(name: String): ByteArray = File(fixturesDir(), "$name.orfullsync.b64").readText().trim().unb64()

    @Test
    fun readsRustCoreV2BackupAndMapsElevenTables() {
        val bytes = fixtureBytes("core_v2_backup")
        assertContentEquals("OFS2".encodeToByteArray(), bytes.copyOfRange(0, 4))
        val read = CoreBackupCodec.read(bytes, "fixture-pass-123")
        assertEquals(3, read.schemaVersion)
        assertEquals("core-device", read.sourceDevice)
        assertEquals(1, read.tableCounts["todo_tasks"])
        assertEquals(1, read.tableCounts["todo_projects"])
        assertEquals(1, read.tableCounts["todo_subtasks"])
        assertEquals(1, read.tableCounts["todo_labels"])
        assertEquals(1, read.tableCounts["todo_task_labels"])
        assertEquals(1, read.tableCounts["todo_comments"])
        assertEquals(1, read.tableCounts["todo_reminders"])
        assertEquals(1, read.tableCounts["todo_saved_filters"])
        assertEquals(1, read.tableCounts["todo_templates"])
        assertTrue(read.extension == null)

        val repo = OrbitRepository(FixtureStorage())
        repo.setSyncPassword("fixture-pass-123")
        val preview = FullBackupService(repo).peek(bytes)
        assertEquals(1, preview.tasks)
        assertEquals(1, preview.alive)
        assertEquals(0, preview.deleted)
        assertEquals(3, preview.currentSchemaVersion)
        assertEquals("核心项目", preview.sampleTasks.single().project)
        assertEquals("来自 Flutter", preview.sampleTasks.single().title)

        assertEquals(1, FullBackupService(repo).restore(bytes))
        val project = repo.data.projects.single()
        assertEquals(10L, project.id)
        assertEquals("核心项目", project.title)
        assertEquals("#123456", project.hexColor)
        assertEquals(2, project.sortOrder)
        assertEquals(7, project.reviewIntervalDays)
        assertEquals(epochDayOfMillis(1_790_000_000_000L), project.reviewLastAt)
        val task = repo.data.tasks.single()
        assertEquals(20L, task.id)
        assertEquals("来自 Flutter", task.title)
        assertEquals("跨端描述", task.description)
        assertEquals(project.id, task.projectId)
        assertEquals(3, task.priority)
        assertEquals(TaskStatus.PENDING, task.status)
        assertEquals(epochDayOfMillis(1_800_000_000_000L), task.dueDate)
        assertEquals(minutesOf(1_800_000_000_000L), task.dueTime)
        assertEquals(epochDayOfMillis(1_795_000_000_000L), task.startDate)
        assertEquals(minutesOf(1_795_000_000_000L), task.startTime)
        assertEquals(2, task.repeatMode)
        assertEquals(2, task.repeatAfter)
        assertEquals(5, task.repeatWeekdays)
        assertEquals(1, task.repeatEndType)
        assertEquals(epochDayOfMillis(1_810_000_000_000L), task.repeatEndParam)
        assertEquals(50, task.percentDone)
        assertEquals(7, task.position)
        assertTrue(task.favorite)
        assertEquals(epochDayOfMillis(1_790_000_000_000L), task.myDayDate)
        assertEquals(45, task.durationMinutes)
        assertEquals(listOf(40L), task.labelIds)
        assertEquals("子任务 A", task.subtasks.single().title)
        assertTrue(task.subtasks.single().done)
        assertEquals("跨端评论", task.comments.single().content)
        assertEquals(1_800_000_000_000L, task.reminders.single().remindAt)
        assertEquals(600_000L, task.reminders.single().intervalMs)
        assertTrue(task.reminders.single().isConstant)
        val filter = repo.data.savedFilters.single()
        assertEquals("核心筛选", filter.name)
        assertEquals(setOf(TaskStatus.PENDING), filter.conditions.statuses)
        assertEquals(3, filter.conditions.priorityMin)
        assertEquals(setOf(10L), filter.conditions.projectIds)
        assertEquals(setOf(40L), filter.conditions.labelIds)
        assertEquals(7, filter.conditions.dueWithinDays)
        assertTrue(filter.conditions.favoriteOnly)
        assertEquals(true, filter.conditions.hasReminder)
        val template = repo.data.templates.single()
        assertEquals("核心模板", template.name)
        assertEquals("模板标题", template.title)
        assertEquals(2, template.priority)
        assertEquals(3, template.dueOffsetDays)
        assertEquals(listOf("步骤1", "步骤2"), template.subtaskTitles)
        assertEquals("模板备注", template.notes)
    }

    @Test
    fun deterministicCmpExportMatchesCoreFixture() {
        val data = cmpFixtureData()
        val bytes =
            CoreBackupCodec.export(
                data = data,
                password = "fixture-pass-123",
                deviceId = "cmp-device",
                appVersion = "0.1.4",
                createdAtMs = 1_769_000_000_000L,
                salt = ByteArray(16) { (it + 1).toByte() },
                nonceBase = ByteArray(12) { (it + 21).toByte() },
                includeExtension = false,
            )
        val fixture = File(fixturesDir(), "cmp_core_v2_backup.orfullsync.b64")
        assertEquals(true, fixture.isFile, "缺少夹具 ${fixture.absolutePath}")
        assertContentEquals(fixture.readText().trim().unb64(), bytes, "夹具与当前导出不一致，请重生成夹具")
    }

    companion object {
        fun cmpFixtureData(): OrbitData {
            val day = 18_900
            return OrbitData(
                projects =
                    listOf(
                        Project(
                            id = 10,
                            uuid = "cmp-proj-10",
                            title = "CMP 项目",
                            description = "项目描述",
                            hexColor = "#123456",
                            sortOrder = 2,
                            reviewIntervalDays = 7,
                            reviewLastAt = day,
                            updatedAt = epochDayStartMillis(day),
                        ),
                    ),
                labels = listOf(Label(id = 40, title = "标签", hexColor = "#EF4444", uuid = "cmp-label-40", updatedAt = epochDayStartMillis(day))),
                tasks =
                    listOf(
                        Task(
                            id = 20,
                            uuid = "cmp-task-20",
                            title = "来自 CMP",
                            description = "CMP 描述",
                            projectId = 10,
                            priority = 4,
                            dueDate = day,
                            dueTime = 18 * 60,
                            startDate = day + 1,
                            startTime = 9 * 60,
                            repeatMode = 2,
                            repeatAfter = 2,
                            repeatWeekdays = 5,
                            repeatEndType = 1,
                            repeatEndParam = day + 30,
                            durationMinutes = 45,
                            favorite = true,
                            myDayDate = day,
                            labelIds = listOf(40),
                            subtasks = listOf(Subtask(id = 30, title = "CMP 子任务", done = true)),
                            comments = listOf(Comment(id = 60, content = "CMP 评论", createdAt = 1_790_000_002_000L)),
                            reminders = listOf(Reminder(id = 70, remindAt = 1_800_000_000_000L, intervalMs = 600_000L, isConstant = true)),
                            createdAt = day,
                            updatedAt = epochDayStartMillis(day),
                        ),
                        Task(id = 21, uuid = "cmp-task-21", title = "CMP 关联", createdAt = day, updatedAt = epochDayStartMillis(day)),
                    ),
                templates =
                    listOf(
                        TaskTemplate(
                            id = 90,
                            name = "CMP 模板",
                            title = "模板标题",
                            priority = 2,
                            dueOffsetDays = 3,
                            subtaskTitles = listOf("步骤1", "步骤2"),
                            notes = "模板备注",
                            uuid = "cmp-tpl-90",
                            updatedAt = epochDayStartMillis(day),
                        ),
                    ),
                savedFilters =
                    listOf(
                        SavedFilter(
                            id = 80,
                            name = "CMP 筛选",
                            conditions =
                                TaskFilterConditions(
                                    statuses = setOf(TaskStatus.PENDING),
                                    priorityMin = 3,
                                    projectIds = setOf(10),
                                    labelIds = setOf(40),
                                    dueWithinDays = 7,
                                    favoriteOnly = true,
                                    hasReminder = true,
                                ),
                            uuid = "cmp-filter-80",
                            updatedAt = epochDayStartMillis(day),
                        ),
                    ),
                relations =
                    listOf(
                        TaskRelation(
                            id = 85,
                            uuid = "cmp-rel-85",
                            taskId = 20,
                            otherTaskId = 21,
                            relationType = "blocks",
                            createdAt = day,
                            updatedAt = epochDayStartMillis(day),
                        ),
                    ),
                nextId = 100,
            )
        }

        private fun minutesOf(ms: Long): Int {
            val day = epochDayOfMillis(ms)
            return ((ms - epochDayStartMillis(day)) / 60_000L).toInt()
        }
    }
}
