package cn.wait.orbit.cmp.core.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.moriafly.salt.ui.SaltColors
import com.moriafly.salt.ui.SaltConfigs
import com.moriafly.salt.ui.SaltDimens
import com.moriafly.salt.ui.SaltDynamicColors
import com.moriafly.salt.ui.SaltShapes
import com.moriafly.salt.ui.SaltTextStyles
import com.moriafly.salt.ui.SaltTheme
import top.yukonga.miuix.kmp.theme.MiuixTheme
import top.yukonga.miuix.kmp.theme.darkColorScheme
import top.yukonga.miuix.kmp.theme.lightColorScheme

/**
 * Orbit 设计 token —— 与 Flutter 端 `core/theme` 单一来源逐值对齐。
 *
 * 移植口径：Flutter 的 AppColorSet / AppDimens / AppShapes / OrbitAccents
 * 全部原值平移；页面只读本文件的 token，不写裸色值/裸间距。
 */

// ── 双强调色与状态色（Flutter OrbitAccents）──
val OrbitTodoAccent = Color(0xFF3B82F6)
val OrbitThemeAccentDefault = Color(0xFF4E8CFF)
val OrbitOverdueRed = Color(0xFFF44336)
val OrbitStarYellow = Color(0xFFFACC15)
val OrbitMyDayAmber = Color(0xFFF59E0B)
val OrbitDoneGreen = Color(0xFF22C55E)

/** 亮/暗两套分层表面 + 三级文字（Flutter AppColorSet）。 */
data class OrbitColors(
    val background: Color,
    val surface: Color,
    val surfaceSecondary: Color,
    val surfaceElevated: Color,
    val outline: Color,
    val accent: Color,
    val titleText: Color,
    val bodyText: Color,
    val secondaryText: Color,
    val iconText: Color,
    val deactivatedText: Color,
    val divider: Color,
    val dismissibleBackground: Color,
    val success: Color,
    val warning: Color,
    val destructive: Color,
    /** 月历周末/休息日识别蓝（Flutter ChineseCalendarColors.weekend）。 */
    val calendarWeekend: Color,
    /** 月历调休上班日徽标橙（Flutter ChineseCalendarColors.workdayBadge）。 */
    val calendarWorkdayBadge: Color,
    /** 悬浮玻璃底栏选中态胶囊：亮 6% 黑 / 暗 12% 白（对齐 Flutter MiuixGlassNavigationBar）。 */
    val navIndicator: Color,
) {
    /** 强调色/危险色实心块上的前景色（白字语义，集中 token 化）。 */
    val onAccent: Color get() = Color.White

    /** 弹层底色（v2：与 surfaceElevated 同色，靠阴影分离）。 */
    val popup: Color get() = surfaceElevated

    /** 升起表面（卡片悬浮/强调态）：4% 强调色叠在 surface 上。 */
    val elevated: Color get() = accent.copy(alpha = 0.04f).compositeOver(surface)

    /** 按下态表面：4.5% 黑叠在 surface 上。 */
    val pressed: Color get() = Color.Black.copy(alpha = 0.045f).compositeOver(surface)
}

val OrbitLightColors = OrbitColors(
    background = Color(0xFFF5F6F8),
    surface = Color(0xFFFFFFFF),
    surfaceSecondary = Color(0xFFF2F4F7),
    surfaceElevated = Color(0xFFFFFFFF),
    outline = Color(0xFFE4E8EF),
    accent = Color(0xFF4E8CFF),
    titleText = Color(0xFF171A21),
    bodyText = Color(0xFF303642),
    secondaryText = Color(0xFF5F6875),
    iconText = Color(0xFF8A93A1),
    deactivatedText = Color(0xFFA8B0BC),
    divider = Color(0xFFECEEF3),
    dismissibleBackground = Color(0xFF3A4556),
    success = Color(0xFF16A34A),
    warning = Color(0xFFF59E0B),
    destructive = Color(0xFFE11D48),
    calendarWeekend = Color(0xFF4C7DF0),
    calendarWorkdayBadge = Color(0xFFF97316),
    navIndicator = Color(0x0F000000),
)

