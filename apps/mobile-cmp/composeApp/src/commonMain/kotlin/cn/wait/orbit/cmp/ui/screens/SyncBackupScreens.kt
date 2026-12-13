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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.io.createPlatformFileIO
import cn.wait.orbit.cmp.core.io.BackupStore

import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.AutoBackupService
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.nextBackupAt
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.time.Clock
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.basic.Text

/** 云同步配置（WebDAV + 端到端加密）。 */
@Composable
fun SyncSettingsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val scope = rememberCoroutineScope()
    var config by remember { mutableStateOf(state.repo.settings.syncConfig) }
    var busy by remember { mutableStateOf(false) }
    var result by remember { mutableStateOf<String?>(null) }
    val service = remember(state.repo) { CloudSyncService(state.repo) }

    fun save(next: SyncConfig) {
        config = next
        state.repo.updateSettings { it.copy(syncConfig = next) }
    }

    fun run(action: suspend () -> String) {
        if (busy) return
        save(config)
        busy = true
        result = null
        scope.launch {
            val outcome = withContext(Dispatchers.Default) { runCatching { action() } }
            busy = false
            result = outcome.getOrElse { it.message ?: "失败" }
            outcome.onSuccess { state.showToast(it) }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "云同步",
            subtitle = if (config.isS3) "S3 / OSS · AES-256-GCM 端到端加密" else "WebDAV · AES-256-GCM 端到端加密",
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "fields") {
                OrbitCardBox {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip("WebDAV", !config.isS3, onClick = { save(config.copy(protocol = "webdav")) })
                        OrbitChip("S3 / OSS", config.isS3, onClick = { save(config.copy(protocol = "s3")) })
                    }
                    Spacer(Modifier.height(8.dp))
                    OrbitTextField(
                        config.serverUrl,
                        { save(config.copy(serverUrl = it)) },
                        if (config.isS3) "Endpoint（如 https://s3.us-east-1.amazonaws.com）" else "https://dav.example.com/dav/",
                    )
                    Spacer(Modifier.height(8.dp))
                    if (config.isS3) {
                        OrbitTextField(config.bucket, { save(config.copy(bucket = it)) }, "存储桶 / Bucket")
                        Spacer(Modifier.height(8.dp))
                        OrbitTextField(config.region, { save(config.copy(region = it)) }, "Region（如 us-east-1 / oss-cn-hangzhou）")
                        Spacer(Modifier.height(8.dp))
                        OrbitTextField(config.accessKey, { save(config.copy(accessKey = it)) }, "Access Key")
                        Spacer(Modifier.height(8.dp))
                        OrbitTextField(config.secretKey, { save(config.copy(secretKey = it)) }, "Secret Key", password = true)
                        Spacer(Modifier.height(8.dp))
                        OrbitTextField(config.sessionToken, { save(config.copy(sessionToken = it)) }, "会话令牌（STS，可选）", password = true)
                    } else {
                        OrbitTextField(config.username, { save(config.copy(username = it)) }, "用户名")
                        Spacer(Modifier.height(8.dp))
                        OrbitTextField(config.password, { save(config.copy(password = it)) }, "WebDAV 密码", password = true)
                    }
                    Spacer(Modifier.height(8.dp))
                    OrbitTextField(config.remotePath, { save(config.copy(remotePath = it)) }, "远端路径 / 对象键")
                    Spacer(Modifier.height(12.dp))
                    Text("同步口令（独立于 WebDAV 密码）", color = colors.secondaryText, fontSize = 12.sp)
                    Spacer(Modifier.height(6.dp))
                    OrbitTextField(config.syncPassword, { save(config.copy(syncPassword = it)) }, "同步口令", password = true)
                    Text(
                        "口令参与 PBKDF2 派生，丢失后无法解密云端数据；请与另一台设备保持一致。",
                        color = colors.deactivatedText,
                        fontSize = 10.sp,
                    )
                }
            }
            item(key = "actions") {
                OrbitCardBox {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitTonalButton("测试连接", onClick = {
                            run { service.testConnection(config) }
                        }, modifier = Modifier.weight(1f))
                        OrbitPrimaryButton(
                            if (busy) "处理中…" else "立即同步",
                            onClick = { run { service.sync(config) } },
                            modifier = Modifier.weight(1f),
                            enabled = !busy && config.serverUrl.isNotBlank() && config.syncPassword.isNotBlank() &&
                                (!config.isS3 || (
                                    config.bucket.isNotBlank() && config.region.isNotBlank() &&
                                        config.accessKey.isNotBlank() && config.secretKey.isNotBlank()
                                    )),
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitTonalButton("仅上传", onClick = { run { service.pushOnly(config) } }, modifier = Modifier.weight(1f))
                        OrbitTonalButton("仅拉取", onClick = { run { service.pullOnly(config) } }, modifier = Modifier.weight(1f))
                    }
                    if (result != null) {
                        Spacer(Modifier.height(10.dp))
                        Text(result!!, color = if (result!!.contains("失败") || result!!.contains("错误")) colors.destructive else colors.secondaryText, fontSize = 12.sp)
                    }
                    val last = state.repo.settings.syncConfig.lastSyncAt
                    if (last > 0) {
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "上次同步：${cn.wait.orbit.cmp.core.time.formatReminderAt(last)}",
                            color = colors.secondaryText,
                            fontSize = 11.sp,
                        )
                    }
                    state.repo.settings.syncConfig.lastError?.let {
                        Text("上次错误：$it", color = colors.destructive, fontSize = 11.sp)
                    }
             
                }
            }
            item(key = "note") {
                OrbitCardBox {
                    Text(
                        "协议：WebDAV 或 S3 兼容对象存储（阿里云 OSS 自动使用 oss 签名域）单文件加密同步；先按 uuid 合并远端快照再整体上传，删除墓碑随快照同步。冲突记录见设置「冲突记录」。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                }
            }
        }
    }
}

