package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import cn.wait.orbit.cmp.core.theme.OrbitMyDayAmber
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.buildProjectTree
import cn.wait.orbit.cmp.data.flattenProjectTree
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.OrbitHapticAction
import cn.wait.orbit.cmp.data.planProjectIndent
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCardSegment
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPageHeaderHeight
import cn.wait.orbit.cmp.ui.components.OrbitPullToRefreshTexts
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitCombinedClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.orbitVerticalScrollBar
import cn.wait.orbit.cmp.ui.components.segmentShape
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showSyncInfoSheet
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.round
import top.yukonga.miuix.kmp.basic.PullToRefresh
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/**
 * 清单首页：9 个快捷视图 + 4 个功能入口 + 项目树 + 已归档 + 未分组。
 *
 * 版式对齐 Flutter `sidebar_screen.dart`：快捷/功能/项目/已归档/未分组各自成卡
 * （12 外缘 + 分段描边）；项目行 = 缩进 + 折叠箭头 + 彩色 Folder 图标 + 16/500
 * 标题 + 待回顾琥珀点 + 计数徽标 + 拖拽把手，行上横向拖动改层级、把手垂直
 * 拖动重排；新建项目为项目卡末段。未分组为独立单段卡；收件箱分诊入口在任务
 * 列表 ⋮ 菜单（对齐 Flutter）。
 */
