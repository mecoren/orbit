package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.createOrbitStorage
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.core.platform.BadgePlatform
import cn.wait.orbit.cmp.core.platform.BiometricVault
import cn.wait.orbit.cmp.core.platform.DigestPlatform
import cn.wait.orbit.cmp.core.platform.createSyncPasswordVault
import cn.wait.orbit.cmp.core.platform.ReminderPlatform
import cn.wait.orbit.cmp.core.platform.ReminderSchedule
import cn.wait.orbit.cmp.navigation.AppShortcut
import cn.wait.orbit.cmp.navigation.NavIntent
import cn.wait.orbit.cmp.navigation.PendingShortcuts
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.ui.sheets.PendingImage
import cn.wait.orbit.cmp.ui.sheets.showQuickAdd
import cn.wait.orbit.cmp.navigation.PendingNavigation
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.OrbitToastHost
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.showCommandPalette
import cn.wait.orbit.cmp.ui.components.showShortcutHelp
import cn.wait.orbit.cmp.ui.shell.HomeShell
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import androidx.compose.runtime.LaunchedEffect
import kotlin.time.Clock
import top.yukonga.miuix.kmp.basic.Scaffold
import top.yukonga.miuix.kmp.basic.Text

/** 启动门控状态：磁盘读取与仓库反序列化在后台线程完成，主线程只负责首帧绘制。 */
private sealed interface BootState {
    data object Loading : BootState
    data class Locked(val raw: String?) : BootState
    data class Ready(val repo: OrbitRepository) : BootState
    data class Failed(val message: String) : BootState
}

/**
 * 应用根装配：加密门控 → Orbit token + Miuix 主题 → Overlay 宿主 → 主壳。
 *
 * 启动阶段整库读取/反序列化/种子构建全部在 `Dispatchers.Default` 完成（大库
 * 不阻塞首帧，避免主线程 IO 触发 ANR）；明文库直接进入主壳；加密库先展示
 * 解锁门（PBKDF2 600k 同样在后台线程派生）。UI 测试可注入 repository 绕过门控。
 */
@Composable
fun OrbitApp(repository: OrbitRepository? = null, storageOverride: cn.wait.orbit.cmp.data.OrbitStorage? = null) {
    if (repository != null) {
        OrbitRoot(repository)
        return
    }
    val storage = remember(storageOverride) { storageOverride ?: createOrbitStorage() }
    var boot by remember(storage) { mutableStateOf<BootState>(BootState.Loading) }
    var unlockedRepo by remember(storage) { mutableStateOf<OrbitRepository?>(null) }
    LaunchedEffect(storage) {
        boot = withContext(Dispatchers.Default) {
            // 启动门控只读一次原文：加密判断与仓库构造共用，避免整库重复读取。
            val raw = runCatching { storage.read() }.getOrNull()
            if (OrbitRepository.isEncrypted(raw)) {
                BootState.Locked(raw)
            } else {
                runCatching {
                    OrbitRepository(
                        storage,
                        initialRaw = raw,
                        asyncPersist = true,
                        syncPasswordVault = createSyncPasswordVault(),
                    )
                }
                    .fold({ BootState.Ready(it) }, { BootState.Failed(it.message ?: "数据加载失败") })
            }
        }
    }
    val active = unlockedRepo ?: (boot as? BootState.Ready)?.repo
    if (active != null) {
        OrbitRoot(active)
        return
    }
    OrbitTheme(darkTheme = isSystemInDarkTheme()) {
        when (val state = boot) {
            BootState.Loading -> Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(OrbitTheme.colors.background),
            )
            is BootState.Locked -> LockedGate(storage, state.raw) { unlockedRepo = it }
            is BootState.Failed -> Box(
                modifier = Modifier.fillMaxSize().background(OrbitTheme.colors.background),
                contentAlignment = Alignment.Center,
            ) {
                Text(state.message, color = OrbitTheme.colors.secondaryText, fontSize = 14.sp)
            }
            is BootState.Ready -> Unit
        }
    }
}

