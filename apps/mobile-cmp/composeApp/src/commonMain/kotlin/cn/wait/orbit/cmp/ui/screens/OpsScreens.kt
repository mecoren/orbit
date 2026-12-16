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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.BuildInfo
import cn.wait.orbit.cmp.core.io.BackupStore
import cn.wait.orbit.cmp.core.platform.platformDisplayName
import cn.wait.orbit.cmp.core.platform.platformMemoryText
import cn.wait.orbit.cmp.core.platform.platformRssBytes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

private fun formatBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> "${bytes / (1024L * 1024L)}.${(bytes % (1024L * 1024L)) * 10 / (1024L * 1024L)}MB"
    bytes >= 1024L -> "${bytes / 1024L}KB"
    else -> "${bytes}B"
}

/**
 * 诊断页：本地存储规模 + 运行时读数（只读聚合，不改同步白名单、不 emit）。
 *
 * CMP 端没有 Rust diagnostics API，读数直接取仓库快照与存储原文长度；
 * 进程内存走平台 expect/actual，只在进入页面/手动刷新时采一次。
 */
@Composable
fun DiagnosticsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    var refresh by remember { mutableIntStateOf(0) }
    // 峰值 = 自进入本页（或点刷新）以来的最大观测值，不做后台常驻采样。
    var peakRss by remember { mutableStateOf(0L) }
    var scene by remember { mutableStateOf("未标注") }
    val data = state.repo.data
    // 用仓库快照重新序列化取体积：与当前内存数据一致，且不另开存储句柄。
    val storageBytes = remember(refresh, data) {
        runCatching { state.repo.exportJson().encodeToByteArray().size.toLong() }.getOrDefault(0L)
    }
    val attachmentBytes = remember(data) { data.tasks.sumOf { task -> task.attachments.sumOf { it.size } } }
    val attachmentCount = remember(data) { data.tasks.sumOf { it.attachments.size } }
    val memory = remember(refresh) { platformMemoryText() }
    val holidays = remember(data) { data.holidays.size }
    val tombstones = remember(data) {
        data.projects.count { it.deletedAt != null } + data.labels.count { it.deletedAt != null } +
            data.templates.count { it.deletedAt != null } + data.savedFilters.count { it.deletedAt != null } +
            data.relations.count { it.deletedAt != null }
    }
    fun sample() {
        platformRssBytes()?.let { peakRss = maxOf(peakRss, it) }
        refresh++
    }
    LaunchedEffect(Unit) { sample() }

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "诊断",
            subtitle = "本地存储与运行时读数 · 只读",
            onBack = { state.back() },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "storage") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("本地存储", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                            Text("JSON 原文 ${formatBytes(storageBytes)}", color = colors.secondaryText, fontSize = 12.sp)
                        }
                        OrbitChip("刷新", false, onClick = { sample() })
                    }
                    Spacer(Modifier.height(8.dp))
                    DiagnosticLine("任务", "${data.tasks.size}（回收站 ${data.tasks.count { it.inTrash }}）")
                    DiagnosticLine("项目 / 标签", "${state.repo.projects.size} / ${state.repo.labels.size}")
                    DiagnosticLine("附件", "$attachmentCount 个 · ${formatBytes(attachmentBytes)}")
                    DiagnosticLine("保存筛选器 / 模板", "${state.repo.savedFilters.size} / ${state.repo.templates.size}")
                    DiagnosticLine("软删墓碑", "$tombstones 条（项目/标签/模板/筛选器/关联）")
                    DiagnosticLine("通知历史", "${data.notificationLog.size} 条（本地，不同步）")
                    DiagnosticLine("节假日缓存", "$holidays 天")
                    DiagnosticLine("冲突留档", "${data.syncConflicts.size} 条")
                }
            }
            item(key = "runtime") {
                OrbitCardBox {
                    Text("运行时", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    DiagnosticLine("平台", platformDisplayName())
                    DiagnosticLine("进程内存", memory)
                    DiagnosticLine(
                        "本页峰值",
                        if (peakRss > 0) "${formatBytes(peakRss)}（$scene）" else "本平台未接入",
                    )
                    DiagnosticLine("版本", "${BuildInfo.VERSION} (${BuildInfo.VERSION_CODE})")
                    DiagnosticLine("加密", if (state.repo.encrypted) "已开启（AES-256-GCM）" else "未开启")
                    Spacer(Modifier.height(8.dp))
                    Text("采样场景（仅本页标签，不上报）", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.height(6.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        listOf("未标注", "冷启动", "1 万行列表滚动", "月历切换", "时间轴", "备份往返", "全局搜索").forEach { label ->
                            OrbitChip(label, scene == label, onClick = { scene = label })
                        }
                    }
                }
            }
            item(key = "note") {
                OrbitCardBox {
                    Text(
                        "读数只在进入本页与点「刷新」时采样，不做后台常驻监控；诊断不写库、不发事件。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                }
            }
        }
    }
}

@Composable
private fun DiagnosticLine(label: String, value: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, modifier = Modifier.width(120.dp))
        Text(value, color = OrbitTheme.colors.bodyText, fontSize = 12.sp)
    }
}

