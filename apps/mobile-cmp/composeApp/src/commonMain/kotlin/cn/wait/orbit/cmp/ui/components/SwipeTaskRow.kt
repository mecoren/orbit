package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.SwipePhysics
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.anim.folmeSpring
import top.yukonga.miuix.kmp.basic.Text

/**
 * 左滑 / 右滑任务行（对齐 Flutter `Slidable` 口径）：
 * - 右滑露出「完成 / 恢复」（主题蓝，等价勾选框）
 * - 左滑露出「删除」（红，入回收站可撤销）
 * 两个方向都需超过阈值才触发，未过阈值回弹；行本体保持点击/长按语义。
 *
 * 性能口径：动作层常驻两侧、只靠行体位移揭示（不再逐帧改动作层宽度）；
 * 拖动期写普通状态、位移在 layout 阶段读取，拖动/回弹全程不触发重组。
 */
@Composable
fun SwipeTaskRow(
    onComplete: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier = Modifier,
    rowBackground: Color = OrbitTheme.colors.background,
    startLabel: String = "完成",
    startIcon: OrbitIconName = OrbitIconName.check,
    endLabel: String = "删除",
    endIcon: OrbitIconName = OrbitIconName.trash2,
    edge: OrbitCardEdge = OrbitCardEdge.NONE,
    content: @Composable () -> Unit,
) {
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val anim = remember { Animatable(0f) }
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val reduceMotion = LocalOrbitReduceMotion.current
    val thresholdPx = with(density) { 56.dp.toPx() }
    var dragging by remember { mutableStateOf(false) }
    var dragOffset by remember { mutableFloatStateOf(0f) }
    var rawDragOffset by remember { mutableFloatStateOf(0f) }
    var actionWidthPx by remember { mutableFloatStateOf(with(density) { 96.dp.toPx() }) }
    // 下标 0=右滑完成、1=左滑删除：每次拖动只触发一次阈值触感（普通数组避免逐帧重组）。
    val thresholdHapticFired = remember { BooleanArray(2) }

    LaunchedEffect(Unit) { anim.snapTo(0f) }

    val dragState = rememberDraggableState { delta ->
        rawDragOffset = (rawDragOffset + delta).coerceIn(-actionWidthPx * 3f, actionWidthPx * 3f)
        dragOffset = SwipePhysics.resistance(rawDragOffset, actionWidthPx)
        if (dragOffset >= thresholdPx && !thresholdHapticFired[0]) {
            thresholdHapticFired[0] = true
            performOrbitHaptic(haptics, OrbitHapticAction.SWIPE_THRESHOLD)
        } else if (dragOffset <= -thresholdPx && !thresholdHapticFired[1]) {
            thresholdHapticFired[1] = true
            performOrbitHaptic(haptics, OrbitHapticAction.SWIPE_THRESHOLD)
        }
    }

    BoxWithConstraints(modifier = modifier.fillMaxWidth()) {
        actionWidthPx = with(density) { (maxWidth * 0.26f).toPx() }
        val actionWidth = maxWidth * 0.26f
        val actionShape = when (edge) {
            OrbitCardEdge.NONE -> RoundedCornerShape(12.dp)
            OrbitCardEdge.FIRST -> RoundedCornerShape(topStart = 14.dp, topEnd = 14.dp)
            OrbitCardEdge.MIDDLE -> RoundedCornerShape(0.dp)
            OrbitCardEdge.LAST -> RoundedCornerShape(bottomStart = 14.dp, bottomEnd = 14.dp)
            OrbitCardEdge.SINGLE -> RoundedCornerShape(14.dp)
        }
        Box(modifier = Modifier.fillMaxWidth()) {
            // 动作层常驻两侧：行体滑动即揭示，避免逐帧改宽度触发重组；隐藏动作文案不进无障碍树。
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .clip(actionShape)
                    .clearAndSetSemantics { },
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .fillMaxHeight()
                        .width(actionWidth)
                        .background(colors.accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.graphicsLayer {
                            val shown = if (dragging) dragOffset else anim.value
                            val progress = SwipePhysics.actionProgress(shown, actionWidthPx)
                            val scale = if (reduceMotion) 1f else 0.82f + 0.18f * progress
                            scaleX = scale
                            scaleY = scale
                            alpha = 0.72f + 0.28f * progress
                        },
                    ) {
                        OrbitIcon(startIcon, colors.onAccent, size = 18.dp)
                        Text(
                            startLabel,
                            color = colors.onAccent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(start = 4.dp),
                        )
                    }
                }
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .fillMaxHeight()
                        .width(actionWidth)
                        .background(colors.destructive),
                    contentAlignment = Alignment.Center,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.graphicsLayer {
                            val shown = if (dragging) dragOffset else anim.value
                            val progress = SwipePhysics.actionProgress(shown, actionWidthPx)
                            val scale = if (reduceMotion) 1f else 0.82f + 0.18f * progress
                            scaleX = scale
                            scaleY = scale
                            alpha = 0.72f + 0.28f * progress
                        },
                    ) {
                        OrbitIcon(endIcon, colors.onAccent, size = 18.dp)
                        Text(
                            endLabel,
                            color = colors.onAccent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(start = 4.dp),
                        )
                    }
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(rowBackground)
                    // 位移在 layout 阶段读取：拖动/回弹只失效放置，不重组。
                    .offset {
                        IntOffset(
                            (if (dragging) dragOffset else anim.value).roundToInt(),
                            0,
                        )
                    }
                    .draggable(
                        orientation = Orientation.Horizontal,
                        state = dragState,
                        onDragStarted = {
                            dragging = true
                            rawDragOffset = anim.value
                            dragOffset = anim.value
                            thresholdHapticFired[0] = false
                            thresholdHapticFired[1] = false
                            performOrbitHaptic(haptics, OrbitHapticAction.SWIPE_COMMIT)
                        },
                        onDragStopped = { velocity ->
                            val direction = SwipePhysics.shouldCommit(dragOffset, thresholdPx, velocity)
                            when (direction) {
                                1 -> {
                                    performOrbitHaptic(haptics, OrbitHapticAction.SWIPE_COMMIT)
                                    onComplete()
                                }
                                -1 -> {
                                    performOrbitHaptic(haptics, OrbitHapticAction.SWIPE_COMMIT)
                                    onDelete()
                                }
                            }
                            dragging = false
                            scope.launch {
                                if (reduceMotion) {
                                    anim.snapTo(0f)
                                } else {
                                    anim.snapTo(dragOffset)
                                    anim.animateTo(0f, folmeSpring(damping = 0.9f, response = 0.35f))
                                }
                            }
                        },
                    ),
            ) {
                content()
            }
        }
    }
}

