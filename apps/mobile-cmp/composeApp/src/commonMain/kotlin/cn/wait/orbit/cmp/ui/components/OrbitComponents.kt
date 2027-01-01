package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.zIndex
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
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
import cn.wait.orbit.cmp.core.platform.orbitNativeGlassSupported
import cn.wait.orbit.cmp.core.theme.OrbitColors
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitMotion
import cn.wait.orbit.cmp.core.theme.LocalOrbitDark
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.theme.orbitTransition
import cn.wait.orbit.cmp.core.theme.orbitTween
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.CompletionFeedback
import cn.wait.orbit.cmp.data.performOrbitHaptic
import cn.wait.orbit.cmp.navigation.TextInputFocusGuard
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.Priority
import cn.wait.orbit.cmp.core.time.dueDateText
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.todayLocal
import androidx.compose.foundation.LocalIndication
import top.yukonga.miuix.kmp.basic.Button
import top.yukonga.miuix.kmp.basic.BasicComponent
import top.yukonga.miuix.kmp.basic.BasicComponentDefaults
import top.yukonga.miuix.kmp.basic.Card
import top.yukonga.miuix.kmp.basic.CardDefaults
import top.yukonga.miuix.kmp.basic.Checkbox
import top.yukonga.miuix.kmp.basic.CheckboxDefaults
import top.yukonga.miuix.kmp.basic.Switch
import top.yukonga.miuix.kmp.preference.SwitchPreference
import top.yukonga.miuix.kmp.theme.MiuixTheme
import kotlinx.coroutines.delay
import androidx.compose.foundation.interaction.MutableInteractionSource
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.basic.HorizontalDivider
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.glass.GlassBottomSheet
import top.yukonga.miuix.kmp.glass.GlassDropdownPreference
import top.yukonga.miuix.kmp.preference.CheckboxLocation
import top.yukonga.miuix.kmp.preference.CheckboxPreference
import top.yukonga.miuix.kmp.preference.RadioButtonLocation
import top.yukonga.miuix.kmp.preference.RadioButtonPreference
import top.yukonga.miuix.kmp.squircle.squircleClip

/** 十六进制色值（#RRGGBB）→ Compose Color。 */
fun hexColor(hex: String): Color {
    val clean = hex.removePrefix("#")
    val value = clean.toLongOrNull(16) ?: 0x9CA3AF
    return Color(0xFF000000 or value)
}

/** Compose Color → 十六进制色值（#RRGGBB，大写）。 */
fun colorToHex(color: Color): String {
    val rgb = color.toArgb() and 0xFFFFFF
    return "#" + rgb.toString(16).padStart(6, '0').uppercase()
}

/** 非 OS4 页头高度（内容让位 / 叠层布局共用）。 */
val OrbitPageHeaderHeight: Dp = 56.dp

/** 下拉刷新四态中文文案（Miuix PullToRefresh 默认英文，全量显式传中文）。 */
val OrbitPullToRefreshTexts = listOf("下拉刷新", "松开刷新", "正在刷新…", "刷新成功")

/** 点击反馈沿用当前 Miuix 主题的按压指示。 */
@Composable
fun Modifier.orbitClickable(
    onClick: () -> Unit,
    enabled: Boolean = true,
    role: Role? = null,
    interactionSource: MutableInteractionSource? = null,
): Modifier {
    val source = remember(interactionSource) { interactionSource ?: MutableInteractionSource() }
    return clickable(
        interactionSource = source,
        indication = LocalIndication.current,
        enabled = enabled,
        role = role,
        onClick = onClick,
    )
}

