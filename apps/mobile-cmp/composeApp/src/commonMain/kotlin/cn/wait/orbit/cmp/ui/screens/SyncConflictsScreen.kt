package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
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
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import kotlinx.serialization.json.Json
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

private val conflictJson = Json { ignoreUnknownKeys = true }

private data class DiffLine(val label: String, val winner: String, val loser: String)

/**
 * 同步冲突记录（对齐 Flutter sync_conflicts_page）。
 *
 * 只展示真并发留档：胜方已写入当前数据；页面只能「恢复败方整体」或
 * 「忽略记录」，不做逐字段二选一。恢复后以新时间戳参加下一轮同步。
 */
@Composable
fun SyncConflictsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    var showAll by remember { mutableStateOf(false) }
    val pending = state.repo.countConflicts("unresolved")
    val rows = state.repo.listConflicts(if (showAll) null else "unresolved", 200)

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "冲突记录",
            subtitle = "$pending 条待处理 · 本地留档不同步",
            onBack = { state.back() },
            actions = {
                if (rows.isNotEmpty()) {
                    OrbitIconButton(OrbitIconName.trash2, "清空冲突记录", onClick = {
                        showConfirm(
                            overlay,
                            "清空冲突记录",
                            "将删除全部本地冲突留档（不同步，不可恢复）。当前数据不会被回滚。",
                            "清空",
                            true,
                        ) {
                            state.showToast("已清空 ${state.repo.clearConflicts(null)} 条")
                        }
                    })
                }
            },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item(key = "filter") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrbitChip("待处理", !showAll, onClick = { showAll = false })
                    OrbitChip("全部", showAll, onClick = { showAll = true })
                }
            }
            if (rows.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(
                        OrbitIconName.layers2,
                        "没有冲突记录",
                        "同步时双方都改过同一条任务才会留档",
                    )
                }
            }
            rows.forEach { conflict ->
                item(key = conflict.id) {
                    ConflictCard(state, conflict)
                }
            }
        }
    }
}

@Composable
private fun ConflictCard(state: OrbitAppState, conflict: SyncConflict) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val diffs = remember(conflict.id) { diffLines(conflict) }
    OrbitCardBox(padding = PaddingValues(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .background(colors.surfaceSecondary)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            ) {
                Text(tableLabel(conflict.tableName), color = colors.secondaryText, fontSize = 10.sp)
            }
            Spacer(Modifier.width(8.dp))
            Text(
                conflict.recordTitle,
                color = colors.bodyText,
                fontSize = 15.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Text(
                when (conflict.resolution) {
                    "restored" -> "已恢复"
                    "dismissed" -> "已忽略"
                    else -> "待处理"
                },
                color = if (conflict.resolution == "unresolved") colors.accent else colors.secondaryText,
                fontSize = 11.sp,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${if (conflict.winnerSide == "local") "本地" else "远端"}胜 · " +
                "${if (conflict.decision == "lww") "更新时间较新者胜" else "同刻裁决"} · " +
                formatReminderAt(conflict.createdAt),
            color = colors.secondaryText,
            fontSize = 11.sp,
        )
        if (diffs.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            diffs.forEach { diff ->
                Column(Modifier.padding(vertical = 2.dp)) {
                    Text(diff.label, color = colors.deactivatedText, fontSize = 10.sp)
                    Text(
                        "当前：${diff.winner}",
                        color = colors.bodyText,
                        fontSize = 11.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        "被覆盖：${diff.loser}",
                        color = colors.destructive,
                        fontSize = 11.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        if (conflict.resolution == "unresolved") {
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitTonalButton("忽略", onClick = {
                    state.repo.dismissConflict(conflict.id)
                    state.showToast("已忽略该冲突")
                }, modifier = Modifier.weight(1f))
                OrbitPrimaryButton("恢复败方版本", onClick = {
                    showConfirm(
                        overlay,
                        "恢复败方版本",
                        "将把「${conflict.recordTitle}」恢复为被覆盖的版本；下次同步以该版本为准。",
                        "恢复",
                        false,
                    ) {
                        if (state.repo.restoreConflict(conflict.id)) {
                            state.showToast("已恢复为败方版本")
                        } else {
                            state.showToast("原记录已不存在，无法恢复")
                        }
                    }
                }, modifier = Modifier.weight(1f))
            }
        }
    }
}

private fun tableLabel(table: String): String = when (table) {
    "task" -> "任务"
    "project" -> "项目"
    else -> table
}

private fun diffLines(conflict: SyncConflict): List<DiffLine> {
    return when (conflict.tableName) {
        "task" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(Task.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return emptyList()
            val loser = runCatching {
                conflictJson.decodeFromString(Task.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return emptyList()
            buildList {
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
            }
        }
        "project" -> {
            val winner = runCatching {
                conflictJson.decodeFromString(Project.serializer(), conflict.winnerPayload)
            }.getOrNull() ?: return emptyList()
            val loser = runCatching {
                conflictJson.decodeFromString(Project.serializer(), conflict.loserPayload)
            }.getOrNull() ?: return emptyList()
            buildList {
                if (winner.title != loser.title) add(DiffLine("标题", winner.title, loser.title))
                if (winner.hexColor != loser.hexColor) add(DiffLine("颜色", winner.hexColor, loser.hexColor))
                if (winner.archived != loser.archived) {
                    add(DiffLine("归档", if (winner.archived) "是" else "否", if (loser.archived) "是" else "否"))
                }
            }
        }
        else -> emptyList()
    }
}

private fun priorityLabel(priority: Int): String = cn.wait.orbit.cmp.data.Priority.label(priority)
