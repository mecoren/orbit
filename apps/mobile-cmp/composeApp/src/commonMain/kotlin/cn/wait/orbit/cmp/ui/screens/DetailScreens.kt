package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.core.io.createPlatformFileIO
import cn.wait.orbit.cmp.core.io.decodeImageBitmap
import cn.wait.orbit.cmp.core.io.mimeTypeOf
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitOverdueRed
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.dateFromEpochDay
import cn.wait.orbit.cmp.core.time.formatRelativeTime
import cn.wait.orbit.cmp.core.time.relativeFromNow
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.formatMinutes
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.AttachmentLimits
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.TextInputPolicy
import cn.wait.orbit.cmp.data.repeatLabel
import cn.wait.orbit.cmp.data.flattenSubtasks
import cn.wait.orbit.cmp.data.model.Attachment
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskViewMode
import cn.wait.orbit.cmp.data.model.statusLabel
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.OrbitReveal
import cn.wait.orbit.cmp.ui.components.OrbitStrikethroughText
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitCheckbox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitInfoRow
import cn.wait.orbit.cmp.ui.components.orbitBottomNavClearance
import cn.wait.orbit.cmp.ui.components.OrbitMarkdown
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTextButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.sheets.showConfirm
import cn.wait.orbit.cmp.ui.sheets.showConstantIntervalSheet
import cn.wait.orbit.cmp.ui.sheets.showDatePicker
import cn.wait.orbit.cmp.ui.sheets.showLabelPicker
import cn.wait.orbit.cmp.ui.sheets.showPriorityPicker
import cn.wait.orbit.cmp.ui.sheets.showProjectPicker
import cn.wait.orbit.cmp.ui.sheets.showRelationPicker
import cn.wait.orbit.cmp.ui.sheets.showReminderPickerAdvanced
import cn.wait.orbit.cmp.ui.sheets.showSelectSheet
import cn.wait.orbit.cmp.ui.sheets.showRepeatEditor
import cn.wait.orbit.cmp.ui.sheets.showTaskActions
import cn.wait.orbit.cmp.ui.sheets.showTextInputSheet
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 任务详情：标题、信息、描述、标签、子任务、提醒、评论、活动。 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DetailScreen(
    state: OrbitAppState,
    taskId: Long,
    embedded: Boolean = false,
    onClose: (() -> Unit)? = null,
) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val task = state.repo.task(taskId)
    val closeDetail: () -> Unit = { (onClose ?: { state.back() }).invoke() }
    if (task == null) {
        // 已删除/不存在的任务（通知、关系、小组件可能残留旧 id）：给出空态与返回，
        // 不再渲染空白页。
        OrbitGlassHeaderPage(
            header = {
                OrbitPageHeader(
                    title = "任务详情",
                    onBack = if (embedded) null else ({ state.back() }),
                    actions = {
                        if (embedded) {
                            OrbitIconButton(OrbitIconName.x, "关闭详情", onClick = closeDetail)
                        }
                    },
                )
            },
        ) {
            Box(
                modifier = Modifier.fillMaxSize().padding(top = 56.dp + 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                OrbitEmptyState(OrbitIconName.listTodo, "任务不存在或已删除")
            }
        }
        return
    }
    val project = state.repo.project(task.projectId)
    // 历史取数档位对齐 Flutter：默认 30 条，满档可展到 core 上限 100。
    var activityLimit by remember { mutableStateOf(30) }

    Box(modifier = Modifier.fillMaxSize()) {
        OrbitGlassHeaderPage(
            header = {
            OrbitPageHeader(
                title = "任务详情",
            subtitle = project?.title,
            onBack = if (embedded) null else ({ state.back() }),
            actions = {
                OrbitIconButton(OrbitIconName.ellipsis, "任务操作", onClick = { showTaskActions(state, overlay, taskId) })
                if (embedded) {
                    OrbitIconButton(OrbitIconName.x, "关闭详情", onClick = closeDetail)
                }
            },
        )
            },
        ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 8.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "title") {
                OrbitReveal {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.Top) {
                        OrbitCheckbox(
                            checked = task.done,
                            onClick = { state.completeTaskWithUndo(taskId) },
                            priority = task.priority,
                            size = OrbitDimens.iconSizeXl,
                        )
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .clickable {
                                    showTextInputSheet(overlay, "编辑标题", task.title, "任务标题") { value ->
                                        if (value.isNotBlank()) state.repo.updateTask(taskId, "修改了标题") { it.copy(title = value.trim()) }
                                    }
                                }
                                .padding(vertical = 10.dp),
                        ) {
                            OrbitStrikethroughText(
                                text = task.title,
                                done = task.done,
                                color = colors.titleText,
                                doneColor = colors.deactivatedText,
                                fontSize = 20.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                "${statusLabel(task.status)} · ${Priority.label(task.priority)}优先级",
                                color = colors.secondaryText,
                                fontSize = 11.sp,
                            )
                        }
                        OrbitIconButton(
                            icon = OrbitIconName.star,
                            contentDescription = if (task.favorite) "取消收藏" else "收藏",
                            onClick = { state.repo.toggleFavorite(taskId) },
                            tint = if (task.favorite) hexColor("#FACC15") else colors.deactivatedText,
                        )
                    }
                }
                }
            }
            item(key = "info") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    OrbitInfoRow(OrbitIconName.folder, "项目", project?.title, onClick = {
                        showProjectPicker(state, overlay, task.projectId) { pid -> state.repo.setProject(taskId, pid) }
                    })
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(OrbitIconName.flag, "优先级", Priority.label(task.priority), onClick = {
                        showPriorityPicker(overlay, task.priority) { level -> state.repo.setPriority(taskId, level) }
                    })
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(OrbitIconName.checkCircle2, "状态", statusLabel(task.status), onClick = {
                        val statuses = TaskStatus.entries
                        showSelectSheet(overlay, "状态", statuses.map { statusLabel(it) }, statuses.indexOf(task.status)) { index ->
                            state.setStatus(taskId, statuses[index])
                        }
                    })
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(
                        OrbitIconName.calendar,
                        "截止日期",
                        dueDateText(task.dueDate, task.dueTime),
                        onClick = {
                            showDatePicker(
                                overlay,
                                task.dueDate,
                                task.dueTime,
                                holidays = state.repo.data.holidays,
                            ) { day, time ->
                                state.repo.setDue(taskId, day, time)
                            }
                        },
                        valueColor = if (!task.done && task.dueDate != null && task.dueDate < todayLocal().epochDay()) colors.destructive else null,
                    )
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(
                        OrbitIconName.clock,
                        "开始日期",
                        task.startDate?.let { day ->
                            dateFromEpochDay(day).monthDayText() +
                                (task.startTime?.let { " ${formatMinutes(it)}" } ?: "")
                        },
                        onClick = {
                            showDatePicker(
                                overlay,
                                task.startDate,
                                null,
                                holidays = state.repo.data.holidays,
                            ) { day, _ ->
                                state.repo.updateTask(taskId) {
                                    it.copy(startDate = day, startTime = if (day == null) null else it.startTime)
                                }
                            }
                        },
                    )
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(OrbitIconName.barChart3, "预计时长", task.durationMinutes?.let { m -> if (m >= 60) "${m / 60} 小时" + if (m % 60 > 0) "${m % 60} 分钟" else "" else "$m 分钟" }, onClick = {
                        val presets = listOf<Int?>(null, 15, 30, 45, 60, 90, 120, 180)
                        val labels = listOf(
                            "无", "15 分钟", "30 分钟", "45 分钟", "1 小时",
                            "1.5 小时", "2 小时", "3 小时", "自定义分钟…",
                        )
                        val currentIndex = presets.indexOf(task.durationMinutes)
                            .takeIf { it >= 0 } ?: if (task.durationMinutes != null) presets.size else 0
                        showSelectSheet(overlay, "预计时长", labels, currentIndex) { index ->
                            if (index == presets.size) {
                                cn.wait.orbit.cmp.ui.sheets.showDurationPicker(
                                    overlay,
                                    task.durationMinutes ?: 45,
                                ) { minutes ->
                                    state.repo.updateTask(taskId) { it.copy(durationMinutes = minutes) }
                                }
                            } else {
                                state.repo.updateTask(taskId) { it.copy(durationMinutes = presets[index]) }
                            }
                        }
                    })
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    // 进度只读：由子任务完成度派生（对齐 Flutter/core 的 percent_done 口径），
                    // 无进度时显示「无」，不提供手动档位。
                    OrbitInfoRow(
                        OrbitIconName.barChart3,
                        "进度",
                        if (task.percentDone > 0) "${task.percentDone}%" else "无",
                        onClick = null,
                        trailingIcon = OrbitIconName.circle,
                    )
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(
                        OrbitIconName.checkCircle2,
                        "完成时间",
                        task.doneAt?.let { dateFromEpochDay(it).monthDayText() } ?: "无",
                        onClick = null,
                    )
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(OrbitIconName.repeat, "重复", repeatLabel(task), onClick = {
                        showRepeatEditor(
                            overlay,
                            cn.wait.orbit.cmp.data.RepeatDraft.fromTask(task),
                            anchorDay = task.dueDate,
                        ) { draft ->
                            state.repo.updateTask(
                                taskId,
                                if (draft.mode == cn.wait.orbit.cmp.data.RepeatMode.NONE) "关闭重复" else "更新了重复规则",
                            ) {
                                it.copy(
                                    repeatMode = draft.mode,
                                    repeatAfter = draft.after,
                                    repeatWeekdays = draft.weekdays,
                                    repeatMonthMode = draft.monthMode,
                                    repeatNthWeek = draft.nthWeek,
                                    repeatEndType = draft.endType,
                                    repeatEndParam = draft.endParam,
                                    repeatFromDone = draft.fromDone,
                                    repeatDays = 0,
                                )
                            }
                        }
                    })
                    OrbitDivider(Modifier.padding(start = 44.dp))
                    OrbitInfoRow(OrbitIconName.sun, "我的一天", if (task.myDayDate != null) "已加入" else null, onClick = {
                        state.repo.setMyDay(taskId, task.myDayDate == null)
                    })
                }
            }
            item(key = "description") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("描述", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        OrbitIconButton(OrbitIconName.pencil, "编辑描述", onClick = {
                            showTextInputSheet(
                                overlay,
                                "编辑描述",
                                task.description.orEmpty(),
                                "补充说明、链接或验收标准…",
                                multiline = true,
                            ) { value -> state.repo.setDescription(taskId, value) }
                        }, size = 16.dp)
                    }
                    if (task.description == null) {
                        Text(
                            "添加描述…",
                            color = colors.deactivatedText,
                            fontSize = 13.sp,
                            modifier = Modifier.clickable {
                                showTextInputSheet(
                                    overlay,
                                    "编辑描述",
                                    "",
                                    "补充说明、链接或验收标准…",
                                    multiline = true,
                                ) { value -> state.repo.setDescription(taskId, value) }
                            },
                        )
                    } else {
                        OrbitMarkdown(
                            source = task.description,
                            bodyColor = colors.bodyText,
                            accentColor = colors.accent,
                            modifier = Modifier.clickable {
                                showTextInputSheet(
                                    overlay,
                                    "编辑描述",
                                    task.description,
                                    "补充说明、链接或验收标准…",
                                    multiline = true,
                                ) { value -> state.repo.setDescription(taskId, value) }
                            },
                        )
                    }
                }
            }
            item(key = "labels") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("标签", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        OrbitIconButton(OrbitIconName.plus, "编辑标签", onClick = { showLabelPicker(state, overlay, taskId) }, size = 16.dp)
                    }
                    Spacer(Modifier.padding(top = 6.dp))
                    if (task.labelIds.isEmpty()) {
                        Text("无标签", color = colors.deactivatedText, fontSize = 12.sp)
                    } else {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            state.repo.labelsOf(task).forEach { label ->
                                OrbitChip(label.title, true, onClick = { showLabelPicker(state, overlay, taskId) }, dotColor = hexColor(label.hexColor))
                            }
                        }
                    }
                }
            }
            item(key = "subtasks") {
                DetailSubtasksCard(state, overlay, task)
            }
            item(key = "attachments") {
                val fileIO = androidx.compose.runtime.remember { createPlatformFileIO() }
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("附件", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        Text("${task.attachments.size}", color = colors.secondaryText, fontSize = 12.sp)
                        OrbitIconButton(OrbitIconName.plus, "添加附件", onClick = {
                            fun addBytes(bytes: ByteArray?, fileName: String?) {
                                if (bytes == null) return
                                val name = fileName ?: "附件"
                                val currentBytes = task.attachments.sumOf { it.size }
                                if (!AttachmentLimits.canAdd(task.attachments.size, currentBytes, bytes.size.toLong())) {
                                    state.showToast("附件超限：单任务最多 20 个 / 50MB（单文件 ≤50MB）")
                                } else {
                                    val ok = state.repo.addAttachment(taskId, name, mimeTypeOf(name), bytes.b64())
                                    state.showToast(if (ok) "已添加附件：$name" else "附件超限：单任务最多 20 个 / 50MB（单文件 ≤50MB）")
                                }
                            }
                            overlay.show {
                                OrbitSheet(title = "添加附件", onDismiss = overlay::dismiss) {
                                    OrbitActionRow(
                                        OrbitIconName.folder,
                                        "从文件选择",
                                        onClick = {
                                            overlay.dismiss()
                                            fileIO.importBytes(arrayOf("*/*")) { bytes, fileName ->
                                                addBytes(bytes, fileName)
                                            }
                                        },
                                        trailing = null,
                                    )
                                    OrbitActionRow(
                                        OrbitIconName.plus,
                                        "拍照",
                                        onClick = {
                                            overlay.dismiss()
                                            fileIO.captureImage { bytes, fileName ->
                                                addBytes(bytes, fileName)
                                            }
                                        },
                                        trailing = null,
                                    )
                                }
                            }
                        }, size = 16.dp)
                    }
                    if (task.attachments.isEmpty()) {
                        Text("添加图片、PDF 或文本（≤50MB，随 JSON 备份迁移）", color = colors.deactivatedText, fontSize = 12.sp)
                    }
                    task.attachments.forEach { attachment ->
                        val isImage = attachment.mimeType.startsWith("image/")
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    val bytes = attachment.dataBase64.unb64()
                                    if (isImage) {
                                        // 走根 Overlay 层栈：Esc/系统返回先关预览、不退出详情，
                                        // 且预览期间全局快捷键让位（C61 弹层守卫同口径）。
                                        overlay.show {
                                            AttachmentPreviewOverlay(attachment) { overlay.dismiss() }
                                        }
                                    } else {
                                        fileIO.openBytes(attachment.fileName, bytes, attachment.mimeType) { ok ->
                                            state.showToast(if (ok) "已打开附件" else "未找到可用应用，请导出后打开")
                                        }
                                    }
                                }
                                .padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            AttachmentThumb(attachment)
                            Spacer(Modifier.width(8.dp))
                            Column(Modifier.weight(1f)) {
                                Text(attachment.fileName, color = colors.bodyText, fontSize = 13.sp, maxLines = 1)
                                Text(
                                    "${attachment.size / 1024} KB · ${attachment.mimeType}" + if (isImage) " · 点按预览" else " · 点按打开",
                                    color = colors.secondaryText,
                                    fontSize = 10.sp,
                                )
                            }
                            OrbitIconButton(OrbitIconName.fileText, "导出附件", onClick = {
                                fileIO.exportBytes(attachment.fileName, attachment.dataBase64.unb64(), attachment.mimeType) { ok ->
                                    state.showToast(if (ok) "已导出附件" else "已取消")
                                }
                            }, size = 14.dp)
                            OrbitIconButton(OrbitIconName.x, "删除附件", onClick = {
                                cn.wait.orbit.cmp.ui.sheets.showConfirm(
                                    overlay,
                                    "删除附件",
                                    "「${attachment.fileName}」将从任务与备份中移除，删除后不可恢复。",
                                    "删除",
                                    true,
                                ) {
                                    state.repo.deleteAttachment(taskId, attachment.id)
                                }
                            }, size = 14.dp)
                        }
                    }
                }
            }
            item(key = "reminders") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("提醒", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        OrbitIconButton(OrbitIconName.plus, "添加提醒", onClick = {
                            showReminderPickerAdvanced(
                                overlay,
                                task.dueDate,
                                task.dueTime,
                                task.startDate,
                                task.startTime,
                                task.durationMinutes,
                                holidays = state.repo.data.holidays,
                            ) { at ->
                                if (at != null) state.repo.addReminder(taskId, at)
                            }
                        }, size = 16.dp)
                    }
                    if (task.reminders.isEmpty()) {
                        Text("暂无提醒", color = colors.deactivatedText, fontSize = 12.sp)
                    }
                    task.reminders.forEach { reminder ->
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            OrbitIcon(OrbitIconName.bell, colors.accent, size = 16.dp)
                            Spacer(Modifier.width(8.dp))
                            Column(
                                modifier = Modifier.weight(1f).clickable {
                                    // 对齐 Flutter：提醒编辑走同一「预设档 + 具体时间 + 清除」选择器，
                                    // 初值取当前提醒时刻。
                                    showReminderPickerAdvanced(
                                        overlay,
                                        task.dueDate,
                                        task.dueTime,
                                        task.startDate,
                                        task.startTime,
                                        task.durationMinutes,
                                        holidays = state.repo.data.holidays,
                                        initialMs = reminder.remindAt,
                                    ) { at ->
                                        if (at != null) {
                                            state.repo.updateReminder(
                                                taskId = taskId,
                                                reminderId = reminder.id,
                                                remindAt = at,
                                                isConstant = reminder.isConstant,
                                            )
                                            state.showToast("已更新提醒")
                                        } else {
                                            state.repo.deleteReminder(taskId, reminder.id)
                                            state.showToast("已移除提醒")
                                        }
                                    }
                                },
                            ) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(formatReminderAt(reminder.remindAt), color = colors.bodyText, fontSize = 13.sp)
                                    Spacer(Modifier.width(6.dp))
                                    Text(relativeFromNow(reminder.remindAt), color = colors.secondaryText, fontSize = 11.sp)
                                }
                                if (reminder.isConstant) {
                                    Text(
                                        "持续提醒 · ${cn.wait.orbit.cmp.data.ConstantInterval.label(reminder.intervalMs ?: 0)}",
                                        color = colors.accent,
                                        fontSize = 10.sp,
                                    )
                                }
                                if (task.repeatMode != 0 || task.repeatDays != 0 || task.repeatWeekdays != 0) {
                                    Text(repeatLabel(task), color = colors.accent, fontSize = 10.sp)
                                }
                            }
                            Text(
                                if (reminder.isConstant) "持续" else "单次",
                                color = if (reminder.isConstant) colors.accent else colors.deactivatedText,
                                fontSize = 11.sp,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(
                                        (if (reminder.isConstant) colors.accent else colors.secondaryText)
                                            .copy(alpha = 0.10f),
                                    )
                                    .clickable {
                                        showConstantIntervalSheet(
                                            overlay,
                                            currentMs = reminder.intervalMs,
                                            isConstant = reminder.isConstant,
                                        ) { enabled, interval ->
                                            state.repo.setReminderConstant(taskId, reminder.id, enabled, interval)
                                            state.showToast(if (enabled) "已开启持续提醒" else "已关闭持续提醒")
                                        }
                                    }
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                            )
                            Spacer(Modifier.width(6.dp))
                            Text(
                                "稍后 1h",
                                color = colors.accent,
                                fontSize = 11.sp,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(colors.accent.copy(alpha = 0.10f))
                                    .clickable {
                                        state.repo.snoozeReminder(taskId, reminder.id, 60)
                                        state.showToast("已推迟 1 小时")
                                    }
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                            )
                            OrbitIconButton(OrbitIconName.x, "删除提醒", onClick = {
                                showConfirm(
                                    overlay,
                                    "删除提醒",
                                    "「${formatReminderAt(reminder.remindAt)}」删除后该时间不再通知。",
                                    "删除",
                                    true,
                                ) {
                                    state.repo.deleteReminder(taskId, reminder.id)
                                }
                            }, size = 14.dp)
                        }
                    }
                }
            }
            item(key = "relations") {
                OrbitCardBox {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("关联", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        OrbitIconButton(OrbitIconName.plus, "添加关联", onClick = {
                            showRelationPicker(state, overlay, taskId)
                        }, size = 16.dp)
                    }
                    val relations = state.repo.relationsOf(taskId)
                    if (relations.isEmpty()) {
                        Text("暂无关联", color = colors.deactivatedText, fontSize = 12.sp)
                    }
                    relations.forEach { relation ->
                        val peer = state.repo.task(relation.otherTaskId)
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(
                                modifier = Modifier.weight(1f).clickable {
                                    peer?.let {
                                        overlay.dismiss()
                                        state.openTask(it.id)
                                    }
                                },
                            ) {
                                Text(
                                    (peer?.title ?: "任务 #${relation.otherTaskId}") +
                                        if (peer?.done == true) "（已完成）" else "",
                                    color = if (peer?.done == true) colors.deactivatedText else colors.bodyText,
                                    fontSize = 13.sp,
                                    maxLines = 1,
                                )
                                Text(
                                    state.repo.relationTypeLabel(relation.relationType),
                                    color = colors.secondaryText,
                                    fontSize = 10.sp,
                                )
                            }
                            OrbitIconButton(OrbitIconName.x, "移除关联", onClick = {
                                showConfirm(
                                    overlay,
                                    "移除关联",
                                    "将从本任务移除与「${peer?.title ?: "任务 #${relation.otherTaskId}"}」的关联。",
                                    "移除",
                                    true,
                                ) {
                                    state.repo.deleteRelation(relation.id)
                                }
                            }, size = 14.dp)
                        }
                    }
                }
            }
            item(key = "comments") {
                DetailCommentsCard(state, overlay, task)
            }
            if (task.activities.isNotEmpty()) {
                item(key = "activity") {
                    OrbitCardBox {
                        Text("活动", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        val shownActivities = task.activities.takeLast(activityLimit).reversed()
                        shownActivities.forEach { activity ->
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(Modifier.size(5.dp).clip(CircleShape).background(colors.deactivatedText))
                                Spacer(Modifier.width(8.dp))
                                Text(
                                    cn.wait.orbit.cmp.data.ActivityFormat.describe(activity.kind, activity.detail),
                                    color = colors.secondaryText,
                                    fontSize = 12.sp,
                                    modifier = Modifier.weight(1f),
                                )
                                Text(formatReminderAt(activity.at), color = colors.deactivatedText, fontSize = 10.sp)
                            }
                        }
                        if (task.activities.size > activityLimit) {
                            Text(
                                "仅显示最近 $activityLimit 条操作",
                                color = colors.deactivatedText,
                                fontSize = 11.sp,
                                modifier = Modifier.padding(top = 4.dp),
                            )
                        }
                        if (activityLimit < 100 && task.activities.size > activityLimit) {
                            Text(
                                "显示更多",
                                color = colors.accent,
                                fontSize = 12.sp,
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .clickable { activityLimit = 100 }
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            )
                        }
                    }
                }
            }
            item(key = "danger") {
                OrbitCardBox(padding = PaddingValues(vertical = 2.dp)) {
                    OrbitActionRow(
                        icon = OrbitIconName.layers2,
                        title = "复制任务",
                        onClick = {
                            val copyId = state.undoable("已复制任务") { state.repo.duplicateTask(taskId) }
                            if (copyId != null) state.openTask(copyId)
                        },
                        trailing = null,
                    )
                    OrbitDivider(Modifier.padding(start = 48.dp))
                    OrbitActionRow(
                        icon = OrbitIconName.trash2,
                        title = "删除任务",
                        danger = true,
                        onClick = {
                            val days = state.repo.settings.trashRetentionDays
                            val message = if (days <= 0) {
                                "任务将移入回收站，回收站永久保留，可随时恢复。"
                            } else {
                                "任务将移入回收站，可在 $days 天内恢复。"
                            }
                            showConfirm(overlay, "删除任务", message, "删除", true) {
                                state.deleteTaskWithUndo(taskId)
                                state.back()
                            }
                        },
                        trailing = null,
                    )
                }
            }
        }
        }
    }
}

