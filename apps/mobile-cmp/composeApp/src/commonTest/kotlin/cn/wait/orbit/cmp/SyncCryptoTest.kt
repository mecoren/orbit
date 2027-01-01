package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.SyncLockedException
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.SyncHistoryEntry
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private class CryptoStorage(
    initial: String = Json.encodeToString(OrbitData.serializer(), OrbitData()),
) : OrbitStorage {
    var text: String? = initial
    override fun read(): String? = text
    override fun write(text: String) {
        this.text = text
    }
}

/** 同步口令会话：设置/解锁/锁定/改密、旧版明文迁移、历史与同步载荷剥离。 */
class SyncCryptoTest {

    @Test
    fun setPasswordEnablesSessionAndNeverPersistsPlaintext() {
        val storage = CryptoStorage()
        val repo = OrbitRepository(storage)

        assertFalse(repo.syncCryptoConfigured)
        assertFalse(repo.syncCryptoUnlocked)
        assertTrue(repo.setSyncPassword("secret-123"))

        assertTrue(repo.syncCryptoConfigured)
        assertTrue(repo.syncCryptoUnlocked)
        assertTrue(repo.settings.syncCrypto.verifierBase64.isNotEmpty())
        assertFalse(storage.text!!.contains("secret-123"), "口令明文不得落盘")
        assertEquals("secret-123", repo.requireSyncPassword())

        // 短口令拒绝。
        assertFalse(repo.setSyncPassword("12345"))
    }

    @Test
    fun lockRequiresUnlockAndWrongPasswordRejected() {
        val repo = OrbitRepository(CryptoStorage())
        repo.setSyncPassword("secret-123")

        repo.lockSyncPassword()
        assertFalse(repo.syncCryptoUnlocked)
        assertFailsWith<SyncLockedException> { repo.requireSyncPassword() }

        assertFalse(repo.unlockSyncPassword("wrong-pass"))
        assertFalse(repo.syncCryptoUnlocked)
        assertTrue(repo.unlockSyncPassword("secret-123"))
        assertEquals("secret-123", repo.requireSyncPassword())
    }

    @Test
    fun verifySyncPasswordIsSideEffectFree() {
        val repo = OrbitRepository(CryptoStorage())
        repo.setSyncPassword("secret-123")
        repo.lockSyncPassword()

        assertTrue(repo.verifySyncPassword("secret-123"))
        assertFalse(repo.syncCryptoUnlocked, "改密预检不得擅自解锁会话")
        assertFalse(repo.verifySyncPassword("wrong-pass"))
        assertFalse(repo.syncCryptoUnlocked)
    }

    @Test
    fun changePasswordSwapsVerifier() {
        val repo = OrbitRepository(CryptoStorage())
        repo.setSyncPassword("secret-123")

        assertFalse(repo.changeSyncPassword("wrong-pass", "new-pass-456"))
        assertTrue(repo.changeSyncPassword("secret-123", "new-pass-456"))
        assertTrue(repo.syncCryptoUnlocked)

        repo.lockSyncPassword()
        assertFalse(repo.unlockSyncPassword("secret-123"))
        assertTrue(repo.unlockSyncPassword("new-pass-456"))
    }

    @Test
    fun legacyPlaintextPasswordMigratesToSession() {
        val seeded = OrbitData(
            settings = OrbitData().settings.copy(
                syncConfig = SyncConfig(syncPassword = "legacy-789"),
            ),
        )
        val storage = CryptoStorage(Json.encodeToString(OrbitData.serializer(), seeded))
        val repo = OrbitRepository(storage)

        assertTrue(repo.syncCryptoConfigured, "旧明文口令应迁移成校验器")
        assertTrue(repo.syncCryptoUnlocked, "迁移后本次会话可直接同步")
        assertEquals("legacy-789", repo.requireSyncPassword())
        assertEquals("", repo.settings.syncConfig.syncPassword, "明文字段应清空")
        assertFalse(storage.text!!.contains("legacy-789"))
    }

    @Test
    fun historyNewestFirstAndCappedAt20() {
        val repo = OrbitRepository(CryptoStorage())
        repeat(25) { index ->
            repo.recordSyncHistory(
                SyncHistoryEntry(at = index.toLong(), mode = "sync", protocol = "webdav", ok = true, message = "m$index"),
            )
        }
        val history = repo.settings.syncHistory
        assertEquals(20, history.size)
        assertEquals(24L, history.first().at)
        assertEquals("m24", history.first().message)
    }

    @Test
    fun syncPayloadStripsLocalOnlyState() {
        val repo = OrbitRepository(CryptoStorage())
        repo.setSyncPassword("secret-123")
        repo.recordSyncHistory(
            SyncHistoryEntry(at = 1L, mode = "sync", protocol = "webdav", ok = true, message = "ok"),
        )

        val payload = Json.parseToJsonElement(repo.exportSyncJson()).toString()
        val settings = Json.parseToJsonElement(repo.exportSyncJson())
            .jsonObject.getValue("settings").jsonObject
        assertFalse(payload.contains("secret-123"))
        assertTrue(settings.getValue("syncHistory").jsonArray.isEmpty(), "同步历史不随云同步")
        assertEquals(
            "",
            settings.getValue("syncCrypto").jsonObject.getValue("verifierBase64").jsonPrimitive.content,
            "口令校验器不随云同步",
        )
    }
}