/**
 * 存储清理：通知历史 / 节假日缓存 / 自动备份文件。
 *
 * 附件孤儿 GC 不适用本端（附件随整份 JSON 同步，无独立对象），因此只做
 * 本地可再生的三类缓存清理；备份清理保留最新 3 份。
 */
@Composable
fun StorageCleanupScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    var refresh by remember { mutableIntStateOf(0) }
    val backups = remember(refresh) { runCatching { BackupStore.list() }.getOrDefault(emptyList()) }
    val backupBytes = remember(backups) { backups.sumOf { it.sizeBytes } }
    val logCount = state.repo.data.notificationLog.size
    val holidayDays = state.repo.data.holidays.size

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "存储清理",
            subtitle = "只清理本机可再生缓存",
            onBack = { state.back() },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "summary") {
                OrbitCardBox {
                    Text("本地缓存", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(6.dp))
                    DiagnosticLine("通知历史", "${logCount} 条")
                    DiagnosticLine("节假日缓存", "$holidayDays 天")
                    DiagnosticLine("自动备份", "${backups.size} 份 · ${formatBytes(backupBytes)}")
                    DiagnosticLine("目录", BackupStore.dir().ifBlank { "未接入" })
                }
            }
            item(key = "actions") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    OrbitActionRow(OrbitIconName.bell, "清空通知历史", subtitle = "不影响任务与提醒", onClick = {
                        if (logCount == 0) {
                            state.showToast("通知历史已为空")
                        } else {
                            showConfirm(overlay, "清空通知历史", "将清空 $logCount 条本地通知记录，云端不受影响。", "清空", true) {
                                state.repo.clearNotificationLog()
                                refresh++
                                state.showToast("已清空通知历史")
                            }
                        }
                    }, trailing = null)
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(OrbitIconName.calendarCheck, "清空节假日缓存", subtitle = "内置 2025–2026 兜底，可重新联网更新", onClick = {
                        if (holidayDays == 0) {
                            state.showToast("节假日缓存已为空")
                        } else {
                            showConfirm(overlay, "清空节假日缓存", "将删除 $holidayDays 天缓存；联网更新可重新拉取。", "清空", true) {
                                state.repo.clearHolidays()
                                refresh++
                                state.showToast("已清空节假日缓存")
                            }
                        }
                    }, trailing = null)
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        OrbitIconName.archive,
                        "清理自动备份",
                        subtitle = if (backups.size > 3) "保留最新 3 份，删除 ${backups.size - 3} 份" else "不足 4 份，无需清理",
                        onClick = {
                            if (backups.size <= 3) {
                                state.showToast("备份数量不足，无需清理")
                            } else {
                                showConfirm(overlay, "清理自动备份", "将删除 ${backups.size - 3} 份旧备份（共 ${formatBytes(backups.drop(3).sumOf { it.sizeBytes })}），最新 3 份保留。", "清理", true) {
                                    backups.drop(3).forEach { BackupStore.delete(it.path) }
                                    refresh++
                                    state.showToast("已清理旧备份")
                                }
                            }
                        },
                        danger = true,
                        trailing = null,
                    )
                }
            }
            item(key = "note") {
                OrbitCardBox {
                    Text(
                        "附件没有独立本地缓存：附件内嵌在整份 JSON 中同步，删除任务附件请到任务详情。今天 ${todayLocal().monthDayText()}。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                }
            }
        }
    }
}
