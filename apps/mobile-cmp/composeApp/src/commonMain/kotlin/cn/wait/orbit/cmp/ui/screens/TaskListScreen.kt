package cn.wait.orbit.cmp.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.ActiveListFilter
import cn.wait.orbit.cmp.data.BatchActions
import cn.wait.orbit.cmp.data.BatchReschedule
import cn.wait.orbit.cmp.data.ListFilterKind
import cn.wait.orbit.cmp.data.ListKey
import cn.wait.orbit.cmp.data.ListKeyboard
import cn.wait.orbit.cmp.data.ListKeyboardAction
import cn.wait.orbit.cmp.data.ListKeyboardState
import cn.wait.orbit.cmp.data.MotionDirection
import cn.wait.orbit.cmp.data.activeListFilters
import cn.wait.orbit.cmp.data.clearAllListFilters
import cn.wait.orbit.cmp.data.clearListFilter
import cn.wait.orbit.cmp.data.groupEisenhower
import cn.wait.orbit.cmp.data.motionDirection
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.PlannedGroups
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.data.TASK_WINDOW_PAGE
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.nextWindowLimit
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskViewMode
import cn.wait.orbit.cmp.data.model.baseDirection
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.ListKeyboardGuard
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCardSegment
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPageHeaderHeight
import cn.wait.orbit.cmp.ui.components.OrbitPullToRefreshTexts
import cn.wait.orbit.cmp.ui.components.OrbitReveal
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.orbitItemMotion
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.showShortcutHelp
import cn.wait.orbit.cmp.ui.components.SwipeableTaskRow
import cn.wait.orbit.cmp.ui.components.TodayStrip
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitDirectionalReveal
import cn.wait.orbit.cmp.ui.components.orbitVerticalScrollBar
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showLabelMultiPicker
import cn.wait.orbit.cmp.ui.sheets.showPriorityPicker
import cn.wait.orbit.cmp.ui.sheets.showProjectPicker
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import top.yukonga.miuix.kmp.basic.PullToRefresh
import top.yukonga.miuix.kmp.basic.Text

/** 大数据集（≥2000 任务）筛选投影移到工作线程；小数据集保持同步以保证首帧与测试确定性。 */
private const val LARGE_TASK_PROJECTION_THRESHOLD = 2_000

/** 列表投影结果 + 是否在途：在途期间页头显示占位，不把旧筛选结果冒充新查询结果。 */
private data class TaskProjection(
    val tasks: List<Task>,
    val pending: Boolean,
)

@Composable
private fun rememberFilteredTasks(
    repo: OrbitRepository,
    spec: TaskListSpec,
    options: TaskListOptions,
    projectIds: Set<Long>,
    tasksRevision: Long,
    projectsRevision: Long,
): TaskProjection {
    if (repo.tasks.size < LARGE_TASK_PROJECTION_THRESHOLD) {
        val tasks = remember(tasksRevision, projectsRevision, spec, options, projectIds) {
            repo.taskList(spec, options, projectIds)
        }
        return remember(tasks) { TaskProjection(tasks, pending = false) }
    }
    val key = listOf(tasksRevision, projectsRevision, spec, options, projectIds)
    val initial = remember { repo.taskList(spec, options, projectIds) }
    var projected by remember { mutableStateOf(initial) }
    var projectedKey by remember { mutableStateOf(key) }
    LaunchedEffect(key) {
        if (projectedKey == key) return@LaunchedEffect
        val next =
            withContext(Dispatchers.Default) {
                repo.taskList(spec, options, projectIds)
            }
        projected = next
        projectedKey = key
    }
    return TaskProjection(projected, pending = projectedKey != key)
}

/**
 * 通用任务列表：快捷视图 / 项目 / 未分组 / 今天页签根共用（对齐 Flutter `SubListScreen`）。
 *
 * - 页头：今天页签根标题即视图菜单（九档快捷视图持久化）；其余列表返回 + 标题 + ⋮；
 * - ⋮ 菜单承载视图档/看板分组/筛选/保存筛选器/排序/排序方向/隐藏已完成/显示设置/
 *   批量选择/编辑项目/规划今天/周回顾/分诊未分组；
 * - 列表：逾期置顶段（`逾期 · N` + 顺延）+ 其余任务分隔行 + 尾部「已完成 N」折叠卡
 *   （默认收起，展开直显 ≤20 条 + 查看全部，展开态持久化）；计划内/已完成视图走专用分组；
 * - 长按任务进入多选，底部浮动操作条提供批量完成/删除（均带快照撤销）。
 */
