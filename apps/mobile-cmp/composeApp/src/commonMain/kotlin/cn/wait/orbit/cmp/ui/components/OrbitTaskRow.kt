package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.platform.orbitNavExpansionSupported
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitMyDayAmber
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitStarYellow
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.orbitTransition
import cn.wait.orbit.cmp.core.theme.orbitTween
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.formatReminderClock
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.LocalOrbitNavDepth
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.orbitExpansionSourceKey
import cn.wait.orbit.cmp.navigation.orbitNavKeyOf
import kotlinx.datetime.LocalDate
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.nav.transition.navTransitionSource
import kotlin.time.Clock

/**
 * 任务行（1:1 对齐 Flutter `TodoTaskTile` 2026-12 版）：
 *
 * - 卡片行：`edge` 非 NONE 时由 [OrbitCardSegment] 画 surface 卡面/描边/段间
 *   divider（外层列表负责按组切段）；NONE 时是卡外扁平行，仅画下沿 1px 分隔线；
 * - 左侧 22dp 方角勾选框（描边承载优先级）→ 12dp → 标题 16sp/500（单行省略，
 *   完成态划线置灰）+ 次行 Wrap（标签色点 ≤3 + 项目色名 + 被动元信息图标）；
 * - 右列：截止短标签（今天/明天/昨天/M月d日 + HH:mm，未来主题蓝、逾期红、完成灰）
 *   + 我的一天 / 收藏两枚 32dp 可写开关（未激活弱化灰、激活语义色）；
 * - 最小行高 48、水平 16 / 垂直 8 内边距。
 */
