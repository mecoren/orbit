package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme

/** 窗口宽度分级：Compact < 840、Medium 840–1199、Expanded >= 1200。 */
enum class OrbitWindowClass { COMPACT, MEDIUM, EXPANDED }

fun orbitWindowClass(width: Dp): OrbitWindowClass =
    when {
        width >= OrbitDimens.windowExpandedMinWidth -> OrbitWindowClass.EXPANDED
        width >= OrbitDimens.windowMediumMinWidth -> OrbitWindowClass.MEDIUM
        else -> OrbitWindowClass.COMPACT
    }

/**
 * Expanded 主从分栏详情宽度：优先 40%，夹在 360–480dp，且保证左侧主栏至少 420dp。
 * 调用方保证可用宽度足以容纳 360+420+分隔线（Expanded 最小 1200 减去 280 导航轨）。
 */
fun orbitDetailPaneWidth(availableWidth: Dp): Dp {
    val preferred = availableWidth * 0.4f
    val byMaster =
        (availableWidth - OrbitDimens.wideMasterMinWidth - OrbitDimens.widePaneDividerWidth)
            .coerceAtLeast(OrbitDimens.wideDetailPreferredWidth)
    val maxWidth = minOf(OrbitDimens.wideDetailMaxWidth, byMaster)
    return preferred.coerceIn(OrbitDimens.wideDetailMinWidth, maxWidth)
}

/**
 * 指针/键盘反馈环：hover 显示弱强调描边，键盘 focus 显示 2dp 主题色描边。
 * 必须与 clickable 共用同一个 [interactionSource]；焦点/悬停不改变布局与语义。
 */
@Composable
fun Modifier.orbitHoverFocusRing(
    interactionSource: MutableInteractionSource,
    cornerRadius: Dp = OrbitDimens.space16,
): Modifier {
    val colors = OrbitTheme.colors
    val hovered by interactionSource.collectIsHoveredAsState()
    val focused by interactionSource.collectIsFocusedAsState()
    if (!hovered && !focused) return this
    val strokeColor = if (focused) colors.accent else colors.accent.copy(alpha = 0.32f)
    val strokeWidth = if (focused) 2.dp else 1.dp
    return drawWithContent {
        drawContent()
        val strokePx = strokeWidth.toPx()
        drawRoundRect(
            color = strokeColor,
            topLeft = Offset(strokePx / 2f, strokePx / 2f),
            size = Size(size.width - strokePx, size.height - strokePx),
            cornerRadius = CornerRadius(cornerRadius.toPx()),
            style = Stroke(width = strokePx),
        )
    }
}

/** 分栏圆角（供调用方与 ring 共享，避免裸值）。 */
val OrbitPaneShape = RoundedCornerShape(OrbitDimens.cardPadding)
