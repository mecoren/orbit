package cn.wait.orbit.cmp.ui.sheets

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.io.createPlatformFileIO
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.core.time.millisToDayAndMinutes
import cn.wait.orbit.cmp.core.time.monthDayText
import cn.wait.orbit.cmp.core.time.nextMonday
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.ParsedQuickInput
import cn.wait.orbit.cmp.data.QuickActionId
import cn.wait.orbit.cmp.data.QuickParse
import cn.wait.orbit.cmp.data.ReminderPresets
import cn.wait.orbit.cmp.data.TextInputPolicy
import cn.wait.orbit.cmp.data.currentParseMinutes
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.QuickAddDefaults
import cn.wait.orbit.cmp.ui.components.OrbitActionRow
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitDivider
import cn.wait.orbit.cmp.ui.components.OrbitInfoRow
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitPrimaryButton
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitSheet
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.OrbitTonalButton
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import top.yukonga.miuix.kmp.basic.NumberPicker
import top.yukonga.miuix.kmp.basic.Text
import kotlin.time.Clock

/** 待挂附件（内存态；任务落库后转 base64 附件）。 */
class PendingImage(
    val fileName: String,
    val mimeType: String,
    val base64: String,
    val size: Long,
)

/**
 * 快速添加草稿：跨「选择器替换 Overlay」保留全部输入。
 *
 * Overlay 只有单槽内容，日期/提醒/项目等选择器打开时会替换掉面板；
 * 草稿用 Compose State 字段持有，选择完成后由 [showQuickAdd] 重开面板。
 */
class QuickAddDraft(
    defaults: QuickAddDefaults,
) {
    var title by mutableStateOf("")
    var description by mutableStateOf("")
    var dueDate by mutableStateOf(defaults.dueDate)
    var dueTime by mutableStateOf(defaults.dueTime)
    var startDate by mutableStateOf<Int?>(null)
    var durationMinutes by mutableStateOf<Int?>(null)
    var percentDone by mutableStateOf(0)
    var priority by mutableStateOf(0)
    var status by mutableStateOf(cn.wait.orbit.cmp.data.model.TaskStatus.PENDING)
    var projectId by mutableStateOf(defaults.projectId)
    var labelIds by mutableStateOf(emptyList<Long>())
    var reminderAt by mutableStateOf<Long?>(null)

    /** 工具栏手动选择标记：锁定后文本解析只补未手动设置的字段，对应 token 保留在标题中。 */
    var dueManual by mutableStateOf(false)
    var reminderManual by mutableStateOf(false)
    var priorityManual by mutableStateOf(false)
    var projectManual by mutableStateOf(false)
    var reminderConstant by mutableStateOf(false)
    var reminderIntervalMs by mutableStateOf<Long?>(null)
    var repeatDays by mutableStateOf(0)
    var repeatWeekdays by mutableStateOf(0)
    var repeatFromDone by mutableStateOf(false)
    var repeatMode by mutableStateOf(0)
    var repeatAfter by mutableStateOf(1)
    var repeatEndType by mutableStateOf(0)
    var repeatEndParam by mutableStateOf(0)
    var repeatMonthMode by mutableStateOf(0)
    var repeatNthWeek by mutableStateOf(0)
    var subtasks by mutableStateOf("")
    var images by mutableStateOf(emptyList<PendingImage>())
    var myDay: Boolean = defaults.myDay
    val favorite: Boolean = defaults.favorite
    val applyViewDueHour: Boolean = defaults.applyViewDueHour

    /** 非空 = 完整表单处于编辑态（保存走 updateTaskFromForm 而非创建）。 */
    var editingTaskId: Long? = null
    var focusPending by mutableStateOf(true)
}

private fun quickLeadText(minutes: Int): String = if (minutes % 60 == 0) "${minutes / 60}小时" else "${minutes}分钟"

private fun quickRepeatPreview(parsed: ParsedQuickInput): String {
    val prefix =
        when (parsed.repeatMode) {
            1 -> if (parsed.repeatAfter > 1) "每${parsed.repeatAfter}天" else "每天"
            2 -> if (parsed.repeatAfter > 1) "每${parsed.repeatAfter}周" else "每周"
            3 -> if (parsed.repeatAfter > 1) "每${parsed.repeatAfter}个月" else "每月"
            else -> return ""
        }
    if (parsed.repeatMode == 2 && parsed.repeatWeekdays != 0) {
        val names = listOf("一", "二", "三", "四", "五", "六", "日")
        return prefix + names.filterIndexed { index, _ -> parsed.repeatWeekdays and (1 shl index) != 0 }.joinToString("")
    }
    if (parsed.repeatMode == 3 &&
        parsed.repeatMonthMode == 1 &&
        parsed.repeatNthWeek in 1..6 &&
        parsed.repeatWeekdays.countOneBits() == 1
    ) {
        val names = listOf("一", "二", "三", "四", "五", "六", "日")
        val weekday = names[parsed.repeatWeekdays.countTrailingZeroBits()]
        val nth = if (parsed.repeatNthWeek == 6) "最后一个" else "第${parsed.repeatNthWeek}个"
        return "$prefix${nth}周$weekday"
    }
    return prefix
}

/**
 * 快速添加面板（对齐 Flutter quick_add_sheet 主路径）：
 * 标题输入 + 可配置工具栏（日期/提醒/优先级/标签/项目/图片/模板/全屏）+ 发送钮。
 */
fun showQuickAdd(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    initialTitle: String = "",
    initialImage: PendingImage? = null,
) {
    val draft = QuickAddDraft(state.quickAddDefaults())
    if (initialTitle.isNotBlank()) draft.title = initialTitle
    if (initialImage != null) draft.images = listOf(initialImage)
    openQuickAdd(state, overlay, draft)
}

/** 用同一草稿重开面板（保留给关卡/模板等入口复用草稿状态）。 */
fun openQuickAdd(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    draft: QuickAddDraft,
) {
    // 每次重开都重新请求焦点（备用入口直达时首帧尚未放置输入框）。
    draft.focusPending = true
    overlay.show {
        QuickAddSheet(state, overlay, draft)
    }
}

