package cn.wait.orbit.cmp.core.platform

import android.os.Build
import android.os.Debug
import cn.wait.orbit.cmp.data.AndroidAppContext

actual fun platformDisplayName(): String = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"

actual fun platformMemoryText(): String {
    val runtime = Runtime.getRuntime()
    val used = (runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024)
    val max = runtime.maxMemory() / (1024 * 1024)
    return "JVM 已用 ${used}MB / 上限 ${max}MB"
}

actual fun platformRssBytes(): Long? = runCatching {
    if (!AndroidAppContext.isInitialized()) return@runCatching null
    val info = Debug.MemoryInfo()
    Debug.getMemoryInfo(info)
    info.totalPss.toLong() * 1024L
}.getOrNull()

actual fun isDebugBuild(): Boolean = runCatching {
    if (!AndroidAppContext.isInitialized()) return@runCatching false
    (AndroidAppContext.context.applicationInfo.flags and
        android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0
}.getOrDefault(false)

/** 软件渲染环境（模拟器 SwiftShader / 低 API）禁用 RuntimeShader 玻璃，回退实色面。 */
private val orbitNativeGlassSupportedValue: Boolean by lazy {
    if (Build.VERSION.SDK_INT < 33) return@lazy false
    val hardware = Build.HARDWARE.lowercase()
    val model = Build.MODEL.lowercase()
    val fingerprint = Build.FINGERPRINT.lowercase()
    !(
        hardware.contains("ranchu") ||
            hardware.contains("goldfish") ||
            model.contains("sdk_gphone") ||
            fingerprint.startsWith("generic") ||
            fingerprint.contains("swiftshader")
    )
}

actual fun orbitNativeGlassSupported(): Boolean = orbitNativeGlassSupportedValue

/** 导航卡片展开转场与原生玻璃同门槛（API 33+ 且真机 GPU）；软件渲染回落 Miuix 滑动转场。 */
actual fun orbitNavExpansionSupported(): Boolean = orbitNativeGlassSupportedValue
