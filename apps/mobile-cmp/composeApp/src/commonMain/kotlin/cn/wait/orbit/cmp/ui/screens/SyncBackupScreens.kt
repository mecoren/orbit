package cn.wait.orbit.cmp.ui.screens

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
import androidx.compose.foundation.layout.width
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
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.AutoBackupService
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.CsvImportPreset
import cn.wait.orbit.cmp.data.nextBackupAt
import cn.wait.orbit.cmp.data.previewCsvImport
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDropdownPreferenceRow
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSettingsActions
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsSwitchRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitSwitch
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.CsvImportPreviewSheet
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showPasswordSheet
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.time.Clock
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text

/** 云同步配置（WebDAV + 端到端加密）。 */
@Composable
fun SyncSettingsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val scope = rememberCoroutineScope()
    var config by remember { mutableStateOf(state.repo.settings.syncConfig) }
    var busy by remember { mutableStateOf(false) }
    var stage by remember { mutableStateOf("") }
    var job by remember { mutableStateOf<Job?>(null) }
    var result by remember { mutableStateOf<String?>(null) }
    val service = remember(state.repo) { CloudSyncService(state.repo) }

    fun save(next: SyncConfig) {
        config = next
        state.repo.updateSettings { it.copy(syncConfig = next) }
    }

    /** 同步执行器：阶段文案 + 可取消（取消即取消协程，Ktor 请求随之中断）。 */
    fun run(action: suspend ((String) -> Unit) -> String) {
        if (busy) return
        save(config)
        busy = true
        result = null
        stage = "准备中"
        job = scope.launch {
            val outcome = withContext(Dispatchers.Default) {
                runCatching { action { text -> stage = text } }
            }
            busy = false
            job = null
            stage = ""
            result = outcome.getOrElse {
                if (it is kotlinx.coroutines.CancellationException) "已取消同步" else it.message ?: "失败"
            }
            outcome.onSuccess { state.showToast(it) }
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "云同步配置",
                onBack = { state.back() },
            )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "fields") {
                Column {
                    OrbitSettingsTitle("云同步连接")
                    OrbitSettingsCard {
                        OrbitSettingsDesc("数据以 AES-256-GCM 端到端加密后上传，服务商无法读取内容。")
                        OrbitDropdownPreferenceRow(
                            title = "引擎",
                            value = if (config.isS3) "S3 / OSS" else "WebDAV",
                            onClick = {
                                showSelectSheet(
                                    overlay,
                                    "引擎",
                                    listOf("WebDAV", "S3 / OSS"),
                                    if (config.isS3) 1 else 0,
                                ) { index ->
                                    save(config.copy(protocol = if (index == 1) "s3" else "webdav"))
                                }
                            },
                        )
                        OrbitSettingsDivider()
                        Column(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 16.dp)) {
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
                        }
                    }
                }
            }
            item(key = "options") {
                Column {
                    OrbitSettingsTitle("同步调度")
                    OrbitSettingsCard {
                        OrbitSettingsSwitchRow(
                            title = "定时同步",
                            summary = "应用在前台时按间隔自动同步",
                            checked = config.autoSyncEnabled,
                            onCheckedChange = { value -> save(config.copy(autoSyncEnabled = value)) },
                        )
                        OrbitSettingsDivider()
                        val intervalOptions = listOf(10, 30, 60, 120, 360)
                        val intervalLabels = listOf("10 分钟", "30 分钟", "1 小时", "2 小时", "6 小时")
                        OrbitDropdownPreferenceRow(
                            title = "同步间隔",
                            value = intervalLabels.getOrElse(intervalOptions.indexOf(config.intervalMinutes)) { "${config.intervalMinutes} 分钟" },
                            enabled = config.autoSyncEnabled,
                            onClick = {
                                showSelectSheet(
                                    overlay,
                                    "同步间隔",
                                    intervalLabels,
                                    intervalOptions.indexOf(config.intervalMinutes).coerceAtLeast(0),
                                ) { index -> save(config.copy(intervalMinutes = intervalOptions[index])) }
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "修改后立即同步",
                            summary = if (!config.autoSyncEnabled) {
                                "需开启上方「定时同步」总开关"
                            } else {
                                "编辑后约 5 秒自动推送（需已解锁同步密码）"
                            },
                            checked = config.syncOnChange,
                            onCheckedChange = { value -> save(config.copy(syncOnChange = value)) },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "跳过 TLS 验证",
                            summary = if (config.skipTlsVerify) "自签名证书场景专用，存在中间人风险" else "校验服务器证书（推荐）",
                            checked = config.skipTlsVerify,
                            onCheckedChange = { value -> save(config.copy(skipTlsVerify = value)) },
                        )
                        OrbitSettingsDivider()
                        Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
                            OrbitTextField(
                                config.timeoutSeconds.toString(),
                                { draft ->
                                    draft.toIntOrNull()?.let { seconds ->
                                        save(config.copy(timeoutSeconds = seconds.coerceIn(5, 600)))
                                    }
                                },
                                "请求超时（秒，5–600）",
                            )
                        }
                        if (config.serverUrl.isNotBlank()) {
                            OrbitSettingsDivider()
                            OrbitSettingsActions {
                                OrbitTonalButton(
                                    "断开云同步",
                                    onClick = {
                                        showConfirm(
                                            overlay,
                                            "断开云同步？",
                                            "将清除本机保存的连接配置与凭据；本地数据与云端文件均不会删除，之后可随时重新配置。",
                                            "断开",
                                            true,
                                        ) {
                                            state.repo.updateSettings { it.copy(syncConfig = SyncConfig()) }
                                            config = SyncConfig()
                                            result = null
                                            state.showToast("已断开云同步（本地数据与云端文件均未删除）")
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                    }
                }
            }
            item(key = "crypto") {
                Column {
                    OrbitSettingsTitle("同步密码（端到端加密）")
                    OrbitSettingsCard {
                        val configured = state.repo.syncCryptoConfigured
                        val unlocked = state.repo.syncCryptoUnlocked
                        OrbitSettingsDesc(
                            when {
                                !configured -> "尚未设置。设置后所有云端数据以该密码端到端加密；其他设备输入相同密码即可解锁同步。"
                                unlocked -> "已解锁 · 云端同步与加密备份均使用该密码加密（仅进程内缓存）"
                                else -> "已设置（本机未解锁）。同步与加密备份前需先解锁。"
                            },
                            faint = !unlocked,
                        )
                        if (!configured) {
                            OrbitSettingsActions {
                                OrbitPrimaryButton(
                                    "设置密码",
                                    onClick = {
                                        showPasswordSheet(
                                            overlay,
                                            "设置同步密码",
                                            "设置后所有上传数据以该密码端到端加密，其他设备输入相同密码即可解锁同步。",
                                            listOf("同步密码", "确认密码"),
                                            "设置并解锁",
                                        ) { values ->
                                            when {
                                                values[0].length < 6 -> state.showToast("同步密码至少 6 位")
                                                values[0] != values[1] -> state.showToast("两次输入的密码不一致")
                                                state.repo.setSyncPassword(values[0]) -> state.showToast("同步密码已设置，端到端加密已就绪")
                                            }
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        } else if (!unlocked) {
                            OrbitSettingsActions {
                                OrbitPrimaryButton(
                                    "解锁同步密码",
                                    onClick = {
                                        showPasswordSheet(
                                            overlay,
                                            "解锁同步密码",
                                            "输入本机同步密码以参与云端同步与加密备份。",
                                            listOf("同步密码"),
                                            "解锁",
                                        ) { values ->
                                            if (state.repo.unlockSyncPassword(values[0])) {
                                                state.showToast("已解锁")
                                            } else {
                                                state.showToast("同步密码错误")
                                            }
                                        }
                                    },
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }
                        OrbitSettingsDivider()
                        OrbitSettingsActions {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                OrbitTonalButton(
                                    "锁定",
                                    onClick = {
                                        state.repo.lockSyncPassword()
                                        state.showToast("已锁定")
                                    },
                                    modifier = Modifier.weight(1f),
                                    enabled = unlocked,
                                )
                                OrbitTonalButton(
                                    "修改密码",
                                    onClick = {
                                        showPasswordSheet(
                                            overlay,
                                            "修改同步密码",
                                            "改密等于更换密钥：下轮同步会把云端数据整量重传，期间请勿在其他设备同步。",
                                            listOf("当前同步密码", "新同步密码", "确认新密码"),
                                            "确认修改",
                                        ) { values ->
                                            when {
                                                values[1].length < 6 -> state.showToast("同步密码至少 6 位")
                                                values[1] != values[2] -> state.showToast("两次输入的新密码不一致")
                                                !state.repo.changeSyncPassword(values[0], values[1]) ->
                                                    state.showToast("当前同步密码错误")
                                                else -> state.showToast("同步密码已修改，云端数据已用新密钥重传")
                                            }
                                        }
                                    },
                                    modifier = Modifier.weight(1f),
                                    enabled = unlocked,
                                )
                            }
                        }
                    }
                }
            }
            item(key = "actions") {
                OrbitCardBox {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitTonalButton("测试连接", onClick = {
                            run { _ -> service.testConnection(config) }
                        }, modifier = Modifier.weight(1f))
                        OrbitPrimaryButton(
                            if (busy) "同步中…" else "立即同步",
                            onClick = { run { onStage -> service.sync(config, onStage) } },
                            modifier = Modifier.weight(1f),
                            enabled = !busy && config.serverUrl.isNotBlank() &&
                                state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked &&
                                (!config.isS3 || (
                                    config.bucket.isNotBlank() && config.region.isNotBlank() &&
                                        config.accessKey.isNotBlank() && config.secretKey.isNotBlank()
                                    )),
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitTonalButton(
                            "覆盖云端",
                            onClick = {
                                showConfirm(
                                    overlay,
                                    "以本机为准覆盖云端",
                                    "将用本机数据替换云端同步文件；其他设备尚未拉取的改动会丢失。",
                                    confirmLabel = "覆盖",
                                    destructive = true,
                                ) { run { onStage -> service.pushOnly(config, onStage) } }
                            },
                            modifier = Modifier.weight(1f),
                            enabled = !busy && state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked,
                        )
                        OrbitTonalButton(
                            "仅拉取",
                            onClick = { run { onStage -> service.pullOnly(config, onStage) } },
                            modifier = Modifier.weight(1f),
                            enabled = !busy && state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked,
                        )
                    }
                    if (busy) {
                        Spacer(Modifier.height(10.dp))
                        LinearProgressIndicator(
                            modifier = Modifier.fillMaxWidth(),
                            height = 4.dp,
                            colors = ProgressIndicatorDefaults.progressIndicatorColors(
                                foregroundColor = colors.accent,
                                backgroundColor = colors.divider,
                            ),
                        )
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(stage.ifBlank { "同步中…" }, color = colors.secondaryText, fontSize = 12.sp, modifier = Modifier.weight(1f))
                            OrbitTonalButton("取消同步", onClick = { job?.cancel() })
                        }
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
            item(key = "history") {
                val history = state.repo.settings.syncHistory
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("同步历史", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.weight(1f))
                        OrbitTonalButton(
                            "清空",
                            onClick = {
                                state.repo.updateSettings { it.copy(syncHistory = emptyList()) }
                                state.showToast("同步历史已清空")
                            },
                            enabled = history.isNotEmpty(),
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    if (history.isEmpty()) {
                        Text("暂无记录（本地留档，不同步）", color = colors.deactivatedText, fontSize = 11.sp)
                    } else {
                        history.take(8).forEach { entry ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    when (entry.mode) {
                                        "push" -> "上传"
                                        "pull" -> "拉取"
                                        else -> "同步"
                                    },
                                    color = if (entry.ok) colors.success else colors.destructive,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Spacer(Modifier.width(8.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(entry.message, color = colors.bodyText, fontSize = 11.sp, maxLines = 1)
                                    Text(
                                        "${cn.wait.orbit.cmp.core.time.formatReminderAt(entry.at)} · " +
                                            (if (entry.bytes > 0) "${entry.bytes / 1024} KB" else "—") +
                                            (if (entry.conflicts > 0) " · 冲突 ${entry.conflicts}" else ""),
                                        color = colors.deactivatedText,
                                        fontSize = 10.sp,
                                    )
                                }
                            }
                            Spacer(Modifier.height(6.dp))
                        }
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
    val scope = rememberCoroutineScope()
    val dateTag = todayLocal().toString()
    var backupRefresh by remember { mutableStateOf(0) }
    var includeDeleted by remember { mutableStateOf(true) }

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(title = "备份与恢复", subtitle = "本机文件 · 含附件 base64", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "export") {
                OrbitCardBox {
                    Text("导出", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text("JSON 备份包含任务/项目/标签/模板/筛选器/附件与设置，可用于完整恢复。", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.height(8.dp))
                    OrbitChip("包含回收站条目", includeDeleted, onClick = { includeDeleted = !includeDeleted })
                    Spacer(Modifier.height(10.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitPrimaryButton(
                            "导出 JSON 完整备份",
                            onClick = {
                                showConfirm(
                                    overlay,
                                    "明文导出",
                                    "导出的 JSON 未加密，任何能读取文件的人都能看到全部任务内容" +
                                        if (includeDeleted) "（含回收站条目）。" else "（已排除回收站条目）。",
                                    "继续导出",
                                    false,
                                ) {
                                    fileIO.exportText(
                                        "orbit-backup-$dateTag.json",
                                        state.repo.exportJson(includeDeleted),
                                        "application/json",
                                    ) { ok -> state.showToast(if (ok) "已导出 JSON 备份" else "已取消导出") }
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OrbitTonalButton(
                            "导出 CSV（任务表）",
                            onClick = {
                                showConfirm(
                                    overlay,
                                    "明文导出",
                                    "导出的 CSV 未加密，任何能读取文件的人都能看到任务标题与描述" +
                                        if (includeDeleted) "（含回收站条目）。" else "（已排除回收站条目）。",
                                    "继续导出",
                                    false,
                                ) {
                                    fileIO.exportText(
                                        "orbit-tasks-$dateTag.csv",
                                        state.repo.exportCsv(includeDeleted),
                                        "text/csv",
                                    ) { ok -> state.showToast(if (ok) "已导出 CSV" else "已取消导出") }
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
                var importPreset by remember { mutableStateOf(CsvImportPreset.ORBIT) }
                OrbitCardBox {
                    Text("恢复 / 导入", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "JSON 为覆盖式恢复；CSV/ICS 为追加导入（可选预设，项目/标签按名称自动创建）。",
                        color = colors.secondaryText,
                        fontSize = 11.sp,
                    )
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
                    Text("导入预设", color = colors.secondaryText, fontSize = 12.sp)
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip(
                            CsvImportPreset.ORBIT.label,
                            importPreset == CsvImportPreset.ORBIT,
                            onClick = { importPreset = CsvImportPreset.ORBIT },
                        )
                        OrbitChip(
                            CsvImportPreset.TODOIST.label,
                            importPreset == CsvImportPreset.TODOIST,
                            onClick = { importPreset = CsvImportPreset.TODOIST },
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitChip(
                            CsvImportPreset.TICKTICK.label,
                            importPreset == CsvImportPreset.TICKTICK,
                            onClick = { importPreset = CsvImportPreset.TICKTICK },
                        )
                        OrbitChip(
                            CsvImportPreset.ICS.label,
                            importPreset == CsvImportPreset.ICS,
                            onClick = { importPreset = CsvImportPreset.ICS },
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    OrbitTonalButton(
                        "选择文件并预览导入",
                        onClick = {
                            val mimeTypes = if (importPreset == CsvImportPreset.ICS) {
                                arrayOf("text/calendar", "text/plain")
                            } else {
                                arrayOf("text/csv", "text/plain")
                            }
                            fileIO.importBytes(mimeTypes) { bytes, name ->
                                if (bytes == null) {
                                    state.showToast("已取消导入")
                                } else if (bytes.size > cn.wait.orbit.cmp.data.CsvImportLimits.MAX_BYTES) {
                                    state.showToast("文件过大（上限 20 MB），请拆分后分批导入")
                                } else {
                                    // 解码与预览移到后台线程：20 MB 文件不再卡住 UI。
                                    scope.launch {
                                        val outcome = withContext(Dispatchers.Default) {
                                            runCatching {
                                                val text = bytes.decodeToString()
                                                text to previewCsvImport(
                                                    content = text,
                                                    preset = importPreset,
                                                    byteSize = bytes.size,
                                                )
                                            }
                                        }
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
                    )
                }
            }
            item(key = "fullsync") {
                val full = remember(state.repo) { cn.wait.orbit.cmp.data.FullBackupService(state.repo) }
                val configured = state.repo.syncCryptoConfigured
                val unlocked = state.repo.syncCryptoUnlocked
                val syncConfig = state.repo.settings.syncConfig
                var busy by remember { mutableStateOf(false) }
                var localRefresh by remember { mutableStateOf(0) }
                var cloudFiles by remember { mutableStateOf<List<cn.wait.orbit.cmp.data.CloudBackupEntry>?>(null) }
                val localFiles = remember(localRefresh) { full.listLocal() }
                fun restoreCloudEntry(entry: cn.wait.orbit.cmp.data.CloudBackupEntry) {
                    if (busy) return
                    busy = true
                    scope.launch {
                        val outcome = withContext(Dispatchers.Default) {
                            runCatching { full.downloadCloud(syncConfig, entry) }
                        }
                        busy = false
                        outcome.onSuccess { payload ->
                            val preview = runCatching { full.peek(payload) }.getOrElse {
                                state.showToast(it.message ?: "备份无法读取")
                                return@onSuccess
                            }
                            showConfirm(
                                overlay,
                                "从云端恢复加密备份",
                                "备份时间 ${cn.wait.orbit.cmp.core.time.formatReminderAt(preview.createdAt)}" +
                                    " · 任务 ${preview.tasks} · 项目 ${preview.projects} · 标签 ${preview.labels}。" +
                                    "\n恢复会覆盖当前全部本机数据且不可撤销。",
                                "覆盖恢复",
                                true,
                            ) {
                                runCatching { full.restore(payload) }
                                    .onSuccess { state.showToast("已从云端备份恢复 $it 项任务") }
                                    .onFailure { state.showToast("恢复失败：${it.message}") }
                            }
                        }.onFailure { state.showToast(it.message ?: "云端恢复失败") }
                    }
                }
                fun runCloud(action: suspend () -> String) {
                    if (busy) return
                    busy = true
                    scope.launch {
                        val outcome = withContext(Dispatchers.Default) { runCatching { action() } }
                        busy = false
                        outcome.onSuccess { message ->
                            state.showToast(message)
                            localRefresh++
                        }.onFailure { state.showToast(it.message ?: "操作失败") }
                    }
                }
                OrbitCardBox {
                    Text("加密全量备份（.orfullsync）", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        if (!configured) {
                            "需先在「云同步」设置同步密码；备份用该密码端到端加密，恢复会整库覆盖。"
                        } else if (!unlocked) {
                            "同步密码未解锁：请到「云同步」解锁后再导出/恢复加密备份。"
                        } else {
                            "已就绪：导出/恢复均使用同步密码加密（恢复前先预览计数）。"
                        },
                        color = if (unlocked) colors.success else colors.secondaryText,
                        fontSize = 11.sp,
                    )
                    Spacer(Modifier.height(10.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrbitPrimaryButton(
                            "导出本地加密备份",
                            onClick = {
                                runCatching { full.exportPayload() }.onSuccess { payload ->
                                    fileIO.exportText(
                                        "orbit-$dateTag.orfullsync",
                                        payload,
                                        "application/octet-stream",
                                    ) { ok -> state.showToast(if (ok) "已导出加密备份" else "已取消导出") }
                                }.onFailure { state.showToast(it.message ?: "导出失败") }
                            },
                            modifier = Modifier.fillMaxWidth(),
                            enabled = unlocked && !busy,
                        )
                        OrbitTonalButton(
                            if (busy) "处理中…" else "备份到云端",
                            onClick = {
                                val payload = runCatching { full.exportPayload() }
                                    .getOrElse {
                                        state.showToast(it.message ?: "导出失败")
                                        null
                                    } ?: return@OrbitTonalButton
                                runCloud { full.uploadCloud(syncConfig, payload) }
                            },
                            modifier = Modifier.fillMaxWidth(),
                            enabled = unlocked && !busy && syncConfig.serverUrl.isNotBlank(),
                        )
                        OrbitTonalButton(
                            if (busy) "处理中…" else "云端备份列表（选择恢复）",
                            onClick = {
                                if (busy) return@OrbitTonalButton
                                busy = true
                                scope.launch {
                                    val outcome = withContext(Dispatchers.Default) {
                                        runCatching { full.listCloud(syncConfig) }
                                    }
                                    busy = false
                                    outcome.onSuccess { cloudFiles = it }
                                        .onFailure { state.showToast(it.message ?: "云端列表读取失败") }
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                            enabled = unlocked && !busy && syncConfig.serverUrl.isNotBlank(),
                        )
                        cloudFiles?.let { entries ->
                            if (entries.isEmpty()) {
                                Text("云端还没有备份", color = colors.secondaryText, fontSize = 11.sp)
                            } else {
                                entries.take(8).forEach { entry ->
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Column(Modifier.weight(1f)) {
                                            Text(entry.name, color = colors.bodyText, fontSize = 11.sp, maxLines = 1)
                                            Text(
                                                "${entry.sizeBytes / 1024} KB",
                                                color = colors.deactivatedText,
                                                fontSize = 10.sp,
                                            )
                                        }
                                        OrbitTonalButton(
                                            "恢复",
                                            onClick = { restoreCloudEntry(entry) },
                                            enabled = unlocked && !busy,
                                        )
                                    }
                                }
                            }
                        }
                        OrbitTonalButton(
                            "从文件恢复加密备份",
                            onClick = {
                                fileIO.importText { text ->
                                    if (text == null) {
                                        state.showToast("已取消导入")
                                    } else {
                                        val preview = runCatching { full.peek(text) }.getOrElse {
                                            state.showToast(it.message ?: "备份无法读取")
                                            return@importText
                                        }
                                        showConfirm(
                                            overlay,
                                            "恢复加密备份",
                                            "备份时间 ${cn.wait.orbit.cmp.core.time.formatReminderAt(preview.createdAt)}" +
                                                " · 任务 ${preview.tasks} · 项目 ${preview.projects} · 标签 ${preview.labels} · " +
                                                "附件 ${preview.attachments}。\n恢复会覆盖当前全部本机数据且不可撤销。" +
                                                (if (preview.sampleTitles.isEmpty()) "" else "\n示例：${preview.sampleTitles.joinToString("、")}"),
                                            "覆盖恢复",
                                            true,
                                        ) {
                                            runCatching { full.restore(text) }
                                                .onSuccess { state.showToast("已从加密备份恢复 $it 项任务") }
                                                .onFailure { state.showToast("恢复失败：${it.message}") }
                                        }
                                    }
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                            enabled = unlocked && !busy,
                        )
                        if (localFiles.isNotEmpty()) {
                            Text("本机备份文件", color = colors.secondaryText, fontSize = 12.sp)
                            localFiles.take(5).forEach { file ->
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(file.name, color = colors.bodyText, fontSize = 11.sp, maxLines = 1)
                                        Text(
                                            "${file.sizeBytes / 1024} KB · ${cn.wait.orbit.cmp.core.time.formatReminderAt(file.modifiedAt)}",
                                            color = colors.deactivatedText,
                                            fontSize = 10.sp,
                                        )
                                    }
                                    OrbitTonalButton(
                                        "恢复",
                                        onClick = {
                                            val text = full.readLocal(file.path)
                                            if (text == null) {
                                                state.showToast("备份文件读取失败")
                                            } else {
                                                val preview = runCatching { full.peek(text) }.getOrElse {
                                                    state.showToast(it.message ?: "备份无法读取")
                                                    return@OrbitTonalButton
                                                }
                                                showConfirm(
                                                    overlay,
                                                    "恢复本机加密备份",
                                                    "任务 ${preview.tasks} · 项目 ${preview.projects} · 标签 ${preview.labels}。" +
                                                        "\n恢复会覆盖当前全部本机数据且不可撤销。",
                                                    "覆盖恢复",
                                                    true,
                                                ) {
                                                    runCatching { full.restore(text) }
                                                        .onSuccess { state.showToast("已恢复 $it 项任务") }
                                                        .onFailure { state.showToast("恢复失败：${it.message}") }
                                                }
                                            }
                                        },
                                        enabled = unlocked && !busy,
                                    )
                                    Spacer(Modifier.width(6.dp))
                                    OrbitTonalButton(
                                        "删除",
                                        onClick = {
                                            full.deleteLocal(file.path)
                                            localRefresh++
                                            state.showToast("已删除备份文件")
                                        },
                                    )
                                }
                            }
                        }
                    }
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
                        OrbitSwitch(checked = prefs.enabled, onCheckedChange = { value ->
                            saveBackup(prefs.copy(enabled = value))
                        })
                    }
                    if (prefs.enabled) {
                        Spacer(Modifier.height(8.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text("备份到本机", color = colors.bodyText, fontSize = 13.sp)
                                Text("backups/ 目录，加密库写主密码信封", color = colors.secondaryText, fontSize = 10.sp)
                            }
                            OrbitSwitch(checked = prefs.targetLocal, onCheckedChange = { value ->
                                if (!value && !prefs.targetCloud) {
                                    state.showToast("至少保留一个备份目标")
                                } else {
                                    saveBackup(prefs.copy(targetLocal = value))
                                }
                            })
                        }
                        Spacer(Modifier.height(6.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text("备份到云端", color = colors.bodyText, fontSize = 13.sp)
                                Text("加密副本上传到云同步目录（需同步密码解锁）", color = colors.secondaryText, fontSize = 10.sp)
                            }
                            OrbitSwitch(checked = prefs.targetCloud, onCheckedChange = { value ->
                                if (!value && !prefs.targetLocal) {
                                    state.showToast("至少保留一个备份目标")
                                } else {
                                    saveBackup(prefs.copy(targetCloud = value))
                                }
                            })
                        }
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
                                OrbitSwitch(checked = prefs.keepLatest, onCheckedChange = { value ->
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
                                    .onSuccess { outcome ->
                                        backupRefresh += 1
                                        outcome.message?.let { state.showToast(it) }
                                        val payload = outcome.cloudPayload
                                        if (payload != null) {
                                            val config = state.repo.settings.syncConfig
                                            if (config.serverUrl.isBlank()) {
                                                state.showToast("云端备份跳过：尚未配置云同步")
                                            } else {
                                                scope.launch {
                                                    val result = withContext(Dispatchers.Default) {
                                                        runCatching {
                                                            cn.wait.orbit.cmp.data.FullBackupService(state.repo)
                                                                .uploadCloud(config, payload)
                                                        }
                                                    }
                                                    result.onSuccess { state.showToast(it) }
                                                        .onFailure { state.showToast("云端备份失败：${it.message}") }
                                                }
                                            }
                                        }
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
