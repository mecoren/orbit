package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.TextInputPolicy
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCheckChoice
import cn.wait.orbit.cmp.ui.components.OrbitCheckboxList
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitChoice
import cn.wait.orbit.cmp.ui.components.OrbitChoiceList
import cn.wait.orbit.cmp.ui.components.OrbitConfirmSheet
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitInfoRow
import cn.wait.orbit.cmp.ui.components.OrbitMonthGrid
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitOptionList
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.TimePresetRow
import cn.wait.orbit.cmp.ui.components.colorToHex
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlin.time.Clock
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import top.yukonga.miuix.kmp.basic.ColorPicker
import top.yukonga.miuix.kmp.basic.Text

// ── 通用弹层 ─────────────────────────────────────────────

fun showConfirm(
    overlay: OrbitOverlayState,
    title: String,
    message: String,
    confirmLabel: String = "确认",
    destructive: Boolean = false,
    holdSeconds: Int = 0,
    cancelLabel: String? = "取消",
    onConfirm: () -> Unit,
) {
    overlay.show {
        OrbitConfirmSheet(
            title = title,
            message = message,
            confirmLabel = confirmLabel,
            cancelLabel = cancelLabel,
            destructive = destructive,
            holdSeconds = holdSeconds,
            onConfirm = onConfirm,
            onDismiss = overlay::dismiss,
        )
    }
}

fun showTextInputSheet(
    overlay: OrbitOverlayState,
    title: String,
    initial: String,
    placeholder: String,
    multiline: Boolean = false,
    password: Boolean = false,
    maxLength: Int = TextInputPolicy.MAX_LENGTH,
    onSave: (String) -> Unit,
) {
    overlay.show {
        var text by remember { mutableStateOf(TextInputPolicy.limit(initial, maxLength)) }
        var submitted by remember { mutableStateOf(false) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        val submit: () -> Unit = {
            if (!submitted && text.isNotBlank()) {
                submitted = true
                overlay.dismiss()
                onSave(TextInputPolicy.limit(text, maxLength))
            }
        }
        OrbitSheet(title = title, onDismiss = overlay::dismiss) {
            OrbitTextField(
                value = text,
                onValueChange = { text = TextInputPolicy.limit(it, maxLength) },
                placeholder = placeholder,
                modifier =
                    Modifier.onPreviewKeyEvent { event ->
                        val submitKey =
                            event.type == KeyEventType.KeyDown &&
                                (event.key == Key.Enter || event.key == Key.NumPadEnter)
                        if (TextInputPolicy.isSubmitShortcut(event.isCtrlPressed || event.isMetaPressed, submitKey)) {
                            submit()
                            true
                        } else {
                            false
                        }
                    },
                singleLine = !multiline,
                minLines = if (multiline) 4 else 1,
                maxLines = if (multiline) 8 else 1,
                focusRequester = focus,
                password = password,
            )
            if (multiline) {
                Text(
                    "${text.length}/$maxLength",
                    color = OrbitTheme.colors.secondaryText,
                    fontSize = 11.sp,
                    modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                    textAlign = androidx.compose.ui.text.style.TextAlign.End,
                )
            }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                )
                OrbitPrimaryButton(
                    "保存",
                    onClick = submit,
                    modifier = Modifier.weight(1f),
                    enabled = text.isNotBlank() && !submitted,
                )
            }
        }
    }
}

fun showSelectSheet(
    overlay: OrbitOverlayState,
    title: String,
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
) {
    overlay.show {
        OrbitSheet(title = title, onDismiss = overlay::dismiss) {
            OrbitOptionList(options.mapIndexed { index, s -> s to (index == selectedIndex) }) { index ->
                overlay.dismiss()
                onSelect(index)
            }
        }
    }
}

/**
 * 自定义取色弹层（对齐 Flutter `showOrbitColorPickerSheet`）：
 * HEX 文本输入（`#RRGGBB`，兼容 3 位缩写）与 Miuix HSV 取色双向同步，确认才回传。
 */
