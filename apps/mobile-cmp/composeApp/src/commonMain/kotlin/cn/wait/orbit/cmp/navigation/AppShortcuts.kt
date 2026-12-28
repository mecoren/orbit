package cn.wait.orbit.cmp.navigation

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * 桌面键盘快捷键动作（与通知/快捷方式意图同构：StateFlow 写入即可被已组合的
 * 根装配消费，热进程生效；消费后归零允许连续触发同一快捷键）。
 *
 * - `Ctrl/Cmd+N` 新建任务；`Ctrl/Cmd+F`/`Ctrl/Cmd+K` 全局搜索；
 * - `Ctrl/Cmd+Shift+P` 命令面板；`Ctrl/Cmd+,` 设置；`Ctrl/Cmd+Z` 撤销；`Ctrl/Cmd+Shift+Z` / `Ctrl+Y` 重做；
 * - `Esc` 返回（先关弹层再退栈，无路可退时无副作用）。
 */
enum class AppShortcut {
    NEW_TASK,
    SEARCH,
    PALETTE,
    SETTINGS,
    TODAY,
    UNDO,
    REDO,
    BACK,
    SHORTCUT_HELP,
}

/** 桌面快捷键事件通道：桌面壳写入，[cn.wait.orbit.cmp.OrbitApp] 根装配消费。 */
object PendingShortcuts {
    private val _events = MutableStateFlow<AppShortcut?>(null)
    val events: StateFlow<AppShortcut?> = _events.asStateFlow()

    fun emit(shortcut: AppShortcut) {
        _events.value = shortcut
    }

    fun consume() {
        _events.value = null
    }
}
