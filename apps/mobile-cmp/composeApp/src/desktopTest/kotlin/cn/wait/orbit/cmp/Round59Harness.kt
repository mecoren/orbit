package cn.wait.orbit.cmp

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.ui.components.LocalOverlay
import cn.wait.orbit.cmp.ui.components.OrbitOverlayHost
import cn.wait.orbit.cmp.ui.components.OrbitOverlayState
import top.yukonga.miuix.kmp.basic.Scaffold

/** 第五十九轮弹层测试共用宿主：主题 + 根 Overlay 栈。 */
@Composable
internal fun overlayHarness(overlay: OrbitOverlayState) {
    OrbitTheme(darkTheme = false) {
        CompositionLocalProvider(LocalOverlay provides overlay) {
            Scaffold(
                modifier = Modifier.fillMaxSize(),
                containerColor = Color.Transparent,
                contentWindowInsets = WindowInsets(0, 0, 0, 0),
            ) {
                Box(modifier = Modifier.fillMaxSize().background(Color.White)) {
                    OrbitOverlayHost(overlay)
                }
            }
        }
    }
}