/** 图片附件缩略图：≤1MB 才解码，避免大图缩略把整份位图读进内存。 */
@Composable
private fun AttachmentThumb(attachment: Attachment) {
    val colors = OrbitTheme.colors
    val isImage = attachment.mimeType.startsWith("image/")
    val bitmap = if (isImage && attachment.size <= 1_000_000) {
        remember(attachment.id) {
            decodeImageBitmap(attachment.dataBase64.unb64(), maxDimension = 128)
        }
    } else {
        null
    }
    if (bitmap != null) {
        Image(
            bitmap = bitmap,
            contentDescription = attachment.fileName,
            contentScale = ContentScale.Crop,
            modifier = Modifier.size(32.dp).clip(RoundedCornerShape(8.dp)),
        )
    } else {
        OrbitIcon(
            if (isImage) OrbitIconName.paperclip else OrbitIconName.fileText,
            colors.iconText,
            size = 16.dp,
        )
    }
}

/**
 * 图片全屏预览（对齐 Flutter：点按任意处关闭 + 双指缩放）。
 * 只对 image 类型附件生效；非图片走「导出附件」由系统应用打开。
 */
@Composable
private fun AttachmentPreviewOverlay(attachment: Attachment, onDismiss: () -> Unit) {
    var scale by remember { mutableStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
        val bitmap = remember(attachment.id) {
            decodeImageBitmap(attachment.dataBase64.unb64())
        }
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.92f))
            .pointerInput(Unit) {
                detectTransformGestures { _, pan, zoom, _ ->
                    val next = (scale * zoom).coerceIn(1f, 5f)
                    scale = next
                    offset = if (next > 1f) offset + pan else Offset.Zero
                }
            }
            .clickable(onClick = onDismiss),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) {
            Image(
                bitmap = bitmap,
                contentDescription = attachment.fileName,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxWidth()
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        translationX = offset.x
                        translationY = offset.y
                    },
            )
        } else {
            Text("无法预览该图片", color = Color.White, fontSize = 14.sp)
        }
    }
}

