@file:Suppress("FunctionNaming")

package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitSpring
import cn.wait.orbit.cmp.core.theme.orbitTween
import top.yukonga.miuix.kmp.basic.Text

/**
 * 可按压缩放 + 可访问按压反馈容器（减弱动态时直接终态）。
 * 调用方负责业务语义与最小触控尺寸（48dp）；手势点击交给 LocalIndication。
 */
@Composable
fun OrbitPressable(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    hapticOnClick: Boolean = false,
    content: @Composable BoxScope.() -> Unit,
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val haptics = LocalHapticFeedback.current
    val scale by androidx.compose.animation.core.animateFloatAsState(
        targetValue = if (pressed && enabled) OrbitMotion.pressScale else 1f,
        animationSpec = orbitSpring(),
        label = "orbitPressScale",
    )
    Box(
        modifier =
            modifier
                .graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                }.clickable(
                    interactionSource = interaction,
                    indication = LocalIndication.current,
                    enabled = enabled,
                    onClick = {
                        if (hapticOnClick) {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        }
                        onClick()
                    },
                ),
        content = content,
    )
}

/**
 * 骨架屏微光块：减弱动态时退化为静态占位（不启动无限动画）。
 */
@Composable
fun OrbitSkeleton(
    modifier: Modifier = Modifier,
    shape: Shape = OrbitShapes.small,
) {
    val colors = OrbitTheme.colors
    val base = colors.surfaceSecondary
    if (LocalOrbitReduceMotion.current) {
        Box(modifier.clip(shape).background(base))
        return
    }
    val transition = rememberInfiniteTransition(label = "orbitSkeleton")
    val shift by transition.animateFloat(
        initialValue = -1f,
        targetValue = 2f,
        animationSpec =
            infiniteRepeatable(
                animation = tween(durationMillis = OrbitMotion.shimmer, easing = LinearEasing),
                repeatMode = RepeatMode.Restart,
            ),
        label = "orbitSkeletonShift",
    )
    val highlight = colors.outline.copy(alpha = 0.16f)
    val brush =
        Brush.linearGradient(
            colors = listOf(base, highlight, base),
            start = Offset(shift * 480f, 0f),
            end = Offset(shift * 480f + 360f, 0f),
        )
    Box(modifier.clip(shape).background(brush))
}

/** 搜索/异步列表占位骨架（语义读屏为「加载中」）。 */
@Composable
fun OrbitSkeletonList(
    rows: Int = 3,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .fillMaxWidth()
                .semantics { contentDescription = "加载中" },
    ) {
        repeat(rows) { index ->
            OrbitSkeleton(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .height(if (index == 0) 52.dp else 44.dp),
            )
            if (index != rows - 1) {
                Spacer(Modifier.height(10.dp))
            }
        }
    }
}

/**
 * 数值滚动（统计卡片）：目标值变化时从旧值滚动到新值；减弱动态时 snap。
 */
@Composable
fun OrbitAnimatedNumber(
    value: Int,
    modifier: Modifier = Modifier,
    fontSize: Int = 24,
    color: Color? = null,
    fontWeight: FontWeight? = FontWeight.SemiBold,
    label: String = "number",
) {
    val reduce = LocalOrbitReduceMotion.current
    val spec = orbitTween(OrbitMotion.counter, OrbitMotion.standard)
    val animated = remember { Animatable(0f) }
    LaunchedEffect(value, reduce) {
        if (reduce) {
            animated.snapTo(value.toFloat())
        } else {
            animated.animateTo(value.toFloat(), animationSpec = spec)
        }
    }
    Text(
        text =
            kotlin.math
                .round(animated.value)
                .toInt()
                .toString(),
        modifier = modifier,
        color = color ?: OrbitTheme.colors.titleText,
        fontSize = fontSize.sp,
        fontWeight = fontWeight,
    )
}

/**
 * 列表/卡片错峰入场：首个 8 项的延迟逐步增加，其余同档；减弱动态直接终态。
 * 只改变 alpha 与纵向位移，不改变节点存在性与语义。
 */
@Composable
fun OrbitReveal(
    index: Int = 0,
    revealKey: Any? = Unit,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val reduce = LocalOrbitReduceMotion.current
    val progress = remember(revealKey) { Animatable(if (reduce) 1f else 0f) }
    LaunchedEffect(revealKey, reduce) {
        if (reduce) {
            progress.snapTo(1f)
        } else {
            progress.snapTo(0f)
            progress.animateTo(
                targetValue = 1f,
                animationSpec =
                    tween(
                        durationMillis = OrbitMotion.reveal,
                        delayMillis = index.coerceIn(0, 8) * OrbitMotion.staggerStep,
                        easing = OrbitMotion.decelerate,
                    ),
            )
        }
    }
    Box(
        modifier =
            modifier.graphicsLayer {
                alpha = progress.value
                translationY = (1f - progress.value) * 14.dp.toPx()
            },
    ) {
        content()
    }
}
