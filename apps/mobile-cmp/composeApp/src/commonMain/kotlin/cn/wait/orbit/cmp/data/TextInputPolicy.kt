package cn.wait.orbit.cmp.data

/** 文本输入弹层统一口径（第四十六轮）：5000 字上限与 Ctrl/Cmd+Enter 提交键判定。 */
object TextInputPolicy {
    const val MAX_LENGTH = 5000

    fun limit(
        input: String,
        maxLength: Int = MAX_LENGTH,
    ): String = if (input.length <= maxLength) input else input.take(maxLength.coerceAtLeast(0))

    /** 多行输入提交快捷键：Ctrl/Cmd+Enter（单行 Enter 保留换行/确认语义由上层处理）。 */
    fun isSubmitShortcut(
        ctrlOrMeta: Boolean,
        isEnter: Boolean,
    ): Boolean = ctrlOrMeta && isEnter
}
