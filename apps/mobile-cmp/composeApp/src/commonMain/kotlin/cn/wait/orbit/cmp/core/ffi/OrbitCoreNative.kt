package cn.wait.orbit.cmp.core.ffi

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Compose Multiplatform FFI 端口：与 Rust `orbit-cmp-ffi` 的 JSON 接口对接。
 *
 * - Android / 桌面 JVM：JNI 调用 `orbit_cmp_ffi`（同一导出符号）；
 * - iOS：staticlib C ABI（`orbit_cmp_ffi_call`）经 cinterop 接入（探针阶段先显式返回错误）。
 */
expect object OrbitCoreNative {
    fun call(op: String, payload: String): String
}

/**
 * 探针门面：保留探针期最小 API 兼容（`ping/init/createTask/getTask/listTasks`）。
 *
 * 所有方法返回 Rust 侧 JSON 字符串；调用方用 `kotlinx.serialization` 解析。
 */
object OrbitCoreProbe {
    fun ping(): String = OrbitCoreBridge.ping()

    fun init(baseDir: String): String = OrbitCoreBridge.init(baseDir)

    fun createTask(title: String): String = OrbitCoreBridge.createTask(title)

    fun getTask(id: Long): String = OrbitCoreBridge.raw("get_task", buildJsonObject { put("id", id) }.toString())

    fun listTasks(page: Int = 1, pageSize: Int = 20): String =
        OrbitCoreBridge.raw(
            "list_tasks",
            buildJsonObject {
                put("page", page)
                put("page_size", pageSize)
            }.toString(),
        )
}

/**
 * Rust 核心业务桥门面（P0-1 扩展，覆盖 todo 全量/备份 v2）。
 *
 * 约定：与 Flutter FRB 函数同源、纯 JSON 过桥；CMP 仍保留 Kotlin 仓库回退开关，
 * 后续按域切换主路径时调用本门面，避免页面层直接传递 op 字符串。
 */
object OrbitCoreBridge {
    fun raw(op: String, payload: String = "{}"): String = OrbitCoreNative.call(op, payload)

    fun ping(): String = raw("ping")

    fun init(baseDir: String, dbKey: String? = null): String =
        raw(
            "init",
            buildJsonObject {
                put("base_dir", baseDir)
                if (!dbKey.isNullOrEmpty()) put("db_key", dbKey)
            }.toString(),
        )

    fun createProject(title: String, hexColor: String? = null): String =
        raw(
            "create_project",
            buildJsonObject {
                put("title", title)
                if (!hexColor.isNullOrEmpty()) put("hex_color", hexColor)
            }.toString(),
        )

    fun createLabel(title: String, hexColor: String? = null): String =
        raw(
            "create_label",
            buildJsonObject {
                put("title", title)
                if (!hexColor.isNullOrEmpty()) put("hex_color", hexColor)
            }.toString(),
        )

    fun createTask(
        title: String,
        projectId: Long? = null,
        priority: Int? = null,
        dueDateMs: Long? = null,
        repeatMode: Int? = null,
        repeatAfter: Int? = null,
    ): String =
        raw(
            "create_task",
            buildJsonObject {
                put("title", title)
                if (projectId != null) put("project_id", projectId)
                if (priority != null) put("priority", priority)
                if (dueDateMs != null) put("due_date", dueDateMs)
                if (repeatMode != null) put("repeat_mode", repeatMode)
                if (repeatAfter != null) put("repeat_after", repeatAfter)
            }.toString(),
        )

    fun updateTask(id: Long, patch: JsonObject): String =
        raw(
            "update_task",
            buildJsonObject {
                put("id", id)
                patch.forEach { (key, value) -> put(key, value) }
            }.toString(),
        )

    fun completeTask(id: Long): String = raw("complete_task", buildJsonObject { put("id", id) }.toString())

    fun taskDetail(id: Long): String = raw("task_detail", buildJsonObject { put("id", id) }.toString())

    fun createTaskLabel(taskId: Long, labelId: Long): String =
        raw(
            "create_task_label",
            buildJsonObject {
                put("task_id", taskId)
                put("label_id", labelId)
            }.toString(),
        )

    fun createSubtask(taskId: Long, title: String): String =
        raw(
            "create_subtask",
            buildJsonObject {
                put("task_id", taskId)
                put("title", title)
            }.toString(),
        )

    fun toggleSubtaskDone(id: Long, done: Boolean): String =
        raw(
            "toggle_subtask_done",
            buildJsonObject {
                put("id", id)
                put("done", done)
            }.toString(),
        )

