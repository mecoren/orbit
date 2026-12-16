package cn.wait.orbit.cmp.core.platform

import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import platform.Foundation.*

/**
 * iOS 小组件数据面：写入 App Group 共享 UserDefaults（suite = group.cn.wait.orbit.cmp），
 * WidgetKit 扩展（iosApp/OrbitWidget）从同一 suite 读取快照并写回勾选队列。
 */
actual object WidgetPlatform {
    private const val SUITE = "group.cn.wait.orbit.cmp"
    private const val KEY_SNAPSHOT = "orbit_widget_snapshot"
    private const val KEY_TOGGLES = "orbit_widget_toggles"
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    private fun defaults(): NSUserDefaults = NSUserDefaults(suiteName = SUITE)

    actual fun refresh(snapshot: WidgetSnapshot) {
        val prefs = defaults()
        prefs.setObject(json.encodeToString(WidgetSnapshot.serializer(), snapshot), forKey = KEY_SNAPSHOT)
        prefs.synchronize()
    }

    actual fun consumeToggles(): List<WidgetToggle> {
        val prefs = defaults()
        val raw = prefs.stringForKey(KEY_TOGGLES) ?: return emptyList()
        prefs.removeObjectForKey(KEY_TOGGLES)
        prefs.synchronize()
        return runCatching {
            json.decodeFromString(ListSerializer(WidgetToggle.serializer()), raw)
        }.getOrDefault(emptyList())
    }

    actual fun requestPinTile(): Boolean = false
}
