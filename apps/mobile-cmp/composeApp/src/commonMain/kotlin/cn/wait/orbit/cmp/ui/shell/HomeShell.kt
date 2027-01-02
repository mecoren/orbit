package cn.wait.orbit.cmp.ui.shell

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.SaveableStateHolder
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.platform.orbitNativeGlassSupported
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.core.ui.orbitIconVector
import cn.wait.orbit.cmp.data.model.BottomBarStyle
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.resolveBottomBarStyle
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.supportsWideMaster
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitFab
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitWindowClass
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitDetailPaneWidth
import cn.wait.orbit.cmp.ui.components.orbitSwitchReveal
import cn.wait.orbit.cmp.ui.components.orbitWindowClass
import cn.wait.orbit.cmp.ui.components.rememberOrbitGlassSource
import cn.wait.orbit.cmp.ui.components.showCommandPalette
import cn.wait.orbit.cmp.ui.screens.AboutScreen
import cn.wait.orbit.cmp.ui.screens.AppearanceScreen
import cn.wait.orbit.cmp.ui.screens.BackupScreen
import cn.wait.orbit.cmp.ui.screens.CalendarScreen
import cn.wait.orbit.cmp.ui.screens.ChangelogDetailScreen
import cn.wait.orbit.cmp.ui.screens.ChangelogScreen
import cn.wait.orbit.cmp.ui.screens.DetailScreen
import cn.wait.orbit.cmp.ui.screens.DiagnosticsScreen
import cn.wait.orbit.cmp.ui.screens.HolidayCacheScreen
import cn.wait.orbit.cmp.ui.screens.LabelManagerScreen
import cn.wait.orbit.cmp.ui.screens.LicenseDetailScreen
import cn.wait.orbit.cmp.ui.screens.LicenseListScreen
import cn.wait.orbit.cmp.ui.screens.LogbookScreen
import cn.wait.orbit.cmp.ui.screens.MatrixScreen
import cn.wait.orbit.cmp.ui.screens.NavModulesScreen
import cn.wait.orbit.cmp.ui.screens.NotificationHistoryScreen
import cn.wait.orbit.cmp.ui.screens.OssComponentsScreen
import cn.wait.orbit.cmp.ui.screens.OssDetailScreen
import cn.wait.orbit.cmp.ui.screens.ProjectEditScreen
import cn.wait.orbit.cmp.ui.screens.QuickActionsScreen
import cn.wait.orbit.cmp.ui.screens.ReviewCenterScreen
import cn.wait.orbit.cmp.ui.screens.SavedFiltersScreen
import cn.wait.orbit.cmp.ui.screens.SearchScreen
import cn.wait.orbit.cmp.ui.screens.SettingsScreen
import cn.wait.orbit.cmp.ui.screens.SidebarScreen
import cn.wait.orbit.cmp.ui.screens.StatsScreen
import cn.wait.orbit.cmp.ui.screens.StorageCleanupScreen
import cn.wait.orbit.cmp.ui.screens.SyncConflictsScreen
import cn.wait.orbit.cmp.ui.screens.SyncSettingsScreen
import cn.wait.orbit.cmp.ui.screens.TaskListScreen
import cn.wait.orbit.cmp.ui.screens.TemplateManagerScreen
import cn.wait.orbit.cmp.ui.screens.TodayScreen
import cn.wait.orbit.cmp.ui.screens.TrashScreen
import cn.wait.orbit.cmp.ui.screens.TriageScreen
import cn.wait.orbit.cmp.ui.screens.YearOverviewScreen
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.ui.sheets.showTemplatesForQuickAdd
import kotlinx.coroutines.flow.distinctUntilChanged
import top.yukonga.miuix.kmp.basic.Badge
import top.yukonga.miuix.kmp.basic.DropdownImpl
import top.yukonga.miuix.kmp.basic.DropdownItem
import top.yukonga.miuix.kmp.basic.FloatingNavigationBar
import top.yukonga.miuix.kmp.basic.FloatingNavigationBarDefaults
import top.yukonga.miuix.kmp.basic.FloatingNavigationBarItem
import top.yukonga.miuix.kmp.basic.HorizontalDivider
import top.yukonga.miuix.kmp.basic.Icon
import top.yukonga.miuix.kmp.basic.ListPopupColumn
import top.yukonga.miuix.kmp.basic.NavigationBar
import top.yukonga.miuix.kmp.basic.NavigationBarItem
import top.yukonga.miuix.kmp.basic.NavigationRail
import top.yukonga.miuix.kmp.basic.NavigationRailItem
import top.yukonga.miuix.kmp.basic.PopupPositionProvider
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.blur.LayerBackdrop
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.glass.GlassNavigationBar
import top.yukonga.miuix.kmp.glass.GlassNavigationItem
import top.yukonga.miuix.kmp.overlay.OverlayListPopup
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.utils.springAnimateToPage

