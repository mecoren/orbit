package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.TaskDraft
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** 数据安全：损坏隔离 / 备份回退 / 写盘失败上报（不允许静默种子覆盖）。 */
private class SafeStorage(
    var primary: String?,
    var backup: String? = null,
    var failWrites: Boolean = false,
) : OrbitStorage {
    var quarantined: String? = null
    var writes = 0

    override fun read(): String? = primary
    override fun write(text: String) {
        if (failWrites) error("disk full")
        writes++
        primary = text
    }

    override fun readBackup(): String? = backup
    override fun quarantine(text: String): String? {
        quarantined = text
        return "mem://corrupt"
    }
}

class DataSafetyTest {
    private val valid = Json.encodeToString(OrbitData.serializer(), OrbitData())

    @Test
    fun corruptPrimaryFallsBackToBackup() {
        val storage = SafeStorage(primary = "{broken", backup = valid)
        val repo = OrbitRepository(storage)
        assertNotNull(repo.loadError)
        assertTrue(repo.loadError!!.contains("备份"))
        assertEquals(0, repo.activeTasks.size)
    }

    @Test
    fun corruptPrimaryAndBackupQuarantinedWithoutOverwrite() {
        val storage = SafeStorage(primary = "{broken", backup = "also broken")
        val repo = OrbitRepository(storage)
        assertEquals("{broken", storage.quarantined)
        // 启动阶段不得写盘：旧实现会在这里用种子数据覆盖损坏文件。
        assertEquals("{broken", storage.primary)
        assertEquals(0, storage.writes)
        assertTrue(repo.loadError!!.contains("留存"))
    }

    @Test
    fun persistFailureSurfaced() {
        val storage = SafeStorage(primary = valid, failWrites = true)
        val repo = OrbitRepository(storage)
        repo.createTask(TaskDraft(title = "写盘失败"))
        assertNotNull(repo.lastPersistError)
    }
}