@Composable
fun SidebarScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val today = todayLocal()
    val quickViews = QuickView.entries
    var collapsed by remember { mutableStateOf<Set<Long>>(emptySet()) }
    val projectTree = remember(state.repo.projectsRevision) {
        buildProjectTree(state.repo.sortedProjects())
    }
    val visibleProjects = remember(projectTree, collapsed) {
        flattenProjectTree(projectTree) { it in collapsed }
    }
    val projects = visibleProjects
    val archived = state.repo.archivedProjects
    val counts = remember(state.repo.tasksRevision, state.repo.projectsRevision, today) {
        state.repo.quickViewCounts(quickViews, today.epochDay())
    }
    val ungroupedCount = remember(state.repo.tasksRevision, state.repo.projectsRevision) {
        state.repo.ungroupedOpenCount()
    }
    val reviewIds = remember(state.repo.projectsRevision) {
        state.repo.projectsDueForReview().map { it.id }.toSet()
    }
    val trashCount = state.repo.trashTasks.size
    val pullScope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val sidebarListState = rememberLazyListState()
    cn.wait.orbit.cmp.ui.components.OrbitTopBarScrollEffect { sidebarListState.animateScrollToItem(0) }

    fun applyIndent(project: Project, moveRight: Boolean) {
        val plan = planProjectIndent(visibleProjects, project.id, moveRight) ?: run {
            state.showToast(if (moveRight) "已是第一项，没有可移入的上级" else "已在最外层，无法再移出")
            return
        }
        if (plan.newParentId == project.parentId) return
        state.repo.moveProjectToParent(project.id, plan.newParentId)
        state.showToast(if (plan.nested) "已移入上一项" else "已移出上一层")
    }

    fun moveProjectBy(projectId: Long, delta: Int) {
        val order = visibleProjects.map { it.project.id }.toMutableList()
        val from = order.indexOf(projectId)
        if (from < 0 || delta == 0) return
        val to = (from + delta).coerceIn(0, order.lastIndex)
        if (to == from) return
        order.removeAt(from)
        order.add(to, projectId)
        state.repo.reorderProjects(order)
    }

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "循迹",
            subtitle = "${today.month.number}月${today.day}日 ${today.weekdayText()}",
            // 对齐 Flutter 清单根页：OS4 居中折叠栏（标题+日期居中、两侧 44dp
            // 裸图标槽）——左端云同步状态，右端仅设置入口（搜索在列表功能行里）。
            os4 = true,
            leading = {
                val syncConfig = state.repo.settings.syncConfig
                val ready = syncConfig.serverUrl.isNotBlank() &&
                    state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked
                OrbitIconButton(
                    OrbitIconName.cloud,
                    when {
                        syncConfig.lastError != null -> "云同步（最近同步失败）"
                        !ready && syncConfig.serverUrl.isNotBlank() -> "云同步（已锁定）"
                        else -> "云同步"
                    },
                    tint = if (syncConfig.lastError != null) OrbitTheme.colors.destructive else OrbitTheme.colors.secondaryText,
                    compact = true,
                    onClick = {
                        if (ready) showSyncInfoSheet(overlay, state) else state.navigate(Screen.SyncSettings)
                    },
                )
            },
            actions = {
                OrbitIconButton(OrbitIconName.settings, "设置", onClick = {
                    state.selectModule(NavModule.SETTINGS)
                }, tint = OrbitTheme.colors.titleText, compact = true)
            },
        )
        },
    ) {
        PullToRefresh(
            isRefreshing = refreshing,
            onRefresh = {
                if (!refreshing) {
                    refreshing = true
                    pullScope.launch {
                        runCatching { state.refreshData() }
                        delay(300)
                        refreshing = false
                    }
                }
            },
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = OrbitPageHeaderHeight + 8.dp),
            color = OrbitTheme.colors.accent,
            refreshTexts = OrbitPullToRefreshTexts,
        ) {
        val sidebarPadding = PaddingValues(
            // 卡片外缘左右 12（对齐 Flutter 侧栏卡片边距）。
            start = 12.dp,
            end = 12.dp,
            top = 56.dp + 8.dp,
            bottom = orbitBottomNavClearance(extra = 16.dp),
        )
        LazyColumn(
            state = sidebarListState,
            modifier = Modifier.fillMaxSize().orbitVerticalScrollBar(sidebarListState, sidebarPadding),
            contentPadding = sidebarPadding,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "quick-views") {
                Column {
                    quickViews.forEachIndexed { index, view ->
                        QuickViewRow(
                            view = view,
                            count = counts[view] ?: 0,
                            edge = OrbitCardEdge.of(index, quickViews.size),
                            onClick = { state.openQuickView(view) },
                        )
                    }
                }
            }
            item(key = "features") {
                // 对齐 Flutter 功能入口卡四行：搜索 / 筛选器 / 回顾 / 回收站
                // （未分组在下方独立单段卡，分诊在任务列表 ⋮ 菜单；完成历史入口在「更多」菜单）。
                val featureCount = 4
                Column {
                    SidebarFeatureRow(
                        icon = OrbitIconName.search,
                        title = "搜索",
                        badge = 0,
                        edge = OrbitCardEdge.of(0, featureCount),
                        onClick = { state.selectModule(NavModule.SEARCH) },
                    )
                    SidebarFeatureRow(
                        icon = OrbitIconName.filter,
                        title = "筛选器",
                        badge = 0,
                        edge = OrbitCardEdge.of(1, featureCount),
                        onClick = { state.navigate(Screen.SavedFilters) },
                    )
                    SidebarFeatureRow(
                        icon = OrbitIconName.calendarCheck,
                        title = "回顾",
                        badge = reviewIds.size,
                        edge = OrbitCardEdge.of(2, featureCount),
                        onClick = { state.navigate(Screen.ReviewCenter()) },
                    )
                    SidebarFeatureRow(
                        icon = OrbitIconName.trash2,
                        title = "回收站",
                        badge = trashCount,
                        edge = OrbitCardEdge.of(3, featureCount),
                        onClick = { state.selectModule(NavModule.TRASH) },
                    )
                }
            }
            item(key = "project-label") {
                OrbitSectionLabel("项目", modifier = Modifier.padding(start = 4.dp))
            }
            item(key = "projects") {
                // 项目行 + 末尾「新建项目」共拼一张卡（对齐 Flutter projectCardCount）。
                val projectCardCount = projects.size + 1
                Column(modifier = Modifier.fillMaxWidth()) {
                    projects.forEachIndexed { index, node ->
                        val project = node.project
                        ProjectRow(
                            state = state,
                            project = project,
                            indent = node.depth * 14,
                            collapsed = project.id in collapsed,
                            hasChildren = node.hasChildren,
                            count = state.repo.openCount(project.id),
                            reviewDue = project.id in reviewIds,
                            edge = OrbitCardEdge.of(index, projectCardCount),
                            onToggleCollapse = {
                                collapsed = if (project.id in collapsed) collapsed - project.id else collapsed + project.id
                            },
                            onIndent = { moveRight -> applyIndent(project, moveRight) },
                            onMoveBy = { delta -> moveProjectBy(project.id, delta) },
                            onClick = {
                                state.openTaskList(
                                    TaskListSpec(title = project.title, projectId = project.id),
                                )
                            },
                            onLongPress = {
                                val canIndent = planProjectIndent(visibleProjects, project.id, true) != null
                                val canOutdent = planProjectIndent(visibleProjects, project.id, false) != null
                                showProjectActions(
                                    state,
                                    overlay,
                                    project,
                                    canIndent = canIndent,
                                    canOutdent = canOutdent,
                                    onIndent = { moveRight -> applyIndent(project, moveRight) },
                                )
                            },
                        )
                    }
                    val newProjectEdge = OrbitCardEdge.of(projects.size, projectCardCount)
                    OrbitCardSegment(edge = newProjectEdge) {
                        NewProjectRow(
                            edge = newProjectEdge,
                            onClick = {
                            // 对齐 Flutter 侧栏新建：输入名称即创建（按现有项目数轮换 10 色预设），
                            // 颜色/上级/回顾周期后续可在编辑页继续调整。
                            showTextInputSheet(overlay, "新建项目", "", "项目名称") { name ->
                                val title = name.trim()
                                if (title.isNotEmpty()) {
                                    val palette = ProjectPaletteHexes
                                    val color = palette[state.repo.activeProjects.size % palette.size]
                                    state.repo.createProject(title, color)
                                    state.showToast("已新建项目「${title}」")
                                }
                            }
                        })
                    }
                }
            }
            if (archived.isNotEmpty()) {
                item(key = "archived-label") {
                    OrbitSectionLabel("已归档", modifier = Modifier.padding(start = 4.dp))
                }
                item(key = "archived") {
                    Column {
                        archived.forEachIndexed { index, project ->
                            val archivedEdge = OrbitCardEdge.of(index, archived.size)
                            OrbitCardSegment(edge = archivedEdge) {
                                ArchivedProjectRow(
                                    edge = archivedEdge,
                                    project = project,
                                    onClick = {
                                        state.openTaskList(
                                            TaskListSpec(title = project.title, projectId = project.id),
                                        )
                                    },
                                    onRestore = {
                                        showConfirm(
                                            overlay,
                                            "取消归档",
                                            "恢复后项目将回到侧栏列表。",
                                            "恢复",
                                            false,
                                        ) {
                                            state.repo.restoreProject(project.id)
                                            state.showToast("已恢复项目")
                                        }
                                    },
                                )
                            }
                        }
                    }
                }
            }
            item(key = "ungrouped") {
                SidebarFeatureRow(
                    icon = OrbitIconName.inbox,
                    title = "未分组",
                    badge = ungroupedCount,
                    edge = OrbitCardEdge.SINGLE,
                    onClick = {
                        state.openTaskList(
                            TaskListSpec(title = "未分组", ungrouped = true),
                        )
                    },
                )
            }
        }
        }
    }
}

