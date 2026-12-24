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

private object DesktopPlatformInfoMarker

actual fun isDebugBuild(): Boolean {
    if (System.getProperty("orbit.debug") == "true") return true
    // gradle run / 单元测试的类路径指向项目 build/ 目录；发布包是打包后的 jar/可执行体。
    val path = runCatching {
        DesktopPlatformInfoMarker::class.java.protectionDomain?.codeSource?.location?.path.orEmpty()
    }.getOrDefault("")
    return path.contains("/build/") || path.contains("\\build\\")
}

/** 桌面默认启用 Miuix 玻璃（可用 `-Dorbit.glass=false` 关闭做性能对照）。 */
actual fun orbitNativeGlassSupported(): Boolean = System.getProperty("orbit.glass") != "false"

/** 桌面 Compose 图形层支持形状与轮廓形变，直接启用 Miuix 卡片展开转场。 */
actual fun orbitNavExpansionSupported(): Boolean = true
