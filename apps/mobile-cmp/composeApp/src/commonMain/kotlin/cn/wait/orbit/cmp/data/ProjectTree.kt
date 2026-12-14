package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Project

/**
 * 项目层级树（对齐 Flutter `logic/project_tree.dart` / 桌面 project-tree）。
 *
 * 数据口径：`Project.parentId` 指向父项目本机 id（CMP 仓库以 id 建树，同步合并
 * 仍按 uuid 裁决）；读取侧四条容错：父不存在 / 父是自身 / 环 → 回落顶层，
 * 保证递归终止且行不丢。同层顺序沿输入顺序（调用方已按 sortOrder 排序）。
 */
data class ProjectNode(
    val project: Project,
    val depth: Int = 0,
    val children: List<ProjectNode> = emptyList(),
) {
    val hasChildren: Boolean get() = children.isNotEmpty()
}

fun buildProjectTree(projects: List<Project>): List<ProjectNode> {
    if (projects.isEmpty()) return emptyList()
    val byId = projects.associateBy { it.id }
    val cyclic = cyclicProjectIds(projects, byId)

    val roots = mutableListOf<Project>()
    val pending = projects.associateWith { mutableListOf<Project>() }
    for (project in projects) {
        val parent = project.parentId?.let(byId::get)
        if (project.id in cyclic || parent == null || parent.id == project.id) {
            roots.add(project)
        } else {
            pending.getValue(parent).add(project)
        }
    }

    fun build(project: Project, depth: Int): ProjectNode {
        val kids = pending.getValue(project)
            .sortedBy { it.sortOrder }
            .map { build(it, depth + 1) }
        return ProjectNode(project, depth, kids)
    }
    return roots.map { build(it, 0) }
}

/** 按折叠集合展平（父在前、子紧随；折叠节点的子孙跳过）。 */
fun flattenProjectTree(
    nodes: List<ProjectNode>,
    isCollapsed: (Long) -> Boolean,
): List<ProjectNode> {
    val out = mutableListOf<ProjectNode>()
    fun walk(list: List<ProjectNode>) {
        for (node in list) {
            out.add(node)
            if (!isCollapsed(node.project.id)) walk(node.children)
        }
    }
    walk(nodes)
    return out
}

/** 某项目的全部后代 id（含间接）；父级候选排除自身与后代，避免成环。 */
fun descendantProjectIds(projects: List<Project>, id: Long): Set<Long> {
    val children = projects.groupBy { it.parentId }
    val out = mutableSetOf<Long>()
    val stack = ArrayDeque(children[id].orEmpty())
    while (stack.isNotEmpty()) {
        val next = stack.removeFirst()
        if (out.add(next.id)) stack.addAll(children[next.id].orEmpty())
    }
    return out
}

/** 横向拖动改层级的落位：nest = 成为上一可见项的子项；outdent = 提升一级。 */
data class ProjectIndentPlan(
    val newParentId: Long?,
    val nested: Boolean,
)

fun planProjectIndent(
    visible: List<ProjectNode>,
    projectId: Long,
    moveRight: Boolean,
): ProjectIndentPlan? {
    val index = visible.indexOfFirst { it.project.id == projectId }
    if (index < 0) return null
    val active = visible[index].project
    return if (moveRight) {
        val previous = visible.getOrNull(index - 1)?.project ?: return null
        if (previous.id == active.parentId) return null
        ProjectIndentPlan(previous.id, nested = true)
    } else {
        val parentId = active.parentId ?: return null
        val parent = visible.firstOrNull { it.project.id == parentId }?.project ?: return null
        ProjectIndentPlan(parent.parentId, nested = false)
    }
}

/** 三色 DFS 标定真正处于环上的节点（自引用也算环）。 */
private fun cyclicProjectIds(
    projects: List<Project>,
    byId: Map<Long, Project>,
): Set<Long> {
    val state = mutableMapOf<Long, Int>()
    val cyclic = mutableSetOf<Long>()
    for (start in projects) {
        if (state[start.id] != null) continue
        val path = mutableListOf<Project>()
        val pos = mutableMapOf<Long, Int>()
        var current: Project? = start
        while (current != null && state[current.id] == null) {
            state[current.id] = 1
            pos[current.id] = path.size
            path.add(current)
            val next = current.parentId?.let(byId::get)
            if (next?.id == current.id) {
                cyclic.add(current.id)
                current = null
            } else {
                current = next
            }
        }
        if (current != null && state[current.id] == 1) {
            pos[current.id]?.let { from ->
                for (i in from until path.size) cyclic.add(path[i].id)
            }
        }
        path.forEach { state[it.id] = 2 }
    }
    return cyclic
}
