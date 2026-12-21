package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.BuildInfo
import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskFilterConditions
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import kotlin.math.roundToInt
import kotlin.time.Clock

/** `.orfullsync` 格式非法/口令错误/损坏/截断统一抛此异常（消息可直接展示给用户）。 */
class BackupFormatException(
    message: String,
) : IllegalStateException(message)

/** OFS2 读取结果：元数据 + 按表分组记录 + 可选的 CMP 扩展帧（无损往返）。 */
data class CoreBackupRead(
    val createdAt: Long,
    val sourceDevice: String,
    val appVersion: String,
    val schemaVersion: Int,
    val tableCounts: Map<String, Int>,
    val tables: Map<String, List<JsonObject>>,
    val extension: OrbitData?,
)

/**
 * Flutter/Rust core `.orfullsync` v2（magic `OFS2`）容器与 11 张业务表的双向适配。
 *
 * 容器与 `crates/orbit-core/src/full_sync_backup/v2.rs` 逐字节对齐：
 * `"OFS2" + header_len(u32 BE) + salt(16) + nonce_base(12) + iterations(u32 BE) +
 * frame_plain_max(u32 BE)`，随后是若干帧 `seq(u64 BE) + ct_len(u32 BE) + ct`；
 * 每帧 nonce = nonce_base 低 8 字节 XOR seq，AAD = `"OFS2"` + seq，AES-256-GCM。
 *
 * 表语义对齐 core 备份口径：只导出存活行（`is_deleted = 0`），时间毫秒，
 * 引用保留本地 id；`end` 帧后追加一条加密 `cmp_extension` 帧保存 CMP 专属数据
 * （附件 base64、回收站、设置等）。core 在 `end` 帧即停，忽略尾帧；CMP 读到扩展
 * 时直接还原完整快照（无损往返），读 Flutter 备份时走 11 表映射。
 */
object CoreBackupCodec {
    const val MAGIC = "OFS2"
    const val LEGACY_MAGIC = "OFS1"
    const val LEGACY_WANT_MAGIC = "WFS1"
    const val CORE_SCHEMA_VERSION = 3
    const val ITERATIONS = 600_000
    const val MIN_ITERATIONS = 200_000
    const val FRAME_PLAIN_MAX = 4 * 1024 * 1024
    const val EXTENSION_VERSION = 1
    private const val HEADER_LEN = 36
    private const val MAX_HEADER_LEN = 1024
    private const val MAX_FRAME_PLAIN = 16 * 1024 * 1024
    private const val TAG_LEN = 16

    val TABLES =
        listOf(
            "todo_projects",
            "todo_tasks",
            "todo_subtasks",
            "todo_labels",
            "todo_task_labels",
            "todo_comments",
            "todo_task_relations",
            "todo_reminders",
            "todo_task_attachments",
            "todo_saved_filters",
            "todo_templates",
        )

    private val json =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

    fun isCoreBackup(bytes: ByteArray): Boolean =
        bytes.size >= 4 &&
            bytes[0] == 'O'.code.toByte() &&
            bytes[1] == 'F'.code.toByte() &&
            bytes[2] == 'S'.code.toByte() &&
            bytes[3] == '2'.code.toByte()

    fun isLegacyCoreV1(bytes: ByteArray): Boolean =
        bytes.size >= 4 &&
            (
                (
                    bytes[0] == 'O'.code.toByte() &&
                        bytes[1] == 'F'.code.toByte() &&
                        bytes[2] == 'S'.code.toByte() &&
                        bytes[3] == '1'.code.toByte()
                ) ||
                    (
                        bytes[0] == 'W'.code.toByte() &&
                            bytes[1] == 'F'.code.toByte() &&
                            bytes[2] == 'S'.code.toByte() &&
                            bytes[3] == '1'.code.toByte()
                    )
            )

    /** 与 core `backup_naming.rs` 同口径：`backup{yyyy-MM-dd}-{设备码}.orfullsync`（UTC 日期）。 */
    fun backupFileName(
        deviceId: String,
        nowMs: Long,
    ): String {
        val date = isoUtc(nowMs).substring(0, 10)
        val safe =
            deviceId
                .map { c ->
                    if (c in "\\/:*?\"<>|#% " || c.code < 32) '_' else c
                }.joinToString("")
        return if (safe.isBlank()) "backup$date.orfullsync" else "backup$date-$safe.orfullsync"
    }

    /**
     * 导出 OFS2 字节流；[data] 应为已剥离本机凭据的业务快照（与 `OrbitRepository.exportJson` 同口径）。
     * [salt]/[nonceBase] 仅供测试夹具确定性复现，生产必须随机。
     */
    fun export(
        data: OrbitData,
        password: String,
        deviceId: String,
        appVersion: String = BuildInfo.VERSION,
        createdAtMs: Long = Clock.System.now().toEpochMilliseconds(),
        salt: ByteArray = OrbitCrypto.randomBytes(16),
        nonceBase: ByteArray = OrbitCrypto.randomBytes(12),
        includeExtension: Boolean = true,
    ): ByteArray {
        require(salt.size == 16 && nonceBase.size == 12) { "salt/nonce 长度错误" }
        val tables = buildCoreTables(data)
        val manifest =
            buildJsonObject {
                put("format_version", 1)
                put("created_at", isoUtc(createdAtMs))
                put("created_at_ts", createdAtMs / 1000L)
                put("app_version", appVersion)
                put("device_id", deviceId)
                put("device_name", JsonNull)
                put("schema_version", CORE_SCHEMA_VERSION)
                putJsonObject("table_counts") { tables.forEach { (name, rows) -> put(name, rows.size) } }
            }
        val meta =
            buildJsonObject {
                put("kind", "meta")
                put("manifest", manifest)
                putJsonObject("schema_version") { put("version", CORE_SCHEMA_VERSION) }
            }
        val writer = FrameWriter(password, salt, nonceBase, ITERATIONS, FRAME_PLAIN_MAX)
        writer.writeAndFlush(json.encodeToString(JsonObject.serializer(), meta).encodeToByteArray())
        for (table in TABLES) {
            writer.writeAndFlush(
                json
                    .encodeToString(
                        JsonObject.serializer(),
                        buildJsonObject {
                            put("kind", "table")
                            put("name", table)
                        },
                    ).encodeToByteArray(),
            )
            for (row in tables[table].orEmpty()) {
                val line = json.encodeToString(JsonObject.serializer(), row).encodeToByteArray()
                writer.write(line + byteArrayOf('\n'.code.toByte()))
                writer.flushFrame()
            }
            writer.writeAndFlush(
                json
                    .encodeToString(
                        JsonObject.serializer(),
                        buildJsonObject {
                            put("kind", "table_end")
                            put("name", table)
                        },
                    ).encodeToByteArray(),
            )
        }
        writer.writeAndFlush("""{"kind":"end"}""".encodeToByteArray())
        if (includeExtension) {
            // 直接拼字符串避免为整库附件再造一棵 JsonElement 树（与 core 的流式口径一致）。
            val dataJson = json.encodeToString(OrbitData.serializer(), data)
            writer.write(
                """{"kind":"cmp_extension","version":$EXTENSION_VERSION,"data":$dataJson}""".encodeToByteArray(),
            )
            writer.flushFrame()
        }
        return writer.finish()
    }