@OptIn(ExperimentalFoundationApi::class, ExperimentalLayoutApi::class)
@Composable
fun TaskRow(
    task: Task,
    repo: OrbitRepository,
    onToggle: () -> Unit,
    onOpen: () -> Unit,
    onLongPress: () -> Unit,
    modifier: Modifier = Modifier,
    selectionMode: Boolean = false,
    selected: Boolean = false,
    showProject: Boolean = true,
    showDetail: Boolean = true,
    showTags: Boolean = true,
    trailing: (@Composable () -> Unit)? = null,
    edge: OrbitCardEdge = OrbitCardEdge.NONE,
    descriptionMarker: Boolean = false,
    onToggleFavorite: (() -> Unit)? = null,
    onToggleMyDay: (() -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val todayDay = today.epochDay()
    val done = task.done
    val muted = colors.deactivatedText
    val overdue = !done && task.dueDate != null && task.dueDate < todayDay
    val project = repo.project(task.projectId)
    val labels = if (showDetail && showTags) repo.labelsOf(task) else emptyList()
    val dueText = dueShortText(task, today)
    val hasSubtitle = showDetail && (
        (showTags && labels.isNotEmpty()) ||
            (showProject && project != null && task.projectId != null)
        )
    val openSubtasks = task.subtasks.count { !it.done }
    val now = Clock.System.now().toEpochMilliseconds()
    val reminder = task.reminders.minWithOrNull(REMINDER_ORDER)
    val reminderFired = reminder != null && !reminder.notified && reminder.remindAt <= now
    val metaColor = if (done) muted else colors.secondaryText
    val relationCount = repo.relationCount(task.id)
    val showMeta = showDetail && (
        descriptionMarker || task.repeatMode > 0 || reminder != null ||
            (task.durationMinutes ?: 0) > 0 || task.percentDone in 1..99 || relationCount > 0
        )
    val togglesAvailable = !selectionMode && (onToggleFavorite != null || onToggleMyDay != null)
    val rowInteraction = remember { MutableInteractionSource() }
    // 卡片→详情展开转场（第四十轮；第四十二轮对齐 c001apk FeedExpansion）：仅在 NavDisplay 条目内
    // 且平台支持展开时绑定来源；目标键与 state.openTask 推入的栈深（当前深度 + 1）同口径，按值相等命中；
    // 补 sourceKey 让来源行被重组/重新放置时能接回已捕获锚点，容器色取行实际底色（卡片面或页底）。
    val navDepth = LocalOrbitNavDepth.current
    val expansionSupported = remember { orbitNavExpansionSupported() }
    val expandRoute = if (navDepth != null && expansionSupported) {
        orbitNavKeyOf(Screen.Detail(task.id), navDepth + 1)
    } else {
        null
    }
    val rowSurfaceColor = if (edge == OrbitCardEdge.NONE) colors.background else colors.surface
    // 完成反馈（第四十四轮 / 第四十五轮抽公共原语）：仅未完成→完成翻转时闪退一次。
    val completionFlash = rememberCompletionFlash(done)
    val baseModifier = modifier
        .fillMaxWidth()
        .then(
            if (expandRoute != null) {
                Modifier.navTransitionSource(
                    route = expandRoute,
                    cornerRadius = OrbitShapes.radiusMedium.dp,
                    containerColor = rowSurfaceColor,
                    sourceKey = orbitExpansionSourceKey(task.id),
                )
            } else {
                Modifier
            },
        )
        .then(
            if (edge == OrbitCardEdge.NONE) {
                // 卡外扁平行（搜索/分诊/日历等复用）：仅画下沿 1px 分隔线。
                Modifier.drawBehind {
                    val y = size.height - 0.5f
                    drawLine(colors.divider, Offset(0f, y), Offset(size.width, y), strokeWidth = 1.dp.toPx())
                }
            } else {
                Modifier
            },
        )

    OrbitCardSegment(edge = edge, modifier = baseModifier) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .drawBehind {
                    val progress = completionFlash.value
                    if (progress < 1f) {
                        drawRect(colors.accent.copy(alpha = CompletionFeedback.flashAlpha(progress)))
                    }
                }
                .orbitHoverFocusRing(rowInteraction, cornerRadius = OrbitDimens.cardGap)
                .orbitPressHighlight(rowInteraction)
                .orbitCombinedClickable(
                    onClick = if (selectionMode) onToggle else onOpen,
                    onLongClick = onLongPress,
                    interactionSource = rowInteraction,
                )
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitCheckbox(
                checked = if (selectionMode) selected else task.done,
                onClick = onToggle,
                priority = task.priority,
                enabled = true,
            )
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                OrbitStrikethroughText(
                    text = task.title,
                    done = done,
                    color = colors.titleText,
                    doneColor = muted,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (hasSubtitle || showMeta) {
                    FlowRow(
                        modifier = Modifier.padding(top = 2.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                        itemVerticalAlignment = Alignment.CenterVertically,
                    ) {
                        labels.take(3).forEach { label ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .drawBehind {
                                            drawCircle(
                                                color = if (done) muted else hexColor(label.hexColor),
                                            )
                                        },
                                )
                                Spacer(Modifier.width(2.dp))
                                Text(
                                    label.title,
                                    color = metaColor,
                                    fontSize = 12.sp,
                                    maxLines = 1,
                                )
                            }
                        }
                        if (labels.size > 3) {
                            Text("+${labels.size - 3}", color = metaColor, fontSize = 12.sp)
                        }
                        if (showProject && project != null && task.projectId != null) {
                            Text(
                                project.title,
                                color = when {
                                    done -> muted
                                    project.hexColor.isBlank() -> metaColor
                                    else -> hexColor(project.hexColor)
                                },
                                fontSize = 12.sp,
                                maxLines = 1,
                            )
                        }
                        if (showDetail) {
                            if (descriptionMarker) {
                                OrbitIcon(OrbitIconName.fileText, metaColor, size = 12.dp)
                            }
                            if (task.repeatMode > 0) {
                                OrbitIcon(
                                    OrbitIconName.repeat,
                                    if (done) muted else colors.iconText,
                                    size = 12.dp,
                                )
                            }
                            if (reminder != null) {
                                // 第六十轮：提醒颜色（普通/已触发/完成）接入过渡，减弱动效直落终态。
                                val reminderColor by animateColorAsState(
                                    targetValue = when {
                                        done -> muted
                                        reminderFired -> colors.destructive
                                        else -> colors.secondaryText
                                    },
                                    animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
                                    label = "task-row-reminder-color",
                                )
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    OrbitIcon(OrbitIconName.bell, reminderColor, size = 12.dp)
                                    Spacer(Modifier.width(2.dp))
                                    Text(
                                        formatReminderClock(reminder.remindAt),
                                        color = reminderColor,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                            val durationText = formatDurationMinutes(task.durationMinutes)
                            if (durationText != null) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    OrbitIcon(OrbitIconName.clock, metaColor, size = 12.dp)
                                    Spacer(Modifier.width(2.dp))
                                    Text(durationText, color = metaColor, fontSize = 12.sp)
                                }
                            }
                            if (task.percentDone in 1..99) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    OrbitIcon(OrbitIconName.squareCheck, metaColor, size = 12.dp)
                                    Spacer(Modifier.width(2.dp))
                                    Text("${task.percentDone}%", color = metaColor, fontSize = 12.sp)
                                }
                            }
                            if (relationCount > 0) {
                                OrbitIcon(OrbitIconName.link, metaColor, size = 12.dp)
                            }
                        }
                    }
                }
            }
            if (dueText != null || togglesAvailable) {
                Spacer(Modifier.width(8.dp))
                Column(
                    horizontalAlignment = Alignment.End,
                    verticalArrangement = Arrangement.Center,
                ) {
                    if (dueText != null) {
                        // 第六十轮：截止颜色（主题/逾期/完成灰）切换接入过渡，减弱动效直落终态。
                        val dueColor by animateColorAsState(
                            targetValue = when {
                                done -> muted
                                overdue -> colors.destructive
                                else -> colors.accent
                            },
                            animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
                            label = "task-row-due-color",
                        )
                        Text(
                            text = dueText,
                            color = dueColor,
                            fontSize = 12.sp,
                            maxLines = 1,
                        )
                    }
                    if (togglesAvailable) {
                        Row(
                            modifier = Modifier.padding(top = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (onToggleMyDay != null) {
                                val active = task.myDayDate == todayDay
                                RowStateToggle(
                                    icon = OrbitIconName.sun,
                                    active = active,
                                    activeColor = if (done) muted else OrbitMyDayAmber,
                                    inactiveColor = muted,
                                    description = if (active) "移出我的一天" else "加入我的一天",
                                    hapticOn = OrbitHapticAction.MY_DAY_ON,
                                    hapticOff = OrbitHapticAction.MY_DAY_OFF,
                                    onClick = onToggleMyDay,
                                )
                            }
                            if (onToggleFavorite != null) {
                                if (onToggleMyDay != null) Spacer(Modifier.width(4.dp))
                                val active = task.favorite
                                RowStateToggle(
                                    icon = OrbitIconName.star,
                                    active = active,
                                    activeColor = if (done) muted else OrbitStarYellow,
                                    inactiveColor = muted,
                                    description = if (active) "取消收藏" else "收藏",
                                    hapticOn = OrbitHapticAction.FAVORITE_ON,
                                    hapticOff = OrbitHapticAction.FAVORITE_OFF,
                                    onClick = onToggleFavorite,
                                )
                            }
                        }
                    }
                }
            }
            trailing?.invoke()
        }
    }
}