@Composable
fun QuickAddSheet(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    draft: QuickAddDraft,
) {
    val colors = OrbitTheme.colors
    val focus = remember { FocusRequester() }
    var focused by remember { mutableStateOf(false) }
    var submitted by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        if (draft.focusPending) {
            draft.focusPending = false
            // Miuix OverlayBottomSheet 的进场由弹层宿主在后续帧挂载；
            // 首帧 requestFocus 会落在未放置的节点上，按帧重试到真正获焦。
            repeat(4) {
                if (!focused) {
                    withFrameNanos { }
                    focus.requestFocus()
                }
            }
        }
    }
    // 层栈：选择器压在面板之上时面板保持组合，选择器收层后把焦点要回输入框
    // （IME 不因可选弹层开合而收起或失焦）。
    val overlayDepth = overlay.activeDepth
    val myDepth = remember { overlayDepth }
    var covered by remember { mutableStateOf(false) }
    LaunchedEffect(overlayDepth) {
        if (overlayDepth > myDepth) {
            covered = true
        } else if (overlayDepth == myDepth && covered) {
            covered = false
            repeat(4) {
                if (!focused) {
                    withFrameNanos { }
                    focus.requestFocus()
                }
            }
        }
    }
    val today = todayLocal()
    val lockedFields =
        buildSet {
            if (draft.dueManual) {
                add(cn.wait.orbit.cmp.data.QuickField.DUE)
                add(cn.wait.orbit.cmp.data.QuickField.REMINDER)
            }
            if (draft.reminderManual) add(cn.wait.orbit.cmp.data.QuickField.REMINDER)
            if (draft.priorityManual) add(cn.wait.orbit.cmp.data.QuickField.PRIORITY)
            if (draft.projectManual) add(cn.wait.orbit.cmp.data.QuickField.PROJECT)
        }
    val parsed =
        QuickParse.parse(
            draft.title,
            today,
            state.repo.projects,
            state.repo.labels,
            nowMinutes = currentParseMinutes(),
            locked = lockedFields,
        )
    // 预览与提交共用同一份生效值：解析补空、手动选择优先、视图默认时刻最后兜底。
    val parsedDueDate = parsed.dueDate
    val resolvedDueDate = parsedDueDate ?: draft.dueDate
    var resolvedDueTime = if (parsedDueDate != null) parsed.dueTime else draft.dueTime
    if (draft.applyViewDueHour && resolvedDueDate != null && resolvedDueTime == null) {
        resolvedDueTime = 18 * 60
    }
    val resolvedPriority = parsed.priority?.takeIf { it > 0 } ?: draft.priority
    val resolvedProjectId = parsed.projectId ?: draft.projectId
    val resolvedLabels = (parsed.labelIds + draft.labelIds).distinct()
    val resolvedDuration = parsed.durationMinutes ?: draft.durationMinutes
    val parsedRepeat = parsed.repeatMode != 0
    val resolvedRepeatMode = if (parsedRepeat) parsed.repeatMode else draft.repeatMode
    val resolvedRepeatDays = if (parsedRepeat) parsed.repeatDays else draft.repeatDays
    val resolvedRepeatWeekdays = if (parsedRepeat) parsed.repeatWeekdays else draft.repeatWeekdays
    val resolvedRepeatAfter = if (parsedRepeat) parsed.repeatAfter else draft.repeatAfter
    val resolvedRepeatMonthMode = if (parsedRepeat) parsed.repeatMonthMode else draft.repeatMonthMode
    val resolvedRepeatNthWeek = if (parsedRepeat) parsed.repeatNthWeek else draft.repeatNthWeek
    val parsedLeadReminderAt =
        parsed.reminderLeadMinutes?.let { lead ->
            if (resolvedDueDate != null && resolvedDueTime != null) {
                cn.wait.orbit.cmp.core.time
                    .dayAndMinutesToMillis(resolvedDueDate, resolvedDueTime) - lead * 60_000L
            } else {
                null
            }
        }
    val resolvedReminderAt = draft.reminderAt ?: parsedLeadReminderAt
    val previewItems =
        buildList {
            if (parsed.dueDate != null || parsed.dueTime != null) {
                cn.wait.orbit.cmp.core.time
                    .dueDateText(parsed.dueDate ?: resolvedDueDate, parsed.dueTime, today)
                    ?.let(::add)
            }
            parsed.durationMinutes?.let { add("$it 分钟") }
            parsed.reminderLeadMinutes?.let { add("提前${quickLeadText(it)}提醒") }
            if (parsed.repeatMode != 0) add(quickRepeatPreview(parsed))
            parsed.priority?.let { add("P$it") }
            parsed.projectId?.let { state.repo.project(it)?.let { project -> add("#${project.title}") } }
            val parsedLabelTitles = parsed.labelIds.mapNotNull { state.repo.label(it)?.title }
            if (parsedLabelTitles.isNotEmpty()) add(parsedLabelTitles.joinToString(" ") { "@$it" })
        }
    val (enabled, hidden) = state.repo.quickActions()
    val fileIO = remember { createPlatformFileIO() }

    fun addImage(
        bytes: ByteArray?,
        name: String?,
    ) {
        if (bytes == null) return
        if (bytes.size > cn.wait.orbit.cmp.data.AttachmentLimits.MAX_SINGLE_BYTES) {
            state.showToast("图片超过 50MB，暂不支持")
            return
        }
        val fileName = name ?: "图片"
        val mime = if (fileName.contains('.')) "image/${fileName.substringAfterLast('.').lowercase()}" else "image/*"
        draft.images = draft.images + PendingImage(fileName, mime, bytes.b64(), bytes.size.toLong())
    }

    fun pickImage(camera: Boolean) {
        if (camera) {
            fileIO.captureImage { bytes, name -> addImage(bytes, name) }
        } else {
            fileIO.importBytes(arrayOf("image/*")) { bytes, name -> addImage(bytes, name) }
        }
    }

    /** 图片来源二选一（相册 / 拍照），已有待挂图时顺带提供清空。 */
    fun showImageActions() {
        overlay.show {
            OrbitSheet(title = "图片", onDismiss = overlay::dismiss) {
                OrbitActionRow(
                    icon = OrbitIconName.folder,
                    title = "从相册选择",
                    onClick = {
                        overlay.dismiss()
                        pickImage(camera = false)
                    },
                    trailing = null,
                )
                OrbitActionRow(
                    icon = OrbitIconName.plus,
                    title = "拍照",
                    onClick = {
                        overlay.dismiss()
                        pickImage(camera = true)
                    },
                    trailing = null,
                )
                if (draft.images.isNotEmpty()) {
                    OrbitDivider()
                    OrbitActionRow(
                        icon = OrbitIconName.x,
                        title = "清空待挂图片（${draft.images.size}）",
                        danger = true,
                        onClick = {
                            draft.images = emptyList()
                            overlay.dismiss()
                        },
                        trailing = null,
                    )
                }
            }
        }
    }

    fun handleAction(id: QuickActionId) {
        when (id) {
            QuickActionId.DUE ->
                showDatePicker(
                    overlay,
                    draft.dueDate,
                    draft.dueTime,
                    holidays = state.repo.data.holidays,
                ) { day, time ->
                    draft.dueDate = day
                    draft.dueTime = time
                    draft.dueManual = true
                }
            QuickActionId.REMINDER ->
                showReminderPickerAdvanced(
                    overlay,
                    draft.dueDate,
                    draft.dueTime,
                    draft.startDate,
                    null,
                    draft.durationMinutes,
                    holidays = state.repo.data.holidays,
                ) { at ->
                    draft.reminderAt = at
                    draft.reminderManual = true
                }
            QuickActionId.PRIORITY ->
                showPriorityPicker(overlay, draft.priority) { level ->
                    draft.priority = level
                    draft.priorityManual = true
                }
            QuickActionId.LABEL -> showDraftLabelPicker(state, overlay, draft)
            QuickActionId.PROJECT ->
                showProjectPicker(state, overlay, draft.projectId) { pid ->
                    draft.projectId = pid
                    draft.projectManual = true
                }
            QuickActionId.IMAGE -> showImageActions()
            QuickActionId.TEMPLATE ->
                showTemplatePicker(state, overlay) { template ->
                    // 对齐 Flutter：选模板后进入完整表单（备注/子任务/标签/截止预填可见可改），
                    // 而不是把备注与子任务悄悄塞进快加面板的隐藏草稿。
                    val form = templateDraft(state, template)
                    overlay.dismiss()
                    showFullTaskForm(state, overlay, form)
                }
            QuickActionId.FULLSCREEN -> {
                overlay.dismiss()
                showFullTaskForm(state, overlay, draft)
            }
        }
    }

    fun submit() {
        if (submitted) return
        val title = parsed.title.trim()
        if (title.isEmpty()) {
            state.showToast("请输入任务标题")
            return
        }
        // 退场动画期间面板仍在树上：先落提交闸，挡住自动重复的快捷键与连点。
        submitted = true
        // 生效值已在组合期统一解析：解析补空、工具栏手动选择优先、视图默认时刻最后兜底。
        state.undoable("已创建任务") {
            val id =
                state.repo.createTask(
                    TaskDraft(
                        title = title,
                        description = draft.description.ifBlank { null },
                        projectId = resolvedProjectId,
                        priority = resolvedPriority,
                        dueDate = resolvedDueDate,
                        dueTime = resolvedDueTime,
                        startDate = draft.startDate ?: today.epochDay(),
                        durationMinutes = resolvedDuration,
                        percentDone = draft.percentDone,
                        repeatDays = resolvedRepeatDays,
                        repeatWeekdays = resolvedRepeatWeekdays,
                        repeatMode = resolvedRepeatMode,
                        repeatAfter = resolvedRepeatAfter,
                        repeatMonthMode = resolvedRepeatMonthMode,
                        repeatNthWeek = resolvedRepeatNthWeek,
                        repeatFromDone = draft.repeatFromDone,
                        myDay = draft.myDay,
                        favorite = draft.favorite,
                        labelIds = resolvedLabels,
                        subtaskTitles = draft.subtasks.lines().filter { it.isNotBlank() },
                        reminderAt = resolvedReminderAt,
                    ),
                )
            draft.images.forEach { state.repo.addAttachment(id, it.fileName, it.mimeType, it.base64) }
            id
        }
        overlay.dismiss()
    }

    // 对齐 Flutter `_QuickAddSheet`：无标题行/无预览胶囊，输入框 + 工具栏
    // 两段；工具栏 42 图标钮、已选展开为「图标 + 值」胶囊、更多固定、发送 40。
    OrbitSheet(
        title = null,
        onDismiss = overlay::dismiss,
        contentPadding = DpSize(OrbitDimens.space16, OrbitDimens.space16),
    ) {
        OrbitTextField(
            value = draft.title,
            onValueChange = { draft.title = it },
            placeholder = "准备做什么？",
            // R53：桌面键盘 Ctrl/Cmd+Enter 提交（与 showTextInputSheet 同一 TextInputPolicy 口径；
            // 普通 Enter 仍保留多行换行，避免与输入法候选提交冲突）。
            modifier =
                Modifier
                    .onFocusChanged { focused = it.isFocused }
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
            focusRequester = focus,
            singleLine = false,
            minLines = 1,
            maxLines = 4,
        )
        if (previewItems.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("解析", color = colors.secondaryText, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                previewItems.forEach { item ->
                    Box(
                        modifier =
                            Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(colors.accent.copy(alpha = 0.12f))
                                .padding(horizontal = 7.dp, vertical = 4.dp),
                    ) {
                        Text(
                            item,
                            color = colors.accent,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
                if (parsed.title.isNotBlank()) {
                    OrbitChip(
                        text = "清除解析",
                        selected = false,
                        onClick = { draft.title = parsed.title },
                        modifier = Modifier.semantics { contentDescription = "清除解析结果" },
                    )
                }
            }
        }
        Spacer(Modifier.height(4.dp))
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                enabled.forEach { id ->
                    QuickToolbarButton(id, draft, state, onClick = { handleAction(id) })
                }
            }
            val moreInteraction = remember { MutableInteractionSource() }
            Box(
                modifier =
                    Modifier
                        .size(42.dp)
                        .clip(CircleShape)
                        .orbitPressHighlight(moreInteraction, CircleShape)
                        .orbitHoverFocusRing(moreInteraction, cornerRadius = 21.dp)
                        .orbitClickable(
                            onClick = {
                                showHiddenActions(overlay, hidden, onSettings = {
                                    // 层栈 = [快速添加, 更多操作]：连续关两层，避免快加面板在设置页上重新浮出。
                                    overlay.dismiss()
                                    overlay.dismiss()
                                    state.navigate(cn.wait.orbit.cmp.navigation.Screen.QuickActions)
                                }) { picked -> handleAction(picked) }
                            },
                            role = Role.Button,
                            interactionSource = moreInteraction,
                        ).semantics { contentDescription = "更多操作" },
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(OrbitIconName.ellipsis, colors.iconText, size = 20.dp)
            }
            Spacer(Modifier.width(8.dp))
            val canSubmit = draft.title.isNotBlank() && !submitted
            val sendInteraction = remember { MutableInteractionSource() }
            Box(
                modifier =
                    Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(if (canSubmit) colors.accent else colors.surfaceSecondary)
                        .orbitPressHighlight(sendInteraction, CircleShape)
                        .orbitHoverFocusRing(sendInteraction, cornerRadius = 20.dp)
                        .orbitClickable(
                            onClick = { submit() },
                            enabled = canSubmit,
                            role = Role.Button,
                            interactionSource = sendInteraction,
                        ).semantics { contentDescription = "创建任务" },
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(
                    OrbitIconName.send,
                    if (canSubmit) colors.onAccent else colors.deactivatedText,
                    size = 16.dp,
                )
            }
        }
        if (draft.images.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            // 待挂图胶囊：点单个移除，尾部「清空」整批移除（对齐 Flutter 图片管理）。
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            ) {
                draft.images.forEach { image ->
                    OrbitChip(image.fileName.take(10), true, onClick = {
                        draft.images = draft.images - image
                    })
                }
                OrbitChip("清空", false, onClick = { draft.images = emptyList() })
            }
        }
    }
}