/** 绑定仓库动作的任务行（完成/删除/顺延到明天），供各列表复用。 */
@Composable
fun SwipeableTaskRow(
    state: cn.wait.orbit.cmp.navigation.OrbitAppState,
    task: cn.wait.orbit.cmp.data.model.Task,
    modifier: Modifier = Modifier,
    rowBackground: Color = OrbitTheme.colors.background,
    showProject: Boolean = true,
    showDetail: Boolean = true,
    showTags: Boolean = true,
    selectionMode: Boolean = false,
    selected: Boolean = false,
    edge: OrbitCardEdge = OrbitCardEdge.NONE,
    trailing: (@Composable () -> Unit)? = null,
    descriptionMarker: Boolean = false,
    onOpen: () -> Unit,
    onLongPress: () -> Unit,
) {
    val overlay = LocalOverlay.current
    SwipeTaskRow(
        onComplete = { state.completeTaskWithUndo(task.id) },
        // 对齐 Flutter：左滑删除先二次确认（显示任务标题），确认后入回收站并可撤销。
        onDelete = {
            showConfirm(
                overlay,
                "删除任务",
                "确定要删除「${task.title.take(24)}」吗？任务将移入回收站，可在撤销提示或回收站中恢复。",
                "删除",
                true,
            ) { state.deleteTaskWithUndo(task.id) }
        },
        modifier = modifier,
        // 已完成任务左滑入口是「恢复」+ undo 图标（对齐 Flutter sub_list_screen）。
        startLabel = if (task.done) "恢复" else "完成",
        startIcon = if (task.done) OrbitIconName.undo else OrbitIconName.check,
        // 卡片行由 TaskRow 的 OrbitCardSegment 自绘 surface/描边，外层让出透明底，
        // 左右滑动时露出的动作面板才在卡片后面。
        rowBackground = if (edge != OrbitCardEdge.NONE) Color.Transparent else rowBackground,
        edge = edge,
    ) {
        TaskRow(
            task = task,
            repo = state.repo,
            onToggle = {
                if (selectionMode) onLongPress() else state.completeTaskWithUndo(task.id)
            },
            onOpen = onOpen,
            onLongPress = onLongPress,
            selectionMode = selectionMode,
            selected = selected,
            showProject = showProject,
            showDetail = showDetail,
            showTags = showTags,
            trailing = trailing,
            edge = edge,
            descriptionMarker = descriptionMarker,
            onToggleFavorite = if (selectionMode) null else ({ state.repo.toggleFavorite(task.id) }),
            onToggleMyDay = if (selectionMode) null else ({
                val today = todayLocal().epochDay()
                state.repo.setMyDay(task.id, task.myDayDate != today)
            }),
        )
    }
}
