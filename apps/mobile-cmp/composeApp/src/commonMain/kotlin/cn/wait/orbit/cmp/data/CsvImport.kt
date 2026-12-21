package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.millisToDayAndMinutes
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.TaskStatus
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.TimeZoneContext
import kotlinx.datetime.TransitionHandler
import kotlinx.datetime.toInstant
import kotlinx.datetime.toLocalDateTime
import kotlin.math.roundToInt

/**
 * CSV / ICS 导入映射（对齐 core `csv_import_api` + `ics_import_api`）。
 *
 * 纯解析与映射，不写库；执行侧由 [OrbitRepository.importCsvPreset] 消费。
 * 预设：Orbit 自家导出（epochDay 数字列）、Todoist 模板、TickTick 模板、
 * ICS VTODO。源行号从 2 起（表头占第 1 行；ICS 用 VTODO 块序号）。
 */

enum class CsvImportPreset(val key: String, val label: String) {
    ORBIT("orbit", "Orbit 导出格式"),
    TODOIST("todoist", "Todoist 模板"),
    TICKTICK("ticktick", "TickTick 模板"),
    ICS("ics", "ICS 日历");

    companion object {
        fun fromKey(key: String): CsvImportPreset =
            entries.firstOrNull { it.key == key }
                ?: throw IllegalArgumentException("未知导入预设：$key")
    }
}

/** 单行映射结果（skipReason 非空 = 本行不导入）。 */
data class CsvImportRow(
    val sourceLine: Int,
    val projectTitle: String?,
    val title: String,
    val description: String? = null,
    val priority: Int? = null,
    val status: TaskStatus? = null,
    val doneDay: Int? = null,
    /** 完成时刻毫秒（Orbit 14 列 `done_at` 数字原值，保留精确秒）。 */
    val doneAtMs: Long? = null,
    val dueDate: Int? = null,
    val dueTime: Int? = null,
    val startDate: Int? = null,
    val startTime: Int? = null,
    val myDay: Boolean = false,
    val repeatDays: Int = 0,
    val percentDone: Int? = null,
    val labelNames: List<String> = emptyList(),
    val skipReason: String? = null,
)

data class CsvImportStats(
    val success: Int,
    val skipped: Int,
    val failed: Int = 0,
    val notes: List<String> = emptyList(),
    /** 导入被用户取消（已提交批次保留，对齐 Flutter 后台 job 语义）。 */
    val cancelled: Boolean = false,
)

data class CsvImportPreview(
    val preset: CsvImportPreset,
    val rows: List<CsvImportRow>,
    val stats: CsvImportStats,
)

/** 导入上限（与 core 同口径，整份内容已在内存时提前拒绝）。 */
object CsvImportLimits {
    const val MAX_BYTES = 20 * 1024 * 1024
    const val MAX_ROWS = 200_000
    const val PREVIEW_MAX_ROWS = 50
}

private fun checkLimits(content: String, rowCount: Int?, byteSize: Int? = null) {
    require((byteSize ?: content.encodeToByteArray().size) <= CsvImportLimits.MAX_BYTES) {
        "文件过大（上限 ${CsvImportLimits.MAX_BYTES / 1024 / 1024} MB），请拆分后分批导入"
    }
    if (rowCount != null) {
        require(rowCount <= CsvImportLimits.MAX_ROWS) { "行数超过上限 ${CsvImportLimits.MAX_ROWS}" }
    }
}

/** 用户取消导入（解析/映射阶段协作式退出；不视为错误）。 */
class ImportCancelledException : Exception("已取消导入")

/** 解析并预览（不写库）：前 [limit] 行 + 全量统计。 */
fun previewCsvImport(
    content: String,
    preset: CsvImportPreset,
    limit: Int = 20,
    byteSize: Int? = null,
    onProgress: (processed: Int, total: Int) -> Unit = { _, _ -> },
    isCancelled: () -> Boolean = { false },
): CsvImportPreview {
    checkLimits(content, null, byteSize)
    val rows = mapCsvRows(content, preset, byteSize = byteSize, onProgress = onProgress, isCancelled = isCancelled)
    val success = rows.count { it.skipReason == null }
    val skipped = rows.size - success
    val notes = rows.filter { it.skipReason != null }
        .take(10)
        .map { "第 ${it.sourceLine} 行跳过：${it.skipReason}" }
    return CsvImportPreview(
        preset = preset,
        rows = rows.take(limit.coerceIn(1, CsvImportLimits.PREVIEW_MAX_ROWS)),
        stats = CsvImportStats(success = success, skipped = skipped, notes = notes),
    )
}