/** 工具栏单档：未选 = 图标钮；已选 = 图标 + 具体值胶囊。 */
@Composable
private fun QuickToolbarButton(
    id: QuickActionId,
    draft: QuickAddDraft,
    state: OrbitAppState,
    onClick: () -> Unit,
) {
    val colors = OrbitTheme.colors
    val value =
        when (id) {
            QuickActionId.DUE ->
                draft.dueDate?.let {
                    cn.wait.orbit.cmp.core.time
                        .dueDateText(it, draft.dueTime)
                }
            QuickActionId.REMINDER -> draft.reminderAt?.let { formatReminderAt(it) }
            QuickActionId.PRIORITY -> if (draft.priority > 0) "P${draft.priority}" else null
            QuickActionId.LABEL ->
                when {
                    draft.labelIds.isEmpty() -> null
                    draft.labelIds.size == 1 -> state.repo.label(draft.labelIds.first())?.title
                    else -> "${draft.labelIds.size}个"
                }
            QuickActionId.PROJECT -> state.repo.project(draft.projectId)?.title
            QuickActionId.IMAGE -> if (draft.images.isEmpty()) null else "${draft.images.size}张"
            QuickActionId.TEMPLATE, QuickActionId.FULLSCREEN -> null
        }
    val active = value != null || (id == QuickActionId.PRIORITY && draft.priority > 0)
    val tone =
        when {
            id == QuickActionId.PRIORITY && draft.priority > 0 ->
                hexColor(
                    cn.wait.orbit.cmp.data.Priority
                        .color(draft.priority),
                )
            active -> colors.accent
            else -> colors.iconText
        }
    val interaction = remember { MutableInteractionSource() }
    if (value == null) {
        Box(
            modifier =
                Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .orbitPressHighlight(interaction, CircleShape)
                    .orbitHoverFocusRing(interaction, cornerRadius = 21.dp)
                    .orbitClickable(onClick = onClick, role = Role.Button, interactionSource = interaction)
                    .semantics { contentDescription = id.label },
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(id.icon, tone, size = 20.dp)
        }
    } else {
        val shape = RoundedCornerShape(10.dp)
        Row(
            modifier =
                Modifier
                    .height(42.dp)
                    .clip(shape)
                    .background(tone.copy(alpha = 0.12f))
                    .orbitPressHighlight(interaction, shape)
                    .orbitHoverFocusRing(interaction, cornerRadius = 10.dp)
                    .orbitClickable(onClick = onClick, role = Role.Button, interactionSource = interaction)
                    .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OrbitIcon(id.icon, tone, size = 20.dp)
            Spacer(Modifier.width(6.dp))
            Text(value, color = tone, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        }
    }
}

/** 「更多」段：被收起的档位。 */
private fun showHiddenActions(
    overlay: OrbitOverlayState,
    hidden: List<QuickActionId>,
    onSettings: () -> Unit,
    onPick: (QuickActionId) -> Unit,
) {
    overlay.show {
        OrbitSheet(title = "更多操作", onDismiss = overlay::dismiss) {
            if (hidden.isEmpty()) {
                Text("所有操作都在工具栏上了", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            }
            hidden.forEach { id ->
                OrbitActionRow(icon = id.icon, title = id.label, onClick = {
                    overlay.dismiss()
                    onPick(id)
                }, trailing = null)
            }
            if (hidden.isNotEmpty()) OrbitDivider()
            // 对齐 Flutter「更多」菜单：末尾固定「设置」入口（跳编辑操作页）。
            OrbitActionRow(
                icon = OrbitIconName.settings,
                title = "设置",
                onClick = onSettings,
                trailing = null,
            )
        }
    }
}

/** 草稿标签多选（点行即勾选，完成收层回面板）。 */
private fun showDraftLabelPicker(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    draft: QuickAddDraft,
) {
    overlay.show {
        var newLabel by remember { mutableStateOf("") }
        val selected = draft.labelIds.toSet()
        OrbitSheet(title = "标签", onDismiss = overlay::dismiss) {
            if (state.repo.labels.isEmpty()) {
                Text("还没有标签，可在下方直接新建", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            }
            state.repo.labels.forEach { label ->
                OrbitActionRow(
                    icon = OrbitIconName.tag,
                    title = label.title,
                    onClick = {
                        draft.labelIds = if (label.id in selected) draft.labelIds - label.id else draft.labelIds + label.id
                    },
                    trailing = if (label.id in selected) "✓" else null,
                )
            }
            Spacer(Modifier.height(10.dp))
            OrbitTextField(newLabel, { newLabel = it }, "新建标签…")
            Spacer(Modifier.height(6.dp))
            OrbitTonalButton(
                "新建并选中",
                enabled = newLabel.isNotBlank(),
                onClick = {
                    val id = state.repo.createLabel(newLabel.trim(), "#3B82F6")
                    draft.labelIds = draft.labelIds + id
                    newLabel = ""
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            OrbitPrimaryButton("完成", onClick = overlay::dismiss, modifier = Modifier.fillMaxWidth())
        }
    }
}

/** 提醒选择：对齐 Flutter 的截止/开始/时长锚定快捷档 + 具体日期时刻 + 清除。 */
fun showReminderPickerAdvanced(
    overlay: OrbitOverlayState,
    dueDate: Int?,
    dueTime: Int?,
    startDate: Int? = null,
    startTime: Int? = null,
    durationMinutes: Int? = null,
    holidays: List<cn.wait.orbit.cmp.data.model.HolidayEntry> = emptyList(),
    /** 编辑已有提醒时的初值（日期选择器预选/预填该时刻；null = 跟随截止锚点）。 */
    initialMs: Long? = null,
    onPick: (Long?) -> Unit,
) {
    overlay.show {
        val now = Clock.System.now().toEpochMilliseconds()
        OrbitSheet(title = "提醒", onDismiss = overlay::dismiss) {
            val rows =
                ReminderPresets
                    .presets(
                        dueDate = dueDate,
                        dueTime = dueTime,
                        startDate = startDate,
                        startTime = startTime,
                        durationMinutes = durationMinutes,
                        nowMs = now,
                    ).map { it.label to it.remindAt }
            rows.forEach { (label, at) ->
                OrbitActionRow(icon = OrbitIconName.bell, title = label, onClick = {
                    overlay.dismiss()
                    onPick(at)
                }, trailing = null)
            }
            OrbitActionRow(
                icon = OrbitIconName.calendar,
                title = "选择具体日期…",
                onClick = {
                    val init = initialMs?.let { millisToDayAndMinutes(it) }
                    showDatePicker(
                        overlay,
                        init?.first ?: dueDate,
                        init?.second ?: dueTime,
                        holidays = holidays,
                    ) { day, time ->
                        onPick(
                            day?.let {
                                epochDayStartMillis(it) + (time ?: (9 * 60)).toLong() * 60_000L
                            },
                        )
                        // 日期层已先自关；这里再弹出提醒层，回到调用方（快速添加 / 详情）。
                        overlay.dismiss()
                    }
                },
                trailing = null,
            )
            OrbitActionRow(
                icon = OrbitIconName.x,
                title = "清除提醒",
                danger = true,
                onClick = {
                    overlay.dismiss()
                    onPick(null)
                },
                trailing = null,
            )
        }
    }
}

private fun showTemplatePicker(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    onPick: (TaskTemplate) -> Unit,
) {
    overlay.show {
        OrbitSheet(title = "从模板新建", onDismiss = overlay::dismiss) {
            if (state.repo.templates.isEmpty()) {
                Text("还没有模板。可在「设置 → 任务模板」创建。", color = OrbitTheme.colors.secondaryText, fontSize = 13.sp)
            }
            state.repo.templates.forEach { template ->
                OrbitActionRow(
                    icon = OrbitIconName.layers2,
                    title = template.name,
                    subtitle = template.title,
                    onClick = {
                        overlay.dismiss()
                        onPick(template)
                    },
                    trailing = null,
                )
            }
        }
    }
}

/**
 * 完整表单（快速添加「全屏」档）：标题/描述/项目/优先级/开始/截止/时长/
 * 进度/重复/提醒/标签/子任务。保存即创建并返回。
 */
fun showFullTaskForm(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    seed: QuickAddDraft,
) {
    val form =
        QuickAddDraft(QuickAddDefaults(seed.dueDate, seed.projectId, seed.myDay)).also {
            it.title = seed.title
            it.description = seed.description
            it.dueDate = seed.dueDate
            it.dueTime = seed.dueTime
            it.startDate = seed.startDate ?: todayLocal().epochDay()
            it.durationMinutes = seed.durationMinutes
            it.percentDone = seed.percentDone
            it.priority = seed.priority
            it.projectId = seed.projectId
            it.labelIds = seed.labelIds
            it.reminderAt = seed.reminderAt
            it.reminderConstant = seed.reminderConstant
            it.reminderIntervalMs = seed.reminderIntervalMs
            it.repeatDays = seed.repeatDays
            it.repeatWeekdays = seed.repeatWeekdays
            it.repeatFromDone = seed.repeatFromDone
            it.subtasks = seed.subtasks
            it.images = seed.images
        }
    openFullForm(state, overlay, form)
}

/** 长按菜单「编辑」：完整表单预填任务现有字段并保存回原任务。 */
fun showEditTaskForm(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    taskId: Long,
) {
    val task = state.repo.task(taskId) ?: return
    val form =
        QuickAddDraft(
            QuickAddDefaults(
                dueDate = task.dueDate,
                projectId = task.projectId,
                myDay = task.myDayDate != null,
                dueTime = task.dueTime,
                favorite = task.favorite,
            ),
        ).also {
            it.editingTaskId = taskId
            it.title = task.title
            it.description = task.description.orEmpty()
            it.startDate = task.startDate
            it.durationMinutes = task.durationMinutes
            it.percentDone = task.percentDone
            it.priority = task.priority
            it.status = task.status
            it.labelIds = task.labelIds
            it.reminderAt = task.reminders.firstOrNull()?.remindAt
            it.reminderConstant = task.reminders.firstOrNull()?.isConstant ?: false
            it.reminderIntervalMs = task.reminders.firstOrNull()?.intervalMs
            it.repeatDays =
                when (task.repeatMode) {
                    1 -> 1
                    2 -> 7
                    3 -> 30
                    else -> task.repeatDays
                }
            it.repeatWeekdays = task.repeatWeekdays
            it.repeatFromDone = task.repeatFromDone
            it.repeatMode = task.repeatMode
            it.repeatAfter = task.repeatAfter
            it.repeatEndType = task.repeatEndType
            it.repeatEndParam = task.repeatEndParam
            it.repeatMonthMode = task.repeatMonthMode
            it.repeatNthWeek = task.repeatNthWeek
            it.subtasks = task.subtasks.joinToString("\n") { s -> s.title }
        }
    openFullForm(state, overlay, form)
}

private fun openFullForm(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    form: QuickAddDraft,
) {
    overlay.show {
        val colors = OrbitTheme.colors
        var saving by remember { mutableStateOf(false) }
        val editing = form.editingTaskId != null
        OrbitSheet(
            title = if (editing) "编辑任务" else "新建任务",
            subtitle = if (editing) null else "完整字段",
            onDismiss = overlay::dismiss,
        ) {
            OrbitTextField(form.title, { form.title = it }, "任务标题")
            // 标题 NLP 实时解析预览（对齐 Flutter 表单：新建态生效，编辑态不覆盖回填字段）。
            val preview =
                if (!editing && form.title.isNotBlank()) {
                    QuickParse.parse(
                        input = form.title,
                        today = todayLocal(),
                        projects = state.repo.projects,
                        labels = state.repo.labels,
                        nowMinutes = currentParseMinutes(),
                    )
                } else {
                    null
                }
            val previewHits =
                preview != null &&
                    (
                        preview.dueDate != null ||
                            preview.priority != null ||
                            preview.projectId != null ||
                            preview.labelIds.isNotEmpty() ||
                            preview.durationMinutes != null ||
                            preview.repeatMode > 0 ||
                            preview.reminderLeadMinutes != null
                    )
            if (preview != null && previewHits) {
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("已识别", color = colors.secondaryText, fontSize = 11.sp)
                    preview.dueDate?.let { d ->
                        val date =
                            cn.wait.orbit.cmp.core.time
                                .dateFromEpochDay(d)
                        val clock =
                            preview.dueTime?.let {
                                cn.wait.orbit.cmp.core.time
                                    .formatMinutes(it)
                            }
                        OrbitChip("${date.month.number}月${date.day}日" + (clock?.let { " $it" } ?: ""), true, onClick = {})
                    }
                    preview.priority?.let { p ->
                        OrbitChip("P$p ${cn.wait.orbit.cmp.data.Priority.label(p)}", true, onClick = {})
                    }
                    preview.projectId?.let { pid ->
                        state.repo.project(pid)?.let { proj -> OrbitChip("#${proj.title}", true, onClick = {}) }
                    }
                    preview.labelIds.forEach { lid ->
                        state.repo.label(lid)?.let { label -> OrbitChip("@${label.title}", true, onClick = {}) }
                    }
                    preview.durationMinutes?.let { m -> OrbitChip("$m 分钟", true, onClick = {}) }
                    preview.reminderLeadMinutes?.let { lead -> OrbitChip("提前${quickLeadText(lead)}提醒", true, onClick = {}) }
                    if (preview.repeatMode > 0) OrbitChip(quickRepeatPreview(preview), true, onClick = {})
                }
            }
            Spacer(Modifier.height(12.dp))
            OrbitTextField(
                form.description,
                { form.description = it },
                "描述（可选）",
                singleLine = false,
                minLines = 2,
                maxLines = 5,
            )
            Spacer(Modifier.height(12.dp))
            OrbitSectionLabel("字段")
            OrbitInfoRow(OrbitIconName.folder, "项目", state.repo.project(form.projectId)?.title, onClick = {
                showProjectPicker(state, overlay, form.projectId) { form.projectId = it }
            })
            OrbitInfoRow(
                OrbitIconName.flag,
                "优先级",
                if (form.priority ==
                    0
                ) {
                    "无"
                } else {
                    "P${form.priority} ${cn.wait.orbit.cmp.data.Priority.label(form.priority)}"
                },
                onClick = {
                    showPriorityPicker(overlay, form.priority) { form.priority = it }
                },
            )
            OrbitInfoRow(
                OrbitIconName.checkCircle2,
                "状态",
                cn.wait.orbit.cmp.data.model
                    .statusLabel(form.status),
                onClick = {
                    val statuses =
                        listOf(
                            cn.wait.orbit.cmp.data.model.TaskStatus.PENDING,
                            cn.wait.orbit.cmp.data.model.TaskStatus.DOING,
                            cn.wait.orbit.cmp.data.model.TaskStatus.DONE,
                        )
                    showSelectSheet(
                        overlay,
                        "状态",
                        statuses.map {
                            cn.wait.orbit.cmp.data.model
                                .statusLabel(it)
                        },
                        statuses.indexOf(form.status).coerceAtLeast(0),
                    ) { index ->
                        form.status = statuses[index]
                    }
                },
            )
            OrbitInfoRow(
                OrbitIconName.calendar,
                "开始日期",
                form.startDate?.let {
                    cn.wait.orbit.cmp.core.time
                        .dateFromEpochDay(it)
                        .monthDayText()
                },
                onClick = {
                    showDatePicker(
                        overlay,
                        form.startDate,
                        null,
                        holidays = state.repo.data.holidays,
                    ) { day, _ ->
                        form.startDate = day
                    }
                },
            )
            OrbitInfoRow(
                OrbitIconName.calendarCheck,
                "截止日期",
                cn.wait.orbit.cmp.core.time.dueDateText(
                    form.dueDate,
                    form.dueTime,
                ),
                onClick = {
                    showDatePicker(
                        overlay,
                        form.dueDate,
                        form.dueTime,
                        holidays = state.repo.data.holidays,
                    ) { day, time ->
                        form.dueDate = day
                        form.dueTime = time
                    }
                },
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val todayDay = todayLocal().epochDay()
                val nextMondayDay = todayLocal().nextMonday().epochDay()
                listOf("今天" to todayDay, "明天" to (todayDay + 1), "下周" to nextMondayDay).forEach { (label, day) ->
                    OrbitChip(
                        label,
                        form.dueDate == day && form.dueTime == null,
                        onClick = {
                            form.dueDate = day
                            form.dueTime = null
                        },
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            OrbitInfoRow(OrbitIconName.bell, "提醒", form.reminderAt?.let { formatReminderAt(it) }, onClick = {
                showReminderPickerAdvanced(
                    overlay,
                    form.dueDate,
                    form.dueTime,
                    form.startDate,
                    null,
                    form.durationMinutes,
                    holidays = state.repo.data.holidays,
                ) { at ->
                    form.reminderAt = at
                    if (at == null) form.reminderConstant = false
                }
            })
            if (form.reminderAt != null) {
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrbitChip("持续提醒", form.reminderConstant, onClick = {
                        form.reminderConstant = !form.reminderConstant
                        if (form.reminderConstant && form.reminderIntervalMs == null) {
                            form.reminderIntervalMs = cn.wait.orbit.cmp.data.ConstantInterval.DEFAULT_MS
                        }
                    })
                }
                if (form.reminderConstant) {
                    Spacer(Modifier.height(6.dp))
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    ) {
                        cn.wait.orbit.cmp.data.ConstantInterval.PRESET_MINUTES.forEach { minutes ->
                            val ms = minutes * 60_000L
                            OrbitChip(
                                if (minutes % 60 == 0) "每 ${minutes / 60} 小时" else "每 $minutes 分钟",
                                form.reminderIntervalMs == ms,
                                onClick = { form.reminderIntervalMs = ms },
                            )
                        }
                    }
                }
            }
            // 编辑态隐藏标签/子任务（对齐 Flutter：标签与子任务树在详情页专项维护，
            // 表单不把树压扁成文本重建，避免丢完成态与父子关系）。
            if (!editing) {
                OrbitInfoRow(OrbitIconName.tag, "标签", if (form.labelIds.isEmpty()) null else "${form.labelIds.size} 个", onClick = {
                    showDraftLabelPicker(state, overlay, form)
                })
            }
            Spacer(Modifier.height(8.dp))
            Text("预计时长", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(6.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            ) {
                listOf(null to "无", 15 to "15m", 30 to "30m", 45 to "45m", 60 to "1h", 90 to "1.5h", 120 to "2h", 180 to "3h").forEach { (minutes, label) ->
                    OrbitChip(label, form.durationMinutes == minutes, onClick = { form.durationMinutes = minutes })
                }
                OrbitChip("自定义…", form.durationMinutes != null && form.durationMinutes !in listOf(15, 30, 45, 60, 90, 120, 180), onClick = {
                    showDurationPicker(overlay, form.durationMinutes ?: 45) { minutes ->
                        form.durationMinutes = minutes
                    }
                })
            }
            Spacer(Modifier.height(8.dp))
            val repeatSummary =
                cn.wait.orbit.cmp.data.repeatLabel(
                    cn.wait.orbit.cmp.data.model.Task(
                        id = 0,
                        uuid = "",
                        title = "",
                        repeatDays = form.repeatDays,
                        repeatWeekdays = form.repeatWeekdays,
                        repeatFromDone = form.repeatFromDone,
                        repeatMode = form.repeatMode,
                        repeatAfter = form.repeatAfter,
                        repeatEndType = form.repeatEndType,
                        repeatEndParam = form.repeatEndParam,
                        repeatMonthMode = form.repeatMonthMode,
                        repeatNthWeek = form.repeatNthWeek,
                        createdAt = 0,
                        updatedAt = 0,
                    ),
                )
            OrbitInfoRow(OrbitIconName.repeat, "重复", repeatSummary, onClick = {
                showRepeatEditor(
                    overlay,
                    cn.wait.orbit.cmp.data.RepeatDraft(
                        mode = form.repeatMode,
                        after = form.repeatAfter,
                        weekdays = form.repeatWeekdays,
                        monthMode = form.repeatMonthMode,
                        nthWeek = form.repeatNthWeek,
                        endType = form.repeatEndType,
                        endParam = form.repeatEndParam,
                        fromDone = form.repeatFromDone,
                    ),
                    anchorDay = form.dueDate,
                ) { d ->
                    form.repeatMode = d.mode
                    form.repeatAfter = d.after
                    form.repeatWeekdays = d.weekdays
                    form.repeatMonthMode = d.monthMode
                    form.repeatNthWeek = d.nthWeek
                    form.repeatEndType = d.endType
                    form.repeatEndParam = d.endParam
                    form.repeatFromDone = d.fromDone
                    form.repeatDays =
                        when (d.mode) {
                            1 -> 1
                            2 -> 7
                            3 -> 30
                            else -> 0
                        }
                }
            })
            if (!editing) {
                Spacer(Modifier.height(12.dp))
                Text("子任务（每行一个）", color = colors.secondaryText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(6.dp))
                OrbitTextField(
                    form.subtasks,
                    { form.subtasks = it },
                    "拆成更小的步骤",
                    singleLine = false,
                    minLines = 2,
                    maxLines = 5,
                )
            }
            Spacer(Modifier.height(16.dp))
            OrbitPrimaryButton(
                if (editing) "保存修改" else "创建任务",
                enabled = form.title.isNotBlank() && !saving,
                onClick = {
                    if (saving) return@OrbitPrimaryButton
                    saving = true
                    if (!editing && preview != null && previewHits) {
                        preview.projectId?.let { form.projectId = it }
                        preview.priority?.let { form.priority = it }
                        preview.dueDate?.let {
                            form.dueDate = it
                            form.dueTime = preview.dueTime
                        }
                        preview.durationMinutes?.let { form.durationMinutes = it }
                        if (preview.repeatMode > 0) {
                            form.repeatMode = preview.repeatMode
                            form.repeatAfter = preview.repeatAfter
                            form.repeatWeekdays = preview.repeatWeekdays
                            form.repeatMonthMode = preview.repeatMonthMode
                            form.repeatNthWeek = preview.repeatNthWeek
                            form.repeatDays =
                                when (preview.repeatMode) {
                                    1 -> 1
                                    2 -> 7
                                    3 -> 30
                                    else -> 0
                                }
                        }
                        preview.reminderLeadMinutes?.let { lead ->
                            val dueDay = form.dueDate
                            val dueClock = form.dueTime
                            if (dueDay != null && dueClock != null) {
                                form.reminderAt =
                                    cn.wait.orbit.cmp.core.time
                                        .dayAndMinutesToMillis(dueDay, dueClock) - lead * 60_000L
                            }
                        }
                        if (preview.labelIds.isNotEmpty()) {
                            form.labelIds = (form.labelIds + preview.labelIds).distinct()
                        }
                        if (preview.title.isNotBlank()) form.title = preview.title
                    }
                    val body =
                        TaskDraft(
                            title = form.title.trim(),
                            description = form.description.ifBlank { null },
                            projectId = form.projectId,
                            priority = form.priority,
                            status = form.status,
                            dueDate = form.dueDate,
                            dueTime = form.dueTime,
                            startDate = form.startDate,
                            durationMinutes = form.durationMinutes,
                            percentDone = form.percentDone,
                            repeatDays = form.repeatDays,
                            repeatWeekdays = form.repeatWeekdays,
                            repeatMode = form.repeatMode,
                            repeatAfter = form.repeatAfter,
                            repeatEndType = form.repeatEndType,
                            repeatEndParam = form.repeatEndParam,
                            repeatMonthMode = form.repeatMonthMode,
                            repeatNthWeek = form.repeatNthWeek,
                            repeatFromDone = form.repeatFromDone,
                            myDay = form.myDay,
                            favorite = form.favorite,
                            labelIds = form.labelIds,
                            subtaskTitles = form.subtasks.lines().filter { it.isNotBlank() },
                            reminderAt = form.reminderAt,
                            reminderConstant = form.reminderConstant,
                            reminderIntervalMs =
                                if (form.reminderConstant) {
                                    cn.wait.orbit.cmp.data.ConstantInterval
                                        .normalize(form.reminderIntervalMs)
                                } else {
                                    form.reminderIntervalMs
                                },
                        )
                    val editId = form.editingTaskId
                    if (editId != null) {
                        state.undoable("已更新任务") { state.repo.updateTaskFromForm(editId, body) }
                    } else {
                        state.undoable("已创建任务") {
                            val id = state.repo.createTask(body)
                            form.images.forEach { state.repo.addAttachment(id, it.fileName, it.mimeType, it.base64) }
                            id
                        }
                    }
                    overlay.dismiss()
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

/** 模板 → 完整表单草稿：备注/子任务/标签/项目/优先级/截止偏移全部可见可改。 */
private fun templateDraft(
    state: OrbitAppState,
    template: cn.wait.orbit.cmp.data.model.TaskTemplate,
): QuickAddDraft {
    val draft = QuickAddDraft(state.quickAddDefaults())
    if (template.title.isNotBlank()) draft.title = template.title
    draft.description = template.notes.orEmpty()
    template.priority?.let { draft.priority = it }
    draft.projectId = template.projectId
    draft.labelIds = template.labelIds
    draft.subtasks = template.subtaskTitles.joinToString("\n")
    template.dueOffsetDays?.let {
        draft.dueDate = cn.wait.orbit.cmp.core.time
            .todayLocal()
            .epochDay() + it
    }
    return draft
}

/** 套用模板 = 打开完整表单预填（对齐 Flutter：用户可再编辑后才落库）。 */
fun showQuickAddFromTemplate(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
    template: cn.wait.orbit.cmp.data.model.TaskTemplate,
) {
    showFullTaskForm(state, overlay, templateDraft(state, template))
}

/** 模板快捷条目：选模板后预填快速添加表单。 */
fun showTemplatesForQuickAdd(
    state: OrbitAppState,
    overlay: OrbitOverlayState,
) {
    showTemplatePicker(state, overlay) { template ->
        showQuickAddFromTemplate(state, overlay, template)
    }
}

/** 自定义预计时长（1..480 分钟），确认后回填完整表单。 */
fun showDurationPicker(
    overlay: OrbitOverlayState,
    current: Int,
    onPick: (Int) -> Unit,
) {
    overlay.show {
        var submitted by remember { mutableStateOf(false) }
        var minutes by remember { mutableStateOf(current.coerceIn(1, 10080)) }
        OrbitSheet(title = "预计时长", onDismiss = { if (!submitted) overlay.dismiss() }) {
            NumberPicker(
                value = minutes,
                onValueChange = { minutes = it },
                range = 1..10080,
                label = { if (it % 60 == 0) "${it / 60} 小时" else "$it 分钟" },
                visibleItemCount = 3,
                itemHeight = 40.dp,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.fillMaxWidth()) {
                OrbitTonalButton(
                    "取消",
                    onClick = { if (!submitted) overlay.dismiss() },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
                OrbitPrimaryButton(
                    "确定",
                    enabled = !submitted,
                    onClick = {
                        if (submitted) return@OrbitPrimaryButton
                        submitted = true
                        overlay.dismiss()
                        onPick(minutes)
                    },
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}
