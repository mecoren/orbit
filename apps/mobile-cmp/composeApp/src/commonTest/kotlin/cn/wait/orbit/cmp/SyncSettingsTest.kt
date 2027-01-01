package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.model.SyncConfig
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 同步设置：调度默认值、超时钳制与 TLS 开关语义。 */
class SyncSettingsTest {

    @Test
    fun defaultsMatchFlutterSyncConfig() {
        val config = SyncConfig()
        assertTrue(config.autoSyncEnabled)
        assertEquals(60, config.intervalMinutes)
        assertFalse(config.syncOnChange)
        assertEquals(30, config.timeoutSeconds)
        assertFalse(config.skipTlsVerify)
    }

    @Test
    fun legacyZeroIntervalFallsBackToDefaultSixty() {
        // 旧版关闭开关时曾错误持久化 0：读取时按默认 60 生效，避免定时同步静默失效。
        assertEquals(60, SyncConfig(intervalMinutes = 0).effectiveIntervalMinutes)
        assertEquals(60, SyncConfig(intervalMinutes = -5).effectiveIntervalMinutes)
        assertEquals(60, SyncConfig.DEFAULT_INTERVAL_MINUTES)
        assertEquals(120, SyncConfig(intervalMinutes = 120).effectiveIntervalMinutes)
        assertEquals(45, SyncConfig(intervalMinutes = 45).effectiveIntervalMinutes)
    }

    @Test
    fun timeoutMillisClampsToFiveToSixHundredSeconds() {
        assertEquals(5_000L, SyncConfig(timeoutSeconds = 0).timeoutMillis)
        assertEquals(5_000L, SyncConfig(timeoutSeconds = 5).timeoutMillis)
        assertEquals(600_000L, SyncConfig(timeoutSeconds = 600).timeoutMillis)
        assertEquals(600_000L, SyncConfig(timeoutSeconds = 9_999).timeoutMillis)
    }
}