@Composable
fun TaskListScreen(
    state: OrbitAppState,
    spec: TaskListSpec,
    showViewMenu: Boolean = false,
    todayTab: Boolean = false,
    onSelectView: ((QuickView) -> Unit)? = null,
) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    var options by remember(spec) {
        mutableStateOf(
            TaskListOptions(
                hideCompleted = state.repo.settings.hideCompleted && spec.quickView != QuickView.DONE,
                sortKey = state.repo.settings.sortKey,
                sortDirection = state.repo.settings.sortDirection,
            ),
        )
    }
    var selectionMode by remember { mutableStateOf(false) }
    var selectedIds by remember { mutableStateOf(emptySet<Long>()) }
    // 桌面列表键盘工作流（第四十六轮）：光标/多选锚点/焦点；纯逻辑见 ListKeyboard。
    val keyboardFocus = remember(spec) { FocusRequester() }
    var keyboardState by remember(spec) { mutableStateOf(ListKeyboardState()) }
    var keyboardFocused by remember { mutableStateOf(false) }
    var viewMode by remember(spec) {
        mutableStateOf(
            spec.projectId?.let { state.repo.projectViewMode(it) }
                ?: runCatching { TaskViewMode.valueOf(state.repo.settings.taskViewMode) }.getOrDefault(spec.viewMode),
        )
    }
    var viewDirection by remember(spec) { mutableStateOf(MotionDirection.NONE) }
    // 看板分组档持久化（对齐 Flutter `todo_kanban_group_by`；未知值回落按项目）。
    var boardGroup by remember {
        mutableStateOf(
            runCatching { BoardGroupBy.valueOf(state.repo.settings.kanbanGroupBy) }.getOrDefault(BoardGroupBy.PROJECT),
        )
    }
    // 已完成折叠卡展开态（对齐 Flutter `todo_done_section_open`，默认收起）：
    // 直接读本机设置，命令面板「切换隐藏已完成」与列表菜单改同一来源即即时生效。
    val doneExpanded = state.repo.settings.doneSectionOpen
    val setDoneExpanded: (Boolean) -> Unit = { next ->
        state.repo.updateSettings { it.copy(doneSectionOpen = next, hideCompleted = !next) }
    }
    // 计划内四段折叠态（对齐 Flutter `todo_planned_collapsed`，默认全展开）。
    var plannedCollapsed by remember(spec) {
        mutableStateOf(PlannedGroups.parse(state.repo.settings.plannedCollapsed))
    }
    var draggingId by remember { mutableStateOf<Long?>(null) }
    var dragOffset by remember { mutableStateOf(0f) }
    var refreshing by remember { mutableStateOf(false) }
    val listState = rememberLazyListState()
    cn.wait.orbit.cmp.ui.components.OrbitTopBarScrollEffect { listState.animateScrollToItem(0) }
    val pullScope = rememberCoroutineScope()
    val rowHeightPx = with(LocalDensity.current) { 64.dp.toPx() }
    val dragHaptics = LocalHapticFeedback.current
    val reduceMotion = LocalOrbitReduceMotion.current

    // 聚合视图排除已归档项目任务；主动进入项目视图（含归档项目）时放行其任务（对齐 core）。
    val scopedTasks = if (spec.projectId != null) state.repo.allActiveTasks else state.repo.activeTasks
    // 项目视图聚合父项目 + 全部子孙项目任务（对齐 Flutter projectIdsWithDescendants）。
    val projectIds = remember(state.repo.projectsRevision, spec.projectId) {
        val root = spec.projectId
        if (root == null) {
            emptySet()
        } else {
            setOf(root) + cn.wait.orbit.cmp.data.descendantProjectIds(state.repo.projects, root)
        }
    }
    // 已完成单独拆「已完成」折叠卡，查询时不再用 hideCompleted 过滤掉完成行。
    val listOptions = remember(options) { options.copy(hideCompleted = false) }
    val projection = rememberFilteredTasks(
        repo = state.repo,
        spec = spec,
        options = listOptions,
        projectIds = projectIds,
        tasksRevision = state.repo.tasksRevision,
        projectsRevision = state.repo.projectsRevision,
    )
    val filtered = projection.tasks
    val filtering = projection.pending
    val undone = remember(filtered) { filtered.filter { !it.done } }
    val today = todayLocal()
    val todayDay = today.epochDay()
    val doneToday = remember(spec.quickView, state.repo.tasksRevision, todayDay) {
        if (spec.quickView == QuickView.TODAY) state.repo.doneTasksOn(todayDay) else emptyList()
    }
    val doneForFooter = remember(spec.quickView, filtered, doneToday) {
        when (spec.quickView) {
            QuickView.TODAY -> doneToday
            QuickView.DONE -> emptyList()
            else -> filtered.filter { it.done }.sortedWith(compareByDescending<Task> { it.doneAt ?: it.createdAt })
        }
    }
    // 非「已完成」视图的可见任务集（看板/表格/矩阵/多选共用未完成集）。
    val displayTasks = if (spec.quickView == QuickView.DONE) filtered else undone
    val openCount = undone.size
    val selectedTasks = selectedIds.mapNotNull { state.repo.task(it) }
    val finishBatch: () -> Unit = {
        selectionMode = false
        selectedIds = emptySet()
    }
    val activeFilters = remember(options, state.repo.labels) {
        activeListFilters(options) { id -> state.repo.label(id)?.title }
    }

    val isSpecialGroups = spec.quickView == QuickView.UPCOMING || spec.quickView == QuickView.DONE
    val groups = remember(filtered, spec.quickView) {
        when (spec.quickView) {
            QuickView.UPCOMING -> TaskGrouping.groupPlanned(filtered)
            QuickView.DONE -> TaskGrouping.groupDoneByDay(filtered)
            else -> emptyList()
        }
    }
    // 标准列表：逾期置顶拆分（对齐 Flutter groupOverdueFirst，只拆分不重排）。
    // 单遍同时得到逾期/其余两组，避免再建一份待办集合并做差集。
    val splitOverdue = remember(undone, todayDay) {
        val overdue = ArrayList<Task>()
        val rest = ArrayList<Task>(undone.size)
        for (task in undone) {
            if (task.dueDate != null && task.dueDate < todayDay) overdue += task else rest += task
        }
        overdue to rest
    }
    val overdueTasks = splitOverdue.first
    val restTasks = splitOverdue.second
    // 大列表窗口化：首屏只渲染前 TASK_WINDOW_PAGE 条，尾部「加载更多」按页递增。
    var windowLimit by remember(spec) { mutableIntStateOf(TASK_WINDOW_PAGE) }
    val shownOverdueTasks = overdueTasks.take(windowLimit)
    val shownRestTasks = if (overdueTasks.size < windowLimit) {
        restTasks.take(windowLimit - overdueTasks.size)
    } else {
        emptyList()
    }
    val shownUndoneCount = shownOverdueTasks.size + shownRestTasks.size
    val hasMoreTasks = shownUndoneCount < undone.size
    val windowedGroups = remember(groups, windowLimit) {
        var remaining = windowLimit
        groups.map { group ->
            val take = minOf(remaining, group.tasks.size).coerceAtLeast(0)
            remaining -= take
            Triple(group, group.tasks.take(take), group.tasks.size)
        }
    }
    val totalGroupTasks = groups.sumOf { it.tasks.size }
    val shownGroupTasks = windowedGroups.sumOf { it.second.size }
    val hasMoreGroupTasks = shownGroupTasks < totalGroupTasks
    val restDividerLabel = when (spec.quickView) {
        QuickView.TODAY -> "今天"
        QuickView.NEXT_7_DAYS -> "近7天"
        else -> "其余任务"
    }
    val progress = if (spec.quickView == QuickView.TODAY) {
        val total = undone.size + doneToday.size
        if (total == 0) 0f else doneToday.size.toFloat() / total
    } else {
        null
    }

    // 键盘导航 id 序列与可见顺序一致（标准列表逾期置顶段在前，其余在后；分组视图按已显示组）。
    val keyboardIds = remember(isSpecialGroups, overdueTasks, restTasks, windowedGroups) {
        if (isSpecialGroups) {
            windowedGroups.flatMap { it.second }.map { it.id }
        } else {
            (overdueTasks + restTasks).map { it.id }
        }
    }
    LaunchedEffect(keyboardIds) {
        val cursor = keyboardState.cursorId
        if (cursor == null || cursor !in keyboardIds) {
            keyboardState =
                keyboardState.copy(
                    cursorId = keyboardIds.firstOrNull(),
                    anchorId = keyboardState.anchorId?.takeIf { it in keyboardIds },
                )
        }
    }
    fun currentListKeyboardState(): ListKeyboardState {
        val base = keyboardState
        val cursor =
            base.cursorId?.takeIf { it in keyboardIds }
                ?: selectedIds.firstOrNull()?.takeIf { it in keyboardIds }
                ?: keyboardIds.firstOrNull()
        return base.copy(
            cursorId = cursor,
            selectionMode = selectionMode,
            selectedIds = selectedIds,
            anchorId = base.anchorId?.takeIf { it in selectedIds } ?: selectedIds.firstOrNull(),
        )
    }
    fun applyListKeyboard(update: cn.wait.orbit.cmp.data.ListKeyboardUpdate) {
        keyboardState = update.state
        selectionMode = update.state.selectionMode
        selectedIds = update.state.selectedIds
    }
    fun handleListKey(event: KeyEvent): Boolean {
        if (event.type != KeyEventType.KeyDown) return false
        // 第六十一轮：弹层打开时列表键盘让位（j/k/Enter/Space 不得穿透到弹层后的列表）。
        if (overlay.content != null) return false
        if (event.isCtrlPressed || event.isMetaPressed || event.isAltPressed) return false
        val listKey =
            when (event.key) {
                Key.J, Key.DirectionDown -> ListKey.NEXT
                Key.K, Key.DirectionUp -> ListKey.PREV
                Key.X -> ListKey.SELECT
                Key.Enter, Key.NumPadEnter -> ListKey.OPEN
                Key.Spacebar -> ListKey.TOGGLE_DONE
                Key.Escape -> ListKey.ESC
                Key.Slash -> if (event.isShiftPressed) ListKey.HELP else return false
                else -> return false
            }
        val update = ListKeyboard.handle(listKey, event.isShiftPressed, keyboardIds, currentListKeyboardState())
        return when (update.action) {
            ListKeyboardAction.BACK -> false
            ListKeyboardAction.OPEN -> {
                applyListKeyboard(update)
                update.state.cursorId?.let { state.openTask(it) }
                true
            }
            ListKeyboardAction.TOGGLE_DONE -> {
                applyListKeyboard(update)
                update.state.cursorId?.let { state.completeTaskWithUndo(it) }
                true
            }
            ListKeyboardAction.HELP -> {
                showShortcutHelp(overlay)
                true
            }
            else -> {
                applyListKeyboard(update)
                true
            }
        }
    }
    LaunchedEffect(spec) {
        runCatching { keyboardFocus.requestFocus() }
    }
    DisposableEffect(Unit) {
        val unregister =
            ListKeyboardGuard.register {
                if (!keyboardFocused || overlay.content != null) return@register false
                val update =
                    ListKeyboard.handle(
                        ListKey.ESC,
                        false,
                        keyboardIds,
                        currentListKeyboardState(),
                    )
                if (update.action != ListKeyboardAction.CLEAR) return@register false
                applyListKeyboard(update)
                true
            }
        onDispose { unregister() }
    }

    val openViewMenu: () -> Unit = {
        overlay.show {
            OrbitSheet(title = "切换视图", onDismiss = overlay::dismiss) {
                QuickView.entries.forEach { view ->
                    OrbitActionRow(
                        icon = view.icon,
                        title = view.label,
                        trailing = if (view == spec.quickView) "✓" else null,
                        onClick = {
                            overlay.dismiss()
                            onSelectView?.invoke(view)
                        },
                    )
                }
            }
        }
    }

    OrbitGlassHeaderPage(
        modifier =
            Modifier
                .onPreviewKeyEvent { event -> handleListKey(event) }
                .onFocusChanged { keyboardFocused = it.hasFocus }
                .focusRequester(keyboardFocus)
                .focusable(),
        header = {
            if (selectionMode) {
                SelectionHeader(
                    count = selectedIds.size,
                    onSelectAll = { selectedIds = displayTasks.map { it.id }.toSet() },
                    onExit = { selectionMode = false; selectedIds = emptySet() },
                )
            } else {
                val titleWidget: (@Composable () -> Unit)? = if (todayTab || showViewMenu) {
                    {
                        Column(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .clickable(onClick = openViewMenu)
                                .semantics { contentDescription = "视图菜单" },
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    spec.title,
                                    color = colors.titleText,
                                    fontSize = 18.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Spacer(Modifier.width(4.dp))
                                OrbitIcon(OrbitIconName.chevronDown, colors.secondaryText, size = 16.dp)
                                Spacer(Modifier.width(6.dp))
                                Text(if (filtering) "…" else "$openCount", color = colors.secondaryText, fontSize = 13.sp)
                            }
                            if (spec.quickView == QuickView.TODAY) {
                                Text(
                                    "${today.month.number}月${today.day}日 ${today.weekdayText()}",
                                    color = colors.secondaryText,
                                    fontSize = 11.sp,
                                    lineHeight = 13.2.sp,
                                )
                            }
                        }
                    }
                } else {
                    null
                }
                OrbitPageHeader(
                    title = spec.title,
                    subtitle = when {
                        filtering -> "正在筛选…"
                        todayTab || showViewMenu -> null
                        spec.projectId != null -> "$openCount 项未完成"
                        spec.quickView == QuickView.DONE -> "${filtered.size} 项已完成"
                        else -> "$openCount 项未完成 · ${filtered.size} 项总计"
                    },
                    titleWidget = titleWidget,
                    onBack = if (state.canGoBack && !todayTab) ({ state.back() }) else null,
                    progress = if (filtering) null else progress,
                    actions = {
                        OrbitIconButton(OrbitIconName.ellipsis, "列表选项", onClick = {
                            showListMenu(
                                state, overlay, spec, options, { options = it },
                                viewMode = viewMode,
                                onViewMode = { next ->
                                    viewDirection = motionDirection(viewMode.ordinal, next.ordinal)
                                    viewMode = next
                                    spec.projectId?.let { projectId ->
                                        state.repo.setProjectViewMode(projectId, next)
                                    } ?: state.repo.updateSettings { settings ->
                                        settings.copy(taskViewMode = next.name)
                                    }
                                },
                                boardGroup = boardGroup,
                                onBoardGroup = {
                                    boardGroup = it
                                    state.repo.updateSettings { settings ->
                                        settings.copy(kanbanGroupBy = it.name)
                                    }
                                },
                                onSelectMode = {
                                    selectionMode = true
                                    selectedIds = emptySet()
                                },
                                doneExpanded = doneExpanded,
                                onDoneExpandedChange = setDoneExpanded,
                            )
                        })
                    },
                )
            }
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
            if (spec.quickView != QuickView.DONE && spec.quickView != QuickView.UPCOMING) {
                TodayStrip(
                    summary = state.repo.todaySummary(todayDay),
                    budgetMinutes = state.repo.settings.capacityBudgetMinutes,
                    onTapBudget = {
                        val current = state.repo.settings.capacityBudgetMinutes
                        showTextInputSheet(overlay, "每日容量", current?.toString() ?: "", "分钟（留空清除）") { value ->
                            val minutes = value.trim().toIntOrNull()?.takeIf { it > 0 }
                            state.repo.updateSettings { it.copy(capacityBudgetMinutes = minutes) }
                            state.showToast(if (minutes == null) "已清除每日容量" else "每日容量：$minutes 分钟")
                        }
                    },
                )
            }
            if (activeFilters.isNotEmpty()) {
                ActiveFilterSummaryRow(
                    filters = activeFilters,
                    onClear = { kind -> options = clearListFilter(options, kind) },
                    onClearAll = { options = clearAllListFilters(options) },
                )
            }
            Box(modifier = Modifier.weight(1f).orbitDirectionalReveal(viewMode, viewDirection)) {
                if (viewMode == TaskViewMode.MATRIX) {
                    val matrixBuckets = remember(displayTasks, todayDay) { groupEisenhower(displayTasks, todayDay) }
                    EisenhowerMatrixBoard(
                        state = state,
                        buckets = matrixBuckets,
                        onOpen = { state.openTask(it) },
                        modifier = Modifier.fillMaxSize(),
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        onToggleSelect = { id ->
                            selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                        },
                        onLongPress = { id ->
                            if (selectionMode) {
                                selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                            } else {
                                showTaskActions(state, overlay, id, onEnterSelection = {
                                    selectionMode = true
                                    selectedIds = setOf(id)
                                })
                            }
                        },
                    )
                } else if (viewMode == TaskViewMode.BOARD) {
                    TaskBoardView(
                        state = state,
                        tasks = displayTasks,
                        groupBy = boardGroup,
                        onOpen = { state.openTask(it) },
                        modifier = Modifier.fillMaxSize(),
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        onToggleSelect = { id ->
                            selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                        },
                        onLongPress = { id ->
                            if (selectionMode) {
                                selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                            } else {
                                showTaskActions(state, overlay, id, onEnterSelection = {
                                    selectionMode = true
                                    selectedIds = setOf(id)
                                })
                            }
                        },
                        showProjectTitle = spec.projectId == null && boardGroup != BoardGroupBy.PROJECT,
                    )
                } else if (viewMode == TaskViewMode.TABLE) {
                    TaskTableView(
                        state = state,
                        tasks = displayTasks,
                        onOpen = { state.openTask(it) },
                        modifier = Modifier.fillMaxSize(),
                        selectionMode = selectionMode,
                        selectedIds = selectedIds,
                        onToggleSelect = { id ->
                            selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                        },
                        onLongPress = { id ->
                            if (selectionMode) {
                                selectedIds = if (id in selectedIds) selectedIds - id else selectedIds + id
                            } else {
                                showTaskActions(state, overlay, id, onEnterSelection = {
                                    selectionMode = true
                                    selectedIds = setOf(id)
                                })
                            }
                        },
                    )
                } else {
                    PullToRefresh(
                        isRefreshing = refreshing,
                        onRefresh = {
                            refreshing = true
                            pullScope.launch {
                                state.refreshData()
                                delay(300)
                                refreshing = false
                            }
                        },
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(top = OrbitPageHeaderHeight + 8.dp),
                        color = colors.accent,
                        refreshTexts = OrbitPullToRefreshTexts,
                    ) {
                    val rowContent: @Composable (Task, OrbitCardEdge, Modifier, Boolean) -> Unit =
                        { task, edge, rowModifier, draggable ->
                            val isKeyboardCursor = task.id == keyboardState.cursorId
                            val cursorBring = remember(task.id) { BringIntoViewRequester() }
                            LaunchedEffect(isKeyboardCursor) {
                                if (isKeyboardCursor) runCatching { cursorBring.bringIntoView() }
                            }
                            val keyModifier = rowModifier.onPreviewKeyEvent { event -> handleListKey(event) }
                            val displayModifier =
                                if (isKeyboardCursor) {
                                    keyModifier
                                        .bringIntoViewRequester(cursorBring)
                                        .border(1.5.dp, colors.accent, RoundedCornerShape(12.dp))
                                        .semantics { contentDescription = "键盘光标：${task.title}" }
                                } else {
                                    keyModifier
                                }
                            OrbitReveal(index = task.position.coerceAtLeast(0)) {
                            SwipeableTaskRow(
                                state = state,
                                task = task,
                                edge = edge,
                                showDetail = state.repo.settings.showDetail,
                                showTags = state.repo.settings.showTags,
                                modifier = displayModifier,
                                trailing = if (options.sortKey == SortKey.MANUAL && !selectionMode && draggable) {
                                    {
                                        Box(
                                            modifier = Modifier
                                                .size(40.dp)
                                                .pointerInput(task.id, undone) {
                                                    detectDragGesturesAfterLongPress(
                                                        onDragStart = {
                                                            draggingId = task.id
                                                            dragOffset = 0f
                                                            performOrbitHaptic(dragHaptics, OrbitHapticAction.DRAG_START)
                                                        },
                                                        onDrag = { change, amount ->
                                                            change.consume()
                                                            dragOffset += amount.y
                                                        },
                                                        onDragEnd = {
                                                            // 以可见未完成列表为拖拽序列（不含已完成隐藏行），
                                                            // 避免把已完成行拖进可见顺序或索引错位。
                                                            val from = undone.indexOfFirst { it.id == task.id }
                                                            val delta = (dragOffset / rowHeightPx).roundToInt()
                                                            val to = (from + delta).coerceIn(0, undone.lastIndex)
                                                            if (from >= 0 && to != from) {
                                                                val ids = undone.map { it.id }.toMutableList()
                                                                ids.add(to, ids.removeAt(from))
                                                                state.undoable("已调整顺序") { state.repo.reorderTasks(ids) }
                                                            }
                                                            draggingId = null
                                                            dragOffset = 0f
                                                        },
                                                        onDragCancel = {
                                                            draggingId = null
                                                            dragOffset = 0f
                                                        },
                                                    )
                                                },
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            OrbitIcon(OrbitIconName.arrowUpDown, colors.deactivatedText, size = 16.dp)
                                        }
                                    }
                                } else {
                                    null
                                },
                                onOpen = {
                                    if (selectionMode) {
                                        selectedIds = if (task.id in selectedIds) selectedIds - task.id else selectedIds + task.id
                                    } else {
                                        state.openTask(task.id)
                                    }
                                },
                                onLongPress = {
                                    if (selectionMode) {
                                        selectedIds = if (task.id in selectedIds) selectedIds - task.id else selectedIds + task.id
                                    } else {
                                        showTaskActions(state, overlay, task.id, onEnterSelection = {
                                            selectionMode = true
                                            selectedIds = setOf(task.id)
                                        })
                                    }
                                },
                                selectionMode = selectionMode,
                                selected = task.id in selectedIds,
                                showProject = spec.projectId == null && state.repo.settings.showProject,
                            )
                            }
                        }
                    val listPadding = PaddingValues(
                        // 卡片列表左右 12 留白（对齐 Flutter cardListPadding）。
                        start = 12.dp,
                        end = 12.dp,
                        top = 4.dp,
                        bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
                    )
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize().orbitVerticalScrollBar(listState, listPadding),
                        contentPadding = listPadding,
                    ) {
                        if (isSpecialGroups) {
                            val planned = spec.quickView == QuickView.UPCOMING
                            windowedGroups.forEach { (group, shownTasks, totalInGroup) ->
                                val bucketKey = PlannedGroups.keyForTitle(group.title)
                                val collapsed = planned && bucketKey != null && bucketKey in plannedCollapsed
                                item(key = "h-${group.title}") {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(start = 4.dp, end = 4.dp, top = 12.dp, bottom = 6.dp)
                                            .then(
                                                if (planned && bucketKey != null) {
                                                    Modifier
                                                        .clip(RoundedCornerShape(8.dp))
                                                        .clickable {
                                                            val nextRaw = PlannedGroups.toggle(
                                                                state.repo.settings.plannedCollapsed,
                                                                bucketKey,
                                                            )
                                                            plannedCollapsed = PlannedGroups.parse(nextRaw)
                                                            state.repo.updateSettings { it.copy(plannedCollapsed = nextRaw) }
                                                        }
                                                        .padding(vertical = 4.dp)
                                                } else {
                                                    Modifier
                                                },
                                            ),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        if (planned) {
                                            OrbitIcon(
                                                if (collapsed) OrbitIconName.chevronRight else OrbitIconName.chevronDown,
                                                colors.iconText,
                                                size = 16.dp,
                                            )
                                            Spacer(Modifier.width(4.dp))
                                        }
                                        Text(
                                            group.title,
                                            color = if (group.title == "先前") {
                                                colors.destructive
                                            } else {
                                                colors.secondaryText
                                            },
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                        Spacer(Modifier.weight(1f))
                                        if (group.title == "先前") {
                                            Text(
                                                "全部顺延",
                                                color = colors.accent,
                                                fontSize = 12.sp,
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(8.dp))
                                                    .background(colors.accent.copy(alpha = 0.10f))
                                                    .clickable {
                                                        state.undoable("已顺延 ${group.tasks.size} 项") {
                                                            state.repo.postponeOverdue(group.tasks.map { it.id })
                                                        }
                                                    }
                                                    .padding(horizontal = 8.dp, vertical = 3.dp),
                                            )
                                            Spacer(Modifier.width(8.dp))
                                        }
                                        Text("$totalInGroup", color = colors.deactivatedText, fontSize = 12.sp)
                                    }
                                }
                                if (!collapsed) {
                                    itemsIndexed(
                                        shownTasks,
                                        key = { _, task -> task.id },
                                        contentType = { _, _ -> "task" },
                                    ) { index, task ->
                                        rowContent(
                                            task,
                                            OrbitCardEdge.of(index, shownTasks.size),
                                            orbitItemMotion(),
                                            false,
                                        )
                                    }
                                }
                                item(key = "gap-${group.title}") { Spacer(Modifier.height(12.dp)) }
                            }
                            if (hasMoreGroupTasks) {
                                item(key = "groups-more") {
                                    WindowLoadMore(
                                        shown = shownGroupTasks,
                                        total = totalGroupTasks,
                                        onClick = { windowLimit = nextWindowLimit(windowLimit, totalGroupTasks) },
                                    )
                                }
                            }
                        } else {
                            // 逾期置顶 + 其余任务 + 已完成折叠卡（对齐 Flutter 标准列表）。
                            val overdueCount = overdueTasks.size
                            val shownOverdueCount = shownOverdueTasks.size
                            val shownRestCount = shownRestTasks.size
                            val dividerCount = if (shownOverdueCount > 0 && shownRestCount > 0) 1 else 0
                            val cardSegments = (if (shownOverdueCount > 0) 1 else 0) + shownOverdueCount +
                                dividerCount + shownRestCount
                            if (cardSegments > 0) {
                                var cursor = 0
                                if (shownOverdueCount > 0) {
                                    item(key = "overdue-head") {
                                        TaskOverdueHead(
                                            edge = OrbitCardEdge.of(0, cardSegments),
                                            count = overdueCount,
                                            onPostpone = {
                                                state.undoable("已顺延 $overdueCount 项") {
                                                    state.repo.postponeOverdue(overdueTasks.map { it.id })
                                                }
                                            },
                                        )
                                    }
                                    itemsIndexed(
                                        shownOverdueTasks,
                                        key = { _, task -> "o-${task.id}" },
                                        contentType = { _, _ -> "task-overdue" },
                                    ) { i, task ->
                                        rowContent(
                                            task,
                                            OrbitCardEdge.of(1 + i, cardSegments),
                                            if (draggingId == task.id) {
                                                Modifier
                                                    .offset { IntOffset(0, dragOffset.roundToInt()) }
                                                    .graphicsLayer {
                                                        if (!reduceMotion) {
                                                            scaleX = OrbitMotion.dragLiftScale
                                                            scaleY = OrbitMotion.dragLiftScale
                                                            shadowElevation = 8.dp.toPx()
                                                            shape = RoundedCornerShape(14.dp)
                                                        }
                                                    }
                                                    .zIndex(1f)
                                            } else {
                                                orbitItemMotion()
                                            },
                                            true,
                                        )
                                    }
                                    cursor = 1 + shownOverdueCount
                                    if (dividerCount == 1) {
                                        item(key = "rest-divider") {
                                            TaskRestDivider(
                                                edge = OrbitCardEdge.of(cursor, cardSegments),
                                                label = restDividerLabel,
                                            )
                                        }
                                        cursor += 1
                                    }
                                }
                                itemsIndexed(
                                    shownRestTasks,
                                    key = { _, task -> "r-${task.id}" },
                                    contentType = { _, _ -> "task-rest" },
                                ) { i, task ->
                                    rowContent(
                                        task,
                                        OrbitCardEdge.of(cursor + i, cardSegments),
                                        if (draggingId == task.id) {
                                            Modifier
                                                .offset { IntOffset(0, dragOffset.roundToInt()) }
                                                .graphicsLayer {
                                                    if (!reduceMotion) {
                                                        scaleX = OrbitMotion.dragLiftScale
                                                        scaleY = OrbitMotion.dragLiftScale
                                                        shadowElevation = 8.dp.toPx()
                                                        shape = RoundedCornerShape(14.dp)
                                                    }
                                                }
                                                .zIndex(1f)
                                        } else {
                                            orbitItemMotion()
                                        },
                                        true,
                                    )
                                }
                                item(key = "main-gap") { Spacer(Modifier.height(12.dp)) }
                            }
                            if (hasMoreTasks) {
                                item(key = "tasks-more") {
                                    WindowLoadMore(
                                        shown = shownUndoneCount,
                                        total = undone.size,
                                        onClick = { windowLimit = nextWindowLimit(windowLimit, undone.size) },
                                    )
                                }
                            }
                            if (spec.quickView != QuickView.DONE && doneForFooter.isNotEmpty()) {
                                val inlineDone = doneForFooter.take(20)
                                val hasMore = doneForFooter.size > inlineDone.size
                                val segments = 1 + inlineDone.size + (if (hasMore) 1 else 0)
                                item(key = "done-header") {
                                    DoneCardHeader(
                                        edge = OrbitCardEdge.of(0, if (doneExpanded) segments else 1),
                                        total = doneForFooter.size,
                                        expanded = doneExpanded,
                                        onToggle = { setDoneExpanded(!doneExpanded) },
                                    )
                                }
                                item(key = "done-body") {
                                    DoneCardExpandedBody(
                                        expanded = doneExpanded,
                                        inlineDone = inlineDone,
                                        segments = segments,
                                        hasMore = hasMore,
                                        total = doneForFooter.size,
                                        onMore = {
                                            state.navigate(Screen.Logbook)
                                        },
                                        rowContent = rowContent,
                                    )
                                }
                                item(key = "done-end-gap") { Spacer(Modifier.height(12.dp)) }
                            }
                        }
                        if (filtered.isEmpty()) {
                            val hasActiveFilter = options.keyword.isNotBlank() ||
                                options.priorityFilter.isNotEmpty() ||
                                options.labelFilter.isNotEmpty() ||
                                options.statusFilter.isNotEmpty()
                            item(key = "empty") {
                                OrbitEmptyState(
                                    icon = if (spec.quickView == QuickView.DONE) OrbitIconName.checkCircle2 else OrbitIconName.listTodo,
                                    title = if (spec.quickView == QuickView.DONE) "还没有已完成任务" else "这里还没有任务",
                                    hint = when {
                                        hasActiveFilter -> "当前筛选条件下没有匹配任务"
                                        spec.quickView == QuickView.DONE -> "完成任务后会出现在这里"
                                        else -> "点击右下角 + 快速添加"
                                    },
                                    actionLabel = if (hasActiveFilter) "清除筛选" else "新建任务",
                                    onAction = {
                                        if (hasActiveFilter) {
                                            options = options.copy(
                                                keyword = "",
                                                priorityFilter = emptySet(),
                                                labelFilter = emptySet(),
                                                statusFilter = emptySet(),
                                            )
                                        } else {
                                            showQuickAdd(state, overlay)
                                        }
                                    },
                                )
                            }
                        }
                    }
                }
                }
                if (selectionMode) {
                    SelectionActionBar(
                        // 内容铺到屏底后多选操作条需自己让开悬浮底栏（与 Flutter 多选操作
                        // 位于底栏之上同口径），否则会被玻璃底栏盖住。
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .padding(bottom = orbitBottomNavClearance(extra = 8.dp)),
                        actions = listOf(
                            BatchBarAction(
                                label = if (BatchActions.toggleDoneTarget(selectedTasks)) "完成" else "取消完成",
                                icon = OrbitIconName.checkCircle2,
                            ) {
                                val ids = selectedIds
                                if (BatchActions.toggleDoneTarget(selectedTasks)) {
                                    val before = state.repo.data
                                    val result = state.repo.batchSetDone(ids)
                                    val text = if (result.spawned > 0) {
                                        "已更新 ${ids.size} 个任务的完成状态 · 已生成 ${result.spawned} 条下一期"
                                    } else {
                                        "已更新 ${ids.size} 个任务的完成状态"
                                    }
                                    state.recordUndoable(text, before)
                                } else {
                                    state.undoable("已将 ${ids.size} 个任务移回待办") {
                                        state.repo.batchSetDone(ids)
                                    }
                                }
                                finishBatch()
                            },
                            BatchBarAction("状态", OrbitIconName.circleDot) {
                                val ids = selectedIds
                                val toward = BatchActions.statusToDoingTarget(selectedTasks)
                                state.undoable(
                                    if (toward) "已推进 ${ids.size} 个任务到进行中" else "已将 ${ids.size} 个任务移回待办",
                                ) {
                                    state.repo.batchUpdate(ids) { task ->
                                        if (toward) {
                                            if (task.done || task.status == TaskStatus.DOING) {
                                                task
                                            } else {
                                                task.copy(status = TaskStatus.DOING, doneAt = null, doneAtMs = null)
                                            }
                                        } else {
                                            if (!task.done && task.status == TaskStatus.PENDING) {
                                                task
                                            } else {
                                                task.copy(status = TaskStatus.PENDING, doneAt = null, doneAtMs = null)
                                            }
                                        }
                                    }
                                }
                                finishBatch()
                            },
                            BatchBarAction("我的一天", OrbitIconName.sun) {
                                val ids = selectedIds
                                val join = BatchActions.myDayJoinTarget(selectedTasks, todayDay)
                                state.undoable(
                                    if (join) "已将 ${ids.size} 个任务加入我的一天" else "已将 ${ids.size} 个任务移出我的一天",
                                ) {
                                    state.repo.batchUpdate(ids) { task ->
                                        val target = if (join) todayDay else null
                                        if (task.myDayDate == target) task else task.copy(myDayDate = target)
                                    }
                                }
                                finishBatch()
                            },
                            BatchBarAction("收藏", OrbitIconName.star) {
                                val ids = selectedIds
                                val favorite = BatchActions.favoriteTarget(selectedTasks)
                                state.undoable(
                                    if (favorite) "已收藏 ${ids.size} 个任务" else "已取消收藏 ${ids.size} 个任务",
                                ) {
                                    state.repo.batchUpdate(ids) { task ->
                                        if (task.favorite == favorite) task else task.copy(favorite = favorite)
                                    }
                                }
                                finishBatch()
                            },
                            BatchBarAction("优先级", OrbitIconName.flag) {
                                val ids = selectedIds
                                showPriorityPicker(overlay, 0) { priority ->
                                    state.undoable("已调整 ${ids.size} 个任务的优先级") {
                                        state.repo.batchUpdate(ids) { task ->
                                            if (task.priority == priority) task else task.copy(priority = priority)
                                        }
                                    }
                                    finishBatch()
                                }
                            },
                            BatchBarAction("改期", OrbitIconName.calendar) {
                                val ids = selectedIds
                                showSelectSheet(
                                    overlay,
                                    "批量改期",
                                    BatchReschedule.entries.map { it.label },
                                    -1,
                                ) { index ->
                                    val choice = BatchReschedule.entries[index]
                                    state.undoable("已调整 ${ids.size} 个任务的截止时间") {
                                        state.repo.batchReschedule(ids, choice)
                                    }
                                    finishBatch()
                                }
                            },
                            BatchBarAction("移项目", OrbitIconName.folder) {
                                val ids = selectedIds
                                showProjectPicker(state, overlay, null) { projectId ->
                                    state.undoable("已移动 ${ids.size} 个任务") {
                                        state.repo.batchUpdate(ids) { task ->
                                            if (task.projectId == projectId) task else task.copy(projectId = projectId)
                                        }
                                    }
                                    finishBatch()
                                }
                            },
                            BatchBarAction("加标签", OrbitIconName.tag) {
                                val ids = selectedIds
                                showLabelMultiPicker(state, overlay, emptySet()) { picked ->
                                    if (picked.isNotEmpty()) {
                                        state.undoable("已为 ${ids.size} 个任务加标签") {
                                            state.repo.batchUpdate(ids) { task ->
                                                task.copy(labelIds = (task.labelIds + picked).distinct())
                                            }
                                        }
                                    }
                                    finishBatch()
                                }
                            },
                            BatchBarAction("复制", OrbitIconName.layers2) {
                                val ids = selectedIds
                                state.undoable("已复制 ${ids.size} 个任务") {
                                    state.repo.duplicateTasks(ids)
                                }
                                finishBatch()
                            },
                            BatchBarAction("删除", OrbitIconName.trash2, destructive = true) {
                                val ids = selectedIds
                                showConfirm(
                                    overlay,
                                    "删除 ${ids.size} 个任务？",
                                    "删除后移入回收站，可在回收站中恢复。",
                                    "删除",
                                    true,
                                ) {
                                    state.undoable("已删除 ${ids.size} 个任务") {
                                        ids.forEach { id -> state.repo.softDelete(id) }
                                    }
                                    finishBatch()
                                }
                            },
                        ),
                    )
                }
            }
        }
    }
}

