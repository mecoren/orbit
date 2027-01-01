package cn.wait.orbit.cmp.navigation

/**
 * 桌面文本编辑焦点守卫（第五十五轮）：任意 `OrbitTextField` 获得焦点时登记，
 * 失焦/离树时注销。桌面窗口级快捷键据此把 Ctrl/Cmd+Z、Ctrl/Cmd+Shift+Z、Ctrl+Y
 * 让位给输入框自身的文本撤销/重做栈，避免编辑标题时误触发任务级撤销。
 */
object TextInputFocusGuard {
    private val focusedTokens = ArrayList<Any>()

    fun setFocused(
        token: Any,
        focused: Boolean,
    ) {
        if (focused) {
            if (focusedTokens.none { it === token }) focusedTokens.add(token)
        } else {
            focusedTokens.removeAll { it === token }
        }
    }

    fun release(token: Any) {
        focusedTokens.removeAll { it === token }
    }

    fun isEditingText(): Boolean = focusedTokens.isNotEmpty()
}

/** 撤销/重做在文本编辑期间属于字段本地语义，其余全局快捷键不受影响。 */
fun AppShortcut.yieldsToTextEditing(editingText: Boolean): Boolean = editingText && (this == AppShortcut.UNDO || this == AppShortcut.REDO)