/** 子任务区：进度条 + 行内加子级/提顶层/转独立/删除 + 底部行内草稿（对齐 Flutter 详情页）。 */
@Composable
private fun DetailSubtasksCard(state: OrbitAppState, overlay: OrbitOverlayState, task: Task) {
    val colors = OrbitTheme.colors
    val taskId = task.id
    var draft by remember { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }
    var parentId by remember { mutableStateOf<Long?>(null) }
    val focus = remember { FocusRequester() }
    val rows = remember(task.subtasks) { flattenSubtasks(task.subtasks) }
    val done = task.subtasks.count { it.done }
    val progress = if (task.subtasks.isEmpty()) 0f else done.toFloat() / task.subtasks.size

    fun submit() {
        val title = draft.trim()
        if (title.isEmpty()) return
        state.repo.addSubtask(taskId, title, parentId = parentId)
        draft = ""
        adding = false
        parentId = null
    }

    fun startAdding(under: Long?) {
        draft = ""
        parentId = under
        adding = true
    }

    fun cancelAdding() {
        draft = ""
        parentId = null
        adding = false
    }

    fun confirmDelete(subtask: Subtask) {
        val childCount = countDescendants(state.repo.task(taskId)?.subtasks.orEmpty(), subtask.id)
        showConfirm(
            overlay,
            "删除子任务",
            if (childCount > 0) "确定要删除「${subtask.title}」吗？其下 $childCount 个子任务将一并删除。"
            else "确定要删除「${subtask.title}」吗？",
            "删除",
            true,
        ) { state.repo.deleteSubtask(taskId, subtask.id) }
    }

    LaunchedEffect(adding, parentId) {
        if (adding) runCatching { focus.requestFocus() }
    }

    OrbitCardBox {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("子任务", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            Text("$done/${task.subtasks.size}", color = colors.secondaryText, fontSize = 12.sp)
        }
        if (task.subtasks.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                progress = progress.coerceIn(0f, 1f),
                height = 4.dp,
                colors = ProgressIndicatorDefaults.progressIndicatorColors(
                    foregroundColor = colors.accent,
                    backgroundColor = colors.accent.copy(alpha = 0.15f),
                ),
            )
            Spacer(Modifier.height(6.dp))
        } else {
            Text("拆成更小的步骤，完成进度会自动计算。", color = colors.deactivatedText, fontSize = 12.sp)
        }
        rows.forEach { row ->
            val subtask = row.subtask
            SubtaskRow(
                subtask = subtask,
                depth = row.depth,
                onToggle = { state.repo.toggleSubtask(taskId, subtask.id) },
                onAddChild = { startAdding(subtask.id) },
                onLift = if (row.depth > 0) ({ state.repo.liftSubtask(taskId, subtask.id) }) else null,
                onPromote = { state.undoable("已转为独立任务") { state.repo.promoteSubtask(taskId, subtask.id) } },
                onDelete = { confirmDelete(subtask) },
            )
            if (adding && parentId == subtask.id) {
                SubtaskDraftRow(
                    modifier = Modifier.padding(start = ((row.depth + 1) * 16).dp, top = 4.dp),
                    draft = draft,
                    onDraftChange = { draft = TextInputPolicy.limit(it) },
                    focus = focus,
                    onSubmit = ::submit,
                    onCancel = ::cancelAdding,
                )
            }
        }
        if (adding && parentId == null) {
            SubtaskDraftRow(
                modifier = Modifier.padding(top = 4.dp),
                draft = draft,
                onDraftChange = { draft = TextInputPolicy.limit(it) },
                focus = focus,
                onSubmit = ::submit,
                onCancel = ::cancelAdding,
            )
        }
        if (!adding) {
            OrbitTextButton("添加子任务", onClick = { startAdding(null) })
        }
    }
}

