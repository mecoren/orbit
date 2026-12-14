package cn.wait.orbit.cmp.ui.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.orbitIconVector
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitFab
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.screens.AboutScreen
import cn.wait.orbit.cmp.ui.screens.ChangelogDetailScreen
import cn.wait.orbit.cmp.ui.screens.ChangelogScreen
import cn.wait.orbit.cmp.ui.screens.LicenseDetailScreen
import cn.wait.orbit.cmp.ui.screens.LicenseListScreen
import cn.wait.orbit.cmp.ui.screens.OssComponentsScreen
import cn.wait.orbit.cmp.ui.screens.OssDetailScreen
import cn.wait.orbit.cmp.ui.screens.AppearanceScreen
import cn.wait.orbit.cmp.ui.screens.BackupScreen
import cn.wait.orbit.cmp.ui.screens.CalendarScreen
import cn.wait.orbit.cmp.ui.screens.DetailScreen
import cn.wait.orbit.cmp.ui.screens.DiagnosticsScreen
import cn.wait.orbit.cmp.ui.screens.StorageCleanupScreen
import cn.wait.orbit.cmp.ui.screens.LabelManagerScreen
import cn.wait.orbit.cmp.ui.screens.MatrixScreen
import cn.wait.orbit.cmp.ui.screens.NavModulesScreen
import cn.wait.orbit.cmp.ui.screens.QuickActionsScreen
import cn.wait.orbit.cmp.ui.screens.NotificationHistoryScreen
import cn.wait.orbit.cmp.ui.screens.ProjectEditScreen
import cn.wait.orbit.cmp.ui.screens.ReviewCenterScreen
import cn.wait.orbit.cmp.ui.screens.SavedFiltersScreen
import cn.wait.orbit.cmp.ui.screens.SearchScreen
import cn.wait.orbit.cmp.ui.screens.SyncConflictsScreen
import cn.wait.orbit.cmp.ui.screens.TriageScreen
import cn.wait.orbit.cmp.ui.screens.SettingsScreen
import cn.wait.orbit.cmp.ui.screens.SidebarScreen
import cn.wait.orbit.cmp.ui.screens.StatsScreen
import cn.wait.orbit.cmp.ui.screens.SyncSettingsScreen
import cn.wait.orbit.cmp.ui.screens.TaskListScreen
import cn.wait.orbit.cmp.ui.screens.TemplateManagerScreen
import cn.wait.orbit.cmp.ui.screens.TodayScreen
import cn.wait.orbit.cmp.ui.screens.TrashScreen
import cn.wait.orbit.cmp.ui.screens.YearOverviewScreen
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.ui.sheets.showTemplatesForQuickAdd
import top.yukonga.miuix.kmp.basic.Badge
import top.yukonga.miuix.kmp.basic.FloatingNavigationBar
import top.yukonga.miuix.kmp.basic.FloatingNavigationBarItem
import top.yukonga.miuix.kmp.basic.NavigationRail
import top.yukonga.miuix.kmp.basic.NavigationRailItem
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text

/**
 * 主壳：Miuix Scaffold + 底部导航（启用模块前 4）+ 全局 FAB。
 *
 * 详情页隐藏底栏与 FAB（对齐 Flutter `/todo/:id` 全屏口径）；其余页面
 * 共享同一底栏，切模块保留各自页面栈。
 */
@Composable
fun HomeShell(state: OrbitAppState) {
    // 平板/桌面断点（对齐 Flutter OrbitBreakpoints 840）：常驻侧边导航轨，
    // 手机端保留悬浮底栏；侧栏/底栏共享同一模块状态与页面栈。
    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        HomeShellScaffold(state, wideLayout = maxWidth >= 840.dp)
    }
}