fun showColorPickerSheet(
    overlay: OrbitOverlayState,
    initialHex: String,
    onConfirm: (String) -> Unit,
) {
    overlay.show {
        var submitted by remember { mutableStateOf(false) }
        var color by remember { mutableStateOf(hexColor(initialHex)) }
        var text by remember { mutableStateOf(colorToHex(hexColor(initialHex))) }
        OrbitSheet(title = "自定义颜色", onDismiss = { if (!submitted) overlay.dismiss() }) {
            OrbitTextField(
                value = text,
                onValueChange = { raw ->
                    text = raw
                    parseHexColor(raw)?.let { color = it }
                },
                placeholder = "HEX 色值（#RRGGBB）",
                singleLine = true,
            )
            Spacer(Modifier.height(12.dp))
            ColorPicker(
                color = color,
                onColorChanged = {
                    color = it
                    text = colorToHex(it)
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
                OrbitPrimaryButton(
                    "确定",
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        submitted = true
                        overlay.dismiss()
                        onConfirm(colorToHex(color))
                    },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
            }
        }
    }
}

private fun parseHexColor(raw: String): Color? {
    var s = raw.trim().removePrefix("#")
    if (s.length == 3) s = s.map { "$it$it" }.joinToString("")
    if (s.length != 6 || s.any { it.digitToIntOrNull(16) == null }) return null
    return hexColor(s)
}

/**
 * 同步口令输入（1–3 个密码字段，对齐 Flutter showPasswordSheet）。
 *
 * 密码不落页面内联表单：一次性抽屉收齐后回调 values（调用方校验长度/一致），
 * 抽屉本身不判对错，避免错误提示一闪而过。
 */
fun showPasswordSheet(
    overlay: OrbitOverlayState,
    title: String,
    message: String,
    labels: List<String>,
    confirmLabel: String,
    onConfirm: (List<String>) -> Unit,
) {
    overlay.show {
        val values = remember { labels.map { mutableStateOf("") } }
        var submitted by remember { mutableStateOf(false) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        OrbitSheet(title = title, onDismiss = overlay::dismiss) {
            Text(message, color = OrbitTheme.colors.secondaryText, fontSize = 12.sp)
            Spacer(Modifier.height(12.dp))
            labels.forEachIndexed { index, label ->
                if (index > 0) Spacer(Modifier.height(8.dp))
                OrbitTextField(
                    value = values[index].value,
                    onValueChange = { values[index].value = it },
                    placeholder = label,
                    singleLine = true,
                    password = true,
                    focusRequester = if (index == 0) focus else null,
                )
            }
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                )
                OrbitPrimaryButton(
                    confirmLabel,
                    onClick = {
                        if (!submitted && values.all { it.value.isNotBlank() }) {
                            submitted = true
                            overlay.dismiss()
                            onConfirm(values.map { it.value })
                        }
                    },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted && values.all { it.value.isNotBlank() },
                )
            }
        }
    }
}

// ── 日期 / 优先级 / 项目 / 标签 / 提醒 ──────────────────

/**
 * 日期选择：月历 + 快捷档 + 时刻预设；标题可循环切换 日 → 月 → 年 视图，
 * 月历叠加节假日休/班标记（对齐 Flutter `orbit_date_picker.dart`）。
 * `onPick(null, null)` 表示清除截止日期。
 */
