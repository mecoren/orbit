package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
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
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.data.CloudSyncService
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text

/** 同步错误文案压缩（去掉异常前缀标签，保留主体；对齐 Flutter `_shortErr`）。 */
private fun shortSyncError(raw: String): String {
    val text = raw.trim().substringAfter(']', raw).trim().ifBlank { raw.trim() }
    return if (text.length > 80) "${text.take(80)}…" else text
}

private fun syncErrorMessage(raw: String): String {
    val text = shortSyncError(raw)
    return when {
        text.contains("wrong_password", true) -> "同步密码错误，请重新解锁"
        text.contains("CryptoLocked", true) || text.contains("SyncLocked", true) ||
            text.contains("同步密码未解锁") -> "同步密码未解锁，请先在云同步设置中解锁"
        text.contains("key_mismatch", true) -> "同步密钥与云端数据不匹配，请到云同步设置恢复"
        text.contains("payload_version", true) -> "云端数据由更高版本写入，请升级应用后重试"
        text.isBlank() -> "同步失败"
        else -> text
    }
}

/**
 * 云同步执行器（侧栏同步面板 / 设置主页共用）：阶段回调 + 可取消协程。
 * 取消统一走协作式取消，`CancellationException` 单独还原待命态，不记成失败。
 */
@Stable
class SyncRunner(
    private val state: OrbitAppState,
    private val scope: CoroutineScope,
    private val onSuccess: (String) -> Unit = {},
) {
    var busy by mutableStateOf(false)
        private set
    var cancelling by mutableStateOf(false)
        private set
    var stage by mutableStateOf("")
        private set
    var error by mutableStateOf<String?>(null)
        private set
    private var job: Job? = null

    fun start() {
        if (busy) return
        val config = state.repo.settings.syncConfig
        if (config.serverUrl.isBlank()) {
            error = "请先在云同步设置中配置服务器"
            return
        }
        if (!state.repo.syncCryptoConfigured || !state.repo.syncCryptoUnlocked) {
            error = "同步密码未解锁，请先在云同步设置中解锁"
            return
        }
        busy = true
        cancelling = false
        error = null
        stage = "准备同步"
        job = scope.launch {
            try {
                val message = withContext(Dispatchers.Default) {
                    CloudSyncService(state.repo).sync(config) { text -> stage = text }
                }
                state.showToast(message)
                onSuccess(message)
            } catch (_: CancellationException) {
                error = null
                state.showToast("已取消同步")
            } catch (e: Throwable) {
                val message = syncErrorMessage(e.message ?: "同步失败")
                error = message
                state.showToast(message)
            } finally {
                busy = false
                cancelling = false
                stage = ""
                job = null
            }
        }
    }

    fun cancel() {
        if (!busy || cancelling) return
        cancelling = true
        stage = "取消中…"
        job?.cancel()
    }

    fun dispose() {
        if (busy) job?.cancel()
    }
}

private fun syncStatusLabel(
    config: SyncConfig,
    configuredCrypto: Boolean,
    unlocked: Boolean,
): String = when {
    config.serverUrl.isBlank() || !configuredCrypto -> "未配置"
    !unlocked -> "已锁定"
    config.lastError != null -> "同步失败"
    config.lastSyncAt > 0L -> "已同步"
    else -> "待同步"
}

private fun nextSyncLabel(config: SyncConfig): String {
    if (!config.autoSyncEnabled || config.intervalMinutes <= 0 || config.lastSyncAt <= 0L) {
        return if (config.autoSyncEnabled) "等待首次同步" else "已关闭自动同步"
    }
    val next = config.lastSyncAt + config.intervalMinutes * 60_000L
    return formatReminderAt(next)
}

