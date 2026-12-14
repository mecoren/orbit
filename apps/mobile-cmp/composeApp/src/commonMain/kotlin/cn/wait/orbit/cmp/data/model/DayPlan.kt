package cn.wait.orbit.cmp.data.model

import kotlinx.serialization.Serializable

/**
 * 日排程偏好（F3 / ADR 0013）：字段全部是「相对今天零点的分钟」。
 *
 * 本机偏好，随整库 JSON 落盘但不参与云同步合并；保存前必须经 [sanitized]
 * 钳制（镜像 core `set_day_plan_prefs`），UI 以返回的存后生效值回显。
 */
@Serializable
data class DayPlanPrefs(
    val workStartMinute: Int = 9 * 60,
    val workEndMinute: Int = 18 * 60,
    val lunchStartMinute: Int = 12 * 60,
    val lunchEndMinute: Int = 13 * 60,
    val granularityMinutes: Int = 15,
    val defaultTaskMinutes: Int = 30,
    val includeOverdue: Boolean = true,
) {
    /**
     * 越界钳制：工作窗越界整体回落 09:00–18:00；午休无效或越出工作窗
     * 清成 0,0（= 无午休）；粒度 1–60、兜底时长 1–480。
     */
    fun sanitized(): DayPlanPrefs {
        var p = this
        if (p.workStartMinute !in 0 until MINUTES_PER_DAY ||
            p.workEndMinute !in 1..MINUTES_PER_DAY ||
            p.workStartMinute >= p.workEndMinute
        ) {
            p = p.copy(workStartMinute = 9 * 60, workEndMinute = 18 * 60)
        }
        if (p.lunchStartMinute >= p.lunchEndMinute ||
            p.lunchStartMinute < p.workStartMinute ||
            p.lunchEndMinute > p.workEndMinute
        ) {
            p = p.copy(lunchStartMinute = 0, lunchEndMinute = 0)
        }
        return p.copy(
            granularityMinutes = p.granularityMinutes.coerceIn(1, 60),
            defaultTaskMinutes = p.defaultTaskMinutes.coerceIn(1, 480),
        )
    }

    companion object {
        const val MINUTES_PER_DAY = 24 * 60
    }
}
