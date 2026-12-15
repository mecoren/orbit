package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.HolidayService
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitSwitch
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.NumberPicker
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text

/** 设置总页：外观 / 组织 / 数据 / 关于四组。 */
@Composable
fun SettingsScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val settings = state.repo.settings
    val scope = rememberCoroutineScope()
    val holidayService = remember { HolidayService() }
    var bioTick by remember { mutableStateOf(0) }
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(title = "设置", subtitle = "循迹 · 本地优先")
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 8.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item(key = "appearance-group") {
                Column {
                    OrbitSectionLabel("外观与组织", modifier = Modifier.padding(start = 12.dp, bottom = 8.dp))
                    OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                        OrbitActionRow(OrbitIconName.sun, "外观", subtitle = "主题、字号、字重、强调色", onClick = { state.navigate(Screen.Appearance) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(OrbitIconName.tag, "标签管理", subtitle = "${state.repo.labels.size} 个标签", onClick = { state.navigate(Screen.Labels) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(OrbitIconName.fileText, "任务模板", subtitle = "${state.repo.templates.size} 个模板", onClick = { state.navigate(Screen.Templates) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(OrbitIconName.layoutGrid, "功能模块", subtitle = "底栏与「更多」的模块顺序", onClick = { state.navigate(Screen.NavModules) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.arrowUpDown,
                            "编辑操作",
                            subtitle = "快速添加工具栏与「更多」的档位顺序",
                            onClick = { state.navigate(Screen.QuickActions) },
                            trailing = null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.barChart3,
                            "诊断",
                            subtitle = "本地存储规模与运行时读数（只读）",
                            onClick = { state.navigate(Screen.Diagnostics) },
                            trailing = null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.archive,
                            "存储清理",
                            subtitle = "通知历史 / 节假日缓存 / 自动备份",
                            onClick = { state.navigate(Screen.StorageCleanup) },
                            trailing = null,
                        )
                    }
                }
            }
            item(key = "security-group") {
                Column {
                    OrbitSectionLabel("安全", modifier = Modifier.padding(start = 12.dp, bottom = 8.dp))
                    OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                        OrbitActionRow(
                            OrbitIconName.settings,
                            "本机加密",
                            subtitle = if (state.repo.encrypted) "已开启 · AES-256-GCM / PBKDF2 600k" else "未开启 · 数据以明文 JSON 保存",
                            onClick = {
                                showMasterPasswordSheet(
                                    state, overlay,
                                    if (state.repo.encrypted) PasswordMode.CHANGE else PasswordMode.ENABLE,
                                )
                            },
                            trailing = if (state.repo.encrypted) "已开启" else "开启",
                        )
                        if (state.repo.encrypted) {
                            OrbitDivider(Modifier.padding(start = 48.dp))
                            val bioOn = remember(bioTick) {
                                cn.wait.orbit.cmp.core.platform.BiometricVault.isEnabled()
                            }
                            if (cn.wait.orbit.cmp.core.platform.BiometricVault.hardwareAvailable) {
                                OrbitActionRow(
                                    OrbitIconName.checkCircle2,
                                    "指纹解锁",
                                    subtitle = if (bioOn) "已开启 · 启动时可用指纹代替主密码" else "使用系统指纹快速解锁",
                                    onClick = {
                                        if (bioOn) {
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
                                    trailing = if (bioOn) "已开启" else "开启",
                                )
                                OrbitDivider(Modifier.padding(start = 48.dp))
                            }
                            OrbitActionRow(
                                OrbitIconName.x,
                                "关闭本机加密",
                                subtitle = "需要主密码确认，数据回到明文",
                                danger = true,
                                onClick = { showMasterPasswordSheet(state, overlay, PasswordMode.DISABLE) },
                                trailing = null,
                            )
                        }
                    }
                }
            }
            item(key = "widget-group") {
                Column {
                    OrbitSectionLabel("桌面小组件", modifier = Modifier.padding(start = 12.dp, bottom = 8.dp))
                    OrbitCardBox {
                        Text(
                            "在桌面添加「循迹」小组件，不进应用即可勾掉今天截止或逾期的任务；" +
                                "勾选与完成语义一致（重复任务自动推进下一实例）。",
                            color = colors.secondaryText,
                            fontSize = 11.sp,
                        )
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OrbitTonalButton(
                                "刷新小组件",
                                onClick = {
                                    val snapshot = cn.wait.orbit.cmp.core.platform.WidgetSnapshotBuilder.build(
                                        tasks = state.repo.activeTasks,
                                        today = todayLocal().epochDay(),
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
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "小组件：桌面长按空白处 → 小工具 → 循迹；" +
                                "磁贴：下拉快捷设置面板编辑磁贴中添加「今日待办」。",
                            color = colors.deactivatedText,
                            fontSize = 10.sp,
                        )
                    }
                }
            }
            item(key = "data-group") {
                Column {
                    OrbitSectionLabel("数据", modifier = Modifier.padding(start = 12.dp, bottom = 8.dp))
                    OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                        OrbitActionRow(
                            OrbitIconName.settings,
                            "云同步",
                            subtitle = "WebDAV · 端到端加密（AES-256-GCM）",
                            onClick = { state.navigate(Screen.SyncSettings) },
                            trailing = if (state.repo.settings.syncConfig.lastSyncAt > 0) "已同步" else null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.layers2,
                            "冲突记录",
                            subtitle = "同步并发修改的本地留档",
                            onClick = { state.navigate(Screen.SyncConflicts) },
                            trailing = state.repo.countConflicts("unresolved").takeIf { it > 0 }?.let { "$it 条" },
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.fileText,
                            "备份与恢复",
                            subtitle = "JSON 全量 / CSV / ICS",
                            onClick = { state.navigate(Screen.Backup) },
                            trailing = null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.calendarCheck,
                            "节假日数据",
                            subtitle = "内置 2025–2026，可联网更新",
                            onClick = {
                                overlay.show {
                                    OrbitSheet(title = "节假日数据", subtitle = "自动更新与按年缓存", onDismiss = overlay::dismiss) {
                                        val years = state.repo.holidayYears()
                                        val today = cn.wait.orbit.cmp.core.time.todayLocal()
                                        var updating by remember { mutableStateOf<Int?>(null) }
                                        fun updateYear(year: Int) {
                                            if (updating != null) return
                                            updating = year
                                            scope.launch {
                                                val outcome = withContext(Dispatchers.Default) {
                                                    runCatching { holidayService.fetchYear(year) }
                                                }
                                                updating = null
                                                outcome.onSuccess {
                                                    state.repo.saveHolidays(it)
                                                    state.showToast("已更新 $year 年节假日 ${it.size} 天")
                                                }.onFailure {
                                                    state.showToast("更新失败：${it.message}")
                                                }
                                            }
                                        }
                                        Row(verticalAlignment = Alignment.CenterVertically) {
                                            Column(Modifier.weight(1f)) {
                                                Text("每月自动更新", color = colors.bodyText, fontSize = 13.sp)
                                                Text(
                                                    "打开日历时自动补当前年与次年；关闭后仅手动更新",
                                                    color = colors.secondaryText,
                                                    fontSize = 10.sp,
                                                )
                                            }
                                            OrbitSwitch(
                                                checked = state.repo.settings.holidayAutoEnabled,
                                                onCheckedChange = { value ->
                                                    state.repo.updateSettings { it.copy(holidayAutoEnabled = value) }
                                                    state.showToast(if (value) "已开启每月自动更新" else "已关闭每月自动更新")
                                                },
                                            )
                                        }
                                        Spacer(Modifier.height(8.dp))
                                        Text(
                                            if (years.isEmpty()) "暂无缓存" else
                                                "已缓存 ${years.size} 年：" + years.sorted().joinToString(" / "),
                                            color = colors.secondaryText,
                                            fontSize = 12.sp,
                                        )
                                        Spacer(Modifier.height(8.dp))
                                        cn.wait.orbit.cmp.ui.components.OrbitTonalButton(
                                            if (updating == today.year || updating == today.year + 1) "更新中…" else "更新 ${today.year} 与 ${today.year + 1} 年",
                                            onClick = {
                                                updateYear(if (today.month.number == 12) today.year + 1 else today.year)
                                            },
                                            modifier = Modifier.fillMaxWidth(),
                                            enabled = updating == null,
                                        )
                                        Spacer(Modifier.height(10.dp))
                                        Text("按年份补更（2013 – ${today.year + 1}）", color = colors.bodyText, fontSize = 12.sp)
                                        Spacer(Modifier.height(6.dp))
                                        Row(
                                            modifier = Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()),
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            (2013..today.year + 1).forEach { year ->
                                                OrbitChip(
                                                    if (updating == year) "$year…" else "$year",
                                                    year in years,
                                                    onClick = { updateYear(year) },
                                                )
                                            }
                                        }
                                        Spacer(Modifier.height(10.dp))
                                        Text(
                                            "数据源：NateScarlet/holiday-cn（国务院公告整理）；缓存只存本机，不进云同步。",
                                            color = colors.deactivatedText,
                                            fontSize = 10.sp,
                                        )
                                    }
                                }
                            },
                            trailing = "${state.repo.holidayYears().size} 年",
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.archive,
                            "回收站保留时间",
                            subtitle = "到期自动清理",
                            onClick = {
                                val options = listOf(0, 7, 14, 30, 60, 90)
                                showSelectSheet(
                                    overlay,
                                    "回收站保留时间",
                                    options.map { if (it == 0) "永久保留" else "$it 天" },
                                    options.indexOf(settings.trashRetentionDays).coerceAtLeast(0),
                                ) { index ->
                                    state.repo.updateSettings { it.copy(trashRetentionDays = options[index]) }
                                }
                            },
                            trailing = if (settings.trashRetentionDays <= 0) "永久" else "${settings.trashRetentionDays} 天",
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.trash2,
                            "立即清理过期任务",
                            subtitle = if (settings.trashRetentionDays <= 0) "当前为永久保留，无需清理" else "按保留时间清理回收站",
                            onClick = {
                                val count = state.repo.purgeExpired()
                                state.showToast(if (count > 0) "已清理 $count 项过期任务" else "没有过期任务")
                            },
                            trailing = null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.trash2,
                            "清空回收站",
                            subtitle = "${state.repo.trashTasks.size} 项待清理",
                            onClick = {
                                if (state.repo.trashTasks.isEmpty()) {
                                    state.showToast("回收站已经是空的")
                                } else {
                                    showConfirm(overlay, "清空回收站", "将彻底删除 ${state.repo.trashTasks.size} 项任务，无法恢复。", "清空", true) {
                                        val before = state.repo.data
                                        val count = state.repo.emptyTrash()
                                        state.showToast("已清空 $count 项", "撤销") { state.repo.restore(before) }
                                    }
                                }
                            },
                            trailing = null,
                        )
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(
                            OrbitIconName.archive,
                            "恢复示例数据",
                            subtitle = "清空当前数据并重新生成演示内容",
                            danger = true,
                            onClick = {
                                showConfirm(overlay, "恢复示例数据", "当前本机数据将被演示数据覆盖，此操作不可撤销。", "覆盖", true) {
                                    state.repo.resetToSeed()
                                    state.showToast("已恢复示例数据")
                                }
                            },
                            trailing = null,
                        )
                    }
                }
            }
            item(key = "about-group") {
                Column {
                    OrbitSectionLabel("关于", modifier = Modifier.padding(start = 12.dp, bottom = 8.dp))
                    OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                        OrbitActionRow(OrbitIconName.settings, "关于循迹", subtitle = "版本 ${cn.wait.orbit.cmp.BuildInfo.VERSION} · Compose Multiplatform", onClick = { state.navigate(Screen.About) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(OrbitIconName.bell, "通知历史", subtitle = "查看提醒与通知记录", onClick = { state.navigate(Screen.NotificationHistory) }, trailing = null)
                        OrbitDivider(Modifier.padding(start = 48.dp))
                        OrbitActionRow(OrbitIconName.sun, "每日摘要", subtitle = if (state.repo.settings.digestEnabled) {
                            "每天 ${two(state.repo.settings.digestHour)}:${two(state.repo.settings.digestMinute)} · " +
                                cn.wait.orbit.cmp.data.DigestLogic.body(state.repo.activeTasks, todayLocal().epochDay())
                        } else {
                            "关闭"
                        }, onClick = { showDigestEditor(state, overlay) }, trailing = null)
                    }
                }
            }
        }
    }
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
                cn.wait.orbit.cmp.data.DigestLogic.body(state.repo.activeTasks, todayLocal().epochDay()),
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

/** 外观：主题三态 / 字号 / 字重 / 强调色。 */
@Composable
fun AppearanceScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val settings = state.repo.settings
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(title = "外观", onBack = { state.back() })
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item(key = "theme") {
                OrbitCardBox {
                    Text("主题模式", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.padding(top = 8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(ThemeMode.SYSTEM to "跟随系统", ThemeMode.LIGHT to "浅色", ThemeMode.DARK to "深色").forEach { (mode, label) ->
                            OrbitChip(label, settings.themeMode == mode, onClick = {
                                state.repo.updateSettings { it.copy(themeMode = mode) }
                            })
                        }
                    }
                }
            }
            item(key = "font") {
                OrbitCardBox {
                    Text("字号", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.padding(top = 8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(0.9f to "小", 1.0f to "标准", 1.15f to "大").forEach { (scale, label) ->
                            OrbitChip(label, settings.fontScale == scale, onClick = {
                                state.repo.updateSettings { it.copy(fontScale = scale) }
                            })
                        }
                    }
                    Spacer(Modifier.padding(top = 14.dp))
                    Text("字重", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.padding(top = 8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(400 to "常规", 500 to "中等", 600 to "加粗").forEach { (weight, label) ->
                            OrbitChip(label, settings.fontWeight == weight, onClick = {
                                state.repo.updateSettings { it.copy(fontWeight = weight) }
                            })
                        }
                    }
                }
            }
            item(key = "accent") {
                OrbitCardBox {
                    Text("强调色", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Text("只影响主按钮与选中态，不影响待办模块蓝", color = colors.secondaryText, fontSize = 11.sp)
                    Spacer(Modifier.padding(top = 10.dp))
                    ColorSwatchRow(settings.accentHex, allowCustom = true) { hex ->
                        state.repo.updateSettings { it.copy(accentHex = hex) }
                    }
                }
            }
            item(key = "reset") {
                OrbitTonalButton(
                    "恢复默认外观",
                    onClick = {
                        state.repo.updateSettings {
                            it.copy(themeMode = ThemeMode.SYSTEM, fontScale = 1f, fontWeight = 400, accentHex = "#4E8CFF")
                        }
                        state.showToast("已恢复默认外观")
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }
}

val AccentPalette = listOf(
    "#4E8CFF", "#3B82F6", "#8B5CF6", "#EC4899", "#EF4444", "#F97316",
    "#F59E0B", "#22C55E", "#14B8A6", "#06B6D4", "#6366F1", "#6B7280",
)

@Composable
fun ColorSwatchRow(selected: String, allowCustom: Boolean = false, onSelect: (String) -> Unit) {
    var customOpen by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AccentPalette.forEach { hex ->
                val color = hexColor(hex)
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(color)
                        .then(if (selected == hex) Modifier.border(2.dp, OrbitTheme.colors.titleText, CircleShape) else Modifier)
                        .clickable { onSelect(hex) },
                    contentAlignment = Alignment.Center,
                ) {
                    if (selected == hex) {
                        OrbitIcon(OrbitIconName.check, Color.White, size = 14.dp, strokeWidth = 3f)
                    }
                }
            }
            if (allowCustom) {
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(OrbitTheme.colors.surfaceSecondary)
                        .border(1.dp, OrbitTheme.colors.divider, CircleShape)
                        .clickable { customOpen = !customOpen },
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

/** 标签管理：新建/编辑（名称+色板）/删除。 */
@Composable
fun LabelManagerScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "标签管理",
            subtitle = "${state.repo.labels.size} 个标签",
            onBack = { state.back() },
            actions = {
                OrbitIconButton(OrbitIconName.plus, "新建标签", onClick = { showLabelEditor(state, overlay, null) })
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (state.repo.labels.isEmpty()) {
                item { OrbitEmptyState(OrbitIconName.tag, "还没有标签", "点击右上角 + 新建") }
            }
            state.repo.labels.forEach { label ->
                item(key = label.id) {
                    OrbitCardBox(padding = PaddingValues(14.dp), onClick = { showLabelEditor(state, overlay, label.id) }) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(12.dp).clip(CircleShape).background(hexColor(label.hexColor)))
                            Spacer(Modifier.width(12.dp))
                            Text(label.title, color = colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
                            Text(
                                "${state.repo.activeTasks.count { label.id in it.labelIds }} 项",
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                            )
                            Spacer(Modifier.width(6.dp))
                            OrbitIcon(OrbitIconName.chevronRight, colors.deactivatedText, size = 16.dp)
                        }
                    }
                }
            }
        }
    }
}

private fun showLabelEditor(
    state: OrbitAppState,
    overlay: cn.wait.orbit.cmp.ui.components.OrbitOverlayState,
    labelId: Long?,
) {
    val existing = labelId?.let { id -> state.repo.labels.firstOrNull { it.id == id } }
    overlay.show {
        var name by remember { mutableStateOf(existing?.title ?: "") }
        var colorHex by remember { mutableStateOf(existing?.hexColor ?: AccentPalette[1]) }
        OrbitSheet(title = if (existing == null) "新建标签" else "编辑标签", onDismiss = overlay::dismiss) {
            OrbitTextField(name, { name = it }, "标签名称")
            Spacer(Modifier.padding(top = 12.dp))
            ColorSwatchRow(colorHex) { colorHex = it }
            Spacer(Modifier.padding(top = 16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (existing != null) {
                    OrbitTonalButton("删除", onClick = {
                        showConfirm(overlay, "删除标签", "标签会从所有任务上移除，任务本身不受影响。", "删除", true) {
                            state.repo.deleteLabel(existing.id)
                            overlay.dismiss()
                        }
                    }, modifier = Modifier.weight(1f))
                } else {
                    OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                }
                OrbitPrimaryButton(
                    "保存",
                    onClick = {
                        if (existing == null) {
                            state.repo.createLabel(name, colorHex)
                        } else {
                            state.repo.updateLabel(existing.id, name, colorHex)
                        }
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                    enabled = name.isNotBlank(),
                )
            }
        }
    }
}

/** 任务模板：列表 + 新建/编辑（名称/标题/备注/优先级/截止偏移/子任务）。 */
@Composable
fun TemplateManagerScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "任务模板",
            subtitle = "${state.repo.templates.size} 个模板 · 点击套用 / 铅笔编辑",
            onBack = { state.back() },
            actions = {
                OrbitIconButton(OrbitIconName.plus, "新建模板", onClick = { showTemplateEditor(state, overlay) })
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (state.repo.templates.isEmpty()) {
                item { OrbitEmptyState(OrbitIconName.fileText, "还没有模板", "把常用任务存成模板，长按 FAB 一键新建") }
            }
            state.repo.templates.forEach { template ->
                item(key = template.id) {
                    OrbitCardBox(padding = PaddingValues(14.dp), onClick = {
                        cn.wait.orbit.cmp.ui.sheets.showQuickAddFromTemplate(state, overlay, template)
                    }) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(template.name, color = colors.bodyText, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                                Text(
                                    buildList {
                                        add(template.title)
                                        add("P${template.priority}")
                                        add(template.dueOffsetDays?.let { "今天+$it" } ?: "无日期")
                                        if (!template.notes.isNullOrBlank()) add("备注")
                                        if (template.subtaskTitles.isNotEmpty()) add("${template.subtaskTitles.size} 子任务")
                                    }.joinToString(" · "),
                                    color = colors.secondaryText,
                                    fontSize = 11.sp,
                                )
                            }
                            OrbitIconButton(OrbitIconName.pencil, "编辑模板", onClick = {
                                showTemplateEditor(state, overlay, template)
                            }, size = 16.dp)
                            OrbitIconButton(OrbitIconName.trash2, "删除模板", onClick = {
                                showConfirm(overlay, "删除模板", "确定删除「${template.name}」？", "删除", true) {
                                    state.repo.deleteTemplate(template.id)
                                }
                            }, size = 16.dp)
                        }
                    }
                }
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
        var priority by remember { mutableStateOf(existing?.priority ?: 0) }
        var offset by remember { mutableStateOf(existing?.dueOffsetDays) }
        OrbitSheet(title = if (existing == null) "新建模板" else "编辑模板", onDismiss = overlay::dismiss) {
            OrbitTextField(name, { name = it }, "模板名称（如：周报）")
            Spacer(Modifier.padding(top = 8.dp))
            OrbitTextField(title, { title = it }, "任务标题（如：写周报）")
            Spacer(Modifier.padding(top = 8.dp))
            OrbitTextField(
                notes,
                { notes = it },
                "备注（可选，套用时预填任务描述）",
                singleLine = false,
                minLines = 2,
                maxLines = 4,
            )
            Spacer(Modifier.padding(top = 8.dp))
            OrbitTextField(
                subtasks,
                { subtasks = it },
                "子任务（每行一条，可选）",
                singleLine = false,
                minLines = 2,
                maxLines = 4,
            )
            Spacer(Modifier.padding(top = 12.dp))
            Text("优先级", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                (0..5).forEach { level ->
                    OrbitChip(
                        if (level == 0) "无" else "P$level",
                        priority == level,
                        onClick = { priority = level },
                        dotColor = hexColor(Priority.color(level)),
                    )
                }
            }
            Spacer(Modifier.padding(top = 12.dp))
            Text("截止偏移", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(null to "不设置", 0 to "今天", 1 to "明天", 7 to "下周").forEach { (days, label) ->
                    OrbitChip(label, offset == days, onClick = { offset = days })
                }
            }
            Spacer(Modifier.padding(top = 16.dp))
            OrbitPrimaryButton(
                if (existing == null) "保存模板" else "保存修改",
                onClick = {
                    val payload = TaskTemplate(
                        id = existing?.id ?: 0,
                        name = name.ifBlank { title },
                        title = title.ifBlank { name },
                        priority = priority,
                        dueOffsetDays = offset,
                        notes = notes.ifBlank { null },
                        subtaskTitles = subtasks.lines().filter { it.isNotBlank() },
                        projectId = existing?.projectId,
                        labelIds = existing?.labelIds ?: emptyList(),
                    )
                    if (existing == null) {
                        state.repo.createTemplate(payload)
                    } else {
                        state.repo.updateTemplate(existing.id) { payload }
                    }
                    overlay.dismiss()
                },
                modifier = Modifier.fillMaxWidth(),
                enabled = name.isNotBlank() && title.isNotBlank(),
            )
        }
    }
}

/** 功能模块：启用列表排序/停用，停用列表启用。 */
@Composable
fun NavModulesScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val enabled = state.repo.settings.enabledModules
    val disabled = NavModule.entries.filter { it !in enabled }
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "功能模块",
            subtitle = "底栏显示前 ${minOf(4, enabled.size)} 个 · 其余进「更多」",
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "enabled-label") { OrbitSectionLabel("已启用 ${enabled.size}") }
            items(enabled.size, key = { "e-$it" }) { index ->
                val module = enabled[index]
                OrbitCardBox(padding = PaddingValues(horizontal = 8.dp, vertical = 4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            "${index + 1}",
                            color = colors.deactivatedText,
                            fontSize = 12.sp,
                            modifier = Modifier.width(20.dp).padding(start = 4.dp),
                        )
                        OrbitIcon(module.icon, colors.iconText, size = 20.dp)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text(module.label, color = colors.bodyText, fontSize = 15.sp)
                            Text(module.description, color = colors.secondaryText, fontSize = 11.sp)
                        }
                        if (index > 0) {
                            OrbitIconButton(OrbitIconName.chevronLeft, "上移", onClick = {
                                val next = enabled.toMutableList().apply { add(index - 1, removeAt(index)) }
                                state.updateEnabledModules(next)
                            }, size = 16.dp)
                        }
                        if (index < enabled.lastIndex) {
                            OrbitIconButton(OrbitIconName.chevronRight, "下移", onClick = {
                                val next = enabled.toMutableList().apply { add(index + 1, removeAt(index)) }
                                state.updateEnabledModules(next)
                            }, size = 16.dp)
                        }
                        OrbitIconButton(OrbitIconName.x, "停用", onClick = {
                            if (enabled.size <= 1) {
                                state.showToast("至少保留一个模块")
                            } else {
                                state.updateEnabledModules(enabled - module)
                            }
                        }, size = 16.dp)
                    }
                }
            }
            item(key = "disabled-label") { OrbitSectionLabel("未启用 ${disabled.size}") }
            items(disabled.size, key = { "d-$it" }) { index ->
                val module = disabled[index]
                OrbitCardBox(padding = PaddingValues(horizontal = 8.dp, vertical = 4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        OrbitIcon(module.icon, colors.deactivatedText, size = 20.dp)
                        Spacer(Modifier.width(10.dp))
                        Column(Modifier.weight(1f)) {
                            Text(module.label, color = colors.secondaryText, fontSize = 15.sp)
                            Text(module.description, color = colors.deactivatedText, fontSize = 11.sp)
                        }
                        OrbitIconButton(OrbitIconName.plus, "启用", onClick = {
                            state.updateEnabledModules(enabled + module)
                        }, size = 18.dp)
                    }
                }
            }
        }
    }
}

/** 关于：版本、检查更新、更新日志、开源组件/许可入口。 */
@Composable
fun AboutScreen(state: OrbitAppState) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val scope = rememberCoroutineScope()
    var checkingUpdate by remember { mutableStateOf(false) }
    var downloadProgress by remember { mutableStateOf<Float?>(null) }
    var downloadVersion by remember { mutableStateOf("") }
    var downloadJob by remember { mutableStateOf<Job?>(null) }
    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(title = "关于", onBack = { state.back() })
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "brand") {
                OrbitCardBox {
                    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(
                            modifier = Modifier.size(64.dp).clip(RoundedCornerShape(18.dp)).background(colors.accent),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("循", color = Color.White, fontSize = 30.sp, fontWeight = FontWeight.Bold)
                        }
                        Spacer(Modifier.padding(top = 10.dp))
                        Text("循迹 Orbit", color = colors.titleText, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                        Text(
                            "版本 ${cn.wait.orbit.cmp.BuildInfo.VERSION} (${cn.wait.orbit.cmp.BuildInfo.VERSION_CODE}) · Compose Multiplatform",
                            color = colors.secondaryText,
                            fontSize = 12.sp,
                        )
                        Spacer(Modifier.padding(top = 6.dp))
                        Text(
                            "本地优先的待办管理：项目 / 任务 / 子任务 / 标签 / 提醒，无账号、无遥测。",
                            color = colors.secondaryText,
                            fontSize = 12.sp,
                        )
                    }
                }
            }
            item(key = "rows") {
                OrbitCardBox(padding = PaddingValues(vertical = 4.dp)) {
                    OrbitActionRow(OrbitIconName.arrowUpDown, "检查更新", onClick = {
                        if (checkingUpdate) return@OrbitActionRow
                        checkingUpdate = true
                        scope.launch {
                            try {
                                val info = withContext(Dispatchers.IO) {
                                    cn.wait.orbit.cmp.data.UpdateService.checkLatest()
                                }
                                val current = cn.wait.orbit.cmp.BuildInfo.VERSION
                                if (!cn.wait.orbit.cmp.data.UpdateService.isNewerVersion(info.version, current)) {
                                    state.showToast("已是最新版本（$current）")
                                    return@launch
                                }
                                showConfirm(
                                    overlay,
                                    "发现新版本 ${info.version}",
                                    buildString {
                                        append("当前 $current → ${info.version}。")
                                        info.notes?.takeIf { it.isNotBlank() }?.let {
                                            append("\n\n")
                                            append(it.take(180))
                                        }
                                        append("\n\n下载完成后将调起系统安装器。")
                                    },
                                    "下载并安装",
                                ) {
                                    downloadProgress = 0f
                                    downloadVersion = info.version
                                    downloadJob = scope.launch {
                                        try {
                                            if (!cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.canInstallPackages()) {
                                                showConfirm(
                                                    overlay,
                                                    "需要安装权限",
                                                    "请允许「循迹」安装未知应用，返回本页后重新检查更新。",
                                                    "去设置",
                                                ) {
                                                    cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openInstallPermissionSettings()
                                                }
                                                return@launch
                                            }
                                            val path = withContext(Dispatchers.IO) {
                                                cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.downloadApk(
                                                    info.apkUrl,
                                                    info.version,
                                                ) { received, total ->
                                                    downloadProgress = if (total > 0) {
                                                        (received.toFloat() / total).coerceIn(0f, 1f)
                                                    } else {
                                                        null
                                                    }
                                                }
                                            }
                                            if (cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.installApk(path)) {
                                                state.showToast("已调起系统安装器")
                                            } else {
                                                state.showToast("安装器启动失败，请到发布页手动安装")
                                                cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(info.downloadUrl)
                                            }
                                        } catch (e: CancellationException) {
                                            state.showToast("已取消下载")
                                        } catch (e: Exception) {
                                            state.showToast("更新失败：${e.message ?: "未知错误"}")
                                            cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(info.downloadUrl)
                                        } finally {
                                            downloadProgress = null
                                            downloadJob = null
                                        }
                                    }
                                }
                            } catch (e: Exception) {
                                showConfirm(
                                    overlay,
                                    "检查更新失败",
                                    "网络不可用或发布清单暂不可达，可前往发布页手动查看。",
                                    "打开发布页",
                                ) {
                                    cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform.openReleasePage(
                                        cn.wait.orbit.cmp.data.UpdateService.RELEASES_PAGE_URL,
                                    )
                                }
                            } finally {
                                checkingUpdate = false
                            }
                        }
                    }, trailing = if (checkingUpdate) "检查中…" else "v${cn.wait.orbit.cmp.BuildInfo.VERSION}")
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(OrbitIconName.fileText, "更新日志", onClick = {
                        state.navigate(Screen.Changelog)
                    }, trailing = "v${cn.wait.orbit.cmp.BuildInfo.VERSION}")
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(OrbitIconName.layers2, "开源组件", onClick = {
                        state.navigate(Screen.OssComponents)
                    }, trailing = "${cn.wait.orbit.cmp.data.AboutContent.components.size} 项")
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(OrbitIconName.settings, "开源许可", onClick = {
                        state.navigate(Screen.Licenses)
                    }, trailing = null)
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(OrbitIconName.settings, "隐私说明", onClick = {
                        state.showToast("数据仅存本机，无遥测与账号")
                    }, trailing = null)
                }
            }
            if (downloadProgress != null) {
                item(key = "update-download") {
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
    }
}

/** 通知历史：本地轨迹（到期/推迟/完成/跳过）+ 类型筛选 + 分页 + 清空 + 提醒总开关。 */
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
    val kinds = listOf(
        null to "全部",
        "reminder_due" to "到期",
        "snooze" to "推迟",
        "complete" to "完成",
        "boot_skip" to "跳过",
    )

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "通知历史",
            subtitle = "$total 条本地记录 · 不同步",
            onBack = { state.back() },
            actions = {
                if (total > 0) {
                    OrbitIconButton(OrbitIconName.trash2, "清空通知历史", onClick = {
                        showConfirm(overlay, "清空通知历史", "将删除全部本地通知历史（不同步，不可恢复）。", "清空", true) {
                            val count = state.repo.clearNotificationLog()
                            state.showToast("已清空 $count 条")
                        }
                    })
                }
            },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "switch") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("到期提醒", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                            Text("关闭后仅记历史，不弹窗", color = colors.secondaryText, fontSize = 11.sp)
                        }
                        OrbitSwitch(checked = enabled, onCheckedChange = { value ->
                            state.repo.updateSettings { it.copy(notificationEnabled = value) }
                            if (value) {
                                val now = kotlin.time.Clock.System.now().toEpochMilliseconds()
                                cn.wait.orbit.cmp.core.platform.ReminderPlatform.rescheduleAll(
                                    state.repo.activeTasks.flatMap { task ->
                                        task.reminders.filter { !it.notified && it.remindAt > now }.map {
                                            cn.wait.orbit.cmp.core.platform.ReminderSchedule(
                                                it.id, task.id, it.remindAt, task.title, "提醒时间到",
                                            )
                                        }
                                    },
                                )
                            } else {
                                cn.wait.orbit.cmp.core.platform.ReminderPlatform.cancelAll()
                            }
                            state.showToast(if (value) "提醒已开启" else "提醒已关闭（仅记历史）")
                        })
                    }
                }
            }
            item(key = "interval") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("持续提醒默认间隔", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                cn.wait.orbit.cmp.data.ConstantInterval.label(state.repo.settings.reminderIntervalMs),
                                color = colors.secondaryText,
                                fontSize = 11.sp,
                            )
                        }
                        cn.wait.orbit.cmp.ui.components.OrbitTonalButton("更改", onClick = {
                            cn.wait.orbit.cmp.ui.sheets.showConstantIntervalSheet(
                                overlay,
                                currentMs = state.repo.settings.reminderIntervalMs,
                                isConstant = true,
                            ) { _, interval ->
                                state.repo.updateSettings { it.copy(reminderIntervalMs = interval) }
                                state.showToast("默认间隔已更新")
                            }
                        })
                    }
                }
            }
            item(key = "filter") {
                OrbitCardBox {
                    OrbitSectionLabel("类型")
                    Spacer(Modifier.height(8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        kinds.forEach { (value, label) ->
                            OrbitChip(label, kind == value, onClick = {
                                kind = value
                                limit = 50
                            })
                        }
                    }
                }
            }
            if (rows.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(
                        OrbitIconName.bell,
                        "暂无通知历史",
                        "到期提醒触发后会记录在这里；关闭提醒后仍会留痕",
                    )
                }
            }
            rows.forEach { entry ->
                item(key = "log-${entry.id}") {
                    OrbitCardBox(
                        padding = PaddingValues(12.dp),
                        background = colors.surfaceSecondary,
                        border = false,
                        onClick = {
                            if (entry.taskId > 0 && state.repo.task(entry.taskId) != null) state.openTask(entry.taskId)
                        },
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(colors.surface)
                                    .padding(horizontal = 8.dp, vertical = 2.dp),
                            ) {
                                Text(notificationKindLabel(entry.kind), color = colors.secondaryText, fontSize = 11.sp)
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
                            cn.wait.orbit.cmp.core.time.formatReminderAt(entry.createdAt),
                            color = colors.secondaryText,
                            fontSize = 11.sp,
                        )
                    }
                }
            }
            if (rows.size >= limit && limit < 200) {
                item(key = "more") {
                    OrbitTonalButton("加载更多", onClick = { limit = (limit + 50).coerceAtMost(200) }, modifier = Modifier.fillMaxWidth())
                }
            }
        }
    }
}