@Composable
private fun SubtaskDraftRow(
    modifier: Modifier,
    draft: String,
    onDraftChange: (String) -> Unit,
    focus: FocusRequester,
    onSubmit: () -> Unit,
    onCancel: () -> Unit,
) {
    val colors = OrbitTheme.colors
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        OrbitTextField(
            value = draft,
            onValueChange = onDraftChange,
            placeholder = "子任务标题",
            modifier =
                Modifier
                    .weight(1f)
                    .onPreviewKeyEvent { event ->
                        val submitKey =
                            event.type == KeyEventType.KeyDown &&
                                (event.key == Key.Enter || event.key == Key.NumPadEnter)
                        if (TextInputPolicy.isSubmitShortcut(event.isCtrlPressed || event.isMetaPressed, submitKey)) {
                            onSubmit()
                            true
                        } else {
                            false
                        }
                    },
            singleLine = true,
            focusRequester = focus,
        )
        OrbitIconButton(OrbitIconName.x, "取消添加", onClick = onCancel, tint = colors.secondaryText, size = 16.dp, compact = true)
        OrbitIconButton(OrbitIconName.check, "确定", onClick = onSubmit, tint = colors.accent, size = 18.dp, compact = true)
    }
}

@Composable
private fun SubtaskRow(
    subtask: Subtask,
    depth: Int,
    onToggle: () -> Unit,
    onAddChild: () -> Unit,
    onLift: (() -> Unit)?,
    onPromote: () -> Unit,
    onDelete: () -> Unit,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = (depth * 16).dp, top = 2.dp, bottom = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitCheckbox(
            checked = subtask.done,
            onClick = onToggle,
            size = OrbitDimens.subtaskCheckboxSize,
        )
        Spacer(Modifier.width(8.dp))
        OrbitStrikethroughText(
            text = subtask.title,
            done = subtask.done,
            color = colors.bodyText,
            doneColor = colors.deactivatedText,
            fontSize = 15.sp,
            modifier = Modifier.weight(1f).clickable(onClick = onToggle),
        )
        OrbitIconButton(OrbitIconName.plus, "添加子级", onClick = onAddChild, tint = colors.secondaryText, size = 14.dp, compact = true)
        if (onLift != null) {
            OrbitIconButton(OrbitIconName.arrowUpDown, "提到顶层", onClick = onLift, tint = colors.secondaryText, size = 14.dp, compact = true)
        }
        OrbitIconButton(OrbitIconName.moveRight, "转为独立任务", onClick = onPromote, tint = colors.secondaryText, size = 14.dp, compact = true)
        OrbitIconButton(OrbitIconName.x, "删除子任务", onClick = onDelete, tint = colors.secondaryText, size = 14.dp, compact = true)
    }
}

