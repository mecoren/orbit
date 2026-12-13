package cn.wait.orbit.cmp.core.platform

/**
 * 每日摘要端口：Android 用 AlarmManager 每日定时通知；桌面/iOS 暂不调度
 * （应用内提醒由前台轻提示兜底）。
 */
expect object DigestPlatform {
    fun schedule(enabled: Boolean, hour: Int, minute: Int)
}
