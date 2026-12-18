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

// ── Apple-inspired (iOS 26 Liquid Glass) 色彩与形状 token ────────────────────
// 规范：air mesh 底、白色近不透明内容卡、ink/titanium 近单色字阶、jade 仅正向数据、
// ember 仅破坏性/错误；控件默认单色玻璃，主操作 = 墨色玻璃胶囊；无 #0071E3 蓝。
val OrbitTodoAccent = Color(0xFF111114)
val OrbitThemeAccentDefault = Color(0xFF111114)
val OrbitOverdueRed = Color(0xFFD9480F)
val OrbitStarYellow = Color(0xFF63636A)
val OrbitMyDayAmber = Color(0xFF111114)
val OrbitDoneGreen = Color(0xFF1A9E6F)

/** 亮/暗两套分层表面 + 三级文字（Apple-inspired token 体系）。 */
data class OrbitColors(
    /** air 底色（亮 #F3F4F6 / 暗 #0F1013）；页面永不纯白/纯灰。 */
    val background: Color,
    /** 内容面（卡片/分组列表）：亮 90% 白 / 暗近不透明深色。 */
    val surface: Color,
    /** 卡片内嵌 tile（统计块/图标井/输入井）。 */
    val surfaceSecondary: Color,
    /** 浮层/弹层表面（近不透明）。 */
    val surfaceElevated: Color,
    /** hairline 分隔/描边（亮 ink @7% / 暗白 @8%）。 */
    val outline: Color,
    /** ink（亮 #111114 / 暗 #F5F5F7）：标题、数字、主文字、单色控件强调。 */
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
    /** 月历周末/休息日识别色（单色钛灰）。 */
    val calendarWeekend: Color,
    /** 月历调休上班日徽标（钛灰二级）。 */
    val calendarWorkdayBadge: Color,
    /** 悬浮玻璃底栏选中胶囊：亮 ink @92% / 暗 ink @92%（单色选中）。 */
    val navIndicator: Color,
    /** air mesh 控制点：冰蓝 / 暖银 / 淡薄荷（ΔL < 6，仅作背景微光）。 */
    val airIce: Color,
    val airSilver: Color,
    val airMint: Color,
    /** 卡片顶部 rim-light 描边（白 @90%）。 */
    val rim: Color,
    /** ink / 强调色实心块上的前景色。 */
    val onAccent: Color,
) {
    /** 弹层底色（与 surfaceElevated 同色，靠阴影分离）。 */
    val popup: Color get() = surfaceElevated

    /** 升起表面（卡片悬浮/强调态）：3% ink 叠在 surface 上。 */
    val elevated: Color get() = accent.copy(alpha = 0.04f).compositeOver(surface)

    /** 按下态表面：4.5% ink 叠在 surface 上。 */
    val pressed: Color get() = titleText.copy(alpha = 0.045f).compositeOver(surface)

    // ── 规范语义别名（Apple 卡命名 → Orbit 既有字段）──
    val air: Color get() = background
    val tile: Color get() = surfaceSecondary
    val ink: Color get() = titleText
    val titanium: Color get() = secondaryText
    val titanium2: Color get() = iconText
    val hair: Color get() = divider
    val jade: Color get() = success
    val ember: Color get() = destructive
    val jadeWash: Color get() = success.copy(alpha = 0.11f)
    val inkGlass: Color get() = accent
    val onInkGlass: Color get() = onAccent
}

val OrbitLightColors = OrbitColors(
    background = Color(0xFFF3F4F6),
    surface = Color(0xFFFFFFFF),
    surfaceSecondary = Color(0xFFF4F4F6),
    surfaceElevated = Color(0xFFFFFFFF),
    outline = Color(0x12111114),
    accent = Color(0xFF111114),
    titleText = Color(0xFF111114),
    bodyText = Color(0xFF2C2C31),
    secondaryText = Color(0xFF63636A),
    iconText = Color(0xFF9C9CA3),
    deactivatedText = Color(0xB39C9CA3),
    divider = Color(0x12111114),
    dismissibleBackground = Color(0xFF111114),
    success = Color(0xFF1A9E6F),
    warning = Color(0xFFD9480F),
    destructive = Color(0xFFD9480F),
    calendarWeekend = Color(0xFF63636A),
    calendarWorkdayBadge = Color(0xFF9C9CA3),
    navIndicator = Color(0xEB111114),
    airIce = Color(0xFFE4ECF4),
    airSilver = Color(0xFFF1EEEA),
    airMint = Color(0xFFE3F0EA),
    rim = Color(0xE6FFFFFF),
    onAccent = Color(0xFFFFFFFF),
)