/** 列表行长按/点击共用 Miuix 主题按压指示。 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.orbitCombinedClickable(
    onClick: () -> Unit,
    onLongClick: (() -> Unit)? = null,
    enabled: Boolean = true,
    role: Role? = null,
    interactionSource: MutableInteractionSource? = null,
): Modifier {
    val source = remember(interactionSource) { interactionSource ?: MutableInteractionSource() }
    return combinedClickable(
        interactionSource = source,
        indication = LocalIndication.current,
        enabled = enabled,
        role = role,
        onClick = onClick,
        onLongClick = onLongClick,
    )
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
    modifier: Modifier = Modifier,
    /** 有玻璃采样源时启用 Miuix 原生玻璃页头（居中标题 + 72% 底色压底）。 */
    glass: Boolean = true,
) {
    val colors = OrbitTheme.colors
    val glassSource = LocalOrbitGlassSource.current
    val glassSupported = remember { orbitNativeGlassSupported() }
    val headerSurface = if (glass && glassSupported && glassSource != null) {
        Modifier.orbitHeaderGlass(source = glassSource, tint = colors.background.copy(alpha = 0.72f))
    } else {
        Modifier.background(colors.background)
    }
    Column(modifier = modifier.fillMaxWidth()) {
        Box(modifier = Modifier.fillMaxWidth()) {
            // 玻璃材质层与内容分层：textureBlur 的离屏内容合成在部分 GPU（MuMu/SwiftShader）
            // 上重录时会把标题/图标本体残留成灰块，背景层保持无内容、文字走独立普通绘制。
            Box(modifier = Modifier.matchParentSize().then(headerSurface))
            Column(modifier = Modifier.fillMaxWidth()) {
                if (titleWidget != null) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(56.dp)
                            .padding(horizontal = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (leading != null) {
                            Box(modifier = Modifier.size(44.dp), contentAlignment = Alignment.Center) {
                                leading()
                            }
                        } else if (onBack != null) {
                            OrbitIconButton(OrbitIconName.chevronLeft, "返回", onClick = onBack)
                        }
                        Box(
                            modifier = Modifier.weight(1f),
                            contentAlignment = Alignment.Center,
                        ) {
                            titleWidget()
                        }
                        Row(verticalAlignment = Alignment.CenterVertically, content = actions)
                    }
                } else {
                    // 居中玻璃页头（MiuixHeader / OS4 形态）：标题在整栏
                    // 水平居中、左右动作槽绝对贴边。不再使用 GlassTopAppBar 的渐进模糊带——
                    // 其背景带按窗口原始状态栏高度计算，而外壳 Scaffold 已消费状态栏内边距，
                    // 会向下溢出约 40dp 把正文首行（分组标题）糊掉/裁切。
                    Box(modifier = Modifier.fillMaxWidth().height(56.dp)) {
                        if (leading != null) {
                            Box(
                                modifier = Modifier.align(Alignment.CenterStart).padding(start = 8.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                leading()
                            }
                        } else if (onBack != null) {
                            OrbitIconButton(
                                OrbitIconName.chevronLeft,
                                "返回",
                                onClick = onBack,
                                modifier = Modifier.align(Alignment.CenterStart).padding(start = 4.dp),
                            )
                        }
                        Column(
                            modifier = Modifier
                                .align(Alignment.Center)
                                .fillMaxWidth()
                                .padding(horizontal = 64.dp)
                                .orbitTopBarDoubleTap(),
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
                            modifier = Modifier
                                .align(Alignment.CenterEnd)
                                .height(48.dp)
                                .padding(end = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            content = actions,
                        )
                    }
                }
            }
        }
        if (progress != null) {
            // 首次组合直接落在目标值（animateFloatAsState 首帧即终态），
            // 之后随进度变化平滑过渡，不闪跳。
            val animatedProgress by animateFloatAsState(
                targetValue = progress.coerceIn(0f, 1f),
                animationSpec = orbitTween(OrbitMotion.normal, OrbitMotion.standard),
                label = "header-progress",
            )
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                progress = animatedProgress,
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
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier =
            modifier
                .sizeIn(minWidth = minTarget, minHeight = minTarget)
                .clip(CircleShape)
                .orbitPressHighlight(interaction, CircleShape)
                .orbitHoverFocusRing(interaction, cornerRadius = minTarget / 2)
                .clickable(
                    interactionSource = interaction,
                    indication = LocalIndication.current,
                    role = Role.Button,
                    onClick = onClick,
                ).semantics { this.contentDescription = contentDescription },
        contentAlignment = Alignment.Center,
    ) {
        OrbitIcon(icon, tint, size = size)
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
    Card(
        modifier = modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        insideMargin = padding,
        colors = CardDefaults.defaultColors(background),
        onClick = onClick,
        content = content,
    )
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
    val shape = OrbitShapes.small
    val isSelected = selected
    val background by animateColorAsState(
        targetValue = if (isSelected) colors.accent.copy(alpha = 0.16f) else Color.Transparent,
        animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
        label = "chip-bg",
    )
    val borderColor by animateColorAsState(
        targetValue = if (isSelected) colors.accent.copy(alpha = 0.55f) else colors.outline,
        animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
        label = "chip-border",
    )
    val textColor by animateColorAsState(
        targetValue = if (isSelected) colors.accent else colors.bodyText,
        animationSpec = orbitTransition<Color>(OrbitMotion.fast, OrbitMotion.standard),
        label = "chip-text",
    )
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .clip(shape)
            .background(background)
            .border(1.dp, borderColor, shape)
            .orbitPressHighlight(interaction, shape)
            .orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusSmall.dp)
            .orbitClickable(onClick = onClick, interactionSource = interaction)
            .semantics(mergeDescendants = true) {
                this.selected = isSelected
                role = Role.Button
            }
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
            color = textColor,
            fontSize = 13.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}

/**
 * 任务勾选框：Miuix 圆形勾选（勾选转主题色、带水波按压反馈），未勾选时
 * 以优先级色作为圆底色标；可点热区不小于 48dp（视觉尺寸不缩热区）。
 */
@Composable
fun OrbitCheckbox(
    checked: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    priority: Int = 0,
    enabled: Boolean = true,
    size: Dp = OrbitDimens.taskCheckboxSize,
    /** 密集行（四象限格内）：高仅取视觉边长、宽保留 44dp 热区（对齐 Flutter 矩阵行）。 */
    compact: Boolean = false,
) {
    val colors = OrbitTheme.colors
    val haptics = LocalHapticFeedback.current
    val reduceMotion = LocalOrbitReduceMotion.current
    val ring = Priority.ringColor(priority)?.let(::hexColor)
    val targetW = if (compact) 44.dp else if (size < 48.dp) 48.dp else size
    val targetH = if (compact) size else if (size < 48.dp) 48.dp else size
    // 完成脉冲：仅从未完成→完成时播放一次，减弱动态直接终态；scale 在绘制层读取不触发重组。
    val pulseSpec = orbitTween(OrbitMotion.normal, OrbitMotion.bounce)
    val pop = remember { Animatable(1f) }
    var previousChecked by remember { mutableStateOf(checked) }
    LaunchedEffect(checked) {
        if (checked != previousChecked) {
            previousChecked = checked
            if (checked && !reduceMotion) {
                pop.snapTo(0f)
                pop.animateTo(1f, pulseSpec)
            } else {
                pop.snapTo(1f)
            }
        }
    }
    Box(
        modifier = modifier
            .size(width = targetW, height = targetH)
            .toggleable(
                value = checked,
                enabled = enabled,
                role = Role.Checkbox,
                onValueChange = {
                    performOrbitHaptic(
                        haptics,
                        if (checked) cn.wait.orbit.cmp.data.OrbitHapticAction.REOPEN else cn.wait.orbit.cmp.data.OrbitHapticAction.COMPLETE,
                    )
                    onClick()
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(size)
                .graphicsLayer {
                    val scale = if (reduceMotion) 1f else CompletionFeedback.popScale(pop.value)
                    scaleX = scale
                    scaleY = scale
                },
        ) {
            Checkbox(
                state = if (checked) ToggleableState.On else ToggleableState.Off,
                onClick = null,
                enabled = enabled,
                modifier = Modifier
                    .clearAndSetSemantics {}
                    .size(size),
                colors = CheckboxDefaults.checkboxColors(
                    checkedBackgroundColor = MiuixTheme.colorScheme.primary,
                    uncheckedBackgroundColor = ring ?: MiuixTheme.colorScheme.secondary,
                    disabledCheckedBackgroundColor = MiuixTheme.colorScheme.disabledPrimary,
                    disabledUncheckedBackgroundColor = MiuixTheme.colorScheme.disabledSecondary,
                    checkedForegroundColor = colors.onAccent,
                ),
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
    val interaction = remember { MutableInteractionSource() }
    Button(
        onClick = onClick,
        modifier = modifier.orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusMedium.dp),
        enabled = enabled,
        // 对齐 Flutter OrbitButton（MiuixButton）：48 最小高、14 统一圆角、
        // 水平 16 / 垂直 12 内边距、按钮字阶 17sp。
        minHeight = OrbitDimens.touchTarget,
        cornerRadius = OrbitShapes.radiusMedium.dp,
        colors = if (danger) {
            ButtonDefaults.buttonColors(
                color = colors.surfaceSecondary,
                contentColor = colors.destructive,
            )
        } else {
            ButtonDefaults.buttonColorsPrimary(color = colors.accent, contentColor = Color.White)
        },
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
        interactionSource = interaction,
    ) {
        Text(text, fontSize = 17.sp)
    }
}

@Composable
fun OrbitSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Switch(checked = checked, onCheckedChange = onCheckedChange, modifier = modifier)
}

@Composable
fun OrbitTonalButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    danger: Boolean = false,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    Button(
        onClick = onClick,
        modifier = modifier.orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusMedium.dp),
        enabled = enabled,
        minHeight = OrbitDimens.touchTarget,
        cornerRadius = OrbitShapes.radiusMedium.dp,
        colors = ButtonDefaults.buttonColors(
            color = colors.surfaceSecondary,
            contentColor = if (danger) colors.destructive else colors.bodyText,
        ),
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
        interactionSource = interaction,
    ) {
        Text(text, fontSize = 17.sp)
    }
}

@Composable
fun OrbitTextButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    color: Color? = null,
) {
    val colors = OrbitTheme.colors
    val contentColor = when {
        !enabled -> colors.deactivatedText
        else -> color ?: colors.accent
    }
    val interaction = remember { MutableInteractionSource() }
    // 文字按钮同源 Miuix Button（透明底）：Flutter OrbitButton.text 仍是
    // MiuixButton，48 最小高 / 14 圆角 / 17sp，与主/次按钮同几何。
    Button(
        onClick = onClick,
        modifier = modifier.orbitHoverFocusRing(interaction, cornerRadius = OrbitShapes.radiusMedium.dp),
        enabled = enabled,
        minHeight = OrbitDimens.touchTarget,
        cornerRadius = OrbitShapes.radiusMedium.dp,
        colors = ButtonDefaults.buttonColors(color = Color.Transparent, contentColor = contentColor),
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
        interactionSource = interaction,
    ) {
        Text(text, fontSize = 17.sp, color = contentColor)
    }
}

@Composable
fun OrbitEmptyState(
    icon: OrbitIconName,
    title: String,
    hint: String? = null,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    /** 紧凑档（象限/看板列/表格空态）：缩小图标与上下留白，避免窄圆形变体溢出。 */
    compact: Boolean = false,
) {
    val colors = OrbitTheme.colors
    val iconSize = if (compact) 32.dp else 56.dp
    val verticalPadding = if (compact) 16.dp else 48.dp
    val iconGap = if (compact) 6.dp else 12.dp
    Column(
        modifier = modifier.fillMaxWidth().padding(vertical = verticalPadding),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // 对齐 Flutter EmptyState：56dp 图标（iconText 50%）、12 间距、14sp 居中
        // 文案、可选 16 间距浅灰实心按钮。
        OrbitIcon(icon, colors.iconText.copy(alpha = 0.5f), size = iconSize, strokeWidth = 1.5f)
        Spacer(Modifier.height(iconGap))
        Text(
            title,
            color = colors.secondaryText,
            fontSize = if (compact) 13.sp else 14.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        if (hint != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                hint,
                color = colors.deactivatedText,
                fontSize = if (compact) 11.sp else 12.sp,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
        }
        if (actionLabel != null && onAction != null) {
            Spacer(Modifier.height(16.dp))
            OrbitTonalButton(actionLabel, onClick = onAction)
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
    val focusToken = remember { Any() }
    DisposableEffect(focusToken) {
        onDispose { TextInputFocusGuard.release(focusToken) }
    }
    // 内部换 Miuix TextField：焦点边框/标签动画/IME 内边距/清除钮全部走库内实现。
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth()
            .then(if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier)
            .onFocusChanged { TextInputFocusGuard.setFocused(focusToken, it.isFocused) },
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
    showChevron: Boolean = true,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .orbitHoverFocusRing(interaction)
            .orbitClickable(onClick = onClick, interactionSource = interaction)
            .semantics(mergeDescendants = true) { role = Role.Button }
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
        // 选中态行（✓ / 当前）不再叠导航箭头，避免「✓ ›」语义冲突。
        if (showChevron && trailing != "✓" && trailing != "当前") {
            Spacer(Modifier.width(6.dp))
            OrbitIcon(OrbitIconName.chevronRight, colors.deactivatedText, size = 16.dp)
        }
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
    val interaction = remember { MutableInteractionSource() }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(
                if (onClick != null) {
                    Modifier.orbitHoverFocusRing(interaction).orbitClickable(onClick = onClick, interactionSource = interaction)
                } else {
                    Modifier
                },
            )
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
 * 底部弹层卡：承载 Miuix `miuix-glass` [GlassBottomSheet]（MiuixBottomSheet 形态）。
 *
 * 贴底通栏、顶部 28 圆角、库内拖拽柄与 OS4 弹出动效；遮罩/下滑关闭/返回键/IME
 * 避让全交库内实现，不再自绘关闭钮（点遮罩、下滑或返回关闭）。弹层渲染在根
 * Miuix Scaffold 的弹层宿主里（`App.kt` 已提供）。
 */
@Composable
fun OrbitSheet(
    /** null = 无标题行（快速添加面板等与 Flutter 同款的纯内容弹层）。 */
    title: String? = null,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    contentPadding: DpSize = DpSize(OrbitDimens.space16, OrbitDimens.space12),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    var visible by remember { mutableStateOf(true) }
    val currentOnDismiss by rememberUpdatedState(onDismiss)
    val layer = LocalOrbitOverlayLayer.current
    // 程序化关闭（按钮/选择行调用 overlay.dismiss()）也走 Miuix 退场动画：
    // 登记「收起 visible」入口，动画播完 onDismissFinished 再按层 id 摘层。
    DisposableEffect(layer) {
        layer?.registerClose { visible = false }
        onDispose { layer?.unregisterClose() }
    }
    GlassBottomSheet(
        show = visible,
        onDismissRequest = { visible = false },
        onDismissFinished = {
            if (layer != null) layer.finish { currentOnDismiss() } else currentOnDismiss()
        },
        backdrop = null,
        modifier = modifier,
        progressiveBlur = false,
        stroke = null,
        containerColor = MiuixTheme.colorScheme.surface.copy(alpha = 1f),
        dragHandleColor = MiuixTheme.colorScheme.onSurfaceVariantSummary.copy(alpha = 0.2f),
        insideMargin = DpSize(0.dp, 0.dp),
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(innerPadding)
                .windowInsetsPadding(
                    WindowInsets.systemBars
                        .union(WindowInsets.displayCutout)
                        .only(WindowInsetsSides.Bottom),
                ),
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                if (title != null) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 12.dp),
                    ) {
                        Text(
                            text = title,
                            color = colors.titleText,
                            style = MiuixTheme.textStyles.title4,
                        )
                        if (subtitle != null) {
                            Text(
                                text = subtitle,
                                color = colors.secondaryText,
                                style = MiuixTheme.textStyles.body2,
                            )
                        }
                    }
                }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(
                            start = contentPadding.width,
                            end = contentPadding.width,
                            top = if (title == null) contentPadding.height else 0.dp,
                            bottom = contentPadding.height,
                        )
                        .verticalScroll(rememberScrollState()),
                    content = content,
                )
            }
        }
    }
}

