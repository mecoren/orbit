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
