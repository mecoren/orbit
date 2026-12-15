package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.theme.OrbitColors
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitSaltTheme
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.TaskQuery
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import com.moriafly.salt.ui.Switcher
import com.moriafly.salt.ui.UnstableSaltUiApi
import top.yukonga.miuix.kmp.basic.Button
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.basic.Checkbox
import top.yukonga.miuix.kmp.basic.HorizontalDivider
import top.yukonga.miuix.kmp.basic.IconButton
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults
import top.yukonga.miuix.kmp.overlay.OverlayBottomSheet

/** 十六进制色值（#RRGGBB）→ Compose Color。 */
fun hexColor(hex: String): Color {
    val clean = hex.removePrefix("#")
    val value = clean.toLongOrNull(16) ?: 0x9CA3AF
    return Color(0xFF000000 or value)
}

@Composable
fun OrbitPageHeader(
    title: String,
    subtitle: String? = null,
    onBack: (() -> Unit)? = null,
    progress: Float? = null,
    titleWidget: (@Composable () -> Unit)? = null,
    leading: (@Composable () -> Unit)? = null,
    os4: Boolean = false,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxWidth().background(colors.background)) {
        if (os4) {
            // OS4 折叠栏形态（对齐 Flutter `OrbitPageHeader(os4: true)`）：
            // 标题 20sp 与 12sp 副标居中；左右裸图标各占 44dp 槽、不垫承载面。
            // 目前仅清单根页（循迹）使用，其余页面保持左对齐单行标题。
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp)
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(modifier = Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                    if (leading != null) {
                        leading()
                    } else if (onBack != null) {
                        OrbitIconButton(OrbitIconName.chevronLeft, "返回", onClick = onBack, compact = true)
                    }
                }
                Column(
                    modifier = Modifier.weight(1f),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = title,
                        color = colors.titleText,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    )
                    if (subtitle != null) {
                        Text(
                            text = subtitle,
                            color = colors.secondaryText,
                            fontSize = 12.sp,
                            lineHeight = 14.4.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                        )
                    }
                }
                Row(
                    modifier = Modifier.height(44.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    content = actions,
                )
            }
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (onBack != null) {
                    OrbitIconButton(OrbitIconName.chevronLeft, "返回", onClick = onBack)
                }
                if (titleWidget != null) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .padding(start = if (onBack == null) 12.dp else 0.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        titleWidget()
                    }
                } else {
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .padding(start = if (onBack == null) 12.dp else 0.dp),
                    ) {
                        Text(
                            text = title,
                            color = colors.titleText,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (subtitle != null) {
                            Text(
                                text = subtitle,
                                color = colors.secondaryText,
                                fontSize = 12.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically, content = actions)
            }
        }
        if (progress != null) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                progress = progress.coerceIn(0f, 1f),
                height = 2.dp,
                colors = ProgressIndicatorDefaults.progressIndicatorColors(
                    foregroundColor = colors.accent,
                    backgroundColor = colors.divider,
                ),
            )
        }
    }
}

@Composable
fun OrbitIconButton(
    icon: OrbitIconName,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = OrbitTheme.colors.iconText,
    size: Dp = OrbitDimens.iconSizeLg,
    compact: Boolean = false,
) {
    val minTarget = if (compact) 44.dp else 48.dp
    IconButton(
        onClick = onClick,
        modifier = modifier,
        minWidth = minTarget,
        minHeight = minTarget,
    ) {
        OrbitIcon(icon, tint, size = size, contentDescription = contentDescription)
    }
}

@Composable
fun OrbitCardBox(
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(OrbitDimens.cardPadding),
    background: Color = OrbitTheme.colors.surface,
    border: Boolean = true,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    val base = modifier
        .fillMaxWidth()
        .clip(OrbitShapes.medium)
        .background(background)
    val shaped = if (border) base.border(1.dp, colors.outline, OrbitShapes.medium) else base
    Column(
        modifier = if (onClick != null) shaped.clickable(onClick = onClick) else shaped,
    ) {
        Column(modifier = Modifier.padding(padding), content = content)
    }
}

@Composable
fun OrbitSectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        modifier = modifier,
        color = OrbitTheme.colors.secondaryText,
        fontSize = 12.sp,
        fontWeight = FontWeight.SemiBold,
    )
}

@Composable
fun OrbitDivider(modifier: Modifier = Modifier) {
    HorizontalDivider(modifier = modifier, thickness = 1.dp, color = OrbitTheme.colors.divider)
}