    /** 读取并校验整份 OFS2 备份（口令错误/篡改/截断/弱 KDF/表计数不一致均拒绝）。 */
    private fun ByteArray.containsLineBreak(): Boolean {
        for (b in this) if (b == '\n'.code.toByte()) return true
        return false
    }

    fun read(
        bytes: ByteArray,
        password: String,
    ): CoreBackupRead {
        if (isLegacyCoreV1(bytes)) {
            throw BackupFormatException("旧版 OFS1 v1 备份暂不支持直接恢复，请先用较新版本 Flutter 端打开并重新导出")
        }
        if (!isCoreBackup(bytes)) throw BackupFormatException("不是有效的 .orfullsync 备份")
        val reader = FrameReader(bytes, password)
        val first = reader.nextFrame() ?: throw BackupFormatException("备份缺少元数据帧")
        val meta = parseObject(first, "元数据帧")
        if (meta.str("kind") != "meta") throw BackupFormatException("v2 首帧不是元数据信封")
        val manifest = meta["manifest"] as? JsonObject ?: throw BackupFormatException("备份缺少 manifest")
        val formatVersion = manifest.long("format_version") ?: 0L
        if (formatVersion != 1L) throw BackupFormatException("不支持的 manifest format_version：$formatVersion（当前仅支持 1）")
        val schemaVersion = (manifest.long("schema_version") ?: 0L).toInt()
        val createdAt =
            (manifest.long("created_at_ts") ?: 0L) * 1000L
        val appVersion = manifest.str("app_version").orEmpty()
        val deviceId = manifest.str("device_id").orEmpty()
        val countsObj = manifest["table_counts"] as? JsonObject ?: throw BackupFormatException("清单缺少 table_counts")
        val tableCounts = LinkedHashMap<String, Int>()
        for ((name, elem) in countsObj) {
            if (name !in TABLES) throw BackupFormatException("清单含未知表：$name")
            val n = elem.jsonPrimitive.content.toIntOrNull() ?: throw BackupFormatException("清单表计数非法：$name")
            tableCounts[name] = n
        }
        val tables = LinkedHashMap<String, MutableList<JsonObject>>()
        val rowCounts = mutableMapOf<String, Int>()
        val seen = mutableSetOf<String>()
        var current: String? = null
        var lastTableIndex = -1
        var sawEnd = false
        val tail = ByteSink()
        // 表记录是换行分隔的 JSON 流：单行 > frame_plain_max 时 FrameWriter 会拆成多帧，
        // 读取侧必须按换行重组跨帧记录（与 core `read_records` 同口径）。
        val carry = ByteSink()
        val controlKinds = setOf("table", "table_end", "end", "meta")

        fun acceptRecord(obj: JsonObject) {
            val table = current ?: throw BackupFormatException("记录帧出现在表边界之外")
            tables.getOrPut(table) { mutableListOf() }.add(obj)
            rowCounts[table] = (rowCounts[table] ?: 0) + 1
        }

        fun drainRecordLines() {
            carry.drainLines { line -> acceptRecord(parseObject(line, "记录帧")) }
        }

        fun acceptControl(obj: JsonObject) {
            when (val kind = obj.str("kind")) {
                "table" -> {
                    val name = obj.str("name") ?: throw BackupFormatException("table 帧缺少表名")
                    if (name !in TABLES) throw BackupFormatException("表 $name 不在恢复白名单")
                    if (!tableCounts.containsKey(name)) throw BackupFormatException("表 $name 未在清单中声明")
                    if (!seen.add(name)) throw BackupFormatException("表 $name 出现重复表边界帧")
                    val idx = TABLES.indexOf(name)
                    if (idx <= lastTableIndex) throw BackupFormatException("表 $name 帧顺序不符合父先子后恢复顺序")
                    lastTableIndex = idx
                    current = name
                    tables.getOrPut(name) { mutableListOf() }
                    rowCounts[name] = 0
                }
                "table_end" -> {
                    val name = obj.str("name").orEmpty()
                    if (current != name) throw BackupFormatException("表 $name 结束帧与当前表不匹配")
                    current = null
                }
                "end" -> {
                    if (current != null) throw BackupFormatException("备份结束时仍有未闭合的表帧")
                    sawEnd = true
                }
                "meta" -> throw BackupFormatException("v2 正文出现重复元数据帧")
                else -> throw BackupFormatException("未知控制帧 kind=$kind")
            }
        }

        while (true) {
            val frame = reader.nextFrame() ?: break
            if (sawEnd) {
                tail.write(frame)
                continue
            }
            if (carry.size > 0) {
                // 跨帧记录收尾前若遇到合法控制帧：先把 carry 残留按完整记录落账。
                if (!frame.containsLineBreak()) {
                    val maybeControl = runCatching { parseObject(frame, "正文帧") }.getOrNull()
                    val kind = maybeControl?.str("kind")
                    if (maybeControl != null && kind != null && kind in controlKinds) {
                        val pending = carry.toByteArray()
                        carry.reset()
                        if (pending.isNotEmpty()) acceptRecord(parseObject(pending, "记录帧"))
                        acceptControl(maybeControl)
                        continue
                    }
                }
                carry.write(frame)
                drainRecordLines()
                continue
            }
            if (frame.containsLineBreak()) {
                carry.write(frame)
                drainRecordLines()
                continue
            }
            if (frame.isEmpty()) continue
            val maybeObj = runCatching { parseObject(frame, "正文帧") }.getOrNull()
            val kind = maybeObj?.str("kind")
            if (maybeObj != null && kind != null && kind in controlKinds) {
                acceptControl(maybeObj)
                continue
            }
            // 无换行的片段：可能是超大记录的中间帧，或恰好填满 4MiB 待下一帧补换行的记录。
            if (current == null) throw BackupFormatException("记录帧出现在表边界之外")
            carry.write(frame)
        }
        if (!sawEnd) throw BackupFormatException("备份缺少结束标记（可能被截断）")
        if (carry.size > 0) throw BackupFormatException("表记录缺少换行终止（可能被截断）")
        for ((table, declared) in tableCounts) {
            if (!seen.contains(table)) throw BackupFormatException("$table 清单声明有表但正文缺少表帧")
            val actual = rowCounts[table] ?: 0
            if (actual != declared) throw BackupFormatException("$table 清单声明 $declared 条，实际 $actual 条")
        }
        var ext: OrbitData? = null
        if (tail.size > 0) {
            val extText = tail.toByteArray().decodeToString().trim()
            if (extText.isNotEmpty()) {
                val parsed = runCatching { json.parseToJsonElement(extText) as? JsonObject }.getOrNull()
                if (parsed?.str("kind") == "cmp_extension") {
                    val dataElem = parsed["data"]
                    if (dataElem != null) {
                        ext = runCatching { json.decodeFromJsonElement(OrbitData.serializer(), dataElem) }.getOrNull()
                    }
                }
            }
        }
        return CoreBackupRead(
            createdAt = createdAt,
            sourceDevice = deviceId,
            appVersion = appVersion,
            schemaVersion = schemaVersion,
            tableCounts = tableCounts,
            tables = tables.mapValues { it.value.toList() },
            extension = ext,
        )
    }

