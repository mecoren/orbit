package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.data.model.Activity
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.HolidayEntry
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.NotificationLogEntry
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** 日志帧与快照内部格式版本。 */
internal const val ORBIT_SNAPSHOT_V2 = "orbit-cmp-snapshot-v2"
internal const val ORBIT_JOURNAL_VERSION = 2
internal const val ORBIT_JOURNAL_LEGACY_VERSION = 1
internal const val ORBIT_JOURNAL_AAD_PREFIX = "orbit-cmp-journal-v"

private fun aadPrefix(version: Int): String = "$ORBIT_JOURNAL_AAD_PREFIX$version:"

/** 活动流有界长度（与 OrbitRepository.MAX_TASK_ACTIVITIES 一致）。 */
private const val JOURNAL_MAX_ACTIVITIES = 100

/** 超过任一阈值即压缩成完整快照，避免日志无限增长。 */
internal const val ORBIT_JOURNAL_MAX_FRAMES = 64
internal const val ORBIT_JOURNAL_MAX_BYTES = 256 * 1024
internal const val ORBIT_DELTA_MAX_BYTES = 64 * 1024

/**
 * 有序实体列表的增量操作。
 *
 * `update` 按 id 原地替换；`prepend` / `append` 只在列表首尾增删（覆盖新建/删除），
 * 其余顺序变更由 [IncrementalJournal.diff] 返回 null 走整库快照兜底，保证重建结果
 * 与内存快照逐项一致。
 */
@Serializable
internal data class IdListDelta<T>(
    val update: List<T> = emptyList(),
    val prepend: List<T> = emptyList(),
    val append: List<T> = emptyList(),
    val remove: List<Long> = emptyList(),
)

@Serializable
internal data class BatchDoneDelta(
    /** base64(varint 差值编码) 的 id 集合，仅含可套用统一完成/恢复补丁的任务。 */
    val ids: String,
    val done: Boolean,
    val doneAt: Int? = null,
    val doneAtMs: Long? = null,
    val updatedAt: Long,
    val activity: Activity,
    /** 不符合统一模式的任务（如重复任务，含 rollover 活动）以全量实体携带。 */
    val special: List<Task> = emptyList(),
    /** 重复任务派生的下一实例（原列表尾部追加）。 */
    val spawned: List<Task> = emptyList(),
)

@Serializable
internal data class TaskFieldOverride(
    val id: Long,
    val fields: JsonObject,
)

@Serializable
internal data class BatchTaskFieldsDelta(
    val ids: String,
    /** 所有变更任务共享的字段变化（如批量改优先级/改期/移项目）。 */
    val fields: JsonObject = JsonObject(emptyMap()),
    /** 并非所有任务一致的字段变化（如批量加标签）。 */
    val overrides: List<TaskFieldOverride> = emptyList(),
)

@Serializable
internal data class OrbitDelta(
    val tasks: IdListDelta<Task>? = null,
    val projects: IdListDelta<Project>? = null,
    val labels: IdListDelta<Label>? = null,
    val templates: IdListDelta<TaskTemplate>? = null,
    val savedFilters: IdListDelta<SavedFilter>? = null,
    val settings: AppSettings? = null,
    val holidays: List<HolidayEntry>? = null,
    val notificationLog: List<NotificationLogEntry>? = null,
    val syncConflicts: List<SyncConflict>? = null,
    val relations: List<TaskRelation>? = null,
    val nextId: Long? = null,
    val batchDone: BatchDoneDelta? = null,
    val batchFields: BatchTaskFieldsDelta? = null,
) {
    fun isEmpty(): Boolean =
        tasks == null &&
            projects == null &&
            labels == null &&
            templates == null &&
            savedFilters == null &&
            settings == null &&
            holidays == null &&
            notificationLog == null &&
            syncConflicts == null &&
            relations == null &&
            nextId == null &&
            batchDone == null &&
            batchFields == null
}

@Serializable
internal data class JournalFrame(
    /** 旧帧缺省该字段（encodeDefaults=false 时省略默认值 1），新帧显式写 2。 */
    val v: Int = ORBIT_JOURNAL_LEGACY_VERSION,
    val seq: Long,
    val enc: Boolean = false,
    val nonce: String? = null,
    val payload: JsonElement,
)

