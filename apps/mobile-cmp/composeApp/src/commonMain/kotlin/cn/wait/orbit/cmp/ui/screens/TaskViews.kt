package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitMyDayAmber
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitStarYellow
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.OrbitTodoAccent
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.formatReminderClock
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.BOARD_WINDOW_PAGE
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.TASK_WINDOW_PAGE
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.nextWindowLimit
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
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
    val now = Clock.System.now().toEpochMilliseconds()
    val columnLimits = remember { mutableStateMapOf<String, Int>() }
    Row(
        modifier = modifier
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
                    .fillMaxSize(),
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
                    Text(
                        "暂无任务",
                        color = colors.secondaryText.copy(alpha = 0.7f),
                        fontSize = 12.sp,
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(visible, key = { it.id }) { task ->
                            BoardCard(
                                state = state,
                                task = task,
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
                            )
                        }
                        if (total > visible.size) {
                            item(key = "more") {
                                Text(
                                    "还有 ${total - visible.size} 条 · 加载更多",
                                    color = colors.accent,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clickable {
                                            columnLimits[column.key] = nextWindowLimit(limit, total, BOARD_WINDOW_PAGE)
                                        }
                                        .padding(top = 6.dp, bottom = 10.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
@OptIn(ExperimentalFoundationApi::class)
private fun BoardCard(
    state: OrbitAppState,
    task: Task,
    today: LocalDate,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    showProjectTitle: Boolean,
    onOpen: () -> Unit,
    onToggleDone: () -> Unit,
    onLongPress: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val todayDay = today.epochDay()
    val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
    val dueLabel = dueShortText(task, today)
    val reminder = displayReminder(task, now)
    val pct = task.percentDone
    val dots = state.repo.labelsOf(task).take(4)
    val project = state.repo.project(task.projectId)
    val shape = OrbitShapes.medium
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.surface)
            .border(1.dp, if (selected) OrbitTodoAccent else colors.outline, shape)
            .combinedClickable(onClick = onOpen, onLongClick = onLongPress)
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
                        if (selected) OrbitTodoAccent else colors.secondaryText,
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
            Text(
                task.title,
                color = if (task.done) colors.secondaryText else colors.bodyText,
                fontSize = 14.sp,
                lineHeight = 18.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                textDecoration = if (task.done) TextDecoration.LineThrough else null,
                modifier = Modifier.weight(1f),
            )
            if (task.favorite) {
                Spacer(Modifier.width(4.dp))
                OrbitIcon(OrbitIconName.star, OrbitStarYellow, size = 14.dp)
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
    val visibleTasks = remember(tasks, limit) { tasks.take(limit) }
    Column(modifier = modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 12.dp, end = 12.dp, top = 8.dp)
                .height(32.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spacer(Modifier.width(48.dp))
            Spacer(Modifier.width(8.dp))
            // 标题列内前 64dp 与行内星标/我的一天开关同宽占位（列宽分配与行一致，
            // 项目/标签/截止/时长四列与数据行逐像素对齐）。
            HeaderCell("标题", 11.sp, colors, Modifier.weight(4f).padding(start = 64.dp))
            HeaderCell("项目", 11.sp, colors, Modifier.weight(2f))
            Box(Modifier.width(36.dp), contentAlignment = Alignment.Center) {
                Text("标签", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
            Box(Modifier.width(76.dp), contentAlignment = Alignment.CenterEnd) {
                Text("截止", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
            Box(Modifier.width(44.dp), contentAlignment = Alignment.CenterEnd) {
                Text("时长", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
            ),
        ) {
            items(visibleTasks, key = { it.id }) { task ->
                TableRow(
                    state = state,
                    task = task,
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
            if (tasks.size > visibleTasks.size) {
                item(key = "table-more") {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { limit = nextWindowLimit(limit, tasks.size) }
                            .padding(vertical = 14.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            "已显示 ${visibleTasks.size} / ${tasks.size} 条 · 加载更多",
                            color = colors.accent,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            if (tasks.isEmpty()) {
                item {
                    Box(Modifier.fillMaxWidth().padding(40.dp), contentAlignment = Alignment.Center) {
                        Text("没有任务", color = colors.deactivatedText, fontSize = 12.sp)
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
@OptIn(ExperimentalFoundationApi::class)
private fun TableRow(
    state: OrbitAppState,
    task: Task,
    today: LocalDate,
    now: Long,
    selecting: Boolean,
    selected: Boolean,
    onOpen: () -> Unit,
    onToggleDone: () -> Unit,
    onLongPress: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val todayDay = today.epochDay()
    val overdue = !task.done && task.dueDate != null && task.dueDate < todayDay
    val dueLabel = dueShortText(task, today)
    val reminder = displayReminder(task, now)
    val pct = task.percentDone
    val dots = state.repo.labelsOf(task).take(2)
    val project = state.repo.project(task.projectId)
    val duration = formatDurationMinutes(task.durationMinutes)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(56.dp)
            .background(if (selected) colors.accent.copy(alpha = 0.10f) else Color.Transparent)
            .combinedClickable(onClick = onOpen, onLongClick = onLongPress)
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
                    state.undoable(if (inMyDay) "已移出我的一天" else "已加入我的一天") {
                        state.repo.setMyDay(task.id, !inMyDay)
                    }
                },
            )
            Text(
                task.title,
                color = if (task.done) colors.secondaryText else colors.bodyText,
                fontSize = 13.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textDecoration = if (task.done) TextDecoration.LineThrough else null,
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
        Box(Modifier.width(36.dp), contentAlignment = Alignment.Center) {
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
        Row(
            modifier = Modifier.width(76.dp),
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
        Box(Modifier.width(44.dp), contentAlignment = Alignment.CenterEnd) {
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
