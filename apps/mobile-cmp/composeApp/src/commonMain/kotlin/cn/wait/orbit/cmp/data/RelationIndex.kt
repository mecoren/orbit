package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.TaskRelation

/**
 * 任务关联出边索引（第四十六轮）：按 taskId 分组活边（deletedAt == null），
 * 保持原关系表顺序；仓库按 relations 列表引用缓存，[relationsOf]/[relationCount]
 * 从每次线性全表扫描降为 O(1)。
 */
internal class RelationIndex(
    val source: List<TaskRelation>,
) {
    private val byTask: Map<Long, List<TaskRelation>> =
        run {
            val builder = HashMap<Long, ArrayList<TaskRelation>>()
            for (relation in source) {
                if (relation.deletedAt != null) continue
                builder.getOrPut(relation.taskId) { ArrayList(2) }.add(relation)
            }
            builder.mapValues { (_, list) -> list }
        }

    fun of(taskId: Long): List<TaskRelation> = byTask[taskId] ?: emptyList()

    fun count(taskId: Long): Int = byTask[taskId]?.size ?: 0
}
