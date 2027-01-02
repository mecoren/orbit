package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.roundToInt
import cn.wait.orbit.cmp.core.theme.OrbitMyDayAmber
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitStarYellow
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.formatReminderClock
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.BOARD_WINDOW_PAGE
import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.TASK_WINDOW_PAGE
import cn.wait.orbit.cmp.data.TableSortColumn
import cn.wait.orbit.cmp.data.TableSortState
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.nextTableSort
import cn.wait.orbit.cmp.data.nextWindowLimit
import cn.wait.orbit.cmp.data.parseTableSort
import cn.wait.orbit.cmp.data.sortTableTasks
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitStrikethroughText
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.orbitCombinedClickable
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitItemMotion
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.rememberCompletionFlash
import cn.wait.orbit.cmp.ui.components.dueShortText
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import kotlinx.datetime.LocalDate
import top.yukonga.miuix.kmp.basic.Text
import kotlin.time.Clock

/** 看板分组档（对齐 Flutter `KanbanGroupBy` 五档，枚举序即菜单序）。 */
enum class BoardGroupBy(val label: String) {
    PROJECT("按项目"),
    STATUS("按状态"),
    PRIORITY("按优先级"),
    LABEL("按标签"),
    DUE("按截止日期"),
}

private const val BOARD_COLUMN_WIDTH = 264
private const val BOARD_PAGE_LIMIT = 60

/** 看板跨列拖拽的纯语义结果（不直接依赖 UI/仓库，便于单测五档映射）。 */
internal sealed interface BoardDropAction {
    data class SetProject(val projectId: Long?) : BoardDropAction
    data class SetStatus(val status: TaskStatus) : BoardDropAction
    data class SetPriority(val priority: Int) : BoardDropAction
    data class SetLabels(val labelIds: List<Long>) : BoardDropAction
    data class SetDue(val dueDate: Int?, val dueTime: Int?) : BoardDropAction
}

/**
 * 看板跨列落点解析（对齐 Tauri `moveAcross`）：
 * 项目→projectId；状态→status；优先级→priority；标签→换主标签（保留其余标签）；
 * 截止→桶代表日 18:00（逾期昨天 / 今天 / 本周今天+3 / 以后今天+14 / 无截止清除）。
 * 同列或归属无变化返回 null（不写库）。
 */
internal fun resolveBoardDrop(
    groupBy: BoardGroupBy,
    task: Task,
    fromKey: String,
    toKey: String,
    todayDay: Int,
): BoardDropAction? {
    if (fromKey == toKey) return null
    return when (groupBy) {
        BoardGroupBy.PROJECT -> {
            val target = if (toKey == "none") null else toKey.removePrefix("p").toLongOrNull() ?: return null
            if (target == task.projectId) null else BoardDropAction.SetProject(target)
        }
        BoardGroupBy.STATUS -> {
            val target = TaskStatus.entries.firstOrNull { it.name == toKey } ?: return null
            if (target == task.status) null else BoardDropAction.SetStatus(target)
        }
        BoardGroupBy.PRIORITY -> {
            val level = toKey.removePrefix("pri:").toIntOrNull()?.coerceIn(0, 5) ?: return null
            if (level == task.priority) null else BoardDropAction.SetPriority(level)
        }
        BoardGroupBy.LABEL -> {
            val primary = task.labelIds.minOrNull()
            val target = if (toKey == "lbl:none") null else toKey.removePrefix("lbl:").toLongOrNull() ?: return null
            if (target == primary) return null
            val remaining = task.labelIds.filter { it != primary }
            val next = when {
                target == null -> remaining
                target in remaining -> remaining
                else -> remaining + target
            }
            if (next == task.labelIds) null else BoardDropAction.SetLabels(next)
        }
        BoardGroupBy.DUE -> {
            val (day, time) = when (toKey) {
                "due:overdue" -> (todayDay - 1) to 18 * 60
                "due:today" -> todayDay to 18 * 60
                "due:week" -> (todayDay + 3) to 18 * 60
                "due:later" -> (todayDay + 14) to 18 * 60
                "due:none" -> null to null
                else -> return null
            }
            if (day == task.dueDate) null else BoardDropAction.SetDue(day, time)
        }
    }
}