val OrbitDarkColors = OrbitColors(
    background = Color(0xFF0F1115),
    surface = Color(0xFF181B21),
    surfaceSecondary = Color(0xFF21252C),
    surfaceElevated = Color(0xFF22262E),
    outline = Color(0xFF2E343D),
    accent = Color(0xFF6E9BFF),
    titleText = Color(0xFFEDEFF3),
    bodyText = Color(0xFFC7CDD8),
    secondaryText = Color(0xFF98A1B0),
    iconText = Color(0xFF6F7889),
    deactivatedText = Color(0xFF545C6B),
    divider = Color(0xFF262B33),
    dismissibleBackground = Color(0xFF1A1D24),
    success = Color(0xFF22C55E),
    warning = Color(0xFFF59E0B),
    destructive = Color(0xFFF43F5E),
    calendarWeekend = Color(0xFF4C7DF0),
    calendarWorkdayBadge = Color(0xFFF97316),
    navIndicator = Color(0x1FFFFFFF),
)

val LocalOrbitColors = staticCompositionLocalOf { OrbitLightColors }
val LocalOrbitDark = staticCompositionLocalOf { false }

object OrbitTheme {
    val colors: OrbitColors
        @Composable @ReadOnlyComposable
        get() = LocalOrbitColors.current
}

/**
 * SaltUI 主题桥：把 Orbit token 映射成 SaltUI 色板。
 *
 * 只包 SaltUI 组件子树（如 `OrbitSwitch` 的 Switcher、其它 SaltUI 原语）。
 * SaltTheme 会覆盖 LocalContentColor 与 LocalTextStyle，若在根层包会改动
 * Miuix 组件的默认字色字号，因此不进入 OrbitTheme 根。色板/字阶按引用缓存，
 * 避免同一屏多个开关触发 SaltUI 子树重复重组。
 */
@Composable
fun OrbitSaltTheme(content: @Composable () -> Unit) {
    val colors = LocalOrbitColors.current
    val dark = LocalOrbitDark.current
    val saltColors = remember(colors) {
        SaltColors(
            highlight = colors.accent,
            text = colors.titleText,
            subText = colors.secondaryText,
            background = colors.background,
            subBackground = colors.surface,
            popup = colors.surfaceElevated,
            stroke = colors.outline,
            onHighlight = colors.onAccent,
            success = colors.success,
            warning = colors.warning,
            error = colors.destructive,
        )
    }
    val configs = remember(dark) { SaltConfigs.default(isDarkTheme = dark) }
    val dynamicColors = remember(saltColors) { SaltDynamicColors(light = saltColors, dark = saltColors) }
    // 字阶对齐 Flutter Typography：行标题 16/500、副说明 12、正文 14/21、页面标题 20/600。
    val textStyles = remember {
        SaltTextStyles(
            main = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.Medium),
            sub = TextStyle(fontSize = 12.sp),
            paragraph = TextStyle(fontSize = 14.sp, lineHeight = 21.sp),
            largeTitle = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.SemiBold),
        )
    }
    val dimens = remember {
        SaltDimens(
            item = OrbitDimens.listItemHeight,
            itemIcon = OrbitDimens.iconSizeMd,
            corner = OrbitShapes.radiusMedium.dp,
            dialogCorner = OrbitShapes.radiusXl.dp,
            padding = OrbitDimens.space16,
            subPadding = OrbitDimens.space8,
        )
    }
    val shapes = remember {
        // 对齐 Flutter AppShapes：10 / 14 / 20（SaltUI RoundedColumn 走 medium = 14）。
        SaltShapes(
            small = OrbitShapes.small,
            medium = OrbitShapes.medium,
            large = OrbitShapes.large,
        )
    }
    SaltTheme(
        configs = configs,
        dynamicColors = dynamicColors,
        textStyles = textStyles,
        dimens = dimens,
        shapes = shapes,
        content = content,
    )
}

/** Flutter AppDimens 全量平移。 */
object OrbitDimens {
    val space2 = 2.dp
    val space4 = 4.dp
    val space6 = 6.dp
    val space8 = 8.dp
    val space12 = 12.dp
    val space16 = 16.dp
    val space20 = 20.dp
    val space24 = 24.dp
    val space28 = 28.dp
    val space32 = 32.dp