@Composable
private fun LockedGate(
    storage: cn.wait.orbit.cmp.data.OrbitStorage,
    raw: String?,
    onUnlocked: (OrbitRepository) -> Unit,
) {
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val bioEnabled = remember { BiometricVault.isEnabled() }
    val submit: (String) -> Unit = { password ->
        if (password.isNotBlank() && !busy) {
            busy = true
            error = null
            scope.launch {
                val result = withContext(Dispatchers.Default) {
                    runCatching {
                        OrbitRepository(
                            storage,
                            password,
                            initialRaw = raw,
                            asyncPersist = true,
                            syncPasswordVault = createSyncPasswordVault(),
                        )
                    }
                }
                busy = false
                result.onSuccess(onUnlocked)
                    .onFailure {
                        error = if (it is cn.wait.orbit.cmp.data.WrongPasswordException) {
                            "主密码错误，请重试"
                        } else {
                            it.message ?: "解锁失败"
                        }
                    }
            }
        }
    }
    UnlockGate(
        busy = busy,
        error = error,
        biometricEnabled = bioEnabled,
        onSubmit = submit,
        onBiometric = {
            BiometricVault.authenticate { ok ->
                if (ok) {
                    val stored = BiometricVault.password()
                    if (stored != null) submit(stored) else error = "指纹密钥已失效，请用主密码"
                }
            }
        },
    )
}

