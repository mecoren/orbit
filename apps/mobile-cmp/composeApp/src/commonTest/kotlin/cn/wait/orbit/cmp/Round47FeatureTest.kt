package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.BottomBarStyle
import cn.wait.orbit.cmp.data.model.resolveBottomBarStyle
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** 第四十七轮外观底栏样式：解析容错、默认值与序列化往返。 */
class Round47FeatureTest {
    @Test
    fun bottomBarStyleResolvesKnownAndUnknownValues() {
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle("OS4"))
        assertEquals(BottomBarStyle.FLOATING, resolveBottomBarStyle("floating"))
        assertEquals(BottomBarStyle.CLASSIC, resolveBottomBarStyle(" CLASSIC "))
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle(""))
        assertEquals(BottomBarStyle.OS4, resolveBottomBarStyle("unknown"))
    }

    @Test
    fun settingsRoundTripKeepsBottomBarStyleAndLegacyDefault() {
        val json =
            Json {
                encodeDefaults = true
                ignoreUnknownKeys = true
            }
        assertEquals("OS4", AppSettings().bottomBarStyle)
        val encoded = json.encodeToString(AppSettings.serializer(), AppSettings(bottomBarStyle = "FLOATING"))
        assertTrue(encoded.contains("\"bottomBarStyle\":\"FLOATING\""))
        assertEquals("FLOATING", json.decodeFromString(AppSettings.serializer(), encoded).bottomBarStyle)

        // 旧备份缺少该字段：解析回落默认 OS4，不破坏既有数据兼容。
        val legacy = encoded.replace("\"bottomBarStyle\":\"FLOATING\",", "")
        assertEquals("OS4", json.decodeFromString(AppSettings.serializer(), legacy).bottomBarStyle)
    }
}