/**
 * 主壳：Miuix Scaffold + OS4 玻璃底部导航（启用模块前 4 + 更多）+ 全局 FAB。
 *
 * 模块根页走横向 Pager（左右滑动切页、底栏选中与滑动双向联动）；推入
 * 详情/设置子页时隐藏底栏与 FAB，全屏展示对应页面栈顶。
 */
@Composable
fun HomeShell(state: OrbitAppState) {
    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        HomeShellScaffold(state, orbitWindowClass(maxWidth))
    }
}

@Composable
private fun HomeShellScaffold(state: OrbitAppState, windowClass: OrbitWindowClass) {
    val wideLayout = windowClass != OrbitWindowClass.COMPACT
    val expanded = windowClass == OrbitWindowClass.EXPANDED
    SideEffect { state.updateExpandedLayout(expanded) }
    val overlay = LocalOverlay.current
    val stack = state.stack()
    val current = stack.last()
    val detailScreen = current as? Screen.Detail
    val splitMaster =
        if (expanded && detailScreen != null && stack.size >= 2) {
            stack[stack.size - 2].takeIf(::supportsWideMaster)
        } else {
            null
        }
    val showChrome = current.showsModuleChrome() || splitMaster != null
    val colors = OrbitTheme.colors
    val glassSource = rememberOrbitGlassSource()
    val glassEnabled = remember { orbitNativeGlassSupported() }
    val saveableStateHolder = rememberSaveableStateHolder()
    // 「更多」改锚定底栏上方的 Miuix 下拉菜单，不再弹底部抽屉；展开态上收 state，
    // 供根级快捷键/返回守卫共用（避免菜单打开时再叠快速添加/命令面板或切走模块）。
    val moreExpanded = state.moreMenuExpanded
    val onMoreExpandedChange: (Boolean) -> Unit = { state.moreMenuExpanded = it }
    val baseInsets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    val contentInsets = if (showChrome && !wideLayout) {
        baseInsets.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)
    } else {
        baseInsets
    }

    Scaffold(
        containerColor = colors.background,
        contentWindowInsets = contentInsets,
    ) { padding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .consumeWindowInsets(padding),
        ) {
            Row(modifier = Modifier.fillMaxSize()) {
                if (showChrome && wideLayout) {
                    OrbitNavigationRail(
                        state = state,
                        moreExpanded = moreExpanded,
                        onMoreExpandedChange = onMoreExpandedChange,
                    )
                }
                BoxWithConstraints(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxSize()
                        .then(if (showChrome && glassEnabled) Modifier.layerBackdrop(glassSource) else Modifier),
                ) {
                    val bottomModules = state.bottomModules
                    val activeInBottom = state.activeModule in bottomModules && bottomModules.isNotEmpty()
                    val pagerMode = !wideLayout && activeInBottom
                    val pagerState = rememberPagerState(
                        initialPage = bottomModules.indexOf(state.activeModule).coerceAtLeast(0),
                    ) { bottomModules.size.coerceAtLeast(1) }
                    val reduceMotion = cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion.current
                    // 点击底栏切换模块时弹簧动画到目标页；滑动落定后再回写模块选中态。
                    LaunchedEffect(state.activeModule, bottomModules, reduceMotion) {
                        val target = bottomModules.indexOf(state.activeModule)
                        if (target >= 0 && pagerState.currentPage != target) {
                            if (reduceMotion) {
                                pagerState.scrollToPage(target)
                            } else {
                                pagerState.springAnimateToPage(target)
                            }
                        }
                    }
                    if (pagerMode) {
                        LaunchedEffect(pagerState, bottomModules) {
                            snapshotFlow { pagerState.settledPage }.distinctUntilChanged().collect { page ->
                                val module = bottomModules.getOrNull(page) ?: return@collect
                                if (state.activeModule != module && state.stack().size == 1) {
                                    state.selectModule(module)
                                }
                            }
                        }
                    }
                    if (pagerMode) {
                        HorizontalPager(
                            state = pagerState,
                            modifier = Modifier.fillMaxSize(),
                            userScrollEnabled = !state.canGoBack,
                            key = { bottomModules.getOrNull(it)?.name ?: it.toString() },
                            beyondViewportPageCount = 0,
                        ) { page ->
                            val active = pagerState.currentPage == page
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .then(if (active) Modifier else Modifier.clearAndSetSemantics {}),
                            ) {
                                bottomModules.getOrNull(page)?.let { module ->
                                    OrbitNavHost(
                                        state = state,
                                        screens = state.stack(module).toList(),
                                        enableCornerClip = true,
                                    )
                                }
                            }
                        }
                    } else {
                        val splitDetail = if (splitMaster != null) detailScreen else null
                        val paneAvailableWidth = maxWidth
                        Row(modifier = Modifier.fillMaxSize()) {
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxHeight()
                                    // R54：宽屏/「更多」模块切换轻过渡（160ms 淡入 + 4dp 上浮，
                                    // 减弱动态直落；首次组合不播）。分栏内栈深变化不重置 key。
                                    .orbitSwitchReveal(state.activeModule)
                                    .then(
                                        if (splitDetail != null) {
                                            Modifier.semantics { contentDescription = "任务列表主栏" }
                                        } else {
                                            Modifier
                                        },
                                    ),
                            ) {
                                // 同一 NavDisplay 宿主在分栏切换时保持主栏条目不变（滚动位置不丢）；
                                // 分栏态只喂到任务来源页（栈顶详情由右栏承载）。
                                key(state.activeModule) {
                                    OrbitNavHost(
                                        state = state,
                                        screens = if (splitDetail != null) stack.dropLast(1) else stack.toList(),
                                        enableCornerClip = splitDetail == null && !wideLayout,
                                    )
                                }
                            }
                            if (splitDetail != null) {
                                WideDetailPane(
                                    state = state,
                                    detail = splitDetail,
                                    availableWidth = paneAvailableWidth,
                                    stateHolder = saveableStateHolder,
                                )
                            }
                        }
                    }
                }
            }
            if (showChrome && !wideLayout) {
                OrbitBottomNav(
                    state = state,
                    moreExpanded = moreExpanded,
                    onMoreExpandedChange = onMoreExpandedChange,
                    glassSource = if (glassEnabled) glassSource else null,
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
                    glassSource = if (glassEnabled) glassSource else null,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 16.dp, bottom = fabBottom + if (wideLayout) navInset else 0.dp),
                )
            }
        }
    }
}