    val pageInline = 16.dp
    val cardPadding = 16.dp
    val cardGap = 12.dp
    val sectionGap = 24.dp
    val rowInline = 14.dp
    val rowVertical = 12.dp
    val gestureInsetFallback = 48.dp

    val touchTarget = 48.dp
    val listItemHeight = 56.dp
    val titleBarHeight = 56.dp
    val fabSize = 56.dp
    val splashLogoSize = 96.dp
    // 悬浮底栏几何（与 Flutter OrbitBottomNav 常量逐值对齐）：54 高、左右 12、
    // 上 8、下 12 + 系统手势区、宽屏 520 封顶居中。
    val bottomNavHeight = 54.dp
    val bottomNavSideGap = 12.dp
    val bottomNavTopGap = 8.dp
    val bottomNavBottomGap = 12.dp
    val bottomNavMaxWidth = 520.dp
    val taskCheckboxSize = 22.dp
    val subtaskCheckboxSize = 22.dp
    val colorDotSize = 12.dp
    val iconSizeSm = 18.dp
    val iconSizeMd = 22.dp
    val iconSizeLg = 24.dp
    val iconSizeXl = 28.dp
}

/** Flutter AppShapes 全量平移（半径 6/10/14/20/28）。 */
object OrbitShapes {
    const val radiusXs = 6f
    const val radiusSmall = 10f
    const val radiusMedium = 14f
    const val radiusLarge = 20f
    const val radiusXl = 28f

    val xs = RoundedCornerShape(radiusXs.dp)
    val small = RoundedCornerShape(radiusSmall.dp)
    val medium = RoundedCornerShape(radiusMedium.dp)
    val large = RoundedCornerShape(radiusLarge.dp)
    val xl = RoundedCornerShape(radiusXl.dp)
    val bottomNav = RoundedCornerShape(27.dp)
    val full = RoundedCornerShape(9999.dp)
}

/**
 * 由 Orbit token 派生 Miuix 54 角色色板（移植 Flutter `buildMiuixColors`）。
 *
 * 关键点：`primary` 恒取全局强调色（Switch/选中态/主按钮），`secondary`
 * 取次要表面而非模块蓝（避免按钮全部发蓝）；遮罩亮 45% / 暗 60% 黑。
 */
