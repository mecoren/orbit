package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.data.OrbitRepository
import cn.wait.orbit.cmp.data.createOrbitStorage
import cn.wait.orbit.cmp.data.model.ThemeMode
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import cn.wait.orbit.cmp.ui.components.OrbitToastHost
import cn.wait.orbit.cmp.ui.components.hexColor
import cn.wait.orbit.cmp.ui.shell.HomeShell

/**
 * 应用根装配（对齐 Flutter app.dart 的门控装配口径）：
 * Orbit token + Miuix 主题 → 全局 Overlay 宿主 → 主壳 → 轻提示宿主。
 *
 * 主题三态跟随设置即时生效；字号档通过 LocalDensity 的 fontScale 叠加，
 * 与系统无障碍字号相乘而非替换。返回键优先级：先关瞬态弹层，再弹页栈。
 */
@Composable
fun OrbitApp(repository: OrbitRepository? = null) {
    val repo = remember(repository) { repository ?: OrbitRepository(createOrbitStorage()) }
    val state = remember { OrbitAppState(repo) }
    val overlay = remember { OrbitOverlayState() }
    val settings = repo.settings
    val dark = when (settings.themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }

    OrbitTheme(darkTheme = dark, accent = hexColor(settings.accentHex)) {
        CompositionLocalProvider(LocalOverlay provides overlay) {
            val density = LocalDensity.current
            CompositionLocalProvider(
                LocalDensity provides Density(
                    density = density.density,
                    fontScale = density.fontScale * settings.fontScale,
                ),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(OrbitTheme.colors.background),
                ) {
                    HomeShell(state)
                    OrbitOverlayHost(overlay)
                    OrbitToastHost(state.toast, state::dismissToast)
                }
            }
        }
    }

    PlatformBackHandler(enabled = overlay.content != null || state.canGoBack) {
        when {
            overlay.content != null -> overlay.dismiss()
            state.canGoBack -> state.back()
        }
    }
}
