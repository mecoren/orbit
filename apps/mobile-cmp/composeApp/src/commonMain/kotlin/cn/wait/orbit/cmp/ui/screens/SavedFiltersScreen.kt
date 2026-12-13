package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.Text

/** 保存筛选器：列表 + 条件构建器（状态/优先级/项目/标签/截止/开关）。 */
@Composable
fun SavedFiltersScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val filters = state.repo.data.savedFilters
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "筛选器",
            subtitle = "${filters.size} 个已保存",
            onBack = { state.back() },
            actions = {
                OrbitIconButton(OrbitIconName.plus, "新建筛选器", onClick = { showFilterEditor(state, overlay, null) })
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (filters.isEmpty()) {
                item {
                    OrbitEmptyState(
                        OrbitIconName.filter,
                        "还没有筛选器",
                        "把常用条件保存下来，一键回到同一批任务",
                    )
                }
            }
            filters.forEach { filter ->
                item(key = filter.id) {
                    OrbitCardBox(
                        padding = PaddingValues(14.dp),
                        onClick = {
                            state.openTaskList(
                                TaskListSpec(title = filter.name, conditions = filter.conditions),
                            )
                        },
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            OrbitIcon(OrbitIconName.filter, OrbitTheme.colors.accent, size = 18.dp)
                            Spacer(Modifier.width(10.dp))
                            Column(Modifier.weight(1f)) {
                                Text(filter.name, color = OrbitTheme.colors.bodyText, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                                Text(
                                    conditionSummary(filter.conditions),
                                    color = OrbitTheme.colors.secondaryText,
                                    fontSize = 11.sp,
                                )
                            }
                            Text(
                                "${state.repo.activeTasks.count { TaskQuery.matchesConditions(it, filter.conditions) }} 项",
                                color = OrbitTheme.colors.secondaryText,
                                fontSize = 12.sp,
                            )
                            OrbitIconButton(OrbitIconName.ellipsis, "筛选器操作", onClick = {
                                overlay.show {
                                    OrbitSheet(title = filter.name, onDismiss = overlay::dismiss) {
                                        OrbitActionRow(OrbitIconName.pencil, "编辑", onClick = {
                                            showFilterEditor(state, overlay, filter)
                                        }, trailing = null)
                                        OrbitActionRow(OrbitIconName.layers2, "应用", onClick = {
                                            overlay.dismiss()
                                            state.openTaskList(TaskListSpec(title = filter.name, conditions = filter.conditions))
                                        }, trailing = null)
                                        OrbitDivider()
                                        OrbitActionRow(OrbitIconName.trash2, "删除", danger = true, onClick = {
                                            showConfirm(overlay, "删除筛选器", "确定删除「${filter.name}」？", "删除", true) {
                                                state.repo.deleteSavedFilter(filter.id)
                                                overlay.dismiss()
                                            }
                                        }, trailing = null)
                                    }
                                }
                            }, size = 16.dp)
                        }
                    }
                }
            }
        }
    }
}

fun conditionSummary(c: TaskFilterConditions): String {
    val parts = mutableListOf<String>()
    if (c.keyword.isNotBlank()) parts += "关键词「${c.keyword}」"
    if (c.statuses.isNotEmpty()) parts += c.statuses.joinToString("/") { statusLabel(it) }
    if (c.priorities.isNotEmpty()) parts += c.priorities.sortedDescending().joinToString("/") { "P$it" }
    if (c.projectIds.isNotEmpty()) parts += "${c.projectIds.size} 个项目"
    if (c.labelIds.isNotEmpty()) parts += "${c.labelIds.size} 个标签"
    if (c.favoriteOnly) parts += "收藏"
    if (c.myDayOnly) parts += "我的一天"
    if (c.hasReminder) parts += "有提醒"
    if (c.hasAttachment) parts += "有附件"
    c.dueWithinDays?.let { parts += "截止 ${it} 天内" }
    return parts.ifEmpty { listOf("所有任务") }.joinToString(" · ")
}

private fun showFilterEditor(state: OrbitAppState, overlay: OrbitOverlayState, existing: SavedFilter?) {
    overlay.show {
        var name by remember { mutableStateOf(existing?.name ?: "") }
        var conditions by remember {
            mutableStateOf(existing?.conditions ?: TaskFilterConditions())
        }
        OrbitSheet(title = if (existing == null) "新建筛选器" else "编辑筛选器", onDismiss = overlay::dismiss) {
            OrbitTextField(name, { name = it }, "筛选器名称（如：本周工作）")
            Spacer(Modifier.height(12.dp))
            Text("状态", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TaskStatus.entries.forEach { status ->
                    OrbitChip(
                        statusLabel(status),
                        status in conditions.statuses,
                        onClick = {
                            conditions = conditions.copy(
                                statuses = if (status in conditions.statuses) conditions.statuses - status
                                else conditions.statuses + status,
                            )
                        },
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
            Text("优先级", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                (0..5).forEach { level ->
                    OrbitChip(
                        if (level == 0) "无" else "P$level",
                        level in conditions.priorities,
                        onClick = {
                            conditions = conditions.copy(
                                priorities = if (level in conditions.priorities) conditions.priorities - level
                                else conditions.priorities + level,
                            )
                        },
                        dotColor = hexColor(Priority.color(level)),
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
            Text("项目", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                state.repo.activeProjects.forEach { project ->
                    OrbitChip(
                        project.title,
                        project.id in conditions.projectIds,
                        onClick = {
                            conditions = conditions.copy(
                                projectIds = if (project.id in conditions.projectIds) conditions.projectIds - project.id
                                else conditions.projectIds + project.id,
                            )
                        },
                        dotColor = hexColor(project.hexColor),
                    )
                }
            }
            if (state.repo.labels.isNotEmpty()) {
                Spacer(Modifier.height(10.dp))
                Text("标签", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Row(modifier = Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    state.repo.labels.forEach { label ->
                        OrbitChip(
                            label.title,
                            label.id in conditions.labelIds,
                            onClick = {
                                conditions = conditions.copy(
                                    labelIds = if (label.id in conditions.labelIds) conditions.labelIds - label.id
                                    else conditions.labelIds + label.id,
                                )
                            },
                            dotColor = hexColor(label.hexColor),
                        )
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            Text("截止", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(null to "不限", 0 to "今天", 7 to "7 天内", 30 to "30 天内").forEach { (days, label) ->
                    OrbitChip(label, conditions.dueWithinDays == days, onClick = {
                        conditions = conditions.copy(dueWithinDays = days)
                    })
                }
            }
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitChip("仅收藏", conditions.favoriteOnly, onClick = {
                    conditions = conditions.copy(favoriteOnly = !conditions.favoriteOnly)
                })
                OrbitChip("我的一天", conditions.myDayOnly, onClick = {
                    conditions = conditions.copy(myDayOnly = !conditions.myDayOnly)
                })
                OrbitChip("有提醒", conditions.hasReminder, onClick = {
                    conditions = conditions.copy(hasReminder = !conditions.hasReminder)
                })
                OrbitChip("有附件", conditions.hasAttachment, onClick = {
                    conditions = conditions.copy(hasAttachment = !conditions.hasAttachment)
                })
            }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                OrbitPrimaryButton(
                    "保存",
                    onClick = {
                        if (existing == null) {
                            state.repo.createSavedFilter(name, conditions)
                        } else {
                            state.repo.updateSavedFilter(existing.id, name, conditions)
                        }
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                    enabled = name.isNotBlank(),
                )
            }
        }
    }
}