@Composable
fun OrbitChip(
    text: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    dotColor: Color? = null,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .clip(OrbitShapes.full)
            .background(if (selected) colors.accent.copy(alpha = 0.14f) else colors.surfaceSecondary)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (dotColor != null) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(dotColor),
            )
            Spacer(Modifier.width(6.dp))
        }
        Text(
            text = text,
            color = if (selected) colors.accent else colors.bodyText,
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

/**
 * 任务勾选框：22dp 方角（4dp 圆角），优先级描边环（P0 回落中性灰），
 * 选中态待办蓝底白勾，完成态弱化灰底白勾（对齐 Flutter OrbitCheckbox）。
 */
@Composable
fun OrbitCheckbox(
    checked: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    priority: Int = 0,
    enabled: Boolean = true,
) {
    val colors = OrbitTheme.colors
    val ring = Priority.ringColor(priority)?.let(::hexColor)
    val shape = RoundedCornerShape(7.dp)
    Box(
        modifier = modifier
            .size(48.dp)
            .toggleable(
                value = checked,
                enabled = enabled,
                role = Role.Checkbox,
                onValueChange = { onClick() },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = if (ring != null) {
                Modifier
                    .size(26.dp)
                    .border(1.5.dp, ring, shape)
                    .padding(2.dp)
            } else {
                Modifier
            },
        ) {
            Checkbox(
                state = if (checked) ToggleableState.On else ToggleableState.Off,
                onClick = null,
                modifier = Modifier.size(22.dp),
            )
        }
    }
}

@Composable
fun OrbitPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    danger: Boolean = false,
) {
    val colors = OrbitTheme.colors
    Button(
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
        minHeight = 44.dp,
        cornerRadius = OrbitDimens.space12,
        colors = if (danger) {
            ButtonDefaults.buttonColors(
                color = colors.surfaceSecondary,
                contentColor = colors.destructive,
            )
        } else {
            ButtonDefaults.buttonColorsPrimary(color = colors.accent, contentColor = Color.White)
        },
        insideMargin = PaddingValues(horizontal = 20.dp, vertical = 10.dp),
    ) {
        Text(text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
fun OrbitSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    // SaltUI 开关：未选中圆环在选中时形变为竖条，拖动/回弹由库内 folme 弹簧驱动。
    OrbitSaltTheme {
        @OptIn(UnstableSaltUiApi::class)
        Switcher(state = checked, onChange = onCheckedChange, modifier = modifier)
    }
}

@Composable
fun OrbitTonalButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = OrbitTheme.colors
    Button(
        onClick = onClick,
        modifier = modifier.border(1.dp, colors.outline, OrbitShapes.medium),
        enabled = enabled,
        minHeight = 44.dp,
        cornerRadius = OrbitDimens.space12,
        colors = ButtonDefaults.buttonColors(color = colors.surfaceSecondary, contentColor = colors.bodyText),
        insideMargin = PaddingValues(horizontal = 20.dp, vertical = 10.dp),
    ) {
        Text(text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
fun OrbitTextButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    TextButton(
        text = text,
        onClick = onClick,
        modifier = modifier,
        minHeight = 44.dp,
        colors = ButtonDefaults.textButtonColors(textColor = OrbitTheme.colors.accent),
    )
}

@Composable
fun OrbitEmptyState(
    icon: OrbitIconName,
    title: String,
    hint: String? = null,
    modifier: Modifier = Modifier,
) {
    val colors = OrbitTheme.colors
    Column(
        modifier = modifier.fillMaxWidth().padding(vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        OrbitIcon(icon, colors.deactivatedText, size = 40.dp, strokeWidth = 1.5f)
        Spacer(Modifier.height(12.dp))
        Text(title, color = colors.secondaryText, fontSize = 14.sp, fontWeight = FontWeight.Medium)
        if (hint != null) {
            Spacer(Modifier.height(4.dp))
            Text(hint, color = colors.deactivatedText, fontSize = 12.sp)
        }
    }
}

@Composable
fun OrbitTextField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    minLines: Int = 1,
    maxLines: Int = if (singleLine) 1 else 6,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
    focusRequester: FocusRequester? = null,
    password: Boolean = false,
) {
    val colors = OrbitTheme.colors
    // 内部换 Miuix TextField：焦点边框/标签动画/IME 内边距/清除钮全部走库内实现。
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth().then(
            if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier,
        ),
        insideMargin = DpSize(14.dp, 12.dp),
        colors = TextFieldDefaults.textFieldColors(
            backgroundColor = colors.surfaceSecondary,
            labelColor = colors.secondaryText,
            borderColor = colors.accent,
        ),
        cornerRadius = OrbitShapes.radiusMedium.dp,
        label = placeholder,
        useLabelAsPlaceholder = true,
        textStyle = TextStyle(color = colors.titleText, fontSize = 15.sp),
        singleLine = singleLine,
        minLines = minLines,
        maxLines = maxLines,
        visualTransformation = if (password) PasswordVisualTransformation() else VisualTransformation.None,
        leadingIcon = leading,
        trailingIcon = trailing,
    )
}

@Composable
fun OrbitActionRow(
    icon: OrbitIconName,
    title: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    trailing: String? = null,
    danger: Boolean = false,
    iconTint: Color? = null,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(
            icon,
            iconTint ?: if (danger) colors.destructive else colors.iconText,
            size = 20.dp,
        )
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                title,
                color = if (danger) colors.destructive else colors.bodyText,
                fontSize = 15.sp,
            )
            if (subtitle != null) {
                Text(subtitle, color = colors.secondaryText, fontSize = 11.sp)
            }
        }
        if (trailing != null) {
            Text(trailing, color = colors.secondaryText, fontSize = 13.sp, maxLines = 1)
        }
        Spacer(Modifier.width(6.dp))
        OrbitIcon(OrbitIconName.chevronRight, colors.deactivatedText, size = 16.dp)
    }
}