@Composable
private fun QuickViewRow(
    view: QuickView,
    count: Int,
    edge: OrbitCardEdge,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    // 语义色对齐 Flutter QuickViewMeta.colorHex。
    val tint = when (view) {
        QuickView.MY_DAY -> hexColor("#F59E0B")
        QuickView.TODAY -> hexColor("#EF4444")
        QuickView.UPCOMING -> hexColor("#3B82F6")
        QuickView.NEXT_7_DAYS -> hexColor("#F59E0B")
        QuickView.ALL -> hexColor("#3B82F6")
        QuickView.OPEN -> hexColor("#F59E0B")
        QuickView.DONE -> hexColor("#22C55E")
        QuickView.FAVORITE -> hexColor("#8B5CF6")
        QuickView.NO_DATE -> hexColor("#6B7280")
    }
    // 对齐 Flutter 侧栏快捷行：彩色线性图标（22，无底色块）+ 16sp/500 标题 +
    // 计数灰底徽标 + 22 右箭头；九行共拼一张分段卡。R61：桌面悬停/焦点环与按压高光。
    val interaction = remember { MutableInteractionSource() }
    val shape = edge.segmentShape()
    OrbitCardSegment(edge = edge) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .clip(shape)
                .orbitPressHighlight(interaction, shape)
                .orbitHoverFocusRing(interaction, shape)
                .orbitClickable(onClick = onClick, interactionSource = interaction)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(view.icon, tint, size = 22.dp)
            Spacer(Modifier.width(16.dp))
            Text(
                view.label,
                color = colors.titleText,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f),
            )
            SidebarCountBadge(count)
            Spacer(Modifier.width(4.dp))
            OrbitIcon(OrbitIconName.chevronRight, colors.secondaryText, size = 22.dp)
        }
    }
}

