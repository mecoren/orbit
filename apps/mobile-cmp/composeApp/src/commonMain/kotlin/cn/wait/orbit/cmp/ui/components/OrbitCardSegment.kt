package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import kotlin.math.min

/**
 * 列表卡片分段位置（对齐 Flutter `OrbitCardEdge`）：
 * FIRST/LAST/MIDDLE 拼同一张卡（外缘圆角 + 左右描边 + 段间 1px divider），
 * SINGLE 为独立整卡，NONE 为卡外扁平行（不画卡面）。
 *
 * 卡片由每行自带的分段拼出而不是整卡包裹，保持 LazyColumn 逐行虚拟化。
 */
enum class OrbitCardEdge {
    NONE, FIRST, MIDDLE, LAST, SINGLE;

    companion object {
        fun of(index: Int, count: Int): OrbitCardEdge = when {
            count <= 1 -> SINGLE
            index <= 0 -> FIRST
            index >= count - 1 -> LAST
            else -> MIDDLE
        }
    }
}

/** 四角独立圆角的矩形路径（角度 0°=3 点方向，顺时针为正）。 */
private fun roundedRectPath(
    left: Float,
    top: Float,
    right: Float,
    bottom: Float,
    topLeft: Float,
    topRight: Float,
    bottomRight: Float,
    bottomLeft: Float,
): Path {
    val path = Path()
    path.moveTo(left + topLeft, top)
    path.lineTo(right - topRight, top)
    if (topRight > 0f) {
        path.arcTo(
            Rect(right - 2 * topRight, top, right, top + 2 * topRight),
            startAngleDegrees = -90f,
            sweepAngleDegrees = 90f,
            forceMoveTo = false,
        )
    }
    path.lineTo(right, bottom - bottomRight)
    if (bottomRight > 0f) {
        path.arcTo(
            Rect(right - 2 * bottomRight, bottom - 2 * bottomRight, right, bottom),
            startAngleDegrees = 0f,
            sweepAngleDegrees = 90f,
            forceMoveTo = false,
        )
    }
    path.lineTo(left + bottomLeft, bottom)
    if (bottomLeft > 0f) {
        path.arcTo(
            Rect(left, bottom - 2 * bottomLeft, left + 2 * bottomLeft, bottom),
            startAngleDegrees = 90f,
            sweepAngleDegrees = 90f,
            forceMoveTo = false,
        )
    }
    path.lineTo(left, top + topLeft)
    if (topLeft > 0f) {
        path.arcTo(
            Rect(left, top, left + 2 * topLeft, top + 2 * topLeft),
            startAngleDegrees = 180f,
            sweepAngleDegrees = 90f,
            forceMoveTo = false,
        )
    }
    path.close()
    return path
}

/**
 * 列表卡片分段容器：填充 surface，外缘画 1dp outline、段间画 1dp divider。
 * 圆角默认 medium（14dp，与卡片/按钮同档）；参数据 Flutter
 * `orbit_list_card.dart` 的 CustomPainter 逐笔对齐（0.5dp 内缩避免半像素发虚）。
 */
@Composable
fun OrbitCardSegment(
    edge: OrbitCardEdge,
    modifier: Modifier = Modifier,
    radius: Dp = OrbitShapes.radiusLarge.dp,
    content: @Composable () -> Unit,
) {
    if (edge == OrbitCardEdge.NONE) {
        Box(modifier) { content() }
        return
    }
    val colors = OrbitTheme.colors
    val fill = colors.surface.copy(alpha = 0.90f)
    val outline = colors.outline
    val divider = colors.divider
    Box(
        modifier = modifier.drawBehind {
            val w = size.width
            val h = size.height
            if (w <= 0f || h <= 0f) return@drawBehind
            val r = min(radius.toPx(), min(w, h) / 2f)
            val hasTop = edge == OrbitCardEdge.FIRST || edge == OrbitCardEdge.SINGLE
            val hasBottom = edge == OrbitCardEdge.LAST || edge == OrbitCardEdge.SINGLE
            val topR = if (hasTop) r else 0f
            val bottomR = if (hasBottom) r else 0f
            drawPath(
                roundedRectPath(0f, 0f, w, h, topR, topR, bottomR, bottomR),
                fill,
            )
            val inset = 0.5.dp.toPx()
            val l = inset
            val t = inset
            val rg = w - inset
            val b = h - inset
            val innerR = (r - inset).coerceAtLeast(0f)
            val strokeWidth = 1.dp.toPx()
            val stroke = Stroke(width = strokeWidth)
            when (edge) {
                OrbitCardEdge.SINGLE -> drawPath(
                    roundedRectPath(l, t, rg, b, innerR, innerR, innerR, innerR),
                    outline,
                    style = stroke,
                )
                OrbitCardEdge.FIRST -> {
                    val path = Path()
                    path.moveTo(l, b)
                    path.lineTo(l, t + innerR)
                    if (innerR > 0f) {
                        path.arcTo(
                            Rect(l, t, l + 2 * innerR, t + 2 * innerR),
                            startAngleDegrees = 180f,
                            sweepAngleDegrees = 90f,
                            forceMoveTo = false,
                        )
                    }
                    path.lineTo(rg - innerR, t)
                    if (innerR > 0f) {
                        path.arcTo(
                            Rect(rg - 2 * innerR, t, rg, t + 2 * innerR),
                            startAngleDegrees = -90f,
                            sweepAngleDegrees = 90f,
                            forceMoveTo = false,
                        )
                    }
                    path.lineTo(rg, b)
                    drawPath(path, outline, style = stroke)
                    drawLine(divider, Offset(l, b), Offset(rg, b), strokeWidth = strokeWidth)
                }
                OrbitCardEdge.LAST -> {
                    val path = Path()
                    path.moveTo(l, t)
                    path.lineTo(l, b - innerR)
                    if (innerR > 0f) {
                        path.arcTo(
                            Rect(l, b - 2 * innerR, l + 2 * innerR, b),
                            // 当前点在左下角圆弧的左端（180°），顺时针绘图坐标下
                            // 向左下底边（90°）走是 -90° 扫掠。
                            startAngleDegrees = 180f,
                            sweepAngleDegrees = -90f,
                            forceMoveTo = false,
                        )
                    }
                    path.lineTo(rg - innerR, b)
                    if (innerR > 0f) {
                        path.arcTo(
                            Rect(rg - 2 * innerR, b - 2 * innerR, rg, b),
                            // 当前点在右下角圆弧的下端（90°），走向右竖边（0°）。
                            startAngleDegrees = 90f,
                            sweepAngleDegrees = -90f,
                            forceMoveTo = false,
                        )
                    }
                    path.lineTo(rg, t)
                    drawPath(path, outline, style = stroke)
                }
                OrbitCardEdge.MIDDLE -> {
                    drawLine(outline, Offset(l, t), Offset(l, b), strokeWidth = strokeWidth)
                    drawLine(outline, Offset(rg, t), Offset(rg, b), strokeWidth = strokeWidth)
                    drawLine(divider, Offset(l, b), Offset(rg, b), strokeWidth = strokeWidth)
                }
                OrbitCardEdge.NONE -> Unit
            }
        },
    ) { content() }
}
