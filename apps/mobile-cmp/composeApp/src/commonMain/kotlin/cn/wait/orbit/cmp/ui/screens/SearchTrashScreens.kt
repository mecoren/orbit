package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.produceState
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.SearchQuery
import cn.wait.orbit.cmp.data.SearchQuickFilters
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.navigation.OrbitAppState
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import cn.wait.orbit.cmp.ui.components.OrbitStrikethroughText
import cn.wait.orbit.cmp.ui.components.OrbitHighlightedText
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.orbitCombinedClickable
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitItemMotion
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.rememberCompletionFlash
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.dueShortText
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSkeletonList
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.TaskRow
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitVerticalScrollBar
import cn.wait.orbit.cmp.ui.components.showCommandPalette
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/**
 * 全局搜索（对齐 Flutter `search_screen.dart`）：输入框自动聚焦 + 300ms 防抖，
 * 三路结果（任务/项目/评论）分段平铺；空关键词/无结果/有结果三态。
 */
@Composable
fun SearchScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    var query by remember { mutableStateOf("") }
    var debounced by remember { mutableStateOf("") }
    val parsed = remember(query) { SearchQuery.parse(query) }
    val focusRequester = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focusRequester.requestFocus() } }
    // 300ms 防抖：逐键全表扫描（标题/描述/评论）会在 20k 任务下阻塞输入。
    LaunchedEffect(query) {
        if (query.isBlank()) {
            debounced = ""
        } else {
            delay(300)
            debounced = query
        }
    }
    // 全文/结构化查询均移出主线程；区分加载/失败/空结果，防抖窗口内不再拿
    // 旧空结果误报「没有找到相关内容」（对齐 Flutter 搜索三态）。
    var result by remember {
        mutableStateOf(cn.wait.orbit.cmp.data.OrbitRepository.SearchResult(emptyList(), emptyList(), emptyList()))
    }
    var unmatched by remember { mutableStateOf<List<String>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val searchListState = rememberLazyListState()
    cn.wait.orbit.cmp.ui.components.OrbitTopBarScrollEffect { searchListState.animateScrollToItem(0) }
    LaunchedEffect(debounced, state.repo.tasksRevision, state.repo.projectsRevision) {
        if (debounced.isBlank()) {
            result = cn.wait.orbit.cmp.data.OrbitRepository.SearchResult(emptyList(), emptyList(), emptyList())
            unmatched = emptyList()
            loading = false
            error = null
        } else {
            loading = true
            error = null
            val effective = SearchQuery.parse(debounced)
            val outcome =
                withContext(Dispatchers.Default) {
                    runCatching {
                        if (effective.structured) {
                            val found = state.repo.searchQuery(effective)
                            found.result to found.unmatched
                        } else {
                            state.repo.search(debounced) to emptyList()
                        }
                    }
                }
            outcome
                .onSuccess {
                    result = it.first
                    unmatched = it.second
                    state.rememberSearch(debounced)
                }.onFailure { error = it.message ?: "搜索失败" }
            loading = false
        }
    }
    val effectiveQuery = remember(debounced) { SearchQuery.parse(debounced) }
    val pending = query.isNotBlank() && (query != debounced || loading)
    val empty = result.tasks.isEmpty() && result.projects.isEmpty() && result.comments.isEmpty()
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "搜索",
                actions = {
                    OrbitIconButton(
                        icon = OrbitIconName.ellipsis,
                        contentDescription = "打开命令面板",
                        onClick = { showCommandPalette(state, overlay) },
                    )
                },
            )
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        Box(modifier = Modifier.padding(horizontal = 16.dp)) {
            OrbitTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = "搜索任务 / 项目 / 评论",
                focusRequester = focusRequester,
                leading = { OrbitIcon(OrbitIconName.search, colors.secondaryText, size = 20.dp) },
                trailing = if (query.isNotEmpty()) {
                    {
                        OrbitIconButton(
                            icon = OrbitIconName.x,
                            contentDescription = "清除搜索",
                            onClick = { query = "" },
                            tint = colors.secondaryText,
                            size = 18.dp,
                            compact = true,
                        )
                    }
                } else {
                    null
                },
            )
        }
        if (parsed.tokens.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                parsed.tokens.forEach { token ->
                    OrbitChip(
                        text = "${token.label} ×",
                        selected = true,
                        onClick = { query = parsed.withoutToken(token) },
                    )
                }
                if (parsed.tokens.size > 1) {
                    OrbitChip(
                        text = "清除筛选",
                        selected = false,
                        onClick = { query = parsed.clearFilters() },
                    )
                }
            }
        }
        if (query.isBlank()) {
            val recent = state.recentSearches()
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
            ) {
                Spacer(Modifier.height(24.dp))
                Text(
                    "输入关键词，搜索任务、项目或评论",
                    color = colors.titleText,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "支持 project:名称、tag:名称、is:done、due:overdue、priority:>=3、has:reminder",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    lineHeight = 17.sp,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    "支持拼音与首字母：gzzj → 工作总结、gongzuo → 工作…",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    lineHeight = 17.sp,
                )
                if (recent.isNotEmpty()) {
                    val clearInteraction = remember { MutableInteractionSource() }
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 24.dp, bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        OrbitSectionLabel("最近搜索", modifier = Modifier.weight(1f))
                        Text(
                            "清除",
                            color = colors.accent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .orbitPressHighlight(clearInteraction, RoundedCornerShape(8.dp))
                                .orbitHoverFocusRing(clearInteraction, cornerRadius = 8.dp)
                                .orbitClickable(
                                    onClick = { state.clearRecentSearches() },
                                    interactionSource = clearInteraction,
                                )
                                .padding(horizontal = 8.dp, vertical = 6.dp)
                                .semantics { contentDescription = "清除最近搜索" },
                        )
                    }
                    recent.forEach { term ->
                        val termInteraction = remember { MutableInteractionSource() }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .orbitPressHighlight(termInteraction, RoundedCornerShape(10.dp))
                                .orbitHoverFocusRing(termInteraction, cornerRadius = 10.dp)
                                .orbitClickable(onClick = { query = term }, interactionSource = termInteraction)
                                .padding(horizontal = 4.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            OrbitIcon(OrbitIconName.clock, colors.secondaryText, size = 18.dp)
                            Spacer(Modifier.width(12.dp))
                            Text(
                                term,
                                color = colors.titleText,
                                fontSize = 14.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            OrbitIconButton(
                                icon = OrbitIconName.x,
                                contentDescription = "删除最近搜索：$term",
                                onClick = { state.removeRecentSearch(term) },
                                tint = colors.secondaryText,
                                size = 16.dp,
                                compact = true,
                            )
                        }
                    }
                }
                OrbitSectionLabel("快捷筛选", modifier = Modifier.padding(top = 20.dp, bottom = 8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    SearchQuickFilters.items.forEach { item ->
                        OrbitChip(
                            text = item.label,
                            selected = false,
                            onClick = { query = SearchQuickFilters.append(query, item.token) },
                        )
                    }
                }
                Spacer(Modifier.height(24.dp))
            }
            return@Column
        }
        if (error != null && empty) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                OrbitEmptyState(icon = OrbitIconName.triangleAlert, title = "搜索失败", hint = error)
            }
            return@Column
        }
        if (pending && empty) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(start = 16.dp, end = 16.dp, top = 8.dp),
            ) {
                Text(
                    "搜索中…",
                    color = colors.deactivatedText,
                    fontSize = 12.sp,
                    modifier = Modifier.padding(start = 4.dp, bottom = 10.dp),
                )
                OrbitSkeletonList(rows = 4)
            }
            return@Column
        }
        if (empty) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                OrbitEmptyState(
                    icon = OrbitIconName.search,
                    title = "没有找到相关内容",
                    hint = if (unmatched.isNotEmpty()) "未找到${unmatched.joinToString("、")}" else null,
                )
            }
            return@Column
        }
        val searchListPadding = PaddingValues(
            top = 8.dp,
            bottom = orbitBottomNavClearance(extra = 16.dp),
        )
        LazyColumn(
            state = searchListState,
            modifier = Modifier.fillMaxSize().orbitVerticalScrollBar(searchListState, searchListPadding),
            contentPadding = searchListPadding,
        ) {
            item(key = "result-summary") {
                Text(
                    "共 ${result.tasks.size} 个任务 · ${result.projects.size} 个项目 · ${result.comments.size} 条评论",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    modifier = Modifier.padding(start = 16.dp, top = 8.dp, bottom = 8.dp),
                )
            }
            if (result.tasks.isNotEmpty()) {
                item(key = "tasks-label") { OrbitSectionLabel("任务", modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) }
                // 对齐 Flutter：搜索结果只读（完成/删除进详情做），结果走虚拟化列表。
                val highlightTerms =
                    if (effectiveQuery.structured) effectiveQuery.highlightTerms else listOf(debounced)
                items(result.tasks, key = { "st-${it.id}" }, contentType = { "search-task" }) { task ->
                    SearchTaskResultRow(
                        task = task,
                        state = state,
                        highlightTerms = highlightTerms,
                        onClick = { state.openTask(task.id) },
                        modifier = orbitItemMotion(),
                    )
                }
            }
            if (result.projects.isNotEmpty()) {
                item(key = "projects-label") { OrbitSectionLabel("项目", modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) }
                items(result.projects, key = { "sp-${it.id}" }, contentType = { "search-project" }) { project ->
                    val interaction = remember { MutableInteractionSource() }
                    Row(
                        modifier = orbitItemMotion()
                            .fillMaxWidth()
                            .orbitPressHighlight(interaction, OrbitShapes.small)
                            .orbitHoverFocusRing(interaction, OrbitShapes.small)
                            .orbitClickable(
                                onClick = {
                                    state.openTaskList(TaskListSpec(title = project.title, projectId = project.id))
                                },
                                interactionSource = interaction,
                            )
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.size(10.dp).clip(CircleShape).background(hexColor(project.hexColor)))
                        Spacer(Modifier.width(16.dp))
                        OrbitHighlightedText(
                            text = project.title,
                            query = debounced,
                            color = colors.titleText,
                            highlightColor = colors.accent,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        OrbitIcon(OrbitIconName.chevronRight, colors.secondaryText, size = 22.dp)
                    }
                }
            }
            if (result.comments.isNotEmpty()) {
                item(key = "comments-label") { OrbitSectionLabel("评论", modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) }
                items(result.comments, key = { "sc-${it.second.id}" }, contentType = { "search-comment" }) { (task, comment) ->
                    val interaction = remember { MutableInteractionSource() }
                    Row(
                        modifier = orbitItemMotion()
                            .fillMaxWidth()
                            .orbitPressHighlight(interaction, OrbitShapes.small)
                            .orbitHoverFocusRing(interaction, OrbitShapes.small)
                            .orbitClickable(onClick = { state.openTask(task.id) }, interactionSource = interaction)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        OrbitIcon(OrbitIconName.messageCircle, colors.secondaryText, size = 22.dp)
                        Spacer(Modifier.width(16.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            OrbitHighlightedText(
                                text = comment.content,
                                query = debounced,
                                color = colors.titleText,
                                highlightColor = colors.accent,
                                fontSize = 14.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                "评论于「${task.title}」",
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
        }
    }
}

/**
 * 搜索结果任务行（第四十四轮升级为行内动作）：左侧勾选框直接完成/恢复，
 * 右侧删除按钮移入回收站，长按打开任务动作菜单（详情/复制/改期/删除等），
 * 均走 `OrbitAppState` 的统一撤销与多步历史；点击行本身进详情。
 */
@Composable
private fun SearchTaskResultRow(
    task: Task,
    state: OrbitAppState,
    highlightTerms: List<String>,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val today = todayLocal().epochDay()
    val done = task.done
    val overdue = !done && task.dueDate != null && task.dueDate < today
    val project = state.repo.project(task.projectId)
    val dueLabel = dueShortText(task, todayLocal())
    val interaction = remember { MutableInteractionSource() }
    val completionFlash = rememberCompletionFlash(done)
    val longPress = { showTaskActions(state, overlay, task.id) }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .drawBehind {
                val progress = completionFlash.value
                if (progress < 1f) drawRect(colors.accent.copy(alpha = CompletionFeedback.flashAlpha(progress)))
            }
            .orbitPressHighlight(interaction)
            .orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)
            .orbitCombinedClickable(onClick = onClick, onLongClick = longPress, interactionSource = interaction)
            .padding(start = 4.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
        verticalArrangement = Arrangement.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            OrbitCheckbox(
                checked = done,
                onClick = { state.completeTaskWithUndo(task.id) },
                priority = task.priority,
                modifier =
                    Modifier.semantics {
                        contentDescription = if (done) "恢复为待办" else "标记完成"
                    },
            )
            Spacer(Modifier.width(4.dp))
            Column(Modifier.weight(1f)) {
                OrbitStrikethroughText(
                    text = task.title,
                    done = done,
                    color = colors.titleText,
                    doneColor = colors.secondaryText,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    highlightQueries = highlightTerms,
                    highlightColor = colors.accent,
                )
                if (project != null) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        project.title,
                        color = if (project.hexColor.isNotBlank()) hexColor(project.hexColor) else colors.secondaryText,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (dueLabel != null) {
                Spacer(Modifier.width(4.dp))
                Text(
                    dueLabel,
                    color = if (overdue) OrbitOverdueRed else colors.accent,
                    fontSize = 12.sp,
                )
            }
            OrbitIconButton(
                icon = OrbitIconName.trash2,
                contentDescription = "删除任务",
                onClick = { state.deleteTaskWithUndo(task.id) },
                tint = colors.secondaryText,
                size = 18.dp,
                compact = true,
            )
        }
    }
    OrbitDivider(Modifier.padding(start = 16.dp))
}

/** 回收站：软删任务列表，恢复 / 彻底删除 / 清空。 */
@Composable
fun TrashScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val tasks = state.repo.trashTasks
    val retention = state.repo.settings.trashRetentionDays

    fun purge(task: cn.wait.orbit.cmp.data.model.Task) {
        cn.wait.orbit.cmp.ui.sheets.showConfirm(
            overlay,
            "彻底删除",
            "确定要彻底删除「${task.title}」吗？任务及其子任务、评论、提醒将一并被清除，删除后 5 秒内可撤销。",
            "彻底删除",
            true,
            holdSeconds = 3,
        ) {
            state.undoable("已彻底删除") { state.repo.purgeTask(task.id) }
        }
    }

    /** 清空回收站：两段式确认，每段 3 秒冷静期（对齐 Flutter/桌面 PURGE_HOLD_SECONDS）。 */
    fun purgeAll() {
        val count = tasks.size
        cn.wait.orbit.cmp.ui.sheets.showConfirm(
            overlay,
            "清空回收站",
            "确定要清空回收站中的 $count 个任务吗？任务及其子任务、评论、提醒将一并被清除。确认后还需再确认一次才会真正执行。",
            "继续",
            true,
            holdSeconds = 3,
        ) {
            cn.wait.orbit.cmp.ui.sheets.showConfirm(
                overlay,
                "再次确认：清空回收站",
                "即将永久删除 $count 个任务及其子任务、评论、提醒。执行后仅剩 5 秒撤销窗口（轻提示上点撤销可整批恢复）。",
                "清空回收站",
                true,
                holdSeconds = 3,
            ) {
                val before = state.repo.data
                val purged = state.repo.emptyTrash()
                state.recordUndoable("已清空回收站 $purged 项", before)
            }
        }
    }

    /** 行长按菜单：恢复 / 彻底删除（与行内按钮、侧滑共用同一销毁确认层）。 */
    fun showTrashMenu(task: cn.wait.orbit.cmp.data.model.Task) {
        overlay.show {
            cn.wait.orbit.cmp.ui.components.OrbitSheet(title = task.title, onDismiss = overlay::dismiss) {
                cn.wait.orbit.cmp.ui.components.OrbitActionRow(
                    icon = OrbitIconName.folderOpen,
                    title = "恢复",
                    onClick = {
                        overlay.dismiss()
                        state.undoable("已恢复任务") { state.repo.restoreTask(task.id) }
                    },
                    trailing = null,
                )
                cn.wait.orbit.cmp.ui.components.OrbitActionRow(
                    icon = OrbitIconName.trash2,
                    title = "彻底删除",
                    danger = true,
                    onClick = {
                        overlay.dismiss()
                        purge(task)
                    },
                    trailing = null,
                )
            }
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
            title = "回收站",
            subtitle = "${tasks.size} 项 · " + if (retention <= 0) "永久保留" else "保留 $retention 天",
            actions = {
            if (tasks.isNotEmpty()) {
            cn.wait.orbit.cmp.ui.components.OrbitTextButton("清空", onClick = { purgeAll() })
            }
            },
            )
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        if (tasks.isEmpty()) {
            OrbitEmptyState(
                icon = OrbitIconName.archive,
                title = "回收站是空的",
                hint = if (retention <= 0) "删除的任务会一直保留在这里" else "删除的任务会在这里保留 $retention 天",
            )
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = 16.dp,
                    end = 16.dp,
                    top = 16.dp,
                    bottom = orbitBottomNavClearance(extra = 16.dp),
                ),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(tasks, key = { it.id }, contentType = { "trash-row" }) { task ->
                    // 右滑恢复（蓝）/ 左滑彻底删除（红，二次确认），与待办列表同手势语言。
                    cn.wait.orbit.cmp.ui.components.SwipeTaskRow(
                        onComplete = {
                            state.undoable("已恢复任务") { state.repo.restoreTask(task.id) }
                        },
                        onDelete = { purge(task) },
                        rowBackground = colors.surface,
                        startLabel = "恢复",
                        startIcon = OrbitIconName.folderOpen,
                        endLabel = "彻底删除",
                        modifier = orbitItemMotion().clip(RoundedCornerShape(14.dp)),
                    ) {
                        OrbitCardBox(
                            modifier = Modifier.combinedClickable(
                                onClick = {},
                                onLongClick = { showTrashMenu(task) },
                            ),
                            padding = PaddingValues(14.dp),
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                val restoreInteraction = remember { MutableInteractionSource() }
                                val deleteInteraction = remember { MutableInteractionSource() }
                                Column(Modifier.weight(1f)) {
                                    Text(task.title, color = colors.bodyText, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                    val deleted = task.deletedAt?.let { dateFromEpochDay(it) }
                                    val remain = retention - (todayLocal().epochDay() - (task.deletedAt ?: todayLocal().epochDay()))
                                    val expired = retention > 0 && remain <= 0
                                    Text(
                                        "删除于 ${deleted?.month?.number ?: ""}月${deleted?.day ?: ""}日 · " +
                                            when {
                                                retention <= 0 -> "永久保留"
                                                expired -> "即将清除"
                                                else -> "剩余 $remain 天"
                                            },
                                        color = if (expired) colors.destructive else colors.secondaryText,
                                        fontSize = 11.sp,
                                    )
                                }
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    "恢复",
                                    color = colors.accent,
                                    fontSize = 13.sp,
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(colors.accent.copy(alpha = 0.10f))
                                        .orbitPressHighlight(restoreInteraction, CircleShape)
                                        .orbitHoverFocusRing(restoreInteraction, CircleShape)
                                        .orbitClickable(
                                            onClick = {
                                                state.undoable("已恢复任务") { state.repo.restoreTask(task.id) }
                                            },
                                            interactionSource = restoreInteraction,
                                        )
                                        .padding(horizontal = 12.dp, vertical = 6.dp),
                                )
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    "删除",
                                    color = colors.destructive,
                                    fontSize = 13.sp,
                                    modifier = Modifier
                                        .clip(CircleShape)
                                        .background(colors.destructive.copy(alpha = 0.08f))
                                        .orbitPressHighlight(deleteInteraction, CircleShape)
                                        .orbitHoverFocusRing(deleteInteraction, CircleShape)
                                        .orbitClickable(
                                            onClick = { purge(task) },
                                            interactionSource = deleteInteraction,
                                        )
                                        .padding(horizontal = 12.dp, vertical = 6.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
        }
    }
}
