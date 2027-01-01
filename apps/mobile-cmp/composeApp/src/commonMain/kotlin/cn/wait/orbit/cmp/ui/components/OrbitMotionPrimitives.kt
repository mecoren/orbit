@file:Suppress("FunctionNaming")

package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationVector1D
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitSpring
import cn.wait.orbit.cmp.core.theme.orbitTween
import cn.wait.orbit.cmp.data.MotionDirection
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.PressHighlight
import cn.wait.orbit.cmp.data.motionDirectionSign
import cn.wait.orbit.cmp.data.performOrbitHaptic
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
                            performOrbitHaptic(haptics, OrbitHapticAction.PRESS)
                        }
                        onClick()
                    },
                ),
        content = content,
    )
}

/**
 * 按压高光（第四十二轮，参考 Melox `InteractiveHighlight`）：按下时在指针落点扩散柔和高光，
 * 抬起 / 取消弹簧收回；径向渐变近似（不依赖 runtime shader），减弱动态直接落终态。
 *
 * 必须与 clickable 共用同一个 [interactionSource]（否则收不到按压态）；只在 Initial 通道
 * 观察落点，不消费手势、不改布局/语义。
 */
@Composable
fun Modifier.orbitPressHighlight(
    interactionSource: MutableInteractionSource,
    shape: Shape = RectangleShape,
    color: Color = OrbitTheme.colors.accent,
    alpha: Float = PressHighlight.MAX_ALPHA,
): Modifier {
    val pressed by interactionSource.collectIsPressedAsState()
    val progress by animateFloatAsState(
        targetValue = if (pressed) 1f else 0f,
        animationSpec = orbitSpring(dampingRatio = 0.5f, stiffness = 300f),
        label = "orbitPressHighlight",
    )
    var pressPoint by remember { mutableStateOf<Offset?>(null) }
    return this
        .clip(shape)
        .pointerInput(Unit) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                pressPoint = down.position
                var event: androidx.compose.ui.input.pointer.PointerEvent
                do {
                    event = awaitPointerEvent(PointerEventPass.Initial)
                } while (event.changes.any { it.pressed })
            }
        }.drawWithContent {
            drawContent()
            val p = progress
            if (p <= 0f) return@drawWithContent
            val area = Size(size.width, size.height)
            val center = PressHighlight.center(area, pressPoint)
            val colors =
                listOf(
                    color.copy(alpha = PressHighlight.alpha(alpha, p)),
                    color.copy(alpha = 0f),
                )
            val brush =
                Brush.radialGradient(
                    colors = colors,
                    center = center,
                    radius = PressHighlight.radius(area, p).coerceAtLeast(1f),
                )
            drawRect(brush = brush, size = area)
        }
}

/**
 * 统一列表项动效（第四十五轮）：LazyColumn 行淡入/退场 + 位置重排弹簧；减弱动态直接返回原修饰符。
 * 覆盖看板/表格/搜索/Logbook/回收站/矩阵/主列表，禁止各页手写裸 tween/spring。
 */
@Composable
fun LazyItemScope.orbitItemMotion(modifier: Modifier = Modifier): Modifier =
    if (LocalOrbitReduceMotion.current) {
        modifier
    } else {
        modifier.animateItem(
            fadeInSpec = tween(OrbitMotion.normal, easing = OrbitMotion.decelerate),
            placementSpec = spring(dampingRatio = Spring.DampingRatioNoBouncy, stiffness = Spring.StiffnessMediumLow),
            fadeOutSpec = tween(OrbitMotion.fast, easing = OrbitMotion.accelerate),
        )
    }

/** 完成行强调浅底闪退进度（第四十五轮抽取）：仅未完成→完成翻转播一次；首帧/取消/减弱动态直接终态。 */
@Composable
fun rememberCompletionFlash(done: Boolean): Animatable<Float, AnimationVector1D> {
    val reduceMotion = LocalOrbitReduceMotion.current
    val flash = remember { Animatable(1f) }
    var previousDone by remember { mutableStateOf(done) }
    val spec = orbitTween(OrbitMotion.completionFlash, OrbitMotion.decelerate)
    LaunchedEffect(done) {
        if (done != previousDone) {
            previousDone = done
            if (done && !reduceMotion) {
                flash.snapTo(0f)
                flash.animateTo(1f, spec)
            } else {
                flash.snapTo(1f)
            }
        }
    }
    return flash
}

/** 骨架屏微光块：减弱动态时退化为静态占位（不启动无限动画）。 */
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

