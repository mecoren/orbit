package cn.wait.orbit.cmp.core.platform

import android.os.Build

actual fun platformDisplayName(): String = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})"

actual fun platformMemoryText(): String {
    val runtime = Runtime.getRuntime()
    val used = (runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024)
    val max = runtime.maxMemory() / (1024 * 1024)
    return "JVM 已用 ${used}MB / 上限 ${max}MB"
}
