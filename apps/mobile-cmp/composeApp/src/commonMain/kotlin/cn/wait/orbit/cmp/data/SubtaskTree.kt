package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Subtask

/** 子任务树的一行（depth 用于缩进；parent 缺失/成环时按顶层兜底）。 */
data class SubtaskRowItem(val subtask: Subtask, val depth: Int)

/**
 * 子任务 parentId 树 → DFS 渲染序列。
 *
 * 容错口径：parentId 指向不存在/已删除的父级时按顶层处理；环通过 visited
 * 截断，保证任何脏数据都能渲染且不丢行。
 */
fun flattenSubtasks(subtasks: List<Subtask>): List<SubtaskRowItem> {
    if (subtasks.isEmpty()) return emptyList()
    val byParent = subtasks.groupBy { it.parentId?.takeIf { pid -> subtasks.any { it.id == pid } } }
    val out = mutableListOf<SubtaskRowItem>()
    val visited = mutableSetOf<Long>()

    fun walk(parentId: Long?, depth: Int) {
        byParent[parentId].orEmpty().sortedBy { it.position }.forEach { subtask ->
            if (!visited.add(subtask.id)) return@forEach
            out += SubtaskRowItem(subtask, depth)
            walk(subtask.id, depth + 1)
        }
    }

    walk(null, 0)
    // 成环/孤儿兜底：任何未访问到的行补到顶层，保证不丢数据
    subtasks.sortedBy { it.position }.forEach { subtask ->
        if (visited.add(subtask.id)) out += SubtaskRowItem(subtask, 0)
    }
    return out
}
