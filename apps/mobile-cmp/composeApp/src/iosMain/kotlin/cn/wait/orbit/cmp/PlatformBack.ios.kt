package cn.wait.orbit.cmp

import androidx.compose.runtime.Composable

@Composable
actual fun PlatformBackHandler(enabled: Boolean, onBack: () -> Unit) {
    // iOS 侧未接入手势返回（页面内箭头承担返回）。
}
