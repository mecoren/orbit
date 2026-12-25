package cn.wait.orbit.cmp.data

import kotlin.math.abs

/**
 * 任务行横滑手势物理（纯逻辑，便于单测）：越界阻尼、动作进度与速度提交判定。
 *
 * 位移在动作区宽度内 1:1 跟手，越过动作区后按渐近曲线阻尼（最多再拉出
 * 动作区宽度的 [MAX_OVERSCROLL_FRACTION]），不会硬截断；超过阈值或达到
 * 甩动速度且已拉出一定距离即可提交对应方向的动作。
 */
object SwipePhysics {
    const val MAX_OVERSCROLL_FRACTION = 0.35f
    const val FLING_COMMIT_VELOCITY = 900f
    const val FLING_MIN_OFFSET_FRACTION = 0.45f

    fun resistance(
        rawOffsetPx: Float,
        actionWidthPx: Float,
    ): Float {
        if (actionWidthPx <= 0f) return 0f
        val distance = abs(rawOffsetPx)
        if (distance <= actionWidthPx) return rawOffsetPx
        val maxExtra = actionWidthPx * MAX_OVERSCROLL_FRACTION
        val extra = distance - actionWidthPx
        val damped = maxExtra * (extra / (extra + maxExtra))
        val shown = actionWidthPx + damped
        return if (rawOffsetPx < 0f) -shown else shown
    }

    fun actionProgress(
        offsetPx: Float,
        actionWidthPx: Float,
    ): Float = if (actionWidthPx <= 0f) 0f else (abs(offsetPx) / actionWidthPx).coerceIn(0f, 1f)

    /** 返回 1 = 完成（右滑）、-1 = 删除（左滑）、0 = 回弹不提交。 */
    fun shouldCommit(
        offsetPx: Float,
        thresholdPx: Float,
        velocityPxPerSec: Float,
    ): Int {
        if (thresholdPx <= 0f) return 0
        if (offsetPx >= thresholdPx) return 1
        if (offsetPx <= -thresholdPx) return -1
        if (abs(velocityPxPerSec) < FLING_COMMIT_VELOCITY) return 0
        val minFlingOffset = thresholdPx * FLING_MIN_OFFSET_FRACTION
        return when {
            velocityPxPerSec > 0f && offsetPx >= minFlingOffset -> 1
            velocityPxPerSec < 0f && offsetPx <= -minFlingOffset -> -1
            else -> 0
        }
    }
}
