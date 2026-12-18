package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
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
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.zIndex
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.semantics.Role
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
import cn.wait.orbit.cmp.core.theme.LocalOrbitDark
import cn.wait.orbit.cmp.core.theme.OrbitSaltTheme
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitType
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
import top.yukonga.miuix.kmp.basic.Button
import com.moriafly.salt.ui.Switcher
import com.moriafly.salt.ui.UnstableSaltUiApi
import kotlinx.coroutines.delay
import top.yukonga.miuix.kmp.basic.ButtonDefaults
import top.yukonga.miuix.kmp.basic.HorizontalDivider
import top.yukonga.miuix.kmp.basic.IconButton
import top.yukonga.miuix.kmp.basic.LinearProgressIndicator
import top.yukonga.miuix.kmp.basic.ProgressIndicatorDefaults
import top.yukonga.miuix.kmp.basic.Text
import top.yukonga.miuix.kmp.basic.TextButton
import top.yukonga.miuix.kmp.basic.TextField
import top.yukonga.miuix.kmp.basic.TextFieldDefaults
import top.yukonga.miuix.kmp.blur.layerBackdrop
import top.yukonga.miuix.kmp.overlay.OverlayBottomSheet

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
    /** 有玻璃采样源时启用 Miuix 原生背景模糊（内容从页头下方滚过时实时采样）。 */
    glass: Boolean = true,
) {
    val colors = OrbitTheme.colors
    val dark = LocalOrbitDark.current
    val glassSource = LocalOrbitGlassSource.current
    // 页头玻璃层：scrolling content 从下方穿过，顶栏只留极淡的 air 过渡，
    // 不再叠旧主题色渐变（Apple 规范：无染色导航底、无硬分隔线）。
    val headerTint = Brush.verticalGradient(
        listOf(
            colors.background.copy(alpha = if (dark) 0.62f else 0.55f),
            Color.Transparent,
        ),
    )
    val headerContent: @Composable ColumnScope.() -> Unit = {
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
                        fontSize = OrbitType.largeTitle,
                        fontWeight = FontWeight.Bold,
                        lineHeight = 36.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    )
                    if (subtitle != null) {
                        Text(
                            text = subtitle,
                            color = colors.titanium,
                            fontSize = OrbitType.caption,
                            lineHeight = 15.sp,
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
                    // 对齐 Flutter non-os4 页头：左右 16，返回钮 48，标题起点 16
                    //（无返回钮）或 64（有返回钮），动作槽距右缘 16。
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (onBack != null) {
                    OrbitIconButton(OrbitIconName.chevronLeft, "返回", onClick = onBack)
                }
                if (titleWidget != null) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .padding(start = 0.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        titleWidget()
                    }
                } else {
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .padding(start = 0.dp),
                    ) {
                        // Apple 页头：上方 13pt titanium caption + 下方 32pt bold 大标题。
                        if (subtitle != null) {
                            Text(
                                text = subtitle,
                                color = colors.titanium,
                                fontSize = OrbitType.caption,
                                lineHeight = 15.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Text(
                            text = title,
                            color = colors.ink,
                            fontSize = OrbitType.largeTitle,
                            fontWeight = FontWeight.Bold,
                            lineHeight = 36.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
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
    val source = glassSource
    if (glass && source != null) {
        // 实时玻璃页头：Miuix 原生背景模糊采样页面内容 + 底色 72% 压底 + 主题色渐变。
        Column(
            modifier = modifier
                .fillMaxWidth()
                .orbitHeaderGlass(source = source, tint = colors.background.copy(alpha = 0.72f))
                .background(headerTint),
            content = headerContent,
        )
    } else {
        Column(
            modifier = modifier
                .fillMaxWidth()
                .background(colors.background)
                .background(headerTint),
            content = headerContent,
        )
    }
}

@Composable
fun OrbitIconButton(
    icon: OrbitIconName,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = OrbitTheme.colors.ink,
    size: Dp = OrbitDimens.iconSizeLg,
    compact: Boolean = false,
) {
    val colors = OrbitTheme.colors
    val minTarget = if (compact) 44.dp else 48.dp
    // 规范：顶栏/工具条动作 = 44pt 玻璃圆形钮（符号 17pt medium，ink 色），
    // 视觉圆 44 居中在 48 热区内（compact 档即 44）。
    IconButton(
        onClick = onClick,
        modifier = modifier
            .clip(CircleShape)
            .background(colors.surface.copy(alpha = 0.72f))
            .border(1.dp, colors.outline, CircleShape),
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
    background: Color = OrbitTheme.colors.surface.copy(alpha = 0.90f),
    border: Boolean = true,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    val shape = OrbitShapes.large
    // 规范 Level 1 内容卡：26pt 连续圆角、近不透明白（90%）、0.5–1pt hairline、
    // 极轻环境阴影（black 5%，r18 y8 → 6dp 近似）。内容卡永不做玻璃。
    val base = modifier
        .fillMaxWidth()
        .shadow(
            6.dp,
            shape,
            clip = false,
            ambientColor = colors.ink.copy(alpha = 0.05f),
            spotColor = colors.ink.copy(alpha = 0.05f),
        )
        .clip(shape)
        .background(background)
    val shaped = if (border) base.border(1.dp, colors.outline, shape) else base
    Column(
        modifier = if (onClick != null) shaped.clickable(onClick = onClick) else shaped,
    ) {
        Column(modifier = Modifier.padding(padding), content = content)
    }
}

/** air mesh 背景（规范：air-ice 顶、air 中、air-silver/air-mint 低角，低对比微光）。 */
@Composable
fun OrbitAirBackground(modifier: Modifier = Modifier) {
    val colors = OrbitTheme.colors
    Box(
        modifier = modifier.background(
            Brush.verticalGradient(
                listOf(colors.airIce, colors.air, colors.airSilver),
            ),
        ),
    ) {
        Box(
            modifier = Modifier
                .matchParentSize()
                .background(
                    Brush.radialGradient(
                        colors = listOf(colors.airMint, Color.Transparent),
                        radius = 1200f,
                    ),
                ),
        )
    }
}

@Composable
fun OrbitSectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        modifier = modifier,
        color = OrbitTheme.colors.titanium,
        fontSize = OrbitType.caption,
        fontWeight = FontWeight.Medium,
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
            .background(if (selected) colors.inkGlass else colors.tile)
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
            color = if (selected) colors.onInkGlass else colors.titanium,
            fontSize = OrbitType.caption,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}

/**
 * 任务勾选框（方角形态，对齐 Flutter `OrbitCheckbox` 2026-11-09 版）：
 * 视觉边长默认 22dp（详情标题传 28dp），4dp 圆角 + 2dp 描边；未勾选为空心框、
 * 描边承载优先级（P0「无」回落 40% 次要文字灰），勾选后弱化灰实底 + 白勾；
 * 可点热区不小于 48dp（Android 触控标准；视觉方框不缩热区）。
 * 勾选切换带快速底色/勾形缩放淡入（120ms）。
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
    val ring = Priority.ringColor(priority)?.let(::hexColor)
    // 规范：选中态一律 ink（单色），未选空环仍可承载优先级语义。
    val doneColor = colors.ink
    val borderColor = if (checked) doneColor else ring ?: colors.titanium.copy(alpha = 0.4f)
    val fillColor = if (checked) doneColor else Color.Transparent
    val animatedFill by animateColorAsState(
        targetValue = fillColor,
        animationSpec = tween(durationMillis = 120),
        label = "orbitCheckboxFill",
    )
    val animatedBorder by animateColorAsState(
        targetValue = borderColor,
        animationSpec = tween(durationMillis = 120),
        label = "orbitCheckboxBorder",
    )
    val targetW = if (compact) 44.dp else if (size < 48.dp) 48.dp else size
    val targetH = if (compact) size else if (size < 48.dp) 48.dp else size
    val shape = RoundedCornerShape(4.dp)
    Box(
        modifier = modifier
            .size(width = targetW, height = targetH)
            .toggleable(
                value = checked,
                enabled = enabled,
                role = Role.Checkbox,
                onValueChange = { onClick() },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(size)
                .clip(shape)
                .background(animatedFill)
                .border(2.dp, animatedBorder, shape),
            contentAlignment = Alignment.Center,
        ) {
            AnimatedVisibility(
                visible = checked,
                enter = scaleIn(animationSpec = tween(durationMillis = 120)) + fadeIn(animationSpec = tween(durationMillis = 90)),
                exit = scaleOut(animationSpec = tween(durationMillis = 90)) + fadeOut(animationSpec = tween(durationMillis = 90)),
            ) {
                OrbitIcon(
                    name = OrbitIconName.check,
                    tint = colors.onInkGlass,
                    size = size * 0.6f,
                    strokeWidth = 3f,
                )
            }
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
            ButtonDefaults.buttonColorsPrimary(color = colors.inkGlass, contentColor = colors.onInkGlass)
        },
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
    ) {
        Text(text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
fun OrbitSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    // SaltUI 开关（Miuix 主体 + SaltUI 择优融合）：未选中圆环在选中时形变为竖条，
    // 拖动/回弹由库内 folme 弹簧驱动；只包 SaltUI 子树，避免 SaltTheme 覆盖 Miuix 字色/字阶。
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
    danger: Boolean = false,
) {
    val colors = OrbitTheme.colors
    Button(
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
        minHeight = OrbitDimens.touchTarget,
        cornerRadius = OrbitShapes.radiusMedium.dp,
        colors = ButtonDefaults.buttonColors(
            color = colors.tile,
            contentColor = if (danger) colors.destructive else colors.ink,
        ),
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
    ) {
        Text(text, fontSize = 17.sp, fontWeight = FontWeight.Medium)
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
    // 文字按钮同源 Miuix Button（透明底）：Flutter OrbitButton.text 仍是
    // MiuixButton，48 最小高 / 14 圆角 / 17sp，与主/次按钮同几何。
    Button(
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
        minHeight = OrbitDimens.touchTarget,
        cornerRadius = OrbitShapes.radiusMedium.dp,
        colors = ButtonDefaults.buttonColors(color = Color.Transparent, contentColor = contentColor),
        insideMargin = PaddingValues(horizontal = OrbitDimens.space16, vertical = OrbitDimens.space12),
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
) {
    val colors = OrbitTheme.colors
    Column(
        modifier = modifier.fillMaxWidth().padding(vertical = 48.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // 对齐 Flutter EmptyState：56dp 图标（iconText 50%）、12 间距、14sp 居中
        // 文案、可选 16 间距浅灰实心按钮。
        OrbitIcon(icon, colors.titanium2.copy(alpha = 0.5f), size = 56.dp, strokeWidth = 1.5f)
        Spacer(Modifier.height(12.dp))
        Text(
            title,
            color = colors.ink,
            fontSize = OrbitType.cardTitle,
            fontWeight = FontWeight.SemiBold,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
        if (hint != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                hint,
                color = colors.titanium,
                fontSize = OrbitType.caption,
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
    // 内部换 Miuix TextField：焦点边框/标签动画/IME 内边距/清除钮全部走库内实现。
    TextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth().then(
            if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier,
        ),
        insideMargin = DpSize(16.dp, 12.dp),
        colors = TextFieldDefaults.textFieldColors(
            backgroundColor = colors.tile,
            labelColor = colors.titanium,
            borderColor = colors.accent,
        ),
        cornerRadius = OrbitShapes.radiusMedium.dp,
        label = placeholder,
        useLabelAsPlaceholder = true,
        textStyle = TextStyle(color = colors.ink, fontSize = OrbitType.body),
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
    // 规范 grouped list 行：32pt tile 图标井（10pt 圆角，ink 符号 15pt）、
    // 16pt 标题、15pt titanium 尾随值 + 13pt titanium-2 chevron。
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier.size(32.dp).clip(OrbitShapes.xs).background(colors.tile),
            contentAlignment = Alignment.Center,
        ) {
            OrbitIcon(
                icon,
                iconTint ?: if (danger) colors.destructive else colors.ink,
                size = 18.dp,
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                title,
                color = if (danger) colors.destructive else colors.ink,
                fontSize = OrbitType.body,
            )
            if (subtitle != null) {
                Text(subtitle, color = colors.titanium, fontSize = OrbitType.caption)
            }
        }
        if (trailing != null) {
            Text(trailing, color = colors.titanium, fontSize = 15.sp, maxLines = 1)
        }
        Spacer(Modifier.width(6.dp))
        OrbitIcon(OrbitIconName.chevronRight, colors.titanium2, size = 14.dp)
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
        OrbitIcon(icon, colors.titanium2, size = 18.dp)
        Spacer(Modifier.width(10.dp))
        Text(label, color = colors.titanium, fontSize = OrbitType.body, modifier = Modifier.width(72.dp))
        Text(
            value ?: "未设置",
            color = valueColor ?: if (value == null) colors.titanium2 else colors.ink,
            fontSize = OrbitType.body,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (onClick != null) {
            OrbitIcon(trailingIcon, colors.titanium2, size = 14.dp)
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
    /** null = 无标题行（快速添加面板等与 Flutter 同款的纯内容弹层）。 */
    title: String? = null,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    contentPadding: DpSize = DpSize(OrbitDimens.space20, OrbitDimens.space16),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    OverlayBottomSheet(
        show = true,
        modifier = modifier,
        backgroundColor = colors.surfaceElevated,
        cornerRadius = OrbitShapes.radiusXl.dp,
        onDismissRequest = onDismiss,
        outsideMargin = DpSize(OrbitDimens.space16, 0.dp),
        insideMargin = contentPadding,
        dragHandleColor = colors.titanium2,
    ) {
        if (title != null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(title, color = colors.ink, fontSize = OrbitType.sectionHead, fontWeight = FontWeight.SemiBold)
                    if (subtitle != null) {
                        Text(subtitle, color = colors.titanium, fontSize = OrbitType.caption)
                    }
                }
                OrbitIconButton(OrbitIconName.x, "关闭", onClick = onDismiss, size = 18.dp)
            }
            Spacer(Modifier.height(8.dp))
        }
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
    /** 确认钮冷静期秒数（>0 时按钮倒计时「确认（3s）」并禁用，对齐 Flutter holdSeconds）。 */
    holdSeconds: Int = 0,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    val colors = OrbitTheme.colors
    var remaining by remember(title, holdSeconds) { mutableStateOf(holdSeconds.coerceAtLeast(0)) }
    LaunchedEffect(title, holdSeconds) {
        while (remaining > 0) {
            delay(1000)
            remaining -= 1
        }
    }
    OrbitSheet(title = title, onDismiss = onDismiss) {
        Text(message, color = colors.titanium, fontSize = OrbitType.body, lineHeight = 22.sp)
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (cancelLabel != null) {
                OrbitTonalButton(cancelLabel, onClick = onDismiss, modifier = Modifier.weight(1f))
            }
            OrbitPrimaryButton(
                if (remaining > 0) "$confirmLabel（${remaining}s）" else confirmLabel,
                // 先收确认层再跑回调：回调里再 `dismiss()` 会弹掉下层弹层（如编辑
                // 抽屉内确认删除 → 确认层与抽屉一起关闭），层栈语义下顺序敏感。
                onClick = { onDismiss(); onConfirm() },
                modifier = Modifier.weight(1f),
                enabled = remaining <= 0,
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
                    color = if (selected) colors.ink else colors.bodyText,
                    fontSize = OrbitType.body,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    modifier = Modifier.weight(1f),
                )
                if (selected) {
                    OrbitIcon(OrbitIconName.check, colors.ink, size = 18.dp)
                }
            }
        }
    }
}

@Composable
fun OrbitStatTile(label: String, value: String, modifier: Modifier = Modifier) {
    val colors = OrbitTheme.colors
    // 规范：卡内嵌 tile（同心 12pt 圆角、tile 底）+ 28pt semibold ink 数字。
    Column(
        modifier = modifier
            .clip(OrbitShapes.small)
            .background(colors.tile)
            .padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        Text(label, color = colors.titanium, fontSize = OrbitType.caption)
        Spacer(Modifier.height(4.dp))
        Text(value, color = colors.ink, fontSize = OrbitType.feedNumber, fontWeight = FontWeight.SemiBold)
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
    val colors = OrbitTheme.colors
    if (subtitle == null && trailing == null) {
        Text(
            text,
            color = colors.ink,
            fontSize = OrbitType.sectionHead,
            fontWeight = FontWeight.SemiBold,
            modifier = modifier.padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = 8.dp),
        )
        return
    }
    Row(
        modifier = modifier.fillMaxWidth().padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text,
                color = colors.ink,
                fontSize = OrbitType.sectionHead,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (subtitle != null) {
                Spacer(Modifier.width(8.dp))
                Text(
                    subtitle,
                    color = colors.titanium,
                    fontSize = OrbitType.caption,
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
    Box(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
        OrbitCardBox(padding = PaddingValues(0.dp)) {
            Column(content = content)
        }
    }
}

@Composable
fun OrbitSettingsDivider() {
    OrbitDivider(Modifier.padding(start = 56.dp))
}

@Composable
fun OrbitSettingsDesc(text: String, faint: Boolean = false) {
    val colors = OrbitTheme.colors
    Text(
        text,
        color = colors.titanium.copy(alpha = if (faint) 0.7f else 1f),
        fontSize = OrbitType.caption,
        modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 4.dp),
    )
}

@Composable
fun OrbitSettingsNote(text: String, faint: Boolean = false) {
    val colors = OrbitTheme.colors
    Text(
        text,
        color = colors.titanium.copy(alpha = if (faint) 0.7f else 1f),
        fontSize = OrbitType.caption,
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
    val clickableModifier = if (onClick != null && enabled) Modifier.clickable(onClick = onClick) else Modifier
    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(clickableModifier)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Box(
                modifier = Modifier.size(32.dp).clip(OrbitShapes.xs).background(colors.tile),
                contentAlignment = Alignment.Center,
            ) {
                OrbitIcon(icon, iconTint ?: colors.ink, size = 18.dp)
            }
            Spacer(Modifier.width(12.dp))
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                title,
                color = titleColor ?: if (enabled) colors.ink else colors.deactivatedText,
                fontSize = 16.sp,
            )
            if (summary != null) {
                Spacer(Modifier.height(2.dp))
                Text(summary, color = colors.titanium, fontSize = OrbitType.caption)
            }
        }
        if (value != null) {
            Spacer(Modifier.width(8.dp))
            Text(value, color = colors.titanium, fontSize = OrbitType.body, maxLines = 1)
        }
        if (trailing != null) {
            Spacer(Modifier.width(8.dp))
            trailing()
        }
        if (showChevron) {
            Spacer(Modifier.width(4.dp))
            OrbitIcon(OrbitIconName.chevronRight, colors.titanium2, size = 14.dp)
        }
    }
}

@Composable
fun OrbitSettingsSwitchRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    summary: String? = null,
    enabled: Boolean = true,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            // 对齐 Flutter OrbitSettingsSwitchRow：整行可点切换，不只开关本体。
            .then(
                if (enabled) {
                    Modifier.clickable(role = Role.Switch) { onCheckedChange(!checked) }
                } else {
                    Modifier
                },
            )
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                title,
                color = if (enabled) colors.ink else colors.deactivatedText,
                fontSize = 16.sp,
            )
            if (summary != null) {
                Spacer(Modifier.height(2.dp))
                Text(summary, color = colors.titanium, fontSize = OrbitType.caption)
            }
        }
        Spacer(Modifier.width(12.dp))
        OrbitSwitch(
            checked = checked,
            onCheckedChange = if (enabled) onCheckedChange else { _ -> },
        )
    }
}

