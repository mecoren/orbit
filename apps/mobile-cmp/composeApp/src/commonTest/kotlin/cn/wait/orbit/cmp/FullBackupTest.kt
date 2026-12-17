package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.FullBackupEnvelope
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json

private class BackupStorage(
    initial: String = kotlinx.serialization.json.Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** `.orfullsync`：密文信封、预览、口令错误、覆盖恢复。 */
class FullBackupTest {

    private fun repoWithData(): OrbitRepository {
        val repo = OrbitRepository(BackupStorage())
        val project = repo.createProject("工作", "#3B82F6")
        repo.createTask(TaskDraft(title = "写周报", projectId = project))
        repo.createTask(TaskDraft(title = "买牛奶"))
        assertTrue(repo.setSyncPassword("secret-123"))
        return repo
    }

    @Test
    fun exportIsEncryptedAndPeekShowsCounts() {
        val repo = repoWithData()
        val service = FullBackupService(repo)
        val payload = service.exportPayload()

        assertFalse(payload.contains("写周报"), "任务标题不得明文出现")
        assertFalse(payload.contains("买牛奶"))
        assertTrue(payload.contains("ORFULLSYNC2"))

        val preview = service.peek(payload)
        assertEquals(2, preview.tasks)
        assertEquals(2, preview.alive)
        assertEquals(0, preview.done)
        assertEquals(0, preview.deleted)
        assertEquals(1, preview.projects)
        assertEquals(setOf("写周报", "买牛奶"), preview.sampleTitles.toSet())
        assertEquals("工作", preview.sampleTasks.first { it.title == "写周报" }.project)
        assertEquals(repo.settings.deviceId, preview.sourceDevice)
        assertTrue(preview.sourceDevice.startsWith("cmp-"))
        assertEquals(FullBackupEnvelope.CURRENT_SCHEMA_VERSION, preview.schemaVersion)
        assertEquals(preview.schemaVersion, preview.currentSchemaVersion)
        assertFalse(preview.schemaMismatch)
        assertTrue(preview.appVersion.isNotBlank())
        assertTrue(preview.createdAt > 0)
    }

    @Test
    fun wrongPasswordRejectsPeekAndRestore() {
        val repo = repoWithData()
        val payload = FullBackupService(repo).exportPayload()

        val other = OrbitRepository(BackupStorage())
        other.setSyncPassword("other-pass-9")
        val service = FullBackupService(other)
        val error = assertFailsWith<IllegalStateException> { service.peek(payload) }
        assertTrue(error.message!!.contains("同步密码错误"))
        assertFailsWith<IllegalStateException> { service.restore(payload) }

        // 本机锁定后连导出都拒绝（不静默回退空口令）。
        repo.lockSyncPassword()
        assertFailsWith<cn.wait.orbit.cmp.data.SyncLockedException> {
            FullBackupService(repo).exportPayload()
        }
    }

    @Test
    fun restoreOverwritesWholeDatabase() {
        val repo = repoWithData()
        val service = FullBackupService(repo)
        val payload = service.exportPayload()

        repo.createTask(TaskDraft(title = "备份之后新增"))
        assertEquals(3, repo.activeTasks.size)

        val imported = service.restore(payload)
        assertEquals(2, imported)
        assertTrue(repo.activeTasks.none { it.title == "备份之后新增" })
        assertTrue(repo.activeTasks.any { it.title == "写周报" })
    }

    @Test
    fun corruptedPayloadRejected() {
        val repo = repoWithData()
        val service = FullBackupService(repo)
        val payload = service.exportPayload()
        val broken = payload.replace("\"cipher\":\"", "\"cipher\":\"AAAA")
        val error = assertFailsWith<IllegalStateException> { service.peek(broken) }
        assertTrue(error.message!!.contains("损坏") || error.message!!.contains("无法解析"))
    }

    @Test
    fun lockedSessionCannotExport() {
        val repo = repoWithData()
        repo.lockSyncPassword()
        assertFailsWith<cn.wait.orbit.cmp.data.SyncLockedException> {
            FullBackupService(repo).exportPayload()
        }
    }

    @Test
    fun fullBackupRoundTripsThroughJsonImport() {
        val repo = repoWithData()
        val service = FullBackupService(repo)
        val payload = service.exportPayload()
        val preview = service.peek(payload)
        // OrbitData 的另一份副本也必须能被同一口令解开（信封不依赖进程内状态）。
        val copy = OrbitRepository(BackupStorage())
        copy.setSyncPassword("secret-123")
        assertEquals(preview.tasks, FullBackupService(copy).peek(payload).tasks)
        assertEquals(
            2,
            FullBackupService(copy).restore(payload),
            "另一台设备应能用同一口令恢复",
        )
    }

    @Test
    fun statsAndDeviceIdentitySurviveRestore() {
        val source = repoWithData()
        val first = source.activeTasks.first { it.title == "写周报" }
        source.toggleDone(first.id)
        val extra = source.createTask(TaskDraft(title = "回收站任务"))
        source.softDelete(extra)
        val payload = FullBackupService(source).exportPayload()
        val preview = FullBackupService(source).peek(payload)
        assertEquals(3, preview.tasks)
        assertEquals(1, preview.alive)
        assertEquals(1, preview.done)
        assertEquals(1, preview.deleted)
        assertTrue(preview.sampleTasks.any { it.title == "写周报" && it.done })

        val target = OrbitRepository(BackupStorage())
        target.setSyncPassword("secret-123")
        val targetDevice = FullBackupService(target).ensureDeviceId()
        FullBackupService(target).restore(payload)
        assertEquals(targetDevice, target.settings.deviceId, "恢复不得把本机设备标识改成来源设备")
        assertEquals("写周报", target.activeTasks.first { it.id == first.id }.title)
    }

    @Test
    fun oldEnvelopeWithoutMetadataStillPeekableAndSchemaMismatchDetected() {
        val repo = repoWithData()
        val service = FullBackupService(repo)
        val current = service.exportPayload()
        val envelope = Json.decodeFromString(FullBackupEnvelope.serializer(), current)
        val oldJson = Json.encodeToString(
            FullBackupEnvelope.serializer(),
            FullBackupEnvelope(magic = envelope.magic, createdAt = envelope.createdAt, cipher = envelope.cipher),
        )
        val oldPreview = service.peek(oldJson)
        assertEquals(2, oldPreview.tasks)
        assertEquals(repo.settings.deviceId, oldPreview.sourceDevice)
        assertEquals("", oldPreview.appVersion)
        assertFalse(oldPreview.schemaMismatch)

        val futureJson = Json.encodeToString(
            FullBackupEnvelope.serializer(),
            envelope.copy(schemaVersion = FullBackupEnvelope.CURRENT_SCHEMA_VERSION + 1),
        )
        val future = service.peek(futureJson)
        assertTrue(future.schemaMismatch)
        assertEquals(FullBackupEnvelope.CURRENT_SCHEMA_VERSION + 1, future.schemaVersion)
    }
}
