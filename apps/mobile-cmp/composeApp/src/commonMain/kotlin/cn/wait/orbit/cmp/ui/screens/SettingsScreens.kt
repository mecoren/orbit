package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.toLocalDateTime
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.HolidayService
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.BottomBarStyle
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.data.model.resolveBottomBarStyle
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.SettingsSearch
import cn.wait.orbit.cmp.navigation.SettingsSearchEntry
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.orbitVerticalScrollBar
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitColorSwatches
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSettingsActions
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDesc
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsNote
import cn.wait.orbit.cmp.ui.components.OrbitSettingsRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsSwitchRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitSwitch
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.SyncNowControl
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showColorPickerSheet
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.NumberPicker
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.time.Instant

/** 设置总页（对齐 Flutter `settings_screen.dart` 版式与分组顺序）。 */
@Composable
fun SettingsScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val settings = state.repo.settings
    var bioTick by remember { mutableStateOf(0) }
    val syncConfig = settings.syncConfig
    val trashCount = state.repo.trashTasks.size
    val today = todayLocal()
    val supportsSystemAlerts = cn.wait.orbit.cmp.core.platform.ReminderPlatform.showsSystemNotifications
    var settingsSearch by remember { mutableStateOf("") }
    val settingsListState = rememberLazyListState()
    cn.wait.orbit.cmp.ui.components.OrbitTopBarScrollEffect { settingsListState.animateScrollToItem(0) }

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "设置",
        )
        },
    ) {
        val settingsContentPadding = PaddingValues(
            top = 56.dp + 8.dp,
            bottom = orbitBottomNavClearance(extra = 32.dp),
        )
        LazyColumn(
            state = settingsListState,
            modifier = Modifier.fillMaxSize().orbitVerticalScrollBar(settingsListState, settingsContentPadding),
            contentPadding = settingsContentPadding,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // 设置搜索（第四十二轮，参考 c001apk SettingsSearchIndex）：标题/关键词命中的入口直达对应子页。
            item(key = "settings-search") {
                val trailing: (@Composable () -> Unit)? =
                    if (settingsSearch.isNotEmpty()) {
                        {
                            Box(
                                modifier =
                                    Modifier
                                        .size(28.dp)
                                        .clip(CircleShape)
                                        .orbitClickable(onClick = { settingsSearch = "" })
                                        .semantics { contentDescription = "清除设置搜索" },
                                contentAlignment = Alignment.Center,
                            ) {
                                OrbitIcon(OrbitIconName.x, colors.secondaryText, size = 16.dp)
                            }
                        }
                    } else {
                        null
                    }
                OrbitTextField(
                    value = settingsSearch,
                    onValueChange = { settingsSearch = it },
                    placeholder = "搜索设置项（同步、纯黑、备份…）",
                    leading = { OrbitIcon(OrbitIconName.search, colors.secondaryText, size = 18.dp) },
                    trailing = trailing,
                )
            }
            if (settingsSearch.isNotBlank()) {
                item(key = "settings-search-results") {
                    SettingsSearchResultCard(settingsSearch) { entry ->
                        settingsSearch = ""
                        state.navigate(entry.screen)
                    }
                }
            }
            // 一、同步卡
            item(key = "sync-group") {
                Column {
                    OrbitSettingsTitle("同步")
                    OrbitSettingsCard {
                        OrbitSettingsRow(
                            title = syncEngineSummary(syncConfig),
                            summary = if (syncConfig.lastSyncAt <= 0L) {
                                if (syncConfig.serverUrl.isBlank()) "从未同步 · 请在设置里完成配置" else "从未同步"
                            } else {
                                "上次同步：${formatSyncTime(syncConfig.lastSyncAt)}"
                            },
                            onClick = null,
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow("云同步设置", onClick = { state.navigate(Screen.SyncSettings) })
                        OrbitSettingsDivider()
                        val conflicts = state.repo.countConflicts("unresolved")
                        OrbitSettingsRow(
                            title = "冲突记录",
                            onClick = { state.navigate(Screen.SyncConflicts) },
                            trailing = if (conflicts > 0) {
                                {
                                    Text(
                                        "待处理 $conflicts",
                                        color = colors.warning,
                                        fontSize = 11.sp,
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(colors.warning.copy(alpha = 0.18f))
                                            .padding(horizontal = 6.dp, vertical = 1.dp),
                                    )
                                }
                            } else {
                                null
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsActions {
                            SyncNowControl(state, Modifier.fillMaxWidth())
                        }
                    }
                }
            }
            // 二、回收站卡
            item(key = "trash-group") {
                Column {
                    OrbitSettingsTitle("回收站")
                    OrbitSettingsCard {
                        OrbitSettingsDesc("删除的任务进入回收站，超过保留时间后自动清除。保留时间为本机设置，不随云同步。")
                        OrbitSettingsDivider()
                        val retention = settings.trashRetentionDays
                        val retentionOptions = trashRetentionOptions(retention)
                        OrbitGlassDropdownPreference(
                            title = "保留时间",
                            items = retentionOptions.map { trashRetentionLabel(it) },
                            selectedIndex = retentionOptions.indexOf(retention).coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                retentionOptions.getOrNull(index)?.let { days ->
                                    state.repo.updateSettings { it.copy(trashRetentionDays = days) }
                                }
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow("查看回收站", onClick = { state.selectModule(NavModule.TRASH) }, value = if (trashCount > 0) "$trashCount 项" else null)
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            title = "立即清理过期",
                            summary = if (retention <= 0) "当前为永久保留，无需清理" else null,
                            onClick = {
                                if (retention <= 0) {
                                    state.showToast("当前为永久保留，无需清理")
                                } else {
                                    // 对齐 Flutter：批量物理删除走两段式确认，每段 3 秒时停。
                                    showConfirm(
                                        overlay,
                                        "清理过期任务",
                                        "立即执行一次保留期清理（等价于后台守护每 60 秒的一轮）。" +
                                            "只物理删除已超过 $retention 天保留期的任务。" +
                                            "确认后还需再确认一次才会真正执行。",
                                        "继续",
                                        true,
                                        holdSeconds = 3,
                                    ) {
                                        showConfirm(
                                            overlay,
                                            "再次确认：清理过期任务",
                                            "确认后将物理删除已超过 $retention 天保留期的任务，该操作不可撤销。",
                                            "立即清理",
                                            true,
                                            holdSeconds = 3,
                                        ) {
                                            val count = state.repo.purgeExpired()
                                            state.showToast(if (count > 0) "已清理 $count 项过期任务" else "没有过期任务")
                                        }
                                    }
                                }
                            },
                        )
                    }
                }
            }
            // 三、每日摘要提醒卡（桌面无系统通知能力，隐藏）
            if (supportsSystemAlerts) {
                item(key = "digest-group") {
                    Column {
                        OrbitSettingsTitle("每日摘要提醒")
                        OrbitSettingsCard {
                            OrbitSettingsDesc("每天固定时刻一条汇总通知，回顾今天的待办与逾期；应用不在前台也会准时提醒。")
                            OrbitSettingsDivider()
                            OrbitSettingsSwitchRow(
                                title = "开启摘要提醒",
                                checked = settings.digestEnabled,
                                onCheckedChange = { enabled ->
                                    state.repo.updateSettings { it.copy(digestEnabled = enabled) }
                                    state.showToast(if (enabled) "已开启每日摘要" else "已关闭每日摘要")
                                },
                            )
                            OrbitSettingsDivider()
                            OrbitSettingsRow(
                                title = "提醒时刻",
                                value = "${two(settings.digestHour)}:${two(settings.digestMinute)}",
                                enabled = settings.digestEnabled,
                                onClick = if (settings.digestEnabled) ({ showDigestEditor(state, overlay) }) else null,
                            )
                            OrbitSettingsNote("当前口径：${state.repo.digestBody(today.epochDay())}")
                            OrbitSettingsNote("提醒时刻为本机设置，不随云同步；同一天只提醒一次。", faint = true)
                        }
                    }
                }
            }
            // 四、持续提醒默认间隔卡
            item(key = "constant-group") {
                Column {
                    OrbitSettingsTitle("持续提醒")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "新建提醒开启「持续提醒」时的初始间隔，到期未完成则按此节奏再提醒，直到完成。" +
                                "本机设置，不随云同步；已有提醒的间隔在详情页单独调整。",
                        )
                        OrbitSettingsDivider()
                        val intervalMs = cn.wait.orbit.cmp.data.ConstantInterval.normalize(settings.reminderIntervalMs)
                        val currentMinutes = (intervalMs / 60_000L).toInt()
                        val options = (
                            cn.wait.orbit.cmp.data.ConstantInterval.PRESET_MINUTES +
                                if (currentMinutes !in cn.wait.orbit.cmp.data.ConstantInterval.PRESET_MINUTES) {
                                    listOf(currentMinutes)
                                } else {
                                    emptyList()
                                }
                            ).distinct().sorted()
                        OrbitGlassDropdownPreference(
                            title = "默认提醒间隔",
                            items = options.map { cn.wait.orbit.cmp.data.ConstantInterval.label(it * 60_000L) },
                            selectedIndex = options.indexOf(currentMinutes).coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                options.getOrNull(index)?.let { minutes ->
                                    state.repo.updateSettings {
                                        it.copy(reminderIntervalMs = minutes * 60_000L)
                                    }
                                }
                            },
                        )
                    }
                }
            }
            // 五、安全卡
            item(key = "security-group") {
                Column {
                    OrbitSettingsTitle("安全")
                    OrbitSettingsCard {
                        val encrypted = state.repo.encrypted
                        OrbitSettingsRow(
                            title = if (encrypted) "数据库已加密（本机）" else "数据库为明文",
                            summary = if (encrypted) {
                                "每次启动需输入主密码解锁；主密码只保护本机文件，云端数据由同步密码端到端加密。"
                            } else {
                                "本机文件未加密，任何能访问设备的进程都能直接读取待办数据。"
                            },
                            icon = if (encrypted) OrbitIconName.lock else OrbitIconName.lockOpen,
                            iconTint = if (encrypted) colors.success else colors.secondaryText,
                            value = if (encrypted) "已开启" else "开启",
                            onClick = {
                                showMasterPasswordSheet(
                                    state,
                                    overlay,
                                    if (encrypted) PasswordMode.CHANGE else PasswordMode.ENABLE,
                                )
                            },
                        )
                        if (encrypted) {
                            OrbitSettingsDivider()
                            OrbitSettingsRow(
                                title = "修改主密码",
                                onClick = { showMasterPasswordSheet(state, overlay, PasswordMode.CHANGE) },
                            )
                            OrbitSettingsDivider()
                            OrbitSettingsRow(
                                title = "清除主密码…",
                                titleColor = colors.destructive,
                                onClick = { showMasterPasswordSheet(state, overlay, PasswordMode.DISABLE) },
                            )
                        }
                        val bioAvailable = cn.wait.orbit.cmp.core.platform.BiometricVault.hardwareAvailable
                        if (bioAvailable) {
                            val bioOn = remember(bioTick) {
                                cn.wait.orbit.cmp.core.platform.BiometricVault.isEnabled()
                            }
                            OrbitSettingsDivider()
                            OrbitSettingsSwitchRow(
                                title = "指纹解锁",
                                summary = if (bioOn) {
                                    "开启后可在解锁页用指纹代替主密码（密钥链存于系统安全存储，不离开本机）。"
                                } else if (encrypted) {
                                    "用指纹代替主密码解锁加密库；密钥链存于系统安全存储，不参与云同步。"
                                } else {
                                    "明文库无需解锁，指纹解锁不可用；开启加密后即可启用。"
                                },
                                checked = bioOn,
                                enabled = encrypted,
                                onCheckedChange = { want ->
                                    if (!want) {
                                        showConfirm(overlay, "关闭指纹解锁", "关闭后启动时只能输入主密码。", "关闭", true) {
                                            cn.wait.orbit.cmp.core.platform.BiometricVault.disable()
                                            bioTick += 1
                                            state.showToast("已关闭指纹解锁")
                                        }
                                    } else {
                                        showTextInputSheet(overlay, "开启指纹解锁", "", "主密码", password = true) { password ->
                                            if (!state.repo.verifyPassword(password)) {
                                                state.showToast("主密码错误")
                                            } else if (cn.wait.orbit.cmp.core.platform.BiometricVault.enable(password)) {
                                                bioTick += 1
                                                state.showToast("已开启指纹解锁")
                                            } else {
                                                state.showToast("此设备不支持指纹")
                                            }
                                        }
                                    }
                                },
                            )
                        } else {
                            OrbitSettingsNote("本机未检测到指纹硬件，无法开启指纹解锁。", faint = true)
                        }
                    }
                }
            }
            // 六、组织卡
            item(key = "org-group") {
                Column {
                    OrbitSettingsTitle("组织")
                    OrbitSettingsCard {
                        OrbitSettingsDesc("标签用于跨项目归类任务；模板用于一键生成常用任务；编辑操作决定任务列表页底部快速添加面板显示哪些按钮。")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("标签管理", onClick = { state.navigate(Screen.Labels) }, value = "${state.repo.labels.size}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("任务模板", onClick = { state.navigate(Screen.Templates) }, value = "${state.repo.templates.size}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow("编辑操作", onClick = { state.navigate(Screen.QuickActions) })
                        OrbitSettingsDivider()
                        OrbitSettingsRow("外观设置", onClick = { state.navigate(Screen.Appearance) })
                        OrbitSettingsDivider()
                        OrbitSettingsRow("功能模块", onClick = { state.navigate(Screen.NavModules) })
                        OrbitSettingsDivider()
                        OrbitSettingsRow("通知历史", onClick = { state.navigate(Screen.NotificationHistory) })
                        OrbitSettingsDivider()
                        OrbitSettingsRow("存储清理", onClick = { state.navigate(Screen.StorageCleanup) })
                        OrbitSettingsDivider()
                        OrbitSettingsRow("诊断", onClick = { state.navigate(Screen.Diagnostics) })
                        if (cn.wait.orbit.cmp.core.platform.isDebugBuild()) {
                            OrbitSettingsDivider()
                            OrbitSettingsRow("测试数据", onClick = { state.navigate(Screen.TestData) })
                        }
                    }
                }
            }
            // 七、日历与节假日卡
            item(key = "calendar-group") {
                Column {
                    OrbitSettingsTitle("日历与节假日")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "日历里的放假/调休数据每月联网更新一次，跨月后下次启动即补更；" +
                                "也可在日历页手动更新，或在缓存页按年份补写历史数据。",
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "自动更新",
                            summary = if (settings.holidayAutoEnabled) {
                                "每月自动联网更新一次；关闭后仅保留手动更新与按年补写。"
                            } else {
                                "自动更新已关闭：需要时请在日历页手动更新，或在缓存页按年补写。"
                            },
                            checked = settings.holidayAutoEnabled,
                            onCheckedChange = { value ->
                                state.repo.updateSettings { it.copy(holidayAutoEnabled = value) }
                                state.showToast(if (value) "已开启节假日自动更新" else "已关闭节假日自动更新")
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow(
                            title = "节假日数据缓存",
                            onClick = { state.navigate(Screen.HolidayCache) },
                        )
                    }
                }
            }
            // 八、数据安全卡
            item(key = "data-safety-group") {
                Column {
                    OrbitSettingsTitle("数据安全")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "加密的全量备份可导出到本机或云端，换机/误删时可完整恢复；" +
                                "与明文导出不同，备份包只有同一同步密码才能打开。",
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsRow("备份与恢复", onClick = { state.navigate(Screen.Backup) })
                    }
                }
            }
            // 九、桌面小组件卡（Android 专属：磁贴/RemoteViews 文案与入口只在 Android 生效）
            if (supportsSystemAlerts && cn.wait.orbit.cmp.core.platform.platformDisplayName().startsWith("Android")) {
                item(key = "widget-group") {
                    Column {
                        OrbitSettingsTitle("桌面小组件")
                        OrbitSettingsCard {
                            OrbitSettingsDesc(
                                "在桌面添加「循迹」小组件，不进应用即可勾掉今天截止或逾期的任务；" +
                                    "勾选与完成语义一致（重复任务自动推进下一实例）。",
                            )
                            OrbitSettingsActions {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OrbitTonalButton(
                                        "刷新小组件",
                                        onClick = {
                                            val snapshot = state.repo.widgetSnapshot(
                                                today = today.epochDay(),
                                                now = kotlin.time.Clock.System.now().toEpochMilliseconds(),
                                            )
                                            cn.wait.orbit.cmp.core.platform.WidgetPlatform.refresh(snapshot)
                                            state.showToast("小组件已刷新")
                                        },
                                        modifier = Modifier.weight(1f),
                                    )
                                    OrbitTonalButton(
                                        "添加快捷磁贴",
                                        onClick = {
                                            val ok = cn.wait.orbit.cmp.core.platform.WidgetPlatform.requestPinTile()
                                            state.showToast(if (ok) "已请求添加磁贴" else "请到系统快捷设置里手动添加「今日待办」")
                                        },
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                            OrbitSettingsNote(
                                "小组件：桌面长按空白处 → 小工具 → 循迹。磁贴：下拉快捷设置面板编辑磁贴中添加「今日待办」（Android 13+ 支持一键添加）。",
                                faint = true,
                            )
                        }
                    }
                }
            }
            // 十、数据导出（明文）卡（对齐 Flutter 设置页）
            item(key = "plaintext-export-group") {
                SettingsPlaintextExportCard(state)
            }
            // 十一、数据库维护卡（CMP JSON 快照等价语义）
            item(key = "maintenance-group") {
                SettingsMaintenanceCard(state)
            }
            // 十二、导入文件（迁移）卡
            item(key = "import-group") {
                SettingsImportCard(state)
            }
            // 十三、关于卡
            item(key = "about-group") {
                Column {
                    OrbitSettingsTitle("关于")
                    OrbitSettingsCard {
                        OrbitSettingsRow(
                            title = "版本",
                            value = cn.wait.orbit.cmp.BuildInfo.VERSION,
                            onClick = { state.navigate(Screen.About) },
                        )
                    }
                }
            }
        }
    }
}

/** 设置搜索结果卡：标题 + 所属分组，点按直达对应设置子页（无匹配给可操作提示）。 */
@Composable
private fun SettingsSearchResultCard(
    query: String,
    onOpen: (SettingsSearchEntry) -> Unit,
) {
    val matches = remember(query) { SettingsSearch.match(query) }
    Column {
        OrbitSettingsTitle("设置搜索", subtitle = if (matches.isEmpty()) null else "${matches.size} 项")
        OrbitSettingsCard {
            if (matches.isEmpty()) {
                OrbitSettingsDesc("没有匹配「${query.trim()}」的设置项；可试试「同步」「外观」「备份」「标签」。")
            } else {
                matches.forEachIndexed { index, entry ->
                    if (index > 0) OrbitSettingsDivider()
                    OrbitSettingsRow(
                        title = entry.title,
                        summary = entry.section,
                        onClick = { onOpen(entry) },
                    )
                }
            }
        }
    }
}

private fun syncEngineSummary(config: cn.wait.orbit.cmp.data.model.SyncConfig): String {
    if (config.serverUrl.isBlank() && !config.isS3) return "未配置同步引擎"
    if (config.isS3) return "S3 · ${config.bucket.ifEmpty { "-" }}"
    val raw = config.serverUrl.substringAfter("://", config.serverUrl)
    val host = raw.substringBefore('/').ifBlank { raw }
    return "WebDAV · $host"
}

private fun formatSyncTime(epochMillis: Long): String {
    val dt = Instant.fromEpochMilliseconds(epochMillis).toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    return "${dt.month.number}月${dt.day}日 ${two(dt.hour)}:${two(dt.minute)}"
}

private fun trashRetentionLabel(days: Int): String =
    if (days <= 0) "永久" else "$days 天"

/** 回收站保留时间选项（对齐 Flutter `_trashRetentionItems`）：非预设的存量值置顶保留。 */
internal fun trashRetentionOptions(current: Int): List<Int> {
    val presets = listOf(7, 30, 90, 0)
    return if (current in presets) presets else listOf(current) + presets
}

/** 每日摘要编辑器：任意时分（0–23 / 0–59）+ 正文预览 + 关闭入口（对齐 Flutter 设置卡）。 */
private fun showDigestEditor(state: OrbitAppState, overlay: OrbitOverlayState) {
    overlay.show {
        val colors = OrbitTheme.colors
        val current = state.repo.settings
        var hour by remember { mutableIntStateOf(current.digestHour.coerceIn(0, 23)) }
        var minute by remember { mutableIntStateOf(current.digestMinute.coerceIn(0, 59)) }
        OrbitSheet(title = "每日摘要", subtitle = "每天定时提醒查看今天", onDismiss = overlay::dismiss) {
            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                NumberPicker(
                    value = hour,
                    onValueChange = { hour = it },
                    range = 0..23,
                    label = { it.toString().padStart(2, '0') + " 时" },
                    visibleItemCount = 3,
                    wrapAround = true,
                    itemHeight = 40.dp,
                    modifier = Modifier.weight(1f),
                )
                NumberPicker(
                    value = minute,
                    onValueChange = { minute = it },
                    range = 0..59,
                    label = { it.toString().padStart(2, '0') + " 分" },
                    visibleItemCount = 3,
                    wrapAround = true,
                    itemHeight = 40.dp,
                    modifier = Modifier.weight(1f),
                )
            }
            Spacer(Modifier.height(8.dp))
            Text("通知预览", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(4.dp))
            Text(
                state.repo.digestBody(todayLocal().epochDay()),
                color = colors.bodyText,
                fontSize = 13.sp,
            )
            Spacer(Modifier.height(12.dp))
            OrbitPrimaryButton(
                "保存并开启",
                onClick = {
                    state.repo.updateSettings {
                        it.copy(digestEnabled = true, digestHour = hour, digestMinute = minute)
                    }
                    state.showToast("每日摘要：每天 ${two(hour)}:${two(minute)}")
                    overlay.dismiss()
                },
                modifier = Modifier.fillMaxWidth(),
            )
            if (current.digestEnabled) {
                Spacer(Modifier.height(8.dp))
                OrbitActionRow(
                    icon = OrbitIconName.x,
                    title = "关闭每日摘要",
                    danger = true,
                    onClick = {
                        state.repo.updateSettings { it.copy(digestEnabled = false) }
                        state.showToast("已关闭每日摘要")
                        overlay.dismiss()
                    },
                    trailing = null,
                )
            }
        }
    }
}