/**
 * 解析 CSV / ICS → 映射行（含跳过标记）。
 *
 * [onProgress] 以字符进度回调（解析阶段，UI 进度条用）；[isCancelled] 每
 * 8K 字符/512 行检查一次，取消抛 [ImportCancelledException]。
 */
fun mapCsvRows(
    content: String,
    preset: CsvImportPreset,
    byteSize: Int? = null,
    onProgress: (processed: Int, total: Int) -> Unit = { _, _ -> },
    isCancelled: () -> Boolean = { false },
): List<CsvImportRow> {
    if (preset == CsvImportPreset.ICS) {
        checkLimits(content, null, byteSize)
        val rows = mapIcsRows(content, onProgress, isCancelled)
        checkLimits(content, rows.size, byteSize)
        return rows
    }
    val csv = parseCsvRows(content, onProgress, isCancelled)
    if (csv.isEmpty()) throw IllegalArgumentException("CSV 为空（无表头行）")
    // 全空字段行（空行 / 仅逗号）跳过，对齐 core CsvRows：避免计入 skipped 与行号偏移。
    val dataRows = csv.drop(1).filter { row -> row.any { it.isNotBlank() } }
    checkLimits(content, dataRows.size, byteSize)
    val header = csv.first().map { it.trim().lowercase() }
    return dataRows.mapIndexed { index, row ->
        if (index % 512 == 0 && isCancelled()) throw ImportCancelledException()
        val line = index + 2
        when (preset) {
            CsvImportPreset.ORBIT -> mapOrbitRow(header, row, line)
            CsvImportPreset.TODOIST -> mapTodoistRow(header, row, line)
            CsvImportPreset.TICKTICK -> mapTickTickRow(header, row, line)
            CsvImportPreset.ICS -> error("unreachable")
        }
    }
}

// ── CSV 解析（引号/转义/BOM/CRLF） ─────────────────────────

internal fun parseCsvRows(
    text: String,
    onProgress: (processed: Int, total: Int) -> Unit = { _, _ -> },
    isCancelled: () -> Boolean = { false },
): List<List<String>> {
    val rows = mutableListOf<List<String>>()
    var row = mutableListOf<String>()
    val cell = StringBuilder()
    var quoted = false
    var i = 0
    val src = text.removePrefix("\uFEFF")
    while (i < src.length) {
        if ((i and 0x1FFF) == 0) {
            if (isCancelled()) throw ImportCancelledException()
            onProgress(i, src.length)
        }
        val ch = src[i]
        when {
            quoted && ch == '"' && i + 1 < src.length && src[i + 1] == '"' -> {
                cell.append('"'); i++
            }
            ch == '"' -> quoted = !quoted
            ch == ',' && !quoted -> {
                row += cell.toString(); cell.clear()
            }
            (ch == '\n' || ch == '\r') && !quoted -> {
                if (cell.isNotEmpty() || row.isNotEmpty()) {
                    row += cell.toString()
                    rows += row
                }
                cell.clear(); row = mutableListOf()
                if (ch == '\r' && i + 1 < src.length && src[i + 1] == '\n') i++
            }
            else -> cell.append(ch)
        }
        i++
    }
    if (cell.isNotEmpty() || row.isNotEmpty()) {
        row += cell.toString()
        rows += row
    }
    onProgress(src.length, src.length)
    return rows
}

private fun csvCell(header: List<String>, row: List<String>, name: String): String? {
    val index = header.indexOf(name.lowercase())
    if (index < 0 || index >= row.size) return null
    return row[index].trim().ifEmpty { null }
}

/** 兼容 CMP 旧列名（camelCase）与 Flutter/core 列名（snake_case）。 */
private fun csvCellAny(header: List<String>, row: List<String>, vararg names: String): String? {
    names.forEach { name -> csvCell(header, row, name)?.let { return it } }
    return null
}

/** CMP 旧导出写 epochDay 整数；Flutter/core 导出写毫秒时间戳——按量级区分。 */
private fun parseFlexibleEpochDay(text: String?): Int? = parseFlexibleDateTime(text)?.first

