package cn.wait.orbit.cmp.core.platform

/** 平台显示名（诊断页只读标识）。 */
expect fun platformDisplayName(): String

/** 进程内存读数（诊断页只读；iOS 不采集时返回说明文案）。 */
expect fun platformMemoryText(): String

/**
 * 进程驻留内存字节（诊断页「本页峰值」采样用；null = 平台不提供）。
 *
 * Android 返回 `Debug.MemoryInfo.totalPss`（同 Flutter 的 RSS 口径近似，
 * 是进程级 PSS 而非 JVM 堆）；桌面返回 JVM 已用堆；iOS 返回 null。
 */
expect fun platformRssBytes(): Long?

/**
 * 是否为开发/调试构建（测试数据页入口与页面门禁；对齐 Flutter kDebugMode）。
 * Android 取应用 debuggable 标志；桌面按开发运行类路径（build/ 目录）判定；
 * iOS 取 Platform.isDebugBinary。
 */
expect fun isDebugBuild(): Boolean