@Serializable
internal data class SnapshotV2(
    // 无默认值：storageJson encodeDefaults=false 时必须始终写出 format 供 isSnapshotV2 判别。
    val format: String,
    val seq: Long,
    val data: OrbitData,
)

internal data class LoadedSnapshot(
    val data: OrbitData,
    val seq: Long,
)

internal data class DecodedJournalFrame(
    val seq: Long,
    val delta: OrbitDelta,
)

/**
 * 快照 + 增量日志编解码与差分应用（零外部依赖，纯函数可单测）。
 *
 * 日志帧只编码变化实体；`settings` 与无稳定 id / 体量小的列表变化整段携带。
 * 帧负载用 `encodeDefaults=false` 节省字节；缺省字段解码时回落模型默认值。
 */
internal object IncrementalJournal {
    private val payloadJson =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = false
        }

    private val storageJson =
        Json {
            ignoreUnknownKeys = true
            // 快照省略默认值字段（与日志帧同口径）：解码时模型默认值自动补齐，
            // 大库快照体积与冷加载/解码耗时同步下降；存储格式向后兼容。
            encodeDefaults = false
        }

    /**
     * 字段级差分专用编码：带默认值/显式 null 输出。
     *
     * 批量字段补丁把变更字段合并进旧实体 JSON；若沿用 `encodeDefaults=false`，
     * 重置为默认值的字段（清空截止/项目/我的一天、取消收藏、恢复待办等）在
     * 新对象里整键缺失，会被误判为无变化而丢更新（日志回放/重做后复活旧值）。
     */
    private val fieldJson =
        Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

    fun encodeSnapshot(
        data: OrbitData,
        seq: Long,
    ): String =
        storageJson.encodeToString(
            SnapshotV2.serializer(),
            SnapshotV2(format = ORBIT_SNAPSHOT_V2, seq = seq, data = data),
        )

    fun isSnapshotV2(text: String): Boolean {
        var index = 0
        while (index < text.length && text[index].isWhitespace()) index++
        return text.startsWith("{\"format\":\"$ORBIT_SNAPSHOT_V2\"", index)
    }

    fun decodeSnapshot(text: String): LoadedSnapshot =
        if (isSnapshotV2(text)) {
            val snapshot = storageJson.decodeFromString(SnapshotV2.serializer(), text)
            LoadedSnapshot(snapshot.data, snapshot.seq)
        } else {
            LoadedSnapshot(storageJson.decodeFromString(OrbitData.serializer(), text), 0L)
        }

    fun diffTasks(
        old: List<Task>,
        new: List<Task>,
    ): IdListDelta<Task>? =
        when (val result = diffListResult(old, new, Task::id)) {
            is ListDiff.Change -> result.delta
            else -> null
        }

    fun diff(
        old: OrbitData,
        new: OrbitData,
    ): OrbitDelta? {
        val tasks = diffListResult(old.tasks, new.tasks, Task::id)
        if (tasks is ListDiff.Fallback) return null
        var taskOut = (tasks as? ListDiff.Change)?.delta
        var batchDone: BatchDoneDelta? = null
        var batchFields: BatchTaskFieldsDelta? = null
        if (taskOut != null && taskOut.update.size >= 2) {
            val doneDelta = compactBatchDone(old.tasks, taskOut)
            if (doneDelta != null) {
                batchDone = doneDelta
                taskOut = null
            } else if (taskOut.prepend.isEmpty() && taskOut.append.isEmpty() && taskOut.remove.isEmpty()) {
                val fieldDelta = compactTaskFields(old.tasks, taskOut.update)
                if (fieldDelta != null) {
                    batchFields = fieldDelta
                    taskOut = null
                }
            }
        }
        val projects = diffListResult(old.projects, new.projects, Project::id)
        if (projects is ListDiff.Fallback) return null
        val labels = diffListResult(old.labels, new.labels, Label::id)
        if (labels is ListDiff.Fallback) return null
        val templates = diffListResult(old.templates, new.templates, TaskTemplate::id)
        if (templates is ListDiff.Fallback) return null
        val filters = diffListResult(old.savedFilters, new.savedFilters, SavedFilter::id)
        if (filters is ListDiff.Fallback) return null
        return OrbitDelta(
            tasks = taskOut,
            projects = (projects as? ListDiff.Change)?.delta,
            labels = (labels as? ListDiff.Change)?.delta,
            templates = (templates as? ListDiff.Change)?.delta,
            savedFilters = (filters as? ListDiff.Change)?.delta,
            settings = if (old.settings != new.settings) new.settings else null,
            holidays = if (old.holidays !== new.holidays) new.holidays else null,
            notificationLog = if (old.notificationLog !== new.notificationLog) new.notificationLog else null,
            syncConflicts = if (old.syncConflicts !== new.syncConflicts) new.syncConflicts else null,
            relations = if (old.relations !== new.relations) new.relations else null,
            nextId = if (old.nextId != new.nextId) new.nextId else null,
            batchDone = batchDone,
            batchFields = batchFields,
        )
    }

    fun apply(
        data: OrbitData,
        delta: OrbitDelta,
    ): OrbitData {
        if (delta.isEmpty()) return data
        var tasks = applyList(data.tasks, delta.tasks, Task::id)
        delta.batchFields?.let { tasks = applyTaskFields(tasks, it) }
        delta.batchDone?.let { tasks = applyBatchDone(tasks, it) }
        return data.copy(
            tasks = tasks,
            projects = applyList(data.projects, delta.projects, Project::id),
            labels = applyList(data.labels, delta.labels, Label::id),
            templates = applyList(data.templates, delta.templates, TaskTemplate::id),
            savedFilters = applyList(data.savedFilters, delta.savedFilters, SavedFilter::id),
            settings = delta.settings ?: data.settings,
            holidays = delta.holidays ?: data.holidays,
            notificationLog = delta.notificationLog ?: data.notificationLog,
            syncConflicts = delta.syncConflicts ?: data.syncConflicts,
            relations = delta.relations ?: data.relations,
            nextId = delta.nextId ?: data.nextId,
        )
    }

    /** 编码一帧；加密时 nonce 随机 12B，AAD 绑定帧版本与序号防重排。 */
    fun encodeFrame(
        seq: Long,
        delta: OrbitDelta,
        key: ByteArray?,
    ): String {
        val frame =
            if (key == null) {
                val payload = payloadJson.encodeToJsonElement(OrbitDelta.serializer(), delta)
                JournalFrame(v = ORBIT_JOURNAL_VERSION, seq = seq, enc = false, payload = payload)
            } else {
                val plain = payloadJson.encodeToString(OrbitDelta.serializer(), delta).encodeToByteArray()
                val nonce = OrbitCrypto.randomBytes(12)
                val aad = "${aadPrefix(ORBIT_JOURNAL_VERSION)}$seq".encodeToByteArray()
                val cipher = OrbitCrypto.encryptAad(key, plain, nonce, aad)
                JournalFrame(
                    v = ORBIT_JOURNAL_VERSION,
                    seq = seq,
                    enc = true,
                    nonce = nonce.b64(),
                    payload = JsonPrimitive(cipher.b64()),
                )
            }
        return payloadJson.encodeToString(JournalFrame.serializer(), frame)
    }

    fun decodeFrame(
        line: String,
        key: ByteArray?,
    ): DecodedJournalFrame {
        val frame = payloadJson.decodeFromString(JournalFrame.serializer(), line)
        require(frame.v == ORBIT_JOURNAL_VERSION || frame.v == ORBIT_JOURNAL_LEGACY_VERSION) {
            "不支持的日志帧版本 ${frame.v}"
        }
        val plain =
            if (frame.enc) {
                val nonce = frame.nonce?.unb64() ?: error("加密日志帧缺少 nonce")
                val cipher = (frame.payload as? JsonPrimitive)?.content?.unb64() ?: error("加密日志帧缺少负载")
                val activeKey = key ?: error("加密日志帧缺少密钥")
                val aad = "${aadPrefix(frame.v)}${frame.seq}".encodeToByteArray()
                OrbitCrypto.decryptAad(activeKey, cipher, nonce, aad).decodeToString()
            } else {
                frame.payload.toString()
            }
        val delta = payloadJson.decodeFromString(OrbitDelta.serializer(), plain)
        return DecodedJournalFrame(frame.seq, delta)
    }

    private fun applyTaskFields(
        tasks: List<Task>,
        patch: BatchTaskFieldsDelta,
    ): List<Task> {
        val ids = decodeIds(patch.ids).toHashSet()
        if (ids.isEmpty()) return tasks
        val overrides = patch.overrides.associate { it.id to it.fields }
        return tasks.map { task ->
            if (task.id !in ids) {
                task
            } else {
                val base = storageJson.encodeToJsonElement(Task.serializer(), task) as JsonObject
                val merged =
                    buildJsonObject {
                        base.forEach { (key, value) -> put(key, value) }
                        patch.fields.forEach { (key, value) -> put(key, value) }
                        overrides[task.id]?.forEach { (key, value) -> put(key, value) }
                    }
                storageJson.decodeFromJsonElement(Task.serializer(), merged)
            }
        }
    }

    private fun applyBatchDone(
        tasks: List<Task>,
        patch: BatchDoneDelta,
    ): List<Task> {
        val plainIds = decodeIds(patch.ids).toHashSet()
        val special = patch.special.associateBy { it.id }
        val mapped =
            tasks.map { task ->
                when {
                    task.id in special -> special.getValue(task.id)
                    task.id in plainIds -> applyDonePattern(task, patch)
                    else -> task
                }
            }
        return if (patch.spawned.isEmpty()) mapped else mapped + patch.spawned
    }

    private fun applyDonePattern(
        task: Task,
        patch: BatchDoneDelta,
    ): Task =
        if (patch.done) {
            task.copy(
                status = TaskStatus.DONE,
                doneAt = patch.doneAt,
                doneAtMs = patch.doneAtMs,
                updatedAt = patch.updatedAt,
                reminders = emptyList(),
                activities = appendActivity(task.activities, patch.activity),
            )
        } else {
            task.copy(
                status = TaskStatus.PENDING,
                doneAt = null,
                doneAtMs = null,
                updatedAt = patch.updatedAt,
                activities = appendActivity(task.activities, patch.activity),
            )
        }

    /**
     * 批量完成/恢复统一补丁：非重复任务只变状态/完成时刻/提醒/活动流，
     * 且这些值在整批一致；重复任务与派生实例按全量实体落入 special/spawned。
     */
    private fun compactBatchDone(
        oldTasks: List<Task>,
        delta: IdListDelta<Task>,
    ): BatchDoneDelta? {
        if (delta.prepend.isNotEmpty() || delta.remove.isNotEmpty() || delta.update.isEmpty()) return null
        if (delta.update.size < 8) return null
        val oldById = oldTasks.associateBy { it.id }
        val updates = delta.update.map { new -> oldById[new.id]?.let { it to new } ?: return null }
        val done = updates.first().second.done
        var seed: BatchDoneDelta? = null
        for ((old, new) in updates) {
            val activity = appendedActivity(old, new) ?: continue
            val candidate =
                BatchDoneDelta(
                    ids = "",
                    done = done,
                    doneAt = if (done) new.doneAt else null,
                    doneAtMs = if (done) new.doneAtMs else null,
                    updatedAt = new.updatedAt,
                    activity = activity,
                )
            if (applyDonePattern(old, candidate) == new) {
                seed = candidate
                break
            }
        }
        if (seed == null) return null
        val plain = ArrayList<Long>()
        val special = ArrayList<Task>()
        for ((old, new) in updates) {
            if (applyDonePattern(old, seed) == new) plain += new.id else special += new
        }
        if (plain.size < 8) return null
        return seed.copy(
            ids = encodeIds(plain),
            special = special,
            spawned = delta.append,
        )
    }

    private fun appendedActivity(
        old: Task,
        new: Task,
    ): Activity? {
        if (!new.done && old.done) {
            if (new.status != TaskStatus.PENDING || new.doneAt != null || new.doneAtMs != null) return null
        } else if (new.done) {
            if (old.done) return null
        } else {
            return null
        }
        val expectedSize = minOf(old.activities.size + 1, JOURNAL_MAX_ACTIVITIES)
        if (new.activities.size != expectedSize) return null
        val activity = new.activities.last()
        if (appendActivity(old.activities, activity) != new.activities) return null
        return activity
    }

    /** 批量字段差分：状态/优先级/日期/项目/收藏等小改动只携带变更字段。 */
    private fun compactTaskFields(
        oldTasks: List<Task>,
        updates: List<Task>,
    ): BatchTaskFieldsDelta? {
        val oldById = oldTasks.associateBy { it.id }
        val changed = ArrayList<Triple<Long, JsonObject, Map<String, JsonElement>>>()
        for (new in updates) {
            val old = oldById[new.id] ?: return null
            if (old === new) continue
            val oldObj = fieldJson.encodeToJsonElement(Task.serializer(), old) as JsonObject
            val newObj = fieldJson.encodeToJsonElement(Task.serializer(), new) as JsonObject
            val diff = LinkedHashMap<String, JsonElement>()
            val keys = LinkedHashSet<String>()
            keys += oldObj.keys
            keys += newObj.keys
            for (key in keys) {
                val before = oldObj[key]
                val after = newObj[key]
                if (before != after && after != null) diff[key] = after
            }
            if (diff.isNotEmpty()) changed += Triple(new.id, newObj, diff)
        }
        if (changed.isEmpty()) return null
        // 共享字段只要求「所有变更任务的新值相同」；某些任务原本已是目标值时
        // 其 diff 不含该键，但应用共享值后结果不变，仍可安全共享。
        val candidateKeys = LinkedHashSet<String>()
        for ((_, _, diff) in changed) candidateKeys += diff.keys
        val shared = LinkedHashMap<String, JsonElement>()
        for (key in candidateKeys) {
            val sample = changed.firstNotNullOfOrNull { (_, _, diff) -> diff[key] } ?: continue
            if (changed.all { (_, newObj, _) -> newObj[key] == sample }) shared[key] = sample
        }
        val overrides = ArrayList<TaskFieldOverride>()
        for ((id, newObj, diff) in changed) {
            val remaining = LinkedHashMap<String, JsonElement>()
            for (key in diff.keys) {
                val value = newObj[key] ?: continue
                if (shared[key] != value) remaining[key] = value
            }
            if (remaining.isNotEmpty()) overrides += TaskFieldOverride(id, JsonObject(remaining))
        }
        return BatchTaskFieldsDelta(
            ids = encodeIds(changed.map { it.first }),
            fields = JsonObject(shared),
            overrides = overrides,
        )
    }

    private fun appendActivity(
        existing: List<Activity>,
        activity: Activity,
    ): List<Activity> = (existing + activity).takeLast(JOURNAL_MAX_ACTIVITIES)

    private fun encodeIds(ids: List<Long>): String {
        val sorted = ids.distinct().sorted()
        val out = ArrayList<Byte>(sorted.size * 2)
        var previous = 0L
        for (id in sorted) {
            val delta = id - previous
            require(delta >= 0) { "id 必须递增" }
            writeVarint(out, delta)
            previous = id
        }
        return out.toByteArray().b64()
    }

    private fun decodeIds(encoded: String): List<Long> {
        if (encoded.isEmpty()) return emptyList()
        val bytes = encoded.unb64()
        val ids = ArrayList<Long>()
        var index = 0
        var previous = 0L
        while (index < bytes.size) {
            var value = 0L
            var shift = 0
            while (true) {
                require(index < bytes.size) { "id 编码截断" }
                val b = bytes[index++].toInt() and 0xFF
                value = value or ((b and 0x7F).toLong() shl shift)
                if (b and 0x80 == 0) break
                shift += 7
                require(shift <= 63) { "id 编码过长" }
            }
            previous += value
            ids += previous
        }
        return ids
    }

    private fun writeVarint(
        out: ArrayList<Byte>,
        value: Long,
    ) {
        var v = value
        while (v and 0x7FL.inv() != 0L) {
            out += ((v and 0x7F) or 0x80).toByte()
            v = v ushr 7
        }
        out += v.toByte()
    }

    private fun <T> applyList(
        old: List<T>,
        delta: IdListDelta<T>?,
        id: (T) -> Long,
    ): List<T> {
        if (delta == null) return old
        if (delta.update.isEmpty() && delta.prepend.isEmpty() && delta.append.isEmpty() && delta.remove.isEmpty()) {
            return old
        }
        var result = old
        if (delta.remove.isNotEmpty()) {
            val removed = delta.remove.toHashSet()
            result = result.filterNot { id(it) in removed }
        }
        if (delta.update.isNotEmpty()) {
            val updates = delta.update.associateBy(id)
            result = result.map { updates[id(it)] ?: it }
        }
        if (delta.prepend.isNotEmpty() || delta.append.isNotEmpty()) {
            val merged = ArrayList<T>(delta.prepend.size + result.size + delta.append.size)
            merged.addAll(delta.prepend)
            merged.addAll(result)
            merged.addAll(delta.append)
            result = merged
        }
        return result
    }

    private sealed interface ListDiff<out T> {
        data object Unchanged : ListDiff<Nothing>

        data object Fallback : ListDiff<Nothing>

        data class Change<T>(
            val delta: IdListDelta<T>,
        ) : ListDiff<T>
    }

    /**
     * 列表差分：同序更新 / 首尾增删可增量表达；顺序重排或中间插入返回 Fallback 走整库兜底。
     * 对象是否变化用引用相等判断（不可变模型每次写入产生新实例）。
     */
    private fun <T> diffListResult(
        old: List<T>,
        new: List<T>,
        id: (T) -> Long,
    ): ListDiff<T> {
        if (old === new) return ListDiff.Unchanged
        if (old.isEmpty() && new.isEmpty()) return ListDiff.Unchanged
        if (old.size == new.size) {
            var updates: ArrayList<T>? = null
            var sameOrder = true
            for (i in old.indices) {
                if (old[i] === new[i]) continue
                if (id(old[i]) != id(new[i])) {
                    sameOrder = false
                    break
                }
                if (updates == null) updates = ArrayList()
                updates += new[i]
            }
            if (sameOrder) {
                return if (updates == null) ListDiff.Unchanged else ListDiff.Change(IdListDelta(update = updates))
            }
        }
        if (new.size > old.size) {
            // 首尾新增（新建任务 prepend / 重复派生 append）：先直接按 id 对齐检查，
            // 不为 10 万任务构建两份装箱 id 列表，只收集引用变化的更新项。
            val prefix = new.size - old.size
            var tailAligned = true
            for (i in old.indices) {
                if (id(old[i]) != id(new[prefix + i])) {
                    tailAligned = false
                    break
                }
            }
            if (tailAligned) {
                return ListDiff.Change(
                    IdListDelta(
                        update = changedTail(old, new, prefix),
                        prepend = new.subList(0, prefix).toList(),
                    ),
                )
            }
            var headAligned = true
            for (i in old.indices) {
                if (id(old[i]) != id(new[i])) {
                    headAligned = false
                    break
                }
            }
            if (headAligned) {
                return ListDiff.Change(
                    IdListDelta(
                        update = changedHead(old, new),
                        append = new.subList(old.size, new.size).toList(),
                    ),
                )
            }
        }
        val oldIds = old.map(id)
        val newIds = new.map(id)
        if (oldIds == newIds) {
            val updates = ArrayList<T>()
            for (i in new.indices) {
                if (old[i] !== new[i]) updates += new[i]
            }
            return if (updates.isEmpty()) ListDiff.Unchanged else ListDiff.Change(IdListDelta(update = updates))
        }
        if (newIds.size < oldIds.size) {
            val newSet = newIds.toHashSet()
            val oldFiltered = oldIds.filter { it in newSet }
            if (oldFiltered == newIds) {
                val removed = oldIds.filter { it !in newSet }
                val oldById = old.associateBy(id)
                val updates = new.filter { oldById[id(it)] !== it }
                return ListDiff.Change(IdListDelta(update = updates, remove = removed))
            }
        }
        return ListDiff.Fallback
    }

    private fun <T> changedTail(
        old: List<T>,
        new: List<T>,
        prefix: Int,
    ): List<T> {
        val updates = ArrayList<T>()
        for (i in old.indices) {
            if (old[i] !== new[prefix + i]) updates += new[prefix + i]
        }
        return updates
    }

    private fun <T> changedHead(
        old: List<T>,
        new: List<T>,
    ): List<T> {
        val updates = ArrayList<T>()
        for (i in old.indices) {
            if (old[i] !== new[i]) updates += new[i]
        }
        return updates
    }
}
