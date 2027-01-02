package cn.wait.orbit.cmp.ui.screens

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitStarYellow
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTransition
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.EisenhowerQuadrant
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.nextWindowLimit
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitStrikethroughText
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.orbitCombinedClickable
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitItemMotion
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.rememberCompletionFlash
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.dueShortText
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import kotlinx.datetime.LocalDate
import top.yukonga.miuix.kmp.basic.Text
import kotlin.time.Clock
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 每象限最多渲染条数（对齐 Flutter 窗口化口径 `kBoardPageLimit`）。 */
private const val MATRIX_QUADRANT_LIMIT = 60

/**
 * 四象限（对齐 Flutter `matrix_screen.dart` + `matrix_view.dart` 2026-12 版）：
 *
 * - 整幅 2×2 恒在同屏、四格等分剩余高度，**不做整页滚动**；每格任务列格内自滚；
 * - 轴口径：重要 = 优先级 ≥ 高(3)，紧急 = 截止 ≤ 今天（含逾期）；已完成不入桶；
 * - 象限卡：16dp 着色圆底白罗马数字徽标 + 行动短语 13/600 同色 + 计数 12/600
 *   （空态灰）+ 1px 分隔线 + 空象限居中「没有任务」；
 * - 行：22 方角勾选（优先级着描边）+ 标题 13/500 单行 + 次行（截止短标 11
 *   蓝/红 + 提醒铃铛 11 + 进度 11）+ 星标 32dp 热区；点行进详情、长按弹操作、
 *   勾选完成、星标收藏。
 */
@Composable
fun MatrixScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val todayDay = todayLocal().epochDay()
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "四象限")
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        EisenhowerMatrixBoard(
            state = state,
            buckets = state.repo.eisenhowerBuckets(todayDay),
            onOpen = { state.openTask(it) },
            onLongPress = { showTaskActions(state, overlay, it) },
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        )
        }
    }
}

/**
 * 艾森豪威尔 2×2 板面（独立四象限页与任务列表「矩阵」视图档共用）：
 * 四格等分可用高度、格内自滚、每象限上限 [MATRIX_QUADRANT_LIMIT] 条。
 */
@Composable
fun EisenhowerMatrixBoard(
    state: OrbitAppState,
    buckets: Map<EisenhowerQuadrant, List<Task>>,
    modifier: Modifier = Modifier,
    onOpen: (Long) -> Unit = { state.openTask(it) },
    onLongPress: (Long) -> Unit = {},
    selectionMode: Boolean = false,
    selectedIds: Set<Long> = emptySet(),
    onToggleSelect: (Long) -> Unit = {},
) {
    val today = todayLocal()
    val todayDay = today.epochDay()
    val totals = buckets.mapValues { it.value.size }
    val limits = remember { mutableStateMapOf<EisenhowerQuadrant, Int>() }
    val now = Clock.System.now().toEpochMilliseconds()
    Column(
        modifier = modifier.padding(
            start = 12.dp,
            end = 12.dp,
            top = 8.dp,
            bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
        ),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        for (row in EisenhowerQuadrant.entries.chunked(2)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                row.forEach { quadrant ->
                    val total = totals[quadrant] ?: 0
                    val limit = limits[quadrant] ?: MATRIX_QUADRANT_LIMIT
                    QuadrantCell(
                        state = state,
                        quadrant = quadrant,
                        tasks = buckets[quadrant].orEmpty().take(limit),
                        total = total,
                        today = today,
                        todayDay = todayDay,
                        now = now,
                        onOpen = onOpen,
                        onLongPress = onLongPress,
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        onToggleSelect = onToggleSelect,
                        onLoadMore = {
                            limits[quadrant] = nextWindowLimit(limit, total, MATRIX_QUADRANT_LIMIT)
                        },
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxSize(),
                    )
                }
            }
        }
    }
}