    fun summary(read: CoreBackupRead): CoreBackupSummary {
        val ext = read.extension
        if (ext != null) {
            val projectsById = ext.projects.associate { it.id to it.title }
            val sample = ext.tasks.take(5).map { BackupSampleTask(it.title, it.projectId?.let(projectsById::get), it.done) }
            return CoreBackupSummary(
                createdAt = read.createdAt,
                sourceDevice = read.sourceDevice.ifBlank { ext.settings.deviceId },
                appVersion = read.appVersion,
                schemaVersion = read.schemaVersion,
                tableCounts = read.tableCounts,
                tasks = ext.tasks.size,
                alive = ext.tasks.count { !it.inTrash && !it.done },
                done = ext.tasks.count { !it.inTrash && it.done },
                deleted = ext.tasks.count { it.inTrash },
                projects = ext.projects.count { it.deletedAt == null },
                labels = ext.labels.count { it.deletedAt == null },
                templates = ext.templates.count { it.deletedAt == null },
                savedFilters = ext.savedFilters.count { it.deletedAt == null },
                attachments = ext.tasks.sumOf { task -> task.attachments.size },
                sampleTasks = sample,
            )
        }
        val projectTitles = read.tables["todo_projects"].orEmpty().associate { (it.long("id") ?: 0L) to it.str("title").orEmpty() }
        val taskRows = read.tables["todo_tasks"].orEmpty()
        val sample =
            taskRows.take(5).map { row ->
                BackupSampleTask(
                    title = row.str("title").orEmpty(),
                    project = row.long("project_id")?.let(projectTitles::get),
                    done = row.long("done") == 1L,
                )
            }
        val aliveTasks = taskRows.count { it.long("is_deleted") != 1L }
        val done = taskRows.count { it.long("is_deleted") != 1L && it.long("done") == 1L }
        return CoreBackupSummary(
            createdAt = read.createdAt,
            sourceDevice = read.sourceDevice,
            appVersion = read.appVersion,
            schemaVersion = read.schemaVersion,
            tableCounts = read.tableCounts,
            tasks = aliveTasks,
            alive = aliveTasks - done,
            done = done,
            deleted = 0,
            projects = read.tables["todo_projects"].orEmpty().count { it.long("is_deleted") != 1L },
            labels = read.tables["todo_labels"].orEmpty().count { it.long("is_deleted") != 1L },
            templates = read.tables["todo_templates"].orEmpty().count { it.long("is_deleted") != 1L },
            savedFilters = read.tables["todo_saved_filters"].orEmpty().count { it.long("is_deleted") != 1L },
            attachments = read.tables["todo_task_attachments"].orEmpty().count { it.long("is_deleted") != 1L },
            sampleTasks = sample,
        )
    }

