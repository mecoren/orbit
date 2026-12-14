package cn.wait.orbit.cmp.core.platform

/**
 * 每日摘要端口：Android 用 AlarmManager 每日定时通知；桌面/iOS 暂不调度
 * （应用内提醒由前台轻提示兜底）。
 *
 * [body] 是排程那一刻的统计快照（对齐 Flutter：系统通知不执行前端代码，
 * 应用被杀后正文不会实时更新，下次启动/写数据时重新排程刷新）。
 */
expect object DigestPlatform {
    fun schedule(enabled: Boolean, hour: Int, minute: Int, body: String)
}
