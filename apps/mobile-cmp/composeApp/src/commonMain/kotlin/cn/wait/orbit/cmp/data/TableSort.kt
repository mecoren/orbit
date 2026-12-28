package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.SortDirection
import cn.wait.orbit.cmp.data.model.Task

/** 表格可排序列（与列头一一对应；排序键/方向存 AppSettings 跨启动保留）。 */
enum class TableSortColumn(
    val label: String,
) {
    TITLE("标题"),
    PROJECT("项目"),
    PRIORITY("优先级"),
    LABELS("标签"),
    START("开始"),
    DUE("截止"),
    DURATION("时长"),
}

data class TableSortState(
    val column: TableSortColumn? = null,
    val direction: SortDirection = SortDirection.ASC,
)

fun parseTableSort(
    key: String,
    direction: String,
): TableSortState =
    TableSortState(
        column = TableSortColumn.entries.firstOrNull { it.name.equals(key, ignoreCase = true) },
        direction = SortDirection.entries.firstOrNull { it.name.equals(direction, ignoreCase = true) } ?: SortDirection.ASC,
    )

/** 点击列头：同列翻转方向，新列默认升序。 */
fun nextTableSort(
    current: TableSortState,
    column: TableSortColumn,
): TableSortState =
    if (current.column == column) {
        current.copy(direction = if (current.direction == SortDirection.ASC) SortDirection.DESC else SortDirection.ASC)
    } else {
        TableSortState(column = column, direction = SortDirection.ASC)
    }

/**
 * 表格排序纯函数（对齐列表排序口径）：方向只翻主键、空值恒沉底、同值回创建时间降序。
 * projectTitle/labelText 返回 null/空表示无归属，按空值沉底处理。
 */
fun sortTableTasks(
    tasks: List<Task>,
    sort: TableSortState,
    projectTitle: (Task) -> String?,
    labelText: (Task) -> String?,
): List<Task> {
    val column = sort.column ?: return tasks
    val desc = sort.direction == SortDirection.DESC
    val comparator =
        when (column) {
            TableSortColumn.TITLE -> primary(desc) { it.title.ifBlank { null } }
            TableSortColumn.PROJECT -> primary(desc) { projectTitle(it)?.ifBlank { null } }
            // 无优先级（0）视同最低档参与排序；同档回落创建时间降序。
            TableSortColumn.PRIORITY -> primary(desc) { it.priority }
            TableSortColumn.LABELS -> primary(desc) { labelText(it)?.ifBlank { null } }
            TableSortColumn.START ->
                primary(desc) { task ->
                    task.startDate?.let { it * 1440 + (task.startTime ?: 0) }
                }
            TableSortColumn.DUE ->
                primary(desc) { task ->
                    task.dueDate?.let { it * 1440 + (task.dueTime ?: 0) }
                }
            TableSortColumn.DURATION ->
                primary(desc) { task ->
                    task.durationMinutes?.takeIf { it > 0 }
                }
        }
    return tasks.sortedWith(comparator)
}

private fun <K : Comparable<K>> primary(
    desc: Boolean,
    sel: (Task) -> K?,
): Comparator<Task> =
    Comparator { a, b ->
        val av = sel(a)
        val bv = sel(b)
        when {
            av == null && bv == null -> b.createdAt.compareTo(a.createdAt)
            av == null -> 1
            bv == null -> -1
            av == bv -> b.createdAt.compareTo(a.createdAt)
            else -> {
                val c = av.compareTo(bv)
                if (desc) -c else c
            }
        }
    }