    /**
     * 把 OFS2 备份映射为 CMP 快照；扩展帧存在时直接还原（含附件/回收站/设置），
     * 否则按 11 表映射（Flutter 备份没有删除墓碑与附件二进制，符合 core 语义）。
     */
    fun toOrbitData(
        read: CoreBackupRead,
        current: OrbitData,
    ): OrbitData {
        read.extension?.let { return it }
        val projectRows = read.tables["todo_projects"].orEmpty()
        val taskRows = read.tables["todo_tasks"].orEmpty()
        val subtaskRows = read.tables["todo_subtasks"].orEmpty()
        val labelRows = read.tables["todo_labels"].orEmpty()
        val taskLabelRows = read.tables["todo_task_labels"].orEmpty()
        val commentRows = read.tables["todo_comments"].orEmpty()
        val relationRows = read.tables["todo_task_relations"].orEmpty()
        val reminderRows = read.tables["todo_reminders"].orEmpty()
        val filterRows = read.tables["todo_saved_filters"].orEmpty()
        val templateRows = read.tables["todo_templates"].orEmpty()

        val projectUuidToId = projectRows.associate { (it.str("uuid").orEmpty()) to (it.long("id") ?: 0L) }
        val projects =
            projectRows.map { row ->
                val deleted = row.long("is_deleted") == 1L
                Project(
                    id = row.long("id") ?: 0L,
                    uuid = row.str("uuid").orEmpty(),
                    title = row.str("title").orEmpty(),
                    description = row.str("description"),
                    hexColor = row.str("hex_color") ?: "#3B82F6",
                    sortOrder = (row.double("sort_order") ?: 0.0).roundToInt(),
                    parentId = row.str("parent_uuid")?.let { projectUuidToId[it] },
                    archived = row.long("is_archived") == 1L,
                    reviewIntervalDays = row.long("review_interval_days")?.toInt(),
                    reviewLastAt = msToDay(row.long("review_last_at")),
                    reviewSnoozeUntil = msToDay(row.long("review_snooze_until")),
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                )
            }
        val labels =
            labelRows.map { row ->
                val deleted = row.long("is_deleted") == 1L
                Label(
                    id = row.long("id") ?: 0L,
                    title = row.str("title").orEmpty(),
                    hexColor = row.str("hex_color") ?: "#6B7280",
                    uuid = row.str("uuid").orEmpty().ifBlank { "label-${row.long("id") ?: 0L}" },
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                )
            }
        val labelIds = labels.map { it.id }.toSet()

        val labelsByTask = mutableMapOf<Long, MutableList<Long>>()
        for (row in taskLabelRows) {
            if (row.long("is_deleted") == 1L) continue
            val taskId = row.long("task_id") ?: continue
            val labelId = row.long("label_id") ?: continue
            if (labelId !in labelIds) continue
            labelsByTask.getOrPut(taskId) { mutableListOf() }.add(labelId)
        }
        val subtaskUuidToId = subtaskRows.associate { (it.str("uuid").orEmpty()) to (it.long("id") ?: 0L) }
        val subtasksByTask = mutableMapOf<Long, MutableList<Subtask>>()
        for (row in subtaskRows) {
            if (row.long("is_deleted") == 1L) continue
            val taskId = row.long("task_id") ?: continue
            subtasksByTask.getOrPut(taskId) { mutableListOf() }.add(
                Subtask(
                    id = row.long("id") ?: 0L,
                    title = row.str("title").orEmpty(),
                    done = row.long("done") == 1L,
                    position = (row.double("position") ?: 0.0).roundToInt(),
                    parentId = row.str("parent_uuid")?.let { subtaskUuidToId[it] },
                ),
            )
        }
        val commentsByTask = mutableMapOf<Long, MutableList<Comment>>()
        for (row in commentRows) {
            if (row.long("is_deleted") == 1L) continue
            val taskId = row.long("task_id") ?: continue
            commentsByTask.getOrPut(taskId) { mutableListOf() }.add(
                Comment(
                    id = row.long("id") ?: 0L,
                    content = row.str("content").orEmpty(),
                    createdAt = row.long("created_at") ?: 0L,
                ),
            )
        }
        val remindersByTask = mutableMapOf<Long, MutableList<Reminder>>()
        for (row in reminderRows) {
            if (row.long("is_deleted") == 1L) continue
            val taskId = row.long("task_id") ?: continue
            remindersByTask.getOrPut(taskId) { mutableListOf() }.add(
                Reminder(
                    id = row.long("id") ?: 0L,
                    remindAt = row.long("remind_at") ?: 0L,
                    intervalMs = row.long("constant_interval_ms") ?: 300_000L,
                    isConstant = row.long("is_constant") == 1L,
                    title = null,
                    notified = false,
                ),
            )
        }
        val tasks =
            taskRows.map { row ->
                val done = row.long("done") == 1L
                val status =
                    when (row.str("status")?.lowercase()) {
                        "done" -> TaskStatus.DONE
                        "doing" -> TaskStatus.DOING
                        else -> if (done) TaskStatus.DONE else TaskStatus.PENDING
                    }
                val due = splitMs(row.long("due_date"))
                val start = splitMs(row.long("start_date"))
                val repeatMode = (row.long("repeat_mode") ?: 0L).toInt()
                val repeatAfter = (row.long("repeat_after") ?: 0L).toInt()
                val endType = (row.long("repeat_end_type") ?: 0L).toInt()
                val rawEndParam = row.long("repeat_end_param") ?: 0L
                val endParam =
                    if (endType == 1 && rawEndParam > 100_000L) {
                        msToDay(rawEndParam) ?: 0
                    } else {
                        rawEndParam.toInt()
                    }
                val deleted = row.long("is_deleted") == 1L
                val taskId = row.long("id") ?: 0L
                Task(
                    id = taskId,
                    uuid = row.str("uuid").orEmpty().ifBlank { "task-$taskId" },
                    title = row.str("title").orEmpty(),
                    description = row.str("description"),
                    projectId = row.long("project_id"),
                    priority = (row.long("priority") ?: 0L).toInt(),
                    status = status,
                    doneAt = msToDay(row.long("done_at")),
                    doneAtMs = row.long("done_at"),
                    dueDate = due.first,
                    dueTime = due.second,
                    startDate = start.first,
                    startTime = start.second,
                    repeatDays = if (repeatMode == 0) repeatAfter else 0,
                    repeatWeekdays = (row.long("repeat_weekdays") ?: 0L).toInt(),
                    repeatFromDone = row.long("repeat_from_done") == 1L,
                    repeatMode = repeatMode,
                    repeatAfter = if (repeatMode != 0) repeatAfter.coerceAtLeast(1) else 1,
                    repeatEndType = endType,
                    repeatEndParam = endParam,
                    repeatMonthMode = (row.long("repeat_month_mode") ?: 0L).toInt(),
                    repeatNthWeek = (row.long("repeat_nth_week") ?: 0L).toInt(),
                    percentDone = (row.double("percent_done") ?: 0.0).roundToInt().coerceIn(0, 100),
                    position = (row.double("position") ?: 0.0).roundToInt(),
                    favorite = row.long("is_favorite") == 1L,
                    myDayDate = msToDay(row.long("my_day_date")),
                    durationMinutes = row.long("duration_minutes")?.toInt(),
                    labelIds = labelsByTask[taskId].orEmpty().toList(),
                    subtasks = subtasksByTask[taskId].orEmpty().sortedBy { it.position },
                    comments = commentsByTask[taskId].orEmpty().toList(),
                    reminders = remindersByTask[taskId].orEmpty().toList(),
                    attachments = emptyList(),
                    activities = emptyList(),
                    createdAt = msToDay(row.long("created_at")) ?: 0,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                )
            }
        val taskIds = tasks.map { it.id }.toSet()
        val relations =
            relationRows.mapNotNull { row ->
                val taskId = row.long("task_id") ?: return@mapNotNull null
                val otherId = row.long("other_task_id") ?: return@mapNotNull null
                if (taskId !in taskIds || otherId !in taskIds) return@mapNotNull null
                val deleted = row.long("is_deleted") == 1L
                TaskRelation(
                    id = row.long("id") ?: 0L,
                    uuid = row.str("uuid").orEmpty().ifBlank { "relation-${row.long("id") ?: 0L}" },
                    taskId = taskId,
                    otherTaskId = otherId,
                    relationType = row.str("relation_type") ?: "relates_to",
                    createdAt = msToDay(row.long("created_at")) ?: 0,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                )
            }
        val savedFilters =
            filterRows.map { row ->
                val deleted = row.long("is_deleted") == 1L
                val cond = runCatching { json.parseToJsonElement(row.str("conditions").orEmpty()) as? JsonObject }.getOrNull()
                SavedFilter(
                    id = row.long("id") ?: 0L,
                    name = row.str("name").orEmpty(),
                    conditions = decodeCoreConditions(cond),
                    uuid = row.str("uuid").orEmpty().ifBlank { "filter-${row.long("id") ?: 0L}" },
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                )
            }
        val templates =
            templateRows.map { row ->
                val deleted = row.long("is_deleted") == 1L
                val payload = runCatching { json.parseToJsonElement(row.str("payload").orEmpty()) as? JsonObject }.getOrNull()
                val subtasks =
                    (payload?.get("subtasks") as? JsonArray)
                        ?.mapNotNull { runCatching { it.jsonPrimitive.content }.getOrNull() }
                        .orEmpty()
                TaskTemplate(
                    id = row.long("id") ?: 0L,
                    name = row.str("name").orEmpty(),
                    title = payload?.str("title").orEmpty(),
                    priority = payload?.long("priority")?.toInt(),
                    projectId = null,
                    labelIds = emptyList(),
                    dueOffsetDays = payload?.long("due_offset_days")?.toInt(),
                    subtaskTitles = subtasks,
                    notes = payload?.str("notes"),
                    uuid = row.str("uuid").orEmpty().ifBlank { "template-${row.long("id") ?: 0L}" },
                    deletedAt = if (deleted) msToDay(row.long("deleted_at")) ?: msToDay(row.long("updated_at")) else null,
                    updatedAt = msToDay(row.long("updated_at")) ?: 0,
                )
            }
        var maxId = 0L

        fun bump(ids: List<Long>) {
            ids.forEach { if (it > maxId) maxId = it }
        }
        bump(tasks.map { it.id })
        bump(projects.map { it.id })
        bump(labels.map { it.id })
        bump(templates.map { it.id })
        bump(savedFilters.map { it.id })
        bump(relations.map { it.id })
        bump(subtaskRows.mapNotNull { it.long("id") })
        bump(commentRows.mapNotNull { it.long("id") })
        bump(reminderRows.mapNotNull { it.long("id") })
        bump(read.tables["todo_task_attachments"].orEmpty().mapNotNull { it.long("id") })
        return OrbitData(
            tasks = tasks,
            projects = projects,
            labels = labels,
            templates = templates,
            settings = current.settings,
            savedFilters = savedFilters,
            holidays = current.holidays,
            notificationLog = current.notificationLog,
            syncConflicts = current.syncConflicts,
            relations = relations,
            nextId = maxId + 1,
        )
    }