@Composable
fun OrbitConfirmSheet(
    title: String,
    message: String,
    confirmLabel: String = "确认",
    cancelLabel: String? = "取消",
    destructive: Boolean = false,
    /** 确认钮冷静期秒数（>0 时按钮倒计时「确认（3s）」并禁用，对齐 Flutter holdSeconds）。 */
    holdSeconds: Int = 0,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var remaining by remember(title, holdSeconds) { mutableStateOf(holdSeconds.coerceAtLeast(0)) }
    // 退场窗提交闸：确认后按钮立即失效且回调至多触发一次；否则连点/退场动画内
    // 回车会二次 `overlay.dismiss()`（摘掉下层弹层）并重复执行删除/覆盖等业务动作。
    var submitted by remember(title) { mutableStateOf(false) }
    LaunchedEffect(title, holdSeconds) {
        while (remaining > 0) {
            delay(1000)
            remaining -= 1
        }
    }
    OrbitSheet(title = title, onDismiss = { if (!submitted) onDismiss() }) {
        Text(message, color = colors.secondaryText, fontSize = 14.sp)
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (cancelLabel != null) {
                OrbitTonalButton(
                    cancelLabel,
                    onClick = { if (!submitted) onDismiss() },
                    modifier = Modifier.weight(1f),
                    enabled = !submitted,
                )
            }
            OrbitPrimaryButton(
                if (remaining > 0) "$confirmLabel（${remaining}s）" else confirmLabel,
                // 先收确认层再跑回调：回调里再 `dismiss()` 会弹掉下层弹层（如编辑
                // 抽屉内确认删除 → 确认层与抽屉一起关闭），层栈语义下顺序敏感。
                onClick = {
                    if (submitted) return@OrbitPrimaryButton
                    submitted = true
                    onDismiss()
                    onConfirm()
                },
                modifier = Modifier.weight(1f),
                enabled = remaining <= 0 && !submitted,
                danger = destructive,
            )
        }
    }
}