/** 跨布局保存页面状态（滚动位置等）：分栏↔全屏↔收栏切换时主栏/详情状态不丢。 */
internal fun screenStateKey(screen: Screen): String =
    when (screen) {
        is Screen.Detail -> "detail-${screen.taskId}"
        else -> "screen-$screen"
    }

/**
 * Expanded 主从分栏的右栏：嵌入任务详情（左主栏由 HomeShell 的 NavDisplay 承载）。
 * 详情进入/切换任务自右侧轻滑淡入，减弱动态时直接终态；分栏宽度由
 * [orbitDetailPaneWidth] 保证主栏最小宽度与详情 360–480dp 夹取。
 */
@Composable
private fun WideDetailPane(
    state: OrbitAppState,
    detail: Screen.Detail,
    availableWidth: Dp,
    stateHolder: SaveableStateHolder,
) {
    val colors = OrbitTheme.colors
    val reduceMotion = LocalOrbitReduceMotion.current
    val detailWidth = orbitDetailPaneWidth(availableWidth)
    Box(
        modifier = Modifier
            .width(OrbitDimens.widePaneDividerWidth)
            .fillMaxHeight()
            .background(colors.divider),
    )
    key(detail.taskId) {
        val enter = remember { Animatable(if (reduceMotion) 1f else 0f) }
        LaunchedEffect(detail.taskId, reduceMotion) {
            if (reduceMotion) {
                enter.snapTo(1f)
            } else {
                enter.snapTo(0f)
                enter.animateTo(
                    targetValue = 1f,
                    animationSpec = tween(
                        durationMillis = OrbitMotion.pageEnter,
                        easing = OrbitMotion.pageInCubic,
                    ),
                )
            }
        }
        Box(
            modifier = Modifier
                .width(detailWidth)
                .fillMaxHeight()
                .shadow(OrbitDimens.widePaneShadow, RectangleShape)
                .graphicsLayer {
                    translationX = (1f - enter.value) * size.width * 0.08f
                    alpha = 0.7f + enter.value * 0.3f
                }
                .background(colors.background)
                .semantics { contentDescription = "任务详情栏" },
        ) {
            stateHolder.SaveableStateProvider(screenStateKey(detail)) {
                DetailScreen(
                    state = state,
                    taskId = detail.taskId,
                    embedded = true,
                    onClose = { state.back() },
                )
            }
        }
    }
}

