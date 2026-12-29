package cn.wait.orbit.cmp

import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitStorage
import cn.wait.orbit.cmp.data.gateHapticFeedback
import cn.wait.orbit.cmp.data.model.AppSettings
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** 第四十八轮：触感反馈总开关（设置往返/旧数据默认/门控工厂/导入保留本机偏好）。 */
class Round48FeatureTest {
    private class MemStorage : OrbitStorage {
        var text: String? = null

        override fun read(): String? = text

        override fun write(text: String) {
            this.text = text
        }
    }

    private class FakeHaptics : HapticFeedback {
        var calls = 0

        override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
            calls++
        }
    }

    @Test
    fun hapticSettingsRoundTripAndLegacyDefault() {
        val json =
            Json {
                encodeDefaults = true
                ignoreUnknownKeys = true
            }
        assertTrue(AppSettings().hapticFeedback)
        val encoded = json.encodeToString(AppSettings.serializer(), AppSettings(hapticFeedback = false))
        assertTrue(encoded.contains("\"hapticFeedback\":false"))
        assertFalse(json.decodeFromString(AppSettings.serializer(), encoded).hapticFeedback)

        // 旧备份缺少该字段：解析回落默认开启，不破坏既有数据兼容。
        val legacy = encoded.replace("\"hapticFeedback\":false,", "")
        assertTrue(json.decodeFromString(AppSettings.serializer(), legacy).hapticFeedback)
    }

    @Test
    fun gateHapticFeedbackSuppressesAllRequestsWhenDisabled() {
        val fake = FakeHaptics()
        val enabled = gateHapticFeedback(fake, true)
        enabled.performHapticFeedback(HapticFeedbackType.ToggleOn)
        enabled.performHapticFeedback(HapticFeedbackType.LongPress)
        assertEquals(2, fake.calls)

        val disabled = gateHapticFeedback(fake, false)
        disabled.performHapticFeedback(HapticFeedbackType.ToggleOn)
        disabled.performHapticFeedback(HapticFeedbackType.ToggleOff)
        disabled.performHapticFeedback(HapticFeedbackType.LongPress)
        assertEquals(2, fake.calls, "关闭触感反馈后应吞掉所有触感请求")

        val reenabled = gateHapticFeedback(fake, true)
        reenabled.performHapticFeedback(HapticFeedbackType.ToggleOff)
        assertEquals(3, fake.calls)
    }

    @Test
    fun importJsonPreservesLocalHapticFeedback() {
        val source = OrbitRepository(MemStorage())
        assertTrue(source.settings.hapticFeedback)
        val exported = source.exportJson()

        val local = OrbitRepository(MemStorage())
        local.updateSettings { it.copy(hapticFeedback = false) }
        local.importJson(exported)
        assertFalse(local.settings.hapticFeedback, "本机触感偏好不随备份导入被来源设备覆盖")
    }
}