/** 侧栏功能入口行（对齐 Flutter 侧栏功能卡）：22 次要色图标 + 16sp/500 标题 + 可选计数徽标 + 22 右箭头。 */
@Composable
private fun SidebarFeatureRow(
    icon: OrbitIconName,
    title: String,
    badge: Int,
    edge: OrbitCardEdge,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val shape = edge.segmentShape()
    OrbitCardSegment(edge = edge) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .clip(shape)
                .orbitPressHighlight(interaction, shape)
                .orbitHoverFocusRing(interaction, shape)
                .orbitClickable(onClick = onClick, interactionSource = interaction)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(icon, colors.secondaryText, size = 22.dp)
            Spacer(Modifier.width(16.dp))
            Text(
                title,
                color = colors.titleText,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f),
            )
            SidebarCountBadge(badge)
            Spacer(Modifier.width(4.dp))
            OrbitIcon(OrbitIconName.chevronRight, colors.secondaryText, size = 22.dp)
        }
    }
}

/** 侧栏计数徽标（对齐 Flutter CountBadge）：仅 >0 显示，灰底圆角 10、12sp 次要色。 */
@Composable
private fun SidebarCountBadge(count: Int) {
    if (count <= 0) return
    val colors = OrbitTheme.colors
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(colors.surfaceSecondary)
            .padding(horizontal = 8.dp, vertical = 2.dp),
    ) {
        Text(count.toString(), color = colors.secondaryText, fontSize = 12.sp, maxLines = 1)
    }
}

@Composable
private fun NewProjectRow(
    edge: OrbitCardEdge,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val shape = edge.segmentShape()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .orbitPressHighlight(interaction, shape)
            .orbitHoverFocusRing(interaction, shape)
            .orbitClickable(onClick = onClick, interactionSource = interaction)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(OrbitIconName.plus, colors.secondaryText, size = 22.dp)
        Spacer(Modifier.width(16.dp))
        Text("新建项目", color = colors.secondaryText, fontSize = 15.sp)
    }
}