@Composable
internal fun ScreenContent(state: OrbitAppState, screen: Screen) {
    when (screen) {
        Screen.Today -> TodayScreen(state)
        Screen.Sidebar -> SidebarScreen(state)
        Screen.Calendar -> CalendarScreen(state)
        Screen.Matrix -> MatrixScreen(state)
        Screen.Stats -> StatsScreen(state)
        Screen.Search -> SearchScreen(state)
        Screen.Trash -> TrashScreen(state)
        Screen.Logbook -> LogbookScreen(state)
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

/**
 * 底栏显示口径：八个模块首页与页签栈内页面显示；设置族子页、关于族与
 * 详情等根级全屏页隐藏。
 */
private fun Screen.showsModuleChrome(): Boolean = when (this) {
    Screen.Today, Screen.Sidebar, Screen.Calendar, Screen.Matrix, Screen.Stats,
    Screen.Search, Screen.Trash, Screen.Logbook, Screen.Settings, Screen.SavedFilters, Screen.Triage,
    is Screen.TaskList, is Screen.ProjectEdit, is Screen.YearOverview, is Screen.ReviewCenter -> true
    else -> false
}

/**
 * 底栏（OS4 玻璃胶囊 / 悬浮图标胶囊 / 经典贴边栏三档，参考 c001apk BarStyles）：
 * - OS4（默认）：Miuix [GlassNavigationBar] 胶囊，图标 + 文案、选中指示可拖动；
 * - FLOATING：Miuix [FloatingNavigationBar] 纯图标胶囊（读屏描述取文案）；
 * - CLASSIC：Miuix [NavigationBar] 贴边实心栏（图标 + 文案），底部由库内让位手势区。
 * 浮动两档底部留白按系统手势区让位（无手势区 32dp，有手势区 16dp + inset）。
 */
@Composable
private fun OrbitBottomNav(
    state: OrbitAppState,
    moreExpanded: Boolean,
    onMoreExpandedChange: (Boolean) -> Unit,
    glassSource: LayerBackdrop?,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal().epochDay()
    val todayCount = remember(state.repo.tasksRevision, state.repo.projectsRevision, today) {
        state.repo.homeSummary(today).todayActionCount
    }
    val modules = state.bottomModules
    val selectedIndex = modules.indexOf(state.activeModule).let { if (it >= 0) it else modules.size }
    val barStyle = resolveBottomBarStyle(state.repo.settings.bottomBarStyle)
    val todayBadge: (@Composable () -> Unit)? = if (todayCount > 0) {
        {
            Badge(
                containerColor = MiuixTheme.colorScheme.error,
                contentColor = MiuixTheme.colorScheme.onError,
            ) {
                Text(
                    text = if (todayCount > 99) "99+" else todayCount.toString(),
                    color = MiuixTheme.colorScheme.onError,
                    fontSize = 9.sp,
                    modifier = Modifier.padding(horizontal = 3.dp),
                )
            }
        }
    } else {
        null
    }
    val onSelect: (Int) -> Unit = { index ->
        if (index < modules.size) {
            state.selectModule(modules[index])
        } else {
            onMoreExpandedChange(true)
        }
    }
    if (barStyle == BottomBarStyle.CLASSIC) {
        Box(modifier = modifier.fillMaxWidth()) {
            NavigationBar(
                modifier = Modifier.fillMaxWidth(),
                color = colors.surface,
                showDivider = true,
                defaultWindowInsetsPadding = true,
            ) {
                modules.forEachIndexed { index, module ->
                    NavigationBarItem(
                        selected = selectedIndex == index,
                        onClick = { onSelect(index) },
                        icon = orbitIconVector(module.icon),
                        label = module.label,
                        modifier = Modifier.semantics { contentDescription = module.label },
                        badge = if (module == NavModule.TODAY) todayBadge else null,
                    )
                }
                NavigationBarItem(
                    selected = selectedIndex == modules.size,
                    onClick = { onSelect(modules.size) },
                    icon = orbitIconVector(OrbitIconName.ellipsis),
                    label = "更多",
                    modifier = Modifier.semantics { contentDescription = "更多" },
                )
            }
            MoreMenuPopup(
                state = state,
                show = moreExpanded,
                onDismiss = { onMoreExpandedChange(false) },
                alignment = PopupPositionProvider.Align.End,
            )
        }
        return
    }
    val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val bottomPadding = if (navInset == 0.dp) 32.dp else navInset + 16.dp
    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 24.dp)
            .padding(bottom = bottomPadding),
        contentAlignment = Alignment.BottomCenter,
    ) {
        if (barStyle == BottomBarStyle.FLOATING) {
            val itemWidth = FloatingNavigationBarDefaults.IconSize + FloatingNavigationBarDefaults.IconPadding * 2
            val preferredWidth = itemWidth * (modules.size + 1) +
                FloatingNavigationBarDefaults.ItemSpacing * modules.size +
                FloatingNavigationBarDefaults.HorizontalPadding * 2
            val barWidth = preferredWidth.coerceIn(0.dp, maxWidth)
            Box(modifier = Modifier.width(barWidth)) {
                FloatingNavigationBar(
                    modifier = Modifier.fillMaxWidth(),
                    color = colors.surface,
                    defaultWindowInsetsPadding = false,
                ) {
                    modules.forEachIndexed { index, module ->
                        FloatingNavigationBarItem(
                            selected = selectedIndex == index,
                            onClick = { onSelect(index) },
                            icon = orbitIconVector(module.icon),
                            label = module.label,
                            badge = if (module == NavModule.TODAY) todayBadge else null,
                        )
                    }
                    FloatingNavigationBarItem(
                        selected = selectedIndex == modules.size,
                        onClick = { onSelect(modules.size) },
                        icon = orbitIconVector(OrbitIconName.ellipsis),
                        label = "更多",
                    )
                }
                MoreMenuPopup(
                    state = state,
                    show = moreExpanded,
                    onDismiss = { onMoreExpandedChange(false) },
                    alignment = PopupPositionProvider.Align.End,
                )
            }
        } else {
            val items = remember(modules, todayCount) {
                modules.map { module ->
                    GlassNavigationItem(
                        icon = orbitIconVector(module.icon),
                        label = module.label,
                        contentDescription = module.label,
                        badge = if (module == NavModule.TODAY && todayCount > 0) {
                            {
                                Badge(
                                    containerColor = MiuixTheme.colorScheme.error,
                                    contentColor = MiuixTheme.colorScheme.onError,
                                ) {
                                    Text(
                                        text = if (todayCount > 99) "99+" else todayCount.toString(),
                                        color = MiuixTheme.colorScheme.onError,
                                        fontSize = 9.sp,
                                        modifier = Modifier.padding(horizontal = 3.dp),
                                    )
                                }
                            }
                        } else {
                            null
                        },
                    )
                } + GlassNavigationItem(
                    icon = orbitIconVector(OrbitIconName.ellipsis),
                    label = "更多",
                    contentDescription = "更多",
                )
            }
            // OS4 胶囊宽度：每个目的地 72dp + 两端 8dp 内边距，超宽时收窄到可用宽度。
            val preferredWidth = 72.dp * items.size + 16.dp
            val barWidth = preferredWidth.coerceIn(0.dp, maxWidth)
            Box(modifier = Modifier.width(barWidth)) {
                GlassNavigationBar(
                    items = items,
                    selectedIndex = selectedIndex,
                    onSelect = onSelect,
                    backdrop = glassSource,
                    modifier = Modifier.fillMaxWidth(),
                    defaultWindowInsetsPadding = false,
                )
                MoreMenuPopup(
                    state = state,
                    show = moreExpanded,
                    onDismiss = { onMoreExpandedChange(false) },
                    alignment = PopupPositionProvider.Align.End,
                )
            }
        }
    }
}

