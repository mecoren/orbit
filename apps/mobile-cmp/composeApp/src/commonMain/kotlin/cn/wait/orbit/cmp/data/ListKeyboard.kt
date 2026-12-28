package cn.wait.orbit.cmp.data

/** 列表键盘导航键（桌面工作流，与 Tauri `list-keyboard` 口径对齐并扩展多选/完成/帮助）。 */
enum class ListKey { PREV, NEXT, SELECT, OPEN, TOGGLE_DONE, ESC, HELP }

/** 列表键盘动作结果（UI 据此执行导航/打开/勾选/清选/帮助；NONE = 无副作用）。 */
enum class ListKeyboardAction { MOVE, SELECT, UNSELECT, OPEN, TOGGLE_DONE, CLEAR, BACK, HELP, NONE }

/** 列表键盘导航状态：光标行、多选态、锚点（Shift 范围选择起点）。 */
data class ListKeyboardState(
    val cursorId: Long? = null,
    val selectionMode: Boolean = false,
    val selectedIds: Set<Long> = emptySet(),
    val anchorId: Long? = null,
)

data class ListKeyboardUpdate(
    val state: ListKeyboardState,
    val action: ListKeyboardAction,
)

/**
 * 任务列表键盘工作流纯函数（第四十六轮）：
 * - j/↓、k/↑ 移动光标；Shift+j/↓、Shift+k/↑ 以锚点扩选区间（进入多选，闭区间）；
 * - x 切换光标行选中；Enter 打开光标任务；Space 完成/恢复光标任务；
 * - Esc 在多选态清空并退出选择（非多选态返回 BACK 交全局返回）；? 打开快捷键帮助。
 * 光标缺省时首键落在首行；列表为空时仅 HELP/CLEAR 有效。纯函数不依赖 Compose，便于逐键对拍。
 */
object ListKeyboard {
    fun handle(
        key: ListKey,
        shift: Boolean,
        visibleIds: List<Long>,
        state: ListKeyboardState,
    ): ListKeyboardUpdate {
        if (key == ListKey.HELP) return ListKeyboardUpdate(state, ListKeyboardAction.HELP)
        if (key == ListKey.ESC) {
            return if (state.selectionMode || state.selectedIds.isNotEmpty()) {
                ListKeyboardUpdate(
                    state.copy(selectionMode = false, selectedIds = emptySet(), anchorId = null),
                    ListKeyboardAction.CLEAR,
                )
            } else {
                ListKeyboardUpdate(state, ListKeyboardAction.BACK)
            }
        }
        val cursorKnown = state.cursorId?.let { visibleIds.indexOf(it) }?.takeIf { it >= 0 }
        val cursorIndex = cursorKnown ?: 0
        val cursorId = visibleIds.getOrNull(cursorIndex)
        if (cursorId == null) return ListKeyboardUpdate(state.copy(cursorId = null, anchorId = null), ListKeyboardAction.NONE)
        return when (key) {
            ListKey.PREV, ListKey.NEXT -> {
                val delta = if (key == ListKey.NEXT) 1 else -1
                // 光标尚未建立（null 或已离场）时首键直接落在首行，不跳过第一项。
                val newIndex =
                    if (cursorKnown == null) {
                        0
                    } else {
                        (cursorIndex + delta).coerceIn(0, visibleIds.lastIndex)
                    }
                val newId = visibleIds[newIndex]
                if (shift) {
                    val anchor = state.anchorId?.takeIf { it in visibleIds } ?: cursorId
                    val range = selectionRange(visibleIds, anchor, newId).toSet()
                    ListKeyboardUpdate(
                        state.copy(cursorId = newId, selectionMode = true, selectedIds = range, anchorId = anchor),
                        ListKeyboardAction.MOVE,
                    )
                } else {
                    ListKeyboardUpdate(state.copy(cursorId = newId, anchorId = null), ListKeyboardAction.MOVE)
                }
            }
            ListKey.SELECT -> {
                val wasSelected = cursorId in state.selectedIds
                val nextSelected = if (wasSelected) state.selectedIds - cursorId else state.selectedIds + cursorId
                ListKeyboardUpdate(
                    state.copy(
                        cursorId = cursorId,
                        selectionMode = nextSelected.isNotEmpty(),
                        selectedIds = nextSelected,
                        anchorId = cursorId,
                    ),
                    if (wasSelected) ListKeyboardAction.UNSELECT else ListKeyboardAction.SELECT,
                )
            }
            ListKey.OPEN ->
                ListKeyboardUpdate(state.copy(cursorId = cursorId), ListKeyboardAction.OPEN)
            ListKey.TOGGLE_DONE ->
                ListKeyboardUpdate(state.copy(cursorId = cursorId), ListKeyboardAction.TOGGLE_DONE)
            ListKey.HELP, ListKey.ESC -> ListKeyboardUpdate(state, ListKeyboardAction.NONE)
        }
    }

    /** 闭区间范围选择（Shift 扩选 / Shift+点击共用口径）；任一 id 不在列表返回空集。 */
    fun selectionRange(
        visibleIds: List<Long>,
        anchorId: Long,
        targetId: Long,
    ): List<Long> {
        val anchorIndex = visibleIds.indexOf(anchorId)
        val targetIndex = visibleIds.indexOf(targetId)
        if (anchorIndex < 0 || targetIndex < 0) return emptyList()
        val lo = minOf(anchorIndex, targetIndex)
        val hi = maxOf(anchorIndex, targetIndex)
        return visibleIds.subList(lo, hi + 1).toList()
    }
}
