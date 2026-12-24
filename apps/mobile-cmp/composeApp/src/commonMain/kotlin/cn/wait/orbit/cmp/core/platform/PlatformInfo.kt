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

/**
 * 是否启用 Miuix 原生玻璃（RuntimeShader 模糊/折射）。
 *
 * 真实 GPU 且 API 33+ 时开启；Android 软件渲染（模拟器 SwiftShader / API<33）关闭：
 * RuntimeShader 在 SwiftShader 上编译会报 `memory exhausted` 并拖慢首帧与热启数秒，
 * 此时底栏回退 `surfaceContainer` 实色胶囊、FAB 回退实心强调色、页头回退纯色面。
 */
expect fun orbitNativeGlassSupported(): Boolean

/**
 * 是否启用 Miuix 导航卡片展开转场（NavTransitions.expansion）。
 *
 * Android 13+ 真机 GPU 开启；软件渲染与低版本回落 Miuix 滑动转场；
 * 桌面 / iOS 的 Compose 图形层支持形状与轮廓形变，直接开启。
 */
expect fun orbitNavExpansionSupported(): Boolean