/** 同时解析日期与时刻（毫秒时间戳/ISO/斜杠格式；纯日期零件返回 null）。 */
private fun parseFlexibleDateTime(text: String?): Pair<Int, Int?>? {
    val s = text?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    s.toLongOrNull()?.let { n ->
        if (n > 100_000L || n < -100_000L) {
            val (day, minutes) = millisToDayAndMinutes(n)
            return day to minutes.takeIf { it != 0 }
        }
        return n.toInt() to null
    }
    val datePart = s.substringBefore(' ').substringBefore('T')
    val sep = when {
        '-' in datePart -> '-'
        '/' in datePart -> '/'
        else -> return null
    }
    val parts = datePart.split(sep)
    if (parts.size != 3) return null
    val nums = parts.map { it.toIntOrNull() ?: return null }
    val (y, m, d) = if (parts[0].length == 4) {
        Triple(nums[0], nums[1], nums[2])
    } else {
        Triple(expandYear(nums[2]), nums[0], nums[1])
    }
    val day = runCatching { LocalDate(y, m, d).epochDay() }.getOrNull() ?: return null
    val timePart = s.substringAfter('T', "").ifBlank { s.substringAfter(' ', "") }
    val clock = timePart.substringBefore('Z').substringBefore('+').take(8)
    val minutes =
        if (clock.length >= 5 && ':' in clock) {
            val hm = clock.split(':')
            val h = hm.getOrNull(0)?.toIntOrNull()
            val min = hm.getOrNull(1)?.toIntOrNull()
            if (h != null && min != null && h in 0..23 && min in 0..59) h * 60 + min else null
        } else {
            null
        }
    return day to minutes
}

private fun expandYear(y: Int): Int = when {
    y >= 100 -> y
    y >= 70 -> 1900 + y
    else -> 2000 + y
}

private fun parseCompletedDay(text: String?): Int? {
    val s = text?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    s.toLongOrNull()?.let { ms ->
        return kotlin.time.Instant.fromEpochMilliseconds(ms)
            .toLocalDateTime(TimeZoneContext.System.currentTimeZone())
            .date.epochDay()
    }
    return parseFlexibleEpochDay(s)
}

private fun priorityFromOrbitText(text: String?): Int? = when (text?.trim()) {
    "低" -> 1
    "中" -> 2
    "高" -> 3
    "紧急" -> 4
    "立即处理" -> 5
    else -> null
}

private fun priorityFromTodoist(text: String?): Int? = when (text?.trim()?.lowercase()) {
    "p1", "priority 1" -> 4
    "p2", "priority 2" -> 3
    "p3", "priority 3" -> 2
    "p4", "priority 4" -> 1
    else -> null
}

private fun priorityFromTickTick(text: String?): Int? = when (text?.trim()) {
    "高", "high" -> 3
    "中", "medium" -> 2
    "低", "low" -> 1
    "无", "none", "", null -> 0
    else -> null
}

private fun mapOrbitRow(header: List<String>, row: List<String>, line: Int): CsvImportRow {
    val title = csvCell(header, row, "title")
        ?: return CsvImportRow(line, null, "", skipReason = "标题为空")
    val statusText = csvCell(header, row, "status")?.lowercase()
    val doneFlag = csvCell(header, row, "done") == "1"
    val doneRaw = csvCell(header, row, "done_at")?.trim()
    val doneDay = parseCompletedDay(doneRaw)
    val doneAtMs = doneRaw?.toLongOrNull()?.takeIf { kotlin.math.abs(it) >= 100_000_000_000L }
    val status = when {
        doneFlag || doneDay != null || statusText == "done" -> TaskStatus.DONE
        statusText == "doing" -> TaskStatus.DOING
        else -> TaskStatus.PENDING
    }
    val due = parseFlexibleDateTime(csvCellAny(header, row, "due_date", "dueDate"))
    val start = parseFlexibleDateTime(csvCellAny(header, row, "start_date", "startDate"))
    return CsvImportRow(
        sourceLine = line,
        projectTitle = csvCell(header, row, "project"),
        title = title,
        description = csvCell(header, row, "description"),
        priority = priorityFromOrbitText(csvCell(header, row, "priority"))
            ?: csvCell(header, row, "priority")?.toIntOrNull(),
        status = status,
        doneDay = doneDay ?: if (status == TaskStatus.DONE) todayLocal().epochDay() else null,
        doneAtMs = doneAtMs,
        dueDate = due?.first,
        dueTime = csvCellAny(header, row, "due_time", "dueTime")?.toIntOrNull() ?: due?.second,
        startDate = start?.first,
        startTime = csvCellAny(header, row, "start_time", "startTime")?.toIntOrNull() ?: start?.second,
        myDay = csvCellAny(header, row, "my_day", "myDay") == "1",
        repeatDays = csvCellAny(header, row, "repeat_days", "repeatDays")?.toIntOrNull() ?: 0,
        // 对齐 Flutter/core 14 列导出：percent_done 0..100（允许小数，四舍五入落整数进度）。
        percentDone = csvCell(header, row, "percent_done")?.toDoubleOrNull()?.roundToInt()?.coerceIn(0, 100),
        // Flutter/core 用分号分隔标签（避开 CSV 逗号），CMP 旧导出用竖线：两种都认。
        labelNames = csvCell(header, row, "labels")
            ?.split(Regex("[;|]"))
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?: emptyList(),
    )
}

