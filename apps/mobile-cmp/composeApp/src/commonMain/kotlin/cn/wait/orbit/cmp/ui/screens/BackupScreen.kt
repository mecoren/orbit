package cn.wait.orbit.cmp.ui.screens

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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.io.BackupStore
import cn.wait.orbit.cmp.core.io.createPlatformFileIO
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.AutoBackupService
import cn.wait.orbit.cmp.data.CloudBackupEntry
import cn.wait.orbit.cmp.data.FullBackupPreview
import cn.wait.orbit.cmp.data.FullBackupService
import cn.wait.orbit.cmp.data.model.BackupPrefs
import cn.wait.orbit.cmp.data.nextBackupAt
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitDropdownPreferenceRow
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSettingsActions
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsNote
import cn.wait.orbit.cmp.ui.components.OrbitSettingsRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsSwitchRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.Text
import kotlin.time.Clock

/**
 * 备份与恢复页（对齐 Flutter `modules/settings/backup_page.dart` 现网四段结构）。
 *
 * 结构：备份（.orfullsync 导出 / 云端副本）→ 恢复（本地文件 / 云端副本，统一预览 +
 * 两段 5s 冷静期，schema 不一致追加第三段）→ 自动备份（频率/时刻全部下拉偏好行）→
 * 本机备份文件（恢复/删除）。明文 JSON/CSV/ICS 导出与导入迁移仍由设置主页数据卡承载，
 * 不在本页重复出现。
 */