fun showDatePicker(
    overlay: OrbitOverlayState,
    initialDay: Int?,
    initialTime: Int?,
    holidays: List<cn.wait.orbit.cmp.data.model.HolidayEntry> = emptyList(),
    onPick: (Int?, Int?) -> Unit,
) {
    overlay.show {
        val today = todayLocal()
        var year by remember { mutableStateOf(initialDay?.let { dateFromEpochDay(it).year } ?: today.year) }
        var month by remember { mutableStateOf(initialDay?.let { dateFromEpochDay(it).month.number } ?: today.month.number) }
        var selected by remember { mutableStateOf<Int?>(initialDay) }
        var time by remember { mutableStateOf(initialTime) }
        var submitted by remember { mutableStateOf(false) }
        // 0 日 / 1 月 / 2 年（Flutter 标题点击循环同款）。
        var zoom by remember { mutableStateOf(0) }
        var decadeStart by remember { mutableStateOf((year / 10) * 10) }
        val holidayMarkers by remember(holidays, year, month, zoom) {
            mutableStateOf(
                if (zoom != 0) {
                    emptyMap()
                } else {
                    val prefix = "$year-" + month.toString().padStart(2, '0') + "-"
                    buildMap {
                        holidays.filter { it.date.startsWith(prefix) }.forEach { entry ->
                            entry.date.takeLast(2).toIntOrNull()?.let { put(it, entry) }
                        }
                    }
                },
            )
        }
        fun jump(delta: Int) {
            if (zoom == 1) {
                year += delta
                decadeStart = (year / 10) * 10
                return
            }
            var m = month + delta
            var y = year
            if (m < 1) { m = 12; y-- }
            if (m > 12) { m = 1; y++ }
            month = m
            year = y
        }
        OrbitSheet(title = "选择日期", onDismiss = { if (!submitted) overlay.dismiss() }) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrbitIconButton(
                    OrbitIconName.chevronLeft,
                    if (zoom == 0) "上个月" else if (zoom == 1) "上一年" else "上一组年份",
                    onClick = {
                        when (zoom) {
                            0, 1 -> jump(-1)
                            else -> decadeStart -= 12
                        }
                    },
                )
                Text(
                    when (zoom) {
                        0 -> monthTitle(year, month)
                        1 -> "$year 年"
                        else -> "$decadeStart – ${decadeStart + 11}"
                    },
                    modifier = Modifier.weight(1f).clickable {
                        zoom = (zoom + 1) % 3
                        if (zoom == 2) decadeStart = (year / 10) * 10
                    },
                    color = OrbitTheme.colors.titleText,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
                OrbitIconButton(
                    OrbitIconName.chevronRight,
                    if (zoom == 0) "下个月" else if (zoom == 1) "下一年" else "下一组年份",
                    onClick = {
                        when (zoom) {
                            0, 1 -> jump(1)
                            else -> decadeStart += 12
                        }
                    },
                )
            }
            when (zoom) {
                0 -> OrbitMonthGrid(
                    year = year,
                    month = month,
                    selectedDay = selected?.let { day ->
                        if (dateFromEpochDay(day).year == year && dateFromEpochDay(day).month.number == month) {
                            dateFromEpochDay(day).day
                        } else {
                            null
                        }
                    },
                    holidayMarkers = holidayMarkers,
                    onSelectDay = { day -> selected = LocalDate(year, month, day).epochDay() },
                )
                1 -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    (0 until 4).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            (1..3).forEach { col ->
                                val m = row * 3 + col
                                val active = m == month
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(44.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(if (active) OrbitTheme.colors.accent else Color.Transparent)
                                        .clickable {
                                            month = m
                                            zoom = 0
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        "${m} 月",
                                        color = if (active) OrbitTheme.colors.onAccent else OrbitTheme.colors.bodyText,
                                        fontSize = 14.sp,
                                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                }
                            }
                        }
                    }
                }
                else -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    (0 until 4).forEach { row ->
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            (0 until 3).forEach { col ->
                                val y = decadeStart + row * 3 + col
                                val active = y == year
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .height(44.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(if (active) OrbitTheme.colors.accent else Color.Transparent)
                                        .clickable {
                                            year = y
                                            decadeStart = (y / 10) * 10
                                            zoom = 1
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        "$y",
                                        color = if (active) OrbitTheme.colors.onAccent else OrbitTheme.colors.bodyText,
                                        fontSize = 14.sp,
                                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                    )
                                }
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val nextMonday = today.nextMonday()
                OrbitChip("今天", selected == today.epochDay(), onClick = {
                    year = today.year; month = today.month.number; selected = today.epochDay()
                })
                OrbitChip("明天", selected == today.epochDay() + 1, onClick = {
                    val d = dateFromEpochDay(today.epochDay() + 1)
                    year = d.year; month = d.month.number; selected = today.epochDay() + 1
                })
                // 下周 = 下周一（对齐 Flutter nextMonday；非 today+7）。
                OrbitChip("下周", selected == nextMonday.epochDay(), onClick = {
                    year = nextMonday.year; month = nextMonday.month.number; selected = nextMonday.epochDay()
                })
                OrbitChip("清除", selected == null, onClick = { selected = null; time = null })
            }
            Spacer(Modifier.height(12.dp))
            TimePresetRow(selectedMinutes = time, onSelect = { time = it })
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
                OrbitPrimaryButton(
                    "确定",
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        submitted = true
                        overlay.dismiss()
                        onPick(selected, if (selected == null) null else time)
                    },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
            }
        }
    }
}

