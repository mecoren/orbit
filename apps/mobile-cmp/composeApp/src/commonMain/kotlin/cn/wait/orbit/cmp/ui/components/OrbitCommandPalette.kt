@file:Suppress("FunctionNaming")

package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.animation.animateColorAsState
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTransition
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.SortKey
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.navigation.CommandCatalog
import cn.wait.orbit.cmp.navigation.CommandId
import cn.wait.orbit.cmp.navigation.FuzzyMatch
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.PaletteCommand
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.fuzzyMatch
import cn.wait.orbit.cmp.ui.sheets.PlanDaySheet
import cn.wait.orbit.cmp.ui.sheets.WeeklyReviewSheet
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.Text

private sealed interface PaletteAction {
    data class RunCommand(
        val command: PaletteCommand,
    ) : PaletteAction

    data class OpenProject(
        val project: Project,
    ) : PaletteAction

    data class OpenTask(
        val task: Task,
    ) : PaletteAction
}

private data class PaletteItem(
    val key: String,
    val title: String,
    val subtitle: String,
    val icon: OrbitIconName,
    val action: PaletteAction,
    val match: FuzzyMatch? = null,
)

private data class PaletteSection(
    val title: String,
    val items: List<PaletteItem>,
)

private sealed interface PaletteDisplay {
    data class Header(
        val title: String,
    ) : PaletteDisplay

    data class Row(
        val item: PaletteItem,
        val index: Int,
    ) : PaletteDisplay
}

/** 打开「快捷键与查询语法」帮助浮层（命令面板 SHORTCUT_HELP 与列表 `?` 快捷键共用）。 */
fun showShortcutHelp(overlay: OrbitOverlayState) {
    overlay.show {
        shortcutHelpOverlay(onDismiss = { overlay.dismiss() })
    }
}

/** 打开全局命令面板（根 Overlay 层，关闭后回到触发页；不复制业务逻辑）。 */
fun showCommandPalette(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
) {
    overlay.show {
        commandPaletteContent(
            state = state,
            onDismiss = { overlay.dismiss() },
            onShowHelp = {
                overlay.show {
                    shortcutHelpOverlay(onDismiss = { overlay.dismiss() })
                }
            },
            onAfterDismiss = { action ->
                runPaletteAction(action, state, overlay)
            },
        )
    }
}

private fun runPaletteAction(
    action: PaletteAction,
    state: OrbitAppState,
    overlay: OrbitOverlayState,
) {
    when (action) {
        is PaletteAction.OpenProject -> {
            state.openTaskList(TaskListSpec(title = action.project.title, projectId = action.project.id))
        }
        is PaletteAction.OpenTask -> state.openTask(action.task.id)
        is PaletteAction.RunCommand -> executeCommand(action.command.id, state, overlay)
    }
}