    fun createComment(taskId: Long, content: String): String =
        raw(
            "create_comment",
            buildJsonObject {
                put("task_id", taskId)
                put("content", content)
            }.toString(),
        )

    fun createReminder(taskId: Long, remindAt: Long, isConstant: Boolean = false, intervalMs: Long? = null): String =
        raw(
            "create_reminder",
            buildJsonObject {
                put("task_id", taskId)
                put("remind_at", remindAt)
                put("is_constant", if (isConstant) 1 else 0)
                if (intervalMs != null) put("constant_interval_ms", intervalMs)
            }.toString(),
        )

    fun createRelation(taskId: Long, otherTaskId: Long, relationType: String = "relates_to"): String =
        raw(
            "create_relation",
            buildJsonObject {
                put("task_id", taskId)
                put("other_task_id", otherTaskId)
                put("relation_type", relationType)
            }.toString(),
        )

    fun listTasksPage(filter: JsonObject, limit: Int = 50): String =
        raw(
            "list_tasks_page",
            buildJsonObject {
                put("filter", filter)
                put("limit", limit)
            }.toString(),
        )

    fun search(keyword: String, limit: Int = 20): String =
        raw(
            "search",
            buildJsonObject {
                put("keyword", keyword)
                put("limit", limit)
            }.toString(),
        )

    fun exportBackupV2(path: String, syncPassword: String, deviceId: String): String =
        raw(
            "export_backup_v2",
            buildJsonObject {
                put("path", path)
                put("sync_password", syncPassword)
                put("device_id", deviceId)
            }.toString(),
        )

    fun peekBackupV2(path: String, syncPassword: String): String =
        raw(
            "peek_backup_v2",
            buildJsonObject {
                put("path", path)
                put("sync_password", syncPassword)
            }.toString(),
        )

    fun importBackupV2(path: String, syncPassword: String, ignoreSchemaMismatch: Boolean = false): String =
        raw(
            "import_backup_v2",
            buildJsonObject {
                put("path", path)
                put("sync_password", syncPassword)
                put("ignore_schema_mismatch", ignoreSchemaMismatch)
            }.toString(),
        )

    fun listSavedFilters(): String = raw("list_saved_filters")

    fun createSavedFilter(
        name: String,
        conditions: String,
        sortOrder: Long? = null,
    ): String =
        raw(
            "create_saved_filter",
            buildJsonObject {
                put("name", name)
                put("conditions", conditions)
                if (sortOrder != null) put("sort_order", sortOrder)
            }.toString(),
        )

    fun updateSavedFilter(
        id: Long,
        name: String? = null,
        conditions: String? = null,
        sortOrder: Long? = null,
    ): String =
        raw(
            "update_saved_filter",
            buildJsonObject {
                put("id", id)
                if (name != null) put("name", name)
                if (conditions != null) put("conditions", conditions)
                if (sortOrder != null) put("sort_order", sortOrder)
            }.toString(),
        )

    fun deleteSavedFilter(id: Long): String = raw("delete_saved_filter", buildJsonObject { put("id", id) }.toString())

    fun listTemplates(): String = raw("list_templates")

    fun createTemplate(
        name: String,
        payload: String,
        sortOrder: Long? = null,
    ): String =
        raw(
            "create_template",
            buildJsonObject {
                put("name", name)
                put("payload", payload)
                if (sortOrder != null) put("sort_order", sortOrder)
            }.toString(),
        )

    fun updateTemplate(
        id: Long,
        name: String? = null,
        payload: String? = null,
        sortOrder: Long? = null,
    ): String =
        raw(
            "update_template",
            buildJsonObject {
                put("id", id)
                if (name != null) put("name", name)
                if (payload != null) put("payload", payload)
                if (sortOrder != null) put("sort_order", sortOrder)
            }.toString(),
        )

    fun deleteTemplate(id: Long): String = raw("delete_template", buildJsonObject { put("id", id) }.toString())

    fun getTrashRetention(): String = raw("get_trash_retention")

    fun setTrashRetention(days: Long): String = raw("set_trash_retention", buildJsonObject { put("days", days) }.toString())

    fun trashMeta(): String = raw("trash_meta")

    fun listTrashTasks(): String = raw("list_trash_tasks")

    fun restoreTrashTask(id: Long): String = raw("restore_trash_task", buildJsonObject { put("id", id) }.toString())

    fun purgeTrashTask(id: Long): String = raw("purge_trash_task", buildJsonObject { put("id", id) }.toString())

    fun purgeAllTrash(): String = raw("purge_all_trash")

    fun purgeExpiredTrash(): String = raw("purge_expired_trash")
}