/** 任务行：勾选框 + 标题 + 元信息（项目/日期/标签/提醒/子任务/星标/我的一天）。 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TaskRow(
    task: Task,
    repo: OrbitRepository,
    onToggle: () -> Unit,
    onOpen: () -> Unit,
    onLongPress: () -> Unit,
    modifier: Modifier = Modifier,
    selectionMode: Boolean = false,
    selected: Boolean = false,
    showProject: Boolean = true,
    showDetail: Boolean = true,
    showTags: Boolean = true,
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val today = todayLocal().epochDay()
    val overdue = !task.done && task.dueDate != null && task.dueDate < today
    val project = repo.project(task.projectId)
    val dueText = dueDateText(task.dueDate, task.dueTime, todayLocal())
    Row(
        modifier = modifier
            .fillMaxWidth()
            .combinedClickable(
                onClick = if (selectionMode) onToggle else onOpen,
                onLongClick = onLongPress,
            )
            .padding(start = 4.dp, end = 16.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitCheckbox(
            checked = if (selectionMode) selected else task.done,
            onClick = onToggle,
            priority = task.priority,
            enabled = true,
        )
        Column(
            modifier = Modifier
                .weight(1f)
                .padding(vertical = 8.dp),
        ) {
            Text(
                text = task.title,
                color = if (task.done) colors.deactivatedText else colors.titleText,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                textDecoration = if (task.done) TextDecoration.LineThrough else null,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            val meta = buildList {
                if (dueText != null) add(dueText to (if (overdue) colors.destructive else colors.secondaryText))
                if (showDetail) {
                    if (showProject && project != null) add(project.title to hexColor(project.hexColor))
                    if (showTags) {
                        repo.labelsOf(task).take(3).forEach { add(it.title to hexColor(it.hexColor)) }
                        val extra = task.labelIds.size - 3
                        if (extra > 0) add("+$extra" to colors.secondaryText)
                    }
                    val openSubs = task.subtasks.count { !it.done }
                    if (task.subtasks.isNotEmpty()) add("${task.subtasks.size - openSubs}/${task.subtasks.size}" to colors.secondaryText)
                    if (task.reminders.isNotEmpty()) add("提醒" to colors.secondaryText)
                    if (task.repeatMode > 0 || task.repeatDays > 0 || task.repeatWeekdays != 0) {
                        add(cn.wait.orbit.cmp.data.repeatLabel(task) to colors.secondaryText)
                    }
                    if (repo.relationCount(task.id) > 0) add("关联" to colors.secondaryText)
                }
            }
            if (meta.isNotEmpty() || task.favorite || task.myDayDate != null) {
                Row(
                    modifier = Modifier.padding(top = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    meta.forEachIndexed { index, (text, color) ->
                        if (index > 0) {
                            Text("·", color = colors.deactivatedText, fontSize = 11.sp)
                        }
                        Text(
                            text,
                            color = color,
                            fontSize = 11.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    if (task.favorite) {
                        Spacer(Modifier.width(4.dp))
                        OrbitIcon(OrbitIconName.star, hexColor("#FACC15"), size = 12.dp)
                    }
                    if (task.myDayDate != null) {
                        Spacer(Modifier.width(4.dp))
                        OrbitIcon(OrbitIconName.sun, hexColor("#F59E0B"), size = 12.dp)
                    }
                }
            }
        }
        trailing?.invoke()
    }
}

fun repeatText(days: Int): String = when (days) {
    1 -> "每天"
    7 -> "每周"
    30 -> "每月"
    else -> "每 $days 天"
}

/** 详情/表单里的信息行（标题 + 当前值 + 右箭头）。 */
@Composable
fun OrbitInfoRow(
    icon: OrbitIconName,
    label: String,
    value: String?,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    valueColor: Color? = null,
    trailingIcon: OrbitIconName = OrbitIconName.chevronRight,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OrbitIcon(icon, colors.iconText, size = 18.dp)
        Spacer(Modifier.width(10.dp))
        Text(label, color = colors.secondaryText, fontSize = 14.sp, modifier = Modifier.width(64.dp))
        Text(
            value ?: "未设置",
            color = valueColor ?: if (value == null) colors.deactivatedText else colors.bodyText,
            fontSize = 14.sp,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (onClick != null) {
            OrbitIcon(trailingIcon, colors.deactivatedText, size = 16.dp)
        }
    }
}

