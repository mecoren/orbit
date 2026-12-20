package cn.wait.orbit.cmp.ui.shell

import androidx.compose.foundation.border
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.core.ui.orbitIconVector
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOrbitGlassSource
import cn.wait.orbit.cmp.ui.components.rememberOrbitGlassSource
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitGlassPanel
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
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
import cn.wait.orbit.cmp.ui.screens.HolidayCacheScreen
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
import top.yukonga.miuix.kmp.blur.LayerBackdrop
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.basic.Badge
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
    val colors = OrbitTheme.colors
    // Miuix 原生玻璃采样源：页面内容在底层，底栏/FAB 作为兄弟节点采样并模糊。
    val glassSource = rememberOrbitGlassSource()
    val baseInsets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    // 手机端带壳页面：底部系统手势区交给悬浮底栏自己让位，页面内容铺到屏底，
    // 这样列表行才能滑到玻璃栏背后被采样（对齐 Flutter extendBody）。
    // 无壳页面（设置子页/详情）与宽屏导航轨仍在内容层避让系统底栏。
    val contentInsets = if (showChrome && !wideLayout) {
        baseInsets.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)
    } else {
        baseInsets
    }

    Scaffold(
        containerColor = colors.background,
        contentWindowInsets = contentInsets,
    ) { padding ->
        Box(modifier = Modifier.fillMaxSize().padding(padding)) {
            Row(modifier = Modifier.fillMaxSize()) {
                if (showChrome && wideLayout) {
                    OrbitNavigationRail(
                        state = state,
                        onMore = { showMoreSheet(state, overlay) },
                    )
                }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxSize()
                        .then(if (showChrome) Modifier.layerBackdrop(glassSource) else Modifier),
                ) {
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
                    Screen.HolidayCache -> HolidayCacheScreen(state)
                    Screen.TestData -> cn.wait.orbit.cmp.ui.screens.TestDataScreen(state)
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
            if (showChrome && !wideLayout) {
                OrbitBottomNav(
                    state = state,
                    onMore = { showMoreSheet(state, overlay) },
                    glassSource = glassSource,
                    modifier = Modifier.align(Alignment.BottomCenter),
                )
            }
            if (showChrome) {
                val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                val fabBottom = if (!wideLayout) {
                    orbitBottomNavClearance(extra = 8.dp)
                } else {
                    16.dp
                }
                OrbitFab(
                    onClick = { showQuickAdd(state, overlay) },
                    onLongClick = { showTemplatesForQuickAdd(state, overlay) },
                    glassSource = glassSource,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 16.dp, bottom = fabBottom + if (wideLayout) navInset else 0.dp),
                )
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

/**
 * 悬浮玻璃底栏（1:1 对齐 Flutter `OrbitBottomNav` 几何）。
 *
 * 高度 54、左右 12、上 8、下 12 + 系统手势区、宽屏 520 封顶居中；纯图标
 * （24dp，选中主题色），角标 9sp 99+；卡面走 Miuix `miuix-blur` 原生玻璃。内容铺到屏底
 * 且被本栏覆盖，因此列表滚到栏后时能看到实时模糊（与 Flutter OS4 同观感）。
 */
@Composable
private fun OrbitBottomNav(
    state: OrbitAppState,
    onMore: () -> Unit,
    glassSource: LayerBackdrop,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val today = cn.wait.orbit.cmp.core.time.todayLocal().epochDay()
    val todayCount = remember(state.repo.tasksRevision) {
        androidx.compose.runtime.derivedStateOf {
            state.repo.activeTasks.count { task ->
                !task.done && task.dueDate != null && task.dueDate <= today
            }
        }
    }.value
    val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val shape = OrbitShapes.bottomNav
    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(
                start = OrbitDimens.bottomNavSideGap,
                end = OrbitDimens.bottomNavSideGap,
                top = OrbitDimens.bottomNavTopGap,
                bottom = OrbitDimens.bottomNavBottomGap + navInset,
            ),
        contentAlignment = Alignment.Center,
    ) {
        OrbitGlassPanel(
            source = glassSource,
            shape = shape,
            modifier = Modifier
                .widthIn(max = OrbitDimens.bottomNavMaxWidth)
                .fillMaxWidth()
                .height(OrbitDimens.bottomNavHeight)
                .shadow(6.dp, shape, clip = false),
        ) {
            val itemCount = state.bottomModules.size + 1
            val selectedIndex = state.bottomModules.indexOf(state.activeModule).let { if (it >= 0) it else state.bottomModules.size }
            BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
                // 选中胶囊：对齐 Flutter MiuixGlassNavigationBar（内容左右 8、
                // 槽宽 (W-16)/N，胶囊向两侧各探出 5、上下 3、StadiumBorder；
                // 亮 6% 黑 / 暗 12% 白），切换时 220ms 快速缓动滑到新项。
                val slot = (maxWidth - OrbitDimens.space16) / itemCount
                val indicatorLeft by animateDpAsState(
                    targetValue = OrbitDimens.space8 + slot * selectedIndex - 5.dp,
                    animationSpec = spring(dampingRatio = 0.78f, stiffness = 560f),
                    label = "orbitBottomNavIndicator",
                )
                Box(
                    modifier = Modifier
                        .offset(x = indicatorLeft, y = 3.dp)
                        .width(slot + 10.dp)
                        .height(48.dp)
                        .clip(OrbitShapes.full)
                        .background(colors.navIndicator),
                )
                Row(
                    modifier = Modifier
                        .fillMaxSize()
                        .border(1.dp, colors.outline.copy(alpha = 0.85f), shape)
                        .selectableGroup()
                        .padding(horizontal = OrbitDimens.space8),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    state.bottomModules.forEach { module ->
                        OrbitBottomNavItem(
                            selected = state.activeModule == module,
                            onClick = { state.selectModule(module) },
                            icon = module.icon,
                            label = module.label,
                            badgeCount = if (module == NavModule.TODAY) todayCount else 0,
                        )
                    }
                    OrbitBottomNavItem(
                        selected = state.activeModule in state.moreModules,
                        onClick = onMore,
                        icon = OrbitIconName.ellipsis,
                        label = "更多",
                        badgeCount = 0,
                    )
                }
            }
        }
    }
}

@Composable
private fun RowScope.OrbitBottomNavItem(
    selected: Boolean,
    onClick: () -> Unit,
    icon: OrbitIconName,
    label: String,
    badgeCount: Int,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val contentAlpha by animateFloatAsState(
        targetValue = if (pressed) 0.6f else 1f,
        animationSpec = tween(durationMillis = 100),
        label = "orbitBottomNavItemPress",
    )
    val iconScale by animateFloatAsState(
        targetValue = if (selected) 1.06f else 1f,
        animationSpec = spring(dampingRatio = 0.7f, stiffness = 600f),
        label = "orbitBottomNavItemScale",
    )
    Box(
        modifier = Modifier
            .weight(1f)
            .fillMaxHeight()
            .selectable(
                selected = selected,
                onClick = onClick,
                role = Role.Tab,
                interactionSource = interaction,
                indication = null,
            )
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier.graphicsLayer {
                alpha = contentAlpha
                scaleX = iconScale
                scaleY = iconScale
            },
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(
                name = icon,
                tint = if (selected) colors.accent else colors.secondaryText,
                size = 24.dp,
                contentDescription = null,
            )
            if (badgeCount > 0) {
                Badge(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 8.dp, y = (-6).dp),
                    containerColor = colors.destructive,
                    contentColor = colors.onAccent,
                ) {
                    Text(
                        text = if (badgeCount > 99) "99+" else badgeCount.toString(),
                        color = colors.onAccent,
                        fontSize = 9.sp,
                        modifier = Modifier.padding(horizontal = 3.dp),
                    )
                }
            }
        }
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
