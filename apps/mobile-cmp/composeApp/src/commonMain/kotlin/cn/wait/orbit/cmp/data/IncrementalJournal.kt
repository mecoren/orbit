package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.crypto.unb64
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
import cn.wait.orbit.cmp.data.model.TaskTemplate
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive

/** 日志帧与快照内部格式版本。 */
internal const val ORBIT_SNAPSHOT_V2 = "orbit-cmp-snapshot-v2"
internal const val ORBIT_JOURNAL_VERSION = 1
internal const val ORBIT_JOURNAL_AAD_PREFIX = "orbit-cmp-journal-v1:"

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
            nextId == null
}

@Serializable
internal data class JournalFrame(
    val v: Int = ORBIT_JOURNAL_VERSION,
    val seq: Long,
    val enc: Boolean = false,
    val nonce: String? = null,
    val payload: JsonElement,
)

@Serializable
internal data class SnapshotV2(
    val format: String = ORBIT_SNAPSHOT_V2,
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
            encodeDefaults = true
        }

    fun encodeSnapshot(
        data: OrbitData,
        seq: Long,
    ): String = storageJson.encodeToString(SnapshotV2.serializer(), SnapshotV2(seq = seq, data = data))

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
        val projects = diffListResult(old.projects, new.projects, Project::id)
        if (projects is ListDiff.Fallback) return null
        val labels = diffListResult(old.labels, new.labels, Label::id)
        if (labels is ListDiff.Fallback) return null
        val templates = diffListResult(old.templates, new.templates, TaskTemplate::id)
        if (templates is ListDiff.Fallback) return null
        val filters = diffListResult(old.savedFilters, new.savedFilters, SavedFilter::id)
        if (filters is ListDiff.Fallback) return null
        return OrbitDelta(
            tasks = (tasks as? ListDiff.Change)?.delta,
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
        )
    }

    fun apply(
        data: OrbitData,
        delta: OrbitDelta,
    ): OrbitData {
        if (delta.isEmpty()) return data
        return data.copy(
            tasks = applyList(data.tasks, delta.tasks, Task::id),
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

    /** 编码一帧；加密时 nonce 随机 12B，AAD 绑定版本与序号防重排。 */
    fun encodeFrame(
        seq: Long,
        delta: OrbitDelta,
        key: ByteArray?,
    ): String {
        val frame =
            if (key == null) {
                val payload = payloadJson.encodeToJsonElement(OrbitDelta.serializer(), delta)
                JournalFrame(seq = seq, enc = false, payload = payload)
            } else {
                val plain = payloadJson.encodeToString(OrbitDelta.serializer(), delta).encodeToByteArray()
                val nonce = OrbitCrypto.randomBytes(12)
                val aad = "$ORBIT_JOURNAL_AAD_PREFIX$seq".encodeToByteArray()
                val cipher = OrbitCrypto.encryptAad(key, plain, nonce, aad)
                JournalFrame(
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
        require(frame.v == ORBIT_JOURNAL_VERSION) { "不支持的日志帧版本 ${frame.v}" }
        val plain =
            if (frame.enc) {
                val nonce = frame.nonce?.unb64() ?: error("加密日志帧缺少 nonce")
                val cipher = (frame.payload as? JsonPrimitive)?.content?.unb64() ?: error("加密日志帧缺少负载")
                val activeKey = key ?: error("加密日志帧缺少密钥")
                val aad = "$ORBIT_JOURNAL_AAD_PREFIX${frame.seq}".encodeToByteArray()
                OrbitCrypto.decryptAad(activeKey, cipher, nonce, aad).decodeToString()
            } else {
                frame.payload.toString()
            }
        val delta = payloadJson.decodeFromString(OrbitDelta.serializer(), plain)
        return DecodedJournalFrame(frame.seq, delta)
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
        val oldIds = old.map(id)
        val newIds = new.map(id)
        if (oldIds == newIds) {
            val updates = ArrayList<T>()
            for (i in new.indices) {
                if (old[i] !== new[i]) updates += new[i]
            }
            return if (updates.isEmpty()) ListDiff.Unchanged else ListDiff.Change(IdListDelta(update = updates))
        }
        if (newIds.size >= oldIds.size) {
            val prefix = newIds.size - oldIds.size
            if (newIds.subList(prefix, newIds.size) == oldIds) {
                return ListDiff.Change(
                    IdListDelta(
                        update = changedTail(old, new, prefix),
                        prepend = new.subList(0, prefix).toList(),
                    ),
                )
            }
            if (newIds.subList(0, oldIds.size) == oldIds) {
                return ListDiff.Change(
                    IdListDelta(
                        update = changedHead(old, new),
                        append = new.subList(oldIds.size, newIds.size).toList(),
                    ),
                )
            }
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