/** 外观：亮暗预览选择 / 主题模式 / 主题色（种子色板 + 自定义）/ 字号 / 字重。 */
@Composable
fun AppearanceScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val settings = state.repo.settings
    val systemDark = androidx.compose.foundation.isSystemInDarkTheme()
    val themeOptions = listOf(ThemeMode.SYSTEM to "跟随系统", ThemeMode.LIGHT to "浅色", ThemeMode.DARK to "深色")
    val fontSizeOptions = listOf(0.9f to "小", 1.0f to "标准", 1.15f to "大")
    val fontWeightOptions = listOf(400 to "常规", 500 to "适中", 600 to "加粗")
    val bottomBarStyle = resolveBottomBarStyle(settings.bottomBarStyle)
    val accentHex = settings.accentHex.uppercase()
    val seedIndex = cn.wait.orbit.cmp.core.theme.OrbitSeedColors.indexOfFirst {
        it.hex.equals(accentHex, ignoreCase = true)
    }
    val customAccent = seedIndex < 0
    // 对齐 Flutter：当前自定义色置顶为可选项，行尾显示真实色值而非「自定义…」。
    val themeColorItems = buildList {
        if (customAccent) add(accentHex)
        addAll(cn.wait.orbit.cmp.core.theme.OrbitSeedColors.map { it.label })
        add("自定义…")
    }
    val customActionIndex = cn.wait.orbit.cmp.core.theme.OrbitSeedColors.size + if (customAccent) 1 else 0
    val selectedThemeColor = if (customAccent) 0 else seedIndex
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "外观", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 8.dp, bottom = 32.dp),
        ) {
            item(key = "theme-preview") {
                cn.wait.orbit.cmp.ui.components.OrbitThemeModeSelector(
                    themeMode = settings.themeMode,
                    systemDark = systemDark,
                    onThemeModeChange = { mode ->
                        state.repo.updateSettings { it.copy(themeMode = mode) }
                        state.showToast("主题已切换")
                    },
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                )
            }
            item(key = "appearance") {
                Column {
                    OrbitSettingsTitle("外观")
                    OrbitSettingsCard {
                        OrbitSettingsSwitchRow(
                            title = "跟随系统",
                            summary = "亮暗随系统外观自动切换",
                            checked = settings.themeMode == ThemeMode.SYSTEM,
                            onCheckedChange = { follow ->
                                val mode = if (follow) {
                                    ThemeMode.SYSTEM
                                } else if (systemDark) {
                                    ThemeMode.DARK
                                } else {
                                    ThemeMode.LIGHT
                                }
                                state.repo.updateSettings { it.copy(themeMode = mode) }
                                state.showToast("主题已切换")
                            },
                        )
                        OrbitSettingsDivider()
                        cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                            title = "主题模式",
                            summary = "亮暗随系统或手动指定",
                            items = themeOptions.map { it.second },
                            selectedIndex = themeOptions.indexOfFirst { it.first == settings.themeMode }.coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                state.repo.updateSettings { it.copy(themeMode = themeOptions[index].first) }
                                state.showToast("主题已切换")
                            },
                        )
                        OrbitSettingsDivider()
                        cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                            title = "主题色",
                            summary = "强调色与整套表面配色",
                            items = themeColorItems,
                            selectedIndex = selectedThemeColor,
                            onSelectedIndexChange = { index ->
                                if (index == customActionIndex) {
                                    showColorPickerSheet(overlay, accentHex) { hex ->
                                        state.repo.updateSettings { it.copy(accentHex = hex) }
                                        state.showToast("主题色已更新")
                                    }
                                } else {
                                    val hex = if (customAccent && index == 0) {
                                        accentHex
                                    } else {
                                        val seed = if (customAccent) index - 1 else index
                                        cn.wait.orbit.cmp.core.theme.OrbitSeedColors[seed].hex
                                    }
                                    state.repo.updateSettings { it.copy(accentHex = hex) }
                                    state.showToast("主题色已更新")
                                }
                            },
                        )
                    }
                }
            }
            item(key = "typography") {
                Column {
                    OrbitSettingsTitle("显示")
                    OrbitSettingsCard {
                        cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                            title = "字号",
                            summary = "全文文本缩放档位",
                            items = fontSizeOptions.map { it.second },
                            selectedIndex = fontSizeOptions.indexOfFirst { it.first == settings.fontScale }.coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                state.repo.updateSettings { it.copy(fontScale = fontSizeOptions[index].first) }
                                state.showToast("字号已切换")
                            },
                        )
                        OrbitSettingsDivider()
                        cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                            title = "字重",
                            summary = "标题与正文的笔画粗细",
                            items = fontWeightOptions.map { it.second },
                            selectedIndex = fontWeightOptions.indexOfFirst { it.first == settings.fontWeight }.coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                state.repo.updateSettings { it.copy(fontWeight = fontWeightOptions[index].first) }
                                state.showToast("字重已切换")
                            },
                        )
                        OrbitSettingsDivider()
                        cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                            title = "底栏样式",
                            summary = "底部导航栏形态（OS4 玻璃 / 悬浮 / 经典）",
                            items = BottomBarStyle.entries.map { it.label },
                            selectedIndex = BottomBarStyle.entries.indexOf(bottomBarStyle).coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                val style = BottomBarStyle.entries[index]
                                state.repo.updateSettings { it.copy(bottomBarStyle = style.name) }
                                state.showToast("底栏样式已切换为${style.label}")
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "减弱动态效果",
                            summary = "关闭过渡与错峰动画，立即显示最终状态",
                            checked = settings.reduceMotion,
                            onCheckedChange = { reduce ->
                                state.repo.updateSettings { it.copy(reduceMotion = reduce) }
                                state.showToast(if (reduce) "已开启减弱动态效果" else "已恢复完整动效")
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "纯黑模式",
                            summary = "深色主题下背景纯黑、卡面近黑层级（OLED 省电）",
                            checked = settings.oledBlack,
                            onCheckedChange = { pure ->
                                state.repo.updateSettings { it.copy(oledBlack = pure) }
                                state.showToast(if (pure) "已开启纯黑模式" else "已关闭纯黑模式")
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "高对比度",
                            summary = "加强正文、次要文字与描边的对比度",
                            checked = settings.highContrast,
                            onCheckedChange = { high ->
                                state.repo.updateSettings { it.copy(highContrast = high) }
                                state.showToast(if (high) "已开启高对比度" else "已关闭高对比度")
                            },
                        )
                        OrbitSettingsDivider()
                        OrbitSettingsSwitchRow(
                            title = "触感反馈",
                            summary = "勾选、拖拽与滚动尽头等操作轻震；关闭后不再触发任何触感",
                            checked = settings.hapticFeedback,
                            onCheckedChange = { on ->
                                state.repo.updateSettings { it.copy(hapticFeedback = on) }
                                state.showToast(if (on) "已开启触感反馈" else "已关闭触感反馈")
                            },
                        )
                    }
                    Text(
                        "预览：字号、字重、纯黑、高对比度与触感反馈即时生效；主题随亮暗切换（默认跟随系统）。",
                        color = colors.secondaryText,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(start = 28.dp, top = 8.dp, end = 28.dp),
                    )
                }
            }
        }
    }
}

