package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.BackupFormatException
import cn.wait.orbit.cmp.data.CoreBackupCodec
import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

private class CodecStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial

    override fun read(): String? = text

    override fun write(text: String) {
        this.text = text
    }
}

/** OFS2 `.orfullsync` 与 Flutter/core 互通：容器、11 表映射、扩展帧无损与旧信封兼容。 */
class CoreBackupInteropTest {
    private fun seedRepo(): OrbitRepository {
        val repo = OrbitRepository(CodecStorage())
        assertTrue(repo.setSyncPassword("secret-123"))
        val parent = repo.createProject("父项目", "#654321")
        val project = repo.createProject("工作", "#123456")
        repo.updateProject(project) { it.copy(description = "项目描述", parentId = parent, reviewIntervalDays = 7) }
        val label = repo.createLabel("紧急", "#EF4444")
        val today = todayLocal().epochDay()
        val taskId =
            repo.createTask(
                TaskDraft(
                    title = "写周报",
                    description = "描述内容",
                    projectId = project,
                    priority = 4,
                    dueDate = today + 2,
                    dueTime = 18 * 60,
                    startDate = today + 1,
                    repeatMode = 2,
                    repeatAfter = 2,
                    repeatWeekdays = 0b00101,
                    repeatEndType = 1,
                    repeatEndParam = today + 30,
                    repeatMonthMode = 0,
                    repeatNthWeek = 0,
                    myDay = true,
                    favorite = true,
                    durationMinutes = 45,
                    labelIds = listOf(label),
                    subtaskTitles = listOf("子一", "子二"),
                    reminderAt = 1_800_000_000_000L,
                    reminderConstant = true,
                    reminderIntervalMs = 600_000L,
                ),
            )
        repo.updateTask(taskId) { it.copy(startTime = 9 * 60, percentDone = 50) }
        repo.addSubtask(
            taskId,
            "子二子项",
            parentId =
                repo
                    .task(taskId)!!
                    .subtasks
                    .last()
                    .id,
        )
        repo.addComment(taskId, "一条评论")
        repo.addAttachment(taskId, "a.bin", "application/octet-stream", "AAECAwQ=")
        val otherId = repo.createTask(TaskDraft(title = "关联任务"))
        assertTrue(repo.addRelation(taskId, otherId, "blocks"))
        repo.createSavedFilter(
            "重要未完成",
            TaskFilterConditions(
                statuses = setOf(TaskStatus.PENDING),
                priorityMin = 3,
                projectIds = setOf(project),
                labelIds = setOf(label),
                dueWithinDays = 7,
                favoriteOnly = true,
                hasReminder = true,
                hasOpenSubtask = true,
            ),
        )
        repo.createTemplate(
            TaskTemplate(
                id = 0,
                name = "周报模板",
                title = "写周报",
                priority = 4,
                dueOffsetDays = 1,
                subtaskTitles = listOf("收集数据", "成稿"),
                notes = "备注",
            ),
        )
        val trashId = repo.createTask(TaskDraft(title = "回收站任务"))
        repo.softDelete(trashId)
        return repo
    }

    private fun repoFrom(source: OrbitRepository): OrbitRepository {
        val target = OrbitRepository(CodecStorage())
        assertTrue(target.setSyncPassword("secret-123"))
        return target
    }

    @Test
    fun ofs2RoundTripPreservesRichDataAndExtension() {
        val repo = seedRepo()
        val service = FullBackupService(repo)
        val bytes = service.exportBytes()
        assertContentEquals("OFS2".encodeToByteArray(), bytes.copyOfRange(0, 4))
        assertFalse(bytes.decodeToString().contains("写周报"), "备份不得明文包含任务标题")

        val preview = service.peek(bytes)
        assertEquals(3, preview.tasks)
        assertEquals(2, preview.alive)
        assertEquals(1, preview.deleted)
        assertEquals(2, preview.projects)
        assertEquals(3, preview.schemaVersion)
        assertEquals(3, preview.currentSchemaVersion)
        assertFalse(preview.schemaMismatch)
        assertTrue(preview.sourceDevice.startsWith("cmp-"))
        assertTrue(preview.sampleTasks.any { it.title == "写周报" })

        val target = repoFrom(repo)
        assertEquals(3, FullBackupService(target).restore(bytes))
        val restored = target.data
        val task = restored.tasks.first { it.title == "写周报" }
        assertEquals("描述内容", task.description)
        assertEquals(4, task.priority)
        assertEquals(todayLocal().epochDay() + 2, task.dueDate)
        assertEquals(18 * 60, task.dueTime)
        assertEquals(todayLocal().epochDay() + 1, task.startDate)
        assertEquals(9 * 60, task.startTime)
        assertEquals(2, task.repeatMode)
        assertEquals(2, task.repeatAfter)
        assertEquals(0b00101, task.repeatWeekdays)
        assertEquals(1, task.repeatEndType)
        assertEquals(todayLocal().epochDay() + 30, task.repeatEndParam)
        assertEquals(45, task.durationMinutes)
        assertEquals(50, task.percentDone)
        assertEquals(3, task.subtasks.size)
        assertNotNull(task.subtasks.first { it.title == "子二子项" }.parentId)
        assertEquals("一条评论", task.comments.single().content)
        assertEquals(600_000L, task.reminders.single().intervalMs)
        assertEquals("AAECAwQ=", task.attachments.single().dataBase64)
        assertTrue(restored.relations.any { it.relationType == "blocks" })
        assertEquals("重要未完成", restored.savedFilters.single().name)
        assertEquals("周报模板", restored.templates.single().name)
        assertEquals(listOf("收集数据", "成稿"), restored.templates.single().subtaskTitles)
        assertTrue(restored.tasks.any { it.title == "回收站任务" && it.inTrash })
    }

