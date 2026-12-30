package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.core.platform.SyncPasswordVault
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** 内存版安全缓存（模拟 Android Keystore / iOS Keychain 的持久条目）。 */
private class MemoryVault : SyncPasswordVault {
    var value: String? = null
    var failSave = false

    override fun save(password: String): Boolean {
        if (failSave) return false
        value = password
        return true
    }

    override fun read(): String? = value

    override fun clear() {
        value = null
    }
}

/** 内存版整库存储：模拟进程重启后重新读回同一份落盘快照。 */
private class MemorySyncStorage : OrbitStorage {
    var value: String? = null

    override fun read(): String? = value

    override fun write(text: String) {
        value = text
    }
}

/**
 * 同步密码持久会话缓存：冷启动自动恢复、失效自愈、锁定与忘记缓存语义。
 *
 * 对齐 PiggyCount `flutter_secure_storage`（Android Keystore / iOS Keychain）与
 * shell-rs 的「密钥只落系统钥匙串」口径——重启后不需要再次输入同步密码。
 */
class SyncSessionCacheTest {
    @Test
    fun syncPasswordSurvivesColdRestart() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val first = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(first.setSyncPassword("secret-123"))
        assertEquals("secret-123", vault.value, "设置同步密码后必须写入持久缓存")

        // 冷启动：新仓库实例读取同一份落盘快照与同一份安全缓存。
        val restarted = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(restarted.syncCryptoConfigured)
        assertTrue(restarted.syncCryptoUnlocked, "冷启动应由本机安全缓存静默解锁")
        assertEquals("secret-123", restarted.requireSyncPassword())
    }

    @Test
    fun manualUnlockPersistsForNextLaunch() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val first = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(first.setSyncPassword("secret-123"))
        first.forgetCachedSyncPassword()
        assertNull(vault.value)

        val locked = OrbitRepository(storage, syncPasswordVault = vault)
        assertFalse(locked.syncCryptoUnlocked, "缓存被清除后冷启动应保持未解锁")

        assertTrue(locked.unlockSyncPassword("secret-123"))
        assertEquals("secret-123", vault.value, "手动解锁成功后必须回写持久缓存")

        val again = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(again.syncCryptoUnlocked)
    }

    @Test
    fun staleCachedPasswordIsClearedAndFallsBackToLocked() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val first = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(first.setSyncPassword("secret-123"))
        // 其他设备改密 / 换机恢复备份后，本机缓存密码对不上本机校验器。
        vault.value = "stale-pass"

        val restarted = OrbitRepository(storage, syncPasswordVault = vault)
        assertFalse(restarted.syncCryptoUnlocked)
        assertNull(vault.value, "失效缓存必须清掉，避免每次启动重复尝试")
    }

    @Test
    fun lockKeepsCacheButForgetClearsIt() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val repo = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(repo.setSyncPassword("secret-123"))

        repo.lockSyncPassword()
        assertFalse(repo.syncCryptoUnlocked)
        assertEquals("secret-123", vault.value, "手动锁定只清内存会话，不清持久缓存")

        repo.forgetCachedSyncPassword()
        assertNull(vault.value)
        val restarted = OrbitRepository(storage, syncPasswordVault = vault)
        assertFalse(restarted.syncCryptoUnlocked)
    }

    @Test
    fun changeSyncPasswordRewritesCache() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val repo = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(repo.setSyncPassword("secret-123"))
        assertTrue(repo.changeSyncPassword("secret-123", "new-pass-456"))
        assertEquals("new-pass-456", vault.value, "改密后缓存必须同步为新密码")

        val restarted = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(restarted.syncCryptoUnlocked)
        assertEquals("new-pass-456", restarted.requireSyncPassword())
    }

    @Test
    fun cacheWriteFailureDoesNotBreakCurrentSession() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault().apply { failSave = true }
        val repo = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(repo.setSyncPassword("secret-123"))
        assertTrue(repo.syncCryptoUnlocked, "缓存写入失败不影响当前会话")
        assertNull(vault.value)
    }

    @Test
    fun resetToSeedClearsCachedSession() {
        val storage = MemorySyncStorage()
        val vault = MemoryVault()
        val repo = OrbitRepository(storage, syncPasswordVault = vault)
        assertTrue(repo.setSyncPassword("secret-123"))
        repo.resetToSeed()
        assertFalse(repo.syncCryptoUnlocked)
        assertNull(vault.value)
    }
}
