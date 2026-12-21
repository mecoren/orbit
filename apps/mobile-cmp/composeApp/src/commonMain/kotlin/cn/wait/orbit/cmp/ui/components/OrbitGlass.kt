package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.platform.orbitNativeGlassSupported
import cn.wait.orbit.cmp.core.theme.LocalOrbitDark
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import top.yukonga.miuix.kmp.blur.BlendColorEntry
import top.yukonga.miuix.kmp.blur.BlurColors
import top.yukonga.miuix.kmp.blur.LayerBackdrop
import top.yukonga.miuix.kmp.blur.ProgressiveBlur
import top.yukonga.miuix.kmp.blur.progressiveTextureBlur
import top.yukonga.miuix.kmp.blur.rememberLayerBackdrop
import top.yukonga.miuix.kmp.blur.textureBlur

/** Miuix 原生玻璃默认模糊半径（dp，对齐库内 BlurDefaults.BlurRadius）。 */
const val OrbitGlassBlurRadius = 20f

/**
 * 主壳玻璃采样源：页面内容标为 `layerBackdrop`，底栏/FAB/页头等玻璃面为同源消费方。
 *
 * 采样源与消费方必须是兄弟节点（源在前、玻璃在后），否则会自采样；这里用
 * CompositionLocal 下发给各原语，缺省 null 时各原语自动回落实色面。
 */
val LocalOrbitGlassSource = staticCompositionLocalOf<LayerBackdrop?> { null }

/** 创建一份 Miuix 玻璃采样源（内部是 `rememberGraphicsLayer`，随组合持有）。 */
@Composable
fun rememberOrbitGlassSource(): LayerBackdrop = rememberLayerBackdrop()

/**
 * Miuix 官方 `miuix-blur` 玻璃面板（`Modifier.textureBlur` → `drawBackdrop`）。
 *
 * 负责表面材质：实时采样 [source] 做原生模糊并叠半透明表面色；几何、内容与
 * 手势仍由调用方决定。runtime shader 不可用时 `textureBlur` 自动跳过模糊，
 * 底层 `background` 提供不透明回退面，不会出现空白或黑块。
 */
@Composable
fun OrbitGlassPanel(
    source: LayerBackdrop,
    shape: RoundedCornerShape,
    modifier: Modifier = Modifier,
    blurRadius: Float = OrbitGlassBlurRadius,
    tint: Color? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    val colors = OrbitTheme.colors
    val dark = LocalOrbitDark.current
    val glassEnabled = remember { orbitNativeGlassSupported() }
    val surfaceTint = tint ?: colors.surface.copy(alpha = if (dark) 0.66f else 0.72f)
    val blurColors = remember(surfaceTint) {
        BlurColors(blendColors = listOf(BlendColorEntry(surfaceTint)))
    }
    val backdropModifier = if (glassEnabled) {
        Modifier.textureBlur(
            backdrop = source,
            shape = shape,
            blurRadius = blurRadius,
            colors = blurColors,
        )
    } else {
        Modifier
    }
    Box(
        modifier = modifier
            .clip(shape)
            .background(if (glassEnabled) colors.surface.copy(alpha = 0.90f) else colors.surface, shape)
            .then(backdropModifier),
        content = content,
    )
}

/**
 * 页头实时渐变玻璃表面：整宽矩形做 Miuix 原生渐进模糊（顶部最强、向下逐级淡到清晰），
 * 叠加自上而下淡出的底色遮罩保证标题可读；runtime shader 不可用时由底层背景色兜底。
 */
@Composable
internal fun Modifier.orbitHeaderGlass(
    source: LayerBackdrop,
    tint: Color,
    /** 页头渐进模糊最大半径（dp，取 Miuix 玻璃顶栏渐进带半径 32dp）。 */
    blurRadius: Float = 32f,
): Modifier {
    val colors = OrbitTheme.colors
    val glassEnabled = remember { orbitNativeGlassSupported() }
    val baseColor = tint.copy(alpha = 1f)
    val tintAlpha = tint.alpha
    val scrimBrush = remember(baseColor, tintAlpha) {
        Brush.verticalGradient(
            0f to baseColor.copy(alpha = tintAlpha),
            0.25f to baseColor.copy(alpha = tintAlpha * 0.85f),
            0.5f to baseColor.copy(alpha = tintAlpha * 0.60f),
            0.75f to baseColor.copy(alpha = tintAlpha * 0.28f),
            0.9f to baseColor.copy(alpha = tintAlpha * 0.08f),
            1f to Color.Transparent,
        )
    }
    val gradient = remember { ProgressiveBlur.Top.copy(curve = 0.6f) }
    return this
        .background(colors.background)
        .then(
            if (glassEnabled) {
                Modifier
                    .progressiveTextureBlur(
                        backdrop = source,
                        shape = RectangleShape,
                        blurRadius = blurRadius,
                        gradient = gradient,
                    ).drawWithContent {
                        drawContent()
                        drawRect(brush = scrimBrush)
                    }
            } else {
                Modifier
            },
        )
}

/**
 * 带悬浮底栏页面滚动尾部的净空：栏体 54 + 底部留白（无手势区 32 / 有手势区 16 + inset）+ 额外呼吸。
 *
 * 壳层把内容铺到屏幕底边（玻璃才能采样到内容），末行要留出这段净空才不会被
 * 底栏盖住。
 */
@Composable
fun orbitBottomNavClearance(extra: Dp = 0.dp): Dp {
    val inset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val bottom = if (inset == 0.dp) 32.dp else inset + 16.dp
    return OrbitDimens.bottomNavHeight + bottom + extra
}
