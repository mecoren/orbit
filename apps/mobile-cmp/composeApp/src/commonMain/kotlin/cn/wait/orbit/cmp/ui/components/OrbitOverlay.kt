package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.orbitSpring
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.navigation.ToastState
import top.yukonga.miuix.kmp.blur.LayerBackdrop
import kotlinx.coroutines.delay
import kotlin.time.Clock
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.ButtonDefaults

/**
 * 全局 Overlay 承载：底部浮起卡 + 0.45 遮罩。
 *
 * 页面内任何弹层都通过 `LocalOverlay.current.show { ... }` 打开，避免各页
 * 重复实现 Dialog/BottomSheet；层级在底栏与 FAB 之上，点遮罩即关闭。
 *
 * **层栈（2026-12-17 第二十三轮）**：`show` 压入新层、`dismiss` 弹出栈顶层，
 * 下层保持组合与输入状态（快速添加面板上弹日期/优先级/项目/标签选择器时
 * 面板与草稿不再被单槽替换销毁；选完选择器自关后回到面板）。弹层内再打开
 * 的弹层（确认框/选择器/二级面板）因此天然形成模态叠层。
 */
class OrbitOverlayState {
    private data class Layer(val id: Long, val content: @Composable () -> Unit)

    private var layers by mutableStateOf(listOf<Layer>())
    private var nextId = 0L

    /** 各层弹层登记的动画关闭入口（`OrbitSheet` 把 `show=false` 注册进来）。 */
    private val closeHandlers = mutableMapOf<Long, () -> Unit>()

    /** 已触发退场动画、仍在等动画结束摘层的层 id（连续 dismiss 时跳过它们关闭下一层）。 */
    private val closingLayers = mutableSetOf<Long>()

    /**
     * 正在收口的层：`OrbitSheet` 退场动画结束后调用 `onDismiss`（通常是 `overlay.dismiss()`），
     * 此时按该 id 摘层而不是摘栈顶——退场窗内新压入的弹层不会被旧层的收尾误弹掉。
     */
    private var pendingRemoval: Long? = null

    /** 当前栈顶层内容（无弹层为 null）。 */
    val content: (@Composable () -> Unit)?
        get() = layers.lastOrNull()?.content

    /** 当前弹层栈深度（0 = 无弹层）。 */
    val depth: Int
        get() = layers.size

    /** 未在退场中的活跃层数：旧层退场仍留在栈内，但不应计入上层焦点基线。 */
    val activeDepth: Int
        get() = layers.count { it.id !in closingLayers }

    fun show(content: @Composable () -> Unit) {
        layers = layers + Layer(nextId++, content)
    }

    /**
     * 关闭栈顶弹层：若该层是已登记动画关闭的 `OrbitSheet`，先播退场动画，
     * 动画结束再由 `finishLayer` 按 id 摘层；其余弹层保持原立即出栈语义。
     */
    fun dismiss() {
        val pending = pendingRemoval
        if (pending != null) {
            pendingRemoval = null
            if (layers.any { it.id == pending }) removeLayer(pending)
            return
        }
        // 与同步栈口径一致：一次 dismiss 推进一层；正在退场动画中的层已被逻辑关闭，
        // 连续 dismiss（如菜单选「全屏」时「关菜单 + 关快加面板」）继续关闭下面一层。
        val target = layers.lastOrNull { it.id !in closingLayers } ?: return
        val close = closeHandlers[target.id]
        if (close != null) {
            closingLayers += target.id
            close()
        } else {
            removeLayer(target.id)
        }
    }

    /** 清空全部弹层（页面切换 / 宿主销毁时使用）。 */
    fun clear() {
        closeHandlers.clear()
        closingLayers.clear()
        pendingRemoval = null
        if (layers.isNotEmpty()) layers = emptyList()
    }

    internal fun layerScope(id: Long): OrbitOverlayLayer = OrbitOverlayLayer(this, id)

    internal fun registerClose(id: Long, close: () -> Unit) {
        closeHandlers[id] = close
    }

    internal fun unregisterClose(id: Long) {
        closeHandlers.remove(id)
    }

    /** 弹层退场动画结束后的统一收口：先按 id 摘掉自己，再执行调用方 `onDismiss` 清理。 */
    internal fun finishLayer(id: Long, onDismiss: () -> Unit) {
        closeHandlers.remove(id)
        closingLayers.remove(id)
        val previous = pendingRemoval
        pendingRemoval = id
        try {
            onDismiss()
        } finally {
            pendingRemoval = previous
            if (layers.any { it.id == id }) {
                removeLayer(id)
            }
        }
    }

    private fun removeLayer(id: Long) {
        closeHandlers.remove(id)
        closingLayers.remove(id)
        if (layers.any { it.id == id }) {
            layers = layers.filterNot { it.id == id }
        }
    }

    internal fun layerEntries(): List<Pair<Long, @Composable () -> Unit>> =
        layers.map { it.id to it.content }
}

/** 单层弹层作用域：由 [OrbitOverlayHost] 下发，供 `OrbitSheet` 登记/收口退场动画。 */
class OrbitOverlayLayer internal constructor(
    private val state: OrbitOverlayState,
    internal val id: Long,
) {
    internal fun registerClose(close: () -> Unit) = state.registerClose(id, close)

    internal fun unregisterClose() = state.unregisterClose(id)

    internal fun finish(onDismiss: () -> Unit) = state.finishLayer(id, onDismiss)
}

val LocalOrbitOverlayLayer = staticCompositionLocalOf<OrbitOverlayLayer?> { null }

val LocalOverlay = staticCompositionLocalOf { OrbitOverlayState() }