@Composable
private fun SyncInfoRow(
    label: String,
    value: String,
    destructive: Boolean = false,
) {
    val colors = OrbitTheme.colors
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
        Text(label, color = colors.secondaryText, fontSize = 13.sp, modifier = Modifier.width(88.dp))
        Text(
            value,
            color = if (destructive) colors.destructive else colors.bodyText,
            fontSize = 14.sp,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun SyncProgressBlock(runner: SyncRunner) {
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxWidth()) {
        LinearProgressIndicator(
            modifier = Modifier.fillMaxWidth(),
            height = 4.dp,
            colors = ProgressIndicatorDefaults.progressIndicatorColors(
                foregroundColor = colors.accent,
                backgroundColor = colors.divider,
            ),
        )
        Spacer(Modifier.height(6.dp))
        Text(
            runner.stage.ifBlank { "同步中…" },
            color = colors.secondaryText,
            fontSize = 12.sp,
        )
    }
}

/** 云同步信息面板（侧栏云图标）：状态/上次/下次/失败/阶段进度 + 立即同步/取消。 */
fun showSyncInfoSheet(
    overlay: OrbitOverlayState,
    state: OrbitAppState,
) {
    overlay.show {
        val colors = OrbitTheme.colors
        val scope = rememberCoroutineScope()
        val runner = remember(state.repo) {
            SyncRunner(state, scope, onSuccess = { overlay.dismiss() })
        }
        DisposableEffect(runner) {
            onDispose { runner.dispose() }
        }
        val config = state.repo.settings.syncConfig
        val ready = config.serverUrl.isNotBlank() && state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked
        OrbitSheet(
            title = "云同步",
            onDismiss = {
                if (runner.busy) runner.cancel() else overlay.dismiss()
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SyncInfoRow(
                    "状态",
                    if (runner.busy) "同步中…" else syncStatusLabel(config, state.repo.syncCryptoConfigured, state.repo.syncCryptoUnlocked),
                )
                if (runner.busy) SyncProgressBlock(runner)
                SyncInfoRow(
                    "上次同步",
                    if (config.lastSyncAt > 0L) formatReminderAt(config.lastSyncAt) else "从未同步",
                )
                SyncInfoRow("下次自动同步", nextSyncLabel(config))
                config.lastError?.takeIf { it.isNotBlank() }?.let {
                    SyncInfoRow("失败原因", shortSyncError(it), destructive = true)
                }
                runner.error?.let {
                    SyncInfoRow("失败原因", it, destructive = true)
                }
                if (!ready) {
                    Text(
                        if (config.serverUrl.isBlank()) "尚未配置云同步服务器" else "同步密码未解锁，请先到云同步设置中解锁",
                        color = colors.warning,
                        fontSize = 12.sp,
                    )
                }
                Spacer(Modifier.height(4.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OrbitTonalButton(
                        "云同步设置",
                        onClick = {
                            if (runner.busy) runner.cancel()
                            overlay.dismiss()
                            state.navigate(Screen.SyncSettings)
                        },
                        modifier = Modifier.weight(1f),
                    )
                    if (runner.busy) {
                        OrbitPrimaryButton(
                            if (runner.cancelling) "取消中…" else "取消同步",
                            onClick = { runner.cancel() },
                            modifier = Modifier.weight(1f),
                            enabled = !runner.cancelling,
                        )
                    } else {
                        OrbitPrimaryButton(
                            "立即同步",
                            onClick = { runner.start() },
                            modifier = Modifier.weight(1f),
                            enabled = ready,
                        )
                    }
                }
            }
        }
    }
}

/** 设置主页内联同步控件：阶段进度 + 取消（对齐 Flutter 设置页「立即同步/取消同步」）。 */
@Composable
fun SyncNowControl(
    state: OrbitAppState,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val runner = remember(state.repo) { SyncRunner(state, scope) }
    DisposableEffect(runner) {
        onDispose { runner.dispose() }
    }
    val config = state.repo.settings.syncConfig
    val ready = config.serverUrl.isNotBlank() && state.repo.syncCryptoConfigured && state.repo.syncCryptoUnlocked
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (runner.busy) {
            SyncProgressBlock(runner)
            OrbitTonalButton(
                if (runner.cancelling) "取消中…" else "取消同步",
                onClick = { runner.cancel() },
                modifier = Modifier.fillMaxWidth(),
                enabled = !runner.cancelling,
            )
        } else {
            OrbitPrimaryButton(
                "立即同步",
                onClick = { runner.start() },
                modifier = Modifier.fillMaxWidth(),
                enabled = ready,
            )
        }
        runner.error?.let {
            Text("同步失败：$it", color = colors.destructive, fontSize = 11.sp, fontWeight = FontWeight.Normal)
        }
        if (!ready && config.serverUrl.isNotBlank()) {
            Text("同步密码未解锁，请先到云同步设置中解锁", color = colors.warning, fontSize = 11.sp)
        }
    }
}
