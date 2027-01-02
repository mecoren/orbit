package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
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

/**
 * 分段行自身的裁剪 / 描边形状（R61）：首尾段外缘取卡片圆角，段间边为直角，
 * 供行级 `orbitHoverFocusRing(interaction, shape)` 与 `clip` 复用（默认 16dp 与 [OrbitCardSegment] 同源）。
 */
fun OrbitCardEdge.segmentShape(radius: Dp = 16.dp): Shape {
    val top = if (this == OrbitCardEdge.FIRST || this == OrbitCardEdge.SINGLE) radius else 0.dp
    val bottom = if (this == OrbitCardEdge.LAST || this == OrbitCardEdge.SINGLE) radius else 0.dp
    return RoundedCornerShape(topStart = top, topEnd = top, bottomStart = bottom, bottomEnd = bottom)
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
 * 列表卡片分段容器：surfaceContainer 填充、16dp 连续卡片圆角、段间细线，
 * 与 Miuix 卡片（无描边、靠表面分层）保持同一种视觉语言。
 */
@Composable
fun OrbitCardSegment(
    edge: OrbitCardEdge,
    modifier: Modifier = Modifier,
    radius: Dp = 16.dp,
    content: @Composable () -> Unit,
) {
    if (edge == OrbitCardEdge.NONE) {
        Box(modifier) { content() }
        return
    }
    val colors = OrbitTheme.colors
    val fill = colors.surface
    val divider = colors.divider
    Box(
        // 第六十轮：路径与尺寸相关的圆角在 drawWithCache 中按 (size, edge, radius)
        // 缓存，滚动/重组重绘不再逐行逐帧新建 Path 与 Rect。
        modifier = modifier.drawWithCache {
            val w = size.width
            val h = size.height
            val r = min(radius.toPx(), min(w, h) / 2f)
            val hasTop = edge == OrbitCardEdge.FIRST || edge == OrbitCardEdge.SINGLE
            val hasBottom = edge == OrbitCardEdge.LAST || edge == OrbitCardEdge.SINGLE
            val topR = if (hasTop) r else 0f
            val bottomR = if (hasBottom) r else 0f
            val path =
                if (w > 0f && h > 0f) {
                    roundedRectPath(0f, 0f, w, h, topR, topR, bottomR, bottomR)
                } else {
                    null
                }
            val drawDivider = edge == OrbitCardEdge.FIRST || edge == OrbitCardEdge.MIDDLE
            val dividerStroke = 1.dp.toPx()
            onDrawBehind {
                if (path == null) return@onDrawBehind
                drawPath(path, fill)
                if (drawDivider) {
                    drawLine(divider, Offset(0f, h), Offset(w, h), strokeWidth = dividerStroke)
                }
            }
        },
    ) { content() }
}
