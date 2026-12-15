@file:OptIn(UnstableSaltUiApi::class)

package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitSaltTheme
import com.moriafly.salt.ui.UnstableSaltUiApi
import com.moriafly.salt.ui.material.GlassEffect
import com.moriafly.salt.ui.material.GlassSource
import com.moriafly.salt.ui.material.glass

/**
 * 主壳玻璃采样源：页面内容标为 source，底栏/FAB 等玻璃面为同源消费方。
 *
 * 采样源与消费方必须是兄弟节点（源在前、玻璃在后），否则会自采样；这里用
 * CompositionLocal 下发给各原语，缺省 null 时各原语自动回落实色面。
 */
val LocalOrbitGlassSource = staticCompositionLocalOf<GlassSource?> { null }

/**
 * SaltUI 原生玻璃面板（`Modifier.glass`，底层 Haze 采样 + 折射/模糊）。
 *
 * 只在面板这一层包 [OrbitSaltTheme]，避免 SaltTheme 的全局字色/字阶覆盖
 * Miuix 组件。几何、内容与手势仍由调用方决定；玻璃只负责表面材质。
 */
@Composable
fun OrbitGlassPanel(
    source: GlassSource,
    shape: RoundedCornerShape,
    modifier: Modifier = Modifier,
    effect: GlassEffect = GlassEffect.Regular(),
    content: @Composable BoxScope.() -> Unit,
) {
    OrbitSaltTheme {
        val glassModifier = Modifier.glass(source = source, shape = shape, effect = effect)
        Box(modifier = modifier.then(glassModifier), content = content)
    }
}

/**
 * 带悬浮底栏页面滚动尾部的净空：栏体 54 + 上 8 + 下 12 + 系统手势区 + 额外呼吸。
 *
 * 壳层把内容铺到屏幕底边（玻璃才能采样到内容），末行要留出这段净空才不会被
 * 底栏盖住；数值口径与 Flutter `OrbitBottomNav.clearanceOf` 相同。
 */
@Composable
fun orbitBottomNavClearance(extra: Dp = 0.dp): Dp {
    val inset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    return OrbitDimens.bottomNavHeight + OrbitDimens.bottomNavTopGap +
        OrbitDimens.bottomNavBottomGap + inset + extra
}