/** 平板/桌面常驻导航轨：与悬浮底栏同源模块集合与选中态。 */
@Composable
private fun OrbitNavigationRail(
    state: OrbitAppState,
    moreExpanded: Boolean,
    onMoreExpandedChange: (Boolean) -> Unit,
) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val today = todayLocal().epochDay()
    val todayCount = remember(state.repo.tasksRevision, state.repo.projectsRevision, today) {
        state.repo.homeSummary(today).todayActionCount
    }
    NavigationRail(
        modifier = Modifier.fillMaxHeight(),
        expanded = true,
        color = colors.surface,
        showDivider = true,
        minWidth = 88.dp,
        expandedWidth = 280.dp,
    ) {
        Box(modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp)) {
            OrbitIconButton(
                icon = OrbitIconName.ellipsis,
                contentDescription = "打开命令面板",
                onClick = { showCommandPalette(state, overlay) },
            )
        }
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
        Box {
            NavigationRailItem(
                selected = state.activeModule in state.moreModules,
                onClick = { onMoreExpandedChange(true) },
                icon = orbitIconVector(OrbitIconName.ellipsis),
                label = "更多",
                modifier = Modifier.semantics { contentDescription = "更多" },
            )
            MoreMenuPopup(
                state = state,
                show = moreExpanded,
                onDismiss = { onMoreExpandedChange(false) },
                alignment = PopupPositionProvider.Align.Start,
            )
        }
    }
}

