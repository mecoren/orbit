package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import kotlinx.serialization.json.Json
import top.yukonga.miuix.kmp.basic.Text

private val conflictJson = Json { ignoreUnknownKeys = true }

private data class DiffLine(val label: String, val winner: String, val loser: String)

private data class DiffResult(val broken: Boolean, val lines: List<DiffLine>)

/**
 * 同步冲突记录（对齐 Flutter sync_conflicts_page.dart）。
 *
 * 只展示真并发留档：胜方已写入当前数据；页面只能「恢复败方整体」或
 * 「忽略记录」，不做逐字段二选一。恢复后以新时间戳参加下一轮同步。
 * 差异默认收起，按「查看差异（N）」就地展开；载荷损坏时禁用展开与恢复。
 */
@Composable
fun SyncConflictsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    var showAll by remember { mutableStateOf(false) }
    var expandedId by remember { mutableStateOf<Long?>(null) }
    val pending = state.repo.countConflicts("unresolved")
    val total = state.repo.countConflicts(null)
    val rows = state.repo.listConflicts(if (showAll) null else "unresolved", 200)

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "冲突记录", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
        ) {
            item(key = "group") {
                Column {
                    OrbitSettingsTitle("冲突记录", subtitle = "待处理 $pending 条")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "多端同时改同一条数据时，本端会保留被覆盖的那一版。恢复后该版本会作为一次新的本端修改参与同步。本表仅存本机。",
                        )
                        Spacer(Modifier.height(4.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            OrbitChip("待处理", !showAll, onClick = {
                                showAll = false
                                expandedId = null
                            })
                            Spacer(Modifier.width(8.dp))
                            OrbitChip("全部", showAll, onClick = {
                                showAll = true
                                expandedId = null
                            })
                            Spacer(Modifier.weight(1f))
                            OrbitTextButton(
                                "清空",
                                enabled = total > 0,
                                color = colors.destructive,
                                onClick = {
                                    showConfirm(
                                        overlay,
                                        "清空冲突记录？",
                                        "将删除全部 $total 条本地冲突记录（含已处置），此操作不可撤销。记录仅存于本机，不影响任务数据与云同步。",
                                        "清空",
                                        true,
                                    ) {
                                        val n = state.repo.clearConflicts(null)
                                        expandedId = null
                                        state.showToast("已清空冲突记录（$n 条）")
                                    }
                                },
                            )
                        }
                        Spacer(Modifier.height(4.dp))
                        if (rows.isEmpty()) {
                            Box(
                                modifier = Modifier.fillMaxWidth().padding(16.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    "暂无冲突；多端并发修改同一记录后会在这里留档。",
                                    color = colors.secondaryText,
                                    fontSize = 12.sp,
                                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                                )
                            }
                        } else {
                            Column(modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
                                rows.forEach { conflict ->
                                    ConflictRow(
                                        state = state,
                                        conflict = conflict,
                                        expanded = expandedId == conflict.id,
                                        onToggleExpand = {
                                            expandedId = if (expandedId == conflict.id) null else conflict.id
                                        },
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

@Composable
private fun ConflictRow(
    state: OrbitAppState,
    conflict: SyncConflict,
    expanded: Boolean,
    onToggleExpand: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val diff = remember(conflict.id) { diffLines(conflict) }
    val title = conflict.recordTitle.ifEmpty { conflict.recordUuid }
    Box(modifier = Modifier.padding(top = 8.dp)) {
        OrbitCardBox(
            padding = PaddingValues(12.dp),
            background = colors.surfaceSecondary,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                OrbitIcon(OrbitIconName.triangleAlert, colors.warning, size = 22.dp)
                Spacer(Modifier.width(8.dp))
                Text(
                    title,
                    color = colors.bodyText,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                when (conflict.resolution) {
                    "restored" -> Text("已恢复", color = colors.success, fontSize = 11.sp)
                    "dismissed" -> Text("已忽略", color = colors.secondaryText, fontSize = 11.sp)
                }
            }
            Spacer(Modifier.height(4.dp))
            Text(
                "${tableLabel(conflict.tableName)} · " +
                    "${if (conflict.loserSide == "local") "本端版本被他端覆盖" else "他端版本被本端丢弃"} · " +
                    "${if (conflict.decision == "tie_version") "同毫秒按版本号裁决" else "按修改时间裁决"} · " +
                    formatReminderAt(conflict.createdAt),
                color = colors.secondaryText,
                fontSize = 11.sp,
            )
            if (diff.broken) {
                Spacer(Modifier.height(4.dp))
                Text(
                    "冲突载荷解析失败，无法比较字段差异或恢复；请保留此记录并联系支持。",
                    color = colors.warning,
                    fontSize = 11.sp,
                )
            }
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                OrbitTextButton(
                    if (diff.broken) "载荷损坏" else if (expanded) "收起" else "查看差异（${diff.lines.size}）",
                    enabled = !diff.broken,
                    onClick = onToggleExpand,
                )
                Spacer(Modifier.weight(1f))
                if (conflict.resolution == "unresolved") {
                    OrbitTonalButton(
                        "恢复",
                        enabled = !diff.broken,
                        onClick = {
                            showConfirm(
                                overlay,
                                "恢复为败方版本？",
                                "将把「$title」的内容回放为被覆盖的那一版，并作为一次新的本端修改参与同步。当前内容会被覆盖，且不会另存副本。",
                                "确认恢复",
                            ) {
                                if (state.repo.restoreConflict(conflict.id)) {
                                    state.showToast("已恢复为败方版本；下次同步会以该版本为准")
                                } else {
                                    state.showToast("原记录已不存在，无法恢复")
                                }
                            }
                        },
                    )
                    Spacer(Modifier.width(8.dp))
                    OrbitTextButton("忽略", onClick = {
                        state.repo.dismissConflict(conflict.id)
                    })
                }
            }
            if (expanded && !diff.broken) {
                Spacer(Modifier.height(4.dp))
                val innerShape = RoundedCornerShape(10.dp)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(innerShape)
                        .background(colors.background)
                        .border(1.dp, colors.outline, innerShape)
                        .padding(8.dp),
                ) {
                    if (diff.lines.isEmpty()) {
                        Text(
                            "两侧业务字段无可见差异（差异可能只存在于记录元数据）。",
                            color = colors.secondaryText,
                            fontSize = 11.sp,
                        )
                    } else {
                        diff.lines.forEach { line ->
                            Column(modifier = Modifier.padding(vertical = 2.dp)) {
                                Text(line.label, color = colors.secondaryText, fontSize = 11.sp)
                                Text(
                                    "当前：${line.winner.take(120)}",
                                    color = colors.bodyText,
                                    fontSize = 11.sp,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    "被覆盖：${line.loser.take(120)}",
                                    color = colors.warning,
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 2,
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

private fun tableLabel(table: String): String = when (table) {
    "task" -> "任务"
    "project" -> "项目"
    "label" -> "标签"
    "template" -> "模板"
    "saved_filter" -> "筛选器"
    "task_relation" -> "任务关联"
    else -> table
}

private fun diffLines(conflict: SyncConflict): DiffResult {
    return when (conflict.tableName) {
        "task" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(Task.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(Task.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.title != loser.title) add(DiffLine("标题", winner.title, loser.title))
                    if (winner.priority != loser.priority) {
                        add(DiffLine("优先级", priorityLabel(winner.priority), priorityLabel(loser.priority)))
                    }
                    if (winner.status != loser.status) {
                        add(DiffLine("状态", statusLabel(winner.status), statusLabel(loser.status)))
                    }
                    if (winner.dueDate != loser.dueDate) {
                        add(DiffLine("截止", winner.dueDate?.toString() ?: "无", loser.dueDate?.toString() ?: "无"))
                    }
                    if (winner.description != loser.description) {
                        add(DiffLine("描述", winner.description ?: "空", loser.description ?: "空"))
                    }
                    if (winner.favorite != loser.favorite) {
                        add(DiffLine("收藏", if (winner.favorite) "是" else "否", if (loser.favorite) "是" else "否"))
                    }
                    if (winner.projectId != loser.projectId) {
                        add(DiffLine("所属项目", winner.projectId?.toString() ?: "无", loser.projectId?.toString() ?: "无"))
                    }
                    if (winner.dueTime != loser.dueTime) {
                        add(DiffLine("截止时刻", fmtMinute(winner.dueTime), fmtMinute(loser.dueTime)))
                    }
                    if (winner.startDate != loser.startDate) {
                        add(DiffLine("开始日期", winner.startDate?.toString() ?: "无", loser.startDate?.toString() ?: "无"))
                    }
                    if (winner.durationMinutes != loser.durationMinutes) {
                        add(DiffLine("预计时长", fmtDuration(winner.durationMinutes), fmtDuration(loser.durationMinutes)))
                    }
                    if (winner.percentDone != loser.percentDone) {
                        add(DiffLine("完成度", "${winner.percentDone}%", "${loser.percentDone}%"))
                    }
                    if (winner.repeatMode != loser.repeatMode) {
                        add(DiffLine("重复模式", repeatModeLabel(winner.repeatMode), repeatModeLabel(loser.repeatMode)))
                    }
                    if (winner.repeatAfter != loser.repeatAfter) {
                        add(DiffLine("重复间隔", winner.repeatAfter.toString(), loser.repeatAfter.toString()))
                    }
                    if (winner.myDayDate != loser.myDayDate) {
                        add(DiffLine("我的一天", winner.myDayDate?.toString() ?: "无", loser.myDayDate?.toString() ?: "无"))
                    }
                    if (winner.doneAt != loser.doneAt) {
                        add(DiffLine("完成日", winner.doneAt?.toString() ?: "无", loser.doneAt?.toString() ?: "无"))
                    }
                    if (winner.labelIds != loser.labelIds) {
                        add(DiffLine("标签", winner.labelIds.joinToString(",").ifBlank { "无" }, loser.labelIds.joinToString(",").ifBlank { "无" }))
                    }
                },
            )
        }
        "project" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(Project.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(Project.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.title != loser.title) add(DiffLine("标题", winner.title, loser.title))
                    if (winner.hexColor != loser.hexColor) add(DiffLine("颜色", winner.hexColor, loser.hexColor))
                    if (winner.archived != loser.archived) {
                        add(DiffLine("归档", if (winner.archived) "是" else "否", if (loser.archived) "是" else "否"))
                    }
                },
            )
        }
        "label" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(Label.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(Label.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.title != loser.title) add(DiffLine("名称", winner.title, loser.title))
                    if (winner.hexColor != loser.hexColor) add(DiffLine("颜色", winner.hexColor, loser.hexColor))
                },
            )
        }
        "template" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(TaskTemplate.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(TaskTemplate.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.name != loser.name) add(DiffLine("模板名", winner.name, loser.name))
                    if (winner.title != loser.title) add(DiffLine("任务标题", winner.title, loser.title))
                    if (winner.priority != loser.priority) {
                        add(DiffLine("优先级", fmtPriority(winner.priority), fmtPriority(loser.priority)))
                    }
                    if (winner.projectId != loser.projectId) {
                        add(DiffLine("所属项目", winner.projectId?.toString() ?: "无", loser.projectId?.toString() ?: "无"))
                    }
                    if (winner.dueOffsetDays != loser.dueOffsetDays) {
                        add(DiffLine("截止偏移", fmtOffset(winner.dueOffsetDays), fmtOffset(loser.dueOffsetDays)))
                    }
                    if (winner.subtaskTitles != loser.subtaskTitles) {
                        add(DiffLine("子任务", fmtList(winner.subtaskTitles), fmtList(loser.subtaskTitles)))
                    }
                    if (winner.notes != loser.notes) {
                        add(DiffLine("备注", winner.notes ?: "空", loser.notes ?: "空"))
                    }
                },
            )
        }
        "saved_filter" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(SavedFilter.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(SavedFilter.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.name != loser.name) add(DiffLine("名称", winner.name, loser.name))
                    if (winner.conditions != loser.conditions) {
                        add(DiffLine("筛选条件", winner.conditions.toString(), loser.conditions.toString()))
                    }
                },
            )
        }
        "task_relation" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(TaskRelation.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            val loser = runCatching {
                conflictJson.decodeFromString(TaskRelation.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return DiffResult(broken = true, lines = emptyList())
            DiffResult(
                broken = false,
                lines = buildList {
                    if (winner.relationType != loser.relationType) {
                        add(
                            DiffLine(
                                "关联类型",
                                relationTypeLabel(winner.relationType),
                                relationTypeLabel(loser.relationType),
                            ),
                        )
                    }
                    if (winner.taskId != loser.taskId || winner.otherTaskId != loser.otherTaskId) {
                        add(
                            DiffLine(
                                "端点",
                                "#${winner.taskId}→#${winner.otherTaskId}",
                                "#${loser.taskId}→#${loser.otherTaskId}",
                            ),
                        )
                    }
                },
            )
        }
        else -> DiffResult(broken = false, lines = emptyList())
    }
}

private fun relationTypeLabel(type: String): String = when (type) {
    "blocks" -> "阻塞"
    "blocked_by" -> "被阻塞"
    "duplicates" -> "重复于"
    "duplicated_by" -> "重复项"
    else -> "关联"
}

private fun fmtMinute(minute: Int?): String {
    if (minute == null) return "无"
    return "${(minute / 60).toString().padStart(2, '0')}:${(minute % 60).toString().padStart(2, '0')}"
}

private fun fmtDuration(minutes: Int?): String {
    if (minutes == null || minutes <= 0) return "无"
    if (minutes < 60) return "${minutes} 分钟"
    val h = minutes / 60
    val m = minutes % 60
    return if (m == 0) "${h} 小时" else "${h} 小时 ${m} 分钟"
}

private fun repeatModeLabel(mode: Int): String = when (mode) {
    1 -> "每天"
    2 -> "每周"
    3 -> "每月"
    4 -> "每年"
    else -> "不重复"
}

private fun fmtPriority(priority: Int?): String =
    if (priority == null) "不预填" else cn.wait.orbit.cmp.data.Priority.label(priority)

private fun fmtOffset(days: Int?): String = if (days == null) "不预填" else "+${days} 天"

private fun fmtList(items: List<String>): String = if (items.isEmpty()) "无" else items.joinToString("、")

private fun priorityLabel(priority: Int): String = cn.wait.orbit.cmp.data.Priority.label(priority)