/**
 * 下拉偏好行（对齐 Flutter `OrbitDropdownPreference`）：行内常驻当前值 + 上下双箭头，
 * 点击由调用方弹出选择弹层（Miuix `OverlayBottomSheet`）。设置/配置页档位选择统一用它。
 */
@Composable
fun OrbitDropdownPreferenceRow(
    title: String,
    value: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    summary: String? = null,
    enabled: Boolean = true,
    horizontalPadding: Dp = 16.dp,
) {
    val colors = OrbitTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .then(if (enabled) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = horizontalPadding, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                title,
                color = if (enabled) colors.ink else colors.deactivatedText,
                fontSize = 16.sp,
            )
            if (summary != null) {
                Spacer(Modifier.height(2.dp))
                Text(summary, color = colors.titanium, fontSize = OrbitType.caption)
            }
        }
        if (value != null) {
            Spacer(Modifier.width(8.dp))
            Text(value, color = colors.titanium, fontSize = OrbitType.body, maxLines = 1)
        }
        Spacer(Modifier.width(4.dp))
        OrbitIcon(
            OrbitIconName.arrowUpDown,
            if (enabled) colors.titanium2 else colors.deactivatedText,
            size = 18.dp,
        )
    }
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
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(CircleShape)
                            .clickable { onSelected(hex) },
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
    Box(modifier = modifier.fillMaxSize()) {
        Box(modifier = Modifier.fillMaxSize().layerBackdrop(source)) { content() }
        overlay()
        CompositionLocalProvider(LocalOrbitGlassSource provides source) {
            Box(modifier = Modifier.fillMaxWidth().align(Alignment.TopCenter)) { header() }
        }
    }
}
