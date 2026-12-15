package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.weekdayText
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.TaskRow
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.Text

/** 全局搜索：任务 / 项目 / 评论三段结果，空关键词显示提示。 */
@Composable
fun SearchScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    var query by remember { mutableStateOf("") }
    // 250ms 防抖：逐键全表扫描（标题/描述/评论）会在 20k 任务下阻塞输入。
    var debounced by remember { mutableStateOf("") }
    LaunchedEffect(query) {
        if (query.isBlank()) {
            debounced = ""
        } else {
            delay(250)
            debounced = query
        }
    }
    val result = remember(debounced, state.repo.tasksRevision, state.repo.projectsRevision) { state.repo.search(debounced) }
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(title = "搜索", subtitle = "任务 · 项目 · 评论")
        Box(modifier = Modifier.padding(horizontal = 16.dp)) {
            OrbitTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = "搜索任务标题、描述、评论…",
                leading = { OrbitIcon(OrbitIconName.search, colors.iconText, size = 18.dp) },
            )
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 12.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (query.isBlank()) {
                item(key = "hint") {
                    OrbitEmptyState(
                        icon = OrbitIconName.search,
                        title = "输入关键词开始搜索",
                        hint = "支持任务标题、描述、项目名与评论",
                    )
                }
            } else {
                if (result.tasks.isNotEmpty()) {
                    item(key = "tasks-label") { OrbitSectionLabel("任务") }
                    // 对齐 Flutter：搜索结果只读（完成/删除进详情做），结果走虚拟化列表。
                    items(result.tasks, key = { "st-${it.id}" }) { task ->
                        SearchTaskResultRow(task = task, state = state, onClick = { state.openTask(task.id) })
                    }
                }
                if (result.projects.isNotEmpty()) {
                    item(key = "projects-label") { OrbitSectionLabel("项目") }
                    items(result.projects, key = { "sp-${it.id}" }) { project ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    state.openTaskList(TaskListSpec(title = project.title, projectId = project.id))
                                }
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(Modifier.size(10.dp).clip(CircleShape).background(hexColor(project.hexColor)))
                            Spacer(Modifier.width(10.dp))
                            Text(project.title, color = colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
                            OrbitIcon(OrbitIconName.chevronRight, colors.deactivatedText, size = 16.dp)
                        }
                        OrbitDivider(Modifier.padding(start = 16.dp))
                    }
                }
                if (result.comments.isNotEmpty()) {
                    item(key = "comments-label") { OrbitSectionLabel("评论") }
                    items(result.comments, key = { "sc-${it.second.id}" }) { (task, comment) ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { state.openTask(task.id) }
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                        ) {
                            Text(comment.content, color = colors.bodyText, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            Spacer(Modifier.padding(top = 2.dp))
                            Text("评论于「${task.title}」", color = colors.secondaryText, fontSize = 12.sp, maxLines = 1)
                        }
                        OrbitDivider(Modifier.padding(start = 16.dp))
                    }
                }
                if (result.tasks.isEmpty() && result.projects.isEmpty() && result.comments.isEmpty()) {
                    item(key = "none") {
                        OrbitEmptyState(icon = OrbitIconName.search, title = "没有找到「$query」")
                    }
                }
            }
        }
    }
}

/**
 * 搜索结果任务行（对齐 Flutter `_TaskResultRow`）：只读跳板，
 * 不带勾选框与侧滑——完成/删除操作进详情做。
 */
@Composable
private fun SearchTaskResultRow(task: Task, state: OrbitAppState, onClick: () -> Unit) {
    val colors = OrbitTheme.colors
    val today = todayLocal().epochDay()
    val done = task.done
    val overdue = !done && task.dueDate != null && task.dueDate < today
    val project = state.repo.project(task.projectId)
    val due = dueDateText(task.dueDate, task.dueTime, todayLocal())
    val ring = when {
        done -> colors.accent
        else -> Priority.ringColor(task.priority)?.let(::hexColor) ?: colors.secondaryText
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            OrbitIcon(if (done) OrbitIconName.checkCircle2 else OrbitIconName.circle, ring, size = 20.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(
                    task.title,
                    color = if (done) colors.deactivatedText else colors.titleText,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    textDecoration = if (done) TextDecoration.LineThrough else null,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (project != null) {
                    Text(
                        project.title,
                        color = hexColor(project.hexColor),
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (due != null) {
                Spacer(Modifier.width(8.dp))
                Text(
                    due,
                    color = if (overdue) colors.destructive else colors.accent,
                    fontSize = 12.sp,
                )
            }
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
            "「${task.title}」将被永久删除，无法恢复。",
            "删除",
            true,
        ) {
            state.undoable("已彻底删除") { state.repo.purgeTask(task.id) }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "回收站",
            subtitle = "${tasks.size} 项 · " + if (retention <= 0) "永久保留" else "保留 $retention 天",
            actions = {
                if (tasks.isNotEmpty()) {
                    cn.wait.orbit.cmp.ui.components.OrbitTextButton("清空", onClick = {
                        cn.wait.orbit.cmp.ui.sheets.showConfirm(
                            overlay,
                            "清空回收站",
                            "将彻底删除 ${tasks.size} 项任务，无法恢复。",
                            "清空",
                            true,
                        ) {
                            val before = state.repo.data
                            val count = state.repo.emptyTrash()
                            state.showToast("已清空 $count 项", "撤销") { state.repo.restore(before) }
                        }
                    })
                }
            },
        )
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
                items(tasks, key = { it.id }) { task ->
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
                        modifier = Modifier.clip(RoundedCornerShape(14.dp)),
                    ) {
                        OrbitCardBox(padding = PaddingValues(14.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(task.title, color = colors.bodyText, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                    val deleted = task.deletedAt?.let { dateFromEpochDay(it) }
                                    val remain = retention - (todayLocal().epochDay() - (task.deletedAt ?: todayLocal().epochDay()))
                                    Text(
                                        "删除于 ${deleted?.month?.number ?: ""}月${deleted?.day ?: ""}日 · " +
                                            if (retention <= 0) "永久保留" else "剩余 $remain 天",
                                        color = colors.secondaryText,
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
                                        .clickable {
                                            state.undoable("已恢复任务") { state.repo.restoreTask(task.id) }
                                        }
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
                                        .clickable { purge(task) }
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