/** 评论区：灰底圆角块 + 相对时间 + 删除确认 + 底部内联输入条（预览限高 3 条）。 */
@Composable
private fun DetailCommentsCard(state: OrbitAppState, overlay: OrbitOverlayState, task: Task) {
    val colors = OrbitTheme.colors
    val taskId = task.id
    var draft by remember { mutableStateOf("") }

    fun submit() {
        val content = draft.trim()
        if (content.isEmpty()) return
        state.repo.addComment(taskId, content)
        draft = ""
    }

    OrbitCardBox {
        Text("评论", color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        Spacer(Modifier.height(6.dp))
        if (task.comments.isEmpty()) {
            Text("暂无评论", color = colors.secondaryText.copy(alpha = 0.5f), fontSize = 13.sp)
        } else {
            if (task.comments.size > 3) {
                Text("共 ${task.comments.size} 条评论 · 上下滑动查看", color = colors.secondaryText, fontSize = 12.sp)
                Spacer(Modifier.height(6.dp))
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 252.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                task.comments.forEach { comment ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(OrbitShapes.small)
                            .background(colors.surfaceSecondary)
                            .padding(10.dp),
                    ) {
                        Text(comment.content, color = colors.bodyText, fontSize = 15.sp)
                        Spacer(Modifier.height(4.dp))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                formatRelativeTime(comment.createdAt),
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                modifier = Modifier.weight(1f),
                            )
                            OrbitIconButton(OrbitIconName.trash2, "删除评论", onClick = {
                                showConfirm(
                                    overlay,
                                    "删除评论",
                                    "确定要删除这条评论吗？此操作无法撤销。",
                                    "删除",
                                    true,
                                ) { state.repo.deleteComment(taskId, comment.id) }
                            }, tint = colors.secondaryText, size = 14.dp, compact = true)
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        OrbitDivider()
        Spacer(Modifier.height(10.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            OrbitTextField(
                value = draft,
                onValueChange = { draft = TextInputPolicy.limit(it) },
                placeholder = "输入评论...",
                modifier =
                    Modifier
                        .weight(1f)
                        .onPreviewKeyEvent { event ->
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
                singleLine = false,
                maxLines = 4,
            )
            Spacer(Modifier.width(8.dp))
            OrbitIconButton(
                OrbitIconName.send,
                "发送",
                onClick = ::submit,
                tint = colors.accent,
                size = OrbitDimens.iconSizeMd,
            )
        }
    }
}

private fun countDescendants(all: List<Subtask>, parentId: Long): Int {
    var count = 0
    var frontier = listOf(parentId)
    while (frontier.isNotEmpty()) {
        val children = all.filter { it.parentId in frontier }
        count += children.size
        frontier = children.map { it.id }
    }
    return count
}

/** 项目编辑：名称、颜色、上级、回顾周期；新建与编辑共用（parentId 预填子项目）。 */
@Composable
fun ProjectEditScreen(state: OrbitAppState, projectId: Long?, initialParentId: Long? = null) {
    val overlay = LocalOverlay.current
    val colors = OrbitTheme.colors
    val existing = projectId?.let { id -> state.repo.projects.firstOrNull { it.id == id } }
    if (projectId != null && existing == null) {
        // 路由携带的项目 id 已删除/不存在：不再退化成「新建项目」表单。
        OrbitGlassHeaderPage(
            header = {
                OrbitPageHeader(title = "编辑项目", onBack = { state.back() })
            },
        ) {
            Box(
                modifier = Modifier.fillMaxSize().padding(top = 56.dp + 8.dp),
                contentAlignment = Alignment.Center,
            ) {
                OrbitEmptyState(OrbitIconName.folderOpen, "项目不存在或已删除")
            }
        }
        return
    }
    var name by remember(existing) { mutableStateOf(existing?.title ?: "") }
    var colorHex by remember(existing) { mutableStateOf(existing?.hexColor ?: "#3B82F6") }
    var parentId by remember(existing, initialParentId) {
        mutableStateOf(existing?.parentId ?: initialParentId)
    }
    var reviewDays by remember(existing) { mutableStateOf(existing?.reviewIntervalDays) }
    var viewMode by remember(existing) {
        mutableStateOf(projectId?.let { state.repo.projectViewMode(it) })
    }

    fun save() {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) {
            state.showToast("项目名称不能为空")
            return
        }
        val ok = runCatching {
            if (existing == null) {
                val id = state.repo.createProject(trimmed, colorHex, parentId)
                state.repo.setProjectReviewInterval(id, reviewDays)
                viewMode?.let { state.repo.setProjectViewMode(id, it) }
            } else {
                state.repo.updateProject(existing.id) {
                    it.copy(title = trimmed, hexColor = colorHex, parentId = parentId)
                }
                state.repo.setProjectReviewInterval(existing.id, reviewDays)
                if (viewMode == null) {
                    state.repo.clearProjectViewMode(existing.id)
                } else {
                    state.repo.setProjectViewMode(existing.id, viewMode!!)
                }
            }
        }.isSuccess
        if (ok) {
            state.showToast(if (existing == null) "项目已创建" else "已保存")
            state.back()
        } else {
            state.showToast("保存失败")
        }
    }

    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = if (existing == null) "新建项目" else "编辑项目",
            onBack = { state.back() },
            actions = {
                OrbitIconButton(OrbitIconName.check, "保存", onClick = { save() }, tint = colors.accent)
                if (existing != null) {
                    OrbitIconButton(OrbitIconName.ellipsis, "更多操作", onClick = {
                        overlay.show {
                            OrbitSheet(title = "项目操作", onDismiss = overlay::dismiss) {
                                val archived = existing.archived
                                OrbitActionRow(
                                    icon = if (archived) OrbitIconName.folderOpen else OrbitIconName.archive,
                                    title = if (archived) "取消归档" else "归档项目",
                                    onClick = {
                                        overlay.dismiss()
                                        showConfirm(
                                            overlay,
                                            if (archived) "取消归档" else "归档项目",
                                            if (archived) {
                                                "确定要将「${existing.title}」恢复到项目列表吗？"
                                            } else {
                                                "确定要归档「${existing.title}」吗？归档后项目从列表收起，可在「已归档」中恢复。"
                                            },
                                            if (archived) "恢复" else "归档",
                                            false,
                                        ) {
                                            if (archived) {
                                                state.repo.restoreProject(existing.id)
                                                state.showToast("已恢复到项目列表")
                                            } else {
                                                state.repo.archiveProject(existing.id)
                                                state.showToast("项目已归档")
                                            }
                                            state.back()
                                        }
                                    },
                                    trailing = null,
                                )
                                OrbitDivider(Modifier.padding(start = 48.dp))
                                OrbitActionRow(
                                    icon = OrbitIconName.trash2,
                                    title = "删除项目",
                                    danger = true,
                                    onClick = {
                                        overlay.dismiss()
                                        val open = state.repo.openCount(existing.id)
                                        if (open > 0) {
                                            showConfirm(
                                                overlay,
                                                "无法删除",
                                                "该项目下还有 $open 条未完成任务，请先清空或移走任务后再删除。",
                                                "我知道了",
                                                false,
                                                cancelLabel = null,
                                            ) {}
                                        } else {
                                            showConfirm(
                                                overlay,
                                                "删除项目",
                                                "确定要删除项目「${existing.title}」吗？该操作不可撤销。",
                                                "删除",
                                                true,
                                            ) {
                                                state.repo.deleteProject(existing.id)
                                                state.showToast("项目已删除")
                                                // 被删项目仍在栈上会留下空列表：回清单根（对齐 Flutter）。
                                                state.selectModule(cn.wait.orbit.cmp.data.model.NavModule.SIDEBAR)
                                            }
                                        }
                                    },
                                    trailing = null,
                                )
                            }
                        }
                    })
                }
            },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 56.dp + 16.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            item(key = "name") {
                OrbitCardBox {
                    Text("项目名称", color = colors.secondaryText, fontSize = 12.sp)
                    Spacer(Modifier.padding(top = 6.dp))
                    cn.wait.orbit.cmp.ui.components.OrbitTextField(name, { name = it }, "如：工作 / 学习")
                }
            }
            item(key = "color") {
                OrbitCardBox {
                    Text("清单颜色", color = colors.secondaryText, fontSize = 12.sp)
                    Spacer(Modifier.padding(top = 8.dp))
                    ColorSwatchRow(
                        selected = colorHex,
                        allowCustom = true,
                        palette = ProjectPaletteHexes,
                        includeNoColor = true,
                    ) { colorHex = it }
                }
            }
            item(key = "parent") {
                OrbitCardBox {
                    Text("上级项目", color = colors.secondaryText, fontSize = 12.sp)
                    Text(
                        "候选已排除本项目与其全部后代，避免形成环。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                    Spacer(Modifier.padding(top = 8.dp))
                    val excluded = projectId?.let { id ->
                        cn.wait.orbit.cmp.data.descendantProjectIds(state.repo.projects, id) + id
                    } ?: emptySet()
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                    ) {
                        OrbitChip("无", parentId == null, onClick = { parentId = null })
                        state.repo.projects
                            .filter { it.id !in excluded && !it.archived }
                            .forEach { project ->
                                OrbitChip(
                                    project.title,
                                    parentId == project.id,
                                    onClick = { parentId = project.id },
                                    dotColor = hexColor(project.hexColor),
                                )
                            }
                    }
                }
            }
            item(key = "review") {
                OrbitCardBox {
                    Text("回顾周期", color = colors.secondaryText, fontSize = 12.sp)
                    Text("到期后出现在「项目回顾」中，帮助你定期清理项目。", color = colors.deactivatedText, fontSize = 11.sp)
                    Spacer(Modifier.padding(top = 8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.horizontalScroll(rememberScrollState())) {
                        val presets = listOf<Pair<Int?, String>>(null to "关闭") +
                            cn.wait.orbit.cmp.data.ReviewFormat.presets.map { it.first as Int? to it.second }
                        presets.forEach { (days, label) ->
                            OrbitChip(label, reviewDays == days, onClick = { reviewDays = days })
                        }
                    }
                }
            }
            item(key = "view") {
                OrbitCardBox {
                    Text("视图类型", color = colors.secondaryText, fontSize = 12.sp)
                    Text(
                        "打开该清单时使用的视图档；点击卡片选择。",
                        color = colors.deactivatedText,
                        fontSize = 11.sp,
                    )
                    Spacer(Modifier.padding(top = 8.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        TaskViewMode.entries.forEach { mode ->
                            ProjectViewTypeCard(
                                mode = mode,
                                selected = viewMode == mode,
                                onClick = { viewMode = mode },
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
        }
    }
}

/** 项目编辑「视图类型」预览卡（对齐 Flutter `_viewTypeCard`）：灰底框 + 线框示意 + 选中打勾。 */
@Composable
private fun ProjectViewTypeCard(
    mode: TaskViewMode,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    Column(
        modifier = modifier.clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(10.dp))
                .background(colors.surfaceSecondary)
                .border(
                    if (selected) 1.5.dp else 1.dp,
                    if (selected) colors.accent else colors.outline,
                    RoundedCornerShape(10.dp),
                )
                .padding(8.dp),
        ) {
            ProjectViewPreview(mode)
            if (selected) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .size(16.dp)
                        .clip(CircleShape)
                        .background(colors.accent),
                    contentAlignment = Alignment.Center,
                ) {
                    OrbitIcon(OrbitIconName.check, colors.onAccent, size = 10.dp, strokeWidth = 3f)
                }
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(
            "${mode.label}视图",
            color = if (selected) colors.accent else colors.secondaryText,
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

/** 四档视图线框示意（纯几何，不是真实数据渲染；对齐 Flutter `_ViewPreview`）。 */
@Composable
private fun ProjectViewPreview(mode: TaskViewMode) {
    val colors = OrbitTheme.colors
    Box(modifier = Modifier.fillMaxWidth().height(56.dp)) {
        when (mode) {
            TaskViewMode.LIST -> Column(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                repeat(3) { i ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            modifier = Modifier
                                .size(8.dp)
                                .clip(RoundedCornerShape(3.dp))
                                .border(1.dp, colors.outline, RoundedCornerShape(3.dp)),
                        )
                        Spacer(Modifier.width(6.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            PreviewBar(if (i == 1) 0.6f else 0.8f, colors.outline)
                            Spacer(Modifier.height(2.dp))
                            PreviewBar(0.35f, colors.divider)
                        }
                    }
                }
            }
            TaskViewMode.BOARD -> Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.Top,
            ) {
                val heights = listOf(listOf(16, 10), listOf(10, 16), listOf(16, 10))
                heights.forEach { column ->
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        column.forEach { h ->
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(h.dp)
                                    .clip(RoundedCornerShape(3.dp))
                                    .background(colors.divider),
                            )
                        }
                    }
                }
            }
            TaskViewMode.TABLE -> Column(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                repeat(3) { row ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        repeat(3) { col ->
                            Box(
                                modifier = Modifier
                                    .weight(if (col == 0) 1.4f else 1f)
                                    .height(3.dp)
                                    .background(if (row == 0) colors.outline else colors.divider),
                            )
                        }
                    }
                }
            }
            TaskViewMode.MATRIX -> Column(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                repeat(2) {
                    Row(
                        modifier = Modifier.weight(1f),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        repeat(2) { col ->
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxSize()
                                    .clip(RoundedCornerShape(3.dp))
                                    .border(1.dp, colors.outline, RoundedCornerShape(3.dp))
                                    .padding(6.dp),
                                contentAlignment = Alignment.CenterStart,
                            ) {
                                PreviewBar(0.55f, if (col == 0) colors.outline else colors.divider)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PreviewBar(widthFraction: Float, color: Color) {
    Box(
        modifier = Modifier
            .fillMaxWidth(widthFraction)
            .height(3.dp)
            .clip(RoundedCornerShape(2.dp))
            .background(color),
    )
}

/** 项目回顾中心：到期的项目与「稍后/已回顾/开始回顾」动作（对齐 Flutter review_center_page.dart）。 */
@Composable
fun ReviewCenterScreen(state: OrbitAppState, projectId: Long?) {
    val colors = OrbitTheme.colors
    val overlay = LocalOverlay.current
    val due = state.repo.projectsDueForReview()
    val todayDay = todayLocal().epochDay()
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
                title = "回顾",
                subtitle = "${due.size} 个待回顾",
                onBack = { state.back() },
            )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 56.dp + 16.dp,
                bottom = orbitBottomNavClearance(extra = 16.dp),
            ),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (due.isEmpty()) {
                item {
                    OrbitCardBox {
                        Text(
                            "暂时没有到期的项目回顾。给项目设置回顾周期后，到期会出现在这里。",
                            color = colors.secondaryText,
                            fontSize = 13.sp,
                        )
                    }
                }
            }
            due.forEach { project ->
                val interval = project.reviewIntervalDays ?: 0
                val overdueDays = cn.wait.orbit.cmp.data.ReviewFormat.overdueDays(
                    interval,
                    project.reviewLastAt,
                    todayDay,
                    project.reviewSnoozeUntil,
                )
                val overdue = overdueDays > 0
                val meta = cn.wait.orbit.cmp.data.ReviewFormat.rowMeta(
                    intervalDays = interval,
                    lastReviewedDay = project.reviewLastAt,
                    todayDay = todayDay,
                    openCount = state.repo.openCount(project.id),
                )
                item(key = project.id) {
                    OrbitCardBox {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(
                                Modifier.size(10.dp).clip(CircleShape).background(
                                    if (project.hexColor.isBlank()) colors.secondaryText else hexColor(project.hexColor),
                                ),
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(
                                project.title,
                                color = colors.titleText,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            Spacer(Modifier.width(8.dp))
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(6.dp))
                                    .background(
                                        if (overdue) OrbitOverdueRed.copy(alpha = 0.12f) else colors.surfaceSecondary,
                                    )
                                    .padding(horizontal = 8.dp, vertical = 2.dp),
                            ) {
                                Text(
                                    cn.wait.orbit.cmp.data.ReviewFormat.overdueLabel(overdueDays),
                                    color = if (overdue) OrbitOverdueRed else colors.secondaryText,
                                    fontSize = 12.sp,
                                )
                            }
                        }
                        Spacer(Modifier.height(4.dp))
                        Text(meta, color = colors.secondaryText, fontSize = 13.sp)
                        Spacer(Modifier.height(8.dp))
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Spacer(Modifier.weight(1f))
                            OrbitChip("稍后一周", false, onClick = {
                                state.repo.snoozeProjectReview(project.id, 7)
                                state.showToast("已暂缓一周")
                            })
                            OrbitChip("已回顾", false, onClick = {
                                state.repo.markProjectReviewed(project.id)
                                val next = cn.wait.orbit.cmp.data.ReviewFormat.intervalLabel(project.reviewIntervalDays)
                                state.showToast("已标记回顾，下次到期${next}后")
                            })
                            OrbitChip("开始回顾", true, onClick = {
                                overlay.show {
                                    cn.wait.orbit.cmp.ui.sheets.WeeklyReviewSheet(
                                        state = state,
                                        overlay = overlay,
                                        projectId = project.id,
                                        onFinished = {
                                            state.repo.markProjectReviewed(project.id)
                                            val next = cn.wait.orbit.cmp.data.ReviewFormat.intervalLabel(project.reviewIntervalDays)
                                            state.showToast("已标记回顾，下次到期${next}后")
                                        },
                                    )
                                }
                            })
                        }
                    }
                }
            }
        }
    }
}