/** 标签/预设 10 色。 */
val LabelPaletteHexes = listOf(
    "#EF4444", "#F59E0B", "#22C55E", "#3B82F6", "#8B5CF6",
    "#EC4899", "#14B8A6", "#F97316", "#6366F1", "#6B7280",
)

/** 项目 10 色预设（对齐 Flutter project_palette.dart）；空串 = 无颜色。 */
val ProjectPaletteHexes = listOf(
    "#EF4444", "#F59E0B", "#22C55E", "#3B82F6", "#8B5CF6",
    "#EC4899", "#14B8A6", "#F97316", "#6366F1", "#6B7280",
)

val AccentPalette = cn.wait.orbit.cmp.core.theme.OrbitSeedColors.map { it.hex }

@Composable
fun ColorSwatchRow(
    selected: String,
    allowCustom: Boolean = false,
    palette: List<String> = AccentPalette,
    includeNoColor: Boolean = false,
    onSelect: (String) -> Unit,
) {
    var customOpen by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (includeNoColor) {
                val noColorSelected = selected.isBlank()
                val noColorInteraction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(OrbitTheme.colors.surfaceSecondary)
                        .border(
                            width = if (noColorSelected) 2.dp else 1.dp,
                            color = if (noColorSelected) OrbitTheme.colors.titleText else OrbitTheme.colors.divider,
                            shape = CircleShape,
                        )
                        .orbitPressHighlight(noColorInteraction, CircleShape)
                        .orbitHoverFocusRing(noColorInteraction, CircleShape)
                        .orbitClickable(onClick = { onSelect("") }, interactionSource = noColorInteraction),
                    contentAlignment = Alignment.Center,
                ) {
                    OrbitIcon(OrbitIconName.x, OrbitTheme.colors.secondaryText, size = 14.dp)
                }
            }
            palette.forEach { hex ->
                val color = hexColor(hex)
                val interaction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(color)
                        .then(if (selected == hex) Modifier.border(2.dp, OrbitTheme.colors.titleText, CircleShape) else Modifier)
                        .orbitPressHighlight(interaction, CircleShape)
                        .orbitHoverFocusRing(interaction, CircleShape)
                        .orbitClickable(onClick = { onSelect(hex) }, interactionSource = interaction),
                    contentAlignment = Alignment.Center,
                ) {
                    if (selected == hex) {
                        OrbitIcon(OrbitIconName.check, Color.White, size = 14.dp, strokeWidth = 3f)
                    }
                }
            }
            if (allowCustom) {
                val customInteraction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(OrbitTheme.colors.surfaceSecondary)
                        .border(1.dp, OrbitTheme.colors.divider, CircleShape)
                        .orbitPressHighlight(customInteraction, CircleShape)
                        .orbitHoverFocusRing(customInteraction, CircleShape)
                        .orbitClickable(onClick = { customOpen = !customOpen }, interactionSource = customInteraction),
                    contentAlignment = Alignment.Center,
                ) {
                    OrbitIcon(OrbitIconName.plus, OrbitTheme.colors.secondaryText, size = 16.dp, strokeWidth = 2.4f)
                }
            }
        }
        if (allowCustom && customOpen) {
            Spacer(Modifier.height(10.dp))
            top.yukonga.miuix.kmp.basic.ColorPicker(
                color = hexColor(selected),
                onColorChanged = { onSelect(it.toHexString()) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

private fun Color.toHexString(): String {
    val rgb = toArgb() and 0xFFFFFF
    return "#" + rgb.toString(16).padStart(6, '0').uppercase()
}

/** 标签管理：对齐 Flutter label_manager_page.dart（分组卡 + 行内色点改色/编辑/删除 + 底部新建）。 */
@Composable
fun LabelManagerScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val labels = state.repo.labels
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "标签管理", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
        ) {
            item(key = "labels-group") {
                Column {
                    OrbitSettingsTitle("标签", subtitle = if (labels.isEmpty()) null else "${labels.size} 个")
                    OrbitSettingsCard {
                        OrbitSettingsDesc("标签用于跨项目归类任务；列表页可按标签筛选，看板与表格会显示标签色点。")
                        Spacer(Modifier.height(4.dp))
                        if (labels.isEmpty()) {
                            Text(
                                "还没有标签。",
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                                modifier = Modifier.fillMaxWidth().padding(16.dp),
                            )
                        } else {
                            labels.forEach { label ->
                                LabelRow(
                                    label = label,
                                    onChangeColor = { showLabelColorSheet(state, overlay, label) },
                                    onEdit = { showLabelEditor(state, overlay, label) },
                                    onDelete = {
                                        showConfirm(
                                            overlay,
                                            "删除标签「${label.title}」？",
                                            "标签会从所有任务上移除，且无法撤销（任务本身不受影响）。",
                                            "删除",
                                            true,
                                        ) {
                                            state.repo.deleteLabel(label.id)
                                            state.showToast("已删除标签")
                                        }
                                    },
                                )
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        OrbitSettingsActions {
                            OrbitTonalButton(
                                "新建标签",
                                onClick = { showLabelEditor(state, overlay, null) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun LabelRow(
    label: cn.wait.orbit.cmp.data.model.Label,
    onChangeColor: () -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = OrbitTheme.colors
    Box(modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
        OrbitCardBox(
            background = colors.surfaceSecondary,
            padding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                // 色点即改色入口（热区 48，视觉 16）
                val colorInteraction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .orbitPressHighlight(colorInteraction, CircleShape)
                        .orbitHoverFocusRing(colorInteraction, CircleShape)
                        .orbitClickable(onClick = onChangeColor, interactionSource = colorInteraction)
                        .semantics { contentDescription = "更换颜色" },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        modifier = Modifier
                            .size(16.dp)
                            .clip(CircleShape)
                            .background(hexColor(label.hexColor)),
                    )
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    label.title,
                    color = colors.bodyText,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                OrbitIconButton(
                    OrbitIconName.pencil,
                    "编辑",
                    onClick = onEdit,
                    tint = colors.secondaryText,
                    size = 22.dp,
                    compact = true,
                )
                OrbitIconButton(
                    OrbitIconName.trash2,
                    "删除",
                    onClick = onDelete,
                    tint = colors.destructive,
                    size = 22.dp,
                    compact = true,
                )
            }
        }
    }
}

private fun showLabelColorSheet(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    label: cn.wait.orbit.cmp.data.model.Label,
) {
    overlay.show {
        OrbitSheet(title = "标签颜色", onDismiss = overlay::dismiss) {
            OrbitColorSwatches(LabelPaletteHexes, label.hexColor) { hex ->
                state.repo.updateLabel(label.id, label.title, hex)
                overlay.dismiss()
            }
        }
    }
}

private fun showLabelEditor(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    existing: cn.wait.orbit.cmp.data.model.Label?,
) {
    overlay.show {
        var name by remember { mutableStateOf(existing?.title ?: "") }
        var colorHex by remember { mutableStateOf(existing?.hexColor ?: LabelPaletteHexes[3]) }
        var submitted by remember { mutableStateOf(false) }
        OrbitSheet(title = if (existing == null) "新建标签" else "编辑标签", onDismiss = { if (!submitted) overlay.dismiss() }) {
            OrbitTextField(name, { name = it }, "标签名称")
            Spacer(Modifier.height(12.dp))
            OrbitColorSwatches(LabelPaletteHexes, colorHex) { colorHex = it }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
                OrbitPrimaryButton(
                    "保存",
                    enabled = name.isNotBlank() && !submitted,
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        val trimmed = name.trim()
                        if (trimmed.isEmpty()) {
                            state.showToast("标签名称不能为空")
                            return@OrbitPrimaryButton
                        }
                        submitted = true
                        overlay.dismiss()
                        if (existing == null) {
                            state.repo.createLabel(trimmed, colorHex)
                            state.showToast("已创建标签「$trimmed」")
                        } else {
                            state.repo.updateLabel(existing.id, trimmed, colorHex)
                            state.showToast("已保存")
                        }
                    },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

/** 任务模板：对齐 Flutter template_manager_page.dart（分组卡 + 卡片点击编辑 + 底部新建）。 */
@Composable
fun TemplateManagerScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val templates = state.repo.templates
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "任务模板", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
        ) {
            item(key = "templates-group") {
                Column {
                    OrbitSettingsTitle("任务模板", subtitle = if (templates.isEmpty()) null else "${templates.size} 个")
                    OrbitSettingsCard {
                        OrbitSettingsDesc(
                            "模板用于一键生成常用任务（含子任务与默认优先级/截止偏移）。在任务列表长按右下角新建按钮即可套用。",
                        )
                        Spacer(Modifier.height(4.dp))
                        if (templates.isEmpty()) {
                            Text(
                                "还没有模板。",
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                                modifier = Modifier.fillMaxWidth().padding(16.dp),
                            )
                        } else {
                            templates.forEach { template ->
                                TemplateRow(
                                    template = template,
                                    onEdit = { showTemplateEditor(state, overlay, template) },
                                    onDelete = {
                                        showConfirm(
                                            overlay,
                                            "删除模板「${template.name}」？",
                                            "已按该模板创建的任务不受影响。",
                                            "删除",
                                            true,
                                        ) {
                                            state.repo.deleteTemplate(template.id)
                                            state.showToast("已删除模板")
                                        }
                                    },
                                )
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        OrbitSettingsActions {
                            OrbitTonalButton(
                                "新建模板",
                                onClick = { showTemplateEditor(state, overlay, null) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TemplateRow(
    template: TaskTemplate,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val subtitle = buildList {
        if (template.title.isNotBlank()) add(template.title)
        template.priority?.let { add("优先级 ${Priority.label(it)}") }
        template.dueOffsetDays?.let { add(if (it == 0) "今天截止" else "${it} 天后截止") }
        if (template.subtaskTitles.isNotEmpty()) add("${template.subtaskTitles.size} 个子任务")
    }.joinToString(" · ").ifEmpty { "无预填字段" }
    Box(modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp).padding(top = 8.dp)) {
        OrbitCardBox(
            background = colors.surfaceSecondary,
            padding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clickable(onClick = onEdit)
                        .padding(vertical = 8.dp),
                ) {
                    Text(
                        template.name,
                        color = colors.bodyText,
                        fontSize = 14.sp,
                        maxLines = 1,
                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        subtitle,
                        color = colors.secondaryText,
                        fontSize = 11.sp,
                        maxLines = 2,
                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    )
                }
                OrbitIconButton(
                    OrbitIconName.pencil,
                    "编辑",
                    onClick = onEdit,
                    tint = colors.secondaryText,
                    size = 22.dp,
                    compact = true,
                )
                OrbitIconButton(
                    OrbitIconName.trash2,
                    "删除",
                    onClick = onDelete,
                    tint = colors.destructive,
                    size = 22.dp,
                    compact = true,
                )
            }
        }
    }
}

private fun showTemplateEditor(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    existing: TaskTemplate? = null,
) {
    overlay.show {
        var name by remember { mutableStateOf(existing?.name ?: "") }
        var title by remember { mutableStateOf(existing?.title ?: "") }
        var notes by remember { mutableStateOf(existing?.notes ?: "") }
        var subtasks by remember { mutableStateOf(existing?.subtaskTitles?.joinToString("\n") ?: "") }
        var priority by remember { mutableStateOf(existing?.priority) }
        var offset by remember { mutableStateOf(existing?.dueOffsetDays) }
        var submitted by remember { mutableStateOf(false) }
        val priorityOptions = listOf<Int?>(null) + (0..5).toList()
        val priorityLabels = priorityOptions.map { p -> if (p == null) "不预填" else Priority.label(p) }
        val offsetOptions = listOf<Int?>(null, 0, 1, 3, 7, 14, 30)
        val offsetLabels = offsetOptions.map { d -> when (d) { null -> "不预填"; 0 -> "今天"; else -> "$d 天后" } }
        OrbitSheet(title = if (existing == null) "新建模板" else "编辑模板", onDismiss = overlay::dismiss) {
            OrbitTextField(name, { name = it }, "模板名称")
            Spacer(Modifier.height(12.dp))
            OrbitTextField(title, { title = it }, "任务标题")
            Spacer(Modifier.height(12.dp))
            OrbitGlassDropdownPreference(
                title = "优先级",
                items = priorityLabels,
                selectedIndex = priorityOptions.indexOf(priority).coerceAtLeast(0),
                insideMargin = PaddingValues(0.dp),
                onSelectedIndexChange = { index -> priority = priorityOptions[index] },
            )
            Spacer(Modifier.height(12.dp))
            OrbitGlassDropdownPreference(
                title = "截止偏移",
                items = offsetLabels,
                selectedIndex = offsetOptions.indexOf(offset).coerceAtLeast(0),
                insideMargin = PaddingValues(0.dp),
                onSelectedIndexChange = { index -> offset = offsetOptions[index] },
            )
            Spacer(Modifier.height(12.dp))
            OrbitTextField(
                notes,
                { notes = it },
                "备注（可选）",
                singleLine = false,
                minLines = 2,
                maxLines = 3,
            )
            Spacer(Modifier.height(12.dp))
            OrbitTextField(
                subtasks,
                { subtasks = it },
                "子任务（每行一条，可选）",
                singleLine = false,
                minLines = 2,
                maxLines = 4,
            )
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                )
                OrbitPrimaryButton(
                    "保存",
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        val trimmedName = name.trim()
                        if (trimmedName.isEmpty()) {
                            state.showToast("模板名称不能为空")
                            return@OrbitPrimaryButton
                        }
                        submitted = true
                        overlay.dismiss()
                        val payload = TaskTemplate(
                            id = existing?.id ?: 0,
                            name = trimmedName,
                            title = title.trim(),
                            priority = priority,
                            dueOffsetDays = offset,
                            notes = notes.trim().ifEmpty { null },
                            subtaskTitles = subtasks.lines().map { it.trim() }.filter { it.isNotEmpty() },
                            projectId = existing?.projectId,
                            labelIds = existing?.labelIds ?: emptyList(),
                        )
                        if (existing == null) {
                            state.repo.createTemplate(payload)
                            state.showToast("已新建模板")
                        } else {
                            state.repo.updateTemplate(existing.id) { payload }
                            state.showToast("已保存模板")
                        }
                    },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
            }
        }
    }
}

/** 功能模块：底栏预览 + 已启用/未启用两段连续拖拽（可跨卡片）+ 横滑启停（对齐 Flutter）。 */
@Composable
fun NavModulesScreen(state: OrbitAppState) {
    val enabled = state.repo.settings.enabledModules
    val inactive = remember(enabled, state.repo.settings.disabledModules) {
        val stored = state.repo.settings.disabledModules
        stored.filter { it !in enabled }.distinct() +
            NavModule.entries.filter { it !in enabled && it !in stored }
    }
    var dragId by remember { mutableStateOf<NavModule?>(null) }
    var dragFromEnabled by remember { mutableStateOf(true) }
    var hoverEnabled by remember { mutableStateOf(true) }
    var hoverSlot by remember { mutableIntStateOf(-1) }
    val rowHeightPx = with(LocalDensity.current) { 64.dp.toPx() }

    fun resetDrag() {
        dragId = null
        hoverSlot = -1
    }

    fun updateDrag(fromEnabled: Boolean, fromIndex: Int, total: Float) {
        val hover = cn.wait.orbit.cmp.data.reorderHover(
            fromEnabled = fromEnabled,
            fromIndex = fromIndex,
            enabledCount = enabled.size,
            hiddenCount = inactive.size,
            deltaSlots = (total / rowHeightPx).roundToInt(),
        )
        if (hover != null) {
            hoverEnabled = hover.toEnabled
            hoverSlot = hover.slot
        }
    }

    fun finishDrag() {
        val id = dragId
        val slot = hoverSlot
        if (id != null && slot >= 0) {
            val nextEnabled = enabled.toMutableList()
            val nextInactive = inactive.toMutableList()
            if (dragFromEnabled) nextEnabled.remove(id) else nextInactive.remove(id)
            if (hoverEnabled) {
                nextEnabled.add(slot.coerceIn(0, nextEnabled.size), id)
            } else {
                nextInactive.add(slot.coerceIn(0, nextInactive.size), id)
            }
            if (nextEnabled.isEmpty()) {
                state.showToast("至少保留一个模块")
            } else {
                state.updateEnabledModules(nextEnabled, nextInactive)
            }
        }
        resetDrag()
    }

    // 拖拽中的实时底栏预览（含跨段：拖入前 4 槽立即让位，拖出立即消失）。
    val previewEnabled = remember(enabled, inactive, dragId, dragFromEnabled, hoverEnabled, hoverSlot) {
        val id = dragId
        if (id == null) {
            enabled
        } else {
            val list = enabled.toMutableList()
            if (dragFromEnabled) list.remove(id)
            if (hoverEnabled && hoverSlot >= 0) list.add(hoverSlot.coerceIn(0, list.size), id)
            list
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "功能模块",
                subtitle = "底栏显示前 ${minOf(4, enabled.size)} 个 · 其余进「更多」",
                onBack = { state.back() },
            )
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // 底栏落位预览：前 4 个启用模块 + 固定「更多」槽位，启停/重排/跨段拖拽实时跟随。
            OrbitCardBox {
                Text("底栏预览", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
                Spacer(Modifier.height(10.dp))
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    repeat(4) { index ->
                        val module = previewEnabled.getOrNull(index)
                        Column(
                            modifier = Modifier.weight(1f),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            if (module != null) {
                                val lifting = dragId == module
                                OrbitIcon(
                                    module.icon,
                                    if (lifting) OrbitTheme.colors.accent else OrbitTheme.colors.iconText,
                                    size = 22.dp,
                                )
                            } else {
                                Spacer(Modifier.size(22.dp))
                            }
                            Spacer(Modifier.height(3.dp))
                            Text(
                                module?.label ?: "—",
                                color = if (module != null) {
                                    if (dragId == module) OrbitTheme.colors.accent else OrbitTheme.colors.titleText
                                } else {
                                    OrbitTheme.colors.deactivatedText
                                },
                                fontSize = 10.sp,
                                maxLines = 1,
                                fontWeight = if (dragId == module) FontWeight.SemiBold else FontWeight.Normal,
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                        OrbitIcon(OrbitIconName.ellipsis, OrbitTheme.colors.secondaryText, size = 22.dp)
                        Spacer(Modifier.height(3.dp))
                        Text("更多", color = OrbitTheme.colors.secondaryText, fontSize = 10.sp)
                    }
                }
            }
            OrbitSectionLabel("已启用 ${enabled.size}")
            OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                if (enabled.isEmpty()) {
                    Text(
                        "全部模块已停用，至少保留一个模块。",
                        color = OrbitTheme.colors.deactivatedText,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(12.dp),
                    )
                }
                enabled.forEachIndexed { index, module ->
                    val dragging = dragId == module && dragFromEnabled
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .zIndex(if (dragging) 2f else 0f)
                            .then(
                                if (dragging) {
                                    Modifier.graphicsLayer {
                                        scaleX = 1.02f
                                        scaleY = 1.02f
                                    }
                                } else {
                                    Modifier
                                },
                            ),
                    ) {
                        NavModuleRow(
                            module = module,
                            enabledSection = true,
                            dimmed = false,
                            swipeEnabled = enabled.size > 1,
                            onMove = {
                                val nextEnabled = enabled - module
                                if (nextEnabled.isEmpty()) state.showToast("至少保留一个模块")
                                else state.updateEnabledModules(nextEnabled, inactive + module)
                            },
                            onDragStart = {
                                dragId = module
                                dragFromEnabled = true
                                hoverEnabled = true
                                hoverSlot = index
                            },
                            onDrag = { total -> updateDrag(true, index, total) },
                            onDragEnd = { finishDrag() },
                        )
                    }
                    if (index != enabled.lastIndex) OrbitDivider(Modifier.padding(start = 52.dp))
                }
            }
            if (inactive.isNotEmpty()) {
                OrbitSectionLabel("未启用 ${inactive.size}")
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    inactive.forEachIndexed { index, module ->
                        val dragging = dragId == module && !dragFromEnabled
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .zIndex(if (dragging) 2f else 0f)
                                .graphicsLayer {
                                    if (dragging) {
                                        scaleX = 1.02f
                                        scaleY = 1.02f
                                    }
                                },
                        ) {
                            NavModuleRow(
                                module = module,
                                enabledSection = false,
                                dimmed = true,
                                swipeEnabled = true,
                                onMove = { state.updateEnabledModules(enabled + module, inactive - module) },
                                onDragStart = {
                                    dragId = module
                                    dragFromEnabled = false
                                    hoverEnabled = false
                                    hoverSlot = index
                                },
                                onDrag = { total -> updateDrag(false, index, total) },
                                onDragEnd = { finishDrag() },
                            )
                        }
                        if (index != inactive.lastIndex) OrbitDivider(Modifier.padding(start = 52.dp))
                    }
                }
            }
            Text(
                "左右滑动行或点行首圆钮可在已启用与未启用间移动；拖右侧把手可连续排序，拖过边界即换段，预览实时跟随。",
                color = OrbitTheme.colors.secondaryText,
                fontSize = 11.sp,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
        }
    }
}

@Composable
private fun NavModuleRow(
    module: NavModule,
    enabledSection: Boolean,
    dimmed: Boolean,
    swipeEnabled: Boolean,
    onMove: () -> Unit,
    onDragStart: () -> Unit,
    onDrag: (Float) -> Unit,
    onDragEnd: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var swipeDx by remember(module, enabledSection) { mutableStateOf(0f) }
    val threshold = with(LocalDensity.current) { 96.dp.toPx() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer { translationX = swipeDx }
            .background(colors.surface)
            .heightIn(min = 64.dp)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIconButton(
            icon = if (enabledSection) OrbitIconName.x else OrbitIconName.plus,
            contentDescription = if (enabledSection) "停用${module.label}" else "启用${module.label}",
            onClick = onMove,
            tint = if (enabledSection) colors.destructive else colors.success,
            size = 16.dp,
            compact = true,
        )
        Row(
            modifier = Modifier
                .weight(1f)
                .then(
                    if (swipeEnabled) {
                        Modifier.pointerInput(module, enabledSection) {
                            detectHorizontalDragGestures(
                                onDragStart = { swipeDx = 0f },
                                onHorizontalDrag = { change, amount ->
                                    change.consume()
                                    swipeDx += amount
                                },
                                onDragEnd = {
                                    if (abs(swipeDx) >= threshold) onMove()
                                    swipeDx = 0f
                                },
                                onDragCancel = { swipeDx = 0f },
                            )
                        }
                    } else {
                        Modifier
                    },
                ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(module.icon, if (dimmed) colors.deactivatedText else colors.iconText, size = 20.dp)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(module.label, color = if (dimmed) colors.secondaryText else colors.bodyText, fontSize = 15.sp)
                Text(
                    module.description,
                    color = if (dimmed) colors.deactivatedText else colors.secondaryText,
                    fontSize = 11.sp,
                )
            }
        }
        ReorderHandle(
            description = "拖动排序：${module.label}",
            onDragStart = onDragStart,
            onDrag = onDrag,
            onDragEnd = onDragEnd,
        )
    }
}

@Composable
private fun ReorderHandle(
    description: String,
    onDragStart: () -> Unit,
    onDrag: (Float) -> Unit,
    onDragEnd: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(44.dp)
            .pointerInput(description) {
                var total = 0f
                detectDragGestures(
                    onDragStart = {
                        total = 0f
                        onDragStart()
                    },
                    onDrag = { change, amount ->
                        change.consume()
                        total += amount.y
                        onDrag(total)
                    },
                    onDragEnd = { onDragEnd() },
                    onDragCancel = { onDragEnd() },
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(
            OrbitIconName.gripVertical,
            OrbitTheme.colors.secondaryText,
            size = 20.dp,
            contentDescription = description,
        )
    }
}

/** 关于页（对齐 Flutter about_page.dart：品牌 + 内联检查更新 + 三组入口 + 端到端说明）。 */
@Composable
fun AboutScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    val updateChannel = cn.wait.orbit.cmp.data.UpdateChannel.fromName(state.repo.settings.updateChannel)
    var checkingUpdate by remember { mutableStateOf(false) }
    var downloadProgress by remember { mutableStateOf<Float?>(null) }
    var downloadVersion by remember { mutableStateOf("") }
    var downloadJob by remember { mutableStateOf<Job?>(null) }

    fun startDownload(info: cn.wait.orbit.cmp.data.UpdateInfo) {
        downloadProgress = 0f
        downloadVersion = info.version
        downloadJob = scope.launch {
            try {
                if (!cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.canInstallPackages()) {
                    showConfirm(
                        overlay,
                        "需要安装权限",
                        "系统尚未允许「循迹」安装应用。请在设置中开启「安装未知应用」，回到本页重新检查更新即可继续。",
                        "去设置",
                    ) {
                        cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openInstallPermissionSettings()
                    }
                    downloadProgress = null
                    return@launch
                }
                val path = withContext(Dispatchers.IO) {
                    cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.downloadApk(
                        info.apkUrl,
                        info.version,
                        info.sha256,
                    ) { received, total ->
                        downloadProgress = if (total > 0) {
                            (received.toFloat() / total).coerceIn(0f, 1f)
                        } else {
                            null
                        }
                    }
                }
                downloadProgress = null
                downloadJob = null
                showConfirm(
                    overlay,
                    "下载完成",
                    "${info.version} 安装包已就绪。安装过程由系统接管，本应用可能被系统关闭，数据不受影响。",
                    "立即安装",
                ) {
                    scope.launch {
                        val started = withContext(Dispatchers.IO) {
                            cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.installApk(path)
                        }
                        if (started) {
                            state.showToast("已调起系统安装器")
                        } else {
                            state.showToast("更新未能完成，可前往发布页手动下载安装包")
                            cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(info.downloadUrl)
                        }
                    }
                }
            } catch (e: CancellationException) {
                state.showToast("已取消下载")
            } catch (e: Exception) {
                state.showToast("更新未能完成，可前往发布页手动下载安装包")
                cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(info.downloadUrl)
            } finally {
                downloadProgress = null
                downloadJob = null
            }
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "关于", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "brand") {
                Column(modifier = Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(
                        modifier = Modifier.size(64.dp).clip(RoundedCornerShape(18.dp)).background(colors.accent),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("循", color = colors.onAccent, fontSize = 30.sp, fontWeight = FontWeight.Bold)
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("循迹", color = colors.titleText, fontSize = 28.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text("Orbit · 本地优先的待办与知识库", color = colors.secondaryText, fontSize = 14.sp)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "版本 ${cn.wait.orbit.cmp.BuildInfo.VERSION}+${cn.wait.orbit.cmp.BuildInfo.VERSION_CODE}",
                        color = colors.secondaryText,
                        fontSize = 12.sp,
                    )
                    Spacer(Modifier.height(4.dp))
                    OrbitTextButton(
                        if (checkingUpdate) "检查中…" else "检查更新",
                        enabled = !checkingUpdate,
                        onClick = {
                            if (checkingUpdate) return@OrbitTextButton
                            checkingUpdate = true
                            scope.launch {
                                try {
                                    val info = withContext(Dispatchers.IO) {
                                        cn.wait.orbit.cmp.data.UpdateService.checkLatest(updateChannel)
                                    }
                                    val current = cn.wait.orbit.cmp.BuildInfo.VERSION
                                    if (
                                        !cn.wait.orbit.cmp.data.UpdateService.isNewerVersion(
                                            info.version,
                                            current,
                                            info.versionCode,
                                            cn.wait.orbit.cmp.BuildInfo.VERSION_CODE,
                                        )
                                    ) {
                                        state.showToast("已是最新版本（$current）")
                                        return@launch
                                    }
                                    val notes = info.notes?.trim().orEmpty()
                                    val canInstall = cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.canInstallPackages()
                                    showConfirm(
                                        overlay,
                                        "发现新版本 ${info.version}",
                                        buildString {
                                            if (updateChannel == cn.wait.orbit.cmp.data.UpdateChannel.BETA) {
                                                append("预览版通道：构建自 main，可能不稳定。\n\n")
                                            }
                                            info.pubDate?.takeIf { it.isNotBlank() }?.let {
                                                append("发布于 $it\n\n")
                                            }
                                            append(notes.ifEmpty { "前往发布页查看更新说明与下载。" })
                                            if (canInstall) append("\n\n确认后在本应用内下载 APK 并调起系统安装器。")
                                        },
                                        if (canInstall) "下载并安装" else "打开发布页",
                                    ) {
                                        if (canInstall) {
                                            startDownload(info)
                                        } else {
                                            cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(info.downloadUrl)
                                        }
                                    }
                                } catch (e: Exception) {
                                    showConfirm(
                                        overlay,
                                        "检查更新失败",
                                        "网络不可用或发布清单暂不可达，可前往发布页手动查看最新版本。",
                                        "打开发布页",
                                    ) {
                                        cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(
                                            cn.wait.orbit.cmp.data.UpdateService.releasePageUrl(
                                                if (updateChannel == cn.wait.orbit.cmp.data.UpdateChannel.BETA) {
                                                    cn.wait.orbit.cmp.data.UpdateService.BETA_RELEASE_TAG
                                                } else {
                                                    null
                                                },
                                            ),
                                        )
                                    }
                                } finally {
                                    checkingUpdate = false
                                }
                            }
                        },
                    )
                }
            }
            item(key = "update-channel") {
                OrbitSettingsCard {
                    cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference(
                        title = "更新通道",
                        summary = if (updateChannel == cn.wait.orbit.cmp.data.UpdateChannel.BETA) {
                            "接收 main 预览构建（可能不稳定）"
                        } else {
                            "仅接收正式版更新"
                        },
                        items = cn.wait.orbit.cmp.data.UpdateChannel.entries.map { it.label },
                        selectedIndex = updateChannel.ordinal,
                        onSelectedIndexChange = { index ->
                            val next = cn.wait.orbit.cmp.data.UpdateChannel.entries.getOrElse(index) {
                                cn.wait.orbit.cmp.data.UpdateChannel.STABLE
                            }
                            state.repo.updateSettings { it.copy(updateChannel = next.name) }
                            state.showToast(
                                if (next == cn.wait.orbit.cmp.data.UpdateChannel.BETA) {
                                    "已切换到预览版通道"
                                } else {
                                    "已切换到稳定版通道"
                                },
                            )
                        },
                    )
                }
            }
            if (downloadProgress != null) {
                item(key = "update-download") {
                    Box(modifier = Modifier.padding(horizontal = 12.dp)) {
                        OrbitCardBox {
                            Text("正在下载 v$downloadVersion 安装包", color = colors.titleText, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Spacer(Modifier.height(8.dp))
                            val progress = downloadProgress
                            LinearProgressIndicator(
                                modifier = Modifier.fillMaxWidth(),
                                progress = progress ?: 0f,
                                height = 4.dp,
                                colors = ProgressIndicatorDefaults.progressIndicatorColors(
                                    foregroundColor = colors.accent,
                                    backgroundColor = colors.divider,
                                ),
                            )
                            Spacer(Modifier.height(8.dp))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    if (progress == null) "下载中…" else "已下载 ${(progress * 100).toInt()}%",
                                    color = colors.secondaryText,
                                    fontSize = 12.sp,
                                    modifier = Modifier.weight(1f),
                                )
                                OrbitTonalButton("取消下载", onClick = { downloadJob?.cancel() })
                            }
                        }
                    }
                }
            }
            item(key = "changelog-link") {
                Column {
                    OrbitSettingsTitle("更新日志")
                    OrbitSettingsCard {
                        OrbitSettingsRow("查看历史版本", onClick = { state.navigate(Screen.Changelog) })
                    }
                }
            }
            item(key = "oss-link") {
                Column {
                    OrbitSettingsTitle("开源组件")
                    OrbitSettingsCard {
                        OrbitSettingsRow("查看开源组件", onClick = { state.navigate(Screen.OssComponents) })
                    }
                }
            }
            item(key = "license-link") {
                Column {
                    OrbitSettingsTitle("开源许可")
                    OrbitSettingsCard {
                        OrbitSettingsRow("查看开源许可", onClick = { state.navigate(Screen.Licenses) })
                    }
                }
            }
            item(key = "footer") {
                Box(Modifier.fillMaxWidth().padding(top = 4.dp), contentAlignment = Alignment.Center) {
                    Text(
                        "数据经端到端同步加密，仅你持有密钥。",
                        color = colors.accent.copy(alpha = 0.9f),
                        fontSize = 12.sp,
                    )
                }
            }
        }
    }
}

/** 节假日数据缓存页（对齐 Flutter holiday_cache_page.dart：概览 + 按年分组 + 立即更新/范围补写/单年更新）。 */
@Composable
fun HolidayCacheScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val scope = rememberCoroutineScope()
    val service = remember { HolidayService() }
    val holidays = state.repo.data.holidays
    val settings = state.repo.settings
    val today = todayLocal()
    val minYear = 2013
    val maxYear = today.year + 1
    var updating by remember { mutableStateOf(false) }
    var yearBusy by remember { mutableStateOf<Int?>(null) }
    var rangeBusy by remember { mutableStateOf(false) }

    fun stampUpdate() {
        state.repo.updateSettings { it.copy(holidayLastUpdateMs = kotlin.time.Clock.System.now().toEpochMilliseconds()) }
    }

    /** 立即更新：自动更新范围内的年份（今年；12 月加明年），与日历页手动更新同口径。 */
    fun updateScope() {
        if (updating || rangeBusy || yearBusy != null) return
        updating = true
        val years = cn.wait.orbit.cmp.data.holidayUpdateScopeYears(today.year, today.month.number)
        scope.launch {
            val outcome = withContext(Dispatchers.Default) {
                runCatching {
                    years.forEach { y -> state.repo.saveHolidays(service.fetchYear(y)) }
                }
            }
            updating = false
            outcome.onSuccess {
                stampUpdate()
                state.showToast("节假日数据已更新")
            }.onFailure { state.showToast("节假日更新失败：${it.message ?: "网络错误"}") }
        }
    }

    fun updateYear(year: Int) {
        if (yearBusy != null || rangeBusy || updating) return
        yearBusy = year
        scope.launch {
            val outcome = withContext(Dispatchers.Default) {
                runCatching { service.fetchYear(year) }
            }
            yearBusy = null
            outcome.onSuccess { entries ->
                if (entries.isEmpty()) {
                    state.showToast("$year 年：线上无数据")
                } else {
                    state.repo.saveHolidays(entries)
                    stampUpdate()
                    state.showToast("$year 年已更新（${entries.size} 条）")
                }
            }.onFailure { state.showToast("$year 年更新失败：${it.message ?: "网络错误"}") }
        }
    }

    fun runRange(start: Int, end: Int) {
        if (rangeBusy) return
        rangeBusy = true
        val holder = HolidayRangeProgress(total = end - start + 1)
        overlay.show {
            OrbitSheet(
                title = "正在补写节假日",
                onDismiss = {
                    holder.cancelled = true
                    holder.sheetOpen = false
                    overlay.dismiss()
                },
            ) {
                Text(
                    if (holder.done == 0) "共 ${holder.total} 年待补写…" else "第 ${holder.done}/${holder.total} 年 · ${holder.currentYear} 年",
                    color = colors.bodyText,
                    fontSize = 13.sp,
                )
                Spacer(Modifier.height(12.dp))
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth(),
                    progress = if (holder.total > 0) holder.done.toFloat() / holder.total else 0f,
                    height = 6.dp,
                    colors = ProgressIndicatorDefaults.progressIndicatorColors(
                        foregroundColor = colors.accent,
                        backgroundColor = colors.divider,
                    ),
                )
                Spacer(Modifier.height(16.dp))
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
                    OrbitTextButton(if (holder.cancelled) "取消中…" else "取消", onClick = { holder.cancelled = true })
                }
            }
        }
        scope.launch {
            val result = withContext(Dispatchers.Default) {
                var ok = 0
                var empty = 0
                var failed = 0
                var done = 0
                for (y in start..end) {
                    if (holder.cancelled) break
                    holder.currentYear = y
                    val outcome = runCatching { service.fetchYear(y) }
                    outcome.onSuccess { entries ->
                        if (entries.isEmpty()) {
                            empty++
                        } else {
                            state.repo.saveHolidays(entries)
                            ok++
                        }
                    }.onFailure { failed++ }
                    done++
                    holder.done = done
                }
                Triple(ok, empty, failed)
            }
            if (holder.sheetOpen && overlay.depth > 0) {
                holder.sheetOpen = false
                overlay.dismiss()
            }
            rangeBusy = false
            if (result.first + result.second > 0) stampUpdate()
            val (ok, empty, failed) = result
            state.showToast(
                when {
                    holder.cancelled -> "已取消（成功 $ok 年 · 无数据 $empty 年）"
                    failed > 0 -> "补写完成：成功 $ok 年 · 失败 $failed 年" + if (empty > 0) " · 无数据 $empty 年" else ""
                    else -> "补写完成：成功 $ok 年 · 无数据 $empty 年"
                },
            )
        }
    }

    fun pickRange() {
        if (rangeBusy) return
        overlay.show {
            val nowYear = today.year.coerceIn(minYear, maxYear)
            var start by remember { mutableStateOf(nowYear) }
            var end by remember { mutableStateOf(maxYear) }
            OrbitSheet(title = "选择年份范围", onDismiss = overlay::dismiss) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("起始年份", color = colors.secondaryText, fontSize = 12.sp)
                        NumberPicker(
                            value = start,
                            onValueChange = {
                                start = it
                                if (end < it) end = it
                            },
                            range = minYear..maxYear,
                            visibleItemCount = 3,
                            itemHeight = 40.dp,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                        Text("结束年份", color = colors.secondaryText, fontSize = 12.sp)
                        NumberPicker(
                            value = end,
                            onValueChange = { end = it },
                            range = start..maxYear,
                            visibleItemCount = 3,
                            itemHeight = 40.dp,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                Spacer(Modifier.height(16.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                    OrbitPrimaryButton(
                        "开始补写",
                        onClick = {
                            overlay.dismiss()
                            runRange(start, end)
                        },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "节假日数据缓存", onBack = { state.back() })
        },
    ) {
        val off = holidays.count { it.isOffDay }
        val work = holidays.size - off
        val years = holidays.mapNotNull { it.date.take(4).toIntOrNull() }.distinct().sorted()
        val yearLabel = when {
            years.isEmpty() -> "暂无"
            years.size == 1 -> "${years.first()}"
            else -> "${years.first()}–${years.last()}"
        }
        val busy = rangeBusy || yearBusy != null || updating
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "overview") {
                Column {
                    OrbitSettingsTitle("缓存概览")
                    OrbitSettingsCard {
                        Column(modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp)) {
                            Text(
                                "共 ${holidays.size} 条（放假 $off · 补班 $work）",
                                color = colors.bodyText,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text("覆盖年份：$yearLabel", color = colors.secondaryText, fontSize = 12.sp)
                            Text(
                                "上次成功更新：" + if (settings.holidayLastUpdateMs <= 0L) {
                                    "从未成功"
                                } else {
                                    cn.wait.orbit.cmp.core.time.formatFullDateTime(settings.holidayLastUpdateMs)
                                },
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                            )
                        }
                        Spacer(Modifier.height(12.dp))
                        OrbitDivider()
                        Spacer(Modifier.height(12.dp))
                        Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    "每月自动更新",
                                    color = colors.bodyText,
                                    fontSize = 14.sp,
                                    modifier = Modifier.weight(1f),
                                )
                                OrbitSwitch(
                                    checked = settings.holidayAutoEnabled,
                                    onCheckedChange = { value ->
                                        state.repo.updateSettings { it.copy(holidayAutoEnabled = value) }
                                        state.showToast(if (value) "已开启每月自动更新" else "已关闭每月自动更新")
                                    },
                                )
                            }
                            Spacer(Modifier.height(4.dp))
                            Text(
                                if (settings.holidayAutoEnabled) {
                                    "跨月后下次启动自动补更（今年 / 12 月起的明年）；历史年份用下方按年补写。"
                                } else {
                                    "已关闭：仅保留下面的手动更新与按年补写。"
                                },
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                            )
                        }
                        Spacer(Modifier.height(12.dp))
                        OrbitSettingsActions {
                            Column {
                                OrbitPrimaryButton(
                                    if (updating) "更新中…" else "立即更新",
                                    onClick = { updateScope() },
                                    modifier = Modifier.fillMaxWidth(),
                                    enabled = !updating,
                                )
                                Spacer(Modifier.height(8.dp))
                                OrbitTonalButton(
                                    "按年份范围获取",
                                    onClick = { pickRange() },
                                    modifier = Modifier.fillMaxWidth(),
                                    enabled = !busy,
                                )
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "可选 $minYear–$maxYear 年；分片并发拉取，连续失败 3 次自动中止，过程中可随时取消。",
                                    color = colors.secondaryText,
                                    fontSize = 12.sp,
                                )
                            }
                        }
                    }
                }
            }
            years.sortedDescending().forEach { year ->
                val items = holidays.filter { it.date.startsWith("$year-") }
                item(key = "year-$year") {
                    Column {
                        OrbitSettingsTitle(
                            "$year 年（${items.size} 条）",
                            trailing = {
                                OrbitTextButton(
                                    if (yearBusy == year) "更新中…" else "更新该年",
                                    enabled = yearBusy == null && !rangeBusy && !updating,
                                    onClick = { updateYear(year) },
                                )
                            },
                        )
                        OrbitSettingsCard {
                            items.forEach { h ->
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        holidayMonthDayLabel(h.date),
                                        color = colors.secondaryText,
                                        fontSize = 13.sp,
                                        modifier = Modifier.width(64.dp),
                                    )
                                    Box(
                                        modifier = Modifier
                                            .size(16.dp)
                                            .clip(RoundedCornerShape(4.dp))
                                            .background(if (h.isOffDay) colors.calendarWeekend else colors.calendarWorkdayBadge),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            if (h.isOffDay) "休" else "班",
                                            color = colors.onAccent,
                                            fontSize = 10.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            lineHeight = 10.sp,
                                        )
                                    }
                                    Spacer(Modifier.width(8.dp))
                                    Text(h.name, color = colors.bodyText, fontSize = 14.sp, modifier = Modifier.weight(1f))
                                }
                            }
                        }
                    }
                }
            }
            if (years.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(
                        OrbitIconName.calendarDays,
                        "暂无节假日缓存",
                        "点击上方「立即更新」或「按年份范围获取」重新拉取",
                    )
                }
            }
        }
    }
}

private class HolidayRangeProgress(val total: Int) {
    var done by mutableStateOf(0)
    var currentYear by mutableStateOf(0)
    var cancelled by mutableStateOf(false)
    var sheetOpen by mutableStateOf(true)
}

private fun holidayMonthDayLabel(date: String): String {
    val parts = date.split("-")
    if (parts.size != 3) return date
    val m = parts[1].toIntOrNull() ?: return date
    val d = parts[2].toIntOrNull() ?: return date
    return "${m}月${d}日"
}

/** 通知历史：对齐 Flutter notification_history_page.dart（提醒设置 / 历史记录两组 + 类型下拉偏好 + 标题行清空）。 */
@Composable
fun NotificationHistoryScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    var kind by remember { mutableStateOf<String?>(null) }
    var limit by remember { mutableStateOf(50) }

    // 进入页面时导入 Android 后台广播写入的轨迹（取出即清空）。
    LaunchedEffect(Unit) {
        cn.wait.orbit.cmp.core.platform.ReminderPlatform.consumeFiredLogs().forEach {
            state.repo.logNotification("reminder_due", it.taskId, it.title, it.atMillis)
        }
    }

    val rows = state.repo.notificationLog(kind, limit)
    val total = state.repo.notificationLogCount()
    val enabled = state.repo.settings.notificationEnabled
    val kinds = listOf(null, "reminder_due", "snooze", "complete", "boot_skip")

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "通知历史", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "reminder-group") {
                Column {
                    OrbitSettingsTitle("提醒设置")
                    OrbitSettingsCard {
                        OrbitSettingsSwitchRow(
                            title = "到期提醒",
                            summary = "关闭后仅记历史，不弹窗",
                            checked = enabled,
                            onCheckedChange = { value ->
                                // 排程/取消统一由仓库 scheduleReminderSync 处理（完成态过滤、
                                // 持续提醒正文与间隔、归档项目排除与设置页同源）。
                                state.repo.updateSettings { it.copy(notificationEnabled = value) }
                                state.showToast(if (value) "提醒已开启" else "提醒已关闭（仅记历史）")
                            },
                        )
                    }
                }
            }
            item(key = "history-group") {
                Column {
                    OrbitSettingsTitle(
                        "历史记录",
                        trailing = {
                            OrbitTextButton(
                                "清空",
                                enabled = rows.isNotEmpty(),
                                color = colors.destructive,
                                onClick = {
                                    showConfirm(
                                        overlay,
                                        "清空通知历史",
                                        "将删除全部本地通知历史（不同步，不可恢复）。",
                                        "清空",
                                        true,
                                    ) {
                                        val count = state.repo.clearNotificationLog()
                                        state.showToast("已清空 $count 条")
                                    }
                                },
                            )
                        },
                    )
                    OrbitSettingsCard {
                        OrbitGlassDropdownPreference(
                            title = "类型",
                            items = kinds.map { notificationKindLabel(it) },
                            selectedIndex = kinds.indexOf(kind).coerceAtLeast(0),
                            onSelectedIndexChange = { index ->
                                kind = kinds[index]
                                limit = 50
                            },
                        )
                        Column(modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
                            if (rows.isEmpty()) {
                                OrbitEmptyState(OrbitIconName.bell, "暂无通知历史")
                            } else {
                                rows.forEach { entry ->
                                    Box(modifier = Modifier.padding(bottom = 8.dp)) {
                                        OrbitCardBox(
                                            padding = PaddingValues(12.dp),
                                            background = colors.surfaceSecondary,
                                        ) {
                                            Row(verticalAlignment = Alignment.CenterVertically) {
                                                Box(
                                                    modifier = Modifier
                                                        .clip(RoundedCornerShape(8.dp))
                                                        .background(colors.surface)
                                                        .padding(horizontal = 8.dp, vertical = 2.dp),
                                                ) {
                                                    Text(notificationKindLabel(entry.kind), color = colors.bodyText, fontSize = 11.sp)
                                                }
                                                Spacer(Modifier.width(8.dp))
                                                Text(
                                                    entry.taskTitle,
                                                    color = colors.bodyText,
                                                    fontSize = 14.sp,
                                                    maxLines = 1,
                                                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                                                    modifier = Modifier.weight(1f),
                                                )
                                            }
                                            Spacer(Modifier.height(4.dp))
                                            Text(
                                                cn.wait.orbit.cmp.core.time.formatMonthDayTime(entry.createdAt),
                                                color = colors.secondaryText,
                                                fontSize = 11.sp,
                                            )
                                        }
                                    }
                                }
                                if (limit < 200) {
                                    Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                                        OrbitTextButton("加载更多", onClick = { limit = (limit + 50).coerceAtMost(200) })
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun notificationKindLabel(kind: String?): String = when (kind) {
    "reminder_due" -> "到期"
    "snooze" -> "推迟"
    "complete" -> "完成"
    "boot_skip" -> "跳过"
    else -> "全部"
}

private enum class PasswordMode { ENABLE, CHANGE, DISABLE }

/**
 * 主密码弹层：开启（两次输入）/ 修改（旧+新+确认）/ 关闭（旧密码）。
 * PBKDF2 600k 放后台线程，避免冻结 UI。
 */
private fun showMasterPasswordSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    mode: PasswordMode,
) {
    overlay.show {
        var oldPassword by remember { mutableStateOf("") }
        var newPassword by remember { mutableStateOf("") }
        var confirmPassword by remember { mutableStateOf("") }
        var busy by remember { mutableStateOf(false) }
        var error by remember { mutableStateOf<String?>(null) }
        val scope = rememberCoroutineScope()
        val colors = OrbitTheme.colors
        OrbitSheet(
            title = when (mode) {
                PasswordMode.ENABLE -> "开启本机加密"
                PasswordMode.CHANGE -> "修改主密码"
                PasswordMode.DISABLE -> "关闭本机加密"
            },
            subtitle = when (mode) {
                PasswordMode.ENABLE -> "主密码只用于本机解锁，丢失后无法找回"
                PasswordMode.CHANGE -> "修改后下次启动使用新密码"
                PasswordMode.DISABLE -> "关闭后数据以明文保存"
            },
            onDismiss = overlay::dismiss,
        ) {
            if (mode != PasswordMode.ENABLE) {
                OrbitTextField(oldPassword, { oldPassword = it; error = null }, "当前主密码", password = true)
                Spacer(Modifier.height(10.dp))
            }
            if (mode != PasswordMode.DISABLE) {
                OrbitTextField(newPassword, { newPassword = it; error = null }, "新主密码（至少 6 位）", password = true)
                Spacer(Modifier.height(10.dp))
                OrbitTextField(confirmPassword, { confirmPassword = it; error = null }, "再次输入新主密码", password = true)
            }
            if (error != null) {
                Spacer(Modifier.height(8.dp))
                Text(error!!, color = colors.destructive, fontSize = 12.sp)
            }
            Spacer(Modifier.height(16.dp))
            OrbitPrimaryButton(
                when {
                    busy -> "处理中…"
                    mode == PasswordMode.ENABLE -> "开启加密"
                    mode == PasswordMode.CHANGE -> "修改密码"
                    else -> "关闭加密"
                },
                onClick = {
                    val problem = when {
                        mode == PasswordMode.DISABLE && oldPassword.isBlank() -> "请输入当前主密码"
                        mode != PasswordMode.DISABLE && newPassword.length < 6 -> "新密码至少 6 位"
                        mode != PasswordMode.DISABLE && newPassword != confirmPassword -> "两次输入不一致"
                        else -> null
                    }
                    if (problem != null) {
                        error = problem
                    } else {
                        busy = true
                        error = null
                        scope.launch {
                            val result = withContext(Dispatchers.Default) {
                                runCatching {
                                    when (mode) {
                                        PasswordMode.ENABLE -> { state.repo.enableEncryption(newPassword); true }
                                        PasswordMode.CHANGE -> state.repo.changeMasterPassword(oldPassword, newPassword)
                                        PasswordMode.DISABLE -> state.repo.disableEncryption(oldPassword)
                                    }
                                }
                            }
                            busy = false
                            result.onSuccess { ok ->
                                if (ok) {
                                    if (mode != PasswordMode.ENABLE) {
                                        cn.wait.orbit.cmp.core.platform.BiometricVault.disable()
                                    }
                                    overlay.dismiss()
                                    state.showToast(
                                        when (mode) {
                                            PasswordMode.ENABLE -> "已开启本机加密"
                                            PasswordMode.CHANGE -> "主密码已修改"
                                            PasswordMode.DISABLE -> "已关闭本机加密"
                                        },
                                    )
                                } else {
                                    error = "主密码错误"
                                }
                            }.onFailure { error = it.message ?: "操作失败" }
                        }
                    }
                },
                modifier = Modifier.fillMaxWidth(),
                enabled = !busy,
                danger = mode == PasswordMode.DISABLE,
            )
        }
    }
}


/**
 * 编辑操作（快速添加快捷档配置）：实时预览行 + 工具栏/更多两张卡。
 *
 * 对齐 Flutter `/settings/quick-actions`：右侧把手拖拽排序（拖拽中预览实时
 * 跟随）、左右滑动跨段移动、行首圆钮等价快捷路径；空「更多」卡隐藏。
 */
@Composable
fun QuickActionsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val (enabled, hidden) = state.repo.quickActions()
    var dragId by remember { mutableStateOf<cn.wait.orbit.cmp.data.QuickActionId?>(null) }
    var dragFromEnabled by remember { mutableStateOf(true) }
    var hoverEnabled by remember { mutableStateOf(true) }
    var hoverSlot by remember { mutableIntStateOf(-1) }
    val rowHeightPx = with(LocalDensity.current) { 56.dp.toPx() }

    fun resetDrag() {
        dragId = null
        hoverSlot = -1
    }

    fun persist(on: List<cn.wait.orbit.cmp.data.QuickActionId>, off: List<cn.wait.orbit.cmp.data.QuickActionId>) {
        state.repo.setQuickActions(on, off)
    }

    fun updateDrag(fromEnabled: Boolean, fromIndex: Int, total: Float) {
        val hover = cn.wait.orbit.cmp.data.reorderHover(
            fromEnabled = fromEnabled,
            fromIndex = fromIndex,
            enabledCount = enabled.size,
            hiddenCount = hidden.size,
            deltaSlots = (total / rowHeightPx).roundToInt(),
        )
        if (hover != null) {
            hoverEnabled = hover.toEnabled
            hoverSlot = hover.slot
        }
    }

    fun finishDrag() {
        val id = dragId
        val slot = hoverSlot
        if (id != null && slot >= 0) {
            val nextEnabled = enabled.toMutableList()
            val nextHidden = hidden.toMutableList()
            if (dragFromEnabled) nextEnabled.remove(id) else nextHidden.remove(id)
            if (hoverEnabled) {
                nextEnabled.add(slot.coerceIn(0, nextEnabled.size), id)
            } else {
                nextHidden.add(slot.coerceIn(0, nextHidden.size), id)
            }
            persist(nextEnabled, nextHidden)
        }
        resetDrag()
    }

    // 拖拽中的实时顺序（含跨段）：顶部预览立即让位，松手后由 persist 落库。
    val previewList = remember(enabled, hidden, dragId, dragFromEnabled, hoverEnabled, hoverSlot) {
        val id = dragId
        if (id == null) {
            enabled
        } else {
            val list = enabled.toMutableList()
            if (dragFromEnabled) list.remove(id)
            if (hoverEnabled && hoverSlot >= 0) list.add(hoverSlot.coerceIn(0, list.size), id)
            list
        }
    }

    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "编辑操作",
                subtitle = "快速添加工具栏 · 点开即见 ${enabled.size} 档",
                onBack = { state.back() },
            )
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            OrbitCardBox {
                Text("预览", color = colors.secondaryText, fontSize = 12.sp)
                Spacer(Modifier.height(10.dp))
                if (previewList.isEmpty()) {
                    Text("全部收进了「更多」，工具栏只剩「...」入口。", color = colors.deactivatedText, fontSize = 12.sp)
                } else {
                    // 窄屏（320dp）启用多档时会超出卡片：与快速添加工具栏同口径横向滚动，不再画到卡外。
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .testTag("quick-actions-preview")
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        previewList.forEach { id ->
                            val lifting = dragId == id
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                OrbitIcon(id.icon, if (lifting) colors.accent else colors.iconText, size = 22.dp)
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    id.label,
                                    color = if (lifting) colors.accent else colors.secondaryText,
                                    fontSize = 10.sp,
                                    fontWeight = if (lifting) FontWeight.SemiBold else FontWeight.Normal,
                                )
                            }
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    "「更多」里的档位收进面板右侧 ⋯ 菜单，不占工具栏宽度。",
                    color = colors.deactivatedText,
                    fontSize = 11.sp,
                )
            }
            OrbitSectionLabel("编辑操作")
            OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                if (enabled.isEmpty()) {
                    Text(
                        "全部收进了「更多」，工具栏只剩「...」入口。",
                        color = colors.deactivatedText,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(12.dp),
                    )
                }
                enabled.forEachIndexed { index, id ->
                    val dragging = dragId == id && dragFromEnabled
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .zIndex(if (dragging) 2f else 0f)
                            .graphicsLayer {
                                if (dragging) {
                                    scaleX = 1.02f
                                    scaleY = 1.02f
                                }
                            },
                    ) {
                        QuickActionPrefRow(
                            id = id,
                            inEnabled = true,
                            dragging = dragging,
                            dragOffset = 0f,
                            onMove = {
                                val (on, off) = cn.wait.orbit.cmp.data.QuickActions.move(id, false, enabled, hidden)
                                persist(on, off)
                            },
                            onDragStart = {
                                dragId = id
                                dragFromEnabled = true
                                hoverEnabled = true
                                hoverSlot = index
                            },
                            onDrag = { total -> updateDrag(true, index, total) },
                            onDragEnd = { finishDrag() },
                        )
                    }
                    if (index != enabled.lastIndex) OrbitDivider(Modifier.padding(start = 52.dp))
                }
            }
            if (hidden.isNotEmpty()) {
                OrbitSectionLabel("更多")
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    hidden.forEachIndexed { index, id ->
                        val dragging = dragId == id && !dragFromEnabled
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .zIndex(if (dragging) 2f else 0f)
                                .graphicsLayer {
                                    if (dragging) {
                                        scaleX = 1.02f
                                        scaleY = 1.02f
                                    }
                                },
                        ) {
                            QuickActionPrefRow(
                                id = id,
                                inEnabled = false,
                                dragging = dragging,
                                dragOffset = 0f,
                                onMove = {
                                    val (on, off) = cn.wait.orbit.cmp.data.QuickActions.move(id, true, enabled, hidden)
                                    persist(on, off)
                                },
                                onDragStart = {
                                    dragId = id
                                    dragFromEnabled = false
                                    hoverEnabled = false
                                    hoverSlot = index
                                },
                                onDrag = { total -> updateDrag(false, index, total) },
                                onDragEnd = { finishDrag() },
                            )
                        }
                        if (index != hidden.lastIndex) OrbitDivider(Modifier.padding(start = 52.dp))
                    }
                }
            }
            Text(
                "左右滑动行或点行首按钮可在「编辑操作」与「更多」之间移动；拖右侧把手可连续排序，拖过边界即换段，预览实时跟随。",
                color = colors.secondaryText,
                fontSize = 11.sp,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
        }
    }
}