fun showPriorityPicker(overlay: OrbitOverlayState, current: Int, onPick: (Int) -> Unit) {
    overlay.show {
        OrbitSheet(title = "优先级", onDismiss = overlay::dismiss) {
            OrbitChoiceList(
                options = (0..5).map { level ->
                    OrbitChoice(
                        label = Priority.label(level),
                        selected = level == current,
                        leading = {
                            Box(
                                Modifier
                                    .padding(end = 4.dp)
                                    .size(12.dp)
                                    .clip(CircleShape)
                                    .background(hexColor(Priority.color(level))),
                            )
                        },
                    )
                },
                onSelect = { level ->
                    overlay.dismiss()
                    onPick(level)
                },
            )
        }
    }
}

fun showProjectPicker(state: OrbitAppState, overlay: OrbitOverlayState, current: Long?, onPick: (Long?) -> Unit) {
    overlay.show {
        val colors = OrbitTheme.colors
        OrbitSheet(title = "选择项目", onDismiss = overlay::dismiss) {
            val projects = state.repo.activeProjects
            OrbitChoiceList(
                options = listOf(
                    OrbitChoice(
                        label = "无项目",
                        selected = current == null,
                        leading = {
                            Box(Modifier.padding(end = 4.dp)) {
                                OrbitIcon(OrbitIconName.inbox, colors.iconText, size = 20.dp)
                            }
                        },
                    ),
                ) + projects.map { project ->
                    OrbitChoice(
                        label = project.title,
                        selected = current == project.id,
                        leading = {
                            Box(
                                Modifier
                                    .padding(end = 4.dp)
                                    .size(10.dp)
                                    .clip(CircleShape)
                                    .background(hexColor(project.hexColor)),
                            )
                        },
                    )
                },
                onSelect = { index ->
                    overlay.dismiss()
                    onPick(if (index == 0) null else projects[index - 1].id)
                },
            )
        }
    }
}

