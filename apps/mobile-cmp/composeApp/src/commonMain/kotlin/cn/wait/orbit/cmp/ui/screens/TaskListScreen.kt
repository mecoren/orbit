package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import top.yukonga.miuix.kmp.basic.PullToRefresh
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.zIndex
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import kotlin.math.roundToInt
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.baseDirection
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskViewMode
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.SwipeableTaskRow
import cn.wait.orbit.cmp.ui.components.TodayStrip
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.sheets.showBatchActions
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/**
 * 通用任务列表：快捷视图 / 项目 / 未分组共用。
 *
 * ⋮ 菜单承载排序、隐藏已完成、多选入口；长按任务进入多选，底部浮动
 * 操作条提供批量完成/删除（均带快照撤销）。
 */
@Composable
fun TaskListScreen(
    state: OrbitAppState,
    spec: TaskListSpec,
    showViewMenu: Boolean = false,
    onSelectView: ((QuickView) -> Unit)? = null,
) {
    val overlay = LocalOverlay.current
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
    var viewMode by remember(spec) {
        mutableStateOf(
            spec.projectId?.let { state.repo.projectViewMode(it) }
                ?: runCatching { TaskViewMode.valueOf(state.repo.settings.taskViewMode) }.getOrDefault(spec.viewMode),
        )
    }
    // 看板分组档持久化（对齐 Flutter `todo_kanban_group_by`；未知值回落按状态）。
    var boardGroup by remember {
        mutableStateOf(
            runCatching { BoardGroupBy.valueOf(state.repo.settings.kanbanGroupBy) }.getOrDefault(BoardGroupBy.PROJECT),
        )
    }
    var draggingId by remember { mutableStateOf<Long?>(null) }
    var dragOffset by remember { mutableStateOf(0f) }
    // 下拉刷新：本地库无远端可重拉，手势动画后重算当前快照（对齐 Flutter 列表页交互）。
    var refreshing by remember { mutableStateOf(false) }
    val pullScope = rememberCoroutineScope()
    val rowHeightPx = with(LocalDensity.current) { 64.dp.toPx() }

    val snapshot = state.repo.data
    // 项目视图聚合父项目 + 全部子孙项目任务（对齐 Flutter projectIdsWithDescendants）。
    val projectIds = remember(snapshot, spec.projectId) {
        val root = spec.projectId
        if (root == null) {
            emptySet()
        } else {
            setOf(root) + cn.wait.orbit.cmp.data.descendantProjectIds(state.repo.projects, root)
        }
    }
    val filtered = remember(snapshot, spec, options, projectIds) {
        TaskQuery.filter(state.repo.activeTasks, spec, options, projectIds)
    }
    val groups = remember(filtered, spec.quickView) {
        when (spec.quickView) {
            QuickView.UPCOMING -> TaskGrouping.groupPlanned(filtered)
            QuickView.DONE -> TaskGrouping.groupDoneByDay(filtered)
            else -> TaskGrouping.group(filtered)
        }
    }
    var collapsedGroups by remember(spec) { mutableStateOf(emptySet<String>()) }
    val openCount = remember(filtered) { filtered.count { !it.done } }

    OrbitGlassHeaderPage(
        header = {
            if (selectionMode) {
                SelectionHeader(
                    count = selectedIds.size,
                    onSelectAll = { selectedIds = filtered.map { it.id }.toSet() },
                    onExit = { selectionMode = false; selectedIds = emptySet() },
                )
            } else {
                OrbitPageHeader(
                    title = spec.title,
                    subtitle = when {
                        spec.projectId != null -> "${openCount} 项未完成"
                        spec.quickView == QuickView.DONE -> "${filtered.size} 项已完成"
                        else -> "${openCount} 项未完成 · ${filtered.size} 项总计"
                    },
                    onBack = if (state.canGoBack) ({ state.back() }) else null,
                    actions = {
                        if (showViewMenu) {
                            OrbitIconButton(OrbitIconName.layers, "视图菜单", onClick = {
                                overlay.show {
                                    OrbitSheet(title = "切换视图", onDismiss = overlay::dismiss) {
                                        QuickView.entries.forEach { view ->
                                            OrbitActionRow(
                                                icon = view.icon,
                                                title = view.label,
                                                trailing = if (view == (spec.quickView ?: QuickView.TODAY)) "✓" else null,
                                                onClick = {
                                                    overlay.dismiss()
                                                    onSelectView?.invoke(view)
                                                },
                                            )
                                        }
                                    }
                                }
                            })
                        }
                        OrbitIconButton(OrbitIconName.ellipsis, "列表选项", onClick = {
                            showListMenu(
                                state, overlay, spec, options, { options = it },
                                viewMode = viewMode,
                                onViewMode = {
                                    viewMode = it
                                    spec.projectId?.let { projectId ->
                                        state.repo.setProjectViewMode(projectId, it)
                                    } ?: state.repo.updateSettings { settings ->
                                        settings.copy(taskViewMode = it.name)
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
                            )
                        })
                    },
                )
            }
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
                FilterChips(
                    state = state,
                    options = options,
                    onChange = { options = it },
                    showCompletedToggle = spec.quickView != QuickView.DONE,
                )
                if (spec.quickView != QuickView.DONE && spec.quickView != QuickView.UPCOMING) {
                    TodayStrip(
                        tasks = state.repo.activeTasks,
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
                Box(modifier = Modifier.weight(1f)) {
                    if (viewMode == TaskViewMode.MATRIX) {
                        EisenhowerMatrixBoard(
                            state = state,
                            tasks = filtered,
                            modifier = Modifier.fillMaxSize(),
                        )
                        return@Box
                    }
                    if (viewMode == TaskViewMode.BOARD) {
                        TaskBoardView(
                            state = state,
                            tasks = filtered,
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
                        return@Box
                    }
                    if (viewMode == TaskViewMode.TABLE) {
                        TaskTableView(
                            state = state,
                            tasks = filtered,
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
                        return@Box
                    }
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
                        color = OrbitTheme.colors.accent,
                    ) {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(
                            // 卡片列表左右 12 留白（对齐 Flutter cardListPadding）。
                            start = 12.dp,
                            end = 12.dp,
                            top = 4.dp,
                            bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
                        ),
                    ) {
                        groups.forEach { group ->
                            val collapsed = group.title in collapsedGroups
                            item(key = "h-${group.title}") {
                                Row(
                                    modifier = Modifier
                                        .padding(start = 4.dp, end = 4.dp, top = 12.dp, bottom = 6.dp)
                                        .clickable {
                                            collapsedGroups = if (collapsed) {
                                                collapsedGroups - group.title
                                            } else {
                                                collapsedGroups + group.title
                                            }
                                        },
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        (if (collapsed) "▸ " else "▾ ") + group.title,
                                        color = if (group.title == "逾期" || group.title == "先前") {
                                            OrbitTheme.colors.destructive
                                        } else {
                                            OrbitTheme.colors.secondaryText
                                        },
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Spacer(Modifier.weight(1f))
                                    if (group.title == "逾期") {
                                        Text(
                                            "全部顺延",
                                            color = OrbitTheme.colors.accent,
                                            fontSize = 12.sp,
                                            modifier = Modifier
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(OrbitTheme.colors.accent.copy(alpha = 0.10f))
                                                .clickable {
                                                    state.undoable("已顺延 ${group.tasks.size} 项") {
                                                        state.repo.postponeOverdue(group.tasks.map { it.id })
                                                    }
                                                }
                                                .padding(horizontal = 8.dp, vertical = 3.dp),
                                        )
                                        Spacer(Modifier.width(8.dp))
                                    }
                                    Text("${group.tasks.size}", color = OrbitTheme.colors.deactivatedText, fontSize = 12.sp)
                                }
                            }
                            if (collapsed) return@forEach
                            itemsIndexed(group.tasks, key = { _, task -> task.id }) { index, task ->
                                SwipeableTaskRow(
                                    state = state,
                                    task = task,
                                    edge = OrbitCardEdge.of(index, group.tasks.size),
                                    showDetail = state.repo.settings.showDetail,
                                    showTags = state.repo.settings.showTags,
                                    modifier = if (draggingId == task.id) {
                                        Modifier.offset { IntOffset(0, dragOffset.roundToInt()) }.zIndex(1f)
                                    } else {
                                        Modifier
                                    },
                                    trailing = if (options.sortKey == SortKey.MANUAL && !selectionMode) {
                                        {
                                            Box(
                                                modifier = Modifier
                                                    .size(40.dp)
                                                    .pointerInput(task.id, filtered) {
                                                        detectDragGesturesAfterLongPress(
                                                            onDragStart = {
                                                                draggingId = task.id
                                                                dragOffset = 0f
                                                            },
                                                            onDrag = { change, amount ->
                                                                change.consume()
                                                                dragOffset += amount.y
                                                            },
                                                            onDragEnd = {
                                                                val from = filtered.indexOfFirst { it.id == task.id }
                                                                val delta = (dragOffset / rowHeightPx).roundToInt()
                                                                val to = (from + delta).coerceIn(0, filtered.lastIndex)
                                                                if (from >= 0 && to != from) {
                                                                    val ids = filtered.map { it.id }.toMutableList()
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
                                                OrbitIcon(OrbitIconName.arrowUpDown, OrbitTheme.colors.deactivatedText, size = 16.dp)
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
                            item(key = "gap-${group.title}") { Spacer(Modifier.height(12.dp)) }
                        }
                        if (groups.isEmpty()) {
                            val hasActiveFilter = options.keyword.isNotBlank() ||
                                options.priorityFilter.isNotEmpty() ||
                                options.labelFilter.isNotEmpty() ||
                                options.statusFilter.isNotEmpty()
                            item(key = "empty") {
                                OrbitEmptyState(
                                    icon = if (spec.quickView == QuickView.DONE) OrbitIconName.checkCircle2 else OrbitIconName.listTodo,
                                    title = if (spec.quickView == QuickView.DONE) "还没有已完成任务" else "这里还没有任务",
                                    hint = "点击右下角 + 快速添加",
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
                    if (selectionMode) {
                        SelectionActionBar(
                            // 内容铺到屏底后多选操作条需自己让开悬浮底栏（与 Flutter 多选操作
                            // 位于底栏之上同口径），否则会被玻璃底栏盖住。
                            modifier = Modifier
                                .align(Alignment.BottomCenter)
                                .padding(bottom = orbitBottomNavClearance(extra = 8.dp)),
                            onComplete = {
                                state.undoable("已完成 ${selectedIds.size} 项") {
                                    selectedIds.forEach { id -> state.repo.setStatus(id, TaskStatus.DONE) }
                                }
                                selectionMode = false
                                selectedIds = emptySet()
                            },
                            onDelete = {
                                val count = selectedIds.size
                                state.undoable("已删除 $count 项") {
                                    selectedIds.forEach { id -> state.repo.softDelete(id) }
                                }
                                selectionMode = false
                                selectedIds = emptySet()
                            },
                            onMore = {
                                showBatchActions(state, overlay, selectedIds) {
                                    selectionMode = false
                                    selectedIds = emptySet()
                                }
                            },
                        )
                    }
                }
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

@Composable
private fun SelectionActionBar(
    onComplete: () -> Unit,
    onDelete: () -> Unit,
    onMore: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp)
            .clip(OrbitShapes.medium)
            .background(colors.surfaceElevated)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        BulkAction("完成", OrbitIconName.checkCircle2, colors.accent, onClick = onComplete, modifier = Modifier.weight(1f))
        BulkAction("删除", OrbitIconName.trash2, colors.destructive, onClick = onDelete, modifier = Modifier.weight(1f))
        BulkAction("更多", OrbitIconName.ellipsis, colors.bodyText, onClick = onMore, modifier = Modifier.weight(1f))
    }
}

@Composable
private fun BulkAction(
    label: String,
    icon: OrbitIconName,
    tint: androidx.compose.ui.graphics.Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(tint.copy(alpha = 0.10f))
            .padding(vertical = 10.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(icon, tint, size = 18.dp)
        Spacer(Modifier.width(6.dp))
        Text(label, color = tint, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun FilterChips(
    state: OrbitAppState,
    options: TaskListOptions,
    onChange: (TaskListOptions) -> Unit,
    showCompletedToggle: Boolean,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (showCompletedToggle) {
            OrbitChip(
                if (options.hideCompleted) "未完成" else "全部",
                selected = options.hideCompleted,
                onClick = { onChange(options.copy(hideCompleted = !options.hideCompleted)) },
            )
        }
        listOf(
            TaskStatus.PENDING to "待办",
            TaskStatus.DOING to "进行中",
            TaskStatus.DONE to "已完成",
        ).forEach { (status, label) ->
            OrbitChip(
                label,
                selected = status in options.statusFilter,
                onClick = {
                    val next = if (status in options.statusFilter) {
                        options.statusFilter - status
                    } else {
                        options.statusFilter + status
                    }
                    onChange(
                        options.copy(
                            statusFilter = next,
                            hideCompleted = if (TaskStatus.DONE in next) false else options.hideCompleted,
                        ),
                    )
                },
            )
        }
        (3..5).forEach { level ->
            OrbitChip(
                "P$level",
                selected = level in options.priorityFilter,
                onClick = {
                    val next = if (level in options.priorityFilter) {
                        options.priorityFilter - level
                    } else {
                        options.priorityFilter + level
                    }
                    onChange(options.copy(priorityFilter = next))
                },
                dotColor = hexColor(cn.wait.orbit.cmp.data.Priority.color(level)),
            )
        }
        state.repo.labels.forEach { label ->
            OrbitChip(
                label.title,
                selected = label.id in options.labelFilter,
                onClick = {
                    val next = if (label.id in options.labelFilter) {
                        options.labelFilter - label.id
                    } else {
                        options.labelFilter + label.id
                    }
                    onChange(options.copy(labelFilter = next))
                },
                dotColor = hexColor(label.hexColor),
            )
        }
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
) {
    overlay.show {
        OrbitSheet(title = "列表选项", onDismiss = overlay::dismiss) {
            Text("视图", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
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
            Text("排序", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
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
                    title = if (options.hideCompleted) "显示已完成" else "隐藏已完成",
                    onClick = {
                        onChange(options.copy(hideCompleted = !options.hideCompleted))
                        overlay.dismiss()
                    },
                    trailing = null,
                )
            }
            OrbitDivider()
            Text("显示", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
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
            OrbitActionRow(
                icon = OrbitIconName.filter,
                title = "保存为筛选器",
                onClick = {
                    overlay.dismiss()
                    showTextInputSheet(overlay, "保存筛选器", "", "筛选器名称") { name ->
                        if (name.isNotBlank()) {
                            state.repo.createSavedFilter(
                                name,
                                TaskQuery.savedConditionsFromList(spec, options),
                            )
                            state.showToast("已保存筛选器「$name」")
                        }
                    }
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.filter,
                title = "清除筛选",
                onClick = {
                    onChange(
                        options.copy(
                            priorityFilter = emptySet(),
                            labelFilter = emptySet(),
                            statusFilter = emptySet(),
                            keyword = "",
                        ),
                    )
                    overlay.dismiss()
                },
                trailing = null,
            )
        }
    }
}
