package cn.wait.orbit.cmp.data

import kotlin.math.PI
import kotlin.math.sin

/**
 * 完成态反馈曲线（第四十四轮）：纯函数，供任务行完成闪退与勾选弹跳复用。
 *
 * - [flashAlpha]：完成瞬间强调浅底从 `MAX_FLASH_ALPHA` 二次缓出到 0（progress 0→1）；
 * - [popScale]：单峰弹跳缩放（0/1 端点恰为 1，中点峰值 1 + POP_PEAK）。
 * 减弱动态由调用方直接落终态（不调用曲线）。
 */
object CompletionFeedback {
    const val MAX_FLASH_ALPHA = 0.16f
    const val POP_PEAK = 0.12f

    fun flashAlpha(progress: Float): Float {
        val p = progress.coerceIn(0f, 1f)
        val remain = 1f - p
        return MAX_FLASH_ALPHA * remain * remain
    }

    fun popScale(progress: Float): Float {
        val p = progress.coerceIn(0f, 1f)
        return 1f + POP_PEAK * sin(PI.toFloat() * p).coerceAtLeast(0f)
    }
}