fun showLabelPicker(state: OrbitAppState, overlay: OrbitOverlayState, taskId: Long) {
    overlay.show {
        val task = state.repo.task(taskId) ?: return@show
        var newLabel by remember { mutableStateOf("") }

        fun submitNewLabel() {
            val title = newLabel.trim()
            if (title.isEmpty()) return
            val existing = state.repo.labels.firstOrNull { it.title.trim().equals(title, ignoreCase = true) }
            if (existing != null) {
                if (existing.id !in (state.repo.task(taskId)?.labelIds ?: emptyList())) {
                    state.repo.toggleLabel(taskId, existing.id)
                }
                newLabel = ""
            } else {
                val id = state.repo.createLabel(title, "#3B82F6")
                state.repo.toggleLabel(taskId, id)
                newLabel = ""
            }
        }
        OrbitSheet(title = "标签", onDismiss = overlay::dismiss) {
            val labels = state.repo.labels
            if (labels.isEmpty()) {
                Text("还没有标签，可在下方直接新建", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            } else {
                OrbitCheckboxList(
                    options = labels.map { label ->
                        OrbitCheckChoice(
                            label = label.title,
                            checked = label.id in task.labelIds,
                            leading = {
                                Box(
                                    Modifier
                                        .padding(end = 4.dp)
                                        .size(10.dp)
                                        .clip(CircleShape)
                                        .background(hexColor(label.hexColor)),
                                )
                            },
                        )
                    },
                    onCheckedChange = { index, _ ->
                        state.repo.toggleLabel(taskId, labels[index].id)
                    },
                )
            }
            Spacer(Modifier.height(10.dp))
            OrbitTextField(
                newLabel,
                { newLabel = it },
                "新建标签…",
                modifier =
                    Modifier.onPreviewKeyEvent { event ->
                        val submitKey =
                            event.type == KeyEventType.KeyDown &&
                                (event.key == Key.Enter || event.key == Key.NumPadEnter)
                        if (TextInputPolicy.isSubmitShortcut(event.isCtrlPressed || event.isMetaPressed, submitKey)) {
                            submitNewLabel()
                            true
                        } else {
                            false
                        }
                    },
            )
            Spacer(Modifier.height(6.dp))
            OrbitTonalButton(
                "新建并选中",
                enabled = newLabel.isNotBlank(),
                onClick = { submitNewLabel() },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            OrbitPrimaryButton("完成", onClick = overlay::dismiss, modifier = Modifier.fillMaxWidth())
        }
    }
}

fun showReminderPicker(
    overlay: OrbitOverlayState,
    dueDate: Int? = null,
    dueTime: Int? = null,
    startDate: Int? = null,
    startTime: Int? = null,
    durationMinutes: Int? = null,
    onPick: (Long) -> Unit,
) {
    overlay.show {
        val now = Clock.System.now().toEpochMilliseconds()
        OrbitSheet(title = "添加提醒", onDismiss = overlay::dismiss) {
            cn.wait.orbit.cmp.data.ReminderPresets.presets(
                dueDate = dueDate,
                dueTime = dueTime,
                startDate = startDate,
                startTime = startTime,
                durationMinutes = durationMinutes,
                nowMs = now,
            ).forEach { preset ->
                OrbitActionRow(
                    icon = OrbitIconName.bell,
                    title = preset.label,
                    onClick = { overlay.dismiss(); onPick(preset.remindAt) },
                    trailing = null,
                )
            }
        }
    }
}

// ── 任务操作 ─────────────────────────────────────────────

fun showTaskActions(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    taskId: Long,
    onEnterSelection: (() -> Unit)? = null,
) {
    overlay.show {
        val task = state.repo.task(taskId) ?: return@show
        OrbitSheet(title = task.title, onDismiss = overlay::dismiss) {
            OrbitActionRow(
                icon = if (task.done) OrbitIconName.circle else OrbitIconName.checkCircle2,
                title = if (task.done) "恢复为待办" else "标记完成",
                onClick = {
                    overlay.dismiss()
                    state.completeTaskWithUndo(taskId)
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.sun,
                title = if (task.myDayDate != null) "移出我的一天" else "加入我的一天",
                onClick = {
                    overlay.dismiss()
                    state.undoable("已更新我的一天") { state.repo.setMyDay(taskId, task.myDayDate == null) }
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.star,
                title = if (task.favorite) "取消收藏" else "收藏",
                onClick = {
                    overlay.dismiss()
                    state.undoable("已更新收藏") { state.repo.toggleFavorite(taskId) }
                },
                trailing = null,
            )
            OrbitDivider()
            OrbitActionRow(
                icon = OrbitIconName.fileText,
                title = "任务详情",
                onClick = { overlay.dismiss(); state.openTask(taskId) },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.flag,
                title = "优先级",
                onClick = {
                    overlay.dismiss()
                    showPriorityPicker(overlay, task.priority) { p -> state.repo.setPriority(taskId, p) }
                },
                trailing = Priority.label(task.priority),
            )
            if (onEnterSelection != null) {
                OrbitActionRow(
                    icon = OrbitIconName.layers2,
                    title = "多选",
                    onClick = {
                        overlay.dismiss()
                        onEnterSelection()
                    },
                    trailing = null,
                )
            }
            OrbitActionRow(
                icon = OrbitIconName.pencil,
                title = "编辑",
                onClick = {
                    overlay.dismiss()
                    showEditTaskForm(state, overlay, taskId)
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.calendar,
                title = "截止日期",
                onClick = {
                    overlay.dismiss()
                    val now = Clock.System.now().toEpochMilliseconds()
                    overlay.show {
                        OrbitSheet(title = "设置截止时间", onDismiss = overlay::dismiss) {
                            cn.wait.orbit.cmp.data.QuickDateOptions.options(now).forEach { option ->
                                OrbitActionRow(
                                    icon = OrbitIconName.calendar,
                                    title = option.label,
                                    subtitle = option.hint,
                                    onClick = {
                                        overlay.dismiss()
                                        val (day, minutes) =
                                            cn.wait.orbit.cmp.core.time.millisToDayAndMinutes(option.ms)
                                        state.repo.setDue(taskId, day, minutes)
                                    },
                                    trailing = null,
                                )
                            }
                            OrbitActionRow(
                                icon = OrbitIconName.calendarDays,
                                title = "选择日期和时间",
                                onClick = {
                                    overlay.dismiss()
                                    showDatePicker(
                                        overlay,
                                        task.dueDate,
                                        task.dueTime,
                                        holidays = state.repo.data.holidays,
                                    ) { day, time ->
                                        state.repo.setDue(taskId, day, time)
                                    }
                                },
                                trailing = null,
                            )
                            if (task.dueDate != null) {
                                OrbitActionRow(
                                    icon = OrbitIconName.x,
                                    title = "清除截止",
                                    danger = true,
                                    onClick = {
                                        overlay.dismiss()
                                        state.repo.setDue(taskId, null, null)
                                    },
                                    trailing = null,
                                )
                            }
                        }
                    }
                },
                trailing = dueDateText(task.dueDate, task.dueTime) ?: "未设置",
            )
            OrbitActionRow(
                icon = OrbitIconName.folder,
                title = "项目",
                onClick = {
                    overlay.dismiss()
                    showProjectPicker(state, overlay, task.projectId) { pid ->
                        state.repo.setProject(taskId, pid)
                    }
                },
                trailing = state.repo.project(task.projectId)?.title ?: "无项目",
            )
            OrbitActionRow(
                icon = OrbitIconName.tag,
                title = "标签",
                onClick = { overlay.dismiss(); showLabelPicker(state, overlay, taskId) },
                trailing = "${task.labelIds.size}",
            )
            OrbitActionRow(
                icon = OrbitIconName.bell,
                title = "提醒",
                onClick = {
                    overlay.dismiss()
                    showReminderPicker(
                        overlay,
                        task.dueDate,
                        task.dueTime,
                        task.startDate,
                        task.startTime,
                        task.durationMinutes,
                    ) { at -> state.repo.addReminder(taskId, at) }
                },
                trailing = "${task.reminders.size}",
            )
            OrbitActionRow(
                icon = OrbitIconName.messageCircle,
                title = "添加评论",
                onClick = {
                    overlay.dismiss()
                    showTextInputSheet(overlay, "添加评论", "", "写点什么…", multiline = true) { value ->
                        if (value.isNotBlank()) {
                            state.repo.addComment(taskId, value)
                            state.showToast("已添加评论")
                        }
                    }
                },
                trailing = null,
            )
            OrbitDivider()
            OrbitActionRow(
                icon = OrbitIconName.layers2,
                title = "复制任务",
                onClick = {
                    overlay.dismiss()
                    val copyId = state.undoable("已复制任务") { state.repo.duplicateTask(taskId) }
                    if (copyId != null) state.openTask(copyId)
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.trash2,
                title = "删除",
                danger = true,
                onClick = {
                    val days = state.repo.settings.trashRetentionDays
                    val message = if (days <= 0) {
                        "任务将移入回收站，回收站永久保留，可随时恢复。"
                    } else {
                        "任务将移入回收站，可在 $days 天内恢复。"
                    }
                    showConfirm(overlay, "删除任务", message, "删除", true) {
                        overlay.dismiss()
                        state.deleteTaskWithUndo(taskId)
                    }
                },
                trailing = null,
            )
        }
    }
}


/** 批量操作菜单（多选状态下的「更多」）。 */
fun showBatchActions(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    ids: Set<Long>,
    onApplied: () -> Unit,
) {
    if (ids.isEmpty()) return
    overlay.show {
        val today = todayLocal().epochDay()
        OrbitSheet(title = "批量操作 · ${ids.size} 项", onDismiss = overlay::dismiss) {
            OrbitActionRow(OrbitIconName.flag, "设置优先级", onClick = {
                overlay.dismiss()
                showPriorityPicker(overlay, 0) { p ->
                    state.undoable("已更新 ${ids.size} 项优先级") {
                        state.repo.batchUpdate(ids) { it.copy(priority = p) }
                    }
                    onApplied()
                }
            }, trailing = null)
            OrbitActionRow(OrbitIconName.calendar, "改期", onClick = {
                overlay.dismiss()
                showDatePicker(overlay, today, null, holidays = state.repo.data.holidays) { day, time ->
                    state.undoable("已改期 ${ids.size} 项") {
                        state.repo.batchUpdate(ids) { it.copy(dueDate = day, dueTime = time) }
                    }
                    onApplied()
                }
            }, trailing = null)
            OrbitActionRow(OrbitIconName.folder, "移动到项目", onClick = {
                overlay.dismiss()
                showProjectPicker(state, overlay, null) { pid ->
                    state.undoable("已移动 ${ids.size} 项") {
                        state.repo.batchUpdate(ids) { it.copy(projectId = pid) }
                    }
                    onApplied()
                }
            }, trailing = null)
            OrbitActionRow(OrbitIconName.tag, "添加标签", onClick = {
                overlay.dismiss()
                showLabelMultiPicker(state, overlay, emptySet()) { picked ->
                    if (picked.isNotEmpty()) {
                        state.undoable("已为 ${ids.size} 项添加标签") {
                            state.repo.batchUpdate(ids) { it.copy(labelIds = (it.labelIds + picked).distinct()) }
                        }
                    }
                    onApplied()
                }
            }, trailing = null)
            OrbitActionRow(OrbitIconName.checkCircle2, "设置状态", onClick = {
                overlay.dismiss()
                val statuses = TaskStatus.entries.toList()
                showSelectSheet(overlay, "状态", statuses.map { statusLabel(it) }, 0) { index ->
                    state.undoable("已更新 ${ids.size} 项状态") {
                        state.repo.batchUpdate(ids) { it.copy(status = statuses[index]) }
                    }
                    onApplied()
                }
            }, trailing = null)
            OrbitActionRow(OrbitIconName.sun, "加入我的一天", onClick = {
                overlay.dismiss()
                state.undoable("已加入我的一天") {
                    state.repo.batchUpdate(ids) { it.copy(myDayDate = today) }
                }
                onApplied()
            }, trailing = null)
            OrbitActionRow(OrbitIconName.star, "收藏", onClick = {
                overlay.dismiss()
                state.undoable("已收藏 ${ids.size} 项") {
                    state.repo.batchUpdate(ids) { it.copy(favorite = true) }
                }
                onApplied()
            }, trailing = null)
            OrbitActionRow(OrbitIconName.layers2, "复制任务", onClick = {
                overlay.dismiss()
                state.undoable("已复制 ${ids.size} 项任务") {
                    state.repo.duplicateTasks(ids)
                }
                onApplied()
            }, trailing = null)
        }
    }
}

/** 通用标签多选（批量操作 / 表单共用）。 */
fun showLabelMultiPicker(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    initial: Set<Long>,
    onDone: (Set<Long>) -> Unit,
) {
    overlay.show {
        var selected by remember { mutableStateOf(initial) }
        OrbitSheet(title = "标签", onDismiss = overlay::dismiss) {
            val labels = state.repo.labels
            if (labels.isEmpty()) {
                Text("还没有标签，可在「设置 → 标签管理」新建", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            } else {
                OrbitCheckboxList(
                    options = labels.map { label ->
                        OrbitCheckChoice(
                            label = label.title,
                            checked = label.id in selected,
                            leading = {
                                Box(
                                    Modifier
                                        .padding(end = 4.dp)
                                        .size(10.dp)
                                        .clip(CircleShape)
                                        .background(hexColor(label.hexColor)),
                                )
                            },
                        )
                    },
                    onCheckedChange = { index, checked ->
                        val id = labels[index].id
                        selected = if (checked) selected + id else selected - id
                    },
                )
            }
            Spacer(Modifier.height(12.dp))
            OrbitPrimaryButton("应用", onClick = {
                overlay.dismiss()
                onDone(selected)
            }, modifier = Modifier.fillMaxWidth())
        }
    }
}


/**
 * 重复规则：不重复/每天/每周/每月 + 星期多选 + 完成后顺延。
 * 返回 (repeatDays, repeatWeekdays, repeatFromDone)；全清 = 关闭重复。
 */
fun showRepeatPicker(
    overlay: OrbitOverlayState,
    currentDays: Int,
    currentWeekdays: Int,
    currentFromDone: Boolean,
    onPick: (days: Int, weekdays: Int, fromDone: Boolean) -> Unit,
) {
    overlay.show {
        var days by remember { mutableStateOf(currentDays) }
        var weekdays by remember { mutableStateOf(currentWeekdays) }
        var fromDone by remember { mutableStateOf(currentFromDone) }
        OrbitSheet(title = "重复", onDismiss = overlay::dismiss) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0 to "不重复", 1 to "每天", 7 to "每周", 30 to "每月").forEach { (d, label) ->
                    OrbitChip(label, days == d, onClick = {
                        days = d
                        if (d != 7) weekdays = 0
                    })
                }
            }
            if (days == 7) {
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("一", "二", "三", "四", "五", "六", "日").forEachIndexed { index, label ->
                        val bit = 1 shl index
                        OrbitChip(label, weekdays and bit != 0, onClick = {
                            weekdays = weekdays xor bit
                        })
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
            OrbitChip("完成后顺延", fromDone, onClick = { fromDone = !fromDone })
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                OrbitPrimaryButton("确定", onClick = {
                    overlay.dismiss()
                    onPick(days, weekdays, fromDone)
                }, modifier = Modifier.weight(1f))
            }
        }
    }
}

/**
 * 持续提醒间隔选择（对齐 Flutter `持续提醒` 菜单）：
 * 预设 1/5/10/15/30/60 分钟 + 当前自定义档；关闭时保留原间隔。
 */
fun showConstantIntervalSheet(
    overlay: OrbitOverlayState,
    currentMs: Long?,
    isConstant: Boolean,
    onSave: (Boolean, Long) -> Unit,
) {
    overlay.show {
        val colors = OrbitTheme.colors
        val normalized = cn.wait.orbit.cmp.data.ConstantInterval.normalize(currentMs)
        val currentMinutes = (normalized / 60_000L).toInt()
        val options = (
            cn.wait.orbit.cmp.data.ConstantInterval.PRESET_MINUTES +
                if (currentMinutes !in cn.wait.orbit.cmp.data.ConstantInterval.PRESET_MINUTES) {
                    listOf(currentMinutes)
                } else {
                    emptyList()
                }
            ).distinct().sorted()
        OrbitSheet(title = "持续提醒", onDismiss = overlay::dismiss) {
            Text(
                "到点提醒会按间隔重复，任务完成或删除后自动停止。",
                color = colors.secondaryText,
                fontSize = 11.sp,
            )
            Spacer(Modifier.height(8.dp))
            options.forEach { minutes ->
                val ms = minutes * 60_000L
                OrbitActionRow(
                    icon = OrbitIconName.bell,
                    title = cn.wait.orbit.cmp.data.ConstantInterval.label(ms),
                    subtitle = "每隔 $minutes 分钟提醒一次",
                    trailing = if (isConstant && ms == normalized) "当前" else null,
                    onClick = {
                        overlay.dismiss()
                        onSave(true, ms)
                    },
                )
            }
            if (isConstant) {
                OrbitActionRow(
                    icon = OrbitIconName.x,
                    title = "关闭持续提醒",
                    subtitle = "保留间隔设置，重新开启可还原",
                    danger = true,
                    onClick = {
                        overlay.dismiss()
                        onSave(false, normalized)
                    },
                )
            }
        }
    }
}
