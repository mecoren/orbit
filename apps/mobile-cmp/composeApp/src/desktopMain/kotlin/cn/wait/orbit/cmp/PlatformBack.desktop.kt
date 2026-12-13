package cn.wait.orbit.cmp

import androidx.compose.runtime.Composable

@Composable
actual fun PlatformBackHandler(enabled: Boolean, onBack: () -> Unit) {
    // 桌面端无系统返回键；Esc 关闭弹层由后续快捷键层接管。
}
