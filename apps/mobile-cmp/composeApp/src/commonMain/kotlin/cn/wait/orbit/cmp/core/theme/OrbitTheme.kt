package cn.wait.orbit.cmp.core.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.unit.dp
import top.yukonga.miuix.kmp.theme.ColorSchemeMode
import top.yukonga.miuix.kmp.theme.Colors as MiuixColors
import top.yukonga.miuix.kmp.theme.MiuixTheme as MiuixThemeHost
import top.yukonga.miuix.kmp.theme.ThemeController
import top.yukonga.miuix.kmp.theme.ThemePaletteStyle
import top.yukonga.miuix.kmp.theme.darkColorScheme
import top.yukonga.miuix.kmp.theme.lightColorScheme

/**
 * Orbit 设计 token —— 由 Miuix 主题色板（Material 3 动态色体系）派生。
 *
 * 全部语义色都取当前 Miuix `Colors` 角色：强调色 = primary，卡面 = surfaceContainer，
 * 背景 = background，描边 = outline，危险色 = error。切换主题模式或强调色种子时整棵
 * 界面随 Miuix 调色板联动，页面只读 [OrbitTheme.colors]，不写裸色值/裸间距。
 */

// ── 双强调色与状态色 ──
val OrbitTodoAccent = Color(0xFF3B82F6)

/** 默认强调色（Miuix 亮色默认 primary；与未选种子时的原生色板一致）。 */
val OrbitThemeAccentDefault = Color(0xFF3482FF)
val OrbitOverdueRed = Color(0xFFF44336)
val OrbitStarYellow = Color(0xFFFACC15)
val OrbitMyDayAmber = Color(0xFFF59E0B)
val OrbitDoneGreen = Color(0xFF22C55E)

/** 主题色档位：名称 + 十六进制种子色（用于基于种子生成整套 Material 3 色板）。 */
data class OrbitSeedColor(val label: String, val hex: String)

// 外观页亮/暗主题预览插画色
val OrbitThemePreviewTop = Color(0xFF406EFF)
val OrbitThemePreviewBottom = Color(0xFF55B9FA)
fun orbitPreviewPanelColor(dark: Boolean): Color = if (dark) Color(0x33000000) else Color(0x33FFFFFF)
fun orbitPreviewLineColor(dark: Boolean): Color = if (dark) Color(0x59FFFFFF) else Color(0x99285ABC)

/** 预设主题色档位：默认原生色板 + 18 档种子色。 */
val OrbitSeedColors: List<OrbitSeedColor> = listOf(
    OrbitSeedColor("默认", "#3482FF"),
    OrbitSeedColor("红", "#F44336"),
    OrbitSeedColor("粉", "#E91E63"),
    OrbitSeedColor("紫", "#9C27B0"),
    OrbitSeedColor("靛蓝", "#3F51B5"),
    OrbitSeedColor("蓝", "#2196F3"),
    OrbitSeedColor("浅蓝", "#03A9F4"),
    OrbitSeedColor("青", "#00BCD4"),
    OrbitSeedColor("蓝绿", "#009688"),
    OrbitSeedColor("绿", "#4FAF50"),
    OrbitSeedColor("浅绿", "#8BC3A4"),
    OrbitSeedColor("青柠", "#CDDC39"),
    OrbitSeedColor("黄", "#FFEB3B"),
    OrbitSeedColor("琥珀", "#FFC107"),
    OrbitSeedColor("橙", "#FF9800"),
    OrbitSeedColor("深橙", "#FF5722"),
    OrbitSeedColor("棕", "#795548"),
    OrbitSeedColor("蓝灰", "#607D8F"),
    OrbitSeedColor("樱粉", "#FF9CA8"),
)

/** 语义色集合：亮/暗两套均由当前 Miuix 主题色板派生。 */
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
    /** 月历周末/休息日识别蓝。 */
    val calendarWeekend: Color,
    /** 月历调休上班日徽标橙。 */
    val calendarWorkdayBadge: Color,
    /** 悬浮玻璃底栏选中态胶囊：亮 6% 黑 / 暗 12% 白。 */
    val navIndicator: Color,
    /** 强调色/危险色实心块上的前景色（取主题 onPrimary）。 */
    val onAccentColor: Color = Color.White,
) {
    /** 强调色/危险色实心块上的前景色（白字语义，集中 token 化）。 */
    val onAccent: Color get() = onAccentColor

    /** 弹层底色（与 surfaceElevated 同色，靠阴影分离）。 */
    val popup: Color get() = surfaceElevated

    /** 升起表面（卡片悬浮/强调态）：4% 强调色叠在 surface 上。 */
    val elevated: Color get() = accent.copy(alpha = 0.04f).compositeOver(surface)

    /** 按下态表面：4.5% 黑叠在 surface 上。 */
    val pressed: Color get() = Color.Black.copy(alpha = 0.045f).compositeOver(surface)
}

