package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.statusLabel
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject

/**
 * 活动历史行文案格式化（对齐 Flutter `activity_format.dart`）。
 *
 * 兼容三代 detail：结构化 `changes`/`fields`（Flutter/core 写入）、标签/从属对象
 * `target`、以及 CMP 本地写入的纯中文句子（原样展示）。纯函数便于单测。
 */
object ActivityFormat {
    private val json = Json { ignoreUnknownKeys = true }

    private val actionLabels =
        mapOf(
            "create" to "创建了任务",
            "update" to "更新",
            "edit" to "编辑了任务",
            "complete" to "标记为完成",
            "done" to "标记为完成",
            "uncomplete" to "恢复为未完成",
            "reopen" to "恢复为未完成",
            "delete" to "移入回收站",
            "restore" to "从回收站恢复",
            "label_add" to "添加标签",
            "label_remove" to "移除标签",
            "subtask_add" to "添加子任务",
            "subtask_delete" to "删除子任务",
            "subtask_done" to "完成子任务",
            "subtask_undone" to "取消完成子任务",
            "subtask_rename" to "子任务改名",
            "subtask_promote" to "子任务转为独立任务",
            "comment_add" to "添加评论",
            "comment_delete" to "删除评论",
            "link_add" to "添加关联任务",
            "link_remove" to "移除关联任务",
            "reminder_add" to "添加提醒",
            "reminder_delete" to "移除提醒",
            "attachment_add" to "添加附件",
            "attachment" to "添加附件",
            "attachment_delete" to "移除附件",
            "repeat_rollover" to "已滚动下一周期",
        )

    private val targetActions =
        setOf(
            "subtask_add",
            "subtask_delete",
            "subtask_done",
            "subtask_undone",
            "subtask_rename",
            "subtask_promote",
            "comment_add",
            "comment_delete",
            "link_add",
            "link_remove",
            "reminder_add",
            "reminder_delete",
            "attachment_add",
            "attachment_delete",
            "repeat_rollover",
        )

    private val fieldLabels =
        mapOf(
            "title" to "标题",
            "description" to "描述",
            "project_id" to "所属项目",
            "priority" to "优先级",
            "status" to "状态",
            "done" to "完成标记",
            "done_at" to "完成时间",
            "due_date" to "截止日期",
            "start_date" to "开始日期",
            "repeat_rule" to "重复规则",
            "percent_done" to "进度",
            "position" to "顺序",
            "is_favorite" to "收藏",
            "my_day_date" to "我的一天",
        )

    fun describe(
        action: String,
        detail: String,
    ): String {
        val base = actionLabels[action] ?: return detail.ifBlank { action }
        val obj =
            runCatching { json.parseToJsonElement(detail).jsonObject }.getOrNull()
                ?: return detail.ifBlank { base }
        if (action == "label_add" || action == "label_remove") {
            val label = obj.str("label")
            return if (!label.isNullOrEmpty()) "$base「$label」" else base
        }
        if (action in targetActions) {
            val target = obj.str("target")
            return if (!target.isNullOrEmpty()) "$base「$target」" else base
        }
        if (action != "update" && action != "edit") return base
        val changes = obj["changes"] as? JsonArray
        if (changes != null && changes.isNotEmpty()) {
            val parts =
                changes.mapNotNull { item ->
                    val m = item as? JsonObject ?: return@mapNotNull null
                    val field = m.str("field") ?: return@mapNotNull null
                    val name = fieldLabels[field] ?: field
                    "$name：${fmtValue(field, m["from"])} → ${fmtValue(field, m["to"])}"
                }
            if (parts.isNotEmpty()) return "$base（${parts.joinToString("、")}）"
        }
        val fields = obj["fields"] as? JsonArray
        if (fields != null && fields.isNotEmpty()) {
            val names =
                fields
                    .mapNotNull { (it as? JsonPrimitive)?.contentOrNull }
                    .map { fieldLabels[it] ?: it }
            if (names.isNotEmpty()) return "$base（${names.joinToString("、")}）"
        }
        return base
    }

    private fun fmtValue(
        field: String,
        elem: kotlinx.serialization.json.JsonElement?,
    ): String {
        if (elem == null || elem is kotlinx.serialization.json.JsonNull) return "无"
        val p = elem as? JsonPrimitive
        return when (field) {
            "priority" -> Priority.label(p?.intOrNull ?: 0)
            "status" -> statusLabel(parseStatus(p?.contentOrNull.orEmpty()))
            "done" -> if ((p?.intOrNull ?: p?.booleanOrNull?.let { if (it) 1 else 0 }) == 1) "已完成" else "未完成"
            "is_favorite" -> if ((p?.intOrNull ?: p?.booleanOrNull?.let { if (it) 1 else 0 }) == 1) "是" else "否"
            "repeat_rule" -> {
                val ob = elem as? JsonObject
                if (ob == null) {
                    "不重复"
                } else {
                    repeatLabel(
                        Task(
                            id = 0,
                            uuid = "",
                            title = "",
                            createdAt = 0,
                            updatedAt = 0,
                            repeatMode = ob.primitiveInt("mode"),
                            repeatAfter = ob.primitiveInt("after").coerceAtLeast(1),
                            repeatWeekdays = ob.primitiveInt("weekdays"),
                            repeatEndType = ob.primitiveInt("end_type"),
                            repeatEndParam = ob.primitiveInt("end_param"),
                            repeatFromDone = ob.primitiveInt("from_done") != 0,
                            repeatMonthMode = ob.primitiveInt("month_mode"),
                            repeatNthWeek = ob.primitiveInt("nth_week"),
                        ),
                    )
                }
            }
            "percent_done" -> "${p?.intOrNull ?: p?.doubleOrNull?.toInt() ?: 0}%"
            "position" -> "已调整"
            else -> {
                val s = p?.contentOrNull ?: elem.toString()
                if (s.length > 30) "${s.substring(0, 30)}…" else s
            }
        }
    }

    private fun parseStatus(raw: String): TaskStatus =
        when (raw.lowercase()) {
            "done" -> TaskStatus.DONE
            "doing" -> TaskStatus.DOING
            else -> TaskStatus.PENDING
        }

    private fun JsonObject.str(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull

    private fun JsonObject.primitiveInt(key: String): Int =
        (this[key] as? JsonPrimitive)?.let { it.intOrNull ?: it.booleanOrNull?.let { b -> if (b) 1 else 0 } } ?: 0
}