private fun notificationKindLabel(kind: String): String = when (kind) {
    "reminder_due" -> "到期"
    "snooze" -> "推迟"
    "complete" -> "完成"
    "boot_skip" -> "跳过"
    else -> kind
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
                OrbitTextField(oldPassword, { oldPassword = it }, "当前主密码", password = true)
                Spacer(Modifier.height(10.dp))
            }
            if (mode != PasswordMode.DISABLE) {
                OrbitTextField(newPassword, { newPassword = it }, "新主密码（至少 6 位）", password = true)
                Spacer(Modifier.height(10.dp))
                OrbitTextField(confirmPassword, { confirmPassword = it }, "再次输入新主密码", password = true)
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
 * 编辑操作（快速添加快捷档配置）：预览行 + 工具栏/更多两张卡。
 *
 * 对齐 Flutter `/settings/quick-actions` 的信息结构；交互用上移/下移与
 * 跨段按钮完成同样的排序/换段（拖拽手势见 docs/PARITY 登记项）。
 */
@Composable
fun QuickActionsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val (enabled, hidden) = state.repo.quickActions()

    fun persist(on: List<cn.wait.orbit.cmp.data.QuickActionId>, off: List<cn.wait.orbit.cmp.data.QuickActionId>) {
        state.repo.setQuickActions(on, off)
    }

    Column(modifier = Modifier.fillMaxSize()) {
        OrbitPageHeader(
            title = "编辑操作",
            subtitle = "快速添加工具栏 · 点开即见 ${enabled.size} 档",
            onBack = { state.back() },
        )
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "preview") {
                OrbitCardBox {
                    Text("预览", color = colors.secondaryText, fontSize = 12.sp)
                    Spacer(Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        enabled.forEach { id ->
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                OrbitIcon(id.icon, colors.accent, size = 22.dp)
                                Spacer(Modifier.height(4.dp))
                                Text(id.label, color = colors.secondaryText, fontSize = 10.sp)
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
            }
            item(key = "enabled-label") { OrbitSectionLabel("工具栏") }
            item(key = "enabled") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    enabled.forEachIndexed { index, id ->
                        QuickActionPrefRow(
                            id = id,
                            canUp = index > 0,
                            canDown = index < enabled.lastIndex,
                            moveLabel = "收进更多",
                            onUp = { persist(cn.wait.orbit.cmp.data.QuickActions.reorderWithin(enabled, index, index - 1), hidden) },
                            onDown = { persist(cn.wait.orbit.cmp.data.QuickActions.reorderWithin(enabled, index, index + 1), hidden) },
                            onMove = {
                                val (on, off) = cn.wait.orbit.cmp.data.QuickActions.move(id, false, enabled, hidden)
                                persist(on, off)
                            },
                        )
                        if (index != enabled.lastIndex) OrbitDivider(Modifier.padding(start = 48.dp))
                    }
                    if (enabled.isEmpty()) {
                        Text("暂无直显档位，全部收在「更多」", color = colors.deactivatedText, fontSize = 12.sp, modifier = Modifier.padding(12.dp))
                    }
                }
            }
            item(key = "hidden-label") { OrbitSectionLabel("更多") }
            item(key = "hidden") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    hidden.forEachIndexed { index, id ->
                        QuickActionPrefRow(
                            id = id,
                            canUp = index > 0,
                            canDown = index < hidden.lastIndex,
                            moveLabel = "放回工具栏",
                            onUp = { persist(enabled, cn.wait.orbit.cmp.data.QuickActions.reorderWithin(hidden, index, index - 1)) },
                            onDown = { persist(enabled, cn.wait.orbit.cmp.data.QuickActions.reorderWithin(hidden, index, index + 1)) },
                            onMove = {
                                val (on, off) = cn.wait.orbit.cmp.data.QuickActions.move(id, true, enabled, hidden)
                                persist(on, off)
                            },
                        )
                        if (index != hidden.lastIndex) OrbitDivider(Modifier.padding(start = 48.dp))
                    }
                }
            }
        }
    }
}

@Composable
private fun QuickActionPrefRow(
    id: cn.wait.orbit.cmp.data.QuickActionId,
    canUp: Boolean,
    canDown: Boolean,
    moveLabel: String,
    onUp: () -> Unit,
    onDown: () -> Unit,
    onMove: () -> Unit,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(id.icon, colors.iconText, size = 20.dp)
        Spacer(Modifier.width(12.dp))
        Text(id.label, color = colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
        if (canUp) OrbitChip("上移", false, onClick = onUp)
        if (canDown) {
            Spacer(Modifier.width(6.dp))
            OrbitChip("下移", false, onClick = onDown)
        }
        Spacer(Modifier.width(6.dp))
        OrbitChip(moveLabel, false, onClick = onMove)
    }
}


/** 两位数时间格式（摘要文案）。 */
private fun two(value: Int): String = value.toString().padStart(2, '0')