    // ── 11 表映射（CMP → core 行） ─────────────────────────────

    private fun buildCoreTables(data: OrbitData): Map<String, List<JsonObject>> {
        val aliveProjects = data.projects.filter { it.deletedAt == null }
        val aliveProjectIds = aliveProjects.map { it.id }.toSet()
        val projectsById = data.projects.associateBy { it.id }
        val aliveTasks = data.tasks.filter { it.deletedAt == null }
        val aliveLabels = data.labels.filter { it.deletedAt == null }
        val aliveLabelIds = aliveLabels.map { it.id }.toSet()
        val labelsById = data.labels.associateBy { it.id }
        val projectRows =
            aliveProjects.map { p ->
                buildJsonObject {
                    put("id", p.id)
                    put("uuid", p.uuid.ifBlank { "project-${p.id}" })
                    put("title", p.title)
                    putStr("description", p.description)
                    put("hex_color", p.hexColor)
                    put("sort_order", p.sortOrder.toDouble())
                    put("is_archived", if (p.archived) 1 else 0)
                    put("is_deleted", 0)
                    putLong("created_at", dayToMs(p.updatedAt) ?: 0L)
                    putLong("updated_at", dayToMs(p.updatedAt) ?: 0L)
                    put("deleted_at", JsonNull)
                    put("version", 1)
                    putStr("parent_uuid", p.parentId?.let { projectsById[it]?.uuid?.ifBlank { "project-$it" } })
                    putLong("review_interval_days", p.reviewIntervalDays?.toLong())
                    putLong("review_last_at", dayToMs(p.reviewLastAt))
                    putLong("review_snooze_until", dayToMs(p.reviewSnoozeUntil))
                }
            }
        val taskRows =
            aliveTasks.map { t ->
                val repeatAfter =
                    if (t.repeatMode != 0) t.repeatAfter.coerceAtLeast(1) else t.repeatDays.coerceAtLeast(0)
                val endParam =
                    if (t.repeatEndType == 1) dayToMs(t.repeatEndParam) ?: 0L else t.repeatEndParam.toLong()
                buildJsonObject {
                    put("id", t.id)
                    put("uuid", t.uuid.ifBlank { "task-${t.id}" })
                    put("title", t.title)
                    putStr("description", t.description)
                    putLong("project_id", t.projectId?.takeIf { it in aliveProjectIds })
                    put("priority", t.priority)
                    put("status", t.status.name.lowercase())
                    put("done", if (t.done) 1 else 0)
                    putLong("done_at", t.doneAtMs ?: dayToMs(t.doneAt))
                    putLong("due_date", dayAndTimeToMs(t.dueDate, t.dueTime))
                    putLong("start_date", dayAndTimeToMs(t.startDate, t.startTime))
                    put("repeat_after", repeatAfter)
                    put("repeat_mode", t.repeatMode)
                    put("repeat_weekdays", t.repeatWeekdays)
                    put("repeat_end_type", t.repeatEndType)
                    put("repeat_end_param", endParam)
                    put("repeat_from_done", if (t.repeatFromDone) 1 else 0)
                    put("percent_done", t.percentDone.toDouble())
                    put("position", t.position.toDouble())
                    put("is_favorite", if (t.favorite) 1 else 0)
                    putLong("my_day_date", dayToMs(t.myDayDate))
                    put("is_deleted", 0)
                    putLong("created_at", dayToMs(t.createdAt) ?: 0L)
                    putLong("updated_at", dayToMs(t.updatedAt) ?: 0L)
                    put("deleted_at", JsonNull)
                    put("version", 1)
                    putLong("duration_minutes", t.durationMinutes?.toLong())
                    put("repeat_month_mode", t.repeatMonthMode)
                    put("repeat_nth_week", t.repeatNthWeek)
                }
            }
        var subSeq = 1L
        val subtaskRows = mutableListOf<JsonObject>()
        for (task in aliveTasks) {
            val byId = task.subtasks.associateBy { it.id }
            for (s in task.subtasks) {
                val rowId = subSeq++
                val subUuid = "subtask-${task.uuid.ifBlank { "task-${task.id}" }}-${s.id}"
                subtaskRows +=
                    buildJsonObject {
                        put("id", rowId)
                        put("uuid", subUuid)
                        put("task_id", task.id)
                        put("title", s.title)
                        put("done", if (s.done) 1 else 0)
                        putLong("done_at", if (s.done) dayToMs(task.doneAt) else null)
                        put("position", s.position.toDouble())
                        put("is_deleted", 0)
                        putLong("created_at", dayToMs(task.createdAt) ?: 0L)
                        putLong("updated_at", dayToMs(task.updatedAt) ?: 0L)
                        put("deleted_at", JsonNull)
                        put("version", 1)
                        val parentUuid =
                            s.parentId?.let { pid ->
                                byId[pid]?.let { "subtask-${task.uuid.ifBlank { "task-${task.id}" }}-${it.id}" }
                            }
                        putStr("parent_uuid", parentUuid)
                    }
            }
        }
        val labelRows =
            aliveLabels.map { l ->
                val updated = dayToMs(l.updatedAt) ?: 0L
                buildJsonObject {
                    put("id", l.id)
                    put("uuid", l.uuid.ifBlank { "label-${l.id}" })
                    put("title", l.title)
                    put("hex_color", l.hexColor)
                    put("is_deleted", 0)
                    put("created_at", updated)
                    put("updated_at", updated)
                    put("deleted_at", JsonNull)
                    put("version", 1)
                }
            }
        var tlSeq = 1L
        val taskLabelRows = mutableListOf<JsonObject>()
        for (task in aliveTasks) {
            val updated = dayToMs(task.updatedAt) ?: 0L
            for (labelId in task.labelIds.distinct()) {
                if (labelId !in aliveLabelIds) continue
                val label = labelsById[labelId] ?: continue
                taskLabelRows +=
                    buildJsonObject {
                        put("id", tlSeq++)
                        put("uuid", "tl-${task.uuid.ifBlank { "task-${task.id}" }}-${label.uuid.ifBlank { "label-${label.id}" }}")
                        put("task_id", task.id)
                        put("label_id", labelId)
                        put("is_deleted", 0)
                        put("created_at", updated)
                        put("updated_at", updated)
                        put("deleted_at", JsonNull)
                        put("version", 1)
                    }
            }
        }
        var commentSeq = 1L
        val commentRows = mutableListOf<JsonObject>()
        for (task in aliveTasks) {
            for (c in task.comments) {
                commentRows +=
                    buildJsonObject {
                        put("id", commentSeq++)
                        put("uuid", "comment-${task.uuid.ifBlank { "task-${task.id}" }}-${c.id}")
                        put("task_id", task.id)
                        put("content", c.content)
                        put("is_deleted", 0)
                        put("created_at", c.createdAt)
                        put("updated_at", c.createdAt)
                        put("deleted_at", JsonNull)
                        put("version", 1)
                    }
            }
        }
        var relSeq = 1L
        val aliveTaskIds = aliveTasks.map { it.id }.toSet()
        val relationRows =
            data.relations
                .filter { it.deletedAt == null && it.taskId in aliveTaskIds && it.otherTaskId in aliveTaskIds }
                .map { r ->
                    buildJsonObject {
                        put("id", relSeq++)
                        put("uuid", r.uuid.ifBlank { "relation-${r.id}" })
                        put("task_id", r.taskId)
                        put("other_task_id", r.otherTaskId)
                        put("relation_type", r.relationType)
                        put("is_deleted", 0)
                        putLong("created_at", dayToMs(r.createdAt) ?: 0L)
                        putLong("updated_at", dayToMs(r.updatedAt) ?: 0L)
                        put("deleted_at", JsonNull)
                        put("version", 1)
                    }
                }
        var remSeq = 1L
        val reminderRows = mutableListOf<JsonObject>()
        for (task in aliveTasks) {
            val updated = dayToMs(task.updatedAt) ?: 0L
            for (r in task.reminders) {
                reminderRows +=
                    buildJsonObject {
                        put("id", remSeq++)
                        put("uuid", "reminder-${task.uuid.ifBlank { "task-${task.id}" }}-${r.id}")
                        put("task_id", task.id)
                        put("remind_at", r.remindAt)
                        put("is_constant", if (r.isConstant) 1 else 0)
                        put("constant_interval_ms", (r.intervalMs ?: 300_000L).coerceIn(60_000L, 86_400_000L))
                        put("is_deleted", 0)
                        put("created_at", updated)
                        put("updated_at", updated)
                        put("deleted_at", JsonNull)
                        put("version", 1)
                    }
            }
        }
        val filterRows =
            data.savedFilters.filter { it.deletedAt == null }.mapIndexed { index, f ->
                val updated = dayToMs(f.updatedAt) ?: 0L
                buildJsonObject {
                    put("id", f.id)
                    put("uuid", f.uuid.ifBlank { "filter-${f.id}" })
                    put("name", f.name)
                    put("conditions", encodeCoreConditions(f.conditions).toString())
                    put("sort_order", index.toLong())
                    put("is_deleted", 0)
                    put("created_at", updated)
                    put("updated_at", updated)
                    put("deleted_at", JsonNull)
                    put("version", 1)
                }
            }
        val templateRows =
            data.templates.filter { it.deletedAt == null }.mapIndexed { index, t ->
                val updated = dayToMs(t.updatedAt) ?: 0L
                buildJsonObject {
                    put("id", t.id)
                    put("uuid", t.uuid.ifBlank { "template-${t.id}" })
                    put("name", t.name)
                    put("payload", encodeCoreTemplatePayload(t).toString())
                    put("sort_order", index.toLong())
                    put("is_deleted", 0)
                    put("created_at", updated)
                    put("updated_at", updated)
                    put("deleted_at", JsonNull)
                    put("version", 1)
                }
            }
        return linkedMapOf(
            "todo_projects" to projectRows,
            "todo_tasks" to taskRows,
            "todo_subtasks" to subtaskRows,
            "todo_labels" to labelRows,
            "todo_task_labels" to taskLabelRows,
            "todo_comments" to commentRows,
            "todo_task_relations" to relationRows,
            "todo_reminders" to reminderRows,
            // core 全量备份不携带附件二进制/元数据（附件走独立同步通道）；CMP 扩展帧负责无损保留。
            "todo_task_attachments" to emptyList(),
            "todo_saved_filters" to filterRows,
            "todo_templates" to templateRows,
        )
    }

