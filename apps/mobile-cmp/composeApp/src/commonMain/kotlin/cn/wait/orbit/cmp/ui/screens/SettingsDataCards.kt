package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.io.createPlatformFileIO
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.CsvImportLimits
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.StorageMaintenanceResult
import cn.wait.orbit.cmp.data.previewCsvImport
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSettingsActions
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsNote
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitSwitch
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.CsvImportPreviewSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text

/**
 * 设置主页「数据导出（明文）/ 数据库维护 / 导入文件（迁移）」三张卡。
 *
 * 与 Flutter `settings_screen.dart` 同序同文案口径：明文导出先弹二次确认并
 * 允许排除回收站；维护卡就地展示量化结果；导入卡四档预设选择后选文件，
 * 解析与预览在后台线程完成并进入统一预览弹层（确认/进度/取消复用）。
 */

@Composable
fun SettingsPlaintextExportCard(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val fileIO = remember { createPlatformFileIO() }
    val scope = rememberCoroutineScope()
    val dateTag = todayLocal().toString()
    var exporting by remember { mutableStateOf<String?>(null) }

    fun export(kind: String, excludeDeleted: Boolean) {
        if (exporting != null) return
        exporting = kind
        scope.launch {
            val outcome = withContext(Dispatchers.Default) {
                runCatching {
                    when (kind) {
                        "json" -> Triple(
                            "orbit-backup-$dateTag.json",
                            state.repo.exportJson(includeDeleted = !excludeDeleted),
                            "application/json",
                        )
                        "csv" -> Triple(
                            "orbit-tasks-$dateTag.csv",
                            state.repo.exportCsv(includeDeleted = !excludeDeleted),
                            "text/csv",
                        )
                        else -> Triple(
                            "orbit-tasks-$dateTag.ics",
                            state.repo.exportIcs(),
                            "text/calendar",
                        )
                    }
                }
            }
            exporting = null
            outcome.onSuccess { (fileName, content, mimeType) ->
                fileIO.exportText(fileName, content, mimeType) { ok ->
                    state.showToast(
                        if (!ok) "已取消导出" else when (kind) {
                            "json" -> "已导出 JSON 备份"
                            "csv" -> "已导出 CSV"
                            else -> "已导出 ICS"
                        },
                    )
                }
            }.onFailure { state.showToast("导出失败：${it.message ?: "未知错误"}") }
        }
    }

    fun confirmExport(kind: String) {
        overlay.show {
            var excludeDeleted by remember { mutableStateOf(true) }
            val colors = OrbitTheme.colors
            OrbitSheet(
                title = "导出明文数据",
                subtitle = "未加密明文，请妥善保管",
                onDismiss = overlay::dismiss,
            ) {
                Text(
                    "导出内容为未加密明文，任何拿到该文件的人都能读取。确定继续？",
                    color = colors.bodyText,
                    fontSize = 14.sp,
                )
                Spacer(Modifier.height(8.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text("排除已删除条目", color = colors.titleText, fontSize = 15.sp)
                        Text("不导出回收站中的墓碑记录", color = colors.secondaryText, fontSize = 12.sp)
                    }
                    Spacer(Modifier.width(12.dp))
                    OrbitSwitch(checked = excludeDeleted, onCheckedChange = { excludeDeleted = it })
                }
                Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                    OrbitPrimaryButton(
                        "继续",
                        onClick = {
                            overlay.dismiss()
                            export(kind, excludeDeleted)
                        },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    Column {
        OrbitSettingsTitle("数据导出（明文）")
        OrbitSettingsCard {
            OrbitSettingsDesc(
                "将待办数据导出为开放格式（未加密明文，请妥善保管）：" +
                    "JSON 为结构化全量；CSV 为任务主视图，Excel 可直接打开；" +
                    "ICS 为标准日历文件，任务以 VTODO 输出、可导入系统日历或其他日历软件。" +
                    "文件保存到应用文档目录。",
            )
            OrbitSettingsDivider()
            OrbitSettingsActions {
                Column {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitTonalButton(
                            if (exporting == "json") "导出中…" else "导出 JSON",
                            onClick = { confirmExport("json") },
                            modifier = Modifier.weight(1f),
                            enabled = exporting == null,
                        )
                        OrbitTonalButton(
                            if (exporting == "csv") "导出中…" else "导出 CSV",
                            onClick = { confirmExport("csv") },
                            modifier = Modifier.weight(1f),
                            enabled = exporting == null,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    OrbitTonalButton(
                        if (exporting == "ics") "导出中…" else "导出日历（ICS）",
                        onClick = { export("ics", excludeDeleted = true) },
                        modifier = Modifier.fillMaxWidth(),
                        enabled = exporting == null,
                    )
                }
            }
        }
    }
}

@Composable
fun SettingsMaintenanceCard(state: OrbitAppState) {
    val scope = rememberCoroutineScope()
    var running by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf<StorageMaintenanceResult?>(null) }

    Column {
        OrbitSettingsTitle("数据库维护")
        OrbitSettingsCard {
            OrbitSettingsDesc(
                "一键优化本地存储：回收 JSON 快照中的冗余空间、裁剪超限的本地留档" +
                    "（通知历史/同步历史/冲突记录）、按当前结构紧凑重写快照。" +
                    "不改动任何任务与同步状态，建议偶发卡顿时手动执行。",
            )
            if (result != null) {
                val r = result!!
                OrbitSettingsNote(
                    "回收空间 ${formatMaintenanceBytes(r.reclaimedBytes)} · 通知日志清理 ${r.notificationRowsPruned} 条 · " +
                        "同步历史清理 ${r.syncHistoryRowsPruned} 条 · 冲突留档清理 ${r.conflictRowsPruned} 条 · " +
                        if (r.persisted) "快照已重写（${r.bytesAfter} B）" else "落盘失败：${r.error ?: "未知错误"}",
                    faint = true,
                )
            } else {
                OrbitSettingsNote("尚未维护；将回收 ${state.repo.data.notificationLog.size} 条通知历史、${state.repo.data.settings.syncHistory.size} 条同步历史。", faint = true)
            }
            OrbitSettingsDivider()
            OrbitSettingsActions {
                OrbitTonalButton(
                    if (running) "维护中…" else "立即维护",
                    onClick = {
                        if (!running) {
                            running = true
                            scope.launch {
                                val outcome = withContext(Dispatchers.Default) {
                                    runCatching { state.repo.maintainStorage() }
                                }
                                running = false
                                outcome.onSuccess {
                                    result = it
                                    state.showToast(
                                        if (it.persisted) "数据库维护完成" else "维护失败：${it.error ?: "落盘失败"}",
                                    )
                                }.onFailure { state.showToast("维护失败：${it.message ?: "未知错误"}") }
                            }
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                    enabled = !running,
                )
            }
        }
    }
}

@Composable
fun SettingsImportCard(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val fileIO = remember { createPlatformFileIO() }
    val scope = rememberCoroutineScope()
    var preset by remember { mutableStateOf(CsvImportPreset.ORBIT) }
    var reading by remember { mutableStateOf(false) }

    Column {
        OrbitSettingsTitle("导入文件（迁移）")
        OrbitSettingsCard {
            OrbitSettingsDesc(
                "从其他应用迁入任务：支持 Orbit 导出格式、Todoist 与 TickTick 模板，" +
                    "以及 ICS 日历文件（只收 VTODO 待办）。导入前先预览；项目不存在会自动创建。",
            )
            OrbitSettingsDivider()
            OrbitSettingsActions {
                Column {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip(
                            CsvImportPreset.ORBIT.label,
                            preset == CsvImportPreset.ORBIT,
                            onClick = { preset = CsvImportPreset.ORBIT },
                        )
                        OrbitChip(
                            CsvImportPreset.TODOIST.label,
                            preset == CsvImportPreset.TODOIST,
                            onClick = { preset = CsvImportPreset.TODOIST },
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip(
                            CsvImportPreset.TICKTICK.label,
                            preset == CsvImportPreset.TICKTICK,
                            onClick = { preset = CsvImportPreset.TICKTICK },
                        )
                        OrbitChip(
                            CsvImportPreset.ICS.label,
                            preset == CsvImportPreset.ICS,
                            onClick = { preset = CsvImportPreset.ICS },
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    OrbitTonalButton(
                        if (reading) "解析中…" else "选择文件并预览导入",
                        onClick = {
                            if (reading) return@OrbitTonalButton
                            val mimeTypes = if (preset == CsvImportPreset.ICS) {
                                arrayOf("text/calendar", "text/plain")
                            } else {
                                arrayOf("text/csv", "text/plain")
                            }
                            fileIO.importBytes(mimeTypes) { bytes, name ->
                                if (bytes == null) {
                                    state.showToast("已取消导入")
                                } else if (bytes.size > CsvImportLimits.MAX_BYTES) {
                                    state.showToast("文件过大（上限 20 MB），请拆分后分批导入")
                                } else {
                                    val selected = preset
                                    reading = true
                                    scope.launch {
                                        val outcome = withContext(Dispatchers.Default) {
                                            runCatching {
                                                val text = bytes.decodeToString()
                                                text to previewCsvImport(
                                                    content = text,
                                                    preset = selected,
                                                    byteSize = bytes.size,
                                                )
                                            }
                                        }
                                        reading = false
                                        outcome.onSuccess { (text, preview) ->
                                            overlay.show {
                                                CsvImportPreviewSheet(
                                                    state = state,
                                                    overlay = overlay,
                                                    content = text,
                                                    preview = preview,
                                                    fileName = name,
                                                    byteSize = bytes.size,
                                                )
                                            }
                                        }.onFailure {
                                            state.showToast("导入失败：${it.message ?: "格式错误"}")
                                        }
                                    }
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                        enabled = !reading,
                    )
                }
            }
        }
    }
}

private fun formatMaintenanceBytes(bytes: Int): String = when {
    bytes >= 1024 * 1024 -> "${bytes / (1024 * 1024)}.${(bytes % (1024 * 1024)) * 10 / (1024 * 1024)}MB"
    bytes >= 1024 -> "${bytes / 1024}KB"
    else -> "${bytes}B"
}
