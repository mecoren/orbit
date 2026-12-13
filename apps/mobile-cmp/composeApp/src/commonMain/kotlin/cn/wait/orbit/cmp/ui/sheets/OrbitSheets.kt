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
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.monthTitle
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.NavModule
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitChip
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
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import kotlin.time.Clock
import kotlinx.datetime.LocalDate
import cn.wait.orbit.cmp.core.time.number
import top.yukonga.miuix.kmp.basic.Text

// ── 通用弹层 ─────────────────────────────────────────────

fun showConfirm(
    overlay: OrbitOverlayState,
    title: String,
    message: String,
    confirmLabel: String = "确认",
    destructive: Boolean = false,
    onConfirm: () -> Unit,
) {
    overlay.show {
        OrbitConfirmSheet(
            title = title,
            message = message,
            confirmLabel = confirmLabel,
            destructive = destructive,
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
    onSave: (String) -> Unit,
) {
    overlay.show {
        var text by remember { mutableStateOf(initial) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        OrbitSheet(title = title, onDismiss = overlay::dismiss) {
            OrbitTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = placeholder,
                singleLine = !multiline,
                minLines = if (multiline) 4 else 1,
                maxLines = if (multiline) 8 else 1,
                focusRequester = focus,
                password = password,
            )
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                OrbitPrimaryButton(
                    "保存",
                    onClick = {
                        onSave(text)
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                    enabled = text.isNotBlank(),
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
                onSelect(index)
                overlay.dismiss()
            }
        }
    }
}

// ── 日期 / 优先级 / 项目 / 标签 / 提醒 ──────────────────

/**
 * 日期选择：月历 + 快捷档 + 时刻预设。
 * `onPick(null, null)` 表示清除截止日期。
 */
fun showDatePicker(
    overlay: OrbitOverlayState,
    initialDay: Int?,
    initialTime: Int?,
    onPick: (Int?, Int?) -> Unit,
) {
    overlay.show {
        val today = todayLocal()
        var year by remember { mutableStateOf(initialDay?.let { dateFromEpochDay(it).year } ?: today.year) }
        var month by remember { mutableStateOf(initialDay?.let { dateFromEpochDay(it).month.number } ?: today.month.number) }
        var selected by remember { mutableStateOf<Int?>(initialDay) }
        var time by remember { mutableStateOf(initialTime) }
        fun jump(delta: Int) {
            var m = month + delta
            var y = year
            if (m < 1) { m = 12; y-- }
            if (m > 12) { m = 1; y++ }
            month = m
            year = y
        }
        OrbitSheet(title = "选择日期", onDismiss = overlay::dismiss) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrbitIconButton(OrbitIconName.chevronLeft, "上个月", onClick = { jump(-1) })
                Text(
                    monthTitle(year, month),
                    modifier = Modifier.weight(1f),
                    color = OrbitTheme.colors.titleText,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
                OrbitIconButton(OrbitIconName.chevronRight, "下个月", onClick = { jump(1) })
            }
            OrbitMonthGrid(
                year = year,
                month = month,
                selectedDay = selected?.let { day -> if (dateFromEpochDay(day).year == year && dateFromEpochDay(day).month.number == month) dateFromEpochDay(day).day else null },
                onSelectDay = { day -> selected = LocalDate(year, month, day).epochDay() },
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitChip("今天", selected == today.epochDay(), onClick = {
                    year = today.year; month = today.month.number; selected = today.epochDay()
                })
                OrbitChip("明天", selected == today.epochDay() + 1, onClick = {
                    val d = dateFromEpochDay(today.epochDay() + 1)
                    year = d.year; month = d.month.number; selected = today.epochDay() + 1
                })
                OrbitChip("下周", selected == today.epochDay() + 7, onClick = {
                    val d = dateFromEpochDay(today.epochDay() + 7)
                    year = d.year; month = d.month.number; selected = today.epochDay() + 7
                })
                OrbitChip("清除", selected == null, onClick = { selected = null; time = null })
            }
            Spacer(Modifier.height(12.dp))
            TimePresetRow(selectedMinutes = time, onSelect = { time = it })
            Spacer(Modifier.height(16.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OrbitTonalButton("取消", onClick = overlay::dismiss, modifier = Modifier.weight(1f))
                OrbitPrimaryButton(
                    "确定",
                    onClick = {
                        onPick(selected, if (selected == null) null else time)
                        overlay.dismiss()
                    },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

fun showPriorityPicker(overlay: OrbitOverlayState, current: Int, onPick: (Int) -> Unit) {
    overlay.show {
        OrbitSheet(title = "优先级", onDismiss = overlay::dismiss) {
            (0..5).forEach { level ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable { onPick(level); overlay.dismiss() }
                        .padding(horizontal = 12.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.size(12.dp).clip(CircleShape).background(hexColor(Priority.color(level))),
                    )
                    Spacer(Modifier.width(12.dp))
                    Text(
                        Priority.label(level),
                        color = if (level == current) OrbitTheme.colors.accent else OrbitTheme.colors.bodyText,
                        fontSize = 15.sp,
                        modifier = Modifier.weight(1f),
                    )
                    if (level == current) {
                        OrbitIcon(OrbitIconName.check, OrbitTheme.colors.accent, size = 18.dp)
                    }
                }
            }
        }
    }
}

fun showProjectPicker(state: OrbitAppState, overlay: OrbitOverlayState, current: Long?, onPick: (Long?) -> Unit) {
    overlay.show {
        OrbitSheet(title = "选择项目", onDismiss = overlay::dismiss) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { onPick(null); overlay.dismiss() }
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OrbitIcon(OrbitIconName.inbox, OrbitTheme.colors.iconText, size = 18.dp)
                Spacer(Modifier.width(10.dp))
                Text("无项目", color = OrbitTheme.colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
                if (current == null) OrbitIcon(OrbitIconName.check, OrbitTheme.colors.accent, size = 18.dp)
            }
            state.repo.activeProjects.forEach { project ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable { onPick(project.id); overlay.dismiss() }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.size(10.dp).clip(CircleShape).background(hexColor(project.hexColor)))
                    Spacer(Modifier.width(10.dp))
                    Text(project.title, color = OrbitTheme.colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
                    if (current == project.id) OrbitIcon(OrbitIconName.check, OrbitTheme.colors.accent, size = 18.dp)
                }
            }
        }
    }
}

fun showLabelPicker(state: OrbitAppState, overlay: OrbitOverlayState, taskId: Long) {
    overlay.show {
        val task = state.repo.task(taskId) ?: return@show
        OrbitSheet(title = "标签", onDismiss = overlay::dismiss) {
            if (state.repo.labels.isEmpty()) {
                Text("还没有标签，可在「设置 → 标签管理」新建", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            }
            state.repo.labels.forEach { label ->
                val checked = label.id in task.labelIds
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable { state.repo.toggleLabel(taskId, label.id) }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.size(10.dp).clip(CircleShape).background(hexColor(label.hexColor)))
                    Spacer(Modifier.width(10.dp))
                    Text(label.title, color = OrbitTheme.colors.bodyText, fontSize = 15.sp, modifier = Modifier.weight(1f))
                    if (checked) OrbitIcon(OrbitIconName.check, OrbitTheme.colors.accent, size = 18.dp)
                }
            }
            Spacer(Modifier.height(12.dp))
            OrbitPrimaryButton("完成", onClick = overlay::dismiss, modifier = Modifier.fillMaxWidth())
        }
    }
}

fun showReminderPicker(overlay: OrbitOverlayState, onPick: (Long) -> Unit) {
    overlay.show {
        val now = Clock.System.now().toEpochMilliseconds()
        OrbitSheet(title = "添加提醒", onDismiss = overlay::dismiss) {
            listOf(
                "1 小时后" to now + 60 * 60 * 1000L,
                "3 小时后" to now + 3 * 60 * 60 * 1000L,
                "明天此时" to now + 24 * 60 * 60 * 1000L,
                "1 周后" to now + 7 * 24 * 60 * 60 * 1000L,
            ).forEach { (label, at) ->
                OrbitActionRow(
                    icon = OrbitIconName.bell,
                    title = label,
                    onClick = { onPick(at); overlay.dismiss() },
                    trailing = null,
                )
            }
        }
    }
}

// ── 任务操作 ─────────────────────────────────────────────

fun showTaskActions(state: OrbitAppState, overlay: OrbitOverlayState, taskId: Long) {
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
                onClick = { showPriorityPicker(overlay, task.priority) { p -> state.repo.setPriority(taskId, p) } },
                trailing = Priority.label(task.priority),
            )
            OrbitActionRow(
                icon = OrbitIconName.calendar,
                title = "截止日期",
                onClick = {
                    showDatePicker(overlay, task.dueDate, task.dueTime) { day, time ->
                        state.repo.setDue(taskId, day, time)
                    }
                },
                trailing = dueDateText(task.dueDate, task.dueTime) ?: "未设置",
            )
            OrbitActionRow(
                icon = OrbitIconName.folder,
                title = "项目",
                onClick = {
                    showProjectPicker(state, overlay, task.projectId) { pid ->
                        state.repo.setProject(taskId, pid)
                    }
                },
                trailing = state.repo.project(task.projectId)?.title ?: "无项目",
            )
            OrbitActionRow(
                icon = OrbitIconName.tag,
                title = "标签",
                onClick = { showLabelPicker(state, overlay, taskId) },
                trailing = "${task.labelIds.size}",
            )
            OrbitActionRow(
                icon = OrbitIconName.bell,
                title = "提醒",
                onClick = { showReminderPicker(overlay) { at -> state.repo.addReminder(taskId, at) } },
                trailing = "${task.reminders.size}",
            )
            OrbitDivider()
            OrbitActionRow(
                icon = OrbitIconName.layers2,
                title = "复制任务",
                onClick = {
                    overlay.dismiss()
                    state.undoable("已复制任务") { state.repo.duplicateTask(taskId) }
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.trash2,
                title = "删除",
                danger = true,
                onClick = {
                    showConfirm(overlay, "删除任务", "任务将移入回收站，可在 30 天内恢复。", "删除", true) {
                        overlay.dismiss()
                        state.deleteTaskWithUndo(taskId)
                    }
                },
                trailing = null,
            )
        }
    }
}

// ── 快速添加 ─────────────────────────────────────────────

/**
 * 底部快速添加：输入即解析「明天 / P3 / #项目 / @标签」，下方常驻
 * 日期 / 优先级 / 项目 / 标签四行可改，创建后走撤销快照。
 */
fun showQuickAdd(state: OrbitAppState, overlay: OrbitOverlayState) {
    val defaults = state.quickAddDefaults()
    overlay.show {
        val today = todayLocal()
        var text by remember { mutableStateOf("") }
        var dueDate by remember { mutableStateOf(defaults.dueDate) }
        var dueTime by remember { mutableStateOf<Int?>(null) }
        var priority by remember { mutableStateOf(0) }
        var projectId by remember { mutableStateOf(defaults.projectId) }
        var labelIds by remember { mutableStateOf(emptyList<Long>()) }
        val focus = remember { FocusRequester() }
        LaunchedEffect(Unit) { focus.requestFocus() }
        val parsed = QuickParse.parse(text, today, state.repo.projects, state.repo.labels)
        OrbitSheet(title = "新建任务", onDismiss = overlay::dismiss, subtitle = "试试「明天 15:00 P3 #工作 @重要」") {
            OrbitTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = "准备做什么？",
                focusRequester = focus,
            )
            if (parsed.dueDate != null || parsed.priority != null || parsed.projectId != null || parsed.labelIds.isNotEmpty() || parsed.repeatDays > 0) {
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
                    parsed.dueDate?.let { OrbitChip(dueDateText(it, null) ?: "", true, onClick = {}) }
                    parsed.priority?.let { OrbitChip("P$it", true, onClick = {}) }
                    parsed.projectId?.let { pid -> OrbitChip(state.repo.project(pid)?.title ?: "", true, onClick = {}) }
                    if (parsed.repeatDays > 0) OrbitChip(cn.wait.orbit.cmp.ui.components.repeatText(parsed.repeatDays), true, onClick = {})
                }
            }
            Spacer(Modifier.height(12.dp))
            Text("日期", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitChip("今天", dueDate == today.epochDay(), onClick = { dueDate = today.epochDay() })
                OrbitChip("明天", dueDate == today.epochDay() + 1, onClick = { dueDate = today.epochDay() + 1 })
                OrbitChip("下周", dueDate == today.epochDay() + 7, onClick = { dueDate = today.epochDay() + 7 })
                OrbitChip(if (dueDate == null) "无日期" else "清除", dueDate == null, onClick = { dueDate = null; dueTime = null })
            }
            Spacer(Modifier.height(12.dp))
            Text("优先级", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                (0..5).forEach { level ->
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .background(if (priority == level) hexColor(Priority.color(level)) else hexColor(Priority.color(level)).copy(alpha = 0.18f))
                            .clickable { priority = level },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            if (level == 0) "无" else "P$level",
                            color = if (priority == level) Color.White else hexColor(Priority.color(level)),
                            fontSize = 9.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            Spacer(Modifier.height(12.dp))
            Text("项目", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrbitChip("无项目", projectId == null, onClick = { projectId = null })
                state.repo.activeProjects.take(4).forEach { project ->
                    OrbitChip(project.title, projectId == project.id, onClick = { projectId = project.id }, dotColor = hexColor(project.hexColor))
                }
            }
            if (state.repo.labels.isNotEmpty()) {
                Spacer(Modifier.height(12.dp))
                Text("标签", color = OrbitTheme.colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    state.repo.labels.take(4).forEach { label ->
                        OrbitChip(
                            label.title,
                            label.id in labelIds,
                            onClick = { labelIds = if (label.id in labelIds) labelIds - label.id else labelIds + label.id },
                            dotColor = hexColor(label.hexColor),
                        )
                    }
                }
            }
            Spacer(Modifier.height(16.dp))
            OrbitPrimaryButton(
                "创建任务",
                onClick = {
                    val finalTitle = parsed.title
                    val id = state.undoable("已创建任务") {
                        state.repo.createTask(
                            TaskDraft(
                                title = finalTitle,
                                projectId = projectId ?: parsed.projectId,
                                priority = if (priority != 0) priority else (parsed.priority ?: 0),
                                dueDate = dueDate ?: parsed.dueDate,
                                dueTime = dueTime ?: parsed.dueTime,
                                myDay = defaults.myDay,
                                labelIds = if (labelIds.isEmpty()) parsed.labelIds else labelIds,
                                reminderAt = null,
                            ),
                        )
                    }
                    if (parsed.repeatDays > 0) state.repo.setRepeat(id, parsed.repeatDays)
                    overlay.dismiss()
                },
                modifier = Modifier.fillMaxWidth(),
                enabled = text.isNotBlank(),
            )
        }
    }
}

/** FAB 长按：从模板新建。 */
fun showTemplatesForQuickAdd(state: OrbitAppState, overlay: OrbitOverlayState) {
    overlay.show {
        OrbitSheet(title = "从模板新建", onDismiss = overlay::dismiss) {
            if (state.repo.templates.isEmpty()) {
                Text(
                    "还没有模板。可在「设置 → 任务模板」创建常用任务的模板。",
                    color = OrbitTheme.colors.secondaryText,
                    fontSize = 13.sp,
                )
                Spacer(Modifier.height(12.dp))
                OrbitTonalButton("去创建模板", onClick = {
                    overlay.dismiss()
                    state.selectModule(NavModule.SETTINGS)
                    state.navigate(Screen.Templates)
                }, modifier = Modifier.fillMaxWidth())
            } else {
                state.repo.templates.forEach { template ->
                    OrbitActionRow(
                        icon = OrbitIconName.fileText,
                        title = template.name,
                        subtitle = template.title,
                        onClick = {
                            state.undoable("已从模板创建任务") { state.repo.applyTemplate(template.id) }
                            overlay.dismiss()
                        },
                        trailing = null,
                    )
                }
            }
        }
    }
}