/** 备份与恢复：JSON 全量 / CSV 追加 / ICS 导出。 */
@Composable
fun BackupScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val fileIO = remember { createPlatformFileIO() }
    val dateTag = todayLocal().toString()
    var backupRefresh by remember { mutableStateOf(0) }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(title = "备份与恢复", subtitle = "本机文件 · 含附件 base64", onBack = { state.back() })
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "export") {
                OrbitCardBox {
                    Text("导出", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text("JSON 备份包含任务/项目/标签/模板/筛选器/附件与设置，可用于完整恢复。", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.height(10.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitPrimaryButton(
                            "导出 JSON 完整备份",
                            onClick = {
                                fileIO.exportText("orbit-backup-$dateTag.json", state.repo.exportJson(), "application/json") { ok ->
                                    state.showToast(if (ok) "已导出 JSON 备份" else "已取消导出")
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OrbitTonalButton(
                            "导出 CSV（任务表）",
                            onClick = {
                                fileIO.exportText("orbit-tasks-$dateTag.csv", state.repo.exportCsv(), "text/csv") { ok ->
                                    state.showToast(if (ok) "已导出 CSV" else "已取消导出")
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OrbitTonalButton(
                            "导出 ICS（VTODO）",
                            onClick = {
                                fileIO.exportText("orbit-tasks-$dateTag.ics", state.repo.exportIcs(), "text/calendar") { ok ->
                                    state.showToast(if (ok) "已导出 ICS" else "已取消导出")
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
            item(key = "import") {
                OrbitCardBox {
                    Text("恢复 / 导入", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text("JSON 为覆盖式恢复；CSV 为追加导入（项目/标签按名称自动创建）。", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.height(10.dp))
                    OrbitTonalButton(
                        "从 JSON 备份恢复（覆盖）",
                        onClick = {
                            fileIO.importText { text ->
                                if (text == null) {
                                    state.showToast("已取消导入")
                                } else {
                                    showConfirm(overlay, "覆盖恢复", "当前本机数据将被备份文件覆盖，且不可撤销。", "恢复", true) {
                                        runCatching { state.repo.importJson(text) }
                                            .onSuccess { state.showToast("已恢复 ${it} 项任务") }
                                            .onFailure { state.showToast("导入失败：${it.message}") }
                                    }
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    OrbitTonalButton(
                        "从 CSV 追加导入",
                        onClick = {
                            fileIO.importText { text ->
                                if (text == null) {
                                    state.showToast("已取消导入")
                                } else {
                                    showConfirm(overlay, "追加导入", "CSV 中的任务将追加到现有数据，项目/标签按名称复用。", "导入", false) {
                                        runCatching { state.repo.importCsv(text) }
                                            .onSuccess { state.showToast("已导入 $it 项任务") }
                                            .onFailure { state.showToast("导入失败：${it.message}") }
                                    }
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            item(key = "auto-backup") {
                val prefs = state.repo.settings.backup
                var timeDraft by remember {
                    mutableStateOf(
                        "${prefs.hour.toString().padStart(2, '0')}:${prefs.minute.toString().padStart(2, '0')}",
                    )
                }
                fun saveBackup(next: cn.wait.orbit.cmp.data.model.BackupPrefs) {
                    val now = Clock.System.now().toEpochMilliseconds()
                    state.repo.updateSettings {
                        it.copy(backup = next.copy(nextBackupAt = nextBackupAt(next, now)))
                    }
                }
                val files = remember(backupRefresh) { AutoBackupService.autoFiles() }
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("自动备份", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                "进程内调度；应用未运行时不执行，下次打开补做",
                                color = colors.secondaryText,
                                fontSize = 11.sp,
                            )
                        }
                        Switch(checked = prefs.enabled, onCheckedChange = { value ->
                            saveBackup(prefs.copy(enabled = value))
                        })
                    }
                    if (prefs.enabled) {
                        Spacer(Modifier.height(8.dp))
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            listOf(
                                "off" to "关闭",
                                "hourly" to "每小时",
                                "daily" to "每天",
                                "weekly" to "每周",
                                "monthly" to "每月",
                                "yearly" to "每年",
                            ).forEach { (type, label) ->
                                OrbitChip(label, prefs.scheduleType == type, onClick = {
                                    saveBackup(prefs.copy(scheduleType = type))
                                })
                            }
                        }
                        if (prefs.scheduleType != "off") {
                            Spacer(Modifier.height(8.dp))
                            OrbitTextField(timeDraft, { draft ->
                                timeDraft = draft
                                val parts = draft.split(":")
                                val hour = parts.getOrNull(0)?.toIntOrNull()
                                val minute = parts.getOrNull(1)?.toIntOrNull()
                                if (hour != null && hour in 0..23 && minute != null && minute in 0..59) {
                                    saveBackup(prefs.copy(hour = hour, minute = minute))
                                }
                            }, "时间 HH:mm")
                            if (prefs.scheduleType == "weekly") {
                                Spacer(Modifier.height(8.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    listOf("日", "一", "二", "三", "四", "五", "六").forEachIndexed { index, label ->
                                        OrbitChip(label, prefs.weekday == index, onClick = {
                                            saveBackup(prefs.copy(weekday = index))
                                        })
                                    }
                                }
                            }
                            if (prefs.scheduleType == "monthly" || prefs.scheduleType == "yearly") {
                                Spacer(Modifier.height(8.dp))
                                OrbitTextField(prefs.dayOfMonth.toString(), { value ->
                                    value.toIntOrNull()?.let { day ->
                                        saveBackup(prefs.copy(dayOfMonth = day.coerceIn(1, 28)))
                                    }
                                }, "每月几号（1–28）")
                            }
                            if (prefs.scheduleType == "yearly") {
                                Spacer(Modifier.height(8.dp))
                                OrbitTextField(prefs.month.toString(), { value ->
                                    value.toIntOrNull()?.let { month ->
                                        saveBackup(prefs.copy(month = month.coerceIn(1, 12)))
                                    }
                                }, "月份（1–12）")
                            }
                            Spacer(Modifier.height(8.dp))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text("仅保留最新一份", color = colors.bodyText, fontSize = 13.sp)
                                    Text("关闭时保留最近 10 份", color = colors.secondaryText, fontSize = 10.sp)
                                }
                                Switch(checked = prefs.keepLatest, onCheckedChange = { value ->
                                    saveBackup(prefs.copy(keepLatest = value))
                                })
                            }
                            Spacer(Modifier.height(8.dp))
                            Text(
                                if (prefs.nextBackupAt > 0) {
                                    "下次自动备份：${cn.wait.orbit.cmp.core.time.formatReminderAt(prefs.nextBackupAt)}"
                                } else {
                                    "下次自动备份：未排定"
                                },
                                color = colors.secondaryText,
                                fontSize = 11.sp,
                            )
                            if (prefs.lastBackupAt > 0) {
                                Text(
                                    "上次：${cn.wait.orbit.cmp.core.time.formatReminderAt(prefs.lastBackupAt)}",
                                    color = colors.secondaryText,
                                    fontSize = 11.sp,
                                )
                            }
                            Spacer(Modifier.height(8.dp))
                            OrbitTonalButton("立即备份", onClick = {
                                runCatching { AutoBackupService.backupNow(state.repo) }
                                    .onSuccess {
                                        backupRefresh += 1
                                        state.showToast(it)
                                    }
                                    .onFailure { state.showToast("备份失败：${it.message}") }
                            }, modifier = Modifier.fillMaxWidth())
                        }
                    }
                    if (files.isNotEmpty()) {
                        Spacer(Modifier.height(10.dp))
                        Text("自动备份文件", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        files.take(5).forEach { file ->
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(Modifier.weight(1f)) {
                                    Text(file.name, color = colors.bodyText, fontSize = 12.sp, maxLines = 1)
                                    Text(
                                        "${file.sizeBytes / 1024} KB · ${cn.wait.orbit.cmp.core.time.formatReminderAt(file.modifiedAt)}",
                                        color = colors.secondaryText,
                                        fontSize = 10.sp,
                                    )
                                }
                                OrbitTonalButton("恢复", onClick = {
                                    val content = BackupStore.read(file.path)
                                    if (content == null) {
                                        state.showToast("备份文件读取失败")
                                    } else if (EncryptedPayload.isEncrypted(content)) {
                                        cn.wait.orbit.cmp.ui.sheets.showTextInputSheet(
                                            overlay,
                                            "恢复自动备份",
                                            "",
                                            "备份时使用的主密码",
                                            password = true,
                                        ) { password ->
                                            runCatching { AutoBackupService.restore(state.repo, content, password) }
                                                .onSuccess { state.showToast("已恢复 $it 项任务"); backupRefresh += 1 }
                                                .onFailure { state.showToast("恢复失败：${it.message}") }
                                        }
                                    } else {
                                        showConfirm(
                                            overlay,
                                            "恢复自动备份",
                                            "当前本机数据将被该备份覆盖，且不可撤销。",
                                            "恢复",
                                            true,
                                        ) {
                                            runCatching { AutoBackupService.restore(state.repo, content, null) }
                                                .onSuccess { state.showToast("已恢复 $it 项任务"); backupRefresh += 1 }
                                                .onFailure { state.showToast("恢复失败：${it.message}") }
                                        }
                                    }
                                })
                            }
                        }
                    }
                }
            }
            item(key = "attachments-note") {
                OrbitCardBox {
                    Text(
                        "附件按 base64 内嵌在 JSON 备份里；单文件建议不超过 5MB。ICS 仅导出未完成任务。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                }
            }
        }
    }
}