private fun mapTodoistRow(header: List<String>, row: List<String>, line: Int): CsvImportRow {
    val type = csvCell(header, row, "type") ?: "task"
    if (!type.equals("task", ignoreCase = true)) {
        return CsvImportRow(line, null, "", skipReason = "非 Task 类型行（type=$type）")
    }
    val content = csvCell(header, row, "content")?.takeIf { it.isNotBlank() }
        ?: return CsvImportRow(line, null, "", skipReason = "Content 为空")
    val doneDay = parseFlexibleEpochDay(csvCell(header, row, "completed date"))
    return CsvImportRow(
        sourceLine = line,
        projectTitle = csvCell(header, row, "list name"),
        title = content,
        description = csvCell(header, row, "description"),
        priority = priorityFromTodoist(csvCell(header, row, "priority")),
        status = if (doneDay != null) TaskStatus.DONE else TaskStatus.PENDING,
        doneDay = doneDay,
        dueDate = parseFlexibleEpochDay(csvCell(header, row, "due date")),
    )
}

private fun mapTickTickRow(header: List<String>, row: List<String>, line: Int): CsvImportRow {
    val summary = csvCell(header, row, "summary")?.takeIf { it.isNotBlank() }
        ?: return CsvImportRow(line, null, "", skipReason = "Summary 为空")
    val doneDay = parseFlexibleEpochDay(csvCell(header, row, "completed time"))
    return CsvImportRow(
        sourceLine = line,
        projectTitle = csvCell(header, row, "list name"),
        title = summary,
        description = csvCell(header, row, "note"),
        priority = priorityFromTickTick(csvCell(header, row, "priority")),
        status = if (doneDay != null) TaskStatus.DONE else TaskStatus.PENDING,
        doneDay = doneDay,
        dueDate = parseFlexibleEpochDay(csvCell(header, row, "due date")),
        startDate = parseFlexibleEpochDay(csvCell(header, row, "start date")),
    )
}

// ── ICS VTODO 解析（RFC 5545 unfold + TEXT 反转义） ─────────

private fun unfoldIcs(content: String): List<String> {
    val normalized = content.removePrefix("\uFEFF")
        .replace("\r\n", "\n")
        .replace('\r', '\n')
    val out = mutableListOf<String>()
    for (raw in normalized.split('\n')) {
        if (raw.isEmpty()) continue
        val first = raw[0]
        if ((first == ' ' || first == '\t') && out.isNotEmpty()) {
            out[out.size - 1] = out.last() + raw.substring(1)
        } else {
            out += raw
        }
    }
    return out
}

private fun splitIcsLine(line: String): Pair<String, String>? {
    val idx = line.indexOf(':')
    if (idx < 0) return null
    return line.substring(0, idx) to line.substring(idx + 1)
}

private fun propName(field: String): String = field.substringBefore(';').uppercase()

private fun unescapeIcsText(text: String): String {
    val out = StringBuilder(text.length)
    var i = 0
    while (i < text.length) {
        val c = text[i]
        if (c != '\\') {
            out.append(c); i++; continue
        }
        if (i + 1 >= text.length) {
            out.append('\\'); break
        }
        when (val next = text[i + 1]) {
            'n', 'N' -> out.append('\n')
            '\\', ';', ',' -> out.append(next)
            else -> out.append('\\').append(next)
        }
        i += 2
    }
    return out.toString()
}

/** ICS TEXT 转义（与 [unescapeIcsText] 互逆；导出侧使用）。 */
internal fun escapeIcsText(text: String): String {
    val out = StringBuilder(text.length)
    for (c in text) {
        when (c) {
            '\\' -> out.append("\\\\")
            ';' -> out.append("\\;")
            ',' -> out.append("\\,")
            '\n' -> out.append("\\n")
            else -> out.append(c)
        }
    }
    return out.toString()
}