/** 单选列表条目：标题 + 选中态 + 可选前置内容（色点 / 图标）。 */
data class OrbitChoice(
    val label: String,
    val selected: Boolean,
    val leading: (@Composable () -> Unit)? = null,
)

/** Miuix 单选列表（Card + RadioButtonPreference）：底部弹层选择器统一版式。 */
@Composable
fun OrbitChoiceList(
    options: List<OrbitChoice>,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        insideMargin = PaddingValues(0.dp),
        colors = CardDefaults.defaultColors(MiuixTheme.colorScheme.surfaceContainer),
    ) {
        options.forEachIndexed { index, option ->
            RadioButtonPreference(
                title = option.label,
                selected = option.selected,
                onClick = { onSelect(index) },
                startAction = option.leading,
                radioButtonLocation = RadioButtonLocation.End,
                modifier = Modifier.squircleClip(16.dp),
            )
        }
    }
}

/** 多选列表条目：标题 + 勾选态 + 可选前置内容（色点 / 图标）。 */
data class OrbitCheckChoice(
    val label: String,
    val checked: Boolean,
    val leading: (@Composable () -> Unit)? = null,
)

/** Miuix 多选列表（Card + CheckboxPreference，勾选在行尾）。 */
@Composable
fun OrbitCheckboxList(
    options: List<OrbitCheckChoice>,
    onCheckedChange: (Int, Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier.fillMaxWidth(),
        cornerRadius = 16.dp,
        insideMargin = PaddingValues(0.dp),
        colors = CardDefaults.defaultColors(MiuixTheme.colorScheme.surfaceContainer),
    ) {
        options.forEachIndexed { index, option ->
            CheckboxPreference(
                title = option.label,
                checked = option.checked,
                onCheckedChange = { checked -> onCheckedChange(index, checked) },
                startAction = option.leading,
                checkboxLocation = CheckboxLocation.End,
                modifier = Modifier.squircleClip(16.dp),
            )
        }
    }
}