val OrbitDarkColors = OrbitColors(
    background = Color(0xFF0F1013),
    surface = Color(0xFF1C1D22),
    surfaceSecondary = Color(0xFF24252B),
    surfaceElevated = Color(0xFF232429),
    outline = Color(0x14FFFFFF),
    accent = Color(0xFFF5F5F7),
    titleText = Color(0xFFF5F5F7),
    bodyText = Color(0xFFD8D8DE),
    secondaryText = Color(0xFFA1A1AA),
    iconText = Color(0xFF6E6E78),
    deactivatedText = Color(0x996E6E78),
    divider = Color(0x14FFFFFF),
    dismissibleBackground = Color(0xFF111114),
    success = Color(0xFF34C48F),
    warning = Color(0xFFFF6B3D),
    destructive = Color(0xFFFF6B3D),
    calendarWeekend = Color(0xFFA1A1AA),
    calendarWorkdayBadge = Color(0xFF6E6E78),
    navIndicator = Color(0xF2F5F5F7),
    airIce = Color(0xFF131A22),
    airSilver = Color(0xFF1A1816),
    airMint = Color(0xFF10201A),
    rim = Color(0x24FFFFFF),
    onAccent = Color(0xFF111114),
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
            stroke = colors.divider,
            onHighlight = colors.onAccent,
            success = colors.success,
            warning = colors.warning,
            error = colors.destructive,
        )
    }
    val configs = remember(dark) { SaltConfigs.default(isDarkTheme = dark) }
    val dynamicColors = remember(saltColors) { SaltDynamicColors(light = saltColors, dark = saltColors) }
    val textStyles = remember {
        SaltTextStyles(
            main = TextStyle(fontSize = 14.sp),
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
        SaltShapes(
            small = OrbitShapes.small,
            medium = OrbitShapes.large,
            large = OrbitShapes.xl,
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

/** 间距与几何（Apple 规范：卡片侧距 16、卡间距 12、分区距 28、卡内边距 14）。 */
object OrbitDimens {
    val space2 = 2.dp
    val space4 = 4.dp
    val space6 = 6.dp
    val space8 = 8.dp
    val space12 = 12.dp
    val space14 = 14.dp
    val space16 = 16.dp
    val space20 = 20.dp
    val space24 = 24.dp
    val space28 = 28.dp
    val space32 = 32.dp

    val pageInline = 16.dp
    val cardPadding = 14.dp
    val cardGap = 12.dp
    val sectionGap = 28.dp
    val rowInline = 14.dp
    val rowVertical = 12.dp
    val gestureInsetFallback = 48.dp

    val touchTarget = 48.dp
    val listItemHeight = 56.dp
    val titleBarHeight = 56.dp
    val fabSize = 56.dp
    // 悬浮底栏几何（几何回归用例已锁：54 高、左右 12、上 8、下 12 + 手势区、宽屏 520 封顶）。
    val bottomNavHeight = 54.dp
    val bottomNavSideGap = 12.dp
    val bottomNavTopGap = 8.dp
    val bottomNavBottomGap = 12.dp
    val bottomNavMaxWidth = 520.dp
    val taskCheckboxSize = 22.dp
    val colorDotSize = 12.dp
    val iconSizeSm = 18.dp
    val iconSizeMd = 22.dp
    val iconSizeLg = 24.dp
    val iconSizeXl = 28.dp
    /** 玻璃圆形按钮（规范 44pt）。 */
    val glassButton = 44.dp
    /** 主操作墨色玻璃胶囊高度（规范 54pt）。 */
    val primaryCapsule = 54.dp
    /** 卡片内嵌 tile 半径（26 − 14 = 12 同心）。 */
    val tileRadius = 12.dp
}

/** Apple 规范字阶（CJK 不低于 12sp，中文不设字距）。 */
object OrbitType {
    val hero = 56.sp
    val largeTitle = 32.sp
    val askHeadline = 34.sp
    val sectionHead = 22.sp
    val feedNumber = 28.sp
    val cardTitle = 17.sp
    val body = 15.sp
    val caption = 13.sp
    val micro = 12.sp
}

/**
 * 同心连续圆角体系（规范：内容卡 26 / 主卡 28 / 内层 tile 12 / 图标井 10 /
 * 胶囊与圆形钮 999）。
 */
object OrbitShapes {
    const val radiusXs = 10f
    const val radiusSmall = 12f
    const val radiusMedium = 999f
    const val radiusLarge = 26f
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
            onPrimary = c.onAccent,
            primaryVariant = primaryContainer,
            onPrimaryVariant = tint(accent, 0.85f),
            error = c.destructive,
            onError = c.onAccent,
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
            onPrimary = c.onAccent,
            primaryVariant = primaryContainer,
            onPrimaryVariant = tint(accent, 0.85f),
            error = c.destructive,
            onError = c.onAccent,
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
