package cn.wait.orbit.cmp.core.platform

/**
 * 启动器图标角标（Android 走厂商 ROM 广播协议；桌面/iOS 无等价能力，空实现）。
 *
 * 数值口径对齐 Flutter `badge_count`：今天截止或已逾期的未完成数
 * （默认排除已归档项目中的任务）。厂商广播失败全静默——角标是可选能力。
 */
expect object BadgePlatform {
    fun setCount(count: Int)
}