@Composable
private fun RowStateToggle(
    icon: OrbitIconName,
    active: Boolean,
    activeColor: Color,
    inactiveColor: Color,
    description: String,
    hapticOn: OrbitHapticAction,
    hapticOff: OrbitHapticAction,
    onClick: () -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val reduceMotion = LocalOrbitReduceMotion.current
    val scale = remember { Animatable(1f) }
    var wasActive by remember { mutableStateOf(active) }
    val bounceUp = orbitTween(OrbitMotion.fast, OrbitMotion.decelerate)
    val bounceDown = orbitTween(OrbitMotion.normal, OrbitMotion.bounce)
    val settle = orbitTween(OrbitMotion.fast)
    LaunchedEffect(active, reduceMotion) {
        if (wasActive != active) {
            wasActive = active
            if (reduceMotion) {
                scale.snapTo(1f)
            } else if (active) {
                scale.animateTo(targetValue = OrbitMotion.starBounceScale, animationSpec = bounceUp)
                scale.animateTo(targetValue = 1f, animationSpec = bounceDown)
            } else {
                scale.animateTo(1f, animationSpec = settle)
            }
        }
    }
    val tint by animateColorAsState(
        targetValue = if (active) activeColor else inactiveColor,
        animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
        label = "row-toggle-tint",
    )
    Box(
        modifier = Modifier
            .size(32.dp)
            .graphicsLayer {
                scaleX = scale.value
                scaleY = scale.value
            }
            .clip(CircleShape)
            .clickable(role = Role.Button) {
                performOrbitHaptic(haptics, if (active) hapticOff else hapticOn)
                onClick()
            }
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(icon, tint, size = 12.dp)
    }
}

/** 行内提醒选择序：未通知优先、同组按提醒时刻升序（第六十轮上收为顶层常量，避免逐行组装比较器）。 */
private val REMINDER_ORDER =
    compareBy<cn.wait.orbit.cmp.data.model.Reminder> { if (it.notified) 1 else 0 }
        .thenBy { it.remindAt }

/** 截止短标签（对齐 Flutter `formatDueShort`）：今天/明天/昨天/同年 M月D日，带时刻补 HH:mm。 */
internal fun dueShortText(task: Task, today: LocalDate): String? {
    val day = task.dueDate ?: return null
    val date = dateFromEpochDay(day)
    val diff = day - today.epochDay()
    val base = when (diff) {
        0 -> "今天"
        1 -> "明天"
        -1 -> "昨天"
        else -> if (date.year == today.year) {
            "${date.month.number}月${date.day}日"
        } else {
            "${date.year}年${date.month.number}月${date.day}日"
        }
    }
    return if (task.dueTime != null && task.dueTime != 0) "$base ${formatClock(task.dueTime)}" else base
}

private fun formatClock(minutes: Int): String =
    "${(minutes / 60).toString().padStart(2, '0')}:${(minutes % 60).toString().padStart(2, '0')}"

private fun formatDurationMinutes(minutes: Int?): String? {
    if (minutes == null || minutes <= 0) return null
    if (minutes < 60) return "${minutes}m"
    val h = minutes / 60
    val rest = minutes % 60
    return if (rest == 0) "${h}h" else "${h}h${rest}m"
}
