package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.OrbitData

/** 一次可撤销/重做的编辑步骤：优先用增量差分表达，无法差分时回退整份快照。 */
internal data class EditStep(
    val label: String,
    val delta: OrbitDelta?,
    val snapshot: OrbitData?,
)

/**
 * 有界会话内编辑历史（默认 20 步）。
 *
 * 记录时同时生成正向与逆向 [OrbitDelta]；撤销/重做只差分重放，不捕获整份快照、
 * 也不重建派生索引。无法差分表达的变更（如列表重排）回退为快照项。新操作清空
 * 重做栈，超出上限淘汰最旧一步。
 */
internal class EditHistory(
    private val limit: Int = DEFAULT_LIMIT,
) {
    private data class Entry(
        val label: String,
        val forward: OrbitDelta?,
        val inverse: OrbitDelta?,
        val before: OrbitData?,
        val after: OrbitData?,
    )

    private val undoStack = ArrayDeque<Entry>()
    private val redoStack = ArrayDeque<Entry>()

    val canUndo: Boolean get() = undoStack.isNotEmpty()
    val canRedo: Boolean get() = redoStack.isNotEmpty()
    val undoLabel: String? get() = undoStack.lastOrNull()?.label
    val redoLabel: String? get() = redoStack.lastOrNull()?.label
    val undoSize: Int get() = undoStack.size
    val redoSize: Int get() = redoStack.size

    fun record(
        label: String,
        before: OrbitData,
        after: OrbitData,
    ): Boolean {
        if (before === after) return false
        val forward = IncrementalJournal.diff(before, after)
        val inverse = if (forward != null) IncrementalJournal.diff(after, before) else null
        val entry =
            if (forward != null && inverse != null) {
                Entry(label, forward, inverse, null, null)
            } else {
                Entry(label, null, null, before, after)
            }
        undoStack.addLast(entry)
        while (undoStack.size > limit) undoStack.removeFirst()
        redoStack.clear()
        return true
    }

    fun undo(): EditStep? {
        val entry = undoStack.removeLastOrNull() ?: return null
        redoStack.addLast(entry)
        return if (entry.inverse != null) {
            EditStep(entry.label, entry.inverse, null)
        } else {
            EditStep(entry.label, null, entry.before)
        }
    }

    fun redo(): EditStep? {
        val entry = redoStack.removeLastOrNull() ?: return null
        undoStack.addLast(entry)
        return if (entry.forward != null) {
            EditStep(entry.label, entry.forward, null)
        } else {
            EditStep(entry.label, null, entry.after)
        }
    }

    fun clear() {
        undoStack.clear()
        redoStack.clear()
    }

    companion object {
        const val DEFAULT_LIMIT = 20
    }
}
