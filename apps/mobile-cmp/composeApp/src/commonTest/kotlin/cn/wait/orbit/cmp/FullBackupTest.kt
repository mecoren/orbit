package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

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
        assertEquals(1, preview.projects)
        assertEquals(setOf("写周报", "买牛奶"), preview.sampleTitles.toSet())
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
}
