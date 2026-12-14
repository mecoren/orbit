package cn.wait.orbit.cmp.core.platform

actual fun platformDisplayName(): String =
    System.getProperty("os.name") + " " + System.getProperty("os.version")

actual fun platformMemoryText(): String {
    val runtime = Runtime.getRuntime()
    val used = (runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024)
    val max = runtime.maxMemory() / (1024 * 1024)
    return "JVM 已用 ${used}MB / 上限 ${max}MB"
}

/** 桌面没有公开的进程 RSS；用 JVM 已用堆作为峰值采样（口径已标注）。 */
actual fun platformRssBytes(): Long? {
    val runtime = Runtime.getRuntime()
    return runtime.totalMemory() - runtime.freeMemory()
}