@Composable
private fun OrbitRoot(repo: OrbitRepository) {
    val state = remember { OrbitAppState(repo) }
    val overlay = remember { OrbitOverlayState() }
    val settings = repo.settings
    // 启动加载异常（主文件损坏/备份恢复）只在首帧提示一次，避免每帧重弹。
    LaunchedEffect(state) {
        repo.loadError?.let { state.showToast(it) }
    }
    val dark = when (settings.themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }

    OrbitTheme(
        darkTheme = dark,
        accent = hexColor(settings.accentHex),
        oledBlack = settings.oledBlack,
        highContrast = settings.highContrast,
    ) {
        val systemHaptics = androidx.compose.ui.platform.LocalHapticFeedback.current
        val gatedHaptics =
            remember(systemHaptics, settings.hapticFeedback) {
                cn.wait.orbit.cmp.data.gateHapticFeedback(systemHaptics, settings.hapticFeedback)
            }
        CompositionLocalProvider(
            LocalOverlay provides overlay,
            cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion provides settings.reduceMotion,
            androidx.compose.ui.platform.LocalHapticFeedback provides gatedHaptics,
        ) {
            val density = LocalDensity.current
            CompositionLocalProvider(
                LocalDensity provides Density(
                    density = density.density,
                    fontScale = density.fontScale * settings.fontScale,
                ),
            ) {
                // Miuix Scaffold 提供 OverlayBottomSheet/OverlayDialog 的弹层宿主
                // （LocalDialogStates）；零 content 内边距 + 透明容器，不影响既有布局。
                Scaffold(
                    modifier = Modifier.fillMaxSize(),
                    containerColor = Color.Transparent,
                    contentWindowInsets = WindowInsets(0, 0, 0, 0),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(OrbitTheme.colors.background),
                    ) {
                        HomeShell(state)
                        OrbitOverlayHost(overlay)
                        OrbitToastHost(state.toast, state::dismissToast)
                    }
                }
            }
        }
    }

    // 通知点击 / 通知动作：StateFlow 持续收集，冷启动与热进程一致生效。
    val navIntent by PendingNavigation.intents.collectAsState()
    // 桌面键盘快捷键（Ctrl+N 新建 / Ctrl+F 搜索 / Ctrl+, 设置 / Esc 返回）：
    // 与通知意图同构，桌面壳写入、根装配消费；Esc 先关弹层再退栈。
    val shortcut by PendingShortcuts.events.collectAsState()
    LaunchedEffect(shortcut) {
        val current = shortcut ?: return@LaunchedEffect
        when (current) {
            AppShortcut.BACK -> when {
                state.moreMenuExpanded -> state.moreMenuExpanded = false
                overlay.content != null -> overlay.dismiss()
                state.canGoBack || state.hasModuleHistory -> state.back()
            }
            // 第六十一轮/第六十二轮：弹层或「更多」菜单打开时全局快捷键让位
            // （只保留 Esc 逐层关闭），避免在现有菜单上再叠一层或切走底层模块。
            else -> if (overlay.content == null && !state.moreMenuExpanded) {
                when (current) {
                    AppShortcut.NEW_TASK -> showQuickAdd(state, overlay)
                    AppShortcut.SEARCH -> state.selectModule(NavModule.SEARCH)
                    AppShortcut.PALETTE -> showCommandPalette(state, overlay)
                    AppShortcut.SETTINGS -> state.selectModule(NavModule.SETTINGS)
                    AppShortcut.TODAY -> state.selectModule(NavModule.TODAY)
                    AppShortcut.UNDO -> state.undo()
                    AppShortcut.REDO -> state.redo()
                    AppShortcut.SHORTCUT_HELP -> showShortcutHelp(overlay)
                    else -> Unit
                }
            }
        }
        PendingShortcuts.consume()
    }
    // 桌面小组件：数据面随每次 mutation 刷新；勾选队列在每次回前台时落库。
    val widgetResumption by cn.wait.orbit.cmp.core.platform.WidgetEvents.resumptions.collectAsState()
    // 通知动作队列：锁屏/杀进程期间点「完成/推迟」先入持久队列，回前台/解锁后落库。
    val reminderActionResumption by cn.wait.orbit.cmp.core.platform.ReminderActionEvents.resumptions.collectAsState()
    // 节假日自动更新（对齐 Flutter core startHolidayScheduler）：开启时启动检查一次，
    // 缺失年份或距上次成功更新 ≥ 30 天则后台拉取；离线/失败静默（日历仍用内置快照）。
    LaunchedEffect(state) {
        val s = repo.settings
        if (!s.holidayAutoEnabled) return@LaunchedEffect
        val today = cn.wait.orbit.cmp.core.time.todayLocal()
        val scopeYears = cn.wait.orbit.cmp.data.holidayUpdateScopeYears(today.year, today.month.number)
        val missing = scopeYears.filter { it !in repo.holidayYears() }
        val now = Clock.System.now().toEpochMilliseconds()
        val stale = s.holidayLastUpdateMs <= 0L || now - s.holidayLastUpdateMs > 30L * 24 * 3600 * 1000
        if (missing.isEmpty() && !stale) return@LaunchedEffect
        withContext(Dispatchers.Default) {
            runCatching {
                val service = cn.wait.orbit.cmp.data.HolidayService()
                val years = if (stale) scopeYears else missing
                years.forEach { year -> repo.saveHolidays(service.fetchYear(year)) }
                repo.updateSettings {
                    it.copy(holidayLastUpdateMs = Clock.System.now().toEpochMilliseconds())
                }
            }
        }
    }
    // 仅任务数据变化时刷新小组件（主题/同步历史等 settings 写入不重扫全表）；
    // 快照构建与编码放后台线程，主线程只收结果。
    LaunchedEffect(state.repo.tasksRevision) {
        val today = cn.wait.orbit.cmp.core.time.todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val snapshot =
            withContext(Dispatchers.Default) {
                repo.insights(today).widgetSnapshot.copy(updatedAt = now)
            }
        cn.wait.orbit.cmp.core.platform.WidgetPlatform.refresh(snapshot)
    }
    LaunchedEffect(widgetResumption) {
        cn.wait.orbit.cmp.core.platform.WidgetPlatform.consumeToggles().forEach { toggle ->
            repo.toggleDone(toggle.taskId)
        }
    }
    LaunchedEffect(reminderActionResumption) {
        val pending = cn.wait.orbit.cmp.core.platform.ReminderPlatform.consumePendingActions()
        if (pending.isNotEmpty()) {
            val results = cn.wait.orbit.cmp.data.ReminderActionProcessor.applyAll(repo, pending)
            results.lastOrNull()?.let { state.showToast(it) }
        }
    }
    LaunchedEffect(navIntent) {
        when (val intent = navIntent) {
            is NavIntent.OpenTask -> state.openTask(intent.taskId)
            is NavIntent.ReminderAction -> {
                val applied = cn.wait.orbit.cmp.data.ReminderActionProcessor.apply(
                    repo,
                    cn.wait.orbit.cmp.core.platform.PendingReminderAction(
                        taskId = intent.taskId,
                        reminderId = intent.reminderId ?: 0L,
                        action = intent.action,
                        atMillis = Clock.System.now().toEpochMilliseconds(),
                    ),
                )
                if (applied != null) state.showToast(applied)
            }
            is NavIntent.Shortcut -> when (intent.action) {
                "new_task" -> showQuickAdd(state, overlay)
                "search" -> state.selectModule(NavModule.SEARCH)
                else -> state.selectModule(NavModule.TODAY)
            }
            is NavIntent.ShareText -> {
                val before = repo.data
                if (cn.wait.orbit.cmp.data.ShareIntake.createTaskFromText(repo, intent.text) != null) {
                    state.recordUndoable("已从分享创建任务", before)
                } else {
                    state.showToast("分享创建任务失败")
                }
            }
            is NavIntent.ShareImage -> showQuickAdd(
                state,
                overlay,
                initialTitle = intent.text.orEmpty(),
                initialImage = PendingImage(intent.fileName, intent.mimeType, intent.base64, 0),
            )
            null -> Unit
        }
        if (navIntent != null) PendingNavigation.consume()
    }

    // 摘要正文是排程快照：设置变化或任务数据变化都重排一次（对齐 Flutter 的
    // 2s 防抖重排口径；AlarmManager 重排开销可忽略）。
    LaunchedEffect(settings.digestEnabled, settings.digestHour, settings.digestMinute, state.repo.tasksRevision) {
        val body =
            if (settings.digestEnabled) {
                withContext(Dispatchers.Default) {
                    state.repo.homeSummary(todayLocal().epochDay()).digestBody
                }
            } else {
                ""
            }
        DigestPlatform.schedule(
            settings.digestEnabled,
            settings.digestHour,
            settings.digestMinute,
            body,
        )
    }

    // 启动器角标：今天截止或已逾期的未完成数（排除归档项目；桌面/iOS 空实现）。
    LaunchedEffect(state.repo.tasksRevision, state.repo.projectsRevision) {
        val count =
            withContext(Dispatchers.Default) {
                state.repo.homeSummary().todayActionCount
            }
        BadgePlatform.setCount(count)
    }

    LaunchedEffect(state) {
        // 应用被杀期间由 AlarmManager 触发的提醒：先导入本地轨迹再排后续闹钟。
        ReminderPlatform.consumeFiredLogs().forEach {
            repo.logNotification("reminder_due", it.taskId, it.title, it.atMillis)
        }
        val now = Clock.System.now().toEpochMilliseconds()
        if (repo.settings.notificationEnabled) {
            // 应用被杀期间由系统闹钟触发过的提醒：持续档推进到下一次、单次档标记已通知。
            // 不先清掉过期态的话，下面的「只排未来」重排会把它永久卡在已过期未通知。
            // 第四十六轮：到期/未来提醒均走 REMINDER 倒排候选，不再两次全表扫描。
            // 仅限有系统通知通道的平台静默清账；桌面无后台闹钟（showsSystemNotifications=false），
            // 其到期提醒须走下方前台送达路径（弹窗/轻提示 + 通知历史），不得静默吞掉。
            if (ReminderPlatform.showsSystemNotifications) {
                repo.dueReminders(now).forEach { (task, reminder) ->
                    repo.markReminderNotified(task.id, reminder.id, now)
                }
            }
            ReminderPlatform.rescheduleAll(
                repo.pendingReminders(now).map { (task, reminder) ->
                    ReminderSchedule(
                        reminderId = reminder.id,
                        taskId = task.id,
                        atMillis = reminder.remindAt,
                        title = task.title,
                        body = if (reminder.isConstant) "持续提醒" else "提醒时间到",
                        intervalMs = if (reminder.isConstant) reminder.intervalMs ?: 0L else 0L,
                    )
                },
            )
        } else {
            ReminderPlatform.cancelAll()
        }
        if (!ReminderPlatform.showsSystemNotifications) {
            suspend fun deliverDue(currentNow: Long) {
                val due = repo.dueReminders(currentNow)
                due.forEach { (task, reminder) ->
                    if (repo.settings.notificationEnabled) {
                        ReminderPlatform.notifyNow("提醒：${task.title}", "提醒时间到")
                        state.showToast("提醒：${task.title}")
                    }
                    repo.logNotification("reminder_due", task.id, task.title, currentNow)
                    repo.markReminderNotified(task.id, reminder.id, currentNow)
                }
            }
            // 启动立即补送应用关闭期间到期的提醒（首次前台送达），随后每 30s 轮询。
            deliverDue(now)
            while (true) {
                delay(30_000)
                deliverDue(Clock.System.now().toEpochMilliseconds())
            }
        }
    }

    // 页面栈返回优先由 NavDisplay 的原生预测返回/侧滑返回处理（含动画进度）；
    // 根装配仅在弹层、宽屏主从分栏（无 NavDisplay）或模块历史需要在系统返回上兜底时注册。
    val pageBackOwnedByNav = state.canGoBack && !state.wideSplitActive
    PlatformBackHandler(
        enabled = overlay.content != null || state.moreMenuExpanded ||
            (!pageBackOwnedByNav && (state.canGoBack || state.hasModuleHistory)),
    ) {
        when {
            state.moreMenuExpanded -> state.moreMenuExpanded = false
            overlay.content != null -> overlay.dismiss()
            state.canGoBack || state.hasModuleHistory -> state.back()
        }
    }

    // 自动备份：进程内 60s tick（应用被杀不执行，下次打开补做）；云端目标异步上传。
    LaunchedEffect(state) {
        val fullBackup = cn.wait.orbit.cmp.data.FullBackupService(repo)
        while (true) {
            delay(60_000)
            val outcome =
                withContext(Dispatchers.Default) {
                    runCatching { cn.wait.orbit.cmp.data.AutoBackupService.tick(repo) }.getOrNull()
                } ?: continue
            outcome.message?.let { state.showToast(it) }
            val payload = outcome.cloudPayload ?: continue
            val config = repo.settings.syncConfig
            if (config.serverUrl.isBlank()) {
                state.showToast("云端备份跳过：尚未配置云同步")
                continue
            }
            runCatching { withContext(Dispatchers.Default) { fullBackup.uploadCloud(config, payload) } }
                .onSuccess { state.showToast(it) }
                .onFailure { state.showToast("云端备份失败：${it.message}") }
        }
    }

    // 回收站 TTL 自动清理（对齐 Flutter startTrashScheduler：启动首轮补清 + 每日一次）。
    LaunchedEffect(state) {
        while (true) {
            withContext(Dispatchers.Default) { runCatching { repo.purgeExpired() } }
            delay(24L * 60 * 60 * 1000)
        }
    }

    // 通知关闭时仍记到期历史（Android 不排系统闹钟，靠前台 30s 轮询补轨迹；对齐
    // 「关闭后仅记历史，不弹窗」语义）。
    LaunchedEffect(state.repo.settings.notificationEnabled) {
        if (!ReminderPlatform.showsSystemNotifications || state.repo.settings.notificationEnabled) {
            return@LaunchedEffect
        }
        while (true) {
            delay(30_000)
            val now = Clock.System.now().toEpochMilliseconds()
            repo.dueReminders(now).forEach { (task, reminder) ->
                repo.logNotification("reminder_due", task.id, task.title, now)
                repo.markReminderNotified(task.id, reminder.id, now)
            }
        }
    }

    // 云同步调度：5s tick。定时同步按配置间隔；「修改后立即同步」只看业务写序号
    // （设置/同步历史/主题写入不自增，避免 pull→push 回环）。进/退前台强制同步走
    // SyncLifecycleEvents。推送期间的新业务写入通过「只消费推送前序号」在下一轮补推。
    LaunchedEffect(state) {
        val service = cn.wait.orbit.cmp.data.CloudSyncService(repo)
        var lastWrite = repo.businessWriteSeq

        suspend fun syncOnce(mode: String): String? {
            val config = repo.settings.syncConfig
            if (config.serverUrl.isBlank() || !repo.syncCryptoConfigured || !repo.syncCryptoUnlocked) return null
            val before = repo.businessWriteSeq
            return try {
                // CloudSyncService 自带进程级串行闸，自动调度与手动同步不会并发读写云端。
                withContext(Dispatchers.Default) {
                    if (mode == "push") service.pushOnly(config) else service.sync(config)
                }
            } finally {
                // 同步自身写配置/历史不自增 businessWriteSeq；若推送期间用户又写入，
                // businessWriteSeq > before 保持 lastWrite 落后，下轮自动补推。
                lastWrite = before
            }
        }

        launch {
            cn.wait.orbit.cmp.core.platform.SyncLifecycleEvents.forces.collect {
                runCatching { syncOnce("force") }
            }
        }
        while (true) {
            delay(5_000)
            val config = repo.settings.syncConfig
            val ready = config.serverUrl.isNotBlank() &&
                repo.syncCryptoConfigured && repo.syncCryptoUnlocked
            if (!ready) {
                lastWrite = repo.businessWriteSeq
                continue
            }
            val wrote = repo.businessWriteSeq != lastWrite
            val now = Clock.System.now().toEpochMilliseconds()
            val intervalDue = config.autoSyncEnabled &&
                (config.lastSyncAt <= 0L || now - config.lastSyncAt >= config.effectiveIntervalMinutes * 60_000L)
            val pushOnChange = config.autoSyncEnabled && config.syncOnChange && wrote
            if (!pushOnChange && !intervalDue) continue
            try {
                val message = syncOnce(if (pushOnChange) "push" else "sync")
                if (message != null) state.showToast(message)
            } catch (e: Throwable) {
                state.showToast(e.message ?: "自动同步失败")
            }
        }
    }
}

