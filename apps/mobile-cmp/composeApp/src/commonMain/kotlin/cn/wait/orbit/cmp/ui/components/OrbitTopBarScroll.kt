package cn.wait.orbit.cmp.ui.components

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.input.pointer.pointerInput
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.collectLatest

/**
 * 页头双击回顶事件总线（第四十八轮，参考 c001apk `TopBarScroll`）：
 * 页头标题双击发射单一会话流，当前滚动页订阅后滚回顶部；不新建路由/弹层，不打断
 * 列表滚动与点击。页面在 `rememberLazyListState()` 后调用 [OrbitTopBarScrollEffect] 接入。
 */
object OrbitTopBarScrollBus {
    internal val requests = MutableSharedFlow<Unit>(extraBufferCapacity = 1)

    fun request() {
        requests.tryEmit(Unit)
    }
}

/** 页面订阅页头双击回顶事件：收到后执行 [scrollToTop] 滚回顶部。 */
@Composable
fun OrbitTopBarScrollEffect(scrollToTop: suspend () -> Unit) {
    val scroll by rememberUpdatedState(scrollToTop)
    LaunchedEffect(Unit) {
        OrbitTopBarScrollBus.requests.collectLatest { scroll() }
    }
}

/** 页头标题区双击发射回顶事件（仅挂在无点击手势的标题区，不消费其它手势）。 */
fun Modifier.orbitTopBarDoubleTap(): Modifier = composed {
    pointerInput(OrbitTopBarScrollBus) {
        detectTapGestures(onDoubleTap = { OrbitTopBarScrollBus.request() })
    }
}