/**
 * 底部弹层卡：承载库内 Miuix [OverlayBottomSheet]。
 *
 * 遮罩、上滑 folme 弹簧、拖拽下滑关闭、返回键与 IME 避让全部交给库内实现；
 * 本层只保留 Orbit 的标题行（副标题 + 关闭钮）与内容区。弹层渲染在根
 * Miuix Scaffold 的弹层宿主里（`App.kt` 已提供）。
 */
@Composable
fun OrbitSheet(
    title: String,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    OverlayBottomSheet(
        show = true,
        modifier = modifier,
        backgroundColor = colors.surface,
        cornerRadius = OrbitShapes.radiusXl.dp,
        onDismissRequest = onDismiss,
        outsideMargin = DpSize(OrbitDimens.space16, 0.dp),
        insideMargin = DpSize(OrbitDimens.space20, OrbitDimens.space16),
        dragHandleColor = colors.iconText,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(title, color = colors.titleText, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                if (subtitle != null) {
                    Text(subtitle, color = colors.secondaryText, fontSize = 12.sp)
                }
            }
            OrbitIconButton(OrbitIconName.x, "关闭", onClick = onDismiss, size = 18.dp)
        }
        Spacer(Modifier.height(8.dp))
        Column(
            modifier = Modifier
                .heightIn(max = 620.dp)
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState()),
            content = content,
        )
    }
}

@Composable
fun OrbitConfirmSheet(
    title: String,
    message: String,
    confirmLabel: String = "确认",
    cancelLabel: String? = "取消",
    destructive: Boolean = false,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = OrbitTheme.colors
    OrbitSheet(title = title, onDismiss = onDismiss) {
        Text(message, color = colors.secondaryText, fontSize = 14.sp)
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (cancelLabel != null) {
                OrbitTonalButton(cancelLabel, onClick = onDismiss, modifier = Modifier.weight(1f))
            }
            OrbitPrimaryButton(
                confirmLabel,
                onClick = { onConfirm(); onDismiss() },
                modifier = Modifier.weight(1f),
                danger = destructive,
            )
        }
    }
}

/** 单选项列表（选择器）：行高 48、选中强调色。 */
@Composable
fun OrbitOptionList(
    options: List<Pair<String, Boolean>>,
    onSelect: (Int) -> Unit,
) {
    val colors = OrbitTheme.colors
    Column {
        options.forEachIndexed { index, (label, selected) ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(OrbitShapes.small)
                    .clickable { onSelect(index) }
                    .padding(horizontal = 12.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    label,
                    color = if (selected) colors.accent else colors.bodyText,
                    fontSize = 15.sp,
                    modifier = Modifier.weight(1f),
                )
                if (selected) {
                    OrbitIcon(OrbitIconName.check, colors.accent, size = 18.dp)
                }
            }
        }
    }
}

@Composable
fun OrbitStatTile(label: String, value: String, modifier: Modifier = Modifier) {
    val colors = OrbitTheme.colors
    Column(
        modifier = modifier
            .clip(OrbitShapes.medium)
            .background(colors.surface)
            .padding(horizontal = 12.dp, vertical = 12.dp),
    ) {
        Text(label, color = colors.secondaryText, fontSize = 12.sp)
        Spacer(Modifier.height(4.dp))
        Text(value, color = colors.titleText, fontSize = 24.sp, fontWeight = FontWeight.SemiBold)
    }
}
