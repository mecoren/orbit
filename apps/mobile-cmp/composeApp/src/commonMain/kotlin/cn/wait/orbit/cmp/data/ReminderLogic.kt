package cn.wait.orbit.cmp.data

/**
 * 持续提醒间隔（对齐 Flutter `constant_interval.dart`）：
 * 默认 5 分钟，合法区间 1 分钟 ~ 24 小时；超出钳制，无效回落默认。
 */
object ConstantInterval {
    const val DEFAULT_MS = 5 * 60 * 1000L
    const val MIN_MS = 60_000L
    const val MAX_MS = 24 * 60 * 60 * 1000L

    val PRESET_MINUTES = listOf(1, 5, 10, 15, 30, 60)

    fun normalize(ms: Long?): Long {
        val value = ms ?: DEFAULT_MS
        return if (value <= 0) DEFAULT_MS else value.coerceIn(MIN_MS, MAX_MS)
    }

    fun label(ms: Long): String {
        // 对齐 Flutter `(normalized / 60000).round()`：非整分钟值按最近分钟取整。
        val minutes = (normalize(ms) + 30_000L) / 60_000L
        return if (minutes % 60 == 0L) "每 ${minutes / 60} 小时" else "每 $minutes 分钟"
    }
}