@Composable
private fun ArchivedProjectRow(
    edge: OrbitCardEdge,
    project: Project,
    onClick: () -> Unit,
    onRestore: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val tint = if (project.hexColor.isBlank()) colors.accent else hexColor(project.hexColor)
    val interaction = remember { MutableInteractionSource() }
    val shape = edge.segmentShape()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(shape)
            .orbitPressHighlight(interaction, shape)
            .orbitHoverFocusRing(interaction, shape)
            .orbitClickable(onClick = onClick, interactionSource = interaction)
            .padding(start = 16.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(OrbitIconName.folder, tint, size = 22.dp)
        Spacer(Modifier.width(16.dp))
        Text(
            project.title,
            color = colors.secondaryText,
            fontSize = 15.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Text(
            "恢复",
            color = colors.accent,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onRestore)
                .padding(horizontal = 10.dp, vertical = 8.dp),
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ProjectRow(
    state: OrbitAppState,
    project: Project,
    indent: Int,
    collapsed: Boolean,
    hasChildren: Boolean,
    count: Int,
    reviewDue: Boolean,
    edge: OrbitCardEdge,
    onToggleCollapse: () -> Unit,
    onIndent: (Boolean) -> Unit,
    onMoveBy: (Int) -> Unit,
    onClick: () -> Unit,
    onLongPress: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val haptics = LocalHapticFeedback.current
    val density = LocalDensity.current
    val reparentPx = with(density) { 48.dp.toPx() }
    val rowPx = with(density) { 72.dp.toPx() }
    val folderTint = if (project.hexColor.isBlank()) colors.accent else hexColor(project.hexColor)
    var dragDx by remember(project.id) { mutableStateOf(0f) }
    var dragDy by remember(project.id) { mutableStateOf(0f) }
    var dragging by remember(project.id) { mutableStateOf(false) }
    val latestIndent by rememberUpdatedState(onIndent)
    val latestMoveBy by rememberUpdatedState(onMoveBy)
    val latestLongPress by rememberUpdatedState(onLongPress)
    val latestClick by rememberUpdatedState(onClick)
    val interaction = remember { MutableInteractionSource() }
    val shape = edge.segmentShape()

    OrbitCardSegment(
        edge = edge,
        modifier = Modifier
            .zIndex(if (dragging) 1f else 0f)
            .graphicsLayer {
                translationY = dragDy
                shadowElevation = if (dragging) with(density) { 6.dp.toPx() } else 0f
            },
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                // 横向拖动改层级（右移内嵌上一可见行、左移提升一级），纵向滚动归 LazyColumn。
                .pointerInput(project.id) {
                    detectHorizontalDragGestures(
                        onDragStart = { dragDx = 0f },
                        onDragCancel = { dragDx = 0f },
                        onHorizontalDrag = { change, amount ->
                            change.consume()
                            dragDx += amount
                        },
                        onDragEnd = {
                            if (abs(dragDx) >= reparentPx) latestIndent(dragDx > 0)
                            dragDx = 0f
                        },
                    )
                }
                .clip(shape)
                .orbitPressHighlight(interaction, shape)
                .orbitHoverFocusRing(interaction, shape)
                .orbitCombinedClickable(
                    onClick = { latestClick() },
                    onLongClick = {
                        performOrbitHaptic(haptics, OrbitHapticAction.LONG_PRESS)
                        latestLongPress()
                    },
                    interactionSource = interaction,
                )
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (indent > 0) Spacer(Modifier.width(indent.dp))
            // 折叠箭头（有子项目才有；点击只切折叠态，不触发行导航）
            if (hasChildren) {
                Box(
                    modifier = Modifier
                        .width(30.dp)
                        .height(48.dp)
                        .clickable(onClick = onToggleCollapse),
                    contentAlignment = Alignment.Center,
                ) {
                    OrbitIcon(
                        if (collapsed) OrbitIconName.chevronRight else OrbitIconName.chevronDown,
                        colors.secondaryText,
                        size = 22.dp,
                    )
                }
            } else {
                Spacer(Modifier.width(30.dp))
            }
            // 项目固定图标（folder）按项目自选色染色，无色回退 todoAccent
            OrbitIcon(OrbitIconName.folder, folderTint, size = 22.dp)
            Spacer(Modifier.width(12.dp))
            Text(
                project.title,
                color = colors.titleText,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (reviewDue) {
                Box(
                    modifier = Modifier
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(OrbitMyDayAmber)
                        .semantics { contentDescription = "待回顾" },
                )
                Spacer(Modifier.width(8.dp))
            }
            if (count > 0) {
                SidebarCountBadge(count)
                Spacer(Modifier.width(8.dp))
            }
            // 拖拽把手（仅把手可拖，行体点击/横向改层级不冲突）
            Box(
                modifier = Modifier
                    .width(30.dp)
                    .height(48.dp)
                    .pointerInput(project.id) {
                        detectDragGestures(
                            onDragStart = {
                                dragging = true
                                performOrbitHaptic(haptics, OrbitHapticAction.DRAG_START)
                            },
                            onDragCancel = {
                                dragging = false
                                dragDy = 0f
                            },
                            onDragEnd = {
                                val steps = if (rowPx > 0f) round(dragDy / rowPx).toInt() else 0
                                dragging = false
                                dragDy = 0f
                                if (steps != 0) latestMoveBy(steps)
                            },
                        ) { change, amount ->
                            change.consume()
                            dragDy += amount.y
                        }
                    }
                    .semantics { contentDescription = "拖动排序" },
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(OrbitIconName.gripVertical, colors.secondaryText, size = 22.dp)
            }
        }
    }
}

private fun showProjectActions(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    project: Project,
    canIndent: Boolean = false,
    canOutdent: Boolean = false,
    onIndent: (Boolean) -> Unit = {},
) {
    overlay.show {
        OrbitSheet(title = project.title, onDismiss = overlay::dismiss) {
            OrbitActionRow(
                icon = OrbitIconName.pencil,
                title = "编辑项目",
                onClick = {
                    overlay.dismiss()
                    state.navigate(Screen.ProjectEdit(project.id))
                },
                trailing = null,
            )
            // 改层级的显式入口：横向拖动是快捷手势，菜单项是等价可达路径。
            if (canIndent) {
                OrbitActionRow(
                    icon = OrbitIconName.chevronRight,
                    title = "移入上一项",
                    onClick = {
                        overlay.dismiss()
                        onIndent(true)
                    },
                    trailing = null,
                )
            }
            if (canOutdent) {
                OrbitActionRow(
                    icon = OrbitIconName.chevronLeft,
                    title = "移出上一层",
                    onClick = {
                        overlay.dismiss()
                        onIndent(false)
                    },
                    trailing = null,
                )
            }
            OrbitActionRow(
                icon = OrbitIconName.plus,
                title = "新建子项目",
                onClick = {
                    overlay.dismiss()
                    state.navigate(Screen.ProjectEdit(null, parentId = project.id))
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.archive,
                title = "归档项目",
                onClick = {
                    overlay.dismiss()
                    showConfirm(
                        overlay,
                        "归档项目",
                        "归档后项目将从侧栏隐藏，可在「已归档」中恢复。",
                        "归档",
                        false,
                    ) {
                        state.repo.archiveProject(project.id)
                        state.showToast("已归档项目")
                    }
                },
                trailing = null,
            )
            OrbitDivider()
            OrbitActionRow(
                icon = OrbitIconName.trash2,
                title = "删除项目",
                danger = true,
                onClick = {
                    if (state.repo.openCount(project.id) > 0) {
                        overlay.dismiss()
                        showConfirm(
                            overlay,
                            "无法删除",
                            "项目下还有 ${state.repo.openCount(project.id)} 项未完成任务，请先完成或移动它们。",
                            "知道了",
                            false,
                        ) {}
                    } else {
                        overlay.dismiss()
                        showConfirm(overlay, "删除项目", "项目将被删除，任务会移出项目（不会删除）。", "删除", true) {
                            val before = state.repo.data
                            if (state.repo.deleteProject(project.id)) {
                                overlay.dismiss()
                                state.recordUndoable("已删除项目", before)
                            }
                        }
                    }
                },
                trailing = null,
            )
        }
    }
}