@Composable
private fun HomeShellScaffold(state: OrbitAppState, wideLayout: Boolean) {
    val overlay = LocalOverlay.current
    val current = state.currentScreen
    // 底栏/FAB 只留模块根页与页签栈内页面；设置子页与详情全屏（对齐 Flutter 根级推入）。
    val showChrome = current.showsModuleChrome()

    Scaffold(
        containerColor = OrbitTheme.colors.background,
        bottomBar = {
            if (showChrome && !wideLayout) {
                OrbitBottomNav(
                    state = state,
                    onMore = { showMoreSheet(state, overlay) },
                )
            }
        },
        floatingActionButton = {
            if (showChrome) {
                Box(modifier = Modifier.padding(end = 8.dp, bottom = 8.dp)) {
                    OrbitFab(
                        onClick = { showQuickAdd(state, overlay) },
                        onLongClick = { showTemplatesForQuickAdd(state, overlay) },
                    )
                }
            }
        },
    ) { padding ->
        Row(modifier = Modifier.fillMaxSize().padding(padding)) {
            if (showChrome && wideLayout) {
                OrbitNavigationRail(
                    state = state,
                    onMore = { showMoreSheet(state, overlay) },
                )
            }
            Box(modifier = Modifier.weight(1f).fillMaxSize()) {
                when (val screen = current) {
                    Screen.Today -> TodayScreen(state)
                    Screen.Sidebar -> SidebarScreen(state)
                    Screen.Calendar -> CalendarScreen(state)
                    Screen.Matrix -> MatrixScreen(state)
                    Screen.Stats -> StatsScreen(state)
                    Screen.Search -> SearchScreen(state)
                    Screen.Trash -> TrashScreen(state)
                    Screen.Settings -> SettingsScreen(state)
                    Screen.Appearance -> AppearanceScreen(state)
                    Screen.Labels -> LabelManagerScreen(state)
                    Screen.Templates -> TemplateManagerScreen(state)
                    Screen.NavModules -> NavModulesScreen(state)
                    Screen.QuickActions -> QuickActionsScreen(state)
                    Screen.Diagnostics -> DiagnosticsScreen(state)
                    Screen.StorageCleanup -> StorageCleanupScreen(state)
                    Screen.About -> AboutScreen(state)
                    Screen.Changelog -> ChangelogScreen(state)
                    is Screen.ChangelogDetail -> ChangelogDetailScreen(state, screen.version)
                    Screen.OssComponents -> OssComponentsScreen(state)
                    is Screen.OssDetail -> OssDetailScreen(state, screen.name)
                    Screen.Licenses -> LicenseListScreen(state)
                    is Screen.LicenseDetail -> LicenseDetailScreen(state, screen.spdx)
                    Screen.NotificationHistory -> NotificationHistoryScreen(state)
                    Screen.SavedFilters -> SavedFiltersScreen(state)
                    Screen.Triage -> TriageScreen(state)
                    Screen.SyncSettings -> SyncSettingsScreen(state)
                    Screen.SyncConflicts -> SyncConflictsScreen(state)
                    Screen.Backup -> BackupScreen(state)
                    is Screen.TaskList -> TaskListScreen(state, screen.spec)
                    is Screen.Detail -> DetailScreen(state, screen.taskId)
                    is Screen.ProjectEdit -> ProjectEditScreen(state, screen.projectId, screen.parentId)
                    is Screen.YearOverview -> YearOverviewScreen(state, screen.year)
                    is Screen.ReviewCenter -> ReviewCenterScreen(state, screen.projectId)
                }
            }
        }
    }
}

/**
 * 底栏显示口径：八个模块首页与页签栈内页面显示；设置族子页、关于族与
 * 详情等根级全屏页隐藏（对齐 Flutter 根级推入路由）。
 */
private fun Screen.showsModuleChrome(): Boolean = when (this) {
    Screen.Today, Screen.Sidebar, Screen.Calendar, Screen.Matrix, Screen.Stats,
    Screen.Search, Screen.Trash, Screen.Settings, Screen.SavedFilters, Screen.Triage,
    is Screen.TaskList, is Screen.ProjectEdit, is Screen.YearOverview, is Screen.ReviewCenter -> true
    else -> false
}

