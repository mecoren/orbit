package cn.wait.orbit.cmp.data

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import kotlin.math.hypot

/**
 * 按压高光几何与强度（第四十二轮，参考 Melox `InteractiveHighlight` 的按压光斑）。
 *
 * 纯函数供 `Modifier.orbitPressHighlight` 绘制与单测复用：按下瞬间已有小光斑，
 * 随后扩散到组件对角线；无 runtime shader 时用径向渐变近似（观感差异可忽略）。
 */
object PressHighlight {
    /** 高光落点最大不透明度（叠在卡面/按钮上清晰可见又不糊字）。 */
    const val MAX_ALPHA = 0.14f

    /** 起点半径占比（按下瞬间的初始光斑，避免从 0 起跳）。 */
    const val START_FRACTION = 0.2f

    /** 高光中心：优先取按下的落点，无落点时取组件中心。 */
    fun center(
        size: Size,
        press: Offset?,
    ): Offset = press ?: Offset(size.width / 2f, size.height / 2f)

    /** 扩散半径：从 [START_FRACTION] 占比到整条对角线，progress 夹取到 0..1。 */
    fun radius(
        size: Size,
        progress: Float,
    ): Float {
        val diagonal = hypot(size.width.toDouble(), size.height.toDouble()).toFloat()
        val clamped = progress.coerceIn(0f, 1f)
        return diagonal * (START_FRACTION + (1f - START_FRACTION) * clamped)
    }

    /** 强度：基础透明度 × 进度。 */
    fun alpha(
        base: Float,
        progress: Float,
    ): Float = base * progress.coerceIn(0f, 1f)
}