@Composable
private fun UnlockGate(
    busy: Boolean,
    error: String?,
    biometricEnabled: Boolean,
    onSubmit: (String) -> Unit,
    onBiometric: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var password by remember { mutableStateOf("") }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(colors.background)
            .padding(horizontal = 32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .size(72.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(colors.accent),
            contentAlignment = Alignment.Center,
        ) {
            Text("循", color = colors.surface, fontSize = 32.sp, fontWeight = FontWeight.Bold)
        }
        Spacer(Modifier.height(20.dp))
        Text("循迹已加密", color = colors.titleText, fontSize = 22.sp, fontWeight = FontWeight.SemiBold)
        Spacer(Modifier.height(6.dp))
        Text("输入主密码解锁本机数据（AES-256-GCM）", color = colors.secondaryText, fontSize = 12.sp)
        Spacer(Modifier.height(20.dp))
        OrbitTextField(
            value = password,
            onValueChange = { password = it },
            placeholder = "主密码",
            password = true,
        )
        if (error != null) {
            Spacer(Modifier.height(8.dp))
            Text(error, color = colors.destructive, fontSize = 12.sp)
        }
        Spacer(Modifier.height(16.dp))
        OrbitPrimaryButton(
            if (busy) "解锁中…" else "解锁",
            onClick = { onSubmit(password) },
            modifier = Modifier.fillMaxWidth(),
            enabled = !busy && password.isNotBlank(),
        )
        if (biometricEnabled) {
            Spacer(Modifier.height(10.dp))
            OrbitTonalButton(
                "指纹解锁",
                onClick = onBiometric,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
