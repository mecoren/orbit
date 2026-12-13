package cn.wait.orbit.cmp.core.platform

/** 平台显示名（诊断页只读标识）。 */
expect fun platformDisplayName(): String

/** 进程内存读数（诊断页只读；iOS 不采集时返回说明文案）。 */
expect fun platformMemoryText(): String
