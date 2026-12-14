package cn.wait.orbit.cmp

import cn.wait.orbit.cmp.data.buildProjectTree
import cn.wait.orbit.cmp.data.descendantProjectIds
import cn.wait.orbit.cmp.data.flattenProjectTree
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.planProjectIndent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** 项目树：层级/折叠/环容错/父级候选排除与横向改层级落位。 */
class ProjectTreeTest {

    private fun project(id: Long, parent: Long? = null, order: Int = 0) = Project(
        id = id,
        uuid = "p-$id",
        title = "项目$id",
        parentId = parent,
        sortOrder = order,
    )

    @Test
    fun buildsNestedTreeAndFlattensByCollapse() {
        val projects = listOf(
            project(1),
            project(2, parent = 1, order = 1),
            project(3, parent = 2, order = 2),
            project(4, order = 3),
        )
        val tree = buildProjectTree(projects)
        assertEquals(listOf(1L, 4L), tree.map { it.project.id })
        assertEquals(1, tree.first().children.single().depth)
        assertEquals(2, tree.first().children.single().children.single().depth)
        assertEquals(listOf(1L, 2L, 3L, 4L), flattenProjectTree(tree) { false }.map { it.project.id })
        assertEquals(listOf(1L, 4L), flattenProjectTree(tree) { it == 1L }.map { it.project.id })
        assertEquals(listOf(1L, 2L, 4L), flattenProjectTree(tree) { it == 2L }.map { it.project.id })
    }

    @Test
    fun danglingAndCyclicParentsFallBackToRoot() {
        // 2→99 父不存在；3↔4 成环；5→3 不在环上但父被抬到顶层
        val projects = listOf(
            project(2, parent = 99),
            project(3, parent = 4),
            project(4, parent = 3),
            project(5, parent = 3),
        )
        val tree = buildProjectTree(projects)
        assertEquals(setOf(2L, 3L, 4L), tree.map { it.project.id }.toSet())
        assertEquals(setOf(5L), tree.first { it.project.id == 3L }.children.map { it.project.id }.toSet())
    }

    @Test
    fun descendantsExcludedFromParentCandidates() {
        val projects = listOf(project(1), project(2, parent = 1), project(3, parent = 2), project(4))
        assertEquals(setOf(2L, 3L), descendantProjectIds(projects, 1))
        assertEquals(setOf(3L), descendantProjectIds(projects, 2))
        assertEquals(emptySet(), descendantProjectIds(projects, 3))
    }

    @Test
    fun indentPlanNestsIntoPreviousAndOutdentsToGrandparent() {
        val projects = listOf(project(1), project(2), project(3, parent = 1), project(4))
        val visible = flattenProjectTree(buildProjectTree(projects)) { false }
        assertEquals(listOf(1L, 3L, 2L, 4L), visible.map { it.project.id })
        // 右移：4 成为上一可见行 2 的子项
        assertEquals(2L, planProjectIndent(visible, 4, moveRight = true)?.newParentId)
        // 左移：3 当前父是 1，提升一级后父为空（落位对象非 null，父为 null）
        val outdent = planProjectIndent(visible, 3, moveRight = false)
        assertEquals(null, outdent?.newParentId)
        // 顶层 1 无处可升
        assertNull(planProjectIndent(visible, 1, moveRight = false))
        // 第一项无处可挂
        assertNull(planProjectIndent(visible, 1, moveRight = true))
        // 已在同一父下的上一行不重复落位
        assertNull(planProjectIndent(visible, 3, moveRight = true))
    }
}
