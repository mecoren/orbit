package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.OrbitData

/**
 * 业务表墓碑回收（对齐 core `tombstones/{表}/{YYYY-MM}` 分桶回收的简化版）。
 *
 * 云端同步是整份 JSON，没有 core 的按设备水位线（`tombstone_watermark`）；
 * 这里按固定窗口回收：删除日早于 [RETENTION_DAYS] 天的墓碑不再随载荷携带，
 * 足够覆盖离线设备回连窗口，同时避免墓碑无限累积。
 */
object Tombstones {
    /** 墓碑保留窗口（天）：90 天覆盖「离线设备回连」的常见窗口。 */
    const val RETENTION_DAYS = 90

    fun prune(data: OrbitData, today: Int): OrbitData {
        // 先判有无墓碑：filter 总会新建列表，直接比较引用会让空库也判定为「已变更」，
        // 启动期多写一次盘（DataSafety 的「损坏文件不被覆盖」用例会因此翻红）。
        val hasTombstones = data.projects.any { it.deletedAt != null } ||
            data.labels.any { it.deletedAt != null } ||
            data.templates.any { it.deletedAt != null } ||
            data.savedFilters.any { it.deletedAt != null } ||
            data.relations.any { it.deletedAt != null }
        if (!hasTombstones) return data
        val threshold = today - RETENTION_DAYS
        val projects = data.projects.filter { it.deletedAt == null || it.deletedAt >= threshold }
        val labels = data.labels.filter { it.deletedAt == null || it.deletedAt >= threshold }
        val templates = data.templates.filter { it.deletedAt == null || it.deletedAt >= threshold }
        val filters = data.savedFilters.filter { it.deletedAt == null || it.deletedAt >= threshold }
        val relations = data.relations.filter { it.deletedAt == null || it.deletedAt >= threshold }
        return if (projects === data.projects && labels === data.labels &&
            templates === data.templates && filters === data.savedFilters &&
            relations === data.relations
        ) {
            data
        } else {
            data.copy(
                projects = projects,
                labels = labels,
                templates = templates,
                savedFilters = filters,
                relations = relations,
            )
        }
    }
}