@Composable
private fun QuickActionPrefRow(
    id: cn.wait.orbit.cmp.data.QuickActionId,
    inEnabled: Boolean,
    dragging: Boolean,
    dragOffset: Float,
    onMove: () -> Unit,
    onDragStart: () -> Unit,
    onDrag: (Float) -> Unit,
    onDragEnd: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var swipeDx by remember(id, inEnabled) { mutableStateOf(0f) }
    val threshold = with(LocalDensity.current) { 96.dp.toPx() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .zIndex(if (dragging) 1f else 0f)
            .graphicsLayer {
                translationX = swipeDx
                translationY = dragOffset
            }
            .background(colors.surface)
            .heightIn(min = 56.dp)
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIconButton(
            icon = if (inEnabled) OrbitIconName.x else OrbitIconName.plus,
            contentDescription = if (inEnabled) "收进更多：${id.label}" else "放回工具栏：${id.label}",
            onClick = onMove,
            tint = if (inEnabled) colors.destructive else colors.success,
            size = 16.dp,
            compact = true,
        )
        Row(
            modifier = Modifier
                .weight(1f)
                .pointerInput(id, inEnabled) {
                    detectHorizontalDragGestures(
                        onDragStart = { swipeDx = 0f },
                        onHorizontalDrag = { change, amount ->
                            change.consume()
                            swipeDx += amount
                        },
                        onDragEnd = {
                            if (abs(swipeDx) >= threshold) onMove()
                            swipeDx = 0f
                        },
                        onDragCancel = { swipeDx = 0f },
                    )
                },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(id.icon, if (dragging) colors.accent else colors.iconText, size = 20.dp)
            Spacer(Modifier.width(10.dp))
            Text(
                id.label,
                color = colors.bodyText,
                fontSize = 15.sp,
                fontWeight = if (dragging) FontWeight.SemiBold else FontWeight.Normal,
                modifier = Modifier.weight(1f),
            )
        }
        ReorderHandle(
            description = "拖动排序：${id.label}",
            onDragStart = onDragStart,
            onDrag = onDrag,
            onDragEnd = onDragEnd,
        )
    }
}

/** 两位数时间格式（摘要文案）。 */
private fun two(value: Int): String = value.toString().padStart(2, '0')
