package cn.wait.orbit.cmp.navigation

/**
 * 桌面窗口级 Esc 预拦截（第四十六轮）：列表多选态按 Esc 先清选择并消费事件，
 * 非多选态返回 false 交根快捷键层 `AppShortcut.BACK` 正常返回。
 *
 * 桌面壳窗口 `onPreviewKeyEvent` 先于页面内容收到按键；由当前持有焦点的列表页
 * 在 [register] 回调里检查焦点并按状态决定是否消费（多实例页面时逐个尝试）。
 */
object ListKeyboardGuard {
    private val handlers = ArrayList<() -> Boolean>()

    fun register(handler: () -> Boolean): () -> Unit {
        handlers.add(handler)
        return { handlers.remove(handler) }
    }

    fun consumeEscape(): Boolean {
        for (index in handlers.indices.reversed()) {
            if (handlers[index].invoke()) return true
        }
        return false
    }
}
