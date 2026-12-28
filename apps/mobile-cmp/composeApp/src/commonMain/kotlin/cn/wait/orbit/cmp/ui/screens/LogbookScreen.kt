@file:Suppress("FunctionNaming")

package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TaskGrouping
import cn.wait.orbit.cmp.data.filterLogbook
import cn.wait.orbit.cmp.data.summarizeLogbook
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.TaskRow
import cn.wait.orbit.cmp.ui.components.orbitItemMotion
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.sheets.showProjectPicker
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import top.yukonga.miuix.kmp.basic.Text

private val LogbookRanges =
    listOf<Pair<Int?, String>>(
        null to "全部",
        7 to "近 7 天",
        30 to "近 30 天",
        90 to "近 90 天",
    )

/**
 * Logbook 完成历史：按本地完成日倒序分组，支持项目/时间范围筛选、恢复与删除撤销。
 * 分组口径复用 [TaskGrouping.groupDoneByDay]；过滤/摘要为 [filterLogbook]/[summarizeLogbook] 纯函数。
 */
@Composable
fun LogbookScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val repo = state.repo
    var projectId by remember { mutableStateOf<Long?>(null) }
    var rangeDays by remember { mutableStateOf<Int?>(null) }
    val today = todayLocal()
    val todayDay = today.epochDay()
    val activeTasks = remember(repo.tasksRevision) { repo.activeTasks }
    val filtered =
        remember(activeTasks, projectId, rangeDays, todayDay) {
            filterLogbook(activeTasks, todayDay, rangeDays, projectId)
        }
    val summary = remember(filtered) { summarizeLogbook(filtered) }
    val groups = remember(filtered, today) { TaskGrouping.groupDoneByDay(filtered, today) }
    val project = repo.project(projectId)

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "完成历史",
                subtitle = "累计完成 ${summary.total} 项 · 活跃 ${summary.activeDays} 天",
                onBack = { state.back() },
            )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding =
                PaddingValues(
                    top = 56.dp + 8.dp,
                    bottom = orbitBottomNavClearance(extra = 16.dp),
                ),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item(key = "logbook-filters") {
                Column(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        LogbookRanges.forEach { (days, label) ->
                            OrbitChip(
                                text = label,
                                selected = rangeDays == days,
                                onClick = { rangeDays = days },
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip(
                            text = project?.title ?: "全部项目",
                            selected = projectId != null,
                            onClick = {
                                showProjectPicker(state, overlay, projectId) { picked -> projectId = picked }
                            },
                        )
                        if (projectId != null || rangeDays != null) {
                            OrbitChip(
                                text = "清除筛选",
                                selected = false,
                                onClick = {
                                    projectId = null
                                    rangeDays = null
                                },
                            )
                        }
                    }
                }
            }
            if (filtered.isEmpty()) {
                item(key = "logbook-empty") {
                    OrbitEmptyState(
                        icon = OrbitIconName.trophy,
                        title = if (projectId != null || rangeDays != null) "当前筛选下没有完成记录" else "还没有完成记录",
                        hint = "完成任务后会按本地完成日归档到这里",
                    )
                }
            }
            groups.forEach { group ->
                item(key = "logbook-head-${group.title}") {
                    Row(
                        modifier =
                            Modifier
                                .fillMaxWidth()
                                .padding(start = 16.dp, end = 16.dp, top = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(group.title, color = colors.secondaryText, fontSize = 13.sp)
                        Spacer(Modifier.weight(1f))
                        Text("${group.tasks.size} 项", color = colors.deactivatedText, fontSize = 12.sp)
                    }
                }
                itemsIndexed(
                    items = group.tasks,
                    key = { _, task -> "logbook-${task.id}" },
                    contentType = { _, _ -> "logbook-task" },
                ) { index, task ->
                    Row(modifier = orbitItemMotion().padding(horizontal = 12.dp)) {
                        TaskRow(
                            task = task,
                            repo = repo,
                            onToggle = { state.completeTaskWithUndo(task.id) },
                            onOpen = { state.openTask(task.id) },
                            onLongPress = { showTaskActions(state, overlay, task.id) },
                            showProject = projectId == null,
                            showDetail = repo.settings.showDetail,
                            showTags = repo.settings.showTags,
                            edge = OrbitCardEdge.of(index, group.tasks.size),
                            trailing = {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Spacer(Modifier.width(2.dp))
                                    OrbitIconButton(
                                        icon = OrbitIconName.undo,
                                        contentDescription = "恢复为待办",
                                        onClick = { state.completeTaskWithUndo(task.id) },
                                        size = 17.dp,
                                        compact = true,
                                    )
                                    OrbitIconButton(
                                        icon = OrbitIconName.trash2,
                                        contentDescription = "删除任务",
                                        onClick = { state.deleteTaskWithUndo(task.id) },
                                        tint = colors.deactivatedText,
                                        size = 17.dp,
                                        compact = true,
                                    )
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}