@Composable
private fun QuadrantCell(
    state: OrbitAppState,
    quadrant: EisenhowerQuadrant,
    tasks: List<Task>,
    total: Int,
    today: LocalDate,
    todayDay: Int,
    now: Long,
    onOpen: (Long) -> Unit,
    onLongPress: (Long) -> Unit,
    selectionMode: Boolean,
    selectedIds: Set<Long>,
    onToggleSelect: (Long) -> Unit,
    onLoadMore: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val accent = hexColor(quadrant.accentHex)
    Column(
        modifier = modifier
            .clip(OrbitShapes.medium)
            .background(colors.surface)
            .border(1.dp, colors.outline, OrbitShapes.medium),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(16.dp)
                    .clip(CircleShape)
                    .background(accent),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    romanNumeral(quadrant),
                    color = colors.onAccent,
                    fontSize = 9.sp,
                    lineHeight = 9.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
            Spacer(Modifier.width(6.dp))
            Text(
                quadrant.label,
                color = accent,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(4.dp))
            Text(
                total.toString(),
                color = if (total == 0) colors.secondaryText else accent,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
        OrbitDivider()
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        ) {
            if (tasks.isEmpty()) {
                OrbitEmptyState(
                    icon = OrbitIconName.layoutGrid,
                    title = "没有任务",
                    compact = true,
                    modifier = Modifier.align(Alignment.Center),
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(vertical = 2.dp),
                ) {
                    items(tasks, key = { it.id }, contentType = { "matrix-row" }) { task ->
                        QuadrantRow(
                            state = state,
                            task = task,
                            modifier = orbitItemMotion(),
                            today = today,
                            todayDay = todayDay,
                            now = now,
                            selecting = selectionMode,
                            selected = selectionMode && task.id in selectedIds,
                            onOpen = onOpen,
                            onLongPress = onLongPress,
                            onToggleSelect = onToggleSelect,
                        )
                    }
                    if (total > tasks.size) {
                        item {
                            val interaction = remember { MutableInteractionSource() }
                            Text(
                                "还有 ${total - tasks.size} 条 · 加载更多",
                                color = colors.accent,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .orbitPressHighlight(interaction, OrbitShapes.small)
                                    .orbitHoverFocusRing(interaction, OrbitShapes.small)
                                    .orbitClickable(onClick = onLoadMore, interactionSource = interaction)
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 象限格内紧凑任务行（对齐 Flutter `_QuadrantRow`）：勾选 + 标题/次行 + 星标。 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun QuadrantRow(
    state: OrbitAppState,
    task: Task,
    modifier: Modifier = Modifier,
    today: LocalDate,
    todayDay: Int,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    onOpen: (Long) -> Unit,
    onLongPress: (Long) -> Unit,
    onToggleSelect: (Long) -> Unit,
) {
    val colors = OrbitTheme.colors
    val haptics = LocalHapticFeedback.current
    val interaction = remember { MutableInteractionSource() }
    val completionFlash = rememberCompletionFlash(task.done)
    val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
    val dueLabel = dueShortText(task, today)
    val reminder: Reminder? = task.reminders.minWithOrNull(
        compareBy<Reminder> { if (it.notified) 1 else 0 }.thenBy { it.remindAt },
    )
    val reminderFired = reminder != null && !reminder.notified && reminder.remindAt <= now
    val pct = task.percentDone
    val showMeta = dueLabel != null || reminder != null || pct in 1..99
    val muted = colors.deactivatedText
    // 第五十二轮：截止色/星标色随改期、完成或收藏切换平滑过渡（减弱动效由 orbitTransition 直落终态）。
    val colorSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard)
    val dueColor by animateColorAsState(
        targetValue = if (overdue) OrbitOverdueRed else colors.accent,
        animationSpec = colorSpec,
        label = "matrix-due-color",
    )
    val favorite = task.favorite
    val starColor by animateColorAsState(
        targetValue = if (favorite) (if (task.done) muted else OrbitStarYellow) else muted,
        animationSpec = colorSpec,
        label = "matrix-star-color",
    )
    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(if (selecting && selected) Modifier.background(colors.accent.copy(alpha = 0.10f)) else Modifier)
            .drawBehind {
                val progress = completionFlash.value
                if (progress < 1f) drawRect(colors.accent.copy(alpha = CompletionFeedback.flashAlpha(progress)))
            }
            .orbitPressHighlight(interaction)
            .orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)
            .orbitCombinedClickable(
                onClick = { if (selecting) onToggleSelect(task.id) else onOpen(task.id) },
                onLongClick = { if (selecting) onToggleSelect(task.id) else onLongPress(task.id) },
                interactionSource = interaction,
            )
            .semantics {
                contentDescription =
                    when {
                        selecting && selected -> "已选择任务 ${task.title}"
                        selecting -> "选择任务 ${task.title}"
                        else -> "任务 ${task.title}"
                    }
            }
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.Top,
    ) {
        OrbitCheckbox(
            checked = if (selecting) selected else task.done,
            onClick = { if (selecting) onToggleSelect(task.id) else state.completeTaskWithUndo(task.id) },
            priority = task.priority,
            compact = true,
        )
        Spacer(Modifier.width(8.dp))
        Column(
            modifier = Modifier
                .weight(1f)
                .padding(top = 0.dp),
        ) {
            OrbitStrikethroughText(
                text = task.title,
                done = task.done,
                color = colors.titleText,
                doneColor = colors.secondaryText,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (showMeta) {
                Row(
                    modifier = Modifier.padding(top = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (dueLabel != null) {
                        Text(
                            dueLabel,
                            color = dueColor,
                            fontSize = 11.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            // 半屏宽格：截止文案先让位收缩，进度百分比不换行。
                            modifier = Modifier.weight(1f, fill = false),
                        )
                    }
                    if (reminder != null) {
                        if (dueLabel != null) Spacer(Modifier.width(4.dp))
                        OrbitIcon(
                            OrbitIconName.bell,
                            if (reminderFired) OrbitOverdueRed else colors.secondaryText,
                            size = 11.dp,
                        )
                    }
                    if (pct in 1..99) {
                        if (dueLabel != null || reminder != null) Spacer(Modifier.width(4.dp))
                        Text("$pct%", color = colors.secondaryText, fontSize = 11.sp, maxLines = 1, softWrap = false)
                    }
                }
            }
        }
        // 星标行内开关（32dp 热区；对齐 Flutter `_QuadrantRow` onToggleFavorite）
        val starInteraction = remember { MutableInteractionSource() }
        Box(
            modifier = Modifier
                .size(32.dp)
                .clip(CircleShape)
                .orbitPressHighlight(starInteraction, CircleShape)
                .orbitHoverFocusRing(starInteraction, cornerRadius = 16.dp)
                .orbitClickable(
                    role = Role.Button,
                    interactionSource = starInteraction,
                    onClick = {
                        performOrbitHaptic(haptics, if (favorite) OrbitHapticAction.FAVORITE_OFF else OrbitHapticAction.FAVORITE_ON)
                        state.undoable(if (favorite) "已取消收藏" else "已收藏") {
                            state.repo.toggleFavorite(task.id)
                        }
                    },
                )
                .semantics { contentDescription = if (favorite) "取消收藏" else "收藏" },
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(
                OrbitIconName.star,
                starColor,
                size = 12.dp,
            )
        }
    }
}

private fun romanNumeral(quadrant: EisenhowerQuadrant): String = when (quadrant) {
    EisenhowerQuadrant.URGENT_IMPORTANT -> "Ⅰ"
    EisenhowerQuadrant.IMPORTANT_NOT_URGENT -> "Ⅱ"
    EisenhowerQuadrant.URGENT_NOT_IMPORTANT -> "Ⅲ"
    EisenhowerQuadrant.NEITHER -> "Ⅳ"
}