/** 单选项列表（选择器）：Card + Miuix RadioButtonPreference，选中项强调色。 */
@Composable
fun OrbitOptionList(
    options: List<Pair<String, Boolean>>,
    onSelect: (Int) -> Unit,
) {
    OrbitChoiceList(options.map { (label, selected) -> OrbitChoice(label, selected) }, onSelect)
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
        val numeric = value.toIntOrNull()
        if (numeric != null) {
            OrbitAnimatedNumber(value = numeric, label = label, fontWeight = FontWeight.SemiBold)
        } else {
            Text(value, color = colors.titleText, fontSize = 24.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}


// ══ 设置页版式原语（对齐 Flutter `orbit_settings_group.dart`）══
// 分组标题 = 卡外 14sp 加粗中性灰（28×8 内边距）；卡体水平 12 外距零内边距；
// 行件 16×14 内边距；行间分隔线左缩进 56 对齐行标题。

@Composable
fun OrbitSettingsTitle(
    text: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val titleColor = MiuixTheme.colorScheme.onBackgroundVariant
    val titleStyle = MiuixTheme.textStyles.subtitle
    if (subtitle == null && trailing == null) {
        Text(
            text,
            color = titleColor,
            style = titleStyle,
            fontWeight = FontWeight.Medium,
            modifier = modifier.padding(start = 28.dp, top = 8.dp, end = 16.dp, bottom = 8.dp),
        )
        return
    }
    Row(
        modifier = modifier.fillMaxWidth().padding(start = 28.dp, top = 8.dp, end = 16.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text,
                color = titleColor,
                style = titleStyle,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (subtitle != null) {
                Spacer(Modifier.width(8.dp))
                Text(
                    subtitle,
                    color = MiuixTheme.colorScheme.onSurfaceVariantSummary,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
            }
        }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            trailing()
        }
    }
}

@Composable
fun OrbitSettingsCard(content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp),
        cornerRadius = CardDefaults.CornerRadius,
        insideMargin = PaddingValues(0.dp),
        colors = CardDefaults.defaultColors(MiuixTheme.colorScheme.surfaceContainer),
        content = content,
    )
}