@Composable
private fun OrbitBottomNav(state: OrbitAppState, onMore: () -> Unit) {
    val colors = OrbitTheme.colors
    val today = cn.wait.orbit.cmp.core.time.todayLocal().epochDay()
    val todayCount = androidx.compose.runtime.remember(state.repo.tasksRevision) {
        androidx.compose.runtime.derivedStateOf {
            state.repo.activeTasks.count { task ->
                !task.done && task.dueDate != null && task.dueDate <= today
            }
        }
    }.value
    // Miuix 悬浮导航栏（纯图标、窄屏左右 12 留白、520 封顶）：对齐 Flutter
    // OrbitBottomNav 的浮动胶囊几何；玻璃材质按 ADR 0015 仍用实色面。
    FloatingNavigationBar(
        color = colors.surface,
        cornerRadius = 27.dp,
        horizontalOutSidePadding = 12.dp,
        shadowElevation = 6.dp,
    ) {
        state.bottomModules.forEach { module ->
            FloatingNavigationBarItem(
                selected = state.activeModule == module,
                onClick = { state.selectModule(module) },
                icon = orbitIconVector(module.icon),
                label = "",
                // 纯图标档：用无障碍描述承载模块名（读屏/Tests 可定位）。
                modifier = Modifier.semantics { contentDescription = module.label },
                badge = if (module == NavModule.TODAY && todayCount > 0) {
                    {
                        Badge(
                            containerColor = colors.destructive,
                            contentColor = androidx.compose.ui.graphics.Color.White,
                        ) {
                            Text(
                                text = if (todayCount > 99) "99+" else todayCount.toString(),
                                color = androidx.compose.ui.graphics.Color.White,
                                fontSize = 9.sp,
                                modifier = Modifier.padding(horizontal = 3.dp),
                            )
                        }
                    }
                } else {
                    null
                },
            )
        }
        FloatingNavigationBarItem(
            selected = state.activeModule in state.moreModules,
            onClick = onMore,
            icon = orbitIconVector(cn.wait.orbit.cmp.core.ui.OrbitIconName.ellipsis),
            label = "",
            modifier = Modifier.semantics { contentDescription = "更多" },
        )
    }
}

/** 平板/桌面常驻导航轨：与悬浮底栏同源模块集合与选中态。 */
@Composable
private fun OrbitNavigationRail(state: OrbitAppState, onMore: () -> Unit) {
    val colors = OrbitTheme.colors
    val today = cn.wait.orbit.cmp.core.time.todayLocal().epochDay()
    val todayCount = androidx.compose.runtime.remember(state.repo.tasksRevision) {
        state.repo.activeTasks.count { task ->
            !task.done && task.dueDate != null && task.dueDate <= today
        }
    }
    NavigationRail(
        modifier = Modifier.fillMaxHeight(),
        expanded = true,
        color = colors.surface,
        showDivider = true,
        minWidth = 88.dp,
        expandedWidth = 280.dp,
    ) {
        state.bottomModules.forEach { module ->
            NavigationRailItem(
                selected = state.activeModule == module,
                onClick = { state.selectModule(module) },
                icon = orbitIconVector(module.icon),
                label = if (module == NavModule.TODAY && todayCount > 0) {
                    "${module.label} · $todayCount"
                } else {
                    module.label
                },
                modifier = Modifier.semantics { contentDescription = module.label },
            )
        }
        NavigationRailItem(
            selected = state.activeModule in state.moreModules,
            onClick = onMore,
            icon = orbitIconVector(cn.wait.orbit.cmp.core.ui.OrbitIconName.ellipsis),
            label = "更多",
            modifier = Modifier.semantics { contentDescription = "更多" },
        )
    }
}

/** 「更多」面板：未进底栏的模块 + 编辑入口。 */
private fun showMoreSheet(state: OrbitAppState, overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState) {
    overlay.show {
        OrbitSheet(title = "更多", onDismiss = overlay::dismiss) {
            state.moreModules.forEach { module ->
                OrbitActionRow(
                    icon = module.icon,
                    title = module.label,
                    subtitle = module.description,
                    onClick = {
                        overlay.dismiss()
                        state.selectModule(module)
                    },
                    trailing = null,
                )
            }
            cn.wait.orbit.cmp.ui.components.OrbitDivider()
            OrbitActionRow(
                icon = cn.wait.orbit.cmp.core.ui.OrbitIconName.settings,
                title = "编辑功能模块",
                subtitle = "调整底栏与「更多」中的模块顺序",
                onClick = {
                    overlay.dismiss()
                    state.selectModule(NavModule.SETTINGS)
                    state.navigate(Screen.NavModules)
                },
            )
        }
    }
}
