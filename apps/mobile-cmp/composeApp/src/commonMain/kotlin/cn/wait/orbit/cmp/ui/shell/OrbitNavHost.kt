package cn.wait.orbit.cmp.ui.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import cn.wait.orbit.cmp.core.platform.orbitNavExpansionSupported
import cn.wait.orbit.cmp.core.theme.LocalOrbitReduceMotion
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.navigation.LocalOrbitNavDepth
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.OrbitNavKey
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.navigation.orbitNavBackStackOf
import cn.wait.orbit.cmp.navigation.syncOrbitNavBackStack
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import top.yukonga.miuix.kmp.nav.core.NavDisplay
import top.yukonga.miuix.kmp.nav.core.NavDisplayEffects
import top.yukonga.miuix.kmp.nav.core.rememberNavSystemCornerRadius
import top.yukonga.miuix.kmp.nav.transition.NavTransitions

/**
 * Miuix 原生页面导航宿主（第四十轮）：把模块页面栈交给 `miuix-nav` 的 [NavDisplay] 渲染。
 *
 * - 转场统一取 Miuix 原生口径：`NavTransitions.MiuixDefault`（自右侧滑入 + 覆盖层视差 +
 *   边缘圆角/遮罩），或 Android 13+ 真机 GPU 的 `NavTransitions.expansion`（任务卡展开为详情，
 *   无来源时自动回落 MiuixDefault）；开启减弱动态时直落终态（`NavTransitions.None`）；
 * - 预测返回与边缘侧滑返回由 NavDisplay 内置手势驱动，`onBack` 只回写 [OrbitAppState.back]，
 *   页面栈由 [syncOrbitNavBackStack] 单向同步（与状态机保持单一真相源）；弹层打开时优先收弹层；
 * - 非顶层条目立即屏蔽语义（读屏/测试只见当前页），遮挡层保持组合（视差与滚动状态不丢）；
 * - 条目状态由 NavDisplay 自身的 saveable 容器维护：入栈/出栈、宽屏分栏↔全屏切换时同一宿主
 *   内保留已生还条目的状态；宿主内不共享壳层 SaveableStateHolder，避免与 Expanded 分栏的
 *   直接 SaveableStateProvider 在同一帧重复占用键。
 */
@Composable
fun OrbitNavHost(
    state: OrbitAppState,
    screens: List<Screen>,
    modifier: Modifier = Modifier,
    enableCornerClip: Boolean = true,
) {
    val initial = remember { screens.ifEmpty { listOf(state.currentScreen) } }
    val backStack = remember { orbitNavBackStackOf(initial) }
    SideEffect {
        syncOrbitNavBackStack(backStack, screens)
    }
    val reduceMotion = LocalOrbitReduceMotion.current
    val colors = OrbitTheme.colors
    val expansionSupported = remember { orbitNavExpansionSupported() }
    val systemCornerRadius = rememberNavSystemCornerRadius()
    val transition =
        remember(reduceMotion, expansionSupported, colors.background) {
            when {
                reduceMotion -> NavTransitions.None
                expansionSupported ->
                    NavTransitions.expansion(
                        containerColor = colors.background,
                        cornerRadius = OrbitShapes.radiusXl.dp,
                    )
                else -> NavTransitions.MiuixDefault
            }
        }
    val effects =
        remember(reduceMotion, enableCornerClip, systemCornerRadius, colors.background) {
            NavDisplayEffects(
                enableCornerClip = !reduceMotion && enableCornerClip,
                cornerClipRadius = systemCornerRadius,
                dimAmount = if (reduceMotion) 0f else 0.5f,
                backdropColor = colors.background,
            )
        }
    val overlay = LocalOverlay.current
    NavDisplay(
        backStack = backStack,
        modifier = modifier.fillMaxSize(),
        onBack = {
            when {
                overlay.content != null -> overlay.dismiss()
                state.canGoBack -> state.back()
            }
        },
        transition = transition,
        effects = effects,
    ) {
        entry<OrbitNavKey>(contentKey = { it.contentKey }) { key ->
            val isTop = backStack.lastIndex == key.depth
            CompositionLocalProvider(LocalOrbitNavDepth provides key.depth) {
                Box(
                    modifier =
                        Modifier
                            .fillMaxSize()
                            .then(if (isTop) Modifier else Modifier.clearAndSetSemantics {}),
                ) {
                    ScreenContent(state, key.screen)
                }
            }
        }
    }
}
