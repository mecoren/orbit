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
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitReveal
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
    var timeoutDraft by remember(config.timeoutSeconds) { mutableStateOf(config.timeoutSeconds.toString()) }
    var busy by remember { mutableStateOf(false) }
    var stage by remember { mutableStateOf("") }
    var job by remember { mutableStateOf<Job?>(null) }
    var result by remember { mutableStateOf<String?>(null) }
    var historyScope by remember { mutableStateOf("all") }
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
            try {
                val msg = withContext(Dispatchers.Default) {
                    action { text -> stage = text }
                }
                result = msg
                state.showToast(msg)
            } catch (_: kotlinx.coroutines.CancellationException) {
                result = "已取消同步"
                state.showToast("已取消同步")
            } catch (e: Throwable) {
                val msg = e.message ?: "失败"
                result = msg
                state.showToast(msg)
            } finally {
                busy = false
                job = null
                stage = ""
            }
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
                        OrbitGlassDropdownPreference(
                            title = "引擎",
                            items = listOf("WebDAV", "S3 / OSS"),
                            selectedIndex = if (config.isS3) 1 else 0,
                            onSelectedIndexChange = { index ->
                                save(config.copy(protocol = if (index == 1) "s3" else "webdav"))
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
                        val effectiveInterval = config.effectiveIntervalMinutes
                        val intervalIndex = intervalOptions.indexOf(effectiveInterval)
                            .takeIf { it >= 0 } ?: intervalOptions.size
                        OrbitGlassDropdownPreference(
                            title = "同步间隔",
                            items = if (intervalIndex == intervalOptions.size) {
                                intervalLabels + "${effectiveInterval} 分钟"
                            } else {
                                intervalLabels
                            },
                            selectedIndex = intervalIndex,
                            enabled = config.autoSyncEnabled,
                            onSelectedIndexChange = { index ->
                                if (index in intervalOptions.indices) {
                                    save(config.copy(intervalMinutes = intervalOptions[index]))
                                }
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
                                timeoutDraft,
                                { draft ->
                                    val digits = draft.filter(Char::isDigit).take(3)
                                    timeoutDraft = digits
                                    digits.toIntOrNull()?.takeIf { it in 5..600 }?.let { seconds ->
                                        save(config.copy(timeoutSeconds = seconds))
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
                                !configured -> "尚未设置。v2 密钥方案：同一密码在任何设备派生同一把密钥，无需密钥包分发；设置后云端数据以该密码端到端加密。"
                                unlocked -> "已解锁 · v2 确定性派生（无需密钥包），云端同步与加密备份均使用该密码加密（已加密保存在本机安全存储，冷启动自动解锁）"
                                else -> "已设置（v2 确定性派生，无需密钥包；本机未解锁）。同步与加密备份前需先解锁。"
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
                                                else -> showConfirm(
                                                    overlay,
                                                    "修改同步密码",
                                                    "修改密码将更换数据密钥并用新密钥全量重传云端数据：" +
                                                        "传完之前请勿在其他设备同步，其他设备此后须用新密码。" +
                                                        "若上传失败，本机密码会自动回滚为原密码。此操作不可撤销。",
                                                    "确认修改",
                                                    true,
                                                    holdSeconds = 5,
                                                ) {
                                                    run { onStage ->
                                                        service.changePasswordAndRekey(values[0], values[1], onStage)
                                                    }
                                                }
                                            }
                                        }
                                    },
                                    modifier = Modifier.weight(1f),
                                    enabled = unlocked,
                                )
                            }
                        }
                        if (configured) {
                            OrbitSettingsDivider()
                            OrbitSettingsActions {
                                OrbitTonalButton(
                                    "忘记本机同步密码缓存",
                                    onClick = {
                                        state.repo.forgetCachedSyncPassword()
                                        state.showToast("已清除本机同步密码缓存（当前会话仍保持解锁，下次启动需重新输入）")
                                    },
                                    modifier = Modifier.fillMaxWidth(),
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
                            OrbitReveal(revealKey = stage, modifier = Modifier.weight(1f)) {
                                Text(stage.ifBlank { "同步中…" }, color = colors.secondaryText, fontSize = 12.sp)
                            }
                            OrbitTonalButton("取消同步", onClick = { job?.cancel() })
                        }
                    }
                    if (result != null) {
                        Spacer(Modifier.height(10.dp))
                        OrbitReveal(revealKey = result) {
                            Text(result!!, color = if (result!!.contains("失败") || result!!.contains("错误")) colors.destructive else colors.secondaryText, fontSize = 12.sp)
                        }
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
                val scopes = listOf(
                    "all" to "全部",
                    "sync" to "完整同步",
                    "push" to "仅推送",
                    "pull" to "先拉后推",
                )
                val shown = if (historyScope == "all") history else history.filter { it.mode == historyScope }
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("同步历史", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.weight(1f))
                        Text("近 ${shown.size} 次", color = colors.secondaryText, fontSize = 11.sp)
                        Spacer(Modifier.width(8.dp))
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
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        scopes.forEach { (key, label) ->
                            OrbitChip(label, historyScope == key, onClick = { historyScope = key })
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    if (shown.isEmpty()) {
                        Text(
                            if (history.isEmpty()) "暂无同步记录；每次同步完成后会在这里留档。" else "该类型暂无记录",
                            color = colors.deactivatedText,
                            fontSize = 11.sp,
                        )
                    } else {
                        shown.take(20).forEach { entry ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    when (entry.mode) {
                                        "push" -> "仅推送"
                                        "pull" -> "先拉后推"
                                        else -> "完整同步"
                                    },
                                    color = colors.bodyText,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Spacer(Modifier.width(6.dp))
                                Text(
                                    if (entry.ok) "成功" else "失败",
                                    color = if (entry.ok) colors.success else colors.destructive,
                                    fontSize = 11.sp,
                                )
                                Spacer(Modifier.weight(1f))
                                Text(
                                    cn.wait.orbit.cmp.core.time.formatReminderAt(entry.at),
                                    color = colors.secondaryText,
                                    fontSize = 10.sp,
                                )
                            }
                            Column(Modifier.fillMaxWidth().padding(start = 0.dp, top = 2.dp)) {
                                Text(entry.message, color = colors.bodyText, fontSize = 11.sp, maxLines = 2)
                                Text(
                                    "传输 ${if (entry.bytes > 0) "${entry.bytes / 1024} KB" else "—"} · 冲突 ${entry.conflicts}",
                                    color = colors.deactivatedText,
                                    fontSize = 10.sp,
                                )
                            }
                            Spacer(Modifier.height(8.dp))
                        }
                    }
                }
            }
            item(key = "ledger") {
                val settings = state.repo.settings
                val history = settings.syncHistory
                val last = history.firstOrNull()
                OrbitCardBox {
                    Text("同步账本", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Text("引擎诊断（单文件快照）", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.height(8.dp))
                    SyncLedgerRow("上次同步", if (settings.syncConfig.lastSyncAt > 0) cn.wait.orbit.cmp.core.time.formatReminderAt(settings.syncConfig.lastSyncAt) else "—")
                    SyncLedgerRow(
                        "最近结果",
                        last?.let {
                            (if (it.mode == "push") "仅推送" else if (it.mode == "pull") "先拉后推" else "完整同步") +
                                if (it.ok) " · 成功" else " · 失败"
                        } ?: "未建立",
                    )
                    SyncLedgerRow("本机设备", settings.deviceId.ifBlank { "—" })
                    SyncLedgerRow("本地写序号", state.repo.localWriteSeq.toString())
                    SyncLedgerRow("待处理冲突", state.repo.countConflicts("unresolved").toString())
                    SyncLedgerRow("历史留档", "${history.size} 条")
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "本端采用单文件加密快照引擎（无分桶/附件对象）；每次同步按 uuid 合并远端与本地快照后整量上传，因此没有云端孤儿对象需要清理。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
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

@Composable
private fun SyncLedgerRow(label: String, value: String) {
    val colors = OrbitTheme.colors
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
        Text(label, color = colors.secondaryText, fontSize = 12.sp, modifier = Modifier.width(84.dp))
        Text(value, color = colors.bodyText, fontSize = 12.sp, modifier = Modifier.weight(1f))
    }
}