    private fun encodeCoreConditions(c: TaskFilterConditions): JsonObject =
        buildJsonObject {
            if (c.statuses.size == 1) {
                put(
                    "status",
                    c.statuses
                        .first()
                        .name
                        .lowercase(),
                )
            }
            if (c.priorityMin > 0) put("priority_min", c.priorityMin)
            if (c.projectIds.isNotEmpty()) putJsonArray("project_ids") { c.projectIds.forEach { add(it) } }
            if (c.labelIds.isNotEmpty()) putJsonArray("label_ids") { c.labelIds.forEach { add(it) } }
            c.dueWithinDays?.let { put("due_within_days", it) }
            if (c.dueOverdue) put("due_overdue", true)
            if (c.favoriteOnly) put("favorite_only", true)
            c.dueFromMs?.let { put("due_from", it) }
            c.dueUntilMs?.let { put("due_until", it) }
            c.createdFromMs?.let { put("created_from", it) }
            c.doneFromMs?.let { put("done_from", it) }
            c.hasReminder?.let { put("has_reminder", it) }
            c.hasAttachment?.let { put("has_attachment", it) }
            c.hasOpenSubtask?.let { put("has_open_subtask", it) }
        }

    private fun decodeCoreConditions(obj: JsonObject?): TaskFilterConditions {
        if (obj == null) return TaskFilterConditions()
        val status =
            when (obj.str("status")?.lowercase()) {
                "pending" -> setOf(TaskStatus.PENDING)
                "doing" -> setOf(TaskStatus.DOING)
                "done" -> setOf(TaskStatus.DONE)
                else -> emptySet()
            }

        fun ids(key: String): Set<Long> =
            (obj[key] as? JsonArray)?.mapNotNull { it.jsonPrimitive.content.toLongOrNull() }?.toSet().orEmpty()
        return TaskFilterConditions(
            statuses = status,
            priorityMin = obj.long("priority_min")?.toInt() ?: 0,
            projectIds = ids("project_ids"),
            labelIds = ids("label_ids"),
            favoriteOnly = obj.bool("favorite_only") == true,
            dueOverdue = obj.bool("due_overdue") == true,
            dueWithinDays = obj.long("due_within_days")?.toInt(),
            dueFromMs = obj.long("due_from"),
            dueUntilMs = obj.long("due_until"),
            createdFromMs = obj.long("created_from"),
            doneFromMs = obj.long("done_from"),
            hasReminder = obj.bool("has_reminder"),
            hasAttachment = obj.bool("has_attachment"),
            hasOpenSubtask = obj.bool("has_open_subtask"),
        )
    }

