package cn.wait.orbit.cmp.ui.screens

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
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitDropdownPreferenceRow
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSettingsActions
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsSwitchRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showPasswordSheet
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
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
