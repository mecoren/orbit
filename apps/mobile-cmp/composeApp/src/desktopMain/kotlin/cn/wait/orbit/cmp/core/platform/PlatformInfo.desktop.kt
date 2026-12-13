package cn.wait.orbit.cmp.core.platform

actual fun platformDisplayName(): String =
    System.getProperty("os.name") + " " + System.getProperty("os.version")

actual fun platformMemoryText(): String {
    val runtime = Runtime.getRuntime()
    val used = (runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024)
    val max = runtime.maxMemory() / (1024 * 1024)
    return "JVM 已用 ${used}MB / 上限 ${max}MB"
}