/** 逾期卡头行（卡内首段，对齐 Flutter `_overdueHeadRow`）：警示图标 + 逾期计数 + 顺延。 */
@Composable
private fun TaskOverdueHead(
    edge: OrbitCardEdge,
    count: Int,
    onPostpone: () -> Unit,
) {
    val colors = OrbitTheme.colors
    OrbitCardSegment(edge = edge) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(OrbitIconName.triangleAlert, OrbitOverdueRed, size = 18.dp)
            Spacer(Modifier.width(4.dp))
            Text("逾期 · $count", color = OrbitOverdueRed, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.weight(1f))
            Text(
                "顺延",
                color = colors.accent,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onPostpone)
                    .padding(horizontal = 8.dp, vertical = 8.dp),
            )
        }
    }
}

/** 卡内「其余任务」分隔行（对齐 Flutter `_restDividerRow`）。 */
@Composable
private fun TaskRestDivider(edge: OrbitCardEdge, label: String) {
    OrbitCardSegment(edge = edge) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 32.dp)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(label, color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
        }
    }
}

/** 大列表窗口「加载更多」行：显示已渲染 / 总量，点击按页追加（列表/分组共用）。 */
@Composable
private fun WindowLoadMore(shown: Int, total: Int, onClick: () -> Unit) {
    val colors = OrbitTheme.colors
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp)
            .clip(RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            "已显示 $shown / $total 条 · 加载更多",
            color = colors.accent,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/** 已完成折叠卡展开体：独立 Composable 避开 LazyListScope 与 ColumnScope 的 DSL receiver 冲突。 */
@Composable
private fun DoneCardExpandedBody(
    expanded: Boolean,
    inlineDone: List<Task>,
    segments: Int,
    hasMore: Boolean,
    total: Int,
    onMore: () -> Unit,
    rowContent: @Composable (Task, OrbitCardEdge, Modifier, Boolean) -> Unit,
) {
    val reduceMotion = LocalOrbitReduceMotion.current
    AnimatedVisibility(
        visible = expanded,
        enter =
            if (reduceMotion) {
                EnterTransition.None
            } else {
                expandVertically(animationSpec = tween(OrbitMotion.normal, easing = OrbitMotion.decelerate)) +
                    fadeIn(tween(OrbitMotion.fast))
            },
        exit =
            if (reduceMotion) {
                ExitTransition.None
            } else {
                shrinkVertically(animationSpec = tween(OrbitMotion.fast, easing = OrbitMotion.accelerate)) +
                    fadeOut(tween(OrbitMotion.fast))
            },
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            inlineDone.forEachIndexed { i, task ->
                rowContent(task, OrbitCardEdge.of(1 + i, segments), Modifier, false)
            }
            if (hasMore) {
                DoneCardMore(edge = OrbitCardEdge.of(segments - 1, segments), total = total, onClick = onMore)
            }
        }
    }
}

