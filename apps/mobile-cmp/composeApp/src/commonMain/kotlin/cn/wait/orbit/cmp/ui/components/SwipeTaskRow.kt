package cn.wait.orbit.cmp.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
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
import androidx.compose.runtime.mutableStateOf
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
import top.yukonga.miuix.kmp.basic.Text

/**
 * 左滑 / 右滑任务行（对齐 Flutter 侧滑动作）：
 * - 左滑露出「完成 / 删除」（红/蓝）
 * - 右滑露出「延期」（琥珀，顺延到明天）
 * 滑动超过阈值松手即触发；未过阈值回弹。行本体保持点击/长按语义。
 */
@Composable
fun SwipeTaskRow(
    onComplete: () -> Unit,
    onDelete: () -> Unit,
    onPostpone: () -> Unit,
    modifier: Modifier = Modifier,
    rowBackground: Color = OrbitTheme.colors.background,
    content: @Composable () -> Unit,
) {
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val offset = remember { Animatable(0f) }
    val density = LocalDensity.current
    val actionWidthPx = with(density) { 152.dp.toPx() }
    val thresholdPx = with(density) { 64.dp.toPx() }
    var dragging by remember { mutableStateOf(false) }
    var rawOffset by remember { mutableFloatStateOf(0f) }
    val dragState = rememberDraggableState { delta ->
        val next = (rawOffset + delta).coerceIn(-actionWidthPx, actionWidthPx)
        rawOffset = next
        scope.launch { offset.snapTo(next) }
    }

    LaunchedEffect(Unit) { offset.snapTo(0f) }

    Box(modifier = modifier.fillMaxWidth()) {
        // 背景动作层：左滑显示完成/删除（贴右），右滑显示延期（贴左）
        Row(modifier = Modifier.matchParentSize().clip(RoundedCornerShape(12.dp))) {
            if (offset.value > 0f) {
                Box(
                    modifier = Modifier
                        .fillMaxHeight()
                        .width(with(density) { (offset.value).coerceAtMost(actionWidthPx).toDp() })
                        .background(colors.warning.copy(alpha = 0.14f))
                        .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(OrbitIconName.calendar, colors.warning, size = 16.dp)
                        Text("明天", color = colors.warning, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 4.dp))
                    }
                }
            }
            Box(Modifier.weight(1f))
            if (offset.value < 0f) {
                Row(
                    modifier = Modifier
                        .fillMaxHeight()
                        .width(with(density) { (-offset.value).coerceAtMost(actionWidthPx).toDp() }),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier.weight(1f).fillMaxHeight().background(colors.accent.copy(alpha = 0.12f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        OrbitIcon(OrbitIconName.check, colors.accent, size = 18.dp)
                    }
                    Box(
                        modifier = Modifier.weight(1f).fillMaxHeight().background(colors.destructive.copy(alpha = 0.12f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        OrbitIcon(OrbitIconName.trash2, colors.destructive, size = 18.dp)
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
                        dragging = false
                        val value = rawOffset
                        rawOffset = 0f
                        when {
                            value < 0 -> onComplete()
                            value >= thresholdPx -> onPostpone()
                        }
                        offset.animateTo(0f, tween(160))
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
    selectionMode: Boolean = false,
    selected: Boolean = false,
    trailing: (@Composable () -> Unit)? = null,
    onOpen: () -> Unit,
    onLongPress: () -> Unit,
) {
    val today = cn.wait.orbit.cmp.core.time.todayLocal().toEpochDays().toInt()
    SwipeTaskRow(
        onComplete = { state.completeTaskWithUndo(task.id) },
        onDelete = { state.deleteTaskWithUndo(task.id) },
        onPostpone = {
            state.undoable("已顺延到明天") {
                state.repo.setDue(task.id, today + 1, task.dueTime)
            }
        },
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
            trailing = trailing,
        )
    }
}
