package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.statusLabel

/** 列表筛选维度（用于摘要条逐个清除）。 */
enum class ListFilterKind {
    KEYWORD,
    STATUS,
    PRIORITY,
    LABEL,
}

/** 一条激活的列表筛选展示项（kind 用于清除，label 用于展示）。 */
data class ActiveListFilter(
    val kind: ListFilterKind,
    val label: String,
)

/**
 * 列表激活筛选摘要：把 [TaskListOptions] 的关键词（去首尾空白）/ 状态 / 优先级 / 标签
 * 转成固定顺序的展示项；标签名由 [labelName] 提供，缺失时回退「标签#id」。
 */
fun activeListFilters(
    options: TaskListOptions,
    labelName: (Long) -> String? = { null },
): List<ActiveListFilter> =
    buildList {
        val keyword = options.keyword.trim()
        if (keyword.isNotEmpty()) add(ActiveListFilter(ListFilterKind.KEYWORD, "关键词：$keyword"))
        if (options.statusFilter.isNotEmpty()) {
            val text = options.statusFilter.sortedBy { it.ordinal }.joinToString("、") { statusLabel(it) }
            add(ActiveListFilter(ListFilterKind.STATUS, "状态：$text"))
        }
        if (options.priorityFilter.isNotEmpty()) {
            val text = options.priorityFilter.sorted().joinToString("、") { Priority.label(it) }
            add(ActiveListFilter(ListFilterKind.PRIORITY, "优先级：$text"))
        }
        if (options.labelFilter.isNotEmpty()) {
            val text = options.labelFilter.sorted().joinToString("、") { labelName(it) ?: "标签#$it" }
            add(ActiveListFilter(ListFilterKind.LABEL, "标签：$text"))
        }
    }

/** 是否存在任一激活筛选（关键词空白不算）。 */
fun hasActiveListFilters(options: TaskListOptions): Boolean =
    options.keyword.isNotBlank() ||
        options.statusFilter.isNotEmpty() ||
        options.priorityFilter.isNotEmpty() ||
        options.labelFilter.isNotEmpty()

/** 清除单个筛选维度（其余维度保持）。 */
fun clearListFilter(
    options: TaskListOptions,
    kind: ListFilterKind,
): TaskListOptions =
    when (kind) {
        ListFilterKind.KEYWORD -> options.copy(keyword = "")
        ListFilterKind.STATUS -> options.copy(statusFilter = emptySet())
        ListFilterKind.PRIORITY -> options.copy(priorityFilter = emptySet())
        ListFilterKind.LABEL -> options.copy(labelFilter = emptySet())
    }

/** 清除全部筛选维度（关键词/状态/优先级/标签）。 */
fun clearAllListFilters(options: TaskListOptions): TaskListOptions =
    options.copy(keyword = "", statusFilter = emptySet(), priorityFilter = emptySet(), labelFilter = emptySet())