@Composable
fun OrbitSettingsDivider() {
    // Miuix 偏好卡片为整块行组，行间不加分隔线。
}

@Composable
private fun OrbitPreferenceLeadingIcon(icon: OrbitIconName, enabled: Boolean, tint: Color? = null) {
    OrbitIcon(
        name = icon,
        tint = if (enabled) tint ?: MiuixTheme.colorScheme.onBackground
        else MiuixTheme.colorScheme.disabledOnSecondaryVariant,
        size = 28.dp,
        modifier = Modifier.padding(end = 8.dp),
    )
}

@Composable
fun OrbitSettingsDesc(text: String, faint: Boolean = false) {
    val colors = OrbitTheme.colors
    Text(
        text,
        color = colors.secondaryText.copy(alpha = if (faint) 0.7f else 1f),
        fontSize = 12.sp,
        modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 4.dp),
    )
}

@Composable
fun OrbitSettingsNote(text: String, faint: Boolean = false) {
    val colors = OrbitTheme.colors
    Text(
        text,
        color = colors.secondaryText.copy(alpha = if (faint) 0.7f else 1f),
        fontSize = 12.sp,
        modifier = Modifier.padding(start = 16.dp, top = 4.dp, end = 16.dp, bottom = 12.dp),
    )
}

@Composable
fun OrbitSettingsActions(content: @Composable () -> Unit) {
    Box(modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 14.dp)) {
        content()
    }
}

