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
    fun timeoutMillisClampsToFiveToSixHundredSeconds() {
        assertEquals(5_000L, SyncConfig(timeoutSeconds = 0).timeoutMillis)
        assertEquals(5_000L, SyncConfig(timeoutSeconds = 5).timeoutMillis)
        assertEquals(600_000L, SyncConfig(timeoutSeconds = 600).timeoutMillis)
        assertEquals(600_000L, SyncConfig(timeoutSeconds = 9_999).timeoutMillis)
    }
}