private fun parseIcsPriority(value: String?): Int? = when (value?.trim()) {
    "1" -> 5
    "2" -> 4
    "3" -> 3
    "4" -> 2
    "5" -> 1
    else -> 0
}

/** ICS 日期时间：`YYYYMMDD` 本地日期 / `YYYYMMDDTHHMMSS` 本地 / `...Z` UTC 瞬时。 */
private fun parseIcsDateTime(value: String?): Pair<Int, Int?>? {
    val v = value?.trim()?.takeIf { it.isNotEmpty() } ?: return null
    if (v.length == 8 && v.all(Char::isDigit)) {
        val date = runCatching {
            LocalDate(v.substring(0, 4).toInt(), v.substring(4, 6).toInt(), v.substring(6, 8).toInt())
        }.getOrNull() ?: return null
        return date.epochDay() to null
    }
    val zulu = v.endsWith("Z")
    val core = if (zulu) v.dropLast(1) else v
    if (core.length != 15) return null
    val dt = runCatching {
        LocalDateTime(
            core.substring(0, 4).toInt(),
            core.substring(4, 6).toInt(),
            core.substring(6, 8).toInt(),
            core.substring(9, 11).toInt(),
            core.substring(11, 13).toInt(),
            core.substring(13, 15).toInt(),
        )
    }.getOrNull() ?: return null
    val local = if (zulu) {
        dt.toInstant(TimeZone.UTC, TransitionHandler.USE_OFFSET_BEFORE).toLocalDateTime(TimeZoneContext.System.currentTimeZone())
    } else {
        dt
    }
    return local.date.epochDay() to (local.hour * 60 + local.minute)
}

private fun mapIcsRows(
    content: String,
    onProgress: (processed: Int, total: Int) -> Unit = { _, _ -> },
    isCancelled: () -> Boolean = { false },
): List<CsvImportRow> {
    val out = mutableListOf<CsvImportRow>()
    val props = mutableMapOf<String, String>()
    var inTodo = false
    var blockNo = 0
    val lines = unfoldIcs(content)
    for ((index, line) in lines.withIndex()) {
        if (index % 512 == 0) {
            if (isCancelled()) throw ImportCancelledException()
            onProgress(index, lines.size)
        }
        val (field, value) = splitIcsLine(line) ?: continue
        val name = propName(field)
        when {
            name == "BEGIN" && value.equals("VTODO", ignoreCase = true) -> {
                inTodo = true
                props.clear()
                blockNo++
            }
            name == "END" && value.equals("VTODO", ignoreCase = true) -> {
                if (inTodo) {
                    inTodo = false
                    out += finishIcsBlock(props, blockNo)
                    props.clear()
                }
            }
            inTodo -> props[name] = value // 同名属性后写覆盖先写
        }
    }
    onProgress(lines.size, lines.size)
    return out
}

private fun finishIcsBlock(props: Map<String, String>, blockNo: Int): CsvImportRow {
    val summary = props["SUMMARY"]?.let(::unescapeIcsText)
    if (summary == null) return CsvImportRow(blockNo, null, "", skipReason = "VTODO 无 SUMMARY")
    if (summary.trim().isEmpty()) return CsvImportRow(blockNo, null, "", skipReason = "标题为空")
    val status = props["STATUS"]?.uppercase() ?: "NEEDS-ACTION"
    val doneDay = if (status == "COMPLETED") parseIcsDateTime(props["COMPLETED"])?.first else null
    val taskStatus = when (status) {
        "COMPLETED" -> TaskStatus.DONE
        "IN-PROCESS" -> TaskStatus.DOING
        else -> TaskStatus.PENDING
    }
    val due = parseIcsDateTime(props["DUE"])
    val start = parseIcsDateTime(props["DTSTART"])
    val project = props["CATEGORIES"]?.let(::unescapeIcsText)?.trim()?.takeIf { it.isNotEmpty() }
    return CsvImportRow(
        sourceLine = blockNo,
        projectTitle = project,
        title = summary.trim(),
        description = props["DESCRIPTION"]?.let(::unescapeIcsText),
        priority = parseIcsPriority(props["PRIORITY"]),
        status = taskStatus,
        doneDay = doneDay,
        dueDate = due?.first,
        // 本地 00:00 与纯日期同义（对齐 Flutter hasTimePart），不落 dueTime=0 以免显示 00:00。
        dueTime = due?.second?.takeIf { it != 0 },
        startDate = start?.first,
        startTime = start?.second?.takeIf { it != 0 },
    )
}