/**
 * 「更多」下拉菜单（Miuix [OverlayListPopup] + [ListPopupColumn] + [DropdownImpl]）：
 * 形式上与设置页下拉偏好同源，锚定在底栏 / 导航轨上方，点外或返回即关。
 * 需直接放在触发件所在父布局里，ListPopup 以父布局 bounds 作为锚点。
 */
@Composable
private fun MoreMenuPopup(
    state: OrbitAppState,
    show: Boolean,
    onDismiss: () -> Unit,
    alignment: PopupPositionProvider.Align,
) {
    OverlayListPopup(
        show = show,
        alignment = alignment,
        onDismissRequest = onDismiss,
    ) {
        val modules = state.moreModules
        val colors = MiuixTheme.colorScheme
        ListPopupColumn {
            modules.forEachIndexed { index, module ->
                DropdownImpl(
                    item = DropdownItem(
                        text = module.label,
                        summary = module.description,
                        icon = { modifier ->
                            Icon(
                                imageVector = orbitIconVector(module.icon),
                                contentDescription = null,
                                modifier = modifier.size(22.dp),
                                tint = colors.onSurfaceVariantActions,
                            )
                        },
                    ),
                    optionSize = modules.size + 2,
                    isSelected = false,
                    index = index,
                    isFirst = index == 0,
                    isLast = false,
                    onSelectedIndexChange = {
                        onDismiss()
                        state.selectModule(module)
                    },
                )
            }
            HorizontalDivider(
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 7.dp),
                thickness = 0.5.dp,
                color = colors.dividerLine,
            )
            DropdownImpl(
                item = DropdownItem(
                    text = "完成历史",
                    summary = "按本地完成日回看并恢复已完成任务",
                    icon = { modifier ->
                        Icon(
                            imageVector = orbitIconVector(OrbitIconName.trophy),
                            contentDescription = null,
                            modifier = modifier.size(22.dp),
                            tint = colors.onSurfaceVariantActions,
                        )
                    },
                ),
                optionSize = modules.size + 2,
                isSelected = false,
                index = modules.size,
                isFirst = false,
                isLast = false,
                onSelectedIndexChange = {
                    onDismiss()
                    state.navigate(Screen.Logbook)
                },
            )
            HorizontalDivider(
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 7.dp),
                thickness = 0.5.dp,
                color = colors.dividerLine,
            )
            DropdownImpl(
                item = DropdownItem(
                    text = "编辑功能模块",
                    summary = "调整底栏与「更多」中的模块顺序",
                    icon = { modifier ->
                        Icon(
                            imageVector = orbitIconVector(OrbitIconName.settings),
                            contentDescription = null,
                            modifier = modifier.size(22.dp),
                            tint = colors.onSurfaceVariantActions,
                        )
                    },
                ),
                optionSize = modules.size + 2,
                isSelected = false,
                index = modules.size + 1,
                isFirst = false,
                isLast = true,
                onSelectedIndexChange = {
                    onDismiss()
                    state.selectModule(NavModule.SETTINGS)
                    state.navigate(Screen.NavModules)
                },
            )
        }
    }
}