    private fun encodeCoreTemplatePayload(t: TaskTemplate): JsonObject =
        buildJsonObject {
            if (t.title.isNotBlank()) put("title", t.title)
            t.notes?.let { put("notes", it) }
            t.priority?.let { put("priority", it) }
            t.dueOffsetDays?.let { put("due_offset_days", it) }
            if (t.subtaskTitles.isNotEmpty()) {
                putJsonArray("subtasks") { t.subtaskTitles.forEach { add(it) } }
            }
        }

    // ── 时间与 JSON 辅助 ─────────────────────────────────────

    private fun dayToMs(day: Int?): Long? = day?.let { epochDayStartMillis(it) }

    private fun msToDay(ms: Long?): Int? = ms?.let { epochDayOfMillis(it) }

    private fun dayAndTimeToMs(
        day: Int?,
        minutes: Int?,
    ): Long? = day?.let { epochDayStartMillis(it) + (minutes ?: 0).coerceIn(0, 1439) * 60_000L }

    private fun splitMs(ms: Long?): Pair<Int?, Int?> {
        if (ms == null) return null to null
        val day = epochDayOfMillis(ms)
        val minute = ((ms - epochDayStartMillis(day)) / 60_000L).toInt().coerceIn(0, 1439)
        return day to minute.takeIf { it != 0 }
    }

    /** epoch 毫秒 → RFC3339 UTC（`YYYY-MM-DDTHH:MM:SSZ`）；纯整数算法，避免平台时钟 API 依赖。 */
    private fun isoUtc(ms: Long): String {
        val totalSec = ms / 1000L
        val days = if (totalSec >= 0) totalSec / 86_400L else (totalSec - 86_399L) / 86_400L
        val secOfDay = (totalSec - days * 86_400L).toInt()
        val z = days + 719_468L
        val era = (if (z >= 0) z else z - 146_096L) / 146_097L
        val doe = z - era * 146_097L
        val yoe = (doe - doe / 1460L + doe / 36_524L - doe / 146_096L) / 365L
        val y = yoe + era * 400L
        val doy = doe - (365L * yoe + yoe / 4L - yoe / 100L)
        val mp = (5L * doy + 2L) / 153L
        val d = doy - (153L * mp + 2L) / 5L + 1L
        val m = mp + if (mp < 10L) 3L else -9L
        val year = y + if (m <= 2L) 1L else 0L
        val hh = secOfDay / 3600
        val mm = (secOfDay % 3600) / 60
        val ss = secOfDay % 60

        fun p2(v: Int) = v.toString().padStart(2, '0')

        fun p4(v: Long) = v.toString().padStart(4, '0')
        return "${p4(year)}-${p2(m.toInt())}-${p2(d.toInt())}T${p2(hh)}:${p2(mm)}:${p2(ss)}Z"
    }

    private fun parseObject(
        bytes: ByteArray,
        what: String,
    ): JsonObject {
        val text = bytes.decodeToString().trim()
        val elem =
            runCatching { json.parseToJsonElement(text) }.getOrElse {
                throw BackupFormatException("$what 不是合法 JSON")
            }
        return elem as? JsonObject ?: throw BackupFormatException("$what 不是 JSON 对象")
    }

    private fun JsonObject.str(key: String): String? = (this[key] as? JsonPrimitive)?.takeIf { it !is JsonNull && it.isString }?.content

    private fun JsonObject.long(key: String): Long? {
        val p = this[key] as? JsonPrimitive ?: return null
        if (p is JsonNull) return null
        return p.content.toLongOrNull() ?: p.content.toDoubleOrNull()?.toLong()
    }

    private fun JsonObject.double(key: String): Double? {
        val p = this[key] as? JsonPrimitive ?: return null
        if (p is JsonNull) return null
        return p.content.toDoubleOrNull()
    }