/** 已完成折叠卡头行（对齐 Flutter `_doneCardHeader`）：整行即展开/收起开关。 */
@Composable
private fun DoneCardHeader(
    edge: OrbitCardEdge,
    total: Int,
    expanded: Boolean,
    onToggle: () -> Unit,
) {
    val colors = OrbitTheme.colors
    OrbitCardSegment(edge = edge) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable(onClick = onToggle)
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("已完成", color = colors.secondaryText, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Spacer(Modifier.width(8.dp))
            Text("$total", color = colors.iconText, fontSize = 13.sp)
            Spacer(Modifier.weight(1f))
            OrbitIcon(
                OrbitIconName.chevronDown,
                colors.iconText,
                size = 22.dp,
                modifier = if (expanded) Modifier.graphicsLayer { rotationZ = 180f } else Modifier,
            )
        }
    }
}

/** 已完成折叠卡尾行：进完成集视图（卡内只直显最近 20 条）。 */
@Composable
private fun DoneCardMore(
    edge: OrbitCardEdge,
    total: Int,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    OrbitCardSegment(edge = edge) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable(onClick = onClick)
                .padding(horizontal = 16.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text("查看全部 $total 条已完成", color = colors.accent, fontSize = 13.sp)
        }
    }
}

@Composable
private fun SelectionHeader(count: Int, onSelectAll: () -> Unit, onExit: () -> Unit) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("已选 $count 项", color = colors.titleText, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
        Text(
            "全选",
            color = colors.accent,
            fontSize = 14.sp,
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .background(colors.surfaceSecondary)
                .clickable(onClick = onSelectAll)
                .padding(horizontal = 10.dp, vertical = 6.dp),
        )
        Spacer(Modifier.width(8.dp))
        OrbitIconButton(OrbitIconName.x, "退出多选", onClick = onExit)
    }
}