@Composable
fun OrbitSettingsRow(
    title: String,
    onClick: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    summary: String? = null,
    value: String? = null,
    titleColor: Color? = null,
    enabled: Boolean = true,
    icon: OrbitIconName? = null,
    iconTint: Color? = null,
    showChevron: Boolean = onClick != null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val colors = OrbitTheme.colors
    val interaction = remember { MutableInteractionSource() }
    BasicComponent(
        modifier =
            if (onClick != null) {
                modifier.orbitHoverFocusRing(interaction)
            } else {
                modifier
            },
        title = title,
        titleColor = if (titleColor != null) {
            BasicComponentDefaults.titleColor(color = titleColor)
        } else {
            BasicComponentDefaults.titleColor()
        },
        summary = summary,
        startAction = icon?.let { { OrbitPreferenceLeadingIcon(it, enabled, iconTint) } },
        endActions = if (value != null || trailing != null || showChevron) {
            {
                if (value != null) {
                    Text(
                        text = value,
                        color = colors.secondaryText,
                        fontSize = 14.sp,
                        maxLines = 1,
                        modifier = Modifier.align(Alignment.CenterVertically),
                    )
                }
                if (trailing != null) {
                    Spacer(Modifier.width(8.dp))
                    trailing()
                }
                if (showChevron) {
                    Spacer(Modifier.width(4.dp))
                    OrbitIcon(
                        name = OrbitIconName.chevronRight,
                        tint = colors.iconText,
                        size = 20.dp,
                        modifier = Modifier.align(Alignment.CenterVertically),
                    )
                }
            }
        } else {
            null
        },
        onClick = onClick,
        enabled = enabled,
        interactionSource = if (onClick != null) interaction else null,
    )
}