/** 由 Miuix 色板派生 Orbit 语义色；纯黑模式（仅暗色生效）与高对比度增强文字/描边对比。 */
fun orbitColorsFrom(
    scheme: MiuixColors,
    dark: Boolean,
    oledBlack: Boolean = false,
    highContrast: Boolean = false,
): OrbitColors {
    val pureBlack = dark && oledBlack
    return OrbitColors(
        background = if (pureBlack) Color.Black else scheme.surface,
        surface = if (pureBlack) Color(0xFF0B0B0B) else scheme.surfaceContainer,
        surfaceSecondary = if (pureBlack) Color(0xFF171717) else scheme.surfaceContainerHighest,
        surfaceElevated = if (pureBlack) Color(0xFF1D1D1D) else scheme.surfaceContainerHigh,
        outline = if (highContrast) scheme.onSurface.copy(alpha = 0.46f) else scheme.outline,
        accent = scheme.primary,
        titleText = scheme.onSurface,
        bodyText = scheme.onBackground,
        secondaryText = if (highContrast) scheme.onSurface.copy(alpha = 0.88f) else scheme.onSurfaceVariantSummary,
        iconText = if (highContrast) scheme.onSurface else scheme.onSurfaceVariantActions,
        deactivatedText = if (highContrast) scheme.onSurface.copy(alpha = 0.68f) else scheme.disabledOnSurface,
        divider = if (highContrast) scheme.onSurface.copy(alpha = 0.28f) else scheme.dividerLine,
        dismissibleBackground = if (pureBlack) Color(0xFF171717) else scheme.surfaceContainerHighest,
        success = OrbitDoneGreen,
        warning = OrbitMyDayAmber,
        destructive = scheme.error,
        calendarWeekend = Color(0xFF4C7DF0),
        calendarWorkdayBadge = Color(0xFFF97316),
        navIndicator = if (dark) Color(0x1FFFFFFF) else Color(0x0F000000),
        onAccentColor = scheme.onPrimary,
    )
}

val OrbitLightColors = orbitColorsFrom(lightColorScheme(), dark = false)
val OrbitDarkColors = orbitColorsFrom(darkColorScheme(), dark = true)

val LocalOrbitColors = staticCompositionLocalOf { OrbitLightColors }
val LocalOrbitDark = staticCompositionLocalOf { false }

object OrbitTheme {
    val colors: OrbitColors
        @Composable @ReadOnlyComposable
        get() = LocalOrbitColors.current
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
    // 悬浮底栏几何（OS4 玻璃导航栏）：高 54、左右 16、手势区自动避让。
    val bottomNavHeight = 54.dp
    val bottomNavSideGap = 16.dp
    val bottomNavTopGap = 8.dp
    val bottomNavBottomGap = 12.dp
    val bottomNavMaxWidth = 520.dp
    // 宽屏工作区（第三十九轮）：窗口分级 / 主从分栏几何。
    val windowMediumMinWidth = 840.dp
    val windowExpandedMinWidth = 1200.dp
    val wideMasterMinWidth = 420.dp
    val wideDetailMinWidth = 360.dp
    val wideDetailPreferredWidth = 420.dp
    val wideDetailMaxWidth = 480.dp
    val widePaneDividerWidth = 1.dp
    val widePaneShadow = 8.dp
    val taskCheckboxSize = 22.dp
    val subtaskCheckboxSize = 22.dp
    val colorDotSize = 12.dp
    val iconSizeSm = 18.dp
    val iconSizeMd = 22.dp
    val iconSizeLg = 24.dp
    val iconSizeXl = 28.dp
}

/** 圆角刻度（半径 6/10/14/20/28）。 */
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
 * 应用级主题：Miuix ThemeController 驱动整套 Material 3 调色板。
 *
 * - 默认强调色：直接走 Miuix 原生 lightColorScheme / darkColorScheme（与系统原生 Miuix 色板一致）；
 * - 选择主题色种子：以种子生成 Monet 色板（TonalSpot 调色风格），整屏表面/描边/文字
 *   全部随主题色联动；
 * - [LocalOrbitColors] 从当前 Miuix 色板派生，页面既有 `OrbitTheme.colors.*` 自动跟随。
 */
@Composable
fun OrbitTheme(
    darkTheme: Boolean,
    accent: Color = OrbitThemeAccentDefault,
    oledBlack: Boolean = false,
    highContrast: Boolean = false,
    content: @Composable () -> Unit,
) {
    val nativeDefault = accent == OrbitThemeAccentDefault
    val controller = remember(darkTheme, accent, nativeDefault) {
        ThemeController(
            colorSchemeMode = when {
                nativeDefault && darkTheme -> ColorSchemeMode.Dark
                nativeDefault -> ColorSchemeMode.Light
                darkTheme -> ColorSchemeMode.MonetDark
                else -> ColorSchemeMode.MonetLight
            },
            keyColor = if (nativeDefault) null else accent,
            paletteStyle = ThemePaletteStyle.TonalSpot,
        )
    }
    MiuixThemeHost(controller = controller) {
        val scheme = MiuixThemeHost.colorScheme
        val colors = remember(
            scheme.surface,
            scheme.surfaceContainer,
            scheme.surfaceContainerHighest,
            scheme.surfaceContainerHigh,
            scheme.outline,
            scheme.primary,
            scheme.onSurface,
            scheme.onBackground,
            scheme.onSurfaceVariantSummary,
            scheme.onSurfaceVariantActions,
            scheme.disabledOnSurface,
            scheme.dividerLine,
            scheme.error,
            scheme.onPrimary,
            darkTheme,
            oledBlack,
            highContrast,
        ) {
            orbitColorsFrom(scheme, darkTheme, oledBlack = oledBlack, highContrast = highContrast)
        }
        CompositionLocalProvider(LocalOrbitColors provides colors, LocalOrbitDark provides darkTheme) {
            content()
        }
    }
}