    private fun JsonObject.bool(key: String): Boolean? = (this[key] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.booleanOrNull

    private fun JsonObjectBuilder.putStr(
        key: String,
        value: String?,
    ) {
        if (value == null) put(key, JsonNull) else put(key, value)
    }

    private fun JsonObjectBuilder.putLong(
        key: String,
        value: Long?,
    ) {
        if (value == null) put(key, JsonNull) else put(key, value)
    }

    // ── OFS2 帧读写 ───────────────────────────────────────────

    private class FrameWriter(
        password: String,
        salt: ByteArray,
        private val nonceBase: ByteArray,
        iterations: Int,
        private val framePlainMax: Int,
    ) {
        private val key = OrbitCrypto.deriveKey(password, salt, iterations)
        private val out = ByteSink()
        private val pending = ByteSink()
        private var seq = 0L

        init {
            out.write(MAGIC.encodeToByteArray())
            out.writeU32(HEADER_LEN.toLong())
            out.write(salt)
            out.write(nonceBase)
            out.writeU32(iterations.toLong())
            out.writeU32(framePlainMax.toLong())
        }

        fun write(data: ByteArray) {
            var offset = 0
            while (offset < data.size) {
                val room = framePlainMax - pending.size
                val take = minOf(room, data.size - offset)
                pending.write(data, offset, take)
                offset += take
                if (pending.size >= framePlainMax) flushFrame()
            }
        }

        fun writeAndFlush(data: ByteArray) {
            write(data)
            flushFrame()
        }

        fun flushFrame() {
            if (pending.size == 0) return
            val plain = pending.toByteArray()
            pending.reset()
            val seqBytes = u64(seq)
            val nonce = nonceBase.copyOf()
            for (i in 0 until 8) nonce[4 + i] = (nonce[4 + i].toInt() xor seqBytes[i].toInt()).toByte()
            val aad = MAGIC.encodeToByteArray() + seqBytes
            val ct = OrbitCrypto.encryptAad(key, plain, nonce, aad)
            out.writeU64(seq)
            out.writeU32(ct.size.toLong())
            out.write(ct)
            seq++
        }

        fun finish(): ByteArray {
            flushFrame()
            return out.toByteArray()
        }
    }

    private class FrameReader(
        private val bytes: ByteArray,
        password: String,
    ) {
        private var pos = 0
        private val size = bytes.size
        private val key: ByteArray
        private val nonceBase: ByteArray
        private val framePlainMax: Int
        private var expectedSeq = 0L

        init {
            if (size < 8) throw BackupFormatException("不是有效的 .orfullsync 备份")
            if (!isCoreBackup(bytes)) throw BackupFormatException("不是有效的 .orfullsync 备份")
            pos = 4
            val headerLen = readU32().toInt()
            if (headerLen != HEADER_LEN) throw BackupFormatException("v2 header 长度错误：$headerLen")
            val header = readBytes(headerLen)
            val salt = header.copyOfRange(0, 16)
            nonceBase = header.copyOfRange(16, 28)
            val iterations = beU32(header, 28)
            val frameMax = beU32(header, 32)
            if (iterations < MIN_ITERATIONS) {
                throw BackupFormatException("备份文件头声明的 PBKDF2 迭代次数 $iterations 低于下限 $MIN_ITERATIONS，拒绝派生")
            }
            if (frameMax <= 0L || frameMax > MAX_FRAME_PLAIN) {
                throw BackupFormatException("v2 帧上限异常：$frameMax")
            }
            framePlainMax = frameMax.toInt()
            key = OrbitCrypto.deriveKey(password, salt, iterations.toInt())
        }

        fun nextFrame(): ByteArray? {
            if (pos == size) return null
            if (size - pos < 12) throw BackupFormatException("备份文件被截断")
            val seq = readU64()
            if (seq != expectedSeq) {
                throw BackupFormatException("v2 帧序号不连续：期望 $expectedSeq，实际 $seq")
            }
            val ctLen = readU32()
            if (ctLen > framePlainMax.toLong() + TAG_LEN) {
                throw BackupFormatException("v2 帧密文超上限：$ctLen")
            }
            if (ctLen > (size - pos).toLong()) throw BackupFormatException("备份文件被截断")
            val ct = readBytes(ctLen.toInt())
            val seqBytes = u64(seq)
            val nonce = nonceBase.copyOf()
            for (i in 0 until 8) nonce[4 + i] = (nonce[4 + i].toInt() xor seqBytes[i].toInt()).toByte()
            val aad = MAGIC.encodeToByteArray() + seqBytes
            val plain =
                runCatching { OrbitCrypto.decryptAad(key, ct, nonce, aad) }.getOrElse {
                    throw BackupFormatException("同步密码错误或备份文件损坏")
                }
            expectedSeq++
            return plain
        }

        private fun readU32(): Long {
            val b0 = bytes[pos].toLong() and 0xff
            val b1 = bytes[pos + 1].toLong() and 0xff
            val b2 = bytes[pos + 2].toLong() and 0xff
            val b3 = bytes[pos + 3].toLong() and 0xff
            pos += 4
            return (b0 shl 24) or (b1 shl 16) or (b2 shl 8) or b3
        }

        private fun readU64(): Long {
            val hi = readU32()
            val lo = readU32()
            return (hi shl 32) or lo
        }

        private fun readBytes(n: Int): ByteArray {
            val out = bytes.copyOfRange(pos, pos + n)
            pos += n
            return out
        }
    }

    private fun beU32(
        bytes: ByteArray,
        offset: Int,
    ): Long =
        ((bytes[offset].toLong() and 0xff) shl 24) or
            ((bytes[offset + 1].toLong() and 0xff) shl 16) or
            ((bytes[offset + 2].toLong() and 0xff) shl 8) or
            (bytes[offset + 3].toLong() and 0xff)

    private fun u64(value: Long): ByteArray =
        byteArrayOf(
            (value ushr 56).toByte(),
            (value ushr 48).toByte(),
            (value ushr 40).toByte(),
            (value ushr 32).toByte(),
            (value ushr 24).toByte(),
            (value ushr 16).toByte(),
            (value ushr 8).toByte(),
            value.toByte(),
        )

    private class ByteSink(
        initial: Int = 256,
    ) {
        private var buf = ByteArray(initial)
        var size = 0
            private set

        private fun ensure(extra: Int) {
            val need = size + extra
            if (need <= buf.size) return
            var cap = buf.size.coerceAtLeast(16)
            while (cap < need) cap *= 2
            buf = buf.copyOf(cap)
        }

        fun write(bytes: ByteArray) = write(bytes, 0, bytes.size)

        fun write(
            bytes: ByteArray,
            offset: Int,
            count: Int,
        ) {
            ensure(count)
            bytes.copyInto(buf, size, offset, offset + count)
            size += count
        }

        fun writeU32(value: Long) {
            ensure(4)
            buf[size++] = (value ushr 24).toByte()
            buf[size++] = (value ushr 16).toByte()
            buf[size++] = (value ushr 8).toByte()
            buf[size++] = value.toByte()
        }

        fun writeU64(value: Long) = write(u64(value))

        fun reset() {
            size = 0
        }

        fun toByteArray(): ByteArray = buf.copyOf(size)

        fun containsLineBreak(): Boolean {
            for (i in 0 until size) {
                if (buf[i] == '\n'.code.toByte()) return true
            }
            return false
        }

        /** 取出全部完整行（以 `\n` 分隔）并保留未完成尾巴；空行跳过。 */
        fun drainLines(onLine: (ByteArray) -> Unit) {
            var start = 0
            for (i in 0 until size) {
                if (buf[i] != '\n'.code.toByte()) continue
                if (i > start) onLine(buf.copyOfRange(start, i))
                start = i + 1
            }
            if (start > 0) {
                val remaining = size - start
                if (remaining > 0) buf.copyInto(buf, 0, start, size)
                size = remaining
            }
        }
    }
}

data class CoreBackupSummary(
    val createdAt: Long,
    val sourceDevice: String,
    val appVersion: String,
    val schemaVersion: Int,
    val tableCounts: Map<String, Int>,
    val tasks: Int,
    val alive: Int,
    val done: Int,
    val deleted: Int,
    val projects: Int,
    val labels: Int,
    val templates: Int,
    val savedFilters: Int,
    val attachments: Int,
    val sampleTasks: List<BackupSampleTask>,
)
