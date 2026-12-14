package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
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
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.anim.folmeSpring
import top.yukonga.miuix.kmp.basic.Text

/**
 * 左滑 / 右滑任务行（对齐 Flutter `Slidable` 口径）：
 * - 右滑露出「完成 / 恢复」（主题蓝，等价勾选框）
 * - 左滑露出「删除」（红，入回收站可撤销）
 * 两个方向都需超过阈值才触发，未过阈值回弹；行本体保持点击/长按语义。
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
    content: @Composable () -> Unit,
) {
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val offset = remember { Animatable(0f) }
    val density = LocalDensity.current
    val actionWidthPx = with(density) { 96.dp.toPx() }
    val thresholdPx = with(density) { 56.dp.toPx() }
    var rawOffset by remember { mutableFloatStateOf(0f) }
    fun settle(target: Float) {
        rawOffset = 0f
        scope.launch { offset.animateTo(target, folmeSpring(damping = 0.9f, response = 0.35f)) }
    }
    val dragState = rememberDraggableState { delta ->
        val next = (rawOffset + delta).coerceIn(-actionWidthPx, actionWidthPx)
        rawOffset = next
        scope.launch { offset.snapTo(next) }
    }

    LaunchedEffect(Unit) { offset.snapTo(0f) }

    Box(modifier = modifier.fillMaxWidth()) {
        // 背景动作层：右滑完成（贴左）、左滑删除（贴右）。
        Row(modifier = Modifier.matchParentSize().clip(RoundedCornerShape(12.dp))) {
            if (offset.value > 0f) {
                Box(
                    modifier = Modifier
                        .fillMaxHeight()
                        .width(with(density) { (offset.value).coerceAtMost(actionWidthPx).toDp() })
                        .background(colors.accent),
                    contentAlignment = Alignment.Center,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(startIcon, colors.onAccent, size = 18.dp)
                        Text(startLabel, color = colors.onAccent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 4.dp))
                    }
                }
            }
            Box(Modifier.weight(1f))
            if (offset.value < 0f) {
                Box(
                    modifier = Modifier
                        .fillMaxHeight()
                        .width(with(density) { (-offset.value).coerceAtMost(actionWidthPx).toDp() })
                        .background(colors.destructive),
                    contentAlignment = Alignment.Center,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(endIcon, colors.onAccent, size = 18.dp)
                        Text(endLabel, color = colors.onAccent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 4.dp))
                    }
                }
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(rowBackground)
                .offset { IntOffset(offset.value.roundToInt(), 0) }
                .draggable(
                    orientation = Orientation.Horizontal,
                    state = dragState,
                    onDragStopped = {

                        val value = rawOffset
                        when {
                            value >= thresholdPx -> onComplete()
                            value <= -thresholdPx -> onDelete()
                        }
                        settle(0f)
                    },
                ),
        ) {
            content()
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
    trailing: (@Composable () -> Unit)? = null,
    onOpen: () -> Unit,
    onLongPress: () -> Unit,
) {
    SwipeTaskRow(
        onComplete = { state.completeTaskWithUndo(task.id) },
        onDelete = { state.deleteTaskWithUndo(task.id) },
        modifier = modifier,
        rowBackground = rowBackground,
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
        )
    }
}