/** 应用一次跨列拖拽：整体快照撤销 + 轻提示（与批量/删除同一撤销语义）。 */
internal fun applyBoardDrop(state: OrbitAppState, taskId: Long, action: BoardDropAction) {
    val message = when (action) {
        is BoardDropAction.SetProject -> "已移动到新项目"
        is BoardDropAction.SetStatus -> "已更新状态"
        is BoardDropAction.SetPriority -> "已更新优先级"
        is BoardDropAction.SetLabels -> "已更换主标签"
        is BoardDropAction.SetDue -> if (action.dueDate == null) "已清除截止日期" else "已更新截止日期"
    }
    state.undoable(message) {
        when (action) {
            is BoardDropAction.SetProject -> state.repo.setProject(taskId, action.projectId)
            is BoardDropAction.SetStatus -> state.repo.setStatus(taskId, action.status)
            is BoardDropAction.SetPriority -> state.repo.setPriority(taskId, action.priority)
            is BoardDropAction.SetLabels -> state.repo.updateTask(taskId, "更换主标签") {
                it.copy(labelIds = action.labelIds)
            }
            is BoardDropAction.SetDue -> state.repo.setDue(taskId, action.dueDate, action.dueTime)
        }
    }
}

internal data class BoardColumn(
    val key: String,
    val label: String,
    val colorHex: String,
    val tasks: List<Task>,
)

internal fun boardColumns(
    tasks: List<Task>,
    groupBy: BoardGroupBy,
    state: OrbitAppState,
): List<BoardColumn> = when (groupBy) {
    BoardGroupBy.STATUS -> {
        val byStatus = tasks.groupByTo(HashMap(), { it.status })
        TaskStatus.entries.map { status ->
            BoardColumn(
                key = status.name,
                label = statusLabel(status),
                colorHex = when (status) {
                    TaskStatus.PENDING -> "#6B7280"
                    TaskStatus.DOING -> "#3B82F6"
                    TaskStatus.DONE -> "#22C55E"
                },
                tasks = byStatus[status].orEmpty(),
            )
        }
    }
    BoardGroupBy.PRIORITY -> {
        val byPriority = tasks.groupByTo(HashMap(), { it.priority })
        (5 downTo 0).map { level ->
            BoardColumn(
                key = "pri:$level",
                label = Priority.label(level),
                colorHex = Priority.color(level),
                tasks = byPriority[level].orEmpty(),
            )
        }
    }
    BoardGroupBy.LABEL -> {
        val seen = LinkedHashMap<Long, Label>()
        val byPrimary = HashMap<Long, MutableList<Task>>()
        val unlabeled = ArrayList<Task>()
        tasks.forEach { task ->
            val labels = state.repo.labelsOf(task)
            labels.forEach { label -> seen.putIfAbsent(label.id, label) }
            // 最小 label id 单归属；已删标签不算（对齐 Flutter labelsByTask 投影）。
            val primary = labels.minOfOrNull { it.id }
            if (primary == null) unlabeled += task else byPrimary.getOrPut(primary) { ArrayList() } += task
        }
        val ordered = seen.values.sortedBy { it.title }
        ordered.map { label ->
            BoardColumn(
                key = "lbl:${label.id}",
                label = label.title,
                colorHex = label.hexColor,
                tasks = byPrimary[label.id].orEmpty(),
            )
        } + BoardColumn(
            key = "lbl:none",
            label = "未贴标签",
            colorHex = "#6B7280",
            tasks = unlabeled,
        )
    }
    BoardGroupBy.DUE -> {
        val today = todayLocal().epochDay()
        val overdue = ArrayList<Task>()
        val dueToday = ArrayList<Task>()
        val dueWeek = ArrayList<Task>()
        val later = ArrayList<Task>()
        val none = ArrayList<Task>()
        tasks.forEach { task ->
            val due = task.dueDate
            when {
                due == null -> none += task
                due < today -> overdue += task
                due == today -> dueToday += task
                due <= today + 6 -> dueWeek += task
                else -> later += task
            }
        }
        listOf(
            BoardColumn("due:overdue", "逾期", Priority.color(4), overdue),
            BoardColumn("due:today", "今天", Priority.color(2), dueToday),
            BoardColumn("due:week", "本周", Priority.color(3), dueWeek),
            BoardColumn("due:later", "以后", Priority.color(1), later),
            BoardColumn("due:none", "无截止日期", Priority.color(0), none),
        )
    }
    BoardGroupBy.PROJECT -> {
        val byProject = HashMap<Long?, MutableList<Task>>()
        tasks.forEach { task -> byProject.getOrPut(task.projectId) { ArrayList() } += task }
        // 默认视图只含活跃项目（归档项目任务已被 activeTasks 排除）；主动进入归档项目
        // 视图时把被任务引用的归档项目补进列，避免整列消失（对齐 core project_id 放行语义）。
        val known = LinkedHashMap<Long, cn.wait.orbit.cmp.data.model.Project>()
        state.repo.activeProjects.forEach { known[it.id] = it }
        byProject.keys.filterNotNull().forEach { pid ->
            if (pid !in known) state.repo.project(pid)?.let { known[pid] = it }
        }
        val groups = known.values.mapNotNull { project ->
            val list = byProject[project.id] ?: return@mapNotNull null
            BoardColumn("p${project.id}", project.title, project.hexColor, list)
        }
        val ungrouped = byProject[null].orEmpty()
        if (ungrouped.isEmpty()) groups else groups + BoardColumn("none", "未分组", "#6B7280", ungrouped)
    }
}

