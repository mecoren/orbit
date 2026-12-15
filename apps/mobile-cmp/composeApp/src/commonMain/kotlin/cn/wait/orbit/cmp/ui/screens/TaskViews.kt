package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.ExperimentalFoundationApi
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.hexColor
import top.yukonga.miuix.kmp.basic.Text

enum class BoardGroupBy(val label: String) {
    STATUS("按状态"),
    PRIORITY("按优先级"),
    PROJECT("按项目"),
}

private data class BoardColumn(val key: String, val label: String, val colorHex: String, val tasks: List<Task>)

private fun boardColumns(tasks: List<Task>, groupBy: BoardGroupBy, state: OrbitAppState): List<BoardColumn> =
    when (groupBy) {
        BoardGroupBy.STATUS -> TaskStatus.entries.map { status ->
            BoardColumn(
                key = status.name,
                label = statusLabel(status),
                colorHex = when (status) {
                    TaskStatus.PENDING -> "#6B7280"
                    TaskStatus.DOING -> "#3B82F6"
                    TaskStatus.DONE -> "#22C55E"
                },
                tasks = tasks.filter { it.status == status },
            )
        }
        BoardGroupBy.PRIORITY -> (5 downTo 0).map { level ->
            BoardColumn(
                key = "p$level",
                label = if (level == 0) "无优先级" else "P$level ${Priority.label(level)}",
                colorHex = Priority.color(level),
                tasks = tasks.filter { it.priority == level },
            )
        }.filter { it.tasks.isNotEmpty() }.ifEmpty { emptyList() }
        BoardGroupBy.PROJECT -> {
            val groups = state.repo.activeProjects.map { project ->
                BoardColumn(
                    key = "proj-${project.id}",
                    label = project.title,
                    colorHex = project.hexColor,
                    tasks = tasks.filter { it.projectId == project.id },
                )
            } + BoardColumn(
                key = "ungrouped",
                label = "未分组",
                colorHex = "#9CA3AF",
                tasks = tasks.filter { it.projectId == null },
            )
            groups.filter { it.tasks.isNotEmpty() }
        }
    }

/** 看板：横向滚动分列，卡片点击进详情、勾选完成。 */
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
) {
    val colors = OrbitTheme.colors
    val columns = remember(tasks, groupBy, state.repo.projectsRevision, state.repo.labelsRevision) { boardColumns(tasks, groupBy, state) }
    Row(
        modifier = modifier
            .fillMaxSize()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (columns.isEmpty()) {
            Text("没有任务", color = colors.secondaryText, fontSize = 13.sp)
        }
        columns.forEach { column ->
            Column(
                modifier = Modifier
                    .width(240.dp)
                    .fillMaxSize(),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.size(8.dp).clip(CircleShape).background(hexColor(column.colorHex)))
                    Spacer(Modifier.width(6.dp))
                    Text(column.label, color = colors.titleText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text(column.tasks.size.toString(), color = colors.secondaryText, fontSize = 11.sp)
                }
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    contentPadding = PaddingValues(
                        bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
                    ),
                ) {
                    items(column.tasks, key = { it.id }) { task ->
                        OrbitBoardCard(
                            task = task,
                            repo = state,
                            selected = selectionMode && task.id in selectedIds,
                            onOpen = { if (selectionMode) onToggleSelect(task.id) else onOpen(task.id) },
                            onToggle = {
                                if (selectionMode) onToggleSelect(task.id)
                                else state.completeTaskWithUndo(task.id)
                            },
                            onLongPress = { onLongPress(task.id) },
                        )
                    }
                    if (column.tasks.isEmpty()) {
                        item { Text("暂无", color = colors.deactivatedText, fontSize = 11.sp) }
                    }
                }
            }
        }
    }
}

@Composable
@OptIn(ExperimentalFoundationApi::class)
private fun OrbitBoardCard(
    task: Task,
    repo: OrbitAppState,
    selected: Boolean,
    onOpen: () -> Unit,
    onToggle: () -> Unit,
    onLongPress: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val project = repo.repo.project(task.projectId)
    val shape = RoundedCornerShape(12.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.surface)
            .then(if (selected) Modifier.border(1.5.dp, colors.accent, shape) else Modifier)
            .combinedClickable(onClick = onOpen, onLongClick = onLongPress)
            .padding(10.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            OrbitCheckbox(checked = task.done, onClick = onToggle, priority = task.priority)
            Text(
                task.title,
                color = if (task.done) colors.deactivatedText else colors.bodyText,
                fontSize = 13.sp,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).padding(top = 10.dp),
            )
        }
        val due = dueDateText(task.dueDate, task.dueTime)
        if (due != null || project != null) {
            Row(modifier = Modifier.padding(start = 40.dp, top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                if (due != null) {
                    Text(due, color = colors.secondaryText, fontSize = 10.sp)
                }
                if (due != null && project != null) {
                    Text(" · ", color = colors.deactivatedText, fontSize = 10.sp)
                }
                if (project != null) {
                    Box(Modifier.size(6.dp).clip(CircleShape).background(hexColor(project.hexColor)))
                    Spacer(Modifier.width(4.dp))
                    Text(project.title, color = colors.secondaryText, fontSize = 10.sp, maxLines = 1)
                }
            }
        }
    }
}

/** 表格：完成 / 标题 / 优先级 / 截止 四列（窄屏可读，行点击进详情）。 */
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
    Column(modifier = modifier.fillMaxSize()) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Spacer(Modifier.width(44.dp))
            Text("任务", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            Text("优先级", color = colors.secondaryText, fontSize = 11.sp, modifier = Modifier.width(56.dp))
            Text("截止", color = colors.secondaryText, fontSize = 11.sp, modifier = Modifier.width(92.dp))
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                bottom = orbitBottomNavClearance(extra = if (selectionMode) 80.dp else 16.dp),
            ),
        ) {
            items(tasks, key = { it.id }) { task ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .combinedClickable(
                            onClick = {
                                if (selectionMode) onToggleSelect(task.id) else onOpen(task.id)
                            },
                            onLongClick = { onLongPress(task.id) },
                        )
                        .padding(end = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OrbitCheckbox(
                        checked = if (selectionMode) task.id in selectedIds else task.done,
                        onClick = {
                            if (selectionMode) onToggleSelect(task.id)
                            else state.completeTaskWithUndo(task.id)
                        },
                        priority = task.priority,
                    )
                    Text(
                        task.title,
                        color = if (task.done) colors.deactivatedText else colors.bodyText,
                        fontSize = 13.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Row(Modifier.width(56.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(7.dp).clip(CircleShape).background(hexColor(Priority.color(task.priority))))
                        Spacer(Modifier.width(4.dp))
                        Text(if (task.priority == 0) "无" else "P${task.priority}", color = colors.secondaryText, fontSize = 11.sp)
                    }
                    Text(
                        dueDateText(task.dueDate, task.dueTime) ?: "—",
                        color = colors.secondaryText,
                        fontSize = 11.sp,
                        maxLines = 1,
                        modifier = Modifier.width(92.dp),
                    )
                }
                Box(Modifier.fillMaxWidth().height(1.dp).background(colors.divider))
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
