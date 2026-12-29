package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import top.yukonga.miuix.kmp.basic.verticalScrollBar
import top.yukonga.miuix.kmp.interfaces.ExperimentalScrollBarApi
import top.yukonga.miuix.kmp.utils.scrollEndHaptic

/**
 * Miuix 纵向滚动条原语（参考 Melox `UnindexedScrollBar`）：把库内 `verticalScrollBar`
 * 叠在滚动容器自身上，支持 `LazyListState` / `ScrollState` 等任意 [ScrollableState]；
 * 色板取 Miuix 主题默认，`trackPadding` 让开页头与底部导航净空区。
 * 第四十八轮：叠加 Miuix `scrollEndHaptic()`，滚动到尽头给一次轻触感（经 [gateHapticFeedback]
 * 下发的 `LocalHapticFeedback` 与外观页「触感反馈」总开关自动门控）。
 */
@OptIn(ExperimentalScrollBarApi::class)
@Composable
fun Modifier.orbitVerticalScrollBar(
    state: ScrollableState,
    trackPadding: PaddingValues = PaddingValues(0.dp),
): Modifier = this.scrollEndHaptic().verticalScrollBar(state = state, trackPadding = trackPadding)