fun orbitMiuixColors(dark: Boolean, accent: Color) = run {
    val c = if (dark) OrbitDarkColors else OrbitLightColors
    fun tint(base: Color, alpha: Float): Color =
        base.copy(alpha = alpha).compositeOver(c.surface)

    val primaryContainer = tint(accent, if (dark) 0.20f else 0.12f)
    val errorContainer = tint(c.destructive, if (dark) 0.22f else 0.12f)

    if (dark) {
        darkColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryVariant = primaryContainer,
            onPrimaryVariant = tint(accent, 0.85f),
            error = c.destructive,
            onError = Color.White,
            errorContainer = errorContainer,
            onErrorContainer = c.destructive,
            disabledPrimary = c.deactivatedText,
            disabledOnPrimary = c.surface,
            disabledPrimaryButton = c.divider,
            disabledOnPrimaryButton = c.deactivatedText,
            disabledPrimarySlider = c.deactivatedText,
            primaryContainer = primaryContainer,
            onPrimaryContainer = c.titleText,
            secondary = c.surfaceSecondary,
            onSecondary = c.bodyText,
            secondaryVariant = c.surfaceSecondary,
            onSecondaryVariant = c.secondaryText,
            disabledSecondary = c.surfaceSecondary,
            disabledOnSecondary = c.deactivatedText,
            disabledSecondaryVariant = c.surfaceSecondary,
            disabledOnSecondaryVariant = c.deactivatedText,
            secondaryContainer = c.surfaceSecondary,
            onSecondaryContainer = c.bodyText,
            secondaryContainerVariant = c.surfaceSecondary,
            onSecondaryContainerVariant = c.secondaryText,
            tertiaryContainer = c.surfaceSecondary,
            onTertiaryContainer = c.bodyText,
            tertiaryContainerVariant = c.surfaceSecondary,
            background = c.background,
            onBackground = c.titleText,
            onBackgroundVariant = c.secondaryText,
            surface = c.surface,
            onSurface = c.titleText,
            surfaceVariant = c.surfaceSecondary,
            onSurfaceSecondary = c.secondaryText,
            onSurfaceVariantSummary = c.secondaryText,
            onSurfaceVariantActions = c.iconText,
            disabledOnSurface = c.deactivatedText,
            surfaceContainer = c.surface,
            onSurfaceContainer = c.titleText,
            onSurfaceContainerVariant = c.secondaryText,
            surfaceContainerHigh = c.surfaceElevated,
            onSurfaceContainerHigh = c.titleText,
            surfaceContainerHighest = c.surfaceSecondary,
            onSurfaceContainerHighest = c.bodyText,
            outline = c.outline,
            dividerLine = c.divider,
            windowDimming = Color.Black.copy(alpha = 0.60f),
            sliderKeyPoint = c.outline,
            sliderKeyPointForeground = c.secondaryText,
            sliderBackground = c.surfaceSecondary,
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryVariant = primaryContainer,
            onPrimaryVariant = tint(accent, 0.85f),
            error = c.destructive,
            onError = Color.White,
            errorContainer = errorContainer,
            onErrorContainer = c.destructive,
            disabledPrimary = c.deactivatedText,
            disabledOnPrimary = c.surface,
            disabledPrimaryButton = c.divider,
            disabledOnPrimaryButton = c.deactivatedText,
            disabledPrimarySlider = c.deactivatedText,
            primaryContainer = primaryContainer,
            onPrimaryContainer = tint(accent, 0.85f),
            secondary = c.surfaceSecondary,
            onSecondary = c.bodyText,
            secondaryVariant = c.surfaceSecondary,
            onSecondaryVariant = c.secondaryText,
            disabledSecondary = c.surfaceSecondary,
            disabledOnSecondary = c.deactivatedText,
            disabledSecondaryVariant = c.surfaceSecondary,
            disabledOnSecondaryVariant = c.deactivatedText,
            secondaryContainer = c.surfaceSecondary,
            onSecondaryContainer = c.bodyText,
            secondaryContainerVariant = c.surfaceSecondary,
            onSecondaryContainerVariant = c.secondaryText,
            tertiaryContainer = c.surfaceSecondary,
            onTertiaryContainer = c.bodyText,
            tertiaryContainerVariant = c.surfaceSecondary,
            background = c.background,
            onBackground = c.titleText,
            onBackgroundVariant = c.secondaryText,
            surface = c.surface,
            onSurface = c.titleText,
            surfaceVariant = c.surfaceSecondary,
            onSurfaceSecondary = c.secondaryText,
            onSurfaceVariantSummary = c.secondaryText,
            onSurfaceVariantActions = c.iconText,
            disabledOnSurface = c.deactivatedText,
            surfaceContainer = c.surface,
            onSurfaceContainer = c.titleText,
            onSurfaceContainerVariant = c.secondaryText,
            surfaceContainerHigh = c.surfaceElevated,
            onSurfaceContainerHigh = c.titleText,
            surfaceContainerHighest = c.surfaceSecondary,
            onSurfaceContainerHighest = c.bodyText,
            outline = c.outline,
            dividerLine = c.divider,
            windowDimming = Color.Black.copy(alpha = 0.45f),
            sliderKeyPoint = c.outline,
            sliderKeyPointForeground = c.secondaryText,
            sliderBackground = c.surfaceSecondary,
        )
    }
}

/** 应用级主题：Orbit token 局部量 + Miuix 组件主题（同一份来源）。 */
@Composable
fun OrbitTheme(
    darkTheme: Boolean,
    accent: Color = OrbitThemeAccentDefault,
    content: @Composable () -> Unit,
) {
    val colors = (if (darkTheme) OrbitDarkColors else OrbitLightColors).let {
        if (accent == OrbitThemeAccentDefault) it else it.copy(accent = accent)
    }
    CompositionLocalProvider(LocalOrbitColors provides colors, LocalOrbitDark provides darkTheme) {
        MiuixTheme(colors = orbitMiuixColors(darkTheme, accent)) {
            content()
        }
    }
}