private fun executeCommand(
    id: CommandId,
    state: OrbitAppState,
    overlay: OrbitOverlayState,
) {
    when (id) {
        CommandId.NEW_TASK -> showQuickAdd(state, overlay)
        CommandId.NEW_PROJECT -> {
            state.selectModule(NavModule.SIDEBAR)
            state.navigate(Screen.ProjectEdit(projectId = null))
        }
        CommandId.PLAN_DAY -> {
            overlay.show { PlanDaySheet(state, overlay) }
        }
        CommandId.UNDO -> {
            state.undo()
        }
        CommandId.REDO -> {
            state.redo()
        }
        CommandId.GO_TODAY -> state.selectModule(NavModule.TODAY)
        CommandId.GO_SIDEBAR -> state.selectModule(NavModule.SIDEBAR)
        CommandId.GO_CALENDAR -> state.selectModule(NavModule.CALENDAR)
        CommandId.GO_MATRIX -> state.selectModule(NavModule.MATRIX)
        CommandId.GO_STATS -> state.selectModule(NavModule.STATS)
        CommandId.GO_SEARCH -> state.selectModule(NavModule.SEARCH)
        CommandId.GO_LOGBOOK -> state.navigate(Screen.Logbook)
        CommandId.GO_TRASH -> state.selectModule(NavModule.TRASH)
        CommandId.GO_SETTINGS -> state.selectModule(NavModule.SETTINGS)
        CommandId.GO_BACKUP -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.Backup)
        }
        CommandId.GO_SYNC_SETTINGS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.SyncSettings)
        }
        CommandId.GO_SYNC_CONFLICTS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.SyncConflicts)
        }
        CommandId.GO_SAVED_FILTERS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.SavedFilters)
        }
        CommandId.GO_TEMPLATES -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.Templates)
        }
        CommandId.GO_DIAGNOSTICS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.Diagnostics)
        }
        CommandId.GO_APPEARANCE -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.Appearance)
        }
        CommandId.TOGGLE_THEME -> {
            state.repo.updateSettings {
                it.copy(themeMode = if (it.themeMode == ThemeMode.DARK) ThemeMode.LIGHT else ThemeMode.DARK)
            }
        }
        CommandId.TOGGLE_REDUCE_MOTION -> {
            state.repo.updateSettings { it.copy(reduceMotion = !it.reduceMotion) }
        }
        CommandId.TOGGLE_HAPTIC -> {
            state.repo.updateSettings { it.copy(hapticFeedback = !it.hapticFeedback) }
        }
        CommandId.TOGGLE_DIGEST -> {
            state.repo.updateSettings { it.copy(digestEnabled = !it.digestEnabled) }
        }
        CommandId.SHORTCUT_HELP -> Unit
        CommandId.GO_TRIAGE -> state.navigate(Screen.Triage)
        CommandId.GO_REVIEW_CENTER -> state.navigate(Screen.ReviewCenter())
        CommandId.WEEKLY_REVIEW -> {
            overlay.show { WeeklyReviewSheet(state, overlay) }
        }
        CommandId.GO_LABELS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.Labels)
        }
        CommandId.GO_NAV_MODULES -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.NavModules)
        }
        CommandId.GO_QUICK_ACTIONS -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.QuickActions)
        }
        CommandId.GO_NOTIFICATION_HISTORY -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.NotificationHistory)
        }
        CommandId.GO_HOLIDAY_CACHE -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.HolidayCache)
        }
        CommandId.GO_STORAGE_CLEANUP -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.StorageCleanup)
        }
        CommandId.GO_ABOUT -> {
            state.selectModule(NavModule.SETTINGS)
            state.navigate(Screen.About)
        }
        CommandId.TOGGLE_HIDE_COMPLETED -> state.toggleHideCompleted()
        CommandId.QUICK_VIEW_MY_DAY -> state.openQuickView(QuickView.MY_DAY)
        CommandId.QUICK_VIEW_TODAY -> state.openQuickView(QuickView.TODAY)
        CommandId.QUICK_VIEW_UPCOMING -> state.openQuickView(QuickView.UPCOMING)
        CommandId.QUICK_VIEW_NEXT_7_DAYS -> state.openQuickView(QuickView.NEXT_7_DAYS)
        CommandId.QUICK_VIEW_ALL -> state.openQuickView(QuickView.ALL)
        CommandId.QUICK_VIEW_OPEN -> state.openQuickView(QuickView.OPEN)
        CommandId.QUICK_VIEW_DONE -> state.openQuickView(QuickView.DONE)
        CommandId.QUICK_VIEW_FAVORITE -> state.openQuickView(QuickView.FAVORITE)
        CommandId.QUICK_VIEW_NO_DATE -> state.openQuickView(QuickView.NO_DATE)
    }
}

