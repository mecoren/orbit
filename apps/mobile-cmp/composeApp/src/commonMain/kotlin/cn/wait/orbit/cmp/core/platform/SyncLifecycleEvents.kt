package cn.wait.orbit.cmp.core.platform

import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/**
 * 进/退前台强制同步信号（对齐 Flutter BootGate 生命周期钩子：resumed 后台同步、
 * paused 退出前尽力同步）。Android Activity 在 onResume/onStop 发出；根装配收集后
 * 走一次 pull+push 的完整同步，未配置或未解锁时静默跳过。
 */
object SyncLifecycleEvents {
    private val _forces = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    val forces = _forces.asSharedFlow()

    fun notifyForceSync() {
        _forces.tryEmit(Unit)
    }
}
