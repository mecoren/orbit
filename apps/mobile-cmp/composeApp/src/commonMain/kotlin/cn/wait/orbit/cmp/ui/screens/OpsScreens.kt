package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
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
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitDropdownPreferenceRow
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsNote
import cn.wait.orbit.cmp.ui.components.OrbitSettingsRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import top.yukonga.miuix.kmp.basic.Text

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
 * 版式对齐 Flutter diagnostics_page.dart（设置分组卡 + 下拉偏好采样场景）。
 */
@Composable
fun DiagnosticsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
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
    val scenes = listOf("未标注", "冷启动", "1 万行列表滚动", "月历切换", "时间轴", "备份往返", "全局搜索")
    fun sample() {
        platformRssBytes()?.let { peakRss = maxOf(peakRss, it) }
        refresh++
    }
    LaunchedEffect(Unit) { sample() }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "诊断",
                onBack = { state.back() },
                actions = {
                    OrbitTextButton("刷新", onClick = { sample() })
                },
            )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "storage") {
                Column {
                    OrbitSettingsTitle("本地存储", subtitle = "JSON 快照 ${formatBytes(storageBytes)}")
                    OrbitSettingsCard {
                        OrbitSettingsRow("任务", summary = "含回收站 ${data.tasks.count { it.inTrash }} 条", value = "${data.tasks.size}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("项目 / 标签", value = "${state.repo.projects.size} / ${state.repo.labels.size}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("附件", summary = "内嵌于 JSON，无独立对象", value = "$attachmentCount 个 · ${formatBytes(attachmentBytes)}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("模板 / 筛选器", value = "${state.repo.templates.size} / ${state.repo.savedFilters.size}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("软删墓碑", summary = "项目/标签/模板/筛选器/关联", value = "$tombstones 条")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("通知历史", summary = "本地留档，不同步", value = "${data.notificationLog.size} 条")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("节假日缓存", value = "$holidays 天")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("冲突留档", summary = "本地留档，不同步", value = "${data.syncConflicts.size} 条")
                    }
                }
            }
            item(key = "runtime") {
                Column {
                    OrbitSettingsTitle("运行时")
                    OrbitSettingsCard {
                        OrbitSettingsRow("平台", value = platformDisplayName())
                        OrbitSettingsDivider()
                        OrbitSettingsRow("进程内存", value = memory)
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            "本页峰值",
                            summary = if (peakRss > 0) "采样场景：$scene" else null,
                            value = if (peakRss > 0) formatBytes(peakRss) else "本平台未接入",
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow("版本", value = "${BuildInfo.VERSION} (${BuildInfo.VERSION_CODE})")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("加密", value = if (state.repo.encrypted) "已开启（AES-256-GCM）" else "未开启")
                    }
                }
            }
            item(key = "scene") {
                Column {
                    OrbitSettingsTitle("采样场景")
                    OrbitSettingsCard {
                        OrbitDropdownPreferenceRow(
                            title = "采样场景",
                            summary = "仅本页标签，不上报",
                            value = scene,
                            onClick = {
                                showSelectSheet(
                                    overlay,
                                    "采样场景",
                                    scenes,
                                    scenes.indexOf(scene).coerceAtLeast(0),
                                ) { index -> scene = scenes[index] }
                            },
                        )
                    }
                    OrbitSettingsNote("只读快照，点右上「刷新」重新采集；诊断不写库、不发事件。", faint = true)
                }
            }
        }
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
    val overlay = LocalOverlay.current
    var refresh by remember { mutableIntStateOf(0) }
    val backups = remember(refresh) { runCatching { BackupStore.list() }.getOrDefault(emptyList()) }
    val backupBytes = remember(backups) { backups.sumOf { it.sizeBytes } }
    val logCount = state.repo.data.notificationLog.size
    val holidayDays = state.repo.data.holidays.size

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "存储清理", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "summary") {
                Column {
                    OrbitSettingsTitle("本地缓存")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "附件内嵌在整份 JSON 中同步，无独立孤儿对象；这里清理本机可再生的缓存：通知历史、节假日缓存与旧自动备份（保留最新 3 份）。",
                        )
                        OrbitSettingsRow(
                            "通知历史",
                            summary = "不影响任务与提醒",
                            value = "$logCount 条",
                            showChevron = false,
                            trailing = {
                                OrbitTextButton(
                                    "清空",
                                    enabled = logCount > 0,
                                    color = OrbitTheme.colors.destructive,
                                    onClick = {
                                        showConfirm(
                                            overlay,
                                            "清空通知历史",
                                            "将清空 $logCount 条本地通知记录，云端不受影响。",
                                            "清空",
                                            true,
                                        ) {
                                            state.repo.clearNotificationLog()
                                            refresh++
                                            state.showToast("已清空通知历史")
                                        }
                                    },
                                )
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            "节假日缓存",
                            summary = "内置 2025–2026 兜底，可重新联网更新",
                            value = "$holidayDays 天",
                            showChevron = false,
                            trailing = {
                                OrbitTextButton(
                                    "清空",
                                    enabled = holidayDays > 0,
                                    color = OrbitTheme.colors.destructive,
                                    onClick = {
                                        showConfirm(
                                            overlay,
                                            "清空节假日缓存",
                                            "将删除 $holidayDays 天缓存；联网更新可重新拉取。",
                                            "清空",
                                            true,
                                        ) {
                                            state.repo.clearHolidays()
                                            refresh++
                                            state.showToast("已清空节假日缓存")
                                        }
                                    },
                                )
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            "自动备份",
                            summary = if (backups.size > 3) "保留最新 3 份，可清理 ${backups.size - 3} 份" else "不足 4 份，无需清理",
                            value = "${backups.size} 份 · ${formatBytes(backupBytes)}",
                            showChevron = false,
                            trailing = {
                                OrbitTextButton(
                                    "清理",
                                    enabled = backups.size > 3,
                                    color = OrbitTheme.colors.destructive,
                                    onClick = {
                                        showConfirm(
                                            overlay,
                                            "清理自动备份",
                                            "将删除 ${backups.size - 3} 份旧备份（共 ${formatBytes(backups.drop(3).sumOf { it.sizeBytes })}），最新 3 份保留。",
                                            "清理",
                                            true,
                                        ) {
                                            backups.drop(3).forEach { BackupStore.delete(it.path) }
                                            refresh++
                                            state.showToast("已清理旧备份")
                                        }
                                    },
                                )
                            },
                        )
                    }
                    OrbitSettingsNote("自动备份目录：${BackupStore.dir().ifBlank { "未接入" }}", faint = true)
                }
            }
            item(key = "note") {
                Box(Modifier.fillMaxWidth().padding(horizontal = 28.dp, vertical = 4.dp)) {
                    Text(
                        "删除任务附件请到任务详情。今天 ${todayLocal().monthDayText()}。",
                        color = OrbitTheme.colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                }
            }
        }
    }
}