/** 行内提醒徽标（对齐 Flutter `displayReminder`）：未来最近一条，否则最早一条。 */
private fun displayReminder(task: Task, now: Long): Pair<String, Boolean>? {
    val sorted = task.reminders.sortedBy(Reminder::remindAt)
    if (sorted.isEmpty()) return null
    val pick = sorted.firstOrNull { it.remindAt > now } ?: sorted.first()
    return formatReminderClock(pick.remindAt) to (!task.done && pick.remindAt <= now)
}

private fun formatDurationMinutes(minutes: Int?): String? {
    if (minutes == null || minutes <= 0) return null
    if (minutes < 60) return "${minutes}m"
    val h = minutes / 60
    val rest = minutes % 60
    return if (rest == 0) "${h}h" else "${h}h${rest}m"
}

/**
 * 看板（对齐 Flutter `kanban_view.dart` 2026-12 版）：
 * 横向分列滚动、列宽固定 264、每列独立惰性滚动、每列最多 60 条 + 溢出提示；
 * 卡片 = 勾选（优先级描边）/标题 14 两行/星标 + 脚注（日期/提醒铃铛+时刻/进度/
 * 标签色点）+ 按需项目名；多选态勾选位换选集指示。
 */
@Composable
fun TaskBoardView(
    state: OrbitAppState,
    tasks: List<Task>,
    groupBy: BoardGroupBy,
    onOpen: (Long) -> Unit,
    modifier: Modifier = Modifier,
    selectionMode: Boolean = false,
    selectedIds: Set<Long> = emptySet(),
    onToggleSelect: (Long) -> Unit = {},
    onLongPress: (Long) -> Unit = {},
    showProjectTitle: Boolean = true,
) {
    val colors = OrbitTheme.colors
    val columns = remember(tasks, groupBy, state.repo.projectsRevision, state.repo.labelsRevision) {
        boardColumns(tasks, groupBy, state)
    }
    val today = todayLocal()
    val todayDay = today.epochDay()
    val now = Clock.System.now().toEpochMilliseconds()
    val columnLimits = remember { mutableStateMapOf<String, Int>() }
    val haptics = LocalHapticFeedback.current
    val density = LocalDensity.current
    var dragTask by remember { mutableStateOf<Task?>(null) }
    var dragSourceKey by remember { mutableStateOf<String?>(null) }
    var dragPosition by remember { mutableStateOf(Offset.Zero) }
    var hoverKey by remember { mutableStateOf<String?>(null) }
    var boardOrigin by remember { mutableStateOf(Offset.Zero) }
    val columnBounds = remember { mutableStateMapOf<String, Rect>() }
    LaunchedEffect(columns.map { it.key }) { columnBounds.clear() }
    Box(
        modifier = modifier
            .fillMaxSize()
            .onGloballyPositioned { boardOrigin = it.positionInRoot() },
    ) {
    Row(
        modifier = Modifier
            .fillMaxSize()
            .horizontalScroll(rememberScrollState())
            .padding(
                start = 12.dp,
                end = 12.dp,
                top = 8.dp,
                bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
            ),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        columns.forEach { column ->
            val limit = columnLimits[column.key] ?: BOARD_PAGE_LIMIT
            val visible = column.tasks.take(limit)
            val total = column.tasks.size
            Column(
                modifier = Modifier
                    .width(BOARD_COLUMN_WIDTH.dp)
                    .fillMaxSize()
                    .onGloballyPositioned { columnBounds[column.key] = it.boundsInRoot() }
                    .border(
                        width = 1.dp,
                        color = if (hoverKey == column.key) colors.accent else Color.Transparent,
                        shape = RoundedCornerShape(14.dp),
                    ),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(hexColor(column.colorHex)),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        column.label,
                        color = colors.titleText,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Text(total.toString(), color = colors.secondaryText, fontSize = 12.sp)
                }
                if (visible.isEmpty()) {
                    OrbitEmptyState(
                        icon = OrbitIconName.listTodo,
                        title = "暂无任务",
                        hint = "拖拽任务到这一列",
                        compact = true,
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(visible, key = { it.id }, contentType = { "board-card" }) { task ->
                            BoardCard(
                                state = state,
                                task = task,
                                modifier = orbitItemMotion(),
                                today = today,
                                now = now,
                                selecting = selectionMode,
                                selected = selectionMode && task.id in selectedIds,
                                showProjectTitle = showProjectTitle,
                                onOpen = { if (selectionMode) onToggleSelect(task.id) else onOpen(task.id) },
                                onToggleDone = {
                                    if (selectionMode) onToggleSelect(task.id) else state.completeTaskWithUndo(task.id)
                                },
                                onLongPress = { onLongPress(task.id) },
                                onDragStart = { global ->
                                    dragTask = task
                                    dragSourceKey = column.key
                                    dragPosition = global
                                    hoverKey = column.key
                                    performOrbitHaptic(haptics, OrbitHapticAction.DRAG_START)
                                },
                                onDragMove = { global ->
                                    dragPosition = global
                                    hoverKey = columnBounds.entries.firstOrNull { it.value.contains(global) }?.key
                                },
                                onDragEnd = {
                                    val target = hoverKey
                                    val source = dragSourceKey
                                    val dragging = dragTask
                                    dragTask = null
                                    dragSourceKey = null
                                    hoverKey = null
                                    if (dragging != null && source != null && target != null) {
                                        resolveBoardDrop(groupBy, dragging, source, target, todayDay)?.let { action ->
                                            applyBoardDrop(state, dragging.id, action)
                                            performOrbitHaptic(haptics, OrbitHapticAction.DRAG_DROP)
                                        }
                                    }
                                },
                            )
                        }
                        if (total > visible.size) {
                            item(key = "more") {
                                val interaction = remember { MutableInteractionSource() }
                                Text(
                                    "还有 ${total - visible.size} 条 · 加载更多",
                                    color = colors.accent,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .orbitPressHighlight(interaction, OrbitShapes.small)
                                        .orbitHoverFocusRing(interaction, OrbitShapes.small)
                                        .orbitClickable(
                                            onClick = {
                                                columnLimits[column.key] = nextWindowLimit(limit, total, BOARD_WINDOW_PAGE)
                                            },
                                            interactionSource = interaction,
                                        ).padding(top = 6.dp, bottom = 10.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
    val dragging = dragTask
    if (dragging != null) {
        val widthPx = with(density) { BOARD_COLUMN_WIDTH.dp.toPx() }
        val x = dragPosition.x - boardOrigin.x - widthPx / 2f
        val y = dragPosition.y - boardOrigin.y - with(density) { 28.dp.toPx() }
        Column(
            modifier = Modifier
                .offset { IntOffset(x.roundToInt(), y.roundToInt()) }
                .width(BOARD_COLUMN_WIDTH.dp)
                .zIndex(12f)
                .graphicsLayer {
                    scaleX = OrbitMotion.dragLiftScale
                    scaleY = OrbitMotion.dragLiftScale
                    shadowElevation = 12.dp.toPx()
                    shape = OrbitShapes.medium
                    clip = true
                }
                .clip(OrbitShapes.medium)
                .background(colors.surfaceElevated)
                .border(1.5.dp, colors.accent, OrbitShapes.medium)
                .padding(12.dp)
                .semantics { contentDescription = "拖拽中的任务 ${dragging.title}" },
        ) {
            Text(
                dragging.title,
                color = colors.bodyText,
                fontSize = 14.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(6.dp))
            val targetLabel = columns.firstOrNull { it.key == hoverKey }?.label
            Text(
                if (targetLabel != null) "松手移到「$targetLabel」" else "拖到其他列改归属",
                color = colors.accent,
                fontSize = 11.sp,
            )
        }
    }
    }
}

@Composable
@OptIn(ExperimentalFoundationApi::class)
private fun BoardCard(
    state: OrbitAppState,
    task: Task,
    modifier: Modifier = Modifier,
    today: LocalDate,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    showProjectTitle: Boolean,
    onOpen: () -> Unit,
    onToggleDone: () -> Unit,
    onLongPress: () -> Unit,
    onDragStart: (Offset) -> Unit,
    onDragMove: (Offset) -> Unit,
    onDragEnd: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val completionFlash = rememberCompletionFlash(task.done)
    var handleCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val todayDay = today.epochDay()
    val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
    val dueLabel = dueShortText(task, today)
    val reminder = displayReminder(task, now)
    val pct = task.percentDone
    val dots = state.repo.labelsOf(task).take(4)
    val project = state.repo.project(task.projectId)
    val shape = OrbitShapes.medium
    Box(modifier = modifier.fillMaxWidth()) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.surface)
            .border(1.dp, if (selected) colors.accent else colors.outline, shape)
            .drawBehind {
                val progress = completionFlash.value
                if (progress < 1f) drawRect(colors.accent.copy(alpha = CompletionFeedback.flashAlpha(progress)))
            }
            .orbitPressHighlight(interaction, shape)
            .orbitHoverFocusRing(interaction, shape)
            .orbitCombinedClickable(onClick = onOpen, onLongClick = onLongPress, interactionSource = interaction)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            if (selecting) {
                Box(
                    modifier = Modifier.size(44.dp, 22.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    OrbitIcon(
                        if (selected) OrbitIconName.checkCircle2 else OrbitIconName.circle,
                        if (selected) colors.accent else colors.secondaryText,
                        size = 20.dp,
                    )
                }
            } else {
                OrbitCheckbox(
                    checked = task.done,
                    onClick = onToggleDone,
                    priority = task.priority,
                    compact = true,
                )
            }
            Spacer(Modifier.width(8.dp))
            OrbitStrikethroughText(
                text = task.title,
                done = task.done,
                color = colors.bodyText,
                doneColor = colors.secondaryText,
                fontSize = 14.sp,
                lineHeight = 18.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (task.favorite) {
                Spacer(Modifier.width(4.dp))
                OrbitIcon(OrbitIconName.star, OrbitStarYellow, size = 14.dp)
            }
            if (!selecting) {
                // 为右上角拖拽把手留位，避免与收藏星标重叠。
                Spacer(Modifier.width(28.dp))
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (dueLabel != null) {
                OrbitIcon(
                    OrbitIconName.calendar,
                    if (overdue) OrbitOverdueRed else colors.secondaryText,
                    size = 12.dp,
                )
                Spacer(Modifier.width(2.dp))
                Text(dueLabel, color = if (overdue) OrbitOverdueRed else colors.secondaryText, fontSize = 11.sp, maxLines = 1)
                Spacer(Modifier.width(8.dp))
            }
            if (reminder != null) {
                OrbitIcon(
                    OrbitIconName.bell,
                    if (reminder.second) OrbitOverdueRed else colors.secondaryText,
                    size = 12.dp,
                )
                Spacer(Modifier.width(2.dp))
                Text(
                    reminder.first,
                    color = if (reminder.second) OrbitOverdueRed else colors.secondaryText,
                    fontSize = 11.sp,
                )
                Spacer(Modifier.width(8.dp))
            }
            if (pct in 1..99) {
                Text("$pct%", color = colors.secondaryText, fontSize = 11.sp)
            }
            dots.forEach { label ->
                Spacer(Modifier.width(4.dp))
                Box(
                    Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(hexColor(label.hexColor)),
                )
            }
        }
        if (showProjectTitle && project != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                project.title,
                color = colors.secondaryText,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
    if (!selecting) {
        // 把手作为卡片兄弟层叠在右上角：独立命中路径，不触发卡片长按菜单。
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(top = 6.dp, end = 6.dp)
                .size(28.dp)
                .onGloballyPositioned { handleCoords = it }
                .pointerInput(task.id, onDragStart, onDragMove, onDragEnd) {
                    detectDragGesturesAfterLongPress(
                        onDragStart = { local ->
                            val coords = handleCoords
                            onDragStart(coords?.localToRoot(local) ?: local)
                        },
                        onDrag = { change, _ ->
                            change.consume()
                            val coords = handleCoords
                            if (coords != null) onDragMove(coords.localToRoot(change.position))
                        },
                        onDragEnd = { onDragEnd() },
                        onDragCancel = { onDragEnd() },
                    )
                }
                .semantics { contentDescription = "拖拽卡片" },
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(OrbitIconName.gripVertical, colors.deactivatedText, size = 14.dp)
        }
    }
    }
}

/**
 * 表格（对齐 Flutter `table_view.dart` 2026-12 版）：完成 / 标题(含星标+我的一天+进度) /
 * 项目 / 标签色点 / 截止(+铃铛) / 时长 六列；表头 32、行高 56、行内 12 水平边距。
 */
@Composable
fun TaskTableView(
    state: OrbitAppState,
    tasks: List<Task>,
    onOpen: (Long) -> Unit,
    modifier: Modifier = Modifier,
    selectionMode: Boolean = false,
    selectedIds: Set<Long> = emptySet(),
    onToggleSelect: (Long) -> Unit = {},
    onLongPress: (Long) -> Unit = {},
) {
    val colors = OrbitTheme.colors
    val today = todayLocal()
    val now = Clock.System.now().toEpochMilliseconds()
    var limit by remember(tasks.size) { mutableIntStateOf(TASK_WINDOW_PAGE) }
    val sort = parseTableSort(state.repo.settings.tableSortKey, state.repo.settings.tableSortDir)
    val sortedTasks = remember(
        tasks,
        sort,
        state.repo.projectsRevision,
        state.repo.labelsRevision,
    ) {
        sortTableTasks(
            tasks = tasks,
            sort = sort,
            projectTitle = { state.repo.project(it.projectId)?.title },
            labelText = { task -> state.repo.labelsOf(task).joinToString(" ") { it.title } },
        )
    }
    val visibleTasks = remember(sortedTasks, limit) { sortedTasks.take(limit) }
    val updateSort: (TableSortColumn) -> Unit = { column ->
        val next = nextTableSort(sort, column)
        state.repo.updateSettings {
            it.copy(tableSortKey = next.column?.name ?: "", tableSortDir = next.direction.name)
        }
    }
    BoxWithConstraints(modifier = modifier.fillMaxSize()) {
    // 七列（优先级/开始列补齐，对齐 Tauri 桌面表格）：宽度不足 640dp 时横向滚动，
    // 列宽/行内容按固定 640dp 排布，宽屏铺满可用宽度。
    val tableScroll = rememberScrollState()
    val tableWidth = maxOf(maxWidth, 640.dp)
    Box(Modifier.fillMaxSize().horizontalScroll(tableScroll)) {
    Column(modifier = Modifier.width(tableWidth).fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, top = 8.dp)
                .height(32.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spacer(Modifier.width(56.dp))
            // 标题列内前 64dp 与行内星标/我的一天开关同宽占位（列宽分配与行一致）。
            SortHeaderCell(
                label = "标题",
                column = TableSortColumn.TITLE,
                sort = sort,
                onSort = updateSort,
                modifier = Modifier.weight(4f).padding(start = 64.dp),
            )
            SortHeaderCell(
                label = "项目",
                column = TableSortColumn.PROJECT,
                sort = sort,
                onSort = updateSort,
                modifier = Modifier.weight(2f),
            )
            Box(Modifier.width(50.dp), contentAlignment = Alignment.Center) {
                SortHeaderCell("优先级", TableSortColumn.PRIORITY, sort, updateSort)
            }
            Box(Modifier.width(40.dp), contentAlignment = Alignment.Center) {
                SortHeaderCell("标签", TableSortColumn.LABELS, sort, updateSort)
            }
            Box(Modifier.width(72.dp), contentAlignment = Alignment.CenterEnd) {
                SortHeaderCell("开始", TableSortColumn.START, sort, updateSort)
            }
            Box(Modifier.width(80.dp), contentAlignment = Alignment.CenterEnd) {
                SortHeaderCell("截止", TableSortColumn.DUE, sort, updateSort)
            }
            Box(Modifier.width(48.dp), contentAlignment = Alignment.CenterEnd) {
                SortHeaderCell("时长", TableSortColumn.DURATION, sort, updateSort)
            }
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
            ),
        ) {
            items(visibleTasks, key = { it.id }, contentType = { "table-row" }) { task ->
                TableRow(
                    state = state,
                    task = task,
                    modifier = orbitItemMotion(),
                    today = today,
                    now = now,
                    selecting = selectionMode,
                    selected = selectionMode && task.id in selectedIds,
                    onOpen = { if (selectionMode) onToggleSelect(task.id) else onOpen(task.id) },
                    onToggleDone = {
                        if (selectionMode) onToggleSelect(task.id) else state.completeTaskWithUndo(task.id)
                    },
                    onLongPress = { onLongPress(task.id) },
                )
            }
            if (sortedTasks.size > visibleTasks.size) {
                item(key = "table-more") {
                    val interaction = remember { MutableInteractionSource() }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .orbitPressHighlight(interaction, OrbitShapes.small)
                            .orbitHoverFocusRing(interaction, OrbitShapes.small)
                            .orbitClickable(
                                onClick = { limit = nextWindowLimit(limit, sortedTasks.size) },
                                interactionSource = interaction,
                            ).padding(vertical = 14.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            "已显示 ${visibleTasks.size} / ${sortedTasks.size} 条 · 加载更多",
                            color = colors.accent,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            if (sortedTasks.isEmpty()) {
                item {
                    OrbitEmptyState(icon = OrbitIconName.listTodo, title = "没有任务", compact = true)
                }
            }
        }
    }
    }
    }
}

@Composable
private fun HeaderCell(
    text: String,
    size: androidx.compose.ui.unit.TextUnit,
    colors: cn.wait.orbit.cmp.core.theme.OrbitColors,
    modifier: Modifier = Modifier,
) {
    Text(
        text,
        color = colors.secondaryText,
        fontSize = size,
        fontWeight = FontWeight.SemiBold,
        maxLines = 1,
        modifier = modifier,
    )
}

@Composable
private fun SortHeaderCell(
    label: String,
    column: TableSortColumn,
    sort: TableSortState,
    onSort: (TableSortColumn) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val active = sort.column == column
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .orbitPressHighlight(interaction, OrbitShapes.xs)
            .orbitHoverFocusRing(interaction, OrbitShapes.xs)
            .orbitClickable(
                onClick = { onSort(column) },
                role = Role.Button,
                interactionSource = interaction,
            ).semantics { contentDescription = "按${label}排序" }
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            color = if (active) colors.accent else colors.secondaryText,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
        if (active) {
            Spacer(Modifier.width(2.dp))
            Text(
                if (sort.direction == SortDirection.ASC) "↑" else "↓",
                color = colors.accent,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
@OptIn(ExperimentalFoundationApi::class)
private fun TableRow(
    state: OrbitAppState,
    task: Task,
    modifier: Modifier = Modifier,
    today: LocalDate,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    onOpen: () -> Unit,
    onToggleDone: () -> Unit,
    onLongPress: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val haptics = LocalHapticFeedback.current
    val interaction = remember { MutableInteractionSource() }
    val completionFlash = rememberCompletionFlash(task.done)
    val todayDay = today.epochDay()
    val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
    val dueLabel = dueShortText(task, today)
    val startLabel = dueDateText(task.startDate, task.startTime, today)
    val reminder = displayReminder(task, now)
    val pct = task.percentDone
    val dots = state.repo.labelsOf(task).take(2)
    val project = state.repo.project(task.projectId)
    val duration = formatDurationMinutes(task.durationMinutes)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(56.dp)
            .background(if (selected) colors.accent.copy(alpha = 0.10f) else Color.Transparent)
            .drawBehind {
                val progress = completionFlash.value
                if (progress < 1f) drawRect(colors.accent.copy(alpha = CompletionFeedback.flashAlpha(progress)))
            }
            .orbitPressHighlight(interaction)
            .orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)
            .orbitCombinedClickable(onClick = onOpen, onLongClick = onLongPress, interactionSource = interaction)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (selecting) {
            Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
                OrbitIcon(
                    if (selected) OrbitIconName.checkCircle2 else OrbitIconName.circle,
                    if (selected) colors.accent else colors.secondaryText,
                    size = 22.dp,
                )
            }
        } else {
            OrbitCheckbox(
                checked = task.done,
                onClick = onToggleDone,
                priority = task.priority,
            )
        }
        Spacer(Modifier.width(8.dp))
        Row(
            modifier = Modifier.weight(4f),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TableToggle(
                icon = OrbitIconName.star,
                active = task.favorite,
                activeColor = if (task.done) colors.deactivatedText else OrbitStarYellow,
                inactiveColor = colors.deactivatedText,
                description = if (task.favorite) "取消收藏" else "收藏",
                onClick = {
                    performOrbitHaptic(haptics, if (task.favorite) OrbitHapticAction.FAVORITE_OFF else OrbitHapticAction.FAVORITE_ON)
                    state.undoable(if (task.favorite) "已取消收藏" else "已收藏") {
                        state.repo.toggleFavorite(task.id)
                    }
                },
            )
            val inMyDay = task.myDayDate == todayDay
            TableToggle(
                icon = OrbitIconName.sunrise,
                active = inMyDay,
                activeColor = if (task.done) colors.deactivatedText else OrbitMyDayAmber,
                inactiveColor = colors.deactivatedText,
                description = if (inMyDay) "移出我的一天" else "加入我的一天",
                onClick = {
                    performOrbitHaptic(haptics, if (inMyDay) OrbitHapticAction.MY_DAY_OFF else OrbitHapticAction.MY_DAY_ON)
                    state.undoable(if (inMyDay) "已移出我的一天" else "已加入我的一天") {
                        state.repo.setMyDay(task.id, !inMyDay)
                    }
                },
            )
            OrbitStrikethroughText(
                text = task.title,
                done = task.done,
                color = colors.bodyText,
                doneColor = colors.secondaryText,
                fontSize = 13.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (pct in 1..99) {
                Spacer(Modifier.width(4.dp))
                Text("$pct%", color = colors.secondaryText, fontSize = 11.sp)
            }
        }
        Text(
            project?.title ?: "—",
            color = colors.secondaryText,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(2f),
        )
        Box(Modifier.width(50.dp), contentAlignment = Alignment.Center) {
            Text(
                if (task.priority > 0) "P${task.priority}" else "—",
                color = if (task.priority > 0) colors.accent else colors.secondaryText,
                fontSize = 11.sp,
                maxLines = 1,
            )
        }
        Box(Modifier.width(40.dp), contentAlignment = Alignment.Center) {
            if (dots.isEmpty()) {
                Text("—", color = colors.secondaryText, fontSize = 12.sp)
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    dots.forEach { label ->
                        Box(
                            Modifier
                                .padding(end = 2.dp)
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(hexColor(label.hexColor)),
                        )
                    }
                }
            }
        }
        Box(Modifier.width(72.dp), contentAlignment = Alignment.CenterEnd) {
            Text(
                startLabel ?: "—",
                color = colors.secondaryText,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = androidx.compose.ui.text.style.TextAlign.End,
            )
        }
        Row(
            modifier = Modifier.width(80.dp),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                dueLabel ?: "—",
                color = if (overdue) OrbitOverdueRed else colors.secondaryText,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = androidx.compose.ui.text.style.TextAlign.End,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (reminder != null) {
                Spacer(Modifier.width(2.dp))
                OrbitIcon(
                    OrbitIconName.bell,
                    if (reminder.second) OrbitOverdueRed else colors.secondaryText,
                    size = 11.dp,
                )
            }
        }
        Box(Modifier.width(48.dp), contentAlignment = Alignment.CenterEnd) {
            Text(
                duration ?: "—",
                color = colors.secondaryText,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.divider))
}

@Composable
private fun TableToggle(
    icon: OrbitIconName,
    active: Boolean,
    activeColor: Color,
    inactiveColor: Color,
    description: String,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(32.dp)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(icon, if (active) activeColor else inactiveColor, size = 11.dp)
    }
}