@Composable
fun OrbitOverlayHost(state: OrbitOverlayState) {
    // 遮罩/形变/拖拽/返回键全部由承载方的 Miuix OverlayBottomSheet 负责；
    // 宿主按层栈顺序挂载，每层用稳定 id 作 key 保持下层组合状态。
    state.layerEntries().forEach { (id, content) ->
        key(id) {
            val layer = remember(id) { state.layerScope(id) }
            CompositionLocalProvider(LocalOrbitOverlayLayer provides layer) {
                content()
            }
        }
    }
}

/** 顶部轻提示（3.5s 自动收起，动作按钮恒在卡片最右）。 */
@Composable
fun OrbitToastHost(toast: ToastState?, onDismiss: () -> Unit) {
    val colors = OrbitTheme.colors
    val reduceMotion = LocalOrbitReduceMotion.current
    var last by remember { mutableStateOf<ToastState?>(null) }
    // R62：动作防抖窗——撤销后紧接发布的「重做」Toast 位于同一位置，双击第二下不得误触重做；
    // 退场窗保留的旧 Toast（toast == null）也不再接受动作。
    var lastActionAtMs by remember { mutableStateOf(0L) }
    if (toast != null) last = toast
    LaunchedEffect(toast?.id) {
        if (toast != null) {
            delay(3500)
            onDismiss()
        }
    }
    AnimatedVisibility(
        visible = toast != null,
        enter =
            if (reduceMotion) {
                EnterTransition.None
            } else {
                slideInVertically(
                    animationSpec = tween(OrbitMotion.normal, easing = OrbitMotion.decelerate),
                    initialOffsetY = { -it },
                ) + fadeIn(tween(OrbitMotion.fast))
            },
        exit =
            if (reduceMotion) {
                ExitTransition.None
            } else {
                slideOutVertically(
                    animationSpec = tween(OrbitMotion.fast, easing = OrbitMotion.accelerate),
                    targetOffsetY = { -it },
                ) + fadeOut(tween(OrbitMotion.fast))
            },
        modifier = Modifier.fillMaxSize(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            contentAlignment = Alignment.TopCenter,
        ) {
            val current = last ?: return@Box
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .shadow(8.dp, OrbitShapes.medium)
                    .clip(OrbitShapes.medium)
                    .background(colors.surfaceElevated)
                    .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    current.text,
                    color = colors.titleText,
                    fontSize = 14.sp,
                    modifier = Modifier.weight(1f),
                    maxLines = 2,
                )
                if (current.actionLabel != null) {
                    Spacer(Modifier.width(8.dp))
                    TextButton(
                        text = current.actionLabel,
                        onClick = {
                            if (toast == null) return@TextButton
                            val now = Clock.System.now().toEpochMilliseconds()
                            if (now - lastActionAtMs in 0 until 400L) return@TextButton
                            lastActionAtMs = now
                            // 先收起当前提示，再执行动作：撤销/重做动作会立刻发布新提示，
                            // 后置 dismiss 会把新提示一起清掉（撤销后「重做」消失）。
                            onDismiss()
                            current.onAction?.invoke()
                        },
                        colors = ButtonDefaults.textButtonColors(textColor = colors.accent),
                        minHeight = 48.dp,
                    )
                }
            }
        }
    }
}

/**
 * 悬浮主钮（56dp 圆钮；长按套用模板）。
 *
 * 传入 [glassSource] 时走 Miuix `miuix-blur` 原生玻璃（Flutter 端 OS4 玻璃 FAB 的对位），
 * 图标转主题强调色并加一圈描边保证白底可辨识；无采样源时回落实心强调色，
 * 测试壳与独立页面不依赖壳层接线。
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun OrbitFab(
    onClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
    glassSource: LayerBackdrop? = null,
) {
    val colors = OrbitTheme.colors
    val haptics = LocalHapticFeedback.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    // 按压缩放反馈：跟手弹簧下压到 0.97，松手回弹；长按加触感反馈。
    val pressScale by animateFloatAsState(
        targetValue = if (pressed) OrbitMotion.pressScale else 1f,
        animationSpec = orbitSpring(),
        label = "fab-press",
    )
    val longPress: () -> Unit = {
        performOrbitHaptic(haptics, OrbitHapticAction.LONG_PRESS)
        onLongClick()
    }
    val pressModifier = Modifier.graphicsLayer {
        scaleX = pressScale
        scaleY = pressScale
    }
    if (glassSource != null) {
        OrbitGlassPanel(
            source = glassSource,
            shape = CircleShape,
            modifier = modifier
                .size(56.dp)
                .then(pressModifier)
                .shadow(6.dp, CircleShape),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clip(CircleShape)
                    .border(1.dp, colors.outline.copy(alpha = 0.85f), CircleShape)
                    .semantics {
                        contentDescription = "新建任务"
                        role = Role.Button
                    }
                    .combinedClickable(
                        interactionSource = interactionSource,
                        indication = LocalIndication.current,
                        onClick = onClick,
                        onLongClick = longPress,
                    ),
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(OrbitIconName.plus, colors.accent, size = 26.dp, strokeWidth = 2.2f)
            }
        }
        return
    }
    Box(
        modifier = modifier
            .size(56.dp)
            .then(pressModifier)
            .shadow(6.dp, CircleShape)
            .clip(CircleShape)
            .background(colors.accent)
            .semantics {
                contentDescription = "新建任务"
                role = Role.Button
            }
            .combinedClickable(
                interactionSource = interactionSource,
                indication = LocalIndication.current,
                onClick = onClick,
                onLongClick = longPress,
            ),
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(OrbitIconName.plus, Color.White, size = 26.dp, strokeWidth = 2.2f)
    }
}

