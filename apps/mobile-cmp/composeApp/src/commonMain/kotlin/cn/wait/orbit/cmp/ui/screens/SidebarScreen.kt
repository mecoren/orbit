package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.buildProjectTree
import cn.wait.orbit.cmp.data.flattenProjectTree
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.planProjectIndent
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.Text

/**
 * 清单首页：9 个快捷视图 + 功能入口 + 项目树 + 已归档入口。
 *
 * 项目树口径对齐 Flutter：父在前、子紧随；有子项目的行渲染折叠箭头（会话内
 * 记忆，不落盘）。改层级有两个等价入口——行上横向拖动（右 = 移入上一可见项，
 * 左 = 移出上一层）与行尾 ⋮ 菜单的显式项；父级候选会排除自身与全部后代。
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
    val activeTasks = state.repo.activeTasks
    val counts = remember(activeTasks, today) {
        TaskQuery.countAll(quickViews, activeTasks, today.epochDay())
    }
    val triageCount = remember(activeTasks) { activeTasks.count { it.projectId == null && !it.done } }
    val reviewCount = remember(state.repo.tasksRevision, state.repo.projectsRevision) { state.repo.projectsDueForReview().size }

    fun applyIndent(project: Project, moveRight: Boolean) {
        val plan = planProjectIndent(visibleProjects, project.id, moveRight) ?: run {
            state.showToast(if (moveRight) "已是第一项，没有可移入的上级" else "已在最外层，无法再移出")
            return
        }
        if (plan.newParentId == project.parentId) return
        state.repo.moveProjectToParent(project.id, plan.newParentId)
        state.showToast(if (plan.nested) "已移入上一项" else "已移出上一层")
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "循迹",
            subtitle = "${today.month.number}月${today.day}日 ${today.weekdayText()}",
            // 对齐 Flutter 清单根页：OS4 居中折叠栏（标题+日期居中、两侧 44dp
            // 裸图标槽）——左端云同步状态，右端仅设置入口（搜索在列表功能行里）。
            os4 = true,
            leading = {
                val syncConfig = state.repo.settings.syncConfig
                OrbitIconButton(
                    OrbitIconName.repeat,
                    if (syncConfig.lastError != null) "云同步（最近同步失败）" else "云同步",
                    tint = if (syncConfig.lastError != null) OrbitTheme.colors.destructive else OrbitTheme.colors.secondaryText,
                    compact = true,
                    onClick = { state.navigate(Screen.SyncSettings) },
                )
            },
            actions = {
                OrbitIconButton(OrbitIconName.settings, "设置", onClick = {
                    state.selectModule(NavModule.SETTINGS)
                }, compact = true)
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 8.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "quick-views") {
                OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                    quickViews.forEachIndexed { index, view ->
                        QuickViewRow(
                            view = view,
                            count = counts[view] ?: 0,
                            onClick = {
                                state.openTaskList(
                                    TaskListSpec(
                                        title = view.label,
                                        quickView = view,
                                        showCompletedDefault = view == QuickView.DONE,
                                    ),
                                )
                            },
                        )
                        if (index != quickViews.lastIndex) OrbitDivider(modifier = Modifier.padding(start = 52.dp))
                    }
                }
            }
            item(key = "features") {
                OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                    OrbitActionRow(
                        icon = OrbitIconName.inbox,
                        title = "未分组",
                        subtitle = "$triageCount 项待归入项目",
                        onClick = {
                            state.openTaskList(
                                TaskListSpec(title = "未分组", ungrouped = true),
                            )
                        },
                        trailing = null,
                    )
                    OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.search,
                        title = "搜索",
                        onClick = { state.selectModule(NavModule.SEARCH) },
                        trailing = null,
                    )
                    OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.filter,
                        title = "筛选器",
                        subtitle = "${state.repo.savedFilters.size} 个已保存",
                        onClick = { state.navigate(Screen.SavedFilters) },
                        trailing = null,
                    )
                    OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.listTodo,
                        title = "收件箱分诊",
                        subtitle = "$triageCount 项待分诊",
                        onClick = { state.navigate(Screen.Triage) },
                        trailing = null,
                    )
                    OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.calendarCheck,
                        title = "项目回顾",
                        subtitle = if (reviewCount == 0) null else "$reviewCount 个项目待回顾",
                        onClick = { state.navigate(Screen.ReviewCenter()) },
                        trailing = null,
                    )
                    OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.archive,
                        title = "回收站",
                        onClick = { state.selectModule(NavModule.TRASH) },
                        trailing = "${state.repo.trashTasks.size}",
                    )
                }
            }
            item(key = "project-label") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OrbitSectionLabel("项目", modifier = Modifier.weight(1f))
                    Text(
                        "新建",
                        color = OrbitTheme.colors.accent,
                        fontSize = 12.sp,
                        modifier = Modifier.clickable { state.navigate(Screen.ProjectEdit(null)) },
                    )
                }
            }
            item(key = "projects") {
                OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                    if (projects.isEmpty()) {
                        Text(
                            "还没有项目，点击「新建」创建第一个。",
                            color = OrbitTheme.colors.secondaryText,
                            fontSize = 13.sp,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                        )
                    }
                    projects.forEachIndexed { index, node ->
                        val project = node.project
                        ProjectRow(
                            state = state,
                            project = project,
                            indent = node.depth * 20,
                            collapsed = project.id in collapsed,
                            hasChildren = node.hasChildren,
                            onToggleCollapse = {
                                collapsed = if (project.id in collapsed) collapsed - project.id else collapsed + project.id
                            },
                            onIndent = { moveRight -> applyIndent(project, moveRight) },
                            onClick = {
                                state.openTaskList(
                                    TaskListSpec(title = project.title, projectId = project.id),
                                )
                            },
                            onMenu = {
                                showProjectActions(
                                    state,
                                    overlay,
                                    project,
                                    canIndent = planProjectIndent(visibleProjects, project.id, true) != null,
                                    canOutdent = planProjectIndent(visibleProjects, project.id, false) != null,
                                    onIndent = { moveRight -> applyIndent(project, moveRight) },
                                )
                            },
                        )
                        if (index != projects.lastIndex) OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    }
                    if (projects.isNotEmpty()) OrbitDivider(modifier = Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.plus,
                        title = "新建项目",
                        onClick = { state.navigate(Screen.ProjectEdit(null)) },
                        trailing = null,
                    )
                }
            }
            if (archived.isNotEmpty()) {
                item(key = "archived") {
                    OrbitCardBox(
                        padding = PaddingValues(vertical = 4.dp),
                    ) {
                        OrbitActionRow(
                            icon = OrbitIconName.archive,
                            title = "已归档",
                            onClick = {
                                overlay.show {
                                    OrbitSheet(title = "已归档项目", onDismiss = overlay::dismiss) {
                                        archived.forEach { project ->
                                            OrbitActionRow(
                                                icon = OrbitIconName.folder,
                                                title = project.title,
                                                onClick = {
                                                    state.repo.restoreProject(project.id)
                                                    overlay.dismiss()
                                                    state.showToast("已恢复项目")
                                                },
                                                trailing = "恢复",
                                                iconTint = hexColor(project.hexColor),
                                            )
                                        }
                                    }
                                }
                            },
                            trailing = "${archived.size}",
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun QuickViewRow(view: QuickView, count: Int, onClick: () -> Unit) {
    val colors = OrbitTheme.colors
    val tint = when (view) {
        QuickView.MY_DAY -> hexColor("#F59E0B")
        QuickView.TODAY -> colors.accent
        QuickView.UPCOMING -> hexColor("#3B82F6")
        QuickView.NEXT_7_DAYS -> hexColor("#8B5CF6")
        QuickView.ALL -> colors.secondaryText
        QuickView.OPEN -> hexColor("#6B7280")
        QuickView.DONE -> colors.success
        QuickView.FAVORITE -> hexColor("#FACC15")
        QuickView.NO_DATE -> hexColor("#9CA3AF")
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(28.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(tint.copy(alpha = 0.12f)),
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(view.icon, tint, size = 16.dp)
        }
        Spacer(Modifier.width(12.dp))
        Text(view.label, color = colors.bodyText, fontSize = 14.sp, modifier = Modifier.weight(1f))
        if (count > 0) {
            Text(count.toString(), color = colors.secondaryText, fontSize = 12.sp)
        }
        Spacer(Modifier.width(6.dp))
        OrbitIcon(OrbitIconName.chevronRight, colors.deactivatedText, size = 14.dp)
    }
}

@Composable
private fun ProjectRow(
    state: OrbitAppState,
    project: Project,
    indent: Int,
    collapsed: Boolean,
    hasChildren: Boolean,
    onToggleCollapse: () -> Unit,
    onIndent: (Boolean) -> Unit,
    onClick: () -> Unit,
    onMenu: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val reparentPx = with(LocalDensity.current) { 48.dp.toPx() }
    var dragDx by remember(project.id) { mutableStateOf(0f) }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .pointerInput(project.id) {
                detectHorizontalDragGestures(
                    onDragStart = { dragDx = 0f },
                    onDragCancel = { dragDx = 0f },
                    onHorizontalDrag = { change, amount ->
                        change.consume()
                        dragDx += amount
                    },
                    onDragEnd = {
                        if (kotlin.math.abs(dragDx) >= reparentPx) onIndent(dragDx > 0)
                        dragDx = 0f
                    },
                )
            }
            .clickable(onClick = onClick)
            .padding(start = 8.dp + indent.dp, end = 8.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // 折叠箭头：仅父节点渲染；叶子留等宽占位保持图标列对齐。
        Box(
            modifier = Modifier
                .size(20.dp)
                .then(if (hasChildren) Modifier.clickable(onClick = onToggleCollapse) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            if (hasChildren) {
                OrbitIcon(
                    if (collapsed) OrbitIconName.chevronRight else OrbitIconName.chevronDown,
                    colors.secondaryText,
                    size = 14.dp,
                )
            }
        }
        Spacer(Modifier.width(4.dp))
        Box(
            modifier = Modifier
                .size(10.dp)
                .clip(CircleShape)
                .background(hexColor(project.hexColor)),
        )
        Spacer(Modifier.width(12.dp))
        Text(
            project.title,
            color = colors.bodyText,
            fontSize = 14.sp,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        val count = state.repo.openCount(project.id)
        if (count > 0) {
            Text(count.toString(), color = colors.secondaryText, fontSize = 12.sp)
        }
        OrbitIconButton(OrbitIconName.ellipsis, "项目操作", onClick = onMenu, size = 16.dp)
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
                    state.repo.archiveProject(project.id)
                    overlay.dismiss()
                    state.showToast("已归档项目")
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
                        showConfirm(
                            overlay,
                            "无法删除",
                            "项目下还有 ${state.repo.openCount(project.id)} 项未完成任务，请先完成或移动它们。",
                            "知道了",
                            false,
                        ) {}
                    } else {
                        showConfirm(overlay, "删除项目", "项目将被删除，任务会移出项目（不会删除）。", "删除", true) {
                            val before = state.repo.data
                            if (state.repo.deleteProject(project.id)) {
                                overlay.dismiss()
                                state.showToast("已删除项目", "撤销") { state.repo.restore(before) }
                            }
                        }
                    }
                },
                trailing = null,
            )
        }
    }
}