@Composable
private fun commandPaletteContent(
    state: OrbitAppState,
    onDismiss: () -> Unit,
    onShowHelp: () -> Unit,
    onAfterDismiss: (PaletteAction) -> Unit,
) {
    val colors = OrbitTheme.colors
    val focusRequester = remember { FocusRequester() }
    var query by remember { mutableStateOf("") }
    var selectedIndex by remember { mutableStateOf(0) }
    val scrimInteraction = remember { MutableInteractionSource() }

    LaunchedEffect(Unit) { runCatching { focusRequester.requestFocus() } }
    LaunchedEffect(query) { selectedIndex = 0 }

    val sections = buildPaletteSections(state, query)
    val display =
        buildList {
            var index = 0
            for (section in sections) {
                add(PaletteDisplay.Header(section.title))
                for (item in section.items) {
                    add(PaletteDisplay.Row(item, index))
                    index++
                }
            }
        }
    val items = sections.flatMap { it.items }

    fun runAction(action: PaletteAction) {
        if (action is PaletteAction.RunCommand) {
            state.rememberCommand(action.command.id)
            if (action.command.id == CommandId.SHORTCUT_HELP) {
                onShowHelp()
                return
            }
        }
        onDismiss()
        onAfterDismiss(action)
    }

    OrbitModalPresence { presence ->
        Box(
            modifier = Modifier.fillMaxSize(),
            contentAlignment = Alignment.TopCenter,
        ) {
            // 遮罩独立成兄弟层：若包住 Card，clickable/clearAndSetSemantics 会把命令行语义吞掉。
            Box(
                modifier =
                    Modifier
                        .matchParentSize()
                        .graphicsLayer { alpha = presence() }
                        .background(colors.background.copy(alpha = 0.32f))
                        .clickable(interactionSource = scrimInteraction, indication = null, onClick = onDismiss)
                        .clearAndSetSemantics { },
            )
            Card(
                modifier =
                    Modifier
                        .padding(start = 16.dp, end = 16.dp, top = 72.dp)
                        .widthIn(max = 560.dp)
                        .fillMaxWidth()
                        .orbitModalCard(presence)
                        // 空白卡面只消费点击防穿透遮罩；不用 clickable 以免合并子树语义吞掉命令行。
                        .pointerInput(Unit) { detectTapGestures { } }
                        .semantics { contentDescription = "命令面板" }
                        .onPreviewKeyEvent { event ->
                            if (event.type != KeyEventType.KeyDown) {
                                false
                            } else {
                                when (event.key) {
                                    Key.DirectionDown -> {
                                        if (items.isNotEmpty()) selectedIndex = (selectedIndex + 1) % items.size
                                        true
                                    }
                                    Key.DirectionUp -> {
                                        if (items.isNotEmpty()) selectedIndex = (selectedIndex - 1 + items.size) % items.size
                                        true
                                    }
                                    Key.Enter -> {
                                        items.getOrNull(selectedIndex)?.let { runAction(it.action) }
                                        true
                                    }
                                    Key.Escape -> {
                                        onDismiss()
                                        true
                                    }
                                    else -> false
                                }
                            }
                        },
                cornerRadius = OrbitShapes.radiusLarge.dp,
                insideMargin = PaddingValues(16.dp),
                colors = CardDefaults.defaultColors(colors.popup),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OrbitTextField(
                        value = query,
                        onValueChange = { query = it },
                        placeholder = "输入命令或搜索…",
                        focusRequester = focusRequester,
                        leading = { OrbitIcon(OrbitIconName.search, colors.secondaryText, size = 20.dp) },
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(4.dp))
                    OrbitIconButton(OrbitIconName.x, "关闭命令面板", onClick = onDismiss)
                }
                Spacer(Modifier.height(8.dp))
                if (items.isEmpty()) {
                    Box(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 28.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("没有匹配的命令或项目", color = colors.secondaryText, fontSize = 14.sp)
                    }
                } else {
                    Column(
                        modifier =
                            Modifier
                                .fillMaxWidth()
                                .heightIn(max = 360.dp)
                                .verticalScroll(rememberScrollState()),
                    ) {
                        for (entry in display) {
                            when (entry) {
                                is PaletteDisplay.Header -> {
                                    Text(
                                        entry.title,
                                        color = colors.secondaryText,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.padding(start = 4.dp, top = 10.dp, bottom = 4.dp),
                                    )
                                }
                                is PaletteDisplay.Row -> {
                                    paletteRowView(
                                        item = entry.item,
                                        selected = entry.index == selectedIndex,
                                        onClick = { runAction(entry.item.action) },
                                    )
                                }
                            }
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    "↑↓ 选择 · Enter 执行 · Esc 关闭",
                    color = colors.deactivatedText,
                    fontSize = 11.sp,
                    modifier = Modifier.padding(start = 4.dp),
                )
            }
        }
    }
}

private fun buildPaletteSections(
    state: OrbitAppState,
    query: String,
): List<PaletteSection> {
    val trimmed = query.trim()
    val sections = ArrayList<PaletteSection>()
    val recentIds = if (trimmed.isEmpty()) state.recentCommands() else emptyList()
    if (recentIds.isNotEmpty()) {
        sections +=
            PaletteSection(
                "最近使用",
                recentIds.map { id ->
                    val command = CommandCatalog.byId(id)
                    PaletteItem(
                        key = "recent-${command.id.name}",
                        title = command.title,
                        subtitle = paletteCommandSubtitle(state, command),
                        icon = command.icon,
                        action = PaletteAction.RunCommand(command),
                    )
                },
            )
    }
    val recentSet = recentIds.toSet()
    val commandEntries =
        if (trimmed.isEmpty()) {
            CommandCatalog.all.filterNot { it.id in recentSet }.map { it to null }
        } else {
            CommandCatalog.search(trimmed)
        }
    if (commandEntries.isNotEmpty()) {
        sections +=
            PaletteSection(
                if (trimmed.isEmpty()) "命令" else "匹配命令",
                commandEntries.map { (command, match) ->
                    PaletteItem(
                        key = "cmd-${command.id.name}",
                        title = command.title,
                        subtitle = paletteCommandSubtitle(state, command),
                        icon = command.icon,
                        action = PaletteAction.RunCommand(command),
                        match = match,
                    )
                },
            )
    }
    val projects =
        state.repo.projects
            .mapNotNull { project ->
                val match = if (trimmed.isEmpty()) null else fuzzyMatch(trimmed, project.title) ?: return@mapNotNull null
                Triple(project, match, project.title.length)
            }.sortedWith(compareByDescending<Triple<Project, FuzzyMatch?, Int>> { it.second?.score ?: 0 }.thenBy { it.third })
            .take(8)
    if (projects.isNotEmpty()) {
        sections +=
            PaletteSection(
                "项目",
                projects.map { (project, match, _) ->
                    PaletteItem(
                        key = "project-${project.id}",
                        title = project.title,
                        subtitle = "打开项目清单",
                        icon = OrbitIconName.folder,
                        action = PaletteAction.OpenProject(project),
                        match = match,
                    )
                },
            )
    }
    val tasks =
        if (trimmed.isEmpty()) {
            state.repo
                .taskList(
                    TaskListSpec(title = "最近任务", quickView = QuickView.OPEN),
                    TaskListOptions(sortKey = SortKey.CREATED, sortDirection = SortDirection.DESC),
                ).take(4)
        } else {
            state.repo
                .search(trimmed)
                .tasks
                .take(5)
        }
    if (tasks.isNotEmpty()) {
        sections +=
            PaletteSection(
                if (trimmed.isEmpty()) "最近任务" else "匹配任务",
                tasks.map { task ->
                    PaletteItem(
                        key = "task-${task.id}",
                        title = task.title,
                        subtitle = "打开任务详情",
                        icon = OrbitIconName.checkCircle2,
                        action = PaletteAction.OpenTask(task),
                        match = if (trimmed.isEmpty()) null else fuzzyMatch(trimmed, task.title),
                    )
                },
            )
    }
    return sections
}

private fun paletteCommandSubtitle(
    state: OrbitAppState,
    command: PaletteCommand,
): String =
    when (command.id) {
        CommandId.UNDO -> state.undoLabel?.let { "撤销：$it" } ?: "暂无可撤销操作"
        CommandId.REDO -> state.redoLabel?.let { "重做：$it" } ?: "暂无可重做操作"
        else -> command.subtitle
    }

@Composable
private fun paletteRowView(
    item: PaletteItem,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    val bringIntoView = remember { BringIntoViewRequester() }
    // 选中行底色 / 图标 / 标题随键盘上下移动平滑过渡（减弱动效由 orbitTransition 直接落位）。
    val colorSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard)
    val rowBackground by animateColorAsState(
        targetValue = if (selected) colors.accent.copy(alpha = 0.12f) else Color.Transparent,
        animationSpec = colorSpec,
        label = "palette-row-bg",
    )
    val iconColor by animateColorAsState(
        targetValue = if (selected) colors.accent else colors.iconText,
        animationSpec = colorSpec,
        label = "palette-row-icon",
    )
    val titleColor by animateColorAsState(
        targetValue = if (selected) colors.accent else colors.titleText,
        animationSpec = colorSpec,
        label = "palette-row-title",
    )
    LaunchedEffect(selected) {
        if (selected) runCatching { bringIntoView.bringIntoView() }
    }
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .bringIntoViewRequester(bringIntoView)
                .clip(OrbitShapes.small)
                .background(rowBackground)
                .orbitPressHighlight(interaction, OrbitShapes.small)
                .orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)
                .clickable(interactionSource = interaction, indication = null, role = Role.Button, onClick = onClick)
                .semantics {
                    contentDescription = "命令: ${item.title}"
                    this.selected = selected
                }.padding(horizontal = 10.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(item.icon, iconColor, size = 20.dp)
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            paletteHighlightedText(
                text = item.title,
                ranges = item.match?.ranges ?: emptyList(),
                color = titleColor,
                highlightColor = colors.accent,
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
            )
            Text(
                item.subtitle,
                color = colors.secondaryText,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun paletteHighlightedText(
    text: String,
    ranges: List<IntRange>,
    color: Color,
    highlightColor: Color,
    fontSize: androidx.compose.ui.unit.TextUnit,
    fontWeight: FontWeight?,
) {
    if (ranges.isEmpty()) {
        Text(
            text = text,
            color = color,
            fontSize = fontSize,
            fontWeight = fontWeight,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        return
    }
    val annotated =
        remember(text, ranges, highlightColor) {
            buildAnnotatedString {
                append(text)
                val span: SpanStyle = highlightSpanStyle(highlightColor)
                ranges.forEach { range ->
                    if (range.first >= 0 && range.last < text.length) addStyle(span, range.first, range.last + 1)
                }
            }
        }
    Text(
        text = annotated,
        color = color,
        fontSize = fontSize,
        fontWeight = fontWeight,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

private val shortcuthelpRows =
    listOf(
        "Ctrl/Cmd + N" to "新建任务",
        "Ctrl/Cmd + Z" to "撤销上一步",
        "Ctrl/Cmd + Shift + Z / Ctrl + Y" to "重做",
        "Ctrl/Cmd + F / K" to "全局搜索",
        "Ctrl/Cmd + Shift + P" to "打开命令面板",
        "Ctrl/Cmd + ," to "设置",
        "Esc" to "关闭弹层 / 返回上一页",
    )

private val querySyntaxRows =
    listOf(
        "自由词 / \"短语\"" to "标题、描述、子任务全文匹配（多个词 AND）",
        "-词" to "排除包含该词的任务",
        "project:名称 / 项目:名称" to "按项目筛选（含子项目）",
        "tag:名称 / 标签:名称" to "按标签筛选",
        "is:open / is:done" to "按完成状态筛选",
        "due:overdue|today|week|none" to "按截止状态筛选",
        "priority:>=3 / p:3" to "按优先级下限或精确档位筛选",
        "has:reminder|attachment|subtask" to "含提醒 / 附件 / 子任务",
    )

@Composable
private fun shortcutHelpOverlay(onDismiss: () -> Unit) {
    val colors = OrbitTheme.colors
    val scrimInteraction = remember { MutableInteractionSource() }
    val cardInteraction = remember { MutableInteractionSource() }
    OrbitModalPresence { presence ->
        Box(
            modifier =
                Modifier
                    .fillMaxSize()
                    .graphicsLayer { alpha = presence() }
                    .background(colors.background.copy(alpha = 0.32f))
                    .clickable(interactionSource = scrimInteraction, indication = null, onClick = onDismiss),
            contentAlignment = Alignment.Center,
        ) {
            Card(
                modifier =
                    Modifier
                        .padding(horizontal = 16.dp)
                        .widthIn(max = 560.dp)
                        .fillMaxWidth()
                        .orbitModalCard(presence)
                        .clickable(interactionSource = cardInteraction, indication = null, onClick = {})
                        .semantics { contentDescription = "快捷键与查询语法" },
                cornerRadius = OrbitShapes.radiusLarge.dp,
                insideMargin = PaddingValues(16.dp),
                colors = CardDefaults.defaultColors(colors.popup),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        "快捷键与查询语法",
                        color = colors.titleText,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.weight(1f),
                    )
                    OrbitIconButton(OrbitIconName.x, "关闭帮助", onClick = onDismiss)
                }
                Spacer(Modifier.height(8.dp))
                Column(
                    modifier = Modifier.fillMaxWidth().heightIn(max = 520.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text("桌面快捷键", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    for ((key, desc) in shortcuthelpRows) {
                        helpRow(key, desc)
                    }
                    Spacer(Modifier.height(6.dp))
                    Text("搜索查询语法", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    for ((syntax, desc) in querySyntaxRows) {
                        helpRow(syntax, desc)
                    }
                }
            }
        }
    }
}

@Composable
private fun helpRow(
    key: String,
    desc: String,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            key,
            color = colors.titleText,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier.width(170.dp),
        )
        Spacer(Modifier.width(8.dp))
        Text(desc, color = colors.secondaryText, fontSize = 12.sp, modifier = Modifier.weight(1f))
    }
}