    @Test
    fun coreOnlyImportMapsElevenTablesWithoutExtension() {
        val repo = seedRepo()
        val bytes =
            CoreBackupCodec.export(
                data = repo.snapshotForExport(),
                password = "secret-123",
                deviceId = "dev-core",
                includeExtension = false,
                salt = ByteArray(16) { 7 },
                nonceBase = ByteArray(12) { 3 },
            )
        val read = CoreBackupCodec.read(bytes, "secret-123")
        assertEquals(CoreBackupCodec.CORE_SCHEMA_VERSION, read.schemaVersion)
        assertTrue(read.extension == null)
        assertEquals(2, read.tableCounts["todo_tasks"], "core 备份只含存活任务")
        assertEquals(2, read.tableCounts["todo_projects"])
        assertEquals(1, read.tableCounts["todo_labels"])

        val target = repoFrom(repo)
        assertEquals(2, FullBackupService(target).restore(bytes))
        val task = target.data.tasks.first { it.title == "写周报" }
        assertEquals("描述内容", task.description)
        assertEquals(18 * 60, task.dueTime)
        assertEquals(9 * 60, task.startTime)
        assertEquals(0b00101, task.repeatWeekdays)
        assertEquals(1, task.repeatEndType)
        assertEquals(todayLocal().epochDay() + 30, task.repeatEndParam)
        assertEquals(3, task.subtasks.size)
        assertEquals("一条评论", task.comments.single().content)
        assertEquals(600_000L, task.reminders.single().intervalMs)
        assertEquals(1, task.labelIds.size)
        assertTrue(target.data.relations.any { it.relationType == "blocks" })
        val filter = target.data.savedFilters.single()
        assertEquals(setOf(TaskStatus.PENDING), filter.conditions.statuses)
        assertEquals(3, filter.conditions.priorityMin)
        assertEquals(
            setOf(
                repo.data.projects
                    .first { it.title == "工作" }
                    .id,
            ),
            filter.conditions.projectIds,
        )
        assertTrue(filter.conditions.favoriteOnly)
        assertEquals(true, filter.conditions.hasReminder)
        assertEquals(true, filter.conditions.hasOpenSubtask)
        val template = target.data.templates.single()
        assertEquals("周报模板", template.name)
        assertEquals("写周报", template.title)
        assertEquals(4, template.priority)
        assertEquals(1, template.dueOffsetDays)
        assertEquals(listOf("收集数据", "成稿"), template.subtaskTitles)
        assertEquals("备注", template.notes)
        val parentProject = target.data.projects.first { it.title == "工作" }
        assertEquals(
            target.data.projects
                .first { it.title == "父项目" }
                .id,
            parentProject.parentId,
        )
        assertEquals(7, parentProject.reviewIntervalDays)
    }

    @Test
    fun wrongPasswordTamperTruncateAndWeakKdfAreRejected() {
        val repo = seedRepo()
        val bytes = FullBackupService(repo).exportBytes()
        val service = FullBackupService(repo)

        val other = repoFrom(repo)
        other.setSyncPassword("other-pass-9")
        val wrong = assertFailsWith<BackupFormatException> { FullBackupService(other).peek(bytes) }
        assertTrue(wrong.message!!.contains("同步密码错误") || wrong.message!!.contains("损坏"))

        val tampered = bytes.copyOf()
        tampered[tampered.size - 1] = (tampered[tampered.size - 1].toInt() xor 0xff).toByte()
        assertFailsWith<BackupFormatException> { service.peek(tampered) }

        val truncated = bytes.copyOfRange(0, bytes.size - 8)
        assertFailsWith<BackupFormatException> { service.peek(truncated) }

        val weak = bytes.copyOf()
        val iterOffset = 4 + 4 + 28
        weak[iterOffset] = 0
        weak[iterOffset + 1] = 0
        weak[iterOffset + 2] = 0
        weak[iterOffset + 3] = 1
        val weakError = assertFailsWith<BackupFormatException> { service.peek(weak) }
        assertTrue(weakError.message!!.contains("低于下限"))
    }

    @Test
    fun legacyJsonEnvelopeStillReadableAndForeignJsonRejected() {
        val repo = seedRepo()
        val service = FullBackupService(repo)
        val legacy = service.exportPayload()
        assertTrue(legacy.contains("ORFULLSYNC2"))
        assertEquals(3, service.peek(legacy).tasks)
        val target = repoFrom(repo)
        assertEquals(3, FullBackupService(target).restore(legacy))
        assertTrue(FullBackupService(target).peek(legacy.encodeToByteArray()).tasks == 3)

        val before = target.data.tasks.size
        val error =
            assertFailsWith<IllegalArgumentException> {
                target.importJson("""{"format":"orbit.plaintext-export","version":1,"tables":{}}""")
            }
        assertTrue(error.message!!.contains("orbit.plaintext-export"))
        assertEquals(before, target.data.tasks.size, "异形 JSON 不得覆盖清空本库")
    }

    @Test
    fun fileNameMatchesCoreConvention() {
        val name = CoreBackupCodec.backupFileName("dev:1/2", 0L)
        assertEquals("backup1970-01-01-dev_1_2.orfullsync", name)
        assertEquals("backup1970-01-01.orfullsync", CoreBackupCodec.backupFileName("", 0L))
        assertEquals(0, epochDayOfMillis(0L))
    }
}