@Composable
fun OrbitSettingsSwitchRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    summary: String? = null,
    enabled: Boolean = true,
) {
    SwitchPreference(
        checked = checked,
        onCheckedChange = onCheckedChange,
        title = title,
        summary = summary,
        enabled = enabled,
    )
}

/**
 * 内联玻璃下拉偏好行（Miuix 玻璃下拉形态）：行内常驻当前值 + 上下双箭头，
 * 点击就地展开 Miuix 玻璃选项面板。设置页所有固定枚举档位统一用它。
 */
@Composable
fun OrbitGlassDropdownPreference(
    title: String,
    items: List<String>,
    selectedIndex: Int,
    onSelectedIndexChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
    summary: String? = null,
    enabled: Boolean = true,
    startIcon: OrbitIconName? = null,
    insideMargin: PaddingValues = BasicComponentDefaults.InsideMargin,
) {
    val glassBackdrop = LocalOrbitGlassSource.current?.takeIf { orbitNativeGlassSupported() }
    GlassDropdownPreference(
        title = title,
        items = items,
        selectedIndex = selectedIndex,
        onSelectedIndexChange = onSelectedIndexChange,
        backdrop = glassBackdrop,
        modifier = modifier,
        enabled = enabled,
        summary = summary,
        startAction = startIcon?.let { { OrbitPreferenceLeadingIcon(it, enabled) } },
        insideMargin = insideMargin,
    )
}


/**
 * 离散色板原语（对齐 Flutter `OrbitColorSwatches`）：色点视觉 36dp、外层补到 48dp 热区，
 * 间距 12dp，选中态 2px `titleText` 描边 + 白色对勾（大小写不敏感）。
 */
@Composable
fun OrbitColorSwatches(
    hexes: List<String>,
    selectedHex: String,
    onSelected: (String) -> Unit,
) {
    val colors = OrbitTheme.colors
    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        hexes.chunked(6).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { hex ->
                    val selected = hex.equals(selectedHex, ignoreCase = true)
                    val interaction = remember(hex) { MutableInteractionSource() }
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .orbitPressHighlight(interaction, CircleShape)
                            .orbitHoverFocusRing(interaction, cornerRadius = 24.dp)
                            .orbitClickable(onClick = { onSelected(hex) }, interactionSource = interaction),
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(36.dp)
                                .clip(CircleShape)
                                .background(hexColor(hex))
                                .then(
                                    if (selected) {
                                        Modifier.border(2.dp, colors.titleText, CircleShape)
                                    } else {
                                        Modifier
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            if (selected) {
                                OrbitIcon(OrbitIconName.check, colors.onAccent, size = 18.dp, strokeWidth = 3f)
                            }
                        }
                    }
                }
            }
        }
    }
}

/**
 * 实时玻璃页头页：滚动内容用 `layerBackdrop` 录进独立采样源，页头作为源之外的
 * 后置兄弟节点采样（Miuix blur 要求源与消费方是兄弟，不能是祖先/后代）。内容
 * 顶部留白由调用方在 contentPadding / Modifier 里加 [OrbitPageHeaderHeight]（56dp）。
 */
@Composable
fun OrbitGlassHeaderPage(
    header: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    overlay: @Composable BoxScope.() -> Unit = {},
    content: @Composable () -> Unit,
) {
    val source = rememberOrbitGlassSource()
    val glassSupported = remember { orbitNativeGlassSupported() }
    CompositionLocalProvider(LocalOrbitGlassSource provides if (glassSupported) source else null) {
        Box(modifier = modifier.fillMaxSize()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .then(if (glassSupported) Modifier.layerBackdrop(source) else Modifier),
            ) { content() }
            overlay()
            Box(modifier = Modifier.fillMaxWidth().align(Alignment.TopCenter)) { header() }
        }
    }
}