private data class BatchBarAction(
    val label: String,
    val icon: OrbitIconName,
    val destructive: Boolean = false,
    val onClick: () -> Unit,
)

/** 批量动作工具条（对齐 Flutter `_batchToolbar`）：一级动作横排 + 横向滚动，避免折行挤压列表。 */
@Composable
private fun SelectionActionBar(
    actions: List<BatchBarAction>,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .clip(OrbitShapes.large)
            .background(colors.surfaceElevated)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            actions.forEach { action ->
                BulkAction(action)
            }
        }
    }
}

@Composable
private fun BulkAction(action: BatchBarAction) {
    val colors = OrbitTheme.colors
    val tint = if (action.destructive) colors.destructive else colors.bodyText
    Column(
        modifier = Modifier
            .width(64.dp)
            .height(48.dp)
            .clip(OrbitShapes.small)
            .clickable(onClick = action.onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        OrbitIcon(action.icon, tint, size = 22.dp)
        Spacer(Modifier.height(2.dp))
        Text(action.label, color = tint, fontSize = 11.sp, maxLines = 1)
    }
}

private fun showListMenu(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    spec: TaskListSpec,
    options: TaskListOptions,
    onChange: (TaskListOptions) -> Unit,
    viewMode: TaskViewMode,
    onViewMode: (TaskViewMode) -> Unit,
    boardGroup: BoardGroupBy,
    onBoardGroup: (BoardGroupBy) -> Unit,
    onSelectMode: () -> Unit,
    doneExpanded: Boolean,
    onDoneExpandedChange: (Boolean) -> Unit,
) {
    overlay.show {
        OrbitSheet(title = "列表选项", onDismiss = overlay::dismiss) {
            val colors = OrbitTheme.colors
            if (state.canUndo || state.canRedo) {
                state.undoLabel?.takeIf { state.canUndo }?.let { label ->
                    OrbitActionRow(
                        icon = OrbitIconName.undo,
                        title = "撤销上一步",
                        subtitle = label,
                        onClick = {
                            overlay.dismiss()
                            state.undo()
                        },
                        trailing = null,
                    )
                }
                state.redoLabel?.takeIf { state.canRedo }?.let { label ->
                    OrbitActionRow(
                        icon = OrbitIconName.repeat,
                        title = "重做",
                        subtitle = label,
                        onClick = {
                            overlay.dismiss()
                            state.redo()
                        },
                        trailing = null,
                    )
                }
                OrbitDivider()
            }
            Text("视图", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(modifier = Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TaskViewMode.entries.forEach { mode ->
                    OrbitChip(mode.label, viewMode == mode, onClick = { onViewMode(mode); overlay.dismiss() })
                }
            }
            if (viewMode == TaskViewMode.BOARD) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    BoardGroupBy.entries.forEach { group ->
                        OrbitChip(group.label, boardGroup == group, onClick = { onBoardGroup(group); overlay.dismiss() })
                    }
                }
                Spacer(Modifier.height(8.dp))
            }
            OrbitDivider()
            val activeFilterCount = listOf(
                options.keyword.isNotBlank(),
                options.statusFilter.isNotEmpty(),
                options.priorityFilter.isNotEmpty(),
                options.labelFilter.isNotEmpty(),
            ).count { it }
            OrbitActionRow(
                icon = OrbitIconName.filter,
                title = "筛选",
                trailing = if (activeFilterCount > 0) "已启用 $activeFilterCount 项" else null,
                onClick = {
                    overlay.dismiss()
                    showFilterSheet(state, overlay, options, onChange)
                },
            )
            OrbitActionRow(
                icon = OrbitIconName.filter,
                title = "保存为筛选器",
                onClick = {
                    overlay.dismiss()
                    // 对齐 Flutter：进入筛选器页并弹出预填构建器，条件可见可改后再保存。
                    state.openSavedFiltersWithDraft(TaskQuery.savedConditionsFromList(spec, options))
                },
                trailing = null,
            )
            OrbitDivider()
            Text("排序", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            SortKey.entries.forEach { key ->
                OrbitActionRow(
                    icon = when (key) {
                        SortKey.DUE -> OrbitIconName.calendar
                        SortKey.START_DATE -> OrbitIconName.calendarCheck
                        SortKey.PRIORITY -> OrbitIconName.flag
                        SortKey.TITLE -> OrbitIconName.fileText
                        SortKey.CREATED -> OrbitIconName.clock
                        SortKey.MANUAL -> OrbitIconName.arrowUpDown
                    },
                    title = key.label,
                    onClick = {
                        onChange(options.copy(sortKey = key))
                        overlay.dismiss()
                    },
                    trailing = if (options.sortKey == key) "✓" else null,
                )
            }
            if (options.sortKey != SortKey.MANUAL) {
                OrbitActionRow(
                    icon = OrbitIconName.arrowUpDown,
                    title = "排序方向",
                    onClick = {
                        val effective = options.sortDirection ?: options.sortKey.baseDirection()
                        onChange(options.copy(sortDirection = if (effective == SortDirection.ASC) SortDirection.DESC else SortDirection.ASC))
                    },
                    trailing = (options.sortDirection ?: options.sortKey.baseDirection()).label,
                )
            }
            OrbitDivider()
            if (spec.quickView != QuickView.DONE) {
                OrbitActionRow(
                    icon = OrbitIconName.checkCircle2,
                    title = "隐藏已完成",
                    onClick = {
                        onDoneExpandedChange(!doneExpanded)
                        overlay.dismiss()
                    },
                    trailing = if (!doneExpanded) "✓" else null,
                )
            }
            val display = state.repo.settings
            OrbitActionRow(
                icon = OrbitIconName.fileText,
                title = "显示详细",
                subtitle = "关闭后行内只保留标题与截止时间",
                trailing = if (display.showDetail) "开" else "关",
                onClick = {
                    state.repo.updateSettings { it.copy(showDetail = !it.showDetail) }
                },
            )
            OrbitActionRow(
                icon = OrbitIconName.folder,
                title = "显示所属清单",
                trailing = if (display.showProject) "开" else "关",
                onClick = {
                    if (!display.showDetail) {
                        state.showToast("先开启「显示详细」")
                    } else {
                        state.repo.updateSettings { it.copy(showProject = !it.showProject) }
                    }
                },
            )
            OrbitActionRow(
                icon = OrbitIconName.tag,
                title = "显示标签",
                trailing = if (display.showTags) "开" else "关",
                onClick = {
                    if (!display.showDetail) {
                        state.showToast("先开启「显示详细」")
                    } else {
                        state.repo.updateSettings { it.copy(showTags = !it.showTags) }
                    }
                },
            )
            OrbitDivider()
            if (viewMode != TaskViewMode.MATRIX) {
                OrbitActionRow(
                    icon = OrbitIconName.squareCheck,
                    title = "批量选择",
                    onClick = {
                        overlay.dismiss()
                        onSelectMode()
                    },
                    trailing = null,
                )
            }
            if (spec.projectId != null) {
                OrbitActionRow(
                    icon = OrbitIconName.pencil,
                    title = "编辑项目",
                    onClick = {
                        overlay.dismiss()
                        state.navigate(Screen.ProjectEdit(spec.projectId))
                    },
                    trailing = null,
                )
            }
            OrbitActionRow(
                icon = OrbitIconName.calendarCheck,
                title = "规划今天",
                onClick = {
                    overlay.dismiss()
                    overlay.show { cn.wait.orbit.cmp.ui.sheets.PlanDaySheet(state, overlay) }
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.calendarCheck,
                title = "周回顾",
                onClick = {
                    overlay.dismiss()
                    overlay.show { cn.wait.orbit.cmp.ui.sheets.WeeklyReviewSheet(state, overlay) }
                },
                trailing = null,
            )
            // 收件箱分诊（对齐 Flutter 列表 ⋮ 菜单「分诊未分组」）：入口从侧栏
            // 功能卡迁到此处，侧栏功能卡保持 Flutter 的四行结构。
            OrbitActionRow(
                icon = OrbitIconName.inbox,
                title = "分诊未分组",
                onClick = {
                    overlay.dismiss()
                    state.navigate(Screen.Triage)
                },
                trailing = null,
            )
        }
    }
}

/** 列表激活筛选摘要条：每个维度一个可点清除的 chip + 「清除全部」，常驻在列表上方。 */
@Composable
private fun ActiveFilterSummaryRow(
    filters: List<ActiveListFilter>,
    onClear: (ListFilterKind) -> Unit,
    onClearAll: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("筛选", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        filters.forEach { filter ->
            OrbitChip(
                text = "${filter.label} ×",
                selected = false,
                onClick = { onClear(filter.kind) },
            )
        }
        OrbitChip(text = "清除全部", selected = false, onClick = onClearAll)
    }
}

/** 列表内筛选弹层（对齐 Flutter `_showFilterSheet`）：状态多选 / 优先级单选 / 标签单选，chip 即点即生效。 */
private fun showFilterSheet(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    options: TaskListOptions,
    onChange: (TaskListOptions) -> Unit,
) {
    overlay.show {
        var current by remember { mutableStateOf(options) }
        val colors = OrbitTheme.colors
        fun apply(next: TaskListOptions) {
            current = next
            onChange(next)
        }
        OrbitSheet(title = "筛选", onDismiss = overlay::dismiss) {
            Text("关键词", color = colors.titleText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            OrbitTextField(
                value = current.keyword,
                onValueChange = { apply(current.copy(keyword = it)) },
                placeholder = "筛选标题或描述",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(14.dp))
            Text("状态", color = colors.titleText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val statuses = current.statusFilter
                val undoneSet = setOf(TaskStatus.PENDING, TaskStatus.DOING)
                val undoneSelected = statuses == undoneSet
                OrbitChip("全部", statuses.isEmpty(), onClick = { apply(current.copy(statusFilter = emptySet())) })
                OrbitChip(
                    "未完成",
                    undoneSelected,
                    onClick = {
                        apply(current.copy(statusFilter = if (undoneSelected) emptySet() else undoneSet))
                    },
                )
                TaskStatus.entries.forEach { status ->
                    OrbitChip(
                        statusLabel(status),
                        status in statuses,
                        onClick = {
                            val next = if (status in statuses) statuses - status else statuses + status
                            apply(current.copy(statusFilter = next))
                        },
                    )
                }
            }
            Spacer(Modifier.height(14.dp))
            Text("优先级", color = colors.titleText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrbitChip(
                    "全部",
                    current.priorityFilter.isEmpty(),
                    onClick = { apply(current.copy(priorityFilter = emptySet())) },
                )
                (0..5).forEach { level ->
                    val selected = current.priorityFilter == setOf(level)
                    OrbitChip(
                        Priority.label(level),
                        selected,
                        onClick = {
                            apply(current.copy(priorityFilter = if (selected) emptySet() else setOf(level)))
                        },
                        dotColor = hexColor(Priority.color(level)),
                    )
                }
            }
            Spacer(Modifier.height(14.dp))
            Text("标签", color = colors.titleText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            if (state.repo.labels.isEmpty()) {
                Text("还没有标签可筛选", color = colors.secondaryText, fontSize = 12.sp)
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OrbitChip(
                        "全部",
                        current.labelFilter.isEmpty(),
                        onClick = { apply(current.copy(labelFilter = emptySet())) },
                    )
                    state.repo.labels.forEach { label ->
                        val selected = current.labelFilter == setOf(label.id)
                        OrbitChip(
                            label.title,
                            selected,
                            onClick = {
                                apply(current.copy(labelFilter = if (selected) emptySet() else setOf(label.id)))
                            },
                            dotColor = hexColor(label.hexColor),
                        )
                    }
                }
            }
            val active = current.keyword.isNotBlank() ||
                current.statusFilter.isNotEmpty() ||
                current.priorityFilter.isNotEmpty() ||
                current.labelFilter.isNotEmpty()
            if (active) {
                Spacer(Modifier.height(16.dp))
                OrbitTonalButton(
                    "清除全部筛选",
                    onClick = {
                        apply(
                            current.copy(
                                keyword = "",
                                statusFilter = emptySet(),
                                priorityFilter = emptySet(),
                                labelFilter = emptySet(),
                            ),
                        )
                        overlay.dismiss()
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}
