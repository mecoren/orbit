package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.TimeZone
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.double
import kotlin.math.roundToInt
import kotlin.time.Instant

/**
 * Flutter/Rust 桥 DTO → CMP 本地模型的最小适配层（ADR 0014 的种子）。
 *
 * 只映射跨端有语义的标量字段：日期毫秒 → 本地 epochDay、snake_case → camelCase、
 * `is_favorite` → `favorite`。子集合（标签/子任务/评论/提醒/附件/活动）在 Flutter
 * 侧是独立表/投影，本函数不臆造，统一置空；未来接 Rust 桥时由仓储层补齐。
 */
object TaskBridgeMapper {

    fun fromFlutterDto(
        raw: JsonObject,
        timeZone: TimeZone = TimeZoneContext.System.currentTimeZone(),
    ): Task {
        fun reqLong(key: String): Long = raw.getValue(key).jsonPrimitive.long
        fun optLong(key: String): Long? = raw[key]?.jsonPrimitive?.longOrNull
        fun optInt(key: String): Int? = raw[key]?.jsonPrimitive?.int
        fun optDouble(key: String): Double? = raw[key]?.jsonPrimitive?.double
        fun msToEpochDay(ms: Long?): Int? = ms?.let {
            Instant.fromEpochMilliseconds(it).toLocalDateTime(timeZone).date.toEpochDays().toInt()
        }
        // 整日零点无时刻语义（Flutter 日期选择写午夜毫秒），映射为 null。
        fun msToMinuteOfDay(ms: Long?): Int? = ms?.let {
            val dt = Instant.fromEpochMilliseconds(it).toLocalDateTime(timeZone)
            (dt.hour * 60 + dt.minute).takeIf { minute -> minute != 0 }
        }

        val status = when (raw.getValue("status").jsonPrimitive.content.lowercase()) {
            "done" -> TaskStatus.DONE
            "doing" -> TaskStatus.DOING
            else -> TaskStatus.PENDING
        }
        return Task(
            id = reqLong("id"),
            uuid = raw.getValue("uuid").jsonPrimitive.content,
            title = raw.getValue("title").jsonPrimitive.content,
            description = raw["description"]?.jsonPrimitive?.content,
            projectId = optLong("project_id"),
            priority = optInt("priority") ?: 0,
            status = status,
            doneAt = msToEpochDay(optLong("done_at")),
            doneAtMs = optLong("done_at"),
            dueDate = msToEpochDay(optLong("due_date")),
            dueTime = null,
            startDate = msToEpochDay(optLong("start_date")),
            startTime = msToMinuteOfDay(optLong("start_date")),
            repeatDays = optInt("repeat_after") ?: 0,
            repeatWeekdays = optInt("repeat_weekdays") ?: 0,
            repeatFromDone = (optInt("repeat_from_done") ?: 0) != 0,
            percentDone = optDouble("percent_done")?.roundToInt() ?: 0,
            position = optDouble("position")?.roundToInt() ?: 0,
            favorite = (optInt("is_favorite") ?: 0) != 0,
            myDayDate = msToEpochDay(optLong("my_day_date")),
            durationMinutes = optLong("duration_minutes")?.toInt(),
            createdAt = msToEpochDay(reqLong("created_at")) ?: 0,
            updatedAt = msToEpochDay(reqLong("updated_at")) ?: 0,
            deletedAt = msToEpochDay(optLong("deleted_at")),
        )
    }
}
