package cn.wait.orbit.cmp

import androidx.compose.runtime.Composable

/** 平台返回键：Android 走 activity-compose BackHandler，其余平台暂不需要拦截。 */
@Composable
expect fun PlatformBackHandler(enabled: Boolean, onBack: () -> Unit)