@Composable
fun BackupScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val fileIO = remember { createPlatformFileIO() }
    val scope = rememberCoroutineScope()
    val full = remember(state.repo) { FullBackupService(state.repo) }
    var refresh by remember { mutableStateOf(0) }
    var busy by remember { mutableStateOf<String?>(null) }
    var cloudFiles by remember { mutableStateOf<List<CloudBackupEntry>?>(null) }
    var cloudError by remember { mutableStateOf<String?>(null) }
    var deviceId by remember { mutableStateOf(state.repo.settings.deviceId) }

    val configured = state.repo.syncCryptoConfigured
    val unlocked = state.repo.syncCryptoUnlocked
    val syncConfig = state.repo.settings.syncConfig
    val prefs = state.repo.settings.backup
    val localFiles = remember(refresh, busy) { runCatching { full.listLocal() }.getOrDefault(emptyList()) }

    LaunchedEffect(refresh) {
        deviceId = runCatching { full.ensureDeviceId() }.getOrDefault(deviceId)
    }

    LaunchedEffect(refresh, configured, unlocked, syncConfig.serverUrl, syncConfig.protocol, syncConfig.remotePath) {
        if (!configured) {
            cloudFiles = emptyList()
            cloudError = null
        } else if (!unlocked) {
            cloudFiles = emptyList()
            cloudError = "同步密码未解锁"
        } else if (syncConfig.serverUrl.isBlank()) {
            cloudFiles = emptyList()
            cloudError = "尚未配置云同步"
        } else {
            val outcome =
                withContext(Dispatchers.Default) {
                    runCatching { full.listCloud(syncConfig) }
                }
            outcome
                .onSuccess {
                    cloudFiles = it
                    cloudError = null
                }.onFailure {
                    cloudFiles = emptyList()
                    cloudError = it.message ?: "云端副本不可用"
                }
        }
    }

    fun saveBackup(next: BackupPrefs) {
        val now = Clock.System.now().toEpochMilliseconds()
        state.repo.updateSettings {
            it.copy(backup = next.copy(nextBackupAt = nextBackupAt(next, now)))
        }
    }

    fun performRestore(run: () -> Int) {
        if (busy != null) return
        busy = "restore"
        scope.launch {
            val outcome = withContext(Dispatchers.Default) { runCatching { run() } }
            busy = null
            outcome
                .onSuccess { count ->
                    state.showToast("已恢复 $count 条记录")
                    refresh++
                }.onFailure { state.showToast("恢复失败：${it.message ?: "未知错误"}") }
        }
    }

    fun confirmAndRestore(
        preview: FullBackupPreview,
        sourceLabel: String,
        run: () -> Int,
    ) {
        fun finalConfirm() {
            showConfirm(
                overlay,
                "最后确认：立即覆盖恢复",
                "最后一次确认：将用备份「$sourceLabel」的内容立即覆盖当前全部待办数据，" +
                    "未备份的内容将永久丢失且不可撤销。确认选对了备份来源再点，点取消可中止。",
                "确认并恢复",
                true,
                holdSeconds = 5,
            ) {
                if (preview.schemaMismatch) {
                    showConfirm(
                        overlay,
                        "版本不一致仍要恢复",
                        "备份的数据结构版本为 ${preview.schemaVersion}，本机为 ${preview.currentSchemaVersion}。" +
                            "强行恢复可能丢失本机新增字段的数据，且不可撤销。",
                        "仍然恢复",
                        true,
                        holdSeconds = 5,
                    ) { performRestore(run) }
                } else {
                    performRestore(run)
                }
            }
        }
        overlay.show {
            BackupPreviewConfirmSheet(
                preview = preview,
                sourceLabel = sourceLabel,
                onDismiss = overlay::dismiss,
                onConfirm = {
                    overlay.dismiss()
                    finalConfirm()
                },
            )
        }
    }

    fun previewAndRestore(
        payload: ByteArray,
        sourceLabel: String,
    ) {
        if (busy != null) return
        busy = "restore"
        scope.launch {
            val outcome = withContext(Dispatchers.Default) { runCatching { full.peek(payload) } }
            busy = null
            outcome
                .onSuccess { preview ->
                    confirmAndRestore(preview, sourceLabel) { full.restore(payload) }
                }.onFailure {
                    state.showToast("预览失败：${it.message ?: "未知错误"}")
                }
        }
    }

    fun exportLocal() {
        if (busy != null) return
        busy = "exportLocal"
        scope.launch {
            val outcome =
                withContext(Dispatchers.Default) {
                    runCatching { full.saveLocal(full.exportBytes()) }
                }
            busy = null
            outcome
                .onSuccess {
                    refresh++
                    state.showToast("已导出本地备份")
                }.onFailure {
                    state.showToast("本地写入失败：${it.message ?: "未知错误"}")
                }
        }
    }

    fun exportCloud() {
        if (busy != null) return
        busy = "exportCloud"
        scope.launch {
            // OFS2 v2（PBKDF2 600k + 分帧 AES-GCM）+ 整库映射 + 落盘统一放后台线程，
            // 避免 20k 任务/附件库在主线程造成卡顿。
            val local =
                withContext(Dispatchers.Default) {
                    runCatching {
                        val payload = full.exportBytes()
                        full.saveLocal(payload)
                        payload
                    }
                }
            val payload = local.getOrElse {
                busy = null
                state.showToast("导出失败：${it.message ?: "未知错误"}")
                return@launch
            }
            val outcome =
                withContext(Dispatchers.Default) {
                    runCatching { full.uploadCloud(syncConfig, payload) }
                }
            busy = null
            outcome
                .onSuccess {
                    refresh++
                    state.showToast("已备份到本机并上传云端")
                }.onFailure {
                    refresh++
                    state.showToast("本地备份已生成，云端上传失败：${it.message ?: "未知错误"}")
                }
        }
    }

    OrbitGlassHeaderPage(
        header = { OrbitPageHeader(title = "备份与恢复", onBack = { state.back() }) },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 8.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "backup") {
                Column {
                    OrbitSettingsTitle("备份")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "备份是端到端加密的全量数据包（.orfullsync，OFS2 v2 容器，与 Flutter 版双向互通，旧 CMP JSON 信封仍可读；云端列表同时列出两端备份）。只有同一同步密码才能恢复，恢复会覆盖本机全部业务数据。",
                        )
                        Text(
                            if (prefs.lastBackupAt == 0L) {
                                "尚未生成过备份"
                            } else {
                                "上次备份：${formatReminderAt(prefs.lastBackupAt)}"
                            },
                            color = colors.secondaryText,
                            fontSize = 12.sp,
                            modifier = Modifier.padding(start = 16.dp, top = 4.dp, end = 16.dp),
                        )
                        if (deviceId.isNotBlank()) {
                            Text(
                                "本机设备标识：$deviceId",
                                color = colors.secondaryText.copy(alpha = 0.7f),
                                fontSize = 11.sp,
                                modifier = Modifier.padding(start = 16.dp, top = 4.dp, end = 16.dp),
                            )
                        }
                        if (!configured || !unlocked) {
                            Text(
                                if (!configured) {
                                    "需先在「云同步」设置同步密码，导出/恢复加密备份前会要求解锁。"
                                } else {
                                    "同步密码未解锁：请先到「云同步」解锁后再导出或恢复加密备份。"
                                },
                                color = colors.secondaryText.copy(alpha = 0.8f),
                                fontSize = 11.sp,
                                modifier = Modifier.padding(start = 16.dp, top = 6.dp, end = 16.dp),
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OrbitTonalButton(
                                "导出本地备份",
                                onClick = { exportLocal() },
                                modifier = Modifier.weight(1f),
                                enabled = unlocked && busy == null,
                            )
                            OrbitPrimaryButton(
                                if (busy == "exportCloud") "处理中…" else "备份到云端",
                                onClick = { exportCloud() },
                                modifier = Modifier.weight(1f),
                                enabled = unlocked && busy == null,
                            )
                        }
                        if (configured && cloudError != null) {
                            Text(
                                "云端副本不可用：$cloudError",
                                color = colors.secondaryText.copy(alpha = 0.7f),
                                fontSize = 11.sp,
                                modifier = Modifier.padding(start = 16.dp, top = 8.dp, end = 16.dp, bottom = 14.dp),
                            )
                        } else {
                            Spacer(Modifier.height(14.dp))
                        }
                    }
                }
            }

            item(key = "restore") {
                Column {
                    OrbitSettingsTitle("恢复")
                    OrbitSettingsCard {
                        OrbitSettingsDesc("恢复前会先展示备份内容（时间、来源设备、任务抽样），确认后才覆盖本机。")
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            title = "从本地文件恢复",
                            icon = OrbitIconName.fileText,
                            enabled = busy == null,
                            onClick = {
                                if (busy != null) return@OrbitSettingsRow
                                fileIO.importBytes(arrayOf("*/*")) { bytes, _ ->
                                    if (bytes == null) {
                                        state.showToast("已取消导入")
                                    } else {
                                        previewAndRestore(bytes, "本地文件")
                                    }
                                }
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            title = "从云端副本恢复",
                            icon = OrbitIconName.cloud,
                            value =
                                when {
                                    cloudFiles == null -> "读取中…"
                                    cloudFiles.isNullOrEmpty() -> "无副本"
                                    else -> "${cloudFiles?.size ?: 0} 份"
                                },
                            enabled = busy == null && !cloudFiles.isNullOrEmpty(),
                            onClick = {
                                if (busy != null) return@OrbitSettingsRow
                                val files = cloudFiles.orEmpty()
                                if (files.isEmpty()) {
                                    state.showToast(cloudError ?: "云端暂无备份副本")
                                    return@OrbitSettingsRow
                                }
                                showSelectSheet(
                                    overlay,
                                    "选择云端备份",
                                    files.map { "${it.name} · ${formatBackupSize(it.sizeBytes)}" },
                                    -1,
                                ) { index ->
                                    val entry = files.getOrNull(index) ?: return@showSelectSheet
                                    if (busy != null) return@showSelectSheet
                                    busy = "restore"
                                    scope.launch {
                                        val outcome =
                                            withContext(Dispatchers.Default) {
                                                runCatching { full.downloadCloud(syncConfig, entry) }
                                            }
                                        busy = null
                                        outcome
                                            .onSuccess { payload ->
                                                previewAndRestore(payload, entry.name)
                                            }.onFailure {
                                                state.showToast("预览失败：${it.message ?: "云端读取失败"}")
                                            }
                                    }
                                }
                            },
                        )
                    }
                }
            }

            item(key = "auto-backup") {
                AutoBackupSettingsCard(
                    state = state,
                    full = full,
                    prefs = prefs,
                    busy = busy,
                    scope = scope,
                    refresh = refresh,
                    onRefresh = { refresh++ },
                    onSave = ::saveBackup,
                )
            }

            item(key = "local-files") {
                Column {
                    OrbitSettingsTitle(
                        "本机备份文件",
                        subtitle = if (localFiles.isEmpty()) null else "${localFiles.size} 份",
                    )
                    OrbitSettingsCard {
                        if (localFiles.isEmpty()) {
                            Text(
                                "本机还没有备份文件。",
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                modifier = Modifier.fillMaxWidth().padding(16.dp),
                            )
                        } else {
                            localFiles.forEachIndexed { index, file ->
                                if (index > 0) OrbitSettingsDivider()
                                OrbitSettingsRow(
                                    title = file.name,
                                    summary = "${formatBackupSize(file.sizeBytes)} · ${formatReminderAt(file.modifiedAt)}",
                                    enabled = busy == null,
                                    onClick = {
                                        if (busy != null) return@OrbitSettingsRow
                                        busy = "restore"
                                        scope.launch {
                                            val bytes = withContext(Dispatchers.Default) { full.readLocal(file.path) }
                                            busy = null
                                            if (bytes == null) {
                                                state.showToast("备份文件读取失败")
                                            } else {
                                                previewAndRestore(bytes, file.name)
                                            }
                                        }
                                    },
                                    trailing = {
                                        OrbitIconButton(
                                            OrbitIconName.trash2,
                                            "删除 ${file.name}",
                                            onClick = {
                                                if (busy != null) return@OrbitIconButton
                                                showConfirm(
                                                    overlay,
                                                    "删除这份备份？",
                                                    "${file.name}\n删除后无法恢复。",
                                                    "删除",
                                                    true,
                                                ) {
                                                    full.deleteLocal(file.path)
                                                    refresh++
                                                    state.showToast("已删除备份")
                                                }
                                            },
                                            tint = colors.destructive,
                                            size = 20.dp,
                                        )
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

/** 自动备份偏好：频率/分钟/小时/星期/日期全部走设置页同款下拉偏好行。 */
@Composable
private fun AutoBackupSettingsCard(
    state: OrbitAppState,
    full: FullBackupService,
    prefs: BackupPrefs,
    busy: String?,
    scope: kotlinx.coroutines.CoroutineScope,
    refresh: Int,
    onRefresh: () -> Unit,
    onSave: (BackupPrefs) -> Unit,
) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val effectiveType = if (prefs.enabled) prefs.scheduleType.lowercase() else "off"
    val showTime = effectiveType != "off" && effectiveType != "hourly"
    val hour = prefs.hour.coerceIn(0, 23)
    val minuteSlot = prefs.minute.coerceIn(0, 59).let { it - (it % 15) }
    val hourlyMinute = (prefs.scheduleMinute ?: prefs.minute).coerceIn(0, 59)
    val weekdays = listOf("周日", "周一", "周二", "周三", "周四", "周五", "周六")
    val scheduleLabels =
        listOf(
            "off" to "关闭",
            "hourly" to "每小时",
            "daily" to "每天",
            "weekly" to "每周",
            "monthly" to "每月",
            "yearly" to "每年",
        )

    fun two(v: Int) = v.toString().padStart(2, '0')
    var runningAuto by remember { mutableStateOf(false) }
    val autoFiles = remember(refresh, busy) { AutoBackupService.autoFiles() }

    Column {
        OrbitSettingsTitle("自动备份")
        OrbitSettingsCard {
            OrbitSettingsDesc(
                "按频率自动生成加密备份。应用未运行（进程被杀）时不会执行，下次打开会补做当天缺额。",
            )
            OrbitSettingsDivider()
            OrbitDropdownPreferenceRow(
                title = "频率",
                value = scheduleLabels.firstOrNull { it.first == effectiveType }?.second ?: "关闭",
                enabled = busy == null,
                onClick = {
                    showSelectSheet(
                        overlay,
                        "频率",
                        scheduleLabels.map { it.second },
                        scheduleLabels.indexOfFirst { it.first == effectiveType }.coerceAtLeast(0),
                    ) { index ->
                        val type = scheduleLabels.getOrNull(index)?.first ?: return@showSelectSheet
                        onSave(prefs.copy(enabled = type != "off", scheduleType = type))
                    }
                },
            )
            if (effectiveType == "hourly") {
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "分钟",
                    value = "$hourlyMinute 分",
                    enabled = busy == null,
                    onClick = {
                        val options = (0 until 60 step 5).toList()
                        showSelectSheet(
                            overlay,
                            "分钟",
                            options.map { "$it 分" },
                            options.indexOf(hourlyMinute),
                        ) { index ->
                            options.getOrNull(index)?.let { m ->
                                onSave(prefs.copy(scheduleMinute = m))
                            }
                        }
                    },
                )
            }
            if (showTime) {
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "小时",
                    value = "${two(hour)} 时",
                    enabled = busy == null,
                    onClick = {
                        val options = (0 until 24).toList()
                        showSelectSheet(
                            overlay,
                            "小时",
                            options.map { "${two(it)} 时" },
                            hour,
                        ) { index ->
                            options.getOrNull(index)?.let { h ->
                                onSave(prefs.copy(hour = h, minute = minuteSlot))
                            }
                        }
                    },
                )
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "分钟",
                    value = "${two(minuteSlot)} 分",
                    enabled = busy == null,
                    onClick = {
                        val options = (0 until 60 step 15).toList()
                        showSelectSheet(
                            overlay,
                            "分钟",
                            options.map { "${two(it)} 分" },
                            options.indexOf(minuteSlot),
                        ) { index ->
                            options.getOrNull(index)?.let { m ->
                                onSave(prefs.copy(minute = m))
                            }
                        }
                    },
                )
            }
            if (effectiveType == "weekly") {
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "星期",
                    value = weekdays[prefs.weekday.coerceIn(0, 6)],
                    enabled = busy == null,
                    onClick = {
                        showSelectSheet(
                            overlay,
                            "星期",
                            weekdays,
                            prefs.weekday.coerceIn(0, 6),
                        ) { index ->
                            onSave(prefs.copy(weekday = index.coerceIn(0, 6)))
                        }
                    },
                )
            }
            if (effectiveType == "monthly") {
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "日期",
                    value = "${prefs.dayOfMonth.coerceIn(1, 28)} 日",
                    enabled = busy == null,
                    onClick = {
                        val options = (1..28).toList()
                        showSelectSheet(
                            overlay,
                            "日期",
                            options.map { "$it 日" },
                            prefs.dayOfMonth.coerceIn(1, 28) - 1,
                        ) { index ->
                            options.getOrNull(index)?.let { d -> onSave(prefs.copy(dayOfMonth = d)) }
                        }
                    },
                )
            }
            if (effectiveType == "yearly") {
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "月",
                    value = "${prefs.month.coerceIn(1, 12)} 月",
                    enabled = busy == null,
                    onClick = {
                        val options = (1..12).toList()
                        showSelectSheet(
                            overlay,
                            "月",
                            options.map { "$it 月" },
                            prefs.month.coerceIn(1, 12) - 1,
                        ) { index ->
                            options.getOrNull(index)?.let { m -> onSave(prefs.copy(month = m)) }
                        }
                    },
                )
                OrbitSettingsDivider()
                OrbitDropdownPreferenceRow(
                    title = "日",
                    value = "${prefs.dayOfMonth.coerceIn(1, 28)} 日",
                    enabled = busy == null,
                    onClick = {
                        val options = (1..28).toList()
                        showSelectSheet(
                            overlay,
                            "日",
                            options.map { "$it 日" },
                            prefs.dayOfMonth.coerceIn(1, 28) - 1,
                        ) { index ->
                            options.getOrNull(index)?.let { d -> onSave(prefs.copy(dayOfMonth = d)) }
                        }
                    },
                )
            }
            OrbitSettingsDivider()
            OrbitSettingsSwitchRow(
                title = "写入本机备份目录",
                checked = prefs.targetLocal,
                enabled = busy == null,
                onCheckedChange = { value ->
                    if (!value && !prefs.targetCloud) {
                        state.showToast("至少保留一个备份目标")
                    } else {
                        onSave(prefs.copy(targetLocal = value))
                    }
                },
            )
            OrbitSettingsDivider()
            OrbitSettingsSwitchRow(
                title = "上传云端副本",
                checked = prefs.targetCloud,
                enabled = busy == null,
                onCheckedChange = { value ->
                    if (!value && !prefs.targetLocal) {
                        state.showToast("至少保留一个备份目标")
                    } else {
                        onSave(prefs.copy(targetCloud = value))
                    }
                },
            )
            OrbitSettingsDivider()
            OrbitSettingsSwitchRow(
                title = "仅保留最新一份",
                summary = "关闭时保留最近 10 份",
                checked = prefs.keepLatest,
                enabled = busy == null,
                onCheckedChange = { value -> onSave(prefs.copy(keepLatest = value)) },
            )
            if (prefs.nextBackupAt > 0) {
                OrbitSettingsNote("下次自动备份：${formatReminderAt(prefs.nextBackupAt)}", faint = true)
            } else {
                Spacer(Modifier.height(12.dp))
            }
            OrbitSettingsActions {
                OrbitTonalButton(
                    if (runningAuto) "备份中…" else "立即备份",
                    onClick = {
                        if (busy != null || runningAuto) return@OrbitTonalButton
                        runningAuto = true
                        scope.launch {
                            val result =
                                withContext(Dispatchers.Default) {
                                    runCatching { AutoBackupService.backupNow(state.repo) }
                                }
                            result
                                .onSuccess { outcome ->
                                    onRefresh()
                                    outcome.message?.let { state.showToast(it) }
                                    val payload = outcome.cloudPayload
                                    if (payload != null) {
                                        val config = state.repo.settings.syncConfig
                                        if (config.serverUrl.isBlank()) {
                                            state.showToast("云端备份跳过：尚未配置云同步")
                                        } else {
                                            val upload =
                                                withContext(Dispatchers.Default) {
                                                    runCatching { full.uploadCloud(config, payload) }
                                                }
                                            upload
                                                .onSuccess { state.showToast(it) }
                                                .onFailure { state.showToast("云端备份失败：${it.message}") }
                                        }
                                    }
                                }.onFailure { state.showToast("备份失败：${it.message}") }
                            runningAuto = false
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                    enabled = busy == null && !runningAuto,
                )
            }
            if (autoFiles.isNotEmpty()) {
                OrbitSettingsDivider()
                Text(
                    "自动备份文件",
                    color = colors.secondaryText,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 2.dp),
                )
                autoFiles.take(5).forEachIndexed { index, file ->
                    if (index > 0) OrbitSettingsDivider()
                    OrbitSettingsRow(
                        title = file.name,
                        summary = "${formatBackupSize(file.sizeBytes)} · ${formatReminderAt(file.modifiedAt)}",
                        onClick = {
                            if (runningAuto) return@OrbitSettingsRow
                            scope.launch {
                                val content = withContext(Dispatchers.Default) { BackupStore.read(file.path) }
                                if (content == null) {
                                    state.showToast("备份文件读取失败")
                                } else if (EncryptedPayload.isEncrypted(content)) {
                                    showTextInputSheet(
                                        overlay,
                                        "恢复自动备份",
                                        "",
                                        "备份时使用的主密码",
                                        password = true,
                                    ) { password ->
                                        scope.launch {
                                            val outcome =
                                                withContext(Dispatchers.Default) {
                                                    runCatching { AutoBackupService.restore(state.repo, content, password) }
                                                }
                                            outcome
                                                .onSuccess {
                                                    state.showToast("已恢复 $it 条记录")
                                                    onRefresh()
                                                }.onFailure { state.showToast("恢复失败：${it.message}") }
                                        }
                                    }
                                } else {
                                    showConfirm(
                                        overlay,
                                        "恢复自动备份",
                                        "当前本机数据将被该备份覆盖，且不可撤销。",
                                        "恢复",
                                        true,
                                    ) {
                                        scope.launch {
                                            val outcome =
                                                withContext(Dispatchers.Default) {
                                                    runCatching { AutoBackupService.restore(state.repo, content, null) }
                                                }
                                            outcome
                                                .onSuccess {
                                                    state.showToast("已恢复 $it 条记录")
                                                    onRefresh()
                                                }.onFailure { state.showToast("恢复失败：${it.message}") }
                                        }
                                    }
                                }
                            }
                        },
                    )
                }
            }
        }
    }
}

/** 恢复预览确认（第一段 5s 冷静期）：正文/统计/抽样与 Flutter `_PreviewBody` 同口径。 */
@Composable
private fun BackupPreviewConfirmSheet(
    preview: FullBackupPreview,
    sourceLabel: String,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var remaining by remember(preview.createdAt, preview.schemaVersion, sourceLabel) { mutableStateOf(5) }
    LaunchedEffect(preview.createdAt, preview.schemaVersion, sourceLabel) {
        while (remaining > 0) {
            delay(1000)
            remaining -= 1
        }
    }
    OrbitSheet(title = "从备份恢复全部数据", onDismiss = onDismiss) {
        Text("来源：$sourceLabel", color = colors.bodyText, fontSize = 13.sp)
        Spacer(Modifier.height(4.dp))
        Text(
            "备份时间：${formatReminderAt(preview.createdAt)}\n" +
                "来源设备：${preview.sourceDevice.ifBlank { "未知" }}\n" +
                "应用版本：${preview.appVersion.ifBlank { "未知" }}\n" +
                "任务：共 ${preview.tasks}（存活 ${preview.alive} · 已完成 ${preview.done} · 回收站 ${preview.deleted}）",
            color = colors.secondaryText,
            fontSize = 12.sp,
        )
        if (preview.sampleTasks.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("抽样任务", color = colors.secondaryText, fontSize = 12.sp)
            Spacer(Modifier.height(4.dp))
            preview.sampleTasks.forEach { task ->
                Text(
                    "· ${task.title}" +
                        (task.project?.takeIf { it.isNotBlank() }?.let { "（$it）" } ?: "") +
                        if (task.done) " ✓" else "",
                    color = colors.bodyText,
                    fontSize = 12.sp,
                    maxLines = 1,
                )
            }
        }
        if (preview.schemaMismatch) {
            Spacer(Modifier.height(6.dp))
            Text(
                "结构版本不一致：备份为 ${preview.schemaVersion}，本机为 ${preview.currentSchemaVersion}，恢复前将追加确认。",
                color = colors.secondaryText,
                fontSize = 11.sp,
            )
        }
        Spacer(Modifier.height(8.dp))
        Text(
            "恢复会清空本机现有任务、项目、标签等内容后写入备份数据。",
            color = colors.destructive,
            fontSize = 12.sp,
        )
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OrbitTonalButton("取消", onClick = onDismiss, modifier = Modifier.weight(1f))
            OrbitPrimaryButton(
                if (remaining > 0) "确认恢复（${remaining}s）" else "确认恢复",
                onClick = onConfirm,
                modifier = Modifier.weight(1f),
                enabled = remaining <= 0,
                danger = true,
            )
        }
    }
}

private fun formatBackupSize(bytes: Long): String =
    when {
        bytes >= 1024L * 1024L -> "${bytes / (1024L * 1024L)}.${(bytes % (1024L * 1024L)) * 10 / (1024L * 1024L)} MB"
        bytes >= 1024L -> "${bytes / 1024L}.${(bytes % 1024L) * 10 / 1024L} KB"
        else -> "$bytes B"
    }