/**
 * 方向感知内容揭示（第四十四轮）：列表视图切换 / 日历翻档翻页时，新内容自对应方向侧
 * 轻推入位并淡入（前进自右、后退自左），今天跳转/选中日变化原地淡入；首次组合直落
 * 终态不播开场动画，减弱动态直接终态。只作用绘制层位移与透明度，不改布局与语义。
 *
 * 调用方在事件中同步更新 [revealKey] 与 [direction]；同一 key 内的数据刷新不触发动画。
 */
@Composable
fun Modifier.orbitDirectionalReveal(
    revealKey: Any?,
    direction: MotionDirection,
    distance: Dp = 18.dp,
): Modifier {
    val reduce = LocalOrbitReduceMotion.current
    val progress = remember(revealKey) { Animatable(1f) }
    var initialized by remember { mutableStateOf(false) }
    val spec = orbitTween(OrbitMotion.normal, OrbitMotion.standard)
    LaunchedEffect(revealKey, reduce) {
        if (!initialized) {
            initialized = true
            progress.snapTo(1f)
            return@LaunchedEffect
        }
        if (reduce) {
            progress.snapTo(1f)
        } else {
            progress.snapTo(0f)
            progress.animateTo(1f, spec)
        }
    }
    val sign = motionDirectionSign(direction)
    return this.graphicsLayer {
        val p = progress.value
        translationX = sign * distance.toPx() * (1f - p)
        alpha = if (p >= 1f) 1f else 0.55f + 0.45f * p
    }
}

/**
 * 模块切换轻过渡（第五十四轮）：宽屏 / 「更多」模块切换时新内容 160ms 淡入 + 4dp 上浮
 * （与 GPUI `switch_reveal` 同档：起始不透明度 0.60），首次组合直落终态、减弱动态直落终态；
 * 只作用绘制层位移与透明度，不改布局与语义。
 */
@Composable
fun Modifier.orbitSwitchReveal(revealKey: Any?): Modifier {
    val reduce = LocalOrbitReduceMotion.current
    val progress = remember(revealKey) { Animatable(1f) }
    var initialized by remember { mutableStateOf(false) }
    val spec = orbitTween(OrbitMotion.fast, OrbitMotion.decelerate)
    LaunchedEffect(revealKey, reduce) {
        if (!initialized) {
            initialized = true
            progress.snapTo(1f)
            return@LaunchedEffect
        }
        if (reduce) {
            progress.snapTo(1f)
        } else {
            progress.snapTo(0f)
            progress.animateTo(1f, spec)
        }
    }
    return this.graphicsLayer {
        val p = progress.value
        alpha = if (p >= 1f) 1f else 0.60f + 0.40f * p
        translationY = (1f - p) * 4.dp.toPx()
    }
}

/**
 * 居中浮层进出场原语（第四十九轮：命令面板 / 快捷键帮助）。
 *
 * 挂载播淡入 + 轻微上浮缩放（仅绘制层 `graphicsLayer`，不触发逐帧重组）；
 * 关闭时把 `show` 等价态置为 false 并登记到 `LocalOrbitOverlayLayer`，
 * 因此按钮/遮罩/返回键/`overlay.dismiss()` 都先播退场动画，结束后按层 id 摘层；
 * 减弱动态直接落终态。`progress` 以函数下发，调用方只在绘制层读取，避免逐帧重组。
 */
@Composable
fun OrbitModalPresence(
    onExitFinished: () -> Unit = {},
    content: @Composable (progress: () -> Float) -> Unit,
) {
    val reduce = LocalOrbitReduceMotion.current
    val layer = LocalOrbitOverlayLayer.current
    var visible by remember { mutableStateOf(true) }
    val progress = remember { Animatable(if (reduce) 1f else 0f) }
    DisposableEffect(layer) {
        layer?.registerClose { visible = false }
        onDispose { layer?.unregisterClose() }
    }
    LaunchedEffect(visible, reduce) {
        if (visible) {
            if (reduce) {
                progress.snapTo(1f)
            } else {
                progress.snapTo(0f)
                progress.animateTo(1f, tween(OrbitMotion.normal, easing = OrbitMotion.decelerate))
            }
        } else {
            if (!reduce) {
                progress.animateTo(0f, tween(OrbitMotion.fast, easing = OrbitMotion.accelerate))
            }
            if (layer != null) layer.finish(onExitFinished) else onExitFinished()
        }
    }
    content { progress.value }
}

/** 居中浮层卡面入场姿态：96%→100% 缩放 + 12dp 上浮；与 [OrbitModalPresence] 同源。 */
fun Modifier.orbitModalCard(progress: () -> Float): Modifier =
    graphicsLayer {
        val p = progress().coerceIn(0f, 1f)
        alpha = p
        val scale = 0.96f + 0.04f * p
        scaleX = scale
        scaleY = scale
        translationY = (1f - p) * 12.dp.toPx()
    }
