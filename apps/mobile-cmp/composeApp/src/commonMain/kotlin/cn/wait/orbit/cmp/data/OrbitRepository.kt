package cn.wait.orbit.cmp.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.setValue
import cn.wait.orbit.cmp.core.crypto.EncryptedPayload
import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.platform.ReminderPlatform
import cn.wait.orbit.cmp.core.platform.ReminderSchedule
import cn.wait.orbit.cmp.core.platform.SyncPasswordVault
import cn.wait.orbit.cmp.core.pinyin.Pinyin
import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.core.time.epochDay
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.core.time.epochDayStartMillis
import cn.wait.orbit.cmp.core.time.formatReminderAt
import cn.wait.orbit.cmp.core.time.nowLocalDateTime
import cn.wait.orbit.cmp.core.time.isLegacyUpdatedAtMs
import cn.wait.orbit.cmp.core.time.normalizeUpdatedAtMs
import cn.wait.orbit.cmp.core.time.nowEpochMillis
import cn.wait.orbit.cmp.core.time.number
import cn.wait.orbit.cmp.core.time.todayLocal
import cn.wait.orbit.cmp.data.model.Activity
import cn.wait.orbit.cmp.data.model.AppSettings
import cn.wait.orbit.cmp.data.model.Comment
import cn.wait.orbit.cmp.data.model.DayPlanPrefs
import cn.wait.orbit.cmp.data.model.Label
import cn.wait.orbit.cmp.data.model.MasterAuth
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.Project
import cn.wait.orbit.cmp.data.model.QuickView
import cn.wait.orbit.cmp.data.model.Reminder
import cn.wait.orbit.cmp.data.model.SavedFilter
import cn.wait.orbit.cmp.data.model.Subtask
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.SyncConflict
import cn.wait.orbit.cmp.data.model.SyncCryptoMeta
import cn.wait.orbit.cmp.data.model.Task
import cn.wait.orbit.cmp.data.model.TaskDraft
import cn.wait.orbit.cmp.data.model.TaskListOptions
import cn.wait.orbit.cmp.data.model.TaskListSpec
import cn.wait.orbit.cmp.data.model.TaskRelation
import cn.wait.orbit.cmp.data.model.TaskStatus
import cn.wait.orbit.cmp.data.model.TaskTemplate
import cn.wait.orbit.cmp.data.model.TaskViewMode
import cn.wait.orbit.cmp.data.model.statusLabel
import kotlin.concurrent.Volatile
import kotlin.time.Clock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.toLocalDateTime
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.Json

/**
 * 本地仓库：全部写路径同步更新不可变快照，落盘可写成后台单飞（生产）或
 * 同步（测试）。
 *
 * 页面永远通过本类读数据（Compose state 自动订阅），不直接持有集合；
 * 软删 = deletedAt 非空（回收站），物理删除只发生在 purge 路径。
 * 生产装配（`asyncPersist = true`）把整份 JSON 编码 + AES 加密 + 写文件
 * 全部移到后台线程，并用「代次 + 互斥」合并同批多次变更，避免高频勾选
 * 在 UI 线程反复全量序列化；测试与显式导入路径保持同步落盘以便断言。
 */
/** 单任务活动流上限（只保留最近 N 条，防止整库 JSON 无限膨胀）。 */
private const val MAX_TASK_ACTIVITIES = 100

/** 附件上限（整库 JSON + base64 内嵌口径；对齐 Flutter 单任务 20 个 / 单文件 50MB）。 */
object AttachmentLimits {
    const val MAX_PER_TASK = 20
    const val MAX_SINGLE_BYTES = 50L * 1024 * 1024
    const val MAX_BYTES_PER_TASK = 50L * 1024 * 1024

    fun canAdd(currentCount: Int, currentBytes: Long, incomingBytes: Long): Boolean =
        currentCount < MAX_PER_TASK &&
            incomingBytes <= MAX_SINGLE_BYTES &&
            currentBytes + incomingBytes <= MAX_BYTES_PER_TASK
}

/** 本机存储维护结果（设置页就地展示；字段均来自真实扫描/落盘）。 */
data class StorageMaintenanceResult(
    val bytesBefore: Int,
    val bytesAfter: Int,
    val notificationRowsPruned: Int,
    val syncHistoryRowsPruned: Int,
    val conflictRowsPruned: Int,
    val persisted: Boolean,
    val error: String? = null,
) {
    val reclaimedBytes: Int get() = (bytesBefore - bytesAfter).coerceAtLeast(0)
    val prunedRows: Int get() = notificationRowsPruned + syncHistoryRowsPruned + conflictRowsPruned
}

class RepositoryLockedException : Exception("仓库已加密，需要主密码")
class WrongPasswordException : Exception("主密码错误")
class SyncLockedException : Exception("同步密码未解锁")

class OrbitRepository(
    private val storage: OrbitStorage,
    password: String? = null,
    /** 启动门控已读出的原文；传入可省一次整库读取。 */
    private val initialRaw: String? = null,
    /** 生产传 true：mutation 只更新内存快照，后台合并落盘。 */
    private val asyncPersist: Boolean = false,
    /** 本机安全存储（桌面 / 移动平台实现）；null = 纯内存（单测默认）。 */
    private val syncPasswordVault: SyncPasswordVault? = null,
) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    private val saveScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val writeMutex = Mutex()

    /** 主线程每次 mutation 自增；后台按代次判断是否已有更新的快照写过。 */
    @Volatile
    private var generation = 0L

    @Volatile
    private var writtenGeneration = 0L

    /** 单落盘 worker（同批多次 mutation 合并，不再每次 mutation 起一个协程）。 */
    @Volatile
    private var persistJob: Job? = null

    private val initialPassword: String? = password
    private var secretKey: ByteArray? = null
    private var salt: ByteArray? = null
    private var iterations: Int = OrbitCrypto.MASTER_ITERATIONS

    // 快照 + 增量日志状态：只允许在 writeMutex 内改写（load 在单线程初始化期写）。
    private var persistedData: OrbitData? = null
    private var journalSeq: Long = 0L
    private var journalFrames: Int = 0
    private var journalBytes: Long = 0L
    private var lastPersistedKey: ByteArray? = null
    private var lastPersistedSalt: ByteArray? = null
    private var loadedSeq: Long = 0L
    private var loadedFrames: Int = 0
    private var loadedBytes: Long = 0L
    private val journalEnabled: Boolean get() = asyncPersist && storage.supportsJournal

    /** 启动加载异常（主文件损坏/从备份恢复）的可读说明；UI 首帧提示一次。 */
    var loadError: String? by mutableStateOf(null)
        private set

    /** 最近一次后台写盘失败原因；成功写盘后清空。 */
    var lastPersistError: String? by mutableStateOf(null)
        private set


    // 引用相等策略：每次 mutation 都会产出新 OrbitData 实例，直接跳过 20k 任务的
    // 结构深比较（默认 structuralEqualityPolicy 会逐字段比较 tasks 列表直到差异点）。
    var data: OrbitData by mutableStateOf(backfillSyncKeys(load()), referentialEqualityPolicy())


    // 分域修订号：派生缓存键用它替代整份 data（O(1) 比较，避免 remember 深比较
    // 整个 OrbitData；且只在对应表引用变化时重算派生）。
    var tasksRevision by mutableStateOf(0L)
        private set
    var projectsRevision by mutableStateOf(0L)
        private set
    var labelsRevision by mutableStateOf(0L)
        private set

    private fun bumpRevisions(previous: OrbitData) {
        if (data.tasks !== previous.tasks) tasksRevision++
        if (data.projects !== previous.projects) projectsRevision++
        if (data.labels !== previous.labels) labelsRevision++
    }

    /**
     * 旧库/旧备份迁移：标签、模板、筛选器补同步主键与修订日。
     *
     * 以 id 派生稳定 uuid（同一库重复迁移结果一致），避免跨设备合并时
     * 空 uuid 全部撞成一个键。
     */
    private fun backfillSyncKeys(source: OrbitData): OrbitData {
        var changed = false
        fun <T> normalizeList(
            list: List<T>,
            get: (T) -> Long,
            set: (T, Long) -> T,
        ): List<T> {
            if (list.none { isLegacyUpdatedAtMs(get(it)) }) return list
            changed = true
            return list.map { set(it, normalizeUpdatedAtMs(get(it))) }
        }
        // 旧版 updatedAt 是本地日序号（epochDay），加载/导入/远端合并统一迁成毫秒时间戳。
        val tasks = normalizeList(source.tasks, { it.updatedAt }) { item, ts -> item.copy(updatedAt = ts) }
        val projects = normalizeList(source.projects, { it.updatedAt }) { item, ts -> item.copy(updatedAt = ts) }
        val labels = normalizeList(source.labels, { it.updatedAt }) { item, ts ->
            val uuid = if (item.uuid.isBlank()) "label-${item.id}" else item.uuid
            item.copy(uuid = uuid, updatedAt = ts)
        }.map {
            if (it.uuid.isBlank()) {
                changed = true
                it.copy(uuid = "label-${it.id}")
            } else {
                it
            }
        }
        val templates = normalizeList(source.templates, { it.updatedAt }) { item, ts -> item.copy(updatedAt = ts) }
            .map {
                if (it.uuid.isBlank()) {
                    changed = true
                    it.copy(uuid = "template-${it.id}")
                } else {
                    it
                }
            }
        val filters = normalizeList(source.savedFilters, { it.updatedAt }) { item, ts -> item.copy(updatedAt = ts) }
            .map {
                if (it.uuid.isBlank()) {
                    changed = true
                    it.copy(uuid = "filter-${it.id}")
                } else {
                    it
                }
            }
        val relations = normalizeList(source.relations, { it.updatedAt }) { item, ts -> item.copy(updatedAt = ts) }
        val conflicts =
            if (source.syncConflicts.any { isLegacyUpdatedAtMs(it.loserUpdatedAt) || isLegacyUpdatedAtMs(it.winnerUpdatedAt) }) {
                changed = true
                source.syncConflicts.map {
                    it.copy(
                        loserUpdatedAt = normalizeUpdatedAtMs(it.loserUpdatedAt),
                        winnerUpdatedAt = normalizeUpdatedAtMs(it.winnerUpdatedAt),
                    )
                }
            } else {
                source.syncConflicts
            }
        return if (changed) {
            source.copy(
                tasks = tasks,
                projects = projects,
                labels = labels,
                templates = templates,
                savedFilters = filters,
                relations = relations,
                syncConflicts = conflicts,
            )
        } else {
            source
        }
    }

    /**
     * 本地业务写序号：只在 [mutate] 自增（同步合并/撤销恢复/导入不动它）。
     * 「修改后立即同步」调度只看它，避免 pull 后的合并把本机再次推成回环。
     */
    var localWriteSeq: Long by mutableStateOf(0L)
        private set

    /**
     * 业务数据写序号：任务/项目/标签/模板/筛选器/关联/节假日变化才自增，
     * 设置/同步历史/主题写入不自增。自动同步调度据此判断推送期间是否有
     * 新业务写入（避免同步自身写配置把用户编辑吞掉，也避免 pull 回环）。
     */
    var businessWriteSeq: Long by mutableStateOf(0L)
        private set

    private fun bumpBusinessWrite(previous: OrbitData, next: OrbitData) {
        if (next.tasks !== previous.tasks ||
            next.projects !== previous.projects ||
            next.labels !== previous.labels ||
            next.templates !== previous.templates ||
            next.savedFilters !== previous.savedFilters ||
            next.relations !== previous.relations ||
            next.holidays !== previous.holidays
        ) {
            businessWriteSeq += 1
        }
    }

    /** 同步口令的进程内会话（lock 即清；永不落明文）。 */
    // 会话解锁态走 Compose 状态：解锁/锁定/改密后侧栏云图标、同步设置与备份页即时刷新，
    // 不再依赖碰巧有其它状态（toast/data）触发整树重绘。
    private var syncPasswordCache: String? by mutableStateOf(null)
    private var syncKeyCache: ByteArray? = null

    init {
        active = this
        persistedData = data
        journalSeq = loadedSeq
        journalFrames = loadedFrames
        journalBytes = loadedBytes
        lastPersistedKey = secretKey
        lastPersistedSalt = salt
        // 旧版把同步口令明文存在 SyncConfig 里：首次加载迁成校验器 + 会话，
        // 并清掉明文字段（同一份 settings 会随导出 JSON 落盘）。
        val legacy = data.settings.syncConfig.syncPassword
        if (legacy.isNotBlank() && !data.settings.syncCrypto.configured) {
            writeSyncMeta(legacy)
            updateSettings { it.copy(syncConfig = it.syncConfig.copy(syncPassword = "")) }
        }
        // 冷启动自动恢复同步会话：本机安全缓存里有密码且本机元数据已配置时静默解锁。
        if (data.settings.syncCrypto.configured && syncPasswordCache == null) {
            restoreSyncSession()
        }
        // 过期墓碑回收：只在加载期做一次，避免每次写路径重复扫描。
        val pruned = Tombstones.prune(data, todayLocal().epochDay())
        if (pruned !== data) {
            data = pruned
            persistSync()
        }
    }

    /** 当前仓库是否处于加密态（本机存储为信封格式）。 */
    val encrypted: Boolean get() = secretKey != null

    private fun decryptRaw(raw: String): String {
        if (!EncryptedPayload.isEncrypted(raw)) return raw
        val pwd = initialPassword ?: throw RepositoryLockedException()
        val envelope = EncryptedPayload.decode(raw)
        val key = OrbitCrypto.deriveKey(pwd, envelope.salt.unb64(), envelope.iterations)
        val plain = try {
            OrbitCrypto.decrypt(key, envelope.payload.unb64())
        } catch (e: Throwable) {
            throw WrongPasswordException()
        }
        salt = envelope.salt.unb64()
        iterations = envelope.iterations
        secretKey = key
        return plain.decodeToString()
    }

    private fun load(): OrbitData {
        val raw = initialRaw ?: runCatching { storage.read() }.getOrNull()
        if (!raw.isNullOrBlank()) {
            val mainOutcome = runCatching { IncrementalJournal.decodeSnapshot(decryptRaw(raw)) }
            mainOutcome.getOrNull()?.let { return replayJournal(it) }
            val failure = mainOutcome.exceptionOrNull()
            if (failure is RepositoryLockedException || failure is WrongPasswordException) throw failure
            // 主文件损坏：优先回退备份；两者都不可用则隔离原文后以空库启动，
            // 绝不再用种子数据覆盖用户文件（旧实现的数据丢失路径）。
            val backupRaw = storage.readBackup()
            if (!backupRaw.isNullOrBlank()) {
                val backupOutcome = runCatching {
                    if (!EncryptedPayload.isEncrypted(backupRaw)) {
                        secretKey = null
                        salt = null
                        iterations = OrbitCrypto.MASTER_ITERATIONS
                    }
                    IncrementalJournal.decodeSnapshot(decryptRaw(backupRaw))
                }
                backupOutcome.getOrNull()?.let {
                    loadError = "数据文件损坏，已从备份恢复"
                    return replayJournal(it)
                }
            }
            val saved = storage.quarantine(raw)
            secretKey = null
            salt = null
            iterations = OrbitCrypto.MASTER_ITERATIONS
            loadError = if (saved != null) {
                "数据文件无法解析，已留存至 $saved 并以空库启动"
            } else {
                "数据文件无法解析，已跳过（原文件未覆盖）"
            }
        }
        return SeedData.build()
    }

    /**
     * 重放快照之后的增量日志帧。
     *
     * 帧序号必须严格递增且紧接快照序号；快照之前的旧帧（压缩后崩溃残留）跳过。
     * 尾部截断/损坏/断号时只保留此前有效前缀并原子重写日志，避免后续追加被坏尾拖累。
     */
    private fun replayJournal(snapshot: LoadedSnapshot): OrbitData {
        var current = snapshot.data
        var seq = snapshot.seq
        loadedSeq = seq
        loadedFrames = 0
        loadedBytes = 0L
        if (!storage.supportsJournal) return current
        val rawJournal = runCatching { storage.readJournal() }.getOrNull() ?: return current
        val lines = rawJournal.split('\n').filter { it.isNotBlank() }
        if (lines.isEmpty()) {
            loadedBytes = rawJournal.encodeToByteArray().size.toLong()
            return current
        }
        val valid = ArrayList<String>(lines.size)
        var corrupt = false
        for (line in lines) {
            val decoded = try {
                IncrementalJournal.decodeFrame(line, secretKey)
            } catch (t: Throwable) {
                corrupt = true
                break
            }
            if (decoded.seq <= snapshot.seq || decoded.seq <= seq) continue
            if (decoded.seq != seq + 1) {
                corrupt = true
                break
            }
            current = IncrementalJournal.apply(current, decoded.delta)
            seq = decoded.seq
            valid += line
        }
        loadedSeq = seq
        loadedFrames = valid.size
        loadedBytes = rawJournal.encodeToByteArray().size.toLong()
        if (corrupt || valid.size != lines.size) {
            val repaired = if (valid.isEmpty()) "" else valid.joinToString("\n") + "\n"
            runCatching {
                if (repaired.isEmpty()) storage.clearJournal() else storage.writeJournal(repaired)
            }.onSuccess {
                loadedBytes = repaired.encodeToByteArray().size.toLong()
                if (corrupt && loadError == null) loadError = "持久化日志尾部损坏，已恢复到最近完整状态"
            }
        }
        return current
    }

    private fun writeSnapshotLocked(value: OrbitData, seq: Long) {
        val plain =
            if (journalEnabled) {
                IncrementalJournal.encodeSnapshot(value, seq)
            } else {
                json.encodeToString(OrbitData.serializer(), value)
            }
        val key = secretKey
        val currentSalt = salt
        if (key != null && currentSalt != null) {
            val cipher = OrbitCrypto.encrypt(key, plain.encodeToByteArray())
            storage.write(EncryptedPayload.encode(currentSalt, iterations, cipher))
        } else {
            storage.write(plain)
        }
    }

    /**
     * 提交一次持久化：能增量表达时只追加一帧日志；超阈值/顺序重排/恢复导入/加密态变化
     * 走完整快照 + 清日志。调用方必须持有 writeMutex。
     */
    private fun persistLocked(value: OrbitData, forceFull: Boolean) {
        val previous = persistedData
        val sameKey = secretKey === lastPersistedKey && salt === lastPersistedSalt
        if (journalEnabled && !forceFull && previous != null && sameKey) {
            val delta = IncrementalJournal.diff(previous, value)
            if (delta != null && delta.isEmpty()) {
                persistedData = value
                lastPersistError = null
                return
            }
            if (delta != null) {
                val frame = runCatching { IncrementalJournal.encodeFrame(journalSeq + 1, delta, secretKey) }.getOrNull()
                if (frame != null) {
                    val bytes = frame.encodeToByteArray().size.toLong() + 1
                    val withinLimits = bytes <= ORBIT_DELTA_MAX_BYTES &&
                        journalFrames + 1 <= ORBIT_JOURNAL_MAX_FRAMES &&
                        journalBytes + bytes <= ORBIT_JOURNAL_MAX_BYTES
                    if (withinLimits) {
                        val appended = runCatching {
                            storage.appendJournal(frame)
                            true
                        }.getOrDefault(false)
                        if (appended) {
                            journalSeq += 1
                            journalFrames += 1
                            journalBytes += bytes
                            persistedData = value
                            lastPersistError = null
                            return
                        }
                    }
                }
            }
        }
        val nextSeq = journalSeq + 1
        try {
            writeSnapshotLocked(value, nextSeq)
            if (storage.supportsJournal) runCatching { storage.clearJournal() }
            persistedData = value
            journalSeq = nextSeq
            journalFrames = 0
            journalBytes = 0
            lastPersistedKey = secretKey
            lastPersistedSalt = salt
            lastPersistError = null
        } catch (t: Throwable) {
            lastPersistError = "本机写盘失败：${t.message ?: t::class.simpleName}"
        }
    }

    /** 直接写完整快照（加密切换/恢复/导入/维护路径）；后台 worker 存在时也在互斥内完成。 */
    private fun persistSync() {
        runBlocking {
            writeMutex.withLock {
                persistLocked(data, forceFull = true)
                if (asyncPersist) writtenGeneration = generation
            }
        }
    }

    /**
     * 写路径落盘：生产走后台单飞合并（同批多次变更只写最后一帧/快照），
     * 测试与显式同步路径直接写盘。
     */
    private fun schedulePersist() {
        if (!asyncPersist) {
            persistSync()
            return
        }
        generation += 1
        if (persistJob?.isActive == true) return
        persistJob = saveScope.launch {
            while (true) {
                delay(16)
                var stop = false
                writeMutex.withLock {
                    val target = generation
                    if (writtenGeneration < target) {
                        persistLocked(data, forceFull = false)
                        writtenGeneration = target
                    }
                    if (generation == target) {
                        persistJob = null
                        stop = true
                    }
                }
                if (stop) {
                    // 关掉 worker 后再核对一次代次，覆盖「判断落盘 → 置空」窗口内的新写入。
                    if (generation > writtenGeneration) schedulePersist()
                    break
                }
            }
        }
    }

    /** 等待所有排队的后台落盘完成（测试 / 退出前显式收口用）。 */
    suspend fun flush() {
        if (!asyncPersist) return
        val target = generation
        writeMutex.withLock {
            if (writtenGeneration < target) {
                persistLocked(data, forceFull = false)
                writtenGeneration = target
            }
        }
    }

    /** 显式压缩：把当前内存快照写为完整快照并清空增量日志（备份/导出/恢复后可用）。 */
    suspend fun compact() {
        if (!asyncPersist || !journalEnabled) return
        val target = generation
        writeMutex.withLock {
            persistLocked(data, forceFull = true)
            writtenGeneration = target
        }
    }

    /** 开启本机加密（PBKDF2 600k + AES-256-GCM）；后续写盘全部走信封。 */
    fun enableEncryption(password: String) {
        if (encrypted) return
        val newSalt = OrbitCrypto.randomBytes(16)
        val key = OrbitCrypto.deriveKey(password, newSalt, OrbitCrypto.MASTER_ITERATIONS)
        salt = newSalt
        secretKey = key
        iterations = OrbitCrypto.MASTER_ITERATIONS
        updateSettings {
            it.copy(
                masterAuth = MasterAuth(
                    enabled = true,
                    saltBase64 = newSalt.b64(),
                    verifierBase64 = "",
                    iterations = iterations,
                ),
            )
        }
        persistSync()
    }

    fun disableEncryption(password: String): Boolean {
        if (!encrypted) return true
        if (!verifyPassword(password)) return false
        secretKey = null
        salt = null
        updateSettings { it.copy(masterAuth = MasterAuth()) }
        persistSync()
        return true
    }

    fun changeMasterPassword(oldPassword: String, newPassword: String): Boolean {
        if (!encrypted) return false
        if (!verifyPassword(oldPassword)) return false
        val newSalt = OrbitCrypto.randomBytes(16)
        val key = OrbitCrypto.deriveKey(newPassword, newSalt, OrbitCrypto.MASTER_ITERATIONS)
        salt = newSalt
        secretKey = key
        updateSettings {
            it.copy(masterAuth = MasterAuth(true, newSalt.b64(), "", OrbitCrypto.MASTER_ITERATIONS))
        }
        persistSync()
        return true
    }

    /** 校验主密码：从当前磁盘信封重新派生并尝试解密（不依赖内存 key）。 */
    fun verifyPassword(password: String): Boolean {
        val raw = runCatching { storage.read() }.getOrNull() ?: return false
        if (!EncryptedPayload.isEncrypted(raw)) return !encrypted
        return runCatching {
            val envelope = EncryptedPayload.decode(raw)
            val key = OrbitCrypto.deriveKey(password, envelope.salt.unb64(), envelope.iterations)
            OrbitCrypto.decrypt(key, envelope.payload.unb64())
        }.isSuccess
    }

    // ── 同步口令会话（对齐 Flutter sync_crypto_*） ─────────

    val syncCryptoConfigured: Boolean get() = settings.syncCrypto.configured
    val syncCryptoUnlocked: Boolean get() = syncPasswordCache != null

    /** 写校验器并开启会话（不校验长度；调用方负责用户输入校验）。 */
    private fun writeSyncMeta(password: String) {
        val key = OrbitCrypto.syncKey(password)
        syncPasswordCache = password
        syncKeyCache = key
        updateSettings {
            it.copy(
                syncCrypto = cn.wait.orbit.cmp.data.model.SyncCryptoMeta(
                    version = 2,
                    verifierBase64 = OrbitCrypto.sha256(key).b64(),
                    iterations = OrbitCrypto.SYNC_ITERATIONS,
                ),
            )
        }
        rememberSyncPassword(password)
    }

    /** 首次设置同步密码（≥6 位）；成功后即处于解锁态。 */
    fun setSyncPassword(password: String): Boolean {
        if (password.length < 6) return false
        writeSyncMeta(password)
        return true
    }

    /** 校验密码并返回派生密钥（不写会话/缓存）；配置缺失、迭代不匹配或校验器不符返回 null。 */
    private fun verifiedSyncKey(password: String): ByteArray? {
        val meta = settings.syncCrypto
        if (!meta.configured) return null
        if (meta.iterations != OrbitCrypto.SYNC_ITERATIONS) return null
        val key = runCatching { OrbitCrypto.syncKey(password) }.getOrNull() ?: return null
        val ok = runCatching { OrbitCrypto.sha256(key).b64() == meta.verifierBase64 }.getOrDefault(false)
        return key.takeIf { ok }
    }

    /** 仅校验同步密码（不改会话/缓存；改密前预检与云端备份用，避免失败时已改动本机状态）。 */
    fun verifySyncPassword(password: String): Boolean = verifiedSyncKey(password) != null

    /** 校验密码并写入内存会话（不触碰持久缓存）。 */
    private fun verifyAndCacheSyncPassword(password: String): Boolean {
        val key = verifiedSyncKey(password) ?: return false
        syncPasswordCache = password
        syncKeyCache = key
        return true
    }

    fun unlockSyncPassword(password: String): Boolean {
        if (!verifyAndCacheSyncPassword(password)) return false
        rememberSyncPassword(password)
        return true
    }

    /**
     * 冷启动自动恢复同步会话（本机安全缓存 → 校验器比对）。
     *
     * 无缓存返回 false；缓存密码失效（其他设备改密 / 换机恢复备份）时清掉损坏缓存，
     * 退化为手动解锁；成功时保持既有内存会话与缓存不变。
     */
    fun restoreSyncSession(): Boolean {
        if (syncPasswordCache != null) return true
        if (!settings.syncCrypto.configured) return false
        val cached = runCatching { syncPasswordVault?.read() }.getOrNull() ?: return false
        if (verifyAndCacheSyncPassword(cached)) return true
        runCatching { syncPasswordVault?.clear() }
        return false
    }

    /** 把同步密码写入本机安全缓存（失败不影响当前会话）。 */
    private fun rememberSyncPassword(password: String) {
        runCatching { syncPasswordVault?.save(password) }
    }

    /** 忘记本机缓存的同步密码：只删持久缓存，不锁定当前内存会话（与桌面口径一致）。 */
    fun forgetCachedSyncPassword() {
        runCatching { syncPasswordVault?.clear() }
    }

    fun lockSyncPassword() {
        syncPasswordCache = null
        syncKeyCache = null
    }

    /** 修改同步密码：验证旧口令后换校验器；云端下轮同步以新口令整量重传。 */
    fun changeSyncPassword(oldPassword: String, newPassword: String): Boolean {
        if (newPassword.length < 6) return false
        if (!unlockSyncPassword(oldPassword)) return false
        writeSyncMeta(newPassword)
        return true
    }

    /** 云端同步与 `.orfullsync` 共用；未解锁直接拒绝，绝不静默用空口令。 */
    fun requireSyncPassword(): String =
        syncPasswordCache ?: throw SyncLockedException()

    /** 解锁后的派生密钥缓存：避免每次同步/备份重复 PBKDF2 210k（锁定即清）。 */
    fun requireSyncKey(): ByteArray =
        syncKeyCache ?: OrbitCrypto.syncKey(requireSyncPassword()).also { syncKeyCache = it }

    /** 云端重传失败时回滚同步密码与校验器（恢复旧密文可解状态）。 */
    fun restoreSyncCrypto(meta: SyncCryptoMeta, password: String) {
        val key = OrbitCrypto.syncKey(password)
        syncPasswordCache = password
        syncKeyCache = key
        updateSettings { it.copy(syncCrypto = meta) }
        rememberSyncPassword(password)
    }

    /** 追加一条同步历史（最新在前，上限 20 条；本地留档不进云同步）。 */
    fun recordSyncHistory(entry: cn.wait.orbit.cmp.data.model.SyncHistoryEntry) {
        updateSettings {
            it.copy(syncHistory = (listOf(entry) + it.syncHistory).take(20))
        }
    }

    /** 活动流有界：单任务只保留最近 100 条（对齐 Flutter 查询上限口径），避免长期使用无限膨胀。 */
    private fun appendActivity(existing: List<Activity>, activity: Activity): List<Activity> =
        (existing + activity).takeLast(MAX_TASK_ACTIVITIES)

    /** Flutter/core 同构的结构化 detail：`{"target":"..."}` / `{"label":"..."}`。 */
    private fun activityField(
        key: String,
        value: String,
    ): String =
        kotlinx.serialization.json.JsonObject(
            mapOf(key to kotlinx.serialization.json.JsonPrimitive(value)),
        ).toString()

    private fun appendTaskActivity(
        task: Task,
        action: String,
        detail: String,
        now: Long,
    ): Task =
        task.copy(
            activities =
                appendActivity(
                    task.activities,
                    Activity(now + task.activities.size, action, detail, now),
                ),
        )

    /** 单任务更新：用源列表定位表 O(1) 定位 + 单次数组拷贝替换，替代每次全表 map 扫描。 */
    private fun updateTaskInData(
        d: OrbitData,
        id: Long,
        transform: (Task) -> Task,
    ): OrbitData? {
        val tasks = d.tasks
        val positions = sourcePositionsOf(tasks)
        val index = positions[id] ?: return null
        val current = tasks[index]
        if (current.id != id) return null
        val updated = transform(current)
        if (updated === current) return d
        val nextTasks = ArrayList<Task>(tasks.size)
        nextTasks.addAll(tasks)
        nextTasks[index] = updated
        sourcePositionsCache = SourcePositions(nextTasks, positions)
        return d.copy(tasks = nextTasks)
    }

    /** 源任务表 id → 下标缓存：同序更新复用上一份 map，结构重排后按引用失效重建。 */
    private class SourcePositions(
        val source: List<Task>,
        val positions: Map<Long, Int>,
    )

    @Volatile
    private var sourcePositionsCache: SourcePositions? = null

    private fun sourcePositionsOf(tasks: List<Task>): Map<Long, Int> {
        val cached = sourcePositionsCache
        if (cached != null && cached.source === tasks) return cached.positions
        val positions = HashMap<Long, Int>(tasks.size * 2)
        for (i in tasks.indices) positions[tasks[i].id] = i
        sourcePositionsCache = SourcePositions(tasks, positions)
        return positions
    }

    private fun mutate(block: (OrbitData) -> OrbitData) {
        val previous = data
        val next = block(previous)
        if (next === previous) return
        data = next
        bumpRevisions(previous)
        bumpBusinessWrite(previous, next)
        localWriteSeq += 1
        schedulePersist()
        // 仅任务/通知总开关变化会影响系统闹钟；主题/同步历史等设置写入不再
        // 触发 400ms 后的 cancelAll + 全量重排（20k 任务下是整表遍历）。
        if (next.tasks !== previous.tasks ||
            next.settings.notificationEnabled != previous.settings.notificationEnabled
        ) {
            scheduleReminderSync()
        }
    }

    /** 撤销/重做用：按增量差分应用变更（派生索引与日志落盘走同一条增量路径）。 */
    internal fun applyHistoryDelta(delta: OrbitDelta) {
        val previous = data
        val next = IncrementalJournal.apply(previous, delta)
        if (next === previous) return
        data = next
        bumpRevisions(previous)
        bumpBusinessWrite(previous, next)
        localWriteSeq += 1
        schedulePersist()
        scheduleReminderSync()
    }

    /** 撤销用：恢复变更前快照（列表结构共享；派生索引与搜索索引走同一条增量/回退路径）。 */
    fun restore(snapshot: OrbitData) {
        val previous = data
        taskListCache.clear()
        statsCache.clear()
        insightsCache.clear()
        taskListMemo = null
        statsMemo = null
        insightsMemo = null
        eisenhowerMemo = null
        weeklyReviewMemo = null
        dayPlanMemo = null
        data = snapshot
        bumpRevisions(previous)
        bumpBusinessWrite(previous, snapshot)
        schedulePersist()
        scheduleReminderSync()
    }

    // ── 系统闹钟重排（提醒生命周期）────────────────────────

    private var reminderSyncJob: Job? = null

    /**
     * 任务/提醒变更后 400ms 合并重排系统闹钟。
     *
     * 对齐 Flutter 的 dbChange → cancelAll + 全量重排口径：勾选/删除/改
     * 截止/改提醒都会撤销旧闹钟并只保留「未完成任务的未来未通知」提醒；
     * 400ms 防抖避免标题逐键编辑时每键重排。
     */
    private fun scheduleReminderSync() {
        reminderSyncJob?.cancel()
        reminderSyncJob = saveScope.launch {
            delay(400)
            runCatching { syncRemindersNow() }
        }
    }

    private fun syncRemindersNow() {
        ReminderPlatform.cancelAll()
        if (!settings.notificationEnabled) return
        val now = Clock.System.now().toEpochMilliseconds()
        // 第四十六轮：只遍历带提醒任务的 REMINDER 倒排候选，不再每次任务变更后全表扫描。
        pendingReminders(now).forEach { (task, reminder) ->
            ReminderPlatform.schedule(
                ReminderSchedule(
                    reminderId = reminder.id,
                    taskId = task.id,
                    atMillis = reminder.remindAt,
                    title = task.title,
                    body = if (reminder.isConstant) "持续提醒" else "提醒时间到",
                    intervalMs = if (reminder.isConstant) reminder.intervalMs ?: 0L else 0L,
                ),
            )
        }
    }

    // ── 读 ────────────────────────────────────────────────

    // 派生索引按源列表引用整体发布：一次 mutation 生成新 OrbitData，仅当
    // tasks/projects/labels/templates/filters 任一列表引用变化时才重建；
    // 设置/主题/同步历史等写入保持列表引用不变，不再触发全表重建（20k 任务场景）。
    // 单对象发布 + @Volatile 保证后台线程（提醒/备份/同步）读到完整索引，不出现半成品。
    /**
     * 任务 id → Task 的持久查找表：同序更新以少量 overlay 层叠加在旧表上，
     * 避免每次编辑复制 100k 映射；层数达到阈值时折叠回完整 HashMap。
     */
    private class TaskLookup(
        private val base: Map<Long, Task>,
        private val overlays: List<Map<Long, Task?>> = emptyList(),
    ) {
        operator fun get(id: Long): Task? {
            for (i in overlays.indices.reversed()) {
                val layer = overlays[i]
                if (layer.containsKey(id)) return layer[id]
            }
            return base[id]
        }

        fun getValue(id: Long): Task = get(id) ?: throw NoSuchElementException("Task $id 不存在")

        fun withOverlay(changes: Map<Long, Task?>): TaskLookup {
            if (changes.isEmpty()) return this
            val next = overlays + changes
            return if (next.size >= TASK_LOOKUP_OVERLAY_LIMIT) {
                val merged = HashMap<Long, Task>(base.size)
                merged.putAll(base)
                for (overlay in next) {
                    for ((id, task) in overlay) {
                        if (task == null) merged.remove(id) else merged[id] = task
                    }
                }
                TaskLookup(merged)
            } else {
                TaskLookup(base, next)
            }
        }

        companion object {
            private const val TASK_LOOKUP_OVERLAY_LIMIT = 12
        }
    }

    private class DerivedIndexes(
        val tasksSource: List<Task>,
        val projectsSource: List<Project>,
        val labelsSource: List<Label>,
        val templatesSource: List<TaskTemplate>,
        val filtersSource: List<SavedFilter>,
        val activeTasks: List<Task>,
        val allActiveTasks: List<Task>,
        val trashTasks: List<Task>,
        val aliveProjects: List<Project>,
        val activeProjects: List<Project>,
        val archivedProjects: List<Project>,
        val archivedIds: Set<Long>,
        val sortedProjects: List<Project>,
        val aliveLabels: List<Label>,
        val aliveTemplates: List<TaskTemplate>,
        val aliveFilters: List<SavedFilter>,
        val taskById: TaskLookup,
        val projectById: Map<Long, Project>,
        val labelById: Map<Long, Label>,
        val openCounts: Map<Long, Int>,
        val projectTotals: Map<Long, Int>,
        val allOpen: Int,
        val statsAccumulator: StatsAccumulator,
        /** 当前任务表的最小 position（新建任务取它 - 1，避免每次创建全表扫描）。 */
        val minTaskPosition: Int,
        /** 小组件 Top-7 按日缓存（第五十轮；懒构建 + 派生增量维护，insights 读取 O(1)）。 */
        val widgetTopCache: WidgetTopCache = WidgetTopCache(),
        /** 三个归属列表的 id → 下标定位表（懒构建；同序更新复用，结构变化后置空）。 */
        initialActivePositions: Map<Long, Int>? = null,
        initialAllActivePositions: Map<Long, Int>? = null,
        initialTrashPositions: Map<Long, Int>? = null,
    ) {
        @Volatile
        private var activePositionsCache: Map<Long, Int>? = initialActivePositions

        @Volatile
        private var allActivePositionsCache: Map<Long, Int>? = initialAllActivePositions

        @Volatile
        private var trashPositionsCache: Map<Long, Int>? = initialTrashPositions

        fun activePositions(): Map<Long, Int> {
            val cached = activePositionsCache
            if (cached != null) return cached
            val built = positionsOf(activeTasks)
            activePositionsCache = built
            return built
        }

        fun allActivePositions(): Map<Long, Int> {
            val cached = allActivePositionsCache
            if (cached != null) return cached
            val built = positionsOf(allActiveTasks)
            allActivePositionsCache = built
            return built
        }

        fun trashPositions(): Map<Long, Int> {
            val cached = trashPositionsCache
            if (cached != null) return cached
            val built = positionsOf(trashTasks)
            trashPositionsCache = built
            return built
        }

        fun cachedActivePositions(): Map<Long, Int>? = activePositionsCache

        fun cachedAllActivePositions(): Map<Long, Int>? = allActivePositionsCache

        fun cachedTrashPositions(): Map<Long, Int>? = trashPositionsCache

        private fun positionsOf(list: List<Task>): Map<Long, Int> {
            if (list.isEmpty()) return emptyMap()
            val positions = HashMap<Long, Int>(list.size * 2)
            for (i in list.indices) positions[list[i].id] = i
            return positions
        }
    }

    @Volatile
    private var derivedIndexes: DerivedIndexes? = null

    /** 小组件 Top-7 缓存状态：某日的前 7 条未完成且截止 <= 该日的任务（按 Widget 口径排序）。 */
    private class WidgetTopState(
        val day: Int,
        val tasks: List<Task>,
    )

    /**
     * 派生快照内的小组件 Top-7 缓存槽（第五十轮）：`state` 为不可变快照引用，
     * 首次 `insights(today)` 按日全量构建，后续派生增量更新只对变更任务做 O(k)
     * 维护（未触及 Top-7 排序键时不重扫全表）。
     */
    private class WidgetTopCache {
        @Volatile
        var state: WidgetTopState? = null
    }

    /** 测试/记分板用：完整派生索引重建次数（增量路径不应递增）。 */
    internal var fullDerivedRebuildCount: Long = 0L
        private set

    /** 搜索文档索引（首次搜索构建；同序更新与首尾增删/回收站移入移出增量维护）。 */
    @Volatile
    private var searchIndex: SearchIndex? = null

    /** 结构化过滤倒排索引（首次结构化检索/关键词筛选/摘要列表构建；增量 overlay 维护）。 */
    @Volatile
    private var filterIndex: TaskFilterIndex? = null

    /** activeTasks id → 列表下标缓存（同 revision 查询复用；结构变化后按 source 引用失效）。 */
    private class ActiveOrderIndex(
        val source: List<Task>,
        val positions: Map<Long, Int>,
    )

    @Volatile
    private var activeOrderIndex: ActiveOrderIndex? = null

    private fun activeOrderOf(tasks: List<Task>): Map<Long, Int> {
        val derived = derivedIndexes
        if (derived != null && derived.activeTasks === tasks) return derived.activePositions()
        val cached = activeOrderIndex
        if (cached != null && cached.source === tasks) return cached.positions
        val positions = HashMap<Long, Int>(tasks.size * 2)
        for (i in tasks.indices) positions[tasks[i].id] = i
        activeOrderIndex = ActiveOrderIndex(tasks, positions)
        return positions
    }

    // bounded: 32 项 LRU（有界投影缓存，随 revision 键淘汰；不持久化）
    private val taskListCache = BoundedProjectionCache<TaskListKey, List<Task>>(32)

    // bounded: 16 项 LRU（统计摘要按任务/项目 revision + 年/日缓存）
    private val statsCache = BoundedProjectionCache<StatsKey, StatsSummary>(16)

    // bounded: 4 项 LRU（根装配摘要按 revision + 日缓存）
    private val insightsCache = BoundedProjectionCache<InsightsKey, AppInsights>(4)

    private data class TaskListKey(
        val tasksRevision: Long,
        val projectsRevision: Long,
        val spec: cn.wait.orbit.cmp.data.model.TaskListSpec,
        val options: cn.wait.orbit.cmp.data.model.TaskListOptions,
        val projectIds: Set<Long>,
    )

    private data class StatsKey(
        val tasksRevision: Long,
        val projectsRevision: Long,
        val year: Int,
        val todayDay: Int,
    )

    private data class InsightsKey(
        val tasksRevision: Long,
        val projectsRevision: Long,
        val todayDay: Int,
    )

    /** 周回顾单槽 memo 键（第五十八轮）：项目范围（可空）与本地日参与键控。 */
    private data class WeeklyReviewKey(
        val tasksRevision: Long,
        val projectsRevision: Long,
        val today: Int,
        val projectId: Long?,
    )

    // 单槽快路径（第四十四轮）：同 revision + 同查询的高频刷新直接命中 @Volatile 引用，
    // 不做 LRU 列表线性查找与键装箱；未命中再落有界缓存。
    private class TaskListMemo(
        val key: TaskListKey,
        val value: List<Task>,
    )

    private class StatsMemo(
        val key: StatsKey,
        val value: StatsSummary,
    )

    private class InsightsMemo(
        val key: InsightsKey,
        val value: AppInsights,
    )

    private class HomeSummaryMemo(
        val key: InsightsKey,
        val value: HomeSummary,
    )

    private class EisenhowerMemo(
        val key: InsightsKey,
        val value: Map<EisenhowerQuadrant, List<Task>>,
    )

    private class WeeklyReviewMemo(
        val key: WeeklyReviewKey,
        val value: WeeklyReviewBuckets,
    )

    /** 规划今天单槽 memo 键（第六十轮）：偏好、本地基准日与当日分钟共同键控。 */
    private data class DayPlanKey(
        val tasksRevision: Long,
        val prefs: DayPlanPrefs,
        val today: Int,
        val nowMinute: Int,
    )

    private class DayPlanMemo(
        val key: DayPlanKey,
        val value: DayPlan,
    )

    @Volatile
    private var taskListMemo: TaskListMemo? = null

    @Volatile
    private var statsMemo: StatsMemo? = null

    @Volatile
    private var insightsMemo: InsightsMemo? = null

    @Volatile
    private var homeSummaryMemo: HomeSummaryMemo? = null

    @Volatile
    private var eisenhowerMemo: EisenhowerMemo? = null

    @Volatile
    private var weeklyReviewMemo: WeeklyReviewMemo? = null

    @Volatile
    private var dayPlanMemo: DayPlanMemo? = null

    private fun reconcileSearchIndex(
        previous: DerivedIndexes?,
        next: DerivedIndexes,
    ) {
        val current = searchIndex ?: return
        searchIndex = if (previous == null) null else current.updated(previous.activeTasks, next.activeTasks)
    }

    private fun singleChangedActiveIndex(
        cached: DerivedIndexes,
        delta: IdListDelta<Task>,
        activeOut: List<Task>,
        activeUpdatedAtChanged: Boolean,
        generalListRebuild: Boolean,
    ): Int? {
        if (!activeUpdatedAtChanged || generalListRebuild) return null
        if (delta.update.size != 1 || delta.prepend.isNotEmpty() || delta.append.isNotEmpty() || delta.remove.isNotEmpty()) {
            return null
        }
        val id = delta.update[0].id
        val index = cached.activePositions()[id] ?: return null
        if (cached.activeTasks.getOrNull(index)?.id != id) return null
        if (activeOut.getOrNull(index)?.id != id) return null
        return index
    }

    private fun derived(): DerivedIndexes {
        val current = data
        val cached = derivedIndexes
        if (cached != null &&
            cached.tasksSource === current.tasks &&
            cached.projectsSource === current.projects &&
            cached.labelsSource === current.labels &&
            cached.templatesSource === current.templates &&
            cached.filtersSource === current.savedFilters
        ) {
            return cached
        }
        if (cached != null) {
            tryIncrementalTaskIndexes(cached, current)?.let {
                derivedIndexes = it
                return it
            }
        }
        fullDerivedRebuildCount += 1
        val aliveProjects = current.projects.filter { it.deletedAt == null }
        val activeProjects = aliveProjects.filter { !it.archived }
        val archivedProjects = aliveProjects.filter { it.archived }
        val archivedIds = archivedProjects.mapTo(HashSet()) { it.id }
        val active = ArrayList<Task>(current.tasks.size)
        val allActive = ArrayList<Task>(current.tasks.size)
        val trash = ArrayList<Task>()
        val taskById = HashMap<Long, Task>(current.tasks.size * 2)
        val open = HashMap<Long, Int>()
        val totals = HashMap<Long, Int>()
        var allOpen = 0
        var minTaskPosition = Int.MAX_VALUE
        for (task in current.tasks) {
            taskById[task.id] = task
            if (task.position < minTaskPosition) minTaskPosition = task.position
            if (task.inTrash) {
                trash += task
            } else {
                allActive += task
                // 聚合视图/计数/统计/搜索排除已归档项目任务（对齐 core generic_repo）；
                // 项目视图按 spec.projectId 主动进入时改用 allActiveTasks 放行。
                val pid = task.projectId
                if (pid != null && pid in archivedIds) continue
                active += task
                if (pid == null) continue
                totals[pid] = (totals[pid] ?: 0) + 1
                if (!task.done) {
                    open[pid] = (open[pid] ?: 0) + 1
                    allOpen++
                }
            }
        }
        val sortedProjects = activeProjects.sortedWith(
            compareBy<Project> { it.parentId != null }.thenBy { it.sortOrder },
        )
        val aliveLabels = current.labels.filter { it.deletedAt == null }
        val aliveTemplates = current.templates.filter { it.deletedAt == null }
        val aliveFilters = current.savedFilters.filter { it.deletedAt == null }
        val built = DerivedIndexes(
            tasksSource = current.tasks,
            projectsSource = current.projects,
            labelsSource = current.labels,
            templatesSource = current.templates,
            filtersSource = current.savedFilters,
            activeTasks = active,
            allActiveTasks = allActive,
            trashTasks = trash,
            aliveProjects = aliveProjects,
            activeProjects = activeProjects,
            archivedProjects = archivedProjects,
            archivedIds = archivedIds,
            sortedProjects = sortedProjects,
            aliveLabels = aliveLabels,
            aliveTemplates = aliveTemplates,
            aliveFilters = aliveFilters,
            taskById = TaskLookup(taskById),
            projectById = aliveProjects.associateBy { it.id },
            labelById = aliveLabels.associateBy { it.id },
            openCounts = open,
            projectTotals = totals,
            allOpen = allOpen,
            statsAccumulator = StatsAccumulator.fromTasks(active),
            minTaskPosition = minTaskPosition,
        )
        derivedIndexes = built
        reconcileSearchIndex(cached, built)
        // 全量重建后过滤索引的旧 posting 与源列表不再对应，置空后按需懒重建。
        filterIndex = null
        return built
    }

    /**
     * 任务表增量派生快速路径：同序字段更新，以及新建/重复派生（首尾新增）、
     * 软删/恢复（回收站归属翻转）等结构变更都不再触发全量重建；仅列表顺序
     * 重排、项目/标签等其它表变化或无法表达的结构变化回退全量重建。
     *
     * 列表结构不变时原地替换受影响项；首尾新增直接拼接到对应归属桶头部/尾部；
     * 回收站移入移出与物理删除时按 current.tasks 单趟重建三个归属列表（只做
     * 引用级扫描，不重建映射/统计/搜索文档）。计数、统计累加器与搜索文档均按
     * 实际变化的 active 任务 O(k) 维护。
     */
    private fun tryIncrementalTaskIndexes(cached: DerivedIndexes, current: OrbitData): DerivedIndexes? {
        if (cached.projectsSource !== current.projects ||
            cached.labelsSource !== current.labels ||
            cached.templatesSource !== current.templates ||
            cached.filtersSource !== current.savedFilters
        ) {
            return null
        }
        val delta = IncrementalJournal.diffTasks(cached.tasksSource, current.tasks) ?: return null
        if (delta.update.isEmpty() && delta.prepend.isEmpty() && delta.append.isEmpty() && delta.remove.isEmpty()) {
            return null
        }

        fun isAllActive(task: Task): Boolean = !task.inTrash

        fun isActive(task: Task): Boolean =
            !task.inTrash && (task.projectId == null || task.projectId !in cached.archivedIds)

        val changes =
            ArrayList<Pair<Task?, Task?>>(
                delta.update.size + delta.remove.size + delta.prepend.size + delta.append.size,
            )
        val activeInPlace = LinkedHashMap<Long, Task>(delta.update.size)
        val allActiveInPlace = LinkedHashMap<Long, Task>(delta.update.size)
        val trashInPlace = LinkedHashMap<Long, Task>(delta.update.size)
        val activeDocs = LinkedHashMap<Long, Task>(delta.update.size + delta.prepend.size + delta.append.size + 1)
        val removedActive = ArrayList<Task>(delta.update.size + delta.remove.size)
        val addedActive = ArrayList<Task>(delta.update.size + delta.prepend.size + delta.append.size)
        var existingMembershipChanged = false
        var activeMembershipChanged =
            delta.prepend.isNotEmpty() || delta.append.isNotEmpty() || delta.remove.isNotEmpty()
        var activeUpdatedAtChanged = false
        var countersAffect = false

        for (task in delta.update) {
            val old = cached.taskById[task.id] ?: return null
            changes += old to task
            val oldAll = isAllActive(old)
            val newAll = isAllActive(task)
            val oldActive = isActive(old)
            val newActive = isActive(task)
            if (oldAll != newAll || oldActive != newActive) existingMembershipChanged = true
            if (oldActive != newActive) activeMembershipChanged = true
            if (oldActive && newActive) activeInPlace[task.id] = task
            if (oldAll && newAll) allActiveInPlace[task.id] = task
            if (old.inTrash && task.inTrash) trashInPlace[task.id] = task
            if (oldActive) removedActive += old
            if (newActive) {
                addedActive += task
                activeDocs[task.id] = task
                if (oldActive && old.updatedAt != task.updatedAt) activeUpdatedAtChanged = true
            }
            if (oldActive != newActive ||
                (oldActive && (old.projectId != task.projectId || old.done != task.done))
            ) {
                countersAffect = true
            }
        }
        for (id in delta.remove) {
            val old = cached.taskById[id] ?: return null
            changes += old to null
            if (isActive(old)) {
                removedActive += old
                countersAffect = true
            }
        }
        for (task in delta.prepend + delta.append) {
            changes += null to task
            if (isActive(task)) {
                addedActive += task
                activeDocs[task.id] = task
                countersAffect = true
            }
        }

        fun replaceAll(
            list: List<Task>,
            updates: Map<Long, Task>,
            positionsProvider: () -> Map<Long, Int>,
        ): List<Task> {
            if (updates.isEmpty()) return list
            val positions = positionsProvider()
            val copy = ArrayList(list)
            var changed = false
            for ((id, task) in updates) {
                val index = positions[id]
                if (index != null && index in copy.indices && copy[index].id == id) {
                    if (copy[index] !== task) {
                        copy[index] = task
                        changed = true
                    }
                } else {
                    for (i in copy.indices) {
                        if (copy[i].id == id) {
                            copy[i] = task
                            changed = true
                            break
                        }
                    }
                }
            }
            return if (changed) copy else list
        }

        fun compose(
            head: List<Task>,
            base: List<Task>,
            tail: List<Task>,
        ): List<Task> =
            if (head.isEmpty() && tail.isEmpty()) {
                base
            } else {
                ArrayList<Task>(head.size + base.size + tail.size).also {
                    it.addAll(head)
                    it.addAll(base)
                    it.addAll(tail)
                }
            }

        val generalListRebuild = delta.remove.isNotEmpty() || existingMembershipChanged
        val activeOut: List<Task>
        val allActiveOut: List<Task>
        val trashOut: List<Task>
        val activePositionsOut: Map<Long, Int>?
        val allActivePositionsOut: Map<Long, Int>?
        val trashPositionsOut: Map<Long, Int>?
        if (generalListRebuild) {
            // 成员归属变化：单趟引用扫描重建三个归属列表，保证 restored/deleted 任务回到
            // 与 current.tasks 一致的原始顺序；不做 HashMap/统计/搜索文档重建。
            val active = ArrayList<Task>(current.tasks.size)
            val allActive = ArrayList<Task>(current.tasks.size)
            val trash = ArrayList<Task>()
            for (task in current.tasks) {
                if (task.inTrash) {
                    trash += task
                } else {
                    allActive += task
                    if (isActive(task)) active += task
                }
            }
            activeOut = active
            allActiveOut = allActive
            trashOut = trash
            activePositionsOut = null
            allActivePositionsOut = null
            trashPositionsOut = null
        } else {
            val activeBase = replaceAll(cached.activeTasks, activeInPlace) { cached.activePositions() }
            val allActiveBase = replaceAll(cached.allActiveTasks, allActiveInPlace) { cached.allActivePositions() }
            val trashBase = replaceAll(cached.trashTasks, trashInPlace) { cached.trashPositions() }
            activeOut =
                compose(
                    delta.prepend.filter(::isActive),
                    activeBase,
                    delta.append.filter(::isActive),
                )
            allActiveOut =
                compose(
                    delta.prepend.filter(::isAllActive),
                    allActiveBase,
                    delta.append.filter(::isAllActive),
                )
            trashOut =
                compose(
                    delta.prepend.filter { it.inTrash },
                    trashBase,
                    delta.append.filter { it.inTrash },
                )
            if (delta.prepend.isEmpty() && delta.append.isEmpty()) {
                // 仅同序字段更新：列表下标不变，直接复用定位表（懒构建时保持为空，零分配）。
                activePositionsOut = cached.cachedActivePositions()
                allActivePositionsOut = cached.cachedAllActivePositions()
                trashPositionsOut = cached.cachedTrashPositions()
            } else {
                // 首尾增删会平移下标：定位表留空，下次访问按新列表懒重建。
                activePositionsOut = null
                allActivePositionsOut = null
                trashPositionsOut = null
            }
        }

        var openOut = cached.openCounts
        var totalsOut = cached.projectTotals
        var allOpen = cached.allOpen
        if (countersAffect) {
            val open = HashMap(cached.openCounts)
            val totals = HashMap(cached.projectTotals)

            fun addCounter(task: Task) {
                if (!isActive(task)) return
                val pid = task.projectId ?: return
                totals[pid] = (totals[pid] ?: 0) + 1
                if (!task.done) {
                    open[pid] = (open[pid] ?: 0) + 1
                    allOpen++
                }
            }

            fun removeCounter(task: Task) {
                if (!isActive(task)) return
                val pid = task.projectId ?: return
                val total = (totals[pid] ?: 0) - 1
                if (total > 0) totals[pid] = total else totals.remove(pid)
                if (!task.done) {
                    val left = (open[pid] ?: 0) - 1
                    if (left > 0) open[pid] = left else open.remove(pid)
                    allOpen--
                }
            }

            for ((old, new) in changes) {
                if (old != null) removeCounter(old)
                if (new != null) addCounter(new)
            }
            openOut = open
            totalsOut = totals
        }

        // 小组件 Top-7 缓存跨派生版本增量维护：仅在已按某日构建过时推进，
        // 未触及 Top-7 排序键时 O(k)，否则按新 active 列表重算该日 Top-7。
        val nextWidgetTopCache = WidgetTopCache()
        cached.widgetTopCache.state?.let { previous ->
            nextWidgetTopCache.state = advanceWidgetTop(previous, changes, activeOut, ::isActive)
        }
        val lookupChanges = HashMap<Long, Task?>()
        for ((old, new) in changes) {
            if (new != null) {
                lookupChanges[new.id] = new
            } else if (old != null) {
                lookupChanges[old.id] = null
            }
        }
        var minTaskPosition = cached.minTaskPosition
        for ((_, new) in changes) {
            if (new != null && new.position < minTaskPosition) minTaskPosition = new.position
        }

        val built =
            DerivedIndexes(
                tasksSource = current.tasks,
                projectsSource = current.projects,
                labelsSource = current.labels,
                templatesSource = current.templates,
                filtersSource = current.savedFilters,
                activeTasks = activeOut,
                allActiveTasks = allActiveOut,
                trashTasks = trashOut,
                aliveProjects = cached.aliveProjects,
                activeProjects = cached.activeProjects,
                archivedProjects = cached.archivedProjects,
                archivedIds = cached.archivedIds,
                sortedProjects = cached.sortedProjects,
                aliveLabels = cached.aliveLabels,
                aliveTemplates = cached.aliveTemplates,
                aliveFilters = cached.aliveFilters,
                taskById = cached.taskById.withOverlay(lookupChanges),
                projectById = cached.projectById,
                labelById = cached.labelById,
                openCounts = if (countersAffect) openOut else cached.openCounts,
                projectTotals = if (countersAffect) totalsOut else cached.projectTotals,
                allOpen = allOpen,
                statsAccumulator =
                    if (removedActive.isEmpty() && addedActive.isEmpty()) {
                        cached.statsAccumulator
                    } else {
                        cached.statsAccumulator.applyDelta(removedActive, addedActive)
                    },
                minTaskPosition = minTaskPosition,
                widgetTopCache = nextWidgetTopCache,
                initialActivePositions = activePositionsOut,
                initialAllActivePositions = allActivePositionsOut,
                initialTrashPositions = trashPositionsOut,
            )
        val changedActiveIndex = singleChangedActiveIndex(cached, delta, activeOut, activeUpdatedAtChanged, generalListRebuild)
        val currentSearch = searchIndex
        if (currentSearch != null) {
            searchIndex =
                currentSearch.withChanges(
                    previous = cached.activeTasks,
                    next = activeOut,
                    updates = activeDocs,
                    structural = activeMembershipChanged,
                    updatedAtChanged = activeUpdatedAtChanged,
                    changedActiveIndex = changedActiveIndex,
                )
        }
        filterIndex?.let { currentFilter ->
            val filterChanged = ArrayList<Task>(changes.size)
            for ((old, new) in changes) {
                if (new == null || !isActive(new)) continue
                if (old == null || !isActive(old) || TaskFilterIndex.changed(old, new)) filterChanged += new
            }
            filterIndex =
                currentFilter.withChanges(
                    next = activeOut,
                    changed = filterChanged,
                    structural = activeMembershipChanged,
                )
        }
        return built
    }


    val tasks: List<Task> get() = data.tasks
    val projects: List<Project> get() = derived().aliveProjects
    val labels: List<Label> get() = derived().aliveLabels
    val templates: List<TaskTemplate> get() = derived().aliveTemplates
    val savedFilters: List<SavedFilter> get() = derived().aliveFilters
    val settings: AppSettings get() = data.settings

    val activeTasks: List<Task> get() = derived().activeTasks
    /** 非回收站全量任务（含已归档项目；项目视图主动进入时放行，对齐 core project_id 谓词）。 */
    val allActiveTasks: List<Task> get() = derived().allActiveTasks
    val trashTasks: List<Task> get() = derived().trashTasks
    val activeProjects: List<Project> get() = derived().activeProjects
    val archivedProjects: List<Project> get() = derived().archivedProjects

    fun task(id: Long): Task? = derived().taskById.get(id)
    fun project(id: Long?): Project? = if (id == null) null else derived().projectById[id]
    fun label(id: Long): Label? = derived().labelById[id]
    fun labelsOf(task: Task): List<Label> {
        val cache = derived().labelById
        return task.labelIds.mapNotNull(cache::get)
    }
    fun subtaskProgress(task: Task): Pair<Int, Int> =
        task.subtasks.count { it.done } to task.subtasks.size

    fun openCount(projectId: Long): Int = derived().openCounts[projectId] ?: 0

    fun allOpenTaskCount(): Int = derived().allOpen

    fun projectTaskCount(projectId: Long): Int = derived().projectTotals[projectId] ?: 0

    fun sortedProjects(): List<Project> = derived().sortedProjects

    /** 列表投影（有界缓存 + 单槽快路径）：同一 revision + 查询条件下复用筛选/排序结果。 */
    fun taskList(
        spec: TaskListSpec,
        options: TaskListOptions,
        projectIds: Set<Long> = emptySet(),
    ): List<Task> {
        val key = TaskListKey(tasksRevision, projectsRevision, spec, options, projectIds)
        val memo = taskListMemo
        if (memo != null && memo.key == key) return memo.value
        val source = if (spec.projectId != null) allActiveTasks else activeTasks
        fun memoEmpty(): List<Task> {
            val empty = emptyList<Task>()
            taskListMemo = TaskListMemo(key, empty)
            return empty
        }
        var allowedIds: LongHashSet? = null
        if (options.keyword.isNotBlank() && spec.projectId == null) {
            // 关键词倒排先判（未命中 O(查询长度) 早退），避免为结构化视图先构建大候选集。
            val candidates = ensureSearchIndex(activeTasks).candidates(options.keyword.lowercase())
            if (candidates is SearchCandidates.None) return memoEmpty()
            if (candidates is SearchCandidates.Ids) allowedIds = candidates.ids
        }
        if (spec.projectId == null) {
            // 第四十六轮：结构化视图/页内筛选/保存条件走过滤倒排候选剪枝；未命中
            // 直接返回空，命中与关键词候选求交集（精确匹配仍在 TaskQuery 内）。
            val listCandidates =
                ensureFilterIndex(activeTasks).listCandidates(spec, options, projectIds, todayLocal().epochDay())
            if (listCandidates is SearchCandidates.None) return memoEmpty()
            if (listCandidates is SearchCandidates.Ids) {
                val currentIds = allowedIds
                if (currentIds == null) {
                    allowedIds = listCandidates.ids
                } else {
                    when (
                        val merged =
                            TaskFilterIndex.intersect(SearchCandidates.Ids(currentIds), listCandidates)
                    ) {
                        SearchCandidates.None -> return memoEmpty()
                        is SearchCandidates.Ids -> allowedIds = merged.ids
                        SearchCandidates.Sequential -> Unit
                    }
                }
            }
        }
        val allowed = allowedIds
        val value =
            taskListCache.getOrPut(key) {
                if (allowed != null) {
                    // 命中候选足够小（< 源表 1/4）时只收集候选任务进精确过滤（O(k log k) + 排序），
                    // 避免每次 revision 重算仍遍历全表做成员判定；大候选维持原全表趟序。
                    if (allowed.size * 4 < source.size) {
                        TaskQuery.filter(tasksAllowedInOrder(source, allowed), spec, options, projectIds)
                    } else {
                        TaskQuery.filterWithCandidates(source, spec, options, projectIds, allowed)
                    }
                } else {
                    TaskQuery.filter(source, spec, options, projectIds)
                }
            }
        taskListMemo = TaskListMemo(key, value)
        return value
    }

    /** 候选 id 按源表顺序收集任务（小候选 O(k log k)，避免命中路径退化为全表扫描）。 */
    private fun tasksAllowedInOrder(
        source: List<Task>,
        allowed: LongHashSet,
    ): List<Task> {
        val order = activeOrderOf(source)
        val indices = ArrayList<Int>(minOf(allowed.size, source.size))
        allowed.forEach { id ->
            val index = order[id] ?: return@forEach
            indices += index
        }
        if (indices.isEmpty()) return emptyList()
        if (indices.size > 1) indices.sort()
        val out = ArrayList<Task>(indices.size)
        for (index in indices) out += source[index]
        return out
    }

    /** 统计聚合（增量累加器 + 单槽快路径 + 有界摘要缓存，口径与 [StatsCalc.aggregate] 一致）。 */
    fun stats(
        year: Int,
        today: kotlinx.datetime.LocalDate = todayLocal(),
    ): StatsSummary {
        val key = StatsKey(tasksRevision, projectsRevision, year, today.epochDay())
        val memo = statsMemo
        if (memo != null && memo.key == key) return memo.value
        val value =
            statsCache.getOrPut(key) {
                val current = derived()
                current.statsAccumulator.toSummary(current.aliveProjects, year, today)
            }
        statsMemo = StatsMemo(key, value)
        return value
    }

    /** 根装配摘要：单槽快路径 + 有界缓存（底栏/启动器角标、每日摘要正文与小组件快照）。 */
    fun insights(today: Int = todayLocal().epochDay()): AppInsights {
        val key = InsightsKey(tasksRevision, projectsRevision, today)
        val memo = insightsMemo
        if (memo != null && memo.key == key) return memo.value
        val current = derived()
        val value =
            insightsCache.getOrPut(key) {
                val summary = current.statsAccumulator.homeSummary(today)
                val top = widgetTopFor(current, today)
                AppInsights(
                    todayActionCount = summary.todayActionCount,
                    digestBody = summary.digestBody,
                    widgetSnapshot =
                        cn.wait.orbit.cmp.core.platform.WidgetSnapshot(
                            updatedAt = 0L,
                            count = summary.todayActionCount,
                            items =
                                top.map {
                                    cn.wait.orbit.cmp.core.platform.WidgetItem(
                                        id = it.id,
                                        title = it.title,
                                        priority = it.priority,
                                        done = it.done,
                                    )
                                },
                        ),
                )
            }
        insightsMemo = InsightsMemo(key, value)
        return value
    }

    /**
     * 小组件 Top-7 缓存读取（第五十轮）：同一天命中 `WidgetTopCache` 直接返回（O(1)），
     * 首次/跨日按 active 列表构建一次并写回缓存。结果与 `AppInsightsCalc.compute`
     * 的 widget 段逐项一致（同一 [compareWidgetOrder] 口径）。
     */
    private fun widgetTopFor(
        current: DerivedIndexes,
        today: Int,
    ): List<Task> {
        val cached = current.widgetTopCache.state
        if (cached != null && cached.day == today) return cached.tasks
        val top = computeWidgetTop(current.activeTasks, today)
        current.widgetTopCache.state = WidgetTopState(today, top)
        return top
    }

    /**
     * 派生增量路径推进小组件 Top-7：只重排变更任务（O(k)），不重扫全表。
     * 仅当旧 Top-7 成员退出候选集（完成/删除/改期出界）或排序键（priority/due）变化
     * 时回退按新 active 列表重算（保证可能被 Top-7 外候选反超的场景仍精确）。
     */
    private fun advanceWidgetTop(
        previous: WidgetTopState,
        changes: List<Pair<Task?, Task?>>,
        activeOut: List<Task>,
        isActive: (Task) -> Boolean,
    ): WidgetTopState {
        val day = previous.day
        val previousIds = HashSet<Long>(previous.tasks.size * 2)
        for (task in previous.tasks) previousIds += task.id
        val changedById = HashMap<Long, Task?>(changes.size * 2)
        var refill = false
        for ((old, new) in changes) {
            val id = new?.id ?: old?.id ?: continue
            changedById[id] = new
            if (id !in previousIds) continue
            val newDue = new?.dueDate
            if (new == null || !isActive(new) || new.done || newDue == null || newDue > day) {
                refill = true
            } else if (old == null || old.priority != new.priority || old.dueDate != new.dueDate) {
                refill = true
            }
        }
        if (refill) return WidgetTopState(day, computeWidgetTop(activeOut, day))
        if (changedById.isEmpty()) return previous
        val next = ArrayList<Task>(8)
        for (task in previous.tasks) {
            if (changedById.containsKey(task.id)) {
                val updated = changedById[task.id] ?: continue
                if (!isActive(updated) || updated.done) continue
                val due = updated.dueDate ?: continue
                if (due > day) continue
                next += updated
            } else {
                next += task
            }
        }
        for ((_, new) in changes) {
            val task = new ?: continue
            if (task.id in previousIds) continue
            if (!isActive(task) || task.done) continue
            val due = task.dueDate ?: continue
            if (due > day) continue
            offerWidgetTop(next, task)
        }
        return WidgetTopState(day, next)
    }

    /**
     * 根装配 O(1) 计数/摘要（第四十八轮）：今日待办数、今日完成与摘要正文直接取
     * [StatsAccumulator] 直方图（不扫描任务表），底栏今日角标、启动器角标与每日摘要
     * 改吃此单槽快路径；[insights] 保留给桌面小组件快照（含前 7 条任务列表）。
     */
    fun homeSummary(today: Int = todayLocal().epochDay()): HomeSummary {
        val key = InsightsKey(tasksRevision, projectsRevision, today)
        val memo = homeSummaryMemo
        if (memo != null && memo.key == key) return memo.value
        val value = derived().statsAccumulator.homeSummary(today)
        homeSummaryMemo = HomeSummaryMemo(key, value)
        return value
    }

    /** 今日上下文摘要（完成数 + 今日已排时长）：增量直方图 O(1)，替代 UI 全表扫描。 */
    fun todaySummary(today: Int = todayLocal().epochDay()): TodaySummary =
        derived().statsAccumulator.todaySummary(today)

    /** 每日摘要正文 O(1)（第五十一轮）：复用 [homeSummary] 直方图，替代界面层 DigestLogic.body 全表扫描。 */
    fun digestBody(today: Int = todayLocal().epochDay()): String = homeSummary(today).digestBody

    /**
     * 桌面小组件快照 O(1)（第五十一轮）：复用 [insights] 增量缓存（摘要计数 + Top-7），
     * 替代界面层 WidgetSnapshotBuilder.build 的全表过滤 + 全量排序；只刷新 updatedAt。
     */
    fun widgetSnapshot(
        today: Int = todayLocal().epochDay(),
        now: Long = nowEpochMillis(),
    ): cn.wait.orbit.cmp.core.platform.WidgetSnapshot = insights(today).widgetSnapshot.copy(updatedAt = now)

    /**
     * 四象限分桶 O(1) 缓存（第五十二轮）：同 (tasksRevision, projectsRevision, today) 命中单槽 memo，
     * 首次按 [groupEisenhower] 口径构建一次（重要=priority≥3 / 紧急=due≤今天，未完成且未删除，
     * 组内按优先级降序、截止升序）；矩阵页与后续复用方不再每次重组全表分组 + 全量排序。
     */
    fun eisenhowerBuckets(today: Int = todayLocal().epochDay()): Map<EisenhowerQuadrant, List<Task>> {
        val key = InsightsKey(tasksRevision, projectsRevision, today)
        val memo = eisenhowerMemo
        if (memo != null && memo.key == key) return memo.value
        val value = groupEisenhower(derived().activeTasks, today)
        eisenhowerMemo = EisenhowerMemo(key, value)
        return value
    }

    /** 侧栏快捷视图计数：增量直方图口径，键数级求和，不扫描任务表。 */
    fun quickViewCounts(
        views: List<QuickView> = QuickView.entries,
        today: Int = todayLocal().epochDay(),
    ): Map<QuickView, Int> = derived().statsAccumulator.quickViewCounts(views, today)

    /** 年度完成数（年视图头）：增量直方图 O(1)。 */
    fun doneCountInYear(year: Int): Int = derived().statsAccumulator.doneCountInYear(year)

    /** 未分组未完成数（侧栏未分组行计数）：增量直方图 O(1)。 */
    fun ungroupedOpenCount(): Int = derived().statsAccumulator.ungroupedOpenCount()

    /** 分诊收件箱任务（无项目、未完成）：过滤倒排候选 + 精确校验，不扫全表。 */
    fun ungroupedOpenTasks(): List<Task> {
        val current = derived()
        val active = current.activeTasks
        val candidates = ensureFilterIndex(active).ungroupedOpenCandidates()
        return when (candidates) {
            SearchCandidates.None -> emptyList()
            SearchCandidates.Sequential -> {
                val out = ArrayList<Task>()
                for (task in active) {
                    if (task.projectId == null && !task.done) out += task
                }
                out.sortWith(
                    compareByDescending<Task> { it.priority }
                        .thenBy { it.dueDate ?: Int.MAX_VALUE },
                )
                out
            }
            is SearchCandidates.Ids -> {
                val out = ArrayList<Task>()
                candidates.ids.forEach { id ->
                    val task = current.taskById[id] ?: return@forEach
                    if (task.inTrash || task.done || task.projectId != null) return@forEach
                    out += task
                }
                if (out.size > 1) {
                    val order = activeOrderOf(active)
                    out.sortWith(
                        compareByDescending<Task> { it.priority }
                            .thenBy { it.dueDate ?: Int.MAX_VALUE }
                            .thenBy { order[it.id] ?: Int.MAX_VALUE },
                    )
                }
                out
            }
        }
    }

    /**
     * 某本地日完成的任务（按 doneAt 降序、同刻保持 active 顺序）：
     * 走过滤索引 DONE_DAY posting 候选 + 精确校验，避免 UI 在每次任务变更时扫全表。
     */
    fun doneTasksOn(day: Int): List<Task> {
        val current = derived()
        val active = current.activeTasks
        val index = ensureFilterIndex(active)
        return when (val candidates = index.doneOn(day)) {
            SearchCandidates.None -> emptyList()
            SearchCandidates.Sequential ->
                active
                    .filter { it.done && it.doneAt == day }
                    .sortedByDescending { it.doneAt ?: 0 }
            is SearchCandidates.Ids -> {
                val out = ArrayList<Task>()
                val archivedIds = current.archivedIds
                candidates.ids.forEach { id ->
                    val task = current.taskById[id] ?: return@forEach
                    if (task.inTrash || !task.done || task.doneAt != day) return@forEach
                    val pid = task.projectId
                    if (pid != null && pid in archivedIds) return@forEach
                    out += task
                }
                if (out.size > 1) {
                    val order = activeOrderOf(active)
                    out.sortWith(
                        compareByDescending<Task> { it.doneAt ?: 0 }
                            .thenBy { order[it.id] ?: Int.MAX_VALUE },
                    )
                }
                out
            }
        }
    }

    /**
     * 候选集精确校验并保持 active 顺序（第四十六轮）：Ids 只校验候选 id 对应的
     * active 任务（O(k)），Sequential 维持全表谓词扫描；结果顺序与旧 active.filter 一致。
     */
    private fun activeTasksMatching(
        active: List<Task>,
        candidates: SearchCandidates,
        predicate: (Task) -> Boolean,
    ): List<Task> =
        when (candidates) {
            SearchCandidates.None -> emptyList()
            SearchCandidates.Sequential -> {
                val out = ArrayList<Task>()
                for (task in active) if (predicate(task)) out += task
                out
            }
            is SearchCandidates.Ids -> {
                val order = activeOrderOf(active)
                // 用下标集合排序（原始盒子数量只与候选数相关），避免按 Map<Long,Int> 每次
                // 比较做两次装箱查找；同时保持与旧 active.filter 相同的源列表顺序。
                val indices = ArrayList<Int>(minOf(candidates.ids.size, active.size))
                candidates.ids.forEach { id ->
                    val index = order[id] ?: return@forEach
                    if (predicate(active[index])) indices += index
                }
                if (indices.isEmpty()) return emptyList()
                if (indices.size > 1) indices.sort()
                val out = ArrayList<Task>(indices.size)
                for (index in indices) out += active[index]
                out
            }
        }

    /** 某本地日到期的活跃任务（日历选中日/时间轴/日内列表）：截止日 posting 候选 + 精确校验。 */
    fun tasksDueOn(day: Int): List<Task> {
        val current = derived()
        val active = current.activeTasks
        return activeTasksMatching(active, ensureFilterIndex(active).dueOn(day)) { it.dueDate == day }
    }

    /** 区间 [start, end] 内到期的活跃任务（月历/周档/议程分组）：区间 posting 并集 + 精确校验。 */
    fun tasksDueBetween(
        start: Int,
        end: Int,
    ): List<Task> {
        if (end < start) return emptyList()
        val current = derived()
        val active = current.activeTasks
        return activeTasksMatching(active, ensureFilterIndex(active).dueBetween(start, end)) { task ->
            val due = task.dueDate
            due != null && due in start..end
        }
    }

    /** 日历某日时间轴候选：截止日或开始日落在该日的活跃任务（并集 posting + 精确校验）。 */
    fun tasksForCalendarDay(day: Int): List<Task> {
        val current = derived()
        val active = current.activeTasks
        return activeTasksMatching(active, ensureFilterIndex(active).calendarDay(day)) { it.dueDate == day || it.startDate == day }
    }

    /** Logbook 完成历史（按 active 顺序）：DONE/项目/完成日 posting 候选 + 精确过滤。 */
    fun logbookTasks(
        todayDay: Int,
        rangeDays: Int? = null,
        projectId: Long? = null,
    ): List<Task> {
        val current = derived()
        val active = current.activeTasks
        val index = ensureFilterIndex(active)
        val since = rangeDays?.let { todayDay - it.coerceAtLeast(1) + 1 }
        val constraints = ArrayList<SearchCandidates>()
        // 先算更可能命中的约束：项目/完成日区间未命中直接 None 早退，避免无谓构建
        // DONE 大 posting 候选集；已有 Ids 约束时 DONE 不再是必需（精确谓词兜底）。
        if (projectId != null) {
            val projectCandidates = index.candidateIds(FilterPostingKey.project(projectId))
            if (projectCandidates is SearchCandidates.None) return emptyList()
            constraints += projectCandidates
        }
        if (since != null) {
            val rangeCandidates = index.doneBetween(since, Int.MAX_VALUE)
            if (rangeCandidates is SearchCandidates.None) return emptyList()
            constraints += rangeCandidates
        }
        if (constraints.none { it is SearchCandidates.Ids }) {
            constraints += index.candidateIds(FilterPostingKey.DONE)
        }
        return activeTasksMatching(active, index.combineAnd(constraints)) { task ->
            task.done &&
                !task.inTrash &&
                (projectId == null || task.projectId == projectId) &&
                (since == null || (task.doneAt ?: task.createdAt) >= since)
        }
    }

    /** 自定义条件候选（结构化倒排 + 关键词倒排求交集）；未命中 None。 */
    private fun conditionCandidates(
        active: List<Task>,
        conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions,
        today: Int,
    ): SearchCandidates {
        var candidates = ensureFilterIndex(active).conditionsCandidates(conditions, today)
        if (conditions.keyword.isNotBlank()) {
            candidates =
                TaskFilterIndex.intersect(
                    candidates,
                    ensureSearchIndex(active).candidates(conditions.keyword.lowercase()),
                )
        }
        return candidates
    }

    /** 保存筛选器 / 自定义条件任务（按 active 顺序）：条件倒排候选 + 精确匹配。 */
    fun savedFilterTasks(
        conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions,
        today: Int = todayLocal().epochDay(),
    ): List<Task> {
        val current = derived()
        val active = current.activeTasks
        val candidates = conditionCandidates(active, conditions, today)
        return activeTasksMatching(active, candidates) { TaskQuery.matchesConditions(it, conditions, today) }
    }

    /** 保存筛选器命中数（列表行内计数）：与 [savedFilterTasks] 同候选剪枝，不建结果列表。 */
    fun savedFilterCount(
        conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions,
        today: Int = todayLocal().epochDay(),
    ): Int {
        val current = derived()
        val active = current.activeTasks
        return when (val candidates = conditionCandidates(active, conditions, today)) {
            SearchCandidates.None -> 0
            SearchCandidates.Sequential -> {
                var count = 0
                for (task in active) if (TaskQuery.matchesConditions(task, conditions, today)) count++
                count
            }
            is SearchCandidates.Ids -> {
                val order = activeOrderOf(active)
                var count = 0
                candidates.ids.forEach { id ->
                    val index = order[id] ?: return@forEach
                    if (TaskQuery.matchesConditions(active[index], conditions, today)) count++
                }
                count
            }
        }
    }

    /**
     * 周回顾三组候选（逾期/无日期/停滞）：前三类走过滤倒排候选 + 精确校验，组内保持
     * active 顺序（与 [collectWeeklyReview] 逐项一致）；projectId 非空保留项目范围路径。
     *
     * 第五十八轮：同 (tasksRevision, projectsRevision, today, projectId) 命中单槽 memo，
     * 重复读取（弹层重组 / 回顾中心 / 设置页入口）不再重算候选与排序；数据变更由 revision
     * 键失效，`restore` 同步清槽。
     */
    fun weeklyReview(
        today: Int = todayLocal().epochDay(),
        projectId: Long? = null,
    ): WeeklyReviewBuckets {
        val key = WeeklyReviewKey(tasksRevision, projectsRevision, today, projectId)
        val memo = weeklyReviewMemo
        if (memo != null && memo.key == key) return memo.value
        val value = weeklyReviewComputed(today, projectId)
        weeklyReviewMemo = WeeklyReviewMemo(key, value)
        return value
    }

    /** 周回顾归集实现（未命中 memo 时调用；记分板以它为未缓存归集基线）。 */
    internal fun weeklyReviewComputed(
        today: Int = todayLocal().epochDay(),
        projectId: Long? = null,
    ): WeeklyReviewBuckets {
        if (projectId != null) {
            val scoped = derived().allActiveTasks.filter { it.projectId == projectId }
            return collectWeeklyReview(scoped, today)
        }
        val current = derived()
        val active = current.activeTasks
        val index = ensureFilterIndex(active)
        val overdue = activeTasksMatching(active, index.openOverdue(today)) { !it.done && it.dueDate != null && it.dueDate < today }
        val undated = activeTasksMatching(active, index.openNoDue()) { !it.done && it.dueDate == null }
        val stalledThreshold = today - REVIEW_STALL_DAYS
        val stalled =
            activeTasksMatching(active, index.stalledOpenCandidates(stalledThreshold)) { task ->
                !task.done && epochDayOfMillis(task.updatedAt) <= stalledThreshold
            }
        return WeeklyReviewBuckets(overdue, undated, stalled)
    }

    /** 诊断/记分板：当前派生 activeTasks 的 id → 下标定位表（验证 O(1) 写索引）。 */
    internal fun activePositionsSnapshot(): Map<Long, Int> = derived().activePositions()

    /** 新任务统一落到表头：基于派生索引缓存的最小 position 递减，避免每次创建全表扫描。 */
    private fun nextTaskPosition(): Int {
        val min = derived().minTaskPosition
        return (if (min == Int.MAX_VALUE) 0 else min) - 1
    }

    // ── 任务写 ─────────────────────────────────────────────

    fun createTask(draft: TaskDraft): Long {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        var next = data.nextId
        val taskId = next++
        val completesOnCreate = draft.status == TaskStatus.DONE
        val subtasks = draft.subtaskTitles.filter { it.isNotBlank() }.mapIndexed { index, text ->
            Subtask(next++, text, position = index)
        }
        val reminder = draft.reminderAt?.let {
            Reminder(
                id = next++,
                remindAt = it,
                intervalMs = draft.reminderIntervalMs,
                isConstant = draft.reminderConstant,
                title = draft.title,
            )
        }
        val task = Task(
            id = taskId,
            uuid = "task-$taskId-$now",
            title = draft.title.trim(),
            description = draft.description?.takeIf { it.isNotBlank() },
            projectId = draft.projectId,
            priority = draft.priority.coerceIn(0, 5),
            // 创建即完成：先以未完成落库，再走统一完成引擎派生重复任务下一期。
            status = if (completesOnCreate) TaskStatus.PENDING else draft.status,
            doneAt = if (!completesOnCreate && draft.status == TaskStatus.DONE) today else null,
            doneAtMs = if (!completesOnCreate && draft.status == TaskStatus.DONE) now else null,
            dueDate = draft.dueDate,
            dueTime = draft.dueTime,
            startDate = draft.startDate,
            durationMinutes = draft.durationMinutes,
            percentDone = draft.percentDone.coerceIn(0, 100),
            repeatDays = draft.repeatDays,
            repeatWeekdays = draft.repeatWeekdays,
            repeatFromDone = draft.repeatFromDone,
            repeatMode = draft.repeatMode,
            repeatAfter = draft.repeatAfter,
            repeatEndType = draft.repeatEndType,
            repeatEndParam = draft.repeatEndParam,
            repeatMonthMode = draft.repeatMonthMode,
            repeatNthWeek = draft.repeatNthWeek,
            myDayDate = if (draft.myDay) today else null,
            favorite = draft.favorite,
            labelIds = draft.labelIds,
            subtasks = subtasks,
            reminders = reminder?.let { listOf(it) } ?: emptyList(),
            position = nextTaskPosition(),
            createdAt = today,
            updatedAt = now,
            activities = listOf(Activity(now, "create", "创建了任务", now)),
        )
        val spawnPosition = task.position
        mutate { d ->
            val seeded = d.copy(
                tasks = listOf(task) + d.tasks,
                nextId = next,
            )
            if (completesOnCreate) {
                toggleDoneIn(seeded, taskId, today, now, spawnPosition).first
            } else {
                seeded
            }
        }
        return taskId
    }

    /**
     * 批量按 id 原地替换（第四十六轮）：源定位表取下标 + 单次数组拷贝，
     * 替代逐个 id 全表 map 扫描（批量勾选/改期/批量写统一入口）。
     */
    private fun replaceTasksById(
        d: OrbitData,
        ids: Collection<Long>,
        transform: (Task) -> Task,
    ): OrbitData {
        if (ids.isEmpty()) return d
        val tasks = d.tasks
        val positions = sourcePositionsOf(tasks)
        val indices = ArrayList<Int>(ids.size)
        val seen = HashSet<Long>(ids.size * 2)
        for (id in ids) {
            if (!seen.add(id)) continue
            val index = positions[id] ?: continue
            if (index in tasks.indices && tasks[index].id == id) indices += index
        }
        if (indices.isEmpty()) return d
        val next = ArrayList<Task>(tasks.size)
        next.addAll(tasks)
        var changed = false
        for (index in indices) {
            val current = next[index]
            val updated = transform(current)
            if (updated !== current) {
                next[index] = updated
                changed = true
            }
        }
        if (!changed) return d
        sourcePositionsCache = SourcePositions(next, positions)
        return d.copy(tasks = next)
    }

    /** 批量写：一次 mutation 落全部选中任务（撤销为单次快照回滚）。 */
    fun batchUpdate(ids: Collection<Long>, block: (Task) -> Task) {
        if (ids.isEmpty()) return
        val idSet = ids.toHashSet()
        val now = nowEpochMillis()
        mutate { d ->
            replaceTasksById(d, idSet) { task -> block(task).copy(updatedAt = now) }
        }
    }

    /** 批量顺延到指定日：保留时刻，清掉逾期状态。 */
    fun batchPostpone(ids: Collection<Long>, toDay: Int) {
        batchUpdate(ids) { it.copy(dueDate = toDay) }
    }

    /** 批量改期快捷档（今天/明天/下周落 18:00，清除截止清 dueDate/dueTime）。 */
    fun batchReschedule(
        ids: Collection<Long>,
        choice: BatchReschedule,
    ) {
        if (ids.isEmpty()) return
        val targetDay = BatchActions.rescheduleDay(choice, todayLocal().epochDay())
        batchUpdate(ids) { task ->
            if (targetDay == null) {
                if (task.dueDate == null) task else task.copy(dueDate = null, dueTime = null)
            } else if (task.dueDate == targetDay) {
                task
            } else {
                task.copy(dueDate = targetDay, dueTime = BatchActions.DUE_TIME_MINUTES)
            }
        }
    }

    /**
     * 逾期区「全部顺延」：截止落 18:00 收工时刻；18:00 已过则顺延到明天，
     * 否则顺延到今天 18:00 会立刻重新落回逾期桶（对齐 Flutter 口径）。
     */
    fun postponeOverdue(ids: Collection<Long>) {
        if (ids.isEmpty()) return
        val now = nowLocalDateTime()
        val today = todayLocal().epochDay()
        val targetDay = if (now.hour * 60 + now.minute >= 18 * 60) today + 1 else today
        batchUpdate(ids) { it.copy(dueDate = targetDay, dueTime = 18 * 60) }
    }

    fun updateTask(
        id: Long,
        activityDetail: String? = null,
        activityKind: String = "update",
        block: (Task) -> Task,
    ) {
        val now = nowEpochMillis()
        mutate { d ->
            updateTaskInData(d, id) { task ->
                val updated = block(task).copy(updatedAt = now)
                if (activityDetail != null) {
                    updated.copy(
                        activities = appendActivity(
                            updated.activities,
                            Activity(now + updated.activities.size, activityKind, activityDetail, now),
                        ),
                    )
                } else {
                    updated
                }
            } ?: d
        }
    }

    data class ToggleResult(val task: Task, val nowDone: Boolean, val spawned: Task?)

    data class BatchDoneResult(
        val targetDone: Boolean,
        val changed: Int,
        val spawned: Int,
    )

    private data class DoneTransition(
        val completed: Task,
        val spawned: Task?,
        val nextId: Long,
    )

    /**
     * 单个未完成任务的完成迁移（活动流/重复下一实例/提醒平移），供单条与批量完成共用；
     * 纯计算不复制整表，批量路径因此可以一趟扫描完成任意数量勾选。
     */
    private fun completeTaskTransition(
        task: Task,
        nextIdIn: Long,
        spawnPosition: Int,
        today: Int,
        now: Long,
    ): DoneTransition {
        val nextDue = nextRepeatDue(task, today)
        val completed =
            task.copy(
                status = TaskStatus.DONE,
                doneAt = today,
                doneAtMs = now,
                updatedAt = now,
                // 对齐 core complete_todo_task：完成实例的存活提醒软删，仅由下一实例
                // 继承平移副本（旧提醒不再挂在已完成任务上）。
                reminders = emptyList(),
                // 对齐 core：完成任务不改 percent_done（进度只由子任务勾选派生）。
                activities =
                    appendActivity(task.activities, Activity(now, "done", "完成了任务", now)).let { base ->
                        if (nextDue == null) {
                            base
                        } else {
                            val target =
                                cn.wait.orbit.cmp.core.time.dueDateText(nextDue, null)
                                    ?: nextDue.toString()
                            appendActivity(
                                base,
                                Activity(now + 1, "repeat_rollover", activityField("target", target), now),
                            )
                        }
                    },
            )
        var nextId = nextIdIn
        // 下一实例继承提醒：对齐 core `NextInstancePlan.delta_ms`，按 due 真实
        // 时间差整体平移（兼容 DST，不再用「日差×24h」）；全部存活提醒随系列延续。
        val nextDueTime =
            if (task.repeatFromDone && task.dueTime != null) {
                nowLocalDateTime().let { it.hour * 60 + it.minute }
            } else {
                task.dueTime
            }
        val dayShift = if (task.dueDate != null && nextDue != null) nextDue - task.dueDate!! else 0
        val carriedReminders =
            if (nextDue != null) {
                val dueMs =
                    (task.dueDate?.let { epochDayStartMillis(it) } ?: 0L) +
                        (task.dueTime ?: 0) * 60_000L
                val nextMs = epochDayStartMillis(nextDue) + (nextDueTime ?: 0) * 60_000L
                val deltaMs = nextMs - dueMs
                task.reminders.map { reminder ->
                    reminder.copy(
                        id = nextId++,
                        remindAt = reminder.remindAt + deltaMs,
                        notified = false,
                    )
                }
            } else {
                emptyList()
            }
        val clonedSubtasks =
            if (nextDue != null) {
                // 父子 ID 全量重映射后再克隆（对齐 core subtasks_to_clone 的 uuid_map）：
                // 先一次分配新 ID，再把 parentId 指到新父行，避免下一实例挂到旧任务子任务上。
                val newSubtaskIds = task.subtasks.associate { it.id to nextId++ }
                task.subtasks.map { subtask ->
                    subtask.copy(
                        id = newSubtaskIds.getValue(subtask.id),
                        done = false,
                        parentId = subtask.parentId?.let { newSubtaskIds[it] },
                    )
                }
            } else {
                emptyList()
            }
        val spawned =
            if (nextDue != null) {
                val id2 = nextId++
                completed.copy(
                    id = id2,
                    uuid = "task-$id2-${now + 1}",
                    status = TaskStatus.PENDING,
                    doneAt = null,
                    doneAtMs = null,
                    percentDone = 0,
                    dueDate = nextDue,
                    dueTime = nextDueTime,
                    // 开始日期按 due 差值同步平移（对齐 core NextInstancePlan.delta_ms）。
                    startDate = task.startDate?.let { it + dayShift },
                    repeatEndParam =
                        if (task.repeatEndType == RepeatEnd.AFTER_COUNT) {
                            (task.repeatEndParam - 1).coerceAtLeast(0)
                        } else {
                            task.repeatEndParam
                        },
                    myDayDate = null,
                    // 对齐 core plan_next_recurring_instance：标签/附件/评论不随下一实例克隆，
                    // 仅提醒按 due 差值平移克隆、子任务复制标题并重置完成态。
                    labelIds = emptyList(),
                    attachments = emptyList(),
                    reminders = carriedReminders,
                    comments = emptyList(),
                    activities = listOf(Activity(now + 1, "create", "由重复任务创建", now + 1)),
                    subtasks = clonedSubtasks,
                    createdAt = today,
                    updatedAt = now,
                    position = spawnPosition - 1,
                )
            } else {
                null
            }
        return DoneTransition(completed, spawned, nextId)
    }

    /**
     * 仅在 [d] 上执行一次完成/取消完成（不落盘）：供单条 toggleDone 与表单编辑共用，
     * 保证重复任务推进下一实例、活动流与提醒迁移只有一份实现。
     */
    private fun toggleDoneIn(
        d: OrbitData,
        id: Long,
        today: Int,
        now: Long,
        spawnPosition: Int,
    ): Pair<OrbitData, ToggleResult?> {
        val tasks = d.tasks
        val positions = sourcePositionsOf(tasks)
        val index = positions[id]
        val task = if (index != null && index in tasks.indices && tasks[index].id == id) tasks[index] else tasks.firstOrNull { it.id == id }
        if (task == null) return d to null
        if (task.done) {
            val reopened =
                task.copy(
                    status = TaskStatus.PENDING,
                    doneAt = null,
                    doneAtMs = null,
                    updatedAt = now,
                    activities = appendActivity(task.activities, Activity(now, "reopen", "重新打开任务", now)),
                )
            val next = replaceTaskAt(d, tasks, index, id, reopened) ?: return d to null
            return next to ToggleResult(reopened, false, null)
        }
        val transition =
            completeTaskTransition(
                task = task,
                nextIdIn = d.nextId,
                spawnPosition = spawnPosition,
                today = today,
                now = now,
            )
        val spawned = transition.spawned
        val next =
            if (spawned == null) {
                replaceTaskAt(d, tasks, index, id, transition.completed) ?: return d to null
            } else {
                val actualIndex =
                    if (index != null && index in tasks.indices && tasks[index].id == id) {
                        index
                    } else {
                        tasks.indexOfFirst { it.id == id }
                    }
                if (actualIndex < 0) return d to null
                val copy = ArrayList<Task>(tasks.size + 1)
                copy.addAll(tasks)
                copy[actualIndex] = transition.completed
                copy.add(spawned)
                sourcePositionsCache = null
                d.copy(tasks = copy, nextId = transition.nextId)
            }
        return next to ToggleResult(transition.completed, true, spawned)
    }

    private fun replaceTaskAt(
        d: OrbitData,
        tasks: List<Task>,
        knownIndex: Int?,
        id: Long,
        updated: Task,
    ): OrbitData? {
        val index =
            if (knownIndex != null && knownIndex in tasks.indices && tasks[knownIndex].id == id) {
                knownIndex
            } else {
                tasks.indexOfFirst { it.id == id }
            }
        if (index < 0) return null
        val positions = sourcePositionsOf(tasks)
        val copy = ArrayList<Task>(tasks.size)
        copy.addAll(tasks)
        copy[index] = updated
        sourcePositionsCache = SourcePositions(copy, positions)
        return d.copy(tasks = copy)
    }

    /**
     * 勾选完成/取消完成。重复任务在完成时派生下一实例（同日/周/月），
     * 下一实例复制子任务结构并清空完成态、标签/附件/评论，提醒按 due 差值平移重置。
     */
    fun toggleDone(id: Long): ToggleResult? {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val spawnPosition = nextTaskPosition()
        var result: ToggleResult? = null
        mutate { d ->
            val (next, res) = toggleDoneIn(d, id, today, now, spawnPosition)
            result = res
            next
        }
        return result
    }

    /**
     * 批量完成/取消完成（对齐 Flutter `_runBatch(BatchAction.toggleDone)`）：
     * 目标由选中集派生（只要还有未完成就统一完成，否则统一取消完成）；
     * 完成重复任务按要求推进下一期，整批一趟扫描一次 mutation（撤销走调用方快照）。
     */
    fun batchSetDone(ids: Collection<Long>): BatchDoneResult {
        if (ids.isEmpty()) return BatchDoneResult(targetDone = false, changed = 0, spawned = 0)
        val idSet = ids.toHashSet()
        val targets = data.tasks.filter { it.id in idSet }
        val targetDone = BatchActions.toggleDoneTarget(targets)
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val minPosition = nextTaskPosition()
        var changed = 0
        var spawned = 0
        mutate { initial ->
            var nextId = initial.nextId
            var spawnPosition = minPosition
            val result = ArrayList<Task>(initial.tasks.size + targets.size.coerceAtMost(16))
            val spawnedTasks = ArrayList<Task>()
            for (task in initial.tasks) {
                if (task.id !in idSet || task.done == targetDone) {
                    result += task
                    continue
                }
                if (!targetDone) {
                    result +=
                        task.copy(
                            status = TaskStatus.PENDING,
                            doneAt = null,
                            doneAtMs = null,
                            updatedAt = now,
                            activities =
                                appendActivity(
                                    task.activities,
                                    Activity(now, "reopen", "重新打开任务", now),
                                ),
                        )
                    changed++
                } else {
                    val transition =
                        completeTaskTransition(
                            task = task,
                            nextIdIn = nextId,
                            spawnPosition = spawnPosition,
                            today = today,
                            now = now,
                        )
                    nextId = transition.nextId
                    result += transition.completed
                    changed++
                    transition.spawned?.let {
                        spawnedTasks += it
                        spawned++
                        spawnPosition -= 1
                    }
                }
            }
            initial.copy(tasks = result + spawnedTasks, nextId = nextId)
        }
        return BatchDoneResult(targetDone, changed, spawned)
    }

    fun softDelete(id: Long) {
        updateTask(id, "移入回收站", "delete") { it.copy(deletedAt = todayLocal().epochDay()) }
    }

    fun restoreTask(id: Long) {
        updateTask(id, "从回收站恢复", "restore") { task ->
            val projectStillAlive = task.projectId?.let { pid -> data.projects.any { it.id == pid && it.deletedAt == null } } == true
            task.copy(deletedAt = null, projectId = if (projectStillAlive) task.projectId else null)
        }
    }

    fun purgeTask(id: Long) {
        mutate { d ->
            d.copy(
                tasks = d.tasks.filterNot { it.id == id },
                relations = d.relations.filterNot { it.taskId == id || it.otherTaskId == id },
            )
        }
    }

    fun emptyTrash(): Int {
        val count = trashTasks.size
        val trashIds = data.tasks.filter { it.inTrash }.map { it.id }.toSet()
        mutate { d ->
            d.copy(
                tasks = d.tasks.filterNot { it.inTrash },
                relations = d.relations.filterNot {
                    it.taskId in trashIds || it.otherTaskId in trashIds
                },
            )
        }
        return count
    }

    fun purgeExpired(): Int {
        // 0 = 永久保留，不做 TTL 清理。
        val threshold = expiredThreshold() ?: return 0
        val expired = data.tasks.filter { it.inTrash && (it.deletedAt ?: Int.MAX_VALUE) < threshold }
        if (expired.isNotEmpty()) {
            val expiredIds = expired.map { it.id }.toSet()
            mutate { d ->
                d.copy(
                    tasks = d.tasks.filterNot { it.inTrash && (it.deletedAt ?: Int.MAX_VALUE) < threshold },
                    relations = d.relations.filterNot {
                        it.taskId in expiredIds || it.otherTaskId in expiredIds
                    },
                )
            }
        }
        return expired.size
    }

    /** 已到期墓碑数（永久保留档恒 0）；设置页「立即清理过期」提示用。 */
    fun trashExpiredCount(): Int {
        val threshold = expiredThreshold() ?: return 0
        return data.tasks.count { it.inTrash && (it.deletedAt ?: Int.MAX_VALUE) < threshold }
    }

    private fun expiredThreshold(): Int? {
        val days = settings.trashRetentionDays
        if (days <= 0) return null
        return todayLocal().epochDay() - days
    }

    fun toggleFavorite(id: Long) {
        updateTask(id) { it.copy(favorite = !it.favorite) }
    }

    fun setMyDay(id: Long, enabled: Boolean) {
        val today = todayLocal().epochDay()
        updateTask(id) { it.copy(myDayDate = if (enabled) today else null) }
    }

    fun setPriority(id: Long, priority: Int) {
        updateTask(id, "优先级：${Priority.label(priority)}") { it.copy(priority = priority.coerceIn(0, 5)) }
    }

    fun setStatus(id: Long, status: TaskStatus) {
        val current = task(id) ?: return
        // 跨到「已完成」必须走统一完成引擎（重复任务推进下一期、活动流/提醒迁移同源）。
        if (status == TaskStatus.DONE && !current.done) {
            toggleDone(id)
            return
        }
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        updateTask(id, "状态：${statusLabel(status)}") {
            it.copy(
                status = status,
                doneAt = if (status == TaskStatus.DONE) (it.doneAt ?: today) else null,
                doneAtMs = if (status == TaskStatus.DONE) (it.doneAtMs ?: now) else null,
            )
        }
    }

    fun setDue(id: Long, epochDay: Int?, timeMinutes: Int? = null) {
        updateTask(id, if (epochDay == null) "清除了截止日期" else "截止日期：$epochDay") {
            it.copy(dueDate = epochDay, dueTime = timeMinutes)
        }
    }

    fun setProject(id: Long, projectId: Long?) {
        updateTask(id, if (projectId == null) "移出项目" else "更换项目") { it.copy(projectId = projectId) }
    }

    fun setDescription(id: Long, description: String) {
        updateTask(id, "更新了描述") { it.copy(description = description.takeIf { d -> d.isNotBlank() }) }
    }

    fun toggleLabel(id: Long, labelId: Long) {
        val current = task(id) ?: return
        val title = data.labels.firstOrNull { it.id == labelId }?.title ?: "标签"
        val adding = labelId !in current.labelIds
        updateTask(
            id,
            activityField("label", title),
            if (adding) "label_add" else "label_remove",
        ) { task ->
            val ids = if (adding) task.labelIds + labelId else task.labelIds - labelId
            task.copy(labelIds = ids)
        }
    }

    fun setRepeat(id: Long, days: Int) {
        updateTask(id, if (days == 0) "关闭重复" else "重复：每 $days 天") { it.copy(repeatDays = days) }
    }

    fun moveTask(id: Long, position: Int) = updateTask(id) { it.copy(position = position) }

    /** 拖拽重排：按传入顺序重写 position（间隔 1，后续手动排序稳定）。 */
    fun reorderTasks(orderedIds: List<Long>) {
        val order = orderedIds.withIndex().associate { it.value to it.index }
        if (order.isEmpty()) return
        mutate { d ->
            replaceTasksById(d, orderedIds) { task -> order[task.id]?.let { task.copy(position = it) } ?: task }
        }
    }

    fun duplicateTask(id: Long): Long? = duplicateTasks(listOf(id)).firstOrNull()

    /**
     * 批量复制任务（第四十四轮）：一次 mutation 落全部副本，语义与单条 [duplicateTask]
     * 一致（标题加「（副本）」、待办态重置、提醒/评论清空、子任务重排 id 且恢复未完成、
     * 置顶于表头）；可按一次撤销整体回滚。
     */
    fun duplicateTasks(ids: Collection<Long>): List<Long> {
        val unique = ids.distinct()
        if (unique.isEmpty()) return emptyList()
        val now = Clock.System.now().toEpochMilliseconds()
        val today = todayLocal().epochDay()
        var next = data.nextId
        var position = nextTaskPosition()
        val copies = ArrayList<Task>(unique.size)
        for (id in unique) {
            val source = task(id) ?: continue
            val copyId = next++
            val copy =
                source.copy(
                    id = copyId,
                    uuid = "task-$copyId-$now",
                    title = "${source.title}（副本）",
                    status = TaskStatus.PENDING,
                    doneAt = null,
                    doneAtMs = null,
                    percentDone = 0,
                    favorite = false,
                    myDayDate = null,
                    reminders = emptyList(),
                    comments = emptyList(),
                    activities = listOf(Activity(now, "create", "复制自任务", now)),
                    subtasks = run {
                        val subtaskIds = HashMap<Long, Long>()
                        source.subtasks.forEach { subtaskIds[it.id] = next++ }
                        source.subtasks.map { sub ->
                            sub.copy(
                                id = subtaskIds.getValue(sub.id),
                                parentId = sub.parentId?.let { subtaskIds[it] },
                                done = false,
                            )
                        }
                    },
                    createdAt = today,
                    updatedAt = now,
                    deletedAt = null,
                    position = position--,
                )
            copies += copy
        }
        if (copies.isEmpty()) return emptyList()
        mutate { it.copy(tasks = copies + it.tasks, nextId = next) }
        return copies.map { it.id }
    }

    /**
     * 完整表单编辑保存：写一条编辑活动。
     *
     * - 提醒：表单只预填/编辑第一条提醒（对齐 Flutter `syncTaskReminder`）——
     *   清空仅删该条、变更原地更新该条、未动跳过，详情页另加的其他提醒保持不动；
     * - 标签 / 子任务：编辑表单不暴露这两段（对齐 Flutter，由详情页专项维护），
     *   保存时原样保留，避免把子任务树按扁平文本重建丢完成态与父子关系。
     */
    fun updateTaskFromForm(taskId: Long, draft: TaskDraft) {
        val existing = task(taskId) ?: return
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        var next = data.nextId
        val becomesDone = draft.status == TaskStatus.DONE && !existing.done
        val editedReminder = existing.reminders.firstOrNull()
        val targetInterval = draft.reminderIntervalMs ?: editedReminder?.intervalMs
        val reminders = when {
            draft.reminderAt == null ->
                if (editedReminder != null) {
                    existing.reminders.filterNot { it.id == editedReminder.id }
                } else {
                    existing.reminders
                }
            editedReminder != null &&
                editedReminder.remindAt == draft.reminderAt &&
                editedReminder.isConstant == draft.reminderConstant &&
                targetInterval == editedReminder.intervalMs -> existing.reminders
            editedReminder != null -> existing.reminders.map { r ->
                if (r.id == editedReminder.id) {
                    r.copy(
                        remindAt = draft.reminderAt,
                        intervalMs = targetInterval,
                        isConstant = draft.reminderConstant,
                        notified = false,
                        title = draft.title.trim().ifBlank { r.title },
                    )
                } else {
                    r
                }
            }
            else -> existing.reminders + Reminder(
                id = next++,
                remindAt = draft.reminderAt,
                intervalMs = targetInterval,
                isConstant = draft.reminderConstant,
                title = draft.title,
            )
        }
        val updated = existing.copy(
            title = draft.title.trim(),
            description = draft.description?.takeIf { it.isNotBlank() },
            projectId = draft.projectId,
            priority = draft.priority.coerceIn(0, 5),
            // 跨到 DONE 先保留原状态，由完成引擎统一落 DONE 并派生下一期。
            status = if (becomesDone) existing.status else draft.status,
            doneAt = when {
                becomesDone -> existing.doneAt
                draft.status == TaskStatus.DONE -> existing.doneAt ?: today
                else -> null
            },
            doneAtMs = when {
                becomesDone -> existing.doneAtMs
                draft.status == TaskStatus.DONE -> existing.doneAtMs ?: now
                else -> null
            },
            dueDate = draft.dueDate,
            dueTime = draft.dueTime,
            startDate = draft.startDate,
            durationMinutes = draft.durationMinutes,
            percentDone = draft.percentDone.coerceIn(0, 100),
            repeatDays = draft.repeatDays,
            repeatWeekdays = draft.repeatWeekdays,
            repeatMode = draft.repeatMode,
            repeatAfter = draft.repeatAfter,
            repeatEndType = draft.repeatEndType,
            repeatEndParam = draft.repeatEndParam,
            repeatMonthMode = draft.repeatMonthMode,
            repeatNthWeek = draft.repeatNthWeek,
            repeatFromDone = draft.repeatFromDone,
            labelIds = existing.labelIds,
            subtasks = existing.subtasks,
            reminders = reminders,
            updatedAt = now,
            activities = appendActivity(existing.activities, Activity(now, "edit", "编辑了任务", now)),
        )
        val spawnPosition = nextTaskPosition()
        mutate { d ->
            val base = (updateTaskInData(d, taskId) { updated } ?: d).copy(nextId = next)
            if (becomesDone) {
                toggleDoneIn(base, taskId, today, now, spawnPosition).first
            } else {
                base
            }
        }
    }

    // ── 子任务 / 评论 / 提醒 ───────────────────────────────

    fun addSubtask(taskId: Long, title: String, parentId: Long? = null) {
        if (title.isBlank()) return
        var next = data.nextId
        val id = next++
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val clean = title.trim()
        mutate { d ->
            val updated =
                updateTaskInData(d, taskId) { task ->
                    val added = Subtask(id, clean, position = task.subtasks.size, parentId = parentId)
                    // 对齐 core：新增子任务不重算 percent_done（只在勾选/转独立时重算）。
                    appendTaskActivity(
                        task.copy(subtasks = task.subtasks + added, updatedAt = now),
                        "subtask_add",
                        activityField("target", clean),
                        now,
                    )
                } ?: d
            updated.copy(nextId = next)
        }
    }

    /** 子任务提到顶层（清除 parentId，保留顺序）。 */
    fun liftSubtask(taskId: Long, subtaskId: Long) {
        updateTask(taskId) { task ->
            task.copy(subtasks = task.subtasks.map { if (it.id == subtaskId) it.copy(parentId = null) else it })
        }
    }

    /**
     * 子任务转为独立任务（对齐 core `promote_todo_subtask`）：
     * - 继承父任务 project/priority/due/start/重复/收藏等上下文；
     * - 子任务已完成的保留完成态与完成日；
     * - 整棵子孙子树随迁（直接子女提为顶层，更深层保留树形）；
     * - 父任务摘出该子树并重算 percent_done；新任务按随迁子树重算。
     */
    fun promoteSubtask(taskId: Long, subtaskId: Long): Long? {
        val target = task(taskId) ?: return null
        val subtask = target.subtasks.firstOrNull { it.id == subtaskId } ?: return null
        val subtreeIds = mutableSetOf(subtaskId)
        var grown = true
        while (grown) {
            grown = false
            target.subtasks.forEach { child ->
                if (child.parentId in subtreeIds && subtreeIds.add(child.id)) grown = true
            }
        }
        val carried = target.subtasks
            .filter { it.id in subtreeIds && it.id != subtaskId }
            .map { if (it.parentId == subtaskId) it.copy(parentId = null) else it }
        var next = data.nextId
        val newTaskId = next++
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val promoted = Task(
            id = newTaskId,
            uuid = "task-$newTaskId-$now",
            title = subtask.title,
            description = null,
            projectId = target.projectId,
            priority = target.priority,
            status = if (subtask.done) TaskStatus.DONE else TaskStatus.PENDING,
            doneAt = if (subtask.done) today else null,
            dueDate = target.dueDate,
            dueTime = target.dueTime,
            startDate = target.startDate,
            startTime = target.startTime,
            durationMinutes = target.durationMinutes,
            percentDone = percentOf(carried),
            repeatDays = target.repeatDays,
            repeatWeekdays = target.repeatWeekdays,
            repeatFromDone = target.repeatFromDone,
            repeatMode = target.repeatMode,
            repeatAfter = target.repeatAfter,
            repeatEndType = target.repeatEndType,
            repeatEndParam = target.repeatEndParam,
            repeatMonthMode = target.repeatMonthMode,
            repeatNthWeek = target.repeatNthWeek,
            favorite = target.favorite,
            subtasks = carried,
            position = nextTaskPosition(),
            createdAt = today,
            updatedAt = now,
            activities = listOf(Activity(now, "create", "由子任务「${subtask.title}」转为独立任务", now)),
        )
        mutate { d ->
            val updated =
                updateTaskInData(d, taskId) { task ->
                    val remaining = task.subtasks.filterNot { it.id in subtreeIds }
                    task.copy(
                        subtasks = remaining,
                        percentDone = percentOf(remaining),
                        updatedAt = now,
                        activities = appendActivity(
                            task.activities,
                            Activity(now + 1, "subtask_promote", "将子任务「${subtask.title}」转为独立任务", now),
                        ),
                    )
                } ?: d
            updated.copy(tasks = listOf(promoted) + updated.tasks, nextId = next)
        }
        return newTaskId
    }

    fun toggleSubtask(taskId: Long, subtaskId: Long) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                val source = task.subtasks.firstOrNull { it.id == subtaskId }
                val subs = task.subtasks.map { if (it.id == subtaskId) it.copy(done = !it.done) else it }
                val updated =
                    task.copy(subtasks = subs, percentDone = percentOf(subs), updatedAt = now)
                if (source == null) {
                    updated
                } else {
                    appendTaskActivity(
                        updated,
                        if (source.done) "subtask_undone" else "subtask_done",
                        activityField("target", source.title),
                        now,
                    )
                }
            } ?: d
        }
    }

    fun deleteSubtask(taskId: Long, subtaskId: Long) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                // 级联删除子树（Flutter 删除确认会提示「其下 N 个子任务一并删除」）。
                val toRemove = mutableSetOf(subtaskId)
                var grown = true
                while (grown) {
                    grown = task.subtasks.any { it.parentId in toRemove && toRemove.add(it.id) }
                }
                val source = task.subtasks.firstOrNull { it.id == subtaskId }
                val subs = task.subtasks.filterNot { it.id in toRemove }
                // 对齐 core：删除子任务不重算 percent_done（可能暂时过期，随下次勾选修正）。
                val updated = task.copy(subtasks = subs, updatedAt = now)
                if (source == null) {
                    updated
                } else {
                    appendTaskActivity(
                        updated,
                        "subtask_delete",
                        activityField("target", source.title),
                        now,
                    )
                }
            } ?: d
        }
    }

    private fun percentOf(subs: List<Subtask>): Int =
        if (subs.isEmpty()) 0 else subs.count { it.done } * 100 / subs.size

    fun addComment(taskId: Long, content: String) {
        if (content.isBlank()) return
        var next = data.nextId
        val id = next++
        val at = Clock.System.now().toEpochMilliseconds()
        val clean = content.trim()
        mutate { d ->
            val updated =
                updateTaskInData(d, taskId) { task ->
                    appendTaskActivity(
                        task.copy(
                            comments = task.comments + Comment(id, clean, at),
                            updatedAt = at,
                        ),
                        "comment_add",
                        activityField("target", clean.take(40)),
                        at,
                    )
                } ?: d
            updated.copy(nextId = next)
        }
    }

    fun deleteComment(taskId: Long, commentId: Long) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                val source = task.comments.firstOrNull { c -> c.id == commentId }
                val updated =
                    task.copy(
                        comments = task.comments.filterNot { c -> c.id == commentId },
                        updatedAt = now,
                    )
                if (source == null) {
                    updated
                } else {
                    appendTaskActivity(
                        updated,
                        "comment_delete",
                        activityField("target", source.content.take(40)),
                        now,
                    )
                }
            } ?: d
        }
    }

    fun addReminder(taskId: Long, remindAt: Long, intervalMs: Long? = null, isConstant: Boolean = false) {
        var next = data.nextId
        val id = next++
        val interval = ConstantInterval.normalize(intervalMs)
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            val updated =
                updateTaskInData(d, taskId) { task ->
                    appendTaskActivity(
                        task.copy(
                            reminders = task.reminders + Reminder(
                                id = id,
                                remindAt = remindAt,
                                intervalMs = interval,
                                isConstant = isConstant,
                            ),
                            updatedAt = now,
                        ),
                        "reminder_add",
                        activityField("target", formatReminderAt(remindAt)),
                        now,
                    )
                } ?: d
            updated.copy(nextId = next)
        }
        val title = task(taskId)?.title ?: "任务提醒"
        ReminderPlatform.schedule(
            ReminderSchedule(id, taskId, remindAt, title, if (isConstant) "持续提醒" else "提醒时间到"),
        )
    }

    /** 编辑提醒时刻/持续开关（对齐 Flutter 删除旧行 + 新建，但保留同一 id 与通知槽位）。 */
    fun updateReminder(
        taskId: Long,
        reminderId: Long,
        remindAt: Long,
        isConstant: Boolean,
        intervalMs: Long? = null,
    ) {
        val source = task(taskId)?.reminders?.firstOrNull { it.id == reminderId } ?: return
        val interval = ConstantInterval.normalize(intervalMs ?: source.intervalMs)
        val now = nowEpochMillis()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                task.copy(
                    reminders = task.reminders.map {
                        if (it.id == reminderId) {
                            it.copy(
                                remindAt = remindAt,
                                intervalMs = interval,
                                isConstant = isConstant,
                                notified = false,
                            )
                        } else {
                            it
                        }
                    },
                    updatedAt = now,
                )
            } ?: d
        }
        val title = task(taskId)?.title ?: "任务提醒"
        ReminderPlatform.cancel(reminderId)
        ReminderPlatform.schedule(
            ReminderSchedule(reminderId, taskId, remindAt, title, if (isConstant) "持续提醒" else "提醒时间到"),
        )
    }

    /** 只切换持续提醒开关：关闭保留原间隔，重新开启直接还原。 */
    fun setReminderConstant(
        taskId: Long,
        reminderId: Long,
        isConstant: Boolean,
        intervalMs: Long? = null,
    ) {
        val source = task(taskId)?.reminders?.firstOrNull { it.id == reminderId } ?: return
        val interval = ConstantInterval.normalize(intervalMs ?: source.intervalMs)
        val now = nowEpochMillis()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                task.copy(
                    reminders = task.reminders.map {
                        if (it.id == reminderId) {
                            it.copy(isConstant = isConstant, intervalMs = interval)
                        } else {
                            it
                        }
                    },
                    updatedAt = now,
                )
            } ?: d
        }
        val title = task(taskId)?.title ?: "任务提醒"
        ReminderPlatform.cancel(reminderId)
        ReminderPlatform.schedule(
            ReminderSchedule(
                reminderId,
                taskId,
                source.remindAt,
                title,
                if (isConstant) "持续提醒" else "提醒时间到",
            ),
        )
    }

    fun deleteReminder(taskId: Long, reminderId: Long) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                val source = task.reminders.firstOrNull { r -> r.id == reminderId }
                val updated =
                    task.copy(
                        reminders = task.reminders.filterNot { r -> r.id == reminderId },
                        updatedAt = now,
                    )
                if (source == null) {
                    updated
                } else {
                    appendTaskActivity(
                        updated,
                        "reminder_delete",
                        activityField("target", formatReminderAt(source.remindAt)),
                        now,
                    )
                }
            } ?: d
        }
        ReminderPlatform.cancel(reminderId)
    }

    // ── 任务关联（单向可见：A→B 只在 A 侧展示，对齐 Flutter 出边查询） ──

    private class RelationIndexHolder(
        val source: List<TaskRelation>,
        val index: RelationIndex,
    )

    @Volatile
    private var relationIndexHolder: RelationIndexHolder? = null

    /** 出边索引按关系表引用缓存（第四十六轮）：详情/行内徽标查询 O(1)，不扫关系表。 */
    private fun relationIndex(): RelationIndex {
        val source = data.relations
        val holder = relationIndexHolder
        if (holder != null && holder.source === source) return holder.index
        val built = RelationIndex(source)
        relationIndexHolder = RelationIndexHolder(source, built)
        return built
    }

    fun relationsOf(taskId: Long): List<TaskRelation> = relationIndex().of(taskId)

    /** 出边计数（行内徽标用）：走缓存索引 O(1)。 */
    fun relationCount(taskId: Long): Int = relationIndex().count(taskId)

    /** 新建 A→B 关系；拒绝自关联与同向重复（与 Flutter UI 口径一致）。 */
    fun addRelation(taskId: Long, otherTaskId: Long, relationType: String = "relates_to"): Boolean {
        if (taskId == otherTaskId) return false
        if (task(taskId) == null || task(otherTaskId) == null) return false
        if (relationsOf(taskId).any { it.otherTaskId == otherTaskId }) return false
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val otherTitle = task(otherTaskId)?.title ?: "#$otherTaskId"
        var next = data.nextId
        val id = next++
        mutate { d ->
            val updatedTasks =
                updateTaskInData(d, taskId) { task ->
                    appendTaskActivity(
                        task.copy(updatedAt = now),
                        "link_add",
                        activityField("target", otherTitle),
                        now,
                    )
                } ?: d
            updatedTasks.copy(
                relations = d.relations + TaskRelation(
                    id = id,
                    uuid = "relation-$id-$now",
                    taskId = taskId,
                    otherTaskId = otherTaskId,
                    relationType = relationType,
                    createdAt = today,
                    updatedAt = now,
                ),
                nextId = next,
            )
        }
        return true
    }

    /** 删除一条出边（软删墓碑，随同步保留裁决）。 */
    fun deleteRelation(relationId: Long) {
        val today = todayLocal().epochDay()
        val now = Clock.System.now().toEpochMilliseconds()
        val relation = data.relations.firstOrNull { it.id == relationId } ?: return
        val otherTitle = task(relation.otherTaskId)?.title ?: "#${relation.otherTaskId}"
        mutate { d ->
            val updatedTasks =
                updateTaskInData(d, relation.taskId) { task ->
                    appendTaskActivity(
                        task.copy(updatedAt = now),
                        "link_remove",
                        activityField("target", otherTitle),
                        now,
                    )
                } ?: d
            updatedTasks.copy(
                relations = d.relations.map {
                    if (it.id == relationId) it.copy(deletedAt = today, updatedAt = now) else it
                },
            )
        }
    }

    /** 关联类型中文标签（详情 chip 用）。 */
    fun relationTypeLabel(type: String): String = when (type) {
        "subtask" -> "子任务"
        "blocks" -> "阻塞"
        "blocked_by" -> "被阻塞"
        "duplicates" -> "重复于"
        "duplicated_by" -> "重复项"
        else -> "关联"
    }

    // ── 项目 ───────────────────────────────────────────────

    fun createProject(title: String, hexColor: String, parentId: Long? = null): Long {
        var next = data.nextId
        val id = next++
        val now = nowEpochMillis()
        val project = Project(
            id = id,
            uuid = "project-$id-$now",
            title = title.trim(),
            hexColor = hexColor,
            sortOrder = (data.projects.maxOfOrNull { it.sortOrder } ?: -1) + 1,
            parentId = parentId,
            updatedAt = now,
        )
        mutate { it.copy(projects = it.projects + project, nextId = next) }
        return id
    }

    fun updateProject(id: Long, block: (Project) -> Project) {
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(projects = d.projects.map {
                if (it.id == id) block(it).copy(updatedAt = now) else it
            })
        }
    }

    fun archiveProject(id: Long) = updateProject(id) { it.copy(archived = true) }
    fun restoreProject(id: Long) = updateProject(id) { it.copy(archived = false) }

    /** 项目下有未完成任务时拒绝删除（对齐 Flutter 删除保护）。 */
    fun deleteProject(id: Long): Boolean {
        if (openCount(id) > 0) return false
        val today = todayLocal().epochDay()
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(
                // 软删墓碑：同步合并时告诉远端「已删」，避免旧设备把项目复活。
                // 对齐 core：不级联任务、不清 task.projectId（已完成任务保留归属）。
                projects = d.projects.map {
                    if (it.id == id) it.copy(deletedAt = today, updatedAt = now) else it
                },
            )
        }
        return true
    }

    fun moveProjectToParent(id: Long, parentId: Long?) {
        if (id == parentId) return
        updateProject(id) { it.copy(parentId = parentId) }
    }

    /**
     * 侧栏可见项目的垂直重排：按给定可见顺序回写 sortOrder。
     * 折叠隐藏的后代不在列表内，保留原编号（对齐 Flutter `_reorderProjects`）。
     */
    fun reorderProjects(orderedIds: List<Long>) {
        if (orderedIds.isEmpty()) return
        val order = orderedIds.withIndex().associate { it.value to it.index }
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(
                projects = d.projects.map { p ->
                    val index = order[p.id] ?: return@map p
                    if (p.sortOrder == index) p else p.copy(sortOrder = index, updatedAt = now)
                },
            )
        }
    }

    fun markProjectReviewed(id: Long) {
        val today = todayLocal().epochDay()
        updateProject(id) { it.copy(reviewLastAt = today, reviewSnoozeUntil = null) }
    }

    fun snoozeProjectReview(id: Long, days: Int) {
        val today = todayLocal().epochDay()
        updateProject(id) { it.copy(reviewSnoozeUntil = today + days) }
    }

    /**
     * 设置项目回顾周期（对齐 core `set_project_review_interval`）：
     * 开启且从未回顾时以今天起算（避免刚打开就逾期）；开启/关闭都清残留暂缓；
     * 关闭保留上次回顾作历史。
     */
    fun setProjectReviewInterval(id: Long, days: Int?) {
        val normalized = days?.takeIf { it > 0 }
        val today = todayLocal().epochDay()
        updateProject(id) { p ->
            if (normalized == null) {
                p.copy(reviewIntervalDays = null, reviewSnoozeUntil = null)
            } else {
                p.copy(
                    reviewIntervalDays = normalized,
                    reviewLastAt = p.reviewLastAt ?: today,
                    reviewSnoozeUntil = null,
                )
            }
        }
    }

    fun projectsDueForReview(): List<Project> {
        val today = todayLocal().epochDay()
        return activeProjects
            .filter { p ->
                val interval = p.reviewIntervalDays?.takeIf { it > 0 } ?: return@filter false
                val base = (p.reviewLastAt ?: (today - interval)) + interval
                val due = p.reviewSnoozeUntil?.let { maxOf(base, it) } ?: base
                due <= today
            }
            // 对齐 core project_review_api：逾期更久优先，同逾期天数按标题。
            .sortedWith(
                compareByDescending<Project> { p ->
                    val interval = p.reviewIntervalDays?.takeIf { it > 0 } ?: return@compareByDescending Int.MIN_VALUE
                    val base = (p.reviewLastAt ?: (today - interval)) + interval
                    val due = p.reviewSnoozeUntil?.let { maxOf(base, it) } ?: base
                    today - due
                }.thenBy { it.title },
            )
    }

    // ── 标签 ───────────────────────────────────────────────

    fun createLabel(title: String, hexColor: String): Long {
        var next = data.nextId
        val id = next++
        val now = nowEpochMillis()
        mutate {
            it.copy(
                labels = it.labels + Label(
                    id = id,
                    title = title.trim(),
                    hexColor = hexColor,
                    uuid = "label-$id-$now",
                    updatedAt = now,
                ),
                nextId = next,
            )
        }
        return id
    }

    fun updateLabel(id: Long, title: String, hexColor: String) {
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(labels = d.labels.map {
                if (it.id == id) it.copy(title = title, hexColor = hexColor, updatedAt = now) else it
            })
        }
    }

    fun deleteLabel(id: Long) {
        val today = todayLocal().epochDay()
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(
                // 软删墓碑（同步合并用）。对齐 core：不摘任务的 labelIds——
                // 标签复活后旧关联重新可见，已删标签由读路径过滤。
                labels = d.labels.map {
                    if (it.id == id) it.copy(deletedAt = today, updatedAt = now) else it
                },
            )
        }
    }

    // ── 模板 ───────────────────────────────────────────────

    fun createTemplate(template: TaskTemplate): Long {
        var next = data.nextId
        val id = next++
        val now = nowEpochMillis()
        mutate {
            it.copy(
                templates = it.templates + template.copy(
                    id = id,
                    uuid = if (template.uuid.isBlank()) "template-$id-$now" else template.uuid,
                    updatedAt = now,
                ),
                nextId = next,
            )
        }
        return id
    }

    fun deleteTemplate(id: Long) {
        val today = todayLocal().epochDay()
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(templates = d.templates.map {
                if (it.id == id) it.copy(deletedAt = today, updatedAt = now) else it
            })
        }
    }

    fun updateTemplate(id: Long, block: (TaskTemplate) -> TaskTemplate) {
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(templates = d.templates.map {
                if (it.id == id) block(it).copy(updatedAt = now) else it
            })
        }
    }

    fun applyTemplate(templateId: Long): Long? {
        val template = templates.firstOrNull { it.id == templateId } ?: return null
        val today = todayLocal().epochDay()
        return createTask(
            TaskDraft(
                title = template.title,
                description = template.notes?.takeIf { it.isNotBlank() },
                projectId = template.projectId,
                priority = template.priority ?: 0,
                dueDate = template.dueOffsetDays?.let { today + it },
                labelIds = template.labelIds,
                subtaskTitles = template.subtaskTitles,
            ),
        )
    }

    // ── 设置 / 检索 / 统计 ────────────────────────────────

    fun updateSettings(block: (AppSettings) -> AppSettings) {
        mutate { it.copy(settings = block(it.settings)) }
    }

    /** 快速添加工具栏/更多两段档位（本机偏好；解析容错见 [QuickActions.read]）。 */
    fun quickActions(): Pair<List<QuickActionId>, List<QuickActionId>> =
        QuickActions.read(settings.quickActionsEnabled, settings.quickActionsHidden)

    fun setQuickActions(enabled: List<QuickActionId>, hidden: List<QuickActionId>) {
        val (on, off) = QuickActions.encode(enabled, hidden)
        updateSettings { it.copy(quickActionsEnabled = on, quickActionsHidden = off) }
    }

    /** 项目默认视图档（对齐 Flutter loadViewModeForProject；缺失回落调用方档）。 */
    fun projectViewMode(projectId: Long): TaskViewMode? =
        settings.projectViewModes[projectId]?.let { name ->
            TaskViewMode.entries.firstOrNull { it.name == name }
        }

    fun setProjectViewMode(projectId: Long, mode: TaskViewMode) {
        updateSettings {
            it.copy(projectViewModes = it.projectViewModes + (projectId to mode.name))
        }
    }

    fun clearProjectViewMode(projectId: Long) {
        updateSettings { settings ->
            if (!settings.projectViewModes.containsKey(projectId)) {
                settings
            } else {
                settings.copy(projectViewModes = settings.projectViewModes - projectId)
            }
        }
    }

    // ── 日排程（F3 / ADR 0013） ─────────────────────────────

    fun dayPlanPrefs(): DayPlanPrefs = settings.dayPlanPrefs

    /** 保存作息偏好：先钳制再落库，返回存后生效值（UI 以此回显）。 */
    fun setDayPlanPrefs(input: DayPlanPrefs): DayPlanPrefs {
        val effective = input.sanitized()
        updateSettings { it.copy(dayPlanPrefs = effective) }
        return effective
    }

    /**
     * 只读预览：把候选任务投影到分钟域后交给 [planDaySlots]。
     *
     * 候选四类（对齐 core `plan_day`）：今日到期 / 逾期 / 我的一天（今天）/
     * 未排期且带时长，均须未完成未软删。`now` 仅供测试注入；
     * 生产按本地时区当前时刻取「今天零点 + 当日分钟」。
     *
     * 第六十轮：同 (tasksRevision, 作息偏好, 基准日, 当日分钟) 命中单槽 memo，
     * 重复打开/重组不再全表扫 activeTasks；任务或偏好变更由键自动失效。
     */
    fun dayPlanPreview(
        prefs: DayPlanPrefs = dayPlanPrefs(),
        now: LocalDateTime = nowLocalDateTime(),
    ): DayPlan {
        val today = now.date.epochDay()
        val nowMinute = now.hour * 60 + now.minute
        val key = DayPlanKey(tasksRevision, prefs, today, nowMinute)
        val memo = dayPlanMemo
        if (memo != null && memo.key == key) return memo.value
        val value = dayPlanPreviewComputed(prefs, now)
        dayPlanMemo = DayPlanMemo(key, value)
        return value
    }

    /** 规划今天预览实现（未命中 memo 时调用；记分板以它为未缓存扫描基线）。 */
    internal fun dayPlanPreviewComputed(
        prefs: DayPlanPrefs = dayPlanPrefs(),
        now: LocalDateTime = nowLocalDateTime(),
    ): DayPlan {
        val today = now.date.epochDay()
        val nowMinute = now.hour * 60 + now.minute
        val tasks = buildList {
            for (task in activeTasks) {
                if (task.done) continue
                val due = task.dueDate
                val overdue = due != null && due < today
                if (overdue && !prefs.includeOverdue) continue
                val dueToday = due == today
                val myDayToday = task.myDayDate == today
                val undatedWithDuration = due == null && task.durationMinutes != null
                if (!dueToday && !overdue && !myDayToday && !undatedWithDuration) continue
                add(
                    PlannerTask(
                        id = task.id,
                        title = task.title,
                        priority = task.priority,
                        dueMinute = due?.let { (it - today) * DayPlanPrefs.MINUTES_PER_DAY + (task.dueTime ?: 0) },
                        isMyDay = myDayToday,
                        durationMinutes = task.durationMinutes,
                    ),
                )
            }
        }
        val (slots, unscheduled) = planDaySlots(tasks, prefs, nowMinute)
        val loadMinutes = tasks.sumOf { task ->
            task.durationMinutes?.takeIf { it > 0 } ?: prefs.defaultTaskMinutes
        }
        val capacityMinutes = dayPlanCapacityMinutes(prefs, nowMinute)
        return DayPlan(
            dayEpochDay = today,
            slots = slots,
            unscheduled = unscheduled,
            capacityMinutes = capacityMinutes,
            loadMinutes = loadMinutes,
            overloaded = loadMinutes > capacityMinutes,
        )
    }

    /**
     * 应用勾选槽位：单次 mutation 写 `myDayDate` + `startDate` + `startTime`，
     * **不改 dueDate**；prev 值随结果返回供撤销。
     */
    fun applyDayPlan(plan: DayPlan, taskIds: Set<Long>): ApplyResult {
        val picked = plan.slots.filter { it.taskId in taskIds }
        if (picked.isEmpty()) return ApplyResult(emptyList())
        val byId = picked.associateBy { it.taskId }
        val applied = picked.mapNotNull { slot ->
            task(slot.taskId)?.let {
                AppliedRow(it.id, it.startDate, it.startTime, it.myDayDate)
            }
        }
        if (applied.isEmpty()) return ApplyResult(emptyList())
        val now = nowEpochMillis()
        mutate { d ->
            replaceTasksById(d, byId.keys) { t ->
                val slot = byId[t.id]
                if (slot == null) {
                    t
                } else {
                    t.copy(
                        myDayDate = plan.dayEpochDay,
                        startDate = plan.dayEpochDay,
                        startTime = slot.startMinute,
                        updatedAt = now,
                    )
                }
            }
        }
        return ApplyResult(applied)
    }

    /** 撤销应用：把 prev 快照一次写回（列表结构共享，成本极低）。 */
    fun undoDayPlan(applied: List<AppliedRow>) {
        if (applied.isEmpty()) return
        val byId = applied.associateBy { it.taskId }
        val now = nowEpochMillis()
        mutate { d ->
            replaceTasksById(d, byId.keys) { t ->
                val prev = byId[t.id]
                if (prev == null) {
                    t
                } else {
                    t.copy(
                        startDate = prev.prevStartDate,
                        startTime = prev.prevStartTime,
                        myDayDate = prev.prevMyDayDate,
                        updatedAt = now,
                    )
                }
            }
        }
    }

    data class SearchResult(
        val tasks: List<Task>,
        val projects: List<Project>,
        val comments: List<Pair<Task, Comment>>,
    )

    data class QuerySearchResult(
        val result: SearchResult,
        val unmatched: List<String>,
    )

    /**
     * 结构化查询：项目/标签按名称解析（不区分大小写，项目含子孙项目范围），
     * 未知引用返回空结果与未命中引用说明；仅返回任务（按 updatedAt 降序、稳定
     * 顺序取 20），不混入项目/评论段；无操作符时委托 [search] 保持旧口径。
     */
    fun searchQuery(
        query: SearchQuery,
        today: Int = todayLocal().epochDay(),
    ): QuerySearchResult {
        if (!query.structured) return QuerySearchResult(search(query.raw), emptyList())
        val current = derived()
        val active = current.activeTasks
        val project = query.projectName?.let { name -> current.aliveProjects.firstOrNull { it.title.equals(name, true) } }
        val label = query.tagName?.let { name -> current.aliveLabels.firstOrNull { it.title.equals(name, true) } }
        val unmatched = ArrayList<String>()
        if (query.projectName != null && project == null) unmatched += "项目「${query.projectName}」"
        if (query.tagName != null && label == null) unmatched += "标签「${query.tagName}」"
        if (unmatched.isNotEmpty()) {
            return QuerySearchResult(SearchResult(emptyList(), emptyList(), emptyList()), unmatched)
        }
        val scope =
            if (project == null) {
                emptySet()
            } else {
                setOf(project.id) + descendantProjectIds(current.aliveProjects, project.id)
            }
        val filter = ensureFilterIndex(active)
        when (val candidates = filter.candidates(query, scope, label?.id, today)) {
            SearchCandidates.None ->
                return QuerySearchResult(SearchResult(emptyList(), emptyList(), emptyList()), emptyList())
            SearchCandidates.Sequential -> {
                val index = ensureSearchIndex(active)
                val hits = ArrayList<Task>(SEARCH_LIMIT)
                index.forEachTaskInOrder(active) { _, task ->
                    if (query.matches(task, today, scope, label?.id)) hits += task
                    hits.size < SEARCH_LIMIT
                }
                return QuerySearchResult(SearchResult(hits, emptyList(), emptyList()), emptyList())
            }
            is SearchCandidates.Ids -> {
                val hits = ArrayList<Task>(SEARCH_LIMIT + 4)
                val archivedIds = current.archivedIds
                candidates.ids.forEach { id ->
                    val task = current.taskById[id] ?: return@forEach
                    if (task.inTrash) return@forEach
                    val pid = task.projectId
                    if (pid != null && pid in archivedIds) return@forEach
                    if (query.matches(task, today, scope, label?.id)) hits += task
                }
                if (hits.size > 1) {
                    val order = activeOrderOf(active)
                    hits.sortWith(
                        compareByDescending<Task> { it.updatedAt }
                            .thenBy { order[it.id] ?: Int.MAX_VALUE },
                    )
                }
                val limited = if (hits.size > SEARCH_LIMIT) hits.subList(0, SEARCH_LIMIT).toList() else hits
                return QuerySearchResult(SearchResult(limited, emptyList(), emptyList()), emptyList())
            }
        }
    }

    private class ProjectPinyinEntry(
        val project: Project,
        val full: String,
        val initials: String,
    )

    private class ProjectPinyinHolder(
        val source: List<Project>,
        val entries: List<ProjectPinyinEntry>,
    )

    @Volatile
    private var projectPinyinHolder: ProjectPinyinHolder? = null

    /** 项目标题拼音投影按项目表引用缓存（无汉字回退小写标题），避免每次拼音检索重算。 */
    private fun projectPinyinEntries(projects: List<Project>): List<ProjectPinyinEntry> {
        val holder = projectPinyinHolder
        if (holder != null && holder.source === projects) return holder.entries
        val built = ArrayList<ProjectPinyinEntry>(projects.size)
        for (project in projects) {
            val lower = project.title.lowercase()
            val projection = Pinyin.project(project.title)
            built += ProjectPinyinEntry(project, projection?.full ?: lower, projection?.initials ?: lower)
        }
        projectPinyinHolder = ProjectPinyinHolder(projects, built)
        return built
    }

    private data class CommentHit(
        val task: Task,
        val comment: Comment,
        val taskIndex: Int,
        val commentIndex: Int,
    )

    private fun ensureSearchIndex(active: List<Task>): SearchIndex {
        val existing = searchIndex
        if (existing != null && existing.source === active) return existing
        val built = SearchIndex.build(active)
        searchIndex = built
        return built
    }

    private fun ensureFilterIndex(active: List<Task>): TaskFilterIndex {
        val existing = filterIndex
        if (existing != null && existing.source === active) return existing
        val built = TaskFilterIndex.build(active)
        filterIndex = built
        return built
    }

    /**
     * 全局搜索（对齐 Flutter `globalSearch`）：任务/项目/评论各最多 [SEARCH_LIMIT] 条。
     *
     * 排序同 core：任务按最后修改倒序、项目按排序键、评论按时间倒序；
     * 三路各自截断，不提供分页（Flutter 搜索页同样不分页）。第四十四轮起用二元组
     * 倒排先剪枝候选（≥2 字符且任一 bigram 无 posting 时 O(查询长度) 提前返回），
     * 再按日期桶顺序 + 有界 Top-K 精确校验，结果与原全量扫描逐项一致。
     */
    fun search(keyword: String): SearchResult {
        val q = keyword.trim()
        if (q.isEmpty()) return SearchResult(emptyList(), emptyList(), emptyList())
        val current = derived()
        val active = current.activeTasks
        val index = ensureSearchIndex(active)
        val qLower = q.lowercase()

        val taskHits = ArrayList<Task>(SEARCH_LIMIT)
        val commentHits =
            SearchTopK<CommentHit>(SEARCH_LIMIT) { a, b ->
                val byTime = b.comment.createdAt.compareTo(a.comment.createdAt)
                when {
                    byTime != 0 -> byTime
                    a.taskIndex != b.taskIndex -> a.taskIndex.compareTo(b.taskIndex)
                    else -> a.commentIndex.compareTo(b.commentIndex)
                }
            }

        fun collectComments(
            task: Task,
            doc: SearchDoc,
            taskIndex: Int,
        ) {
            if (task.comments.isEmpty()) return
            for (ci in task.comments.indices) {
                val comment = task.comments[ci]
                val contentLower = doc.commentContentsLower.getOrNull(ci)
                val matched =
                    if (contentLower != null) {
                        contentLower.contains(qLower)
                    } else {
                        comment.content.contains(q, ignoreCase = true)
                    }
                if (!matched) continue
                val worstComment = commentHits.worst()?.comment
                if (worstComment == null || comment.createdAt > worstComment.createdAt) {
                    commentHits.offer(CommentHit(task, comment, taskIndex, ci))
                }
            }
        }
        val candidates = index.candidates(qLower)
        when (candidates) {
            is SearchCandidates.None -> Unit
            is SearchCandidates.Sequential -> {
                index.forEachTaskInOrder(active) { i, task ->
                    if (index.docAt(i, task).matches(qLower)) taskHits += task
                    taskHits.size < SEARCH_LIMIT
                }
                for (i in active.indices) {
                    val task = active[i]
                    if (task.comments.isNotEmpty()) collectComments(task, index.docAt(i, task), i)
                }
            }
            is SearchCandidates.Ids -> {
                val ids = candidates.ids
                val order = activeOrderOf(active)
                // 第四十六轮：命中查询只校验候选 id（O(k)），不再遍历整表做成员判定；
                // 按 (updatedAt 倒序, active 下标升序) 排序与旧桶序遍历逐项一致。
                val matched = ArrayList<Task>(minOf(ids.size, SEARCH_LIMIT + 8))
                ids.forEach { id ->
                    val activeIndex = order[id] ?: return@forEach
                    val task = active[activeIndex]
                    if (index.docAt(activeIndex, task).matches(qLower)) matched += task
                }
                if (matched.isNotEmpty()) {
                    if (matched.size > 1) {
                        matched.sortWith(
                            compareByDescending<Task> { it.updatedAt }
                                .thenBy { order[it.id] ?: Int.MAX_VALUE },
                        )
                    }
                    for (i in 0 until minOf(matched.size, SEARCH_LIMIT)) taskHits += matched[i]
                }
                ids.forEach { id ->
                    val activeIndex = order[id] ?: return@forEach
                    val task = active[activeIndex]
                    if (task.comments.isNotEmpty()) collectComments(task, index.docAt(activeIndex, task), activeIndex)
                }
            }
        }
        val tasksResult = ArrayList<Task>(taskHits)
        val projectsResult =
            ArrayList<Project>(
                current.aliveProjects
                    .filter { it.title.contains(q, true) }
                    .sortedBy { it.sortOrder }
                    .take(SEARCH_LIMIT),
            )
        val commentsResult = ArrayList<Pair<Task, Comment>>(commentHits.toList().map { it.task to it.comment })
        // 第四十六轮：拼音/首字母通道（对齐 core search_pinyin）：纯 ASCII 字母查询额外命中
        // 首字母前缀或全拼子串；精确命中优先，拼音命中去重后追加；候选与精确检索共用倒排。
        if (Pinyin.isPinyinQuery(q)) {
            val seenTaskIds = tasksResult.mapTo(HashSet()) { it.id }
            val seenProjectIds = projectsResult.mapTo(HashSet()) { it.id }
            val seenCommentIds = commentsResult.mapTo(HashSet()) { it.second.id }
            val pinyin = index.pinyinCache()
            if ((tasksResult.size < SEARCH_LIMIT || commentsResult.size < SEARCH_LIMIT) && pinyin.canMatch(qLower)) {
                val matchedTasks = ArrayList<Pair<Int, Task>>()
                val matchedComments = ArrayList<CommentHit>()
                fun collectAt(i: Int) {
                    val task = active[i]
                    if (tasksResult.size + matchedTasks.size < SEARCH_LIMIT && pinyin.taskMatches(i, qLower)) {
                        matchedTasks += i to task
                    }
                    if (task.comments.isNotEmpty() && commentsResult.size + matchedComments.size < SEARCH_LIMIT) {
                        for (ci in task.comments.indices) {
                            if (pinyin.commentMatches(task, ci, qLower)) {
                                matchedComments += CommentHit(task, task.comments[ci], i, ci)
                            }
                        }
                    }
                }
                when (val pinyinCandidates = pinyin.candidates(qLower)) {
                    SearchCandidates.None -> Unit
                    SearchCandidates.Sequential -> {
                        for (i in active.indices) collectAt(i)
                    }
                    is SearchCandidates.Ids -> {
                        // 候选按 active 下标升序校验，保持「先到先得」截断与结果顺序同旧全表扫描一致。
                        val order = activeOrderOf(active)
                        val indices = ArrayList<Int>(minOf(pinyinCandidates.ids.size, active.size))
                        pinyinCandidates.ids.forEach { id ->
                            val index = order[id] ?: return@forEach
                            indices += index
                        }
                        if (indices.size > 1) indices.sort()
                        for (i in indices) collectAt(i)
                    }
                }
                if (matchedTasks.isNotEmpty()) {
                    matchedTasks.sortWith(
                        compareByDescending<Pair<Int, Task>> { it.second.updatedAt }.thenBy { it.first },
                    )
                    for ((_, task) in matchedTasks) {
                        if (task.id in seenTaskIds) continue
                        if (tasksResult.size >= SEARCH_LIMIT) break
                        tasksResult += task
                        seenTaskIds += task.id
                    }
                }
                if (matchedComments.isNotEmpty()) {
                    matchedComments.sortWith(
                        compareByDescending<CommentHit> { it.comment.createdAt }
                            .thenBy { it.taskIndex }
                            .thenBy { it.commentIndex },
                    )
                    for (hit in matchedComments) {
                        if (hit.comment.id in seenCommentIds) continue
                        if (commentsResult.size >= SEARCH_LIMIT) break
                        commentsResult += hit.task to hit.comment
                        seenCommentIds += hit.comment.id
                    }
                }
            }
            if (projectsResult.size < SEARCH_LIMIT) {
                val pinyinProjects =
                    projectPinyinEntries(current.aliveProjects)
                        .filter { it.initials.startsWith(qLower) || it.full.contains(qLower) }
                        .map { it.project }
                        .sortedWith(compareBy<Project> { it.sortOrder }.thenBy { it.id })
                for (p in pinyinProjects) {
                    if (p.id in seenProjectIds) continue
                    if (projectsResult.size >= SEARCH_LIMIT) break
                    projectsResult += p
                    seenProjectIds += p.id
                }
            }
        }
        return SearchResult(tasks = tasksResult, projects = projectsResult, comments = commentsResult)
    }

    // ── 附件 ──────────────────────────────────────────────

    /**
     * 添加附件。整库 JSON + base64 内嵌的口径下必须有硬上限：单任务 20 个 /
     * 50MB、单文件 50MB（对齐 Flutter 单任务 20 个 / 单文件 50MB）。
     * 超限返回 false，由调用方给出可读提示。
     */
    fun addAttachment(taskId: Long, fileName: String, mimeType: String, dataBase64: String): Boolean {
        val target = task(taskId) ?: return false
        val incoming = (dataBase64.length * 3L) / 4L
        if (!AttachmentLimits.canAdd(target.attachments.size, target.attachments.sumOf { it.size }, incoming)) {
            return false
        }
        var next = data.nextId
        val id = next++
        val now = Clock.System.now().toEpochMilliseconds()
        val attachment = cn.wait.orbit.cmp.data.model.Attachment(
            id = id,
            fileName = fileName,
            mimeType = mimeType,
            size = (dataBase64.length * 3L) / 4L,
            dataBase64 = dataBase64,
            createdAt = now,
        )
        mutate { d ->
            val updated =
                updateTaskInData(d, taskId) { task ->
                    appendTaskActivity(
                        task.copy(
                            attachments = task.attachments + attachment,
                            updatedAt = now,
                        ),
                        "attachment_add",
                        activityField("target", fileName),
                        now,
                    )
                } ?: d
            updated.copy(nextId = next)
        }
        return true
    }

    fun deleteAttachment(taskId: Long, attachmentId: Long) {
        val now = Clock.System.now().toEpochMilliseconds()
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                val source = task.attachments.firstOrNull { a -> a.id == attachmentId }
                val updated =
                    task.copy(
                        attachments = task.attachments.filterNot { a -> a.id == attachmentId },
                        updatedAt = now,
                    )
                if (source == null) {
                    updated
                } else {
                    appendTaskActivity(
                        updated,
                        "attachment_delete",
                        activityField("target", source.fileName),
                        now,
                    )
                }
            } ?: d
        }
    }

    // ── 提醒调度 ──────────────────────────────────────────

    /**
     * 未完成任务的提醒条目（第四十六轮）：REMINDER 倒排候选只含带提醒任务，
     * 无提醒任务整库 O(1) 返回；候选内按 active 顺序（与旧 flatMap 扫描顺序一致）。
     */
    private fun openReminderPairs(predicate: (Reminder) -> Boolean): List<Pair<Task, Reminder>> {
        val current = derived()
        val active = current.activeTasks
        val candidates = ensureFilterIndex(active).reminderCandidates()
        val out = ArrayList<Pair<Task, Reminder>>()
        when (candidates) {
            SearchCandidates.None -> Unit
            SearchCandidates.Sequential -> {
                for (task in active) {
                    if (task.done || task.reminders.isEmpty()) continue
                    for (reminder in task.reminders) if (predicate(reminder)) out += task to reminder
                }
            }
            is SearchCandidates.Ids -> {
                val order = activeOrderOf(active)
                val hits = ArrayList<Pair<Int, Task>>(minOf(candidates.ids.size, 64))
                candidates.ids.forEach { id ->
                    val index = order[id] ?: return@forEach
                    val task = active[index]
                    if (task.done || task.reminders.isEmpty()) return@forEach
                    hits += index to task
                }
                if (hits.size > 1) hits.sortBy { it.first }
                for ((_, task) in hits) {
                    for (reminder in task.reminders) if (predicate(reminder)) out += task to reminder
                }
            }
        }
        return out
    }

    /** 到期且未通知的 (task, reminder) 对；按时间升序。已完成任务不再提醒（对齐 core）。 */
    fun dueReminders(now: Long): List<Pair<Task, Reminder>> =
        openReminderPairs { !it.notified && it.remindAt <= now }.sortedBy { it.second.remindAt }

    /** 未来未通知的 (task, reminder) 对（启动恢复与系统闹钟重排用）；REMINDER 候选剪枝。 */
    fun pendingReminders(now: Long): List<Pair<Task, Reminder>> =
        openReminderPairs { !it.notified && it.remindAt > now }

    /** 标记已触发；持续提醒自动排下一次，否则置 notified。 */
    fun markReminderNotified(taskId: Long, reminderId: Long, now: Long = Clock.System.now().toEpochMilliseconds()) {
        val source = task(taskId)?.reminders?.firstOrNull { it.id == reminderId }
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                val reminders = task.reminders.map { reminder ->
                    if (reminder.id != reminderId) {
                        reminder
                    } else if (reminder.isConstant && (reminder.intervalMs ?: 0) > 0) {
                        reminder.copy(
                            remindAt = now + ConstantInterval.normalize(reminder.intervalMs),
                            notified = false,
                        )
                    } else {
                        reminder.copy(notified = true)
                    }
                }
                task.copy(reminders = reminders)
            } ?: d
        }
        val title = task(taskId)?.title ?: "任务提醒"
        if (source?.isConstant == true) {
            ReminderPlatform.schedule(
                ReminderSchedule(
                    reminderId,
                    taskId,
                    now + ConstantInterval.normalize(source.intervalMs),
                    title,
                    "持续提醒",
                ),
            )
        } else {
            ReminderPlatform.cancel(reminderId)
        }
    }

    fun snoozeReminder(
        taskId: Long,
        reminderId: Long,
        minutes: Int,
        baseMillis: Long = Clock.System.now().toEpochMilliseconds(),
    ) {
        val current = task(taskId) ?: return
        if (current.inTrash || current.done) return
        val reminder = current.reminders.firstOrNull { it.id == reminderId } ?: return
        val at = baseMillis + minutes * 60_000L
        mutate { d ->
            updateTaskInData(d, taskId) { task ->
                task.copy(
                    reminders = task.reminders.map {
                        if (it.id == reminderId) it.copy(remindAt = at, notified = false) else it
                    },
                )
            } ?: d
        }
        logNotification("snooze", taskId, current.title)
        ReminderPlatform.schedule(
            ReminderSchedule(
                reminderId = reminderId,
                taskId = taskId,
                atMillis = at,
                title = current.title,
                body = if (reminder.isConstant) "持续提醒" else "提醒时间到",
                intervalMs = if (reminder.isConstant) reminder.intervalMs ?: 0L else 0L,
            ),
        )
    }

    // ── 通知历史（本地轨迹，不进云同步） ──────────────────

    /** 追加一条通知轨迹；保留最近 [NOTIFICATION_LOG_LIMIT] 条防无界增长。 */
    fun logNotification(
        kind: String,
        taskId: Long,
        taskTitle: String,
        at: Long = Clock.System.now().toEpochMilliseconds(),
    ) {
        var next = data.nextId
        val entry = cn.wait.orbit.cmp.data.model.NotificationLogEntry(next++, kind, taskId, taskTitle, at)
        mutate {
            it.copy(
                notificationLog = (listOf(entry) + it.notificationLog).take(NOTIFICATION_LOG_LIMIT),
                nextId = next,
            )
        }
    }

    /** 通知历史（倒序）；kind 为 null 表示全部。 */
    fun notificationLog(kind: String?, limit: Int): List<cn.wait.orbit.cmp.data.model.NotificationLogEntry> =
        data.notificationLog
            .asSequence()
            .filter { kind == null || it.kind == kind }
            .sortedByDescending { it.createdAt }
            .take(limit.coerceIn(1, 200))
            .toList()

    fun notificationLogCount(): Int = data.notificationLog.size

    fun clearNotificationLog(): Int {
        val count = data.notificationLog.size
        if (count > 0) mutate { it.copy(notificationLog = emptyList()) }
        return count
    }

    // ── 保存筛选器 ────────────────────────────────────────

    fun createSavedFilter(name: String, conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions): Long {
        var next = data.nextId
        val id = next++
        val now = nowEpochMillis()
        mutate {
            it.copy(
                savedFilters = it.savedFilters + cn.wait.orbit.cmp.data.model.SavedFilter(
                    id = id,
                    name = name.trim(),
                    conditions = conditions,
                    uuid = "filter-$id-$now",
                    updatedAt = now,
                ),
                nextId = next,
            )
        }
        return id
    }

    fun updateSavedFilter(id: Long, name: String, conditions: cn.wait.orbit.cmp.data.model.TaskFilterConditions) {
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(savedFilters = d.savedFilters.map {
                if (it.id == id) it.copy(name = name.trim(), conditions = conditions, updatedAt = now) else it
            })
        }
    }

    fun deleteSavedFilter(id: Long) {
        val today = todayLocal().epochDay()
        val now = nowEpochMillis()
        mutate { d ->
            d.copy(savedFilters = d.savedFilters.map {
                if (it.id == id) it.copy(deletedAt = today, updatedAt = now) else it
            })
        }
    }

    // ── 本机存储维护（设置主页「数据库维护」卡） ──────────

    /**
     * 本机存储维护（CMP JSON 快照等价于 Flutter `dbMaintenance`）：
     * - 裁剪超出上限的本地留档（通知历史 500 / 同步历史 20 / 冲突留档 500），
     *   这些表/偏好不参与云同步，不改动任务、项目、标签、筛选器等业务数据；
     * - 按当前格式紧凑重写一次整库快照（原子落盘，加密库仍走信封），
     *   清除旧数据可能遗留的未知字段/空白并量化前后明文字节数。
     *
     * 不经过 `mutate`：不递增本地业务写序号、不触发提醒重排，也不发同步回环。
     */
    fun maintainStorage(): StorageMaintenanceResult {
        val before = data
        val bytesBefore = json.encodeToString(OrbitData.serializer(), before).encodeToByteArray().size
        val notifications = before.notificationLog.take(NOTIFICATION_LOG_LIMIT)
        val history = before.settings.syncHistory.take(20)
        val conflicts = before.syncConflicts.take(CONFLICT_LIMIT)
        val next = if (
            notifications.size == before.notificationLog.size &&
            history.size == before.settings.syncHistory.size &&
            conflicts.size == before.syncConflicts.size
        ) {
            before
        } else {
            before.copy(
                notificationLog = notifications,
                syncConflicts = conflicts,
                settings = before.settings.copy(syncHistory = history),
            )
        }
        val bytesAfter = json.encodeToString(OrbitData.serializer(), next).encodeToByteArray().size
        if (next !== before) data = next
        // 即使无需裁剪也重写一次：规范化格式、回收历史未知字段/空白占用的空间。
        persistSync()
        val error = lastPersistError
        return StorageMaintenanceResult(
            bytesBefore = bytesBefore,
            bytesAfter = bytesAfter,
            notificationRowsPruned = before.notificationLog.size - notifications.size,
            syncHistoryRowsPruned = before.settings.syncHistory.size - history.size,
            conflictRowsPruned = before.syncConflicts.size - conflicts.size,
            persisted = error == null,
            error = error,
        )
    }

    // ── 导入 / 导出 / 备份 ────────────────────────────────

    /**
     * 明文 JSON；[includeDeleted] 为 false 时排除回收站任务与指向它们的关联。
     *
     * 安全口径：**剥离同步凭据与口令校验器**——`syncConfig` 含 WebDAV/S3
     * 账号密码、`masterAuth`/`syncCrypto` 含主密码/同步口令校验器，明文备份
     * 分享出去会泄露；业务数据与本地通知轨迹保留以支持整库恢复。
     */
    /** 备份/导出用业务快照（剥离本机凭据与口令校验器，不落明文口令）。 */
    fun snapshotForExport(includeDeleted: Boolean = true): OrbitData {
        val payload = if (includeDeleted) {
            data
        } else {
            val aliveIds = data.tasks.filterNot { it.inTrash }.map { it.id }.toSet()
            val trashedTitles = data.tasks.filter { it.inTrash }.map { it.title }.toSet()
            data.copy(
                tasks = data.tasks.filterNot { it.inTrash }.map { task ->
                    if (trashedTitles.isEmpty()) {
                        task
                    } else {
                        // 关联活动详情里带对方标题：排除回收站导出时同步剔除指向已删除任务的关联轨迹。
                        task.copy(
                            activities = task.activities.filterNot { activity ->
                                (activity.kind == "link_add" || activity.kind == "link_remove") &&
                                    trashedTitles.any { title -> activity.detail.contains(title) }
                            },
                        )
                    }
                },
                relations = data.relations.filter {
                    it.taskId in aliveIds && it.otherTaskId in aliveIds
                },
                // 明文/普通备份不携带墓碑：恢复方只需要活数据（对齐 core 明文导出口径）。
                projects = data.projects.filter { it.deletedAt == null },
                labels = data.labels.filter { it.deletedAt == null },
                templates = data.templates.filter { it.deletedAt == null },
                savedFilters = data.savedFilters.filter { it.deletedAt == null },
            )
        }
        return payload.copy(
            settings = payload.settings.copy(
                masterAuth = MasterAuth(),
                syncConfig = SyncConfig(),
                syncCrypto = SyncCryptoMeta(),
                syncHistory = emptyList(),
            ),
        )
    }

    fun exportJson(includeDeleted: Boolean = true): String =
        json.encodeToString(OrbitData.serializer(), snapshotForExport(includeDeleted))

    /**
     * 自动备份载荷：本机加密开启时输出与主库同格式的加密信封
     * （主密码可解密），否则返回 null 由调用方回退明文 JSON。
     */
    fun exportEncryptedJson(): String? {
        val key = secretKey ?: return null
        val currentSalt = salt ?: return null
        val cipher = OrbitCrypto.encrypt(key, exportJson().encodeToByteArray())
        return EncryptedPayload.encode(currentSalt, iterations, cipher)
    }

    /** 云同步载荷：剥离本机通知轨迹、冲突留档与全部本机凭据/排期设置（对齐 Flutter 仅同步业务表口径）。 */
    fun exportSyncJson(): String =
        json.encodeToString(
            OrbitData.serializer(),
            data.copy(
                notificationLog = emptyList(),
                syncConflicts = emptyList(),
                // 凭据/主密码校验器/同步口令校验器/备份排期只属本机，绝不随业务快照上云。
                settings = data.settings.copy(
                    deviceId = "",
                    masterAuth = MasterAuth(),
                    syncConfig = SyncConfig(),
                    syncCrypto = SyncCryptoMeta(),
                    syncHistory = emptyList(),
                    backup = cn.wait.orbit.cmp.data.model.BackupPrefs(),
                ),
            ),
        )

    /**
     * 覆盖式导入完整备份；返回导入的任务数。
     *
     * 先做形状校验：core 明文导出 JSON（`format=orbit.plaintext-export`）等异形文件
     * 若直接喂给 `OrbitData` 反序列化会因字段全有默认值而“成功”解出空库，覆盖后
     * 等于静默清库——必须显式拒绝并给出可读原因。
     */
    fun importJson(text: String): Int {
        val elem = runCatching { json.parseToJsonElement(text) }.getOrElse {
            throw IllegalArgumentException("不是有效的 JSON 备份：${it.message ?: "解析失败"}")
        }
        val obj = elem as? kotlinx.serialization.json.JsonObject
            ?: throw IllegalArgumentException("不是有效的 JSON 备份：顶层必须是对象")
        if (obj.containsKey("format") || obj.containsKey("tables")) {
            val fmt = (obj["format"] as? kotlinx.serialization.json.JsonPrimitive)?.content
            throw IllegalArgumentException(
                if (fmt == "orbit.plaintext-export") {
                    "这是 Flutter/core 明文导出文件（orbit.plaintext-export），不是 CMP 备份；请使用 .orfullsync 备份恢复"
                } else {
                    "不是 CMP 备份格式（缺少 tasks/projects/settings 快照字段）"
                },
            )
        }
        listOf("tasks", "projects", "labels", "settings").firstOrNull { !obj.containsKey(it) }?.let {
            throw IllegalArgumentException("不是 CMP 备份格式：缺少 `$it` 字段")
        }
        val rawImported = backfillSyncKeys(json.decodeFromJsonElement(OrbitData.serializer(), obj))
        val previous = data
        // 本机身份与本机凭据（设备标识/主密码/同步配置与校验器/本地留档/排期）不随
        // JSON 或全量备份恢复被来源设备覆盖；exportJson 本就不导出这些字段。
        val imported = rawImported.copy(
            settings = rawImported.settings.copy(
                deviceId = previous.settings.deviceId,
                masterAuth = previous.settings.masterAuth,
                syncConfig = previous.settings.syncConfig,
                syncCrypto = previous.settings.syncCrypto,
                syncHistory = previous.settings.syncHistory,
                backup = previous.settings.backup,
                updateChannel = previous.settings.updateChannel,
                oledBlack = previous.settings.oledBlack,
                highContrast = previous.settings.highContrast,
                bottomBarStyle = previous.settings.bottomBarStyle,
                hapticFeedback = previous.settings.hapticFeedback,
            ),
        )
        val maxId = (imported.tasks.map { it.id } + imported.projects.map { it.id } +
            imported.labels.map { it.id } + imported.savedFilters.map { it.id }).maxOrNull() ?: 0L
        data = imported.copy(nextId = maxOf(imported.nextId, maxId + 1))
        bumpRevisions(previous)
        bumpBusinessWrite(previous, data)
        persistSync()
        scheduleReminderSync()
        return imported.tasks.size
    }

    fun exportCsv(includeDeleted: Boolean = true): String {
        // 导出范围对齐 core：未删除任务全量（含归档项目任务）；只有显式排除回收站时才剔除墓碑。
        val source = if (includeDeleted) data.tasks else data.tasks.filterNot { it.inTrash }
        // 名称回填只认活数据：墓碑项目/标签不应出现在导出列里。
        val projectsById = projects.associateBy { it.id }
        val labelsById = labels.associateBy { it.id }
        fun esc(value: String?): String {
            val v = value ?: ""
            return if (v.any { it == ',' || it == '"' || it == '\n' || it == '\r' }) {
                "\"" + v.replace("\"", "\"\"") + "\""
            } else {
                v
            }
        }
        // 列名/顺序/单位对齐 Flutter/core `plaintext_export_api`（日期为本地毫秒时间戳、
        // 标签分号分隔、含 id/status/done/done_at/start_date/percent_done/时间戳），
        // 保证 CMP 导出可被 Flutter/core 直接按 Orbit 预设导入；旧 CMP 列名仍由导入器兼容。
        val header = "id,title,project,labels,priority,status,done,done_at,due_date,start_date,percent_done,description,created_at,updated_at"
        fun dayToMs(day: Int?): String = day?.let { epochDayStartMillis(it).toString() } ?: ""
        fun dayTimeToMs(day: Int?, time: Int?): String =
            day?.let { (epochDayStartMillis(it) + (time ?: 0) * 60_000L).toString() } ?: ""
        val rows = source.joinToString("\n") { task ->
            listOf(
                task.id.toString(),
                esc(task.title),
                esc(projectsById[task.projectId]?.title),
                esc(task.labelIds.mapNotNull { labelsById[it]?.title }.joinToString(";")),
                task.priority.toString(),
                task.status.name.lowercase(),
                if (task.done) "1" else "0",
                task.doneAtMs?.toString() ?: dayToMs(task.doneAt),
                dayTimeToMs(task.dueDate, task.dueTime),
                dayTimeToMs(task.startDate, task.startTime),
                task.percentDone.toString(),
                esc(task.description),
                epochDayStartMillis(task.createdAt).toString(),
                task.updatedAt.toString(),
            ).joinToString(",")
        }
        // UTF-8 BOM：Excel 直接双击打开中文不乱码（对齐 core plaintext_export）。
        return "\uFEFF" + header + "\n" + rows
    }

    /**
     * CSV / ICS 导入（预设档位，同步入口）。返回统计；跳过行原因写进 notes。
     * 项目/标签按标题不区分大小写匹配，缺失即自动创建；整批一次 mutation。
     */
    fun importCsvPreset(text: String, preset: CsvImportPreset): CsvImportStats {
        val rows = mapCsvRows(text, preset)
        return importCsvRowsIncremental(rows, batchSize = Int.MAX_VALUE)
    }

    /**
     * 分批追加已映射的行（导入任务用）。
     *
     * 每 [batchSize] 行落一次 mutation：进度/取消边界都在批次之间，
     * 取消时已提交批次保留（对齐 Flutter `csv_import_job` 的行边界取消）。
     * 项目/标签在同一份注册表里跨批次复用，不会重复创建。
     */
    fun importCsvRowsIncremental(
        rows: List<CsvImportRow>,
        batchSize: Int = 500,
        isCancelled: () -> Boolean = { false },
        onProgress: (processed: Int, imported: Int, skipped: Int) -> Unit = { _, _, _ -> },
    ): CsvImportStats {
        val today = todayLocal().epochDay()
        val nowMs = nowEpochMillis()
        var next = data.nextId
        // 仅匹配存活项目/标签（与 core csv_import_api 一致；墓碑同名项不得再挂新任务）。
        val newProjects = data.projects.filter { it.deletedAt == null }.toMutableList()
        val newLabels = data.labels.filter { it.deletedAt == null }.toMutableList()
        val projectIdsByKey = HashMap<String, Long>(newProjects.size * 2)
        newProjects.forEach { projectIdsByKey[it.title.lowercase()] = it.id }
        val labelIdsByKey = HashMap<String, Long>(newLabels.size * 2)
        newLabels.forEach { labelIdsByKey[it.title.lowercase()] = it.id }
        val uuidBase = nowMs
        val batch = mutableListOf<Task>()
        val notes = mutableListOf<String>()
        var imported = 0
        var skipped = 0
        var position = (data.tasks.maxOfOrNull { it.position } ?: 0) + 1
        var cancelled = false

        fun flushBatch() {
            if (batch.isEmpty() && newProjects.size == data.projects.size && newLabels.size == data.labels.size) return
            mutate { d ->
                d.copy(
                    tasks = d.tasks + batch,
                    projects = newProjects.toList(),
                    labels = newLabels.toList(),
                    nextId = next,
                )
            }
            batch.clear()
        }

        for ((index, row) in rows.withIndex()) {
            if (isCancelled()) {
                cancelled = true
                break
            }
            if (row.skipReason != null) {
                skipped++
                if (notes.size < 20) notes += "第 ${row.sourceLine} 行跳过：${row.skipReason}"
            } else {
                val projectId = row.projectTitle?.takeIf { it.isNotBlank() }?.let { name ->
                    val key = name.lowercase()
                    projectIdsByKey[key] ?: run {
                        val id = next++
                        newProjects += Project(id, "import-p-$id", name, sortOrder = newProjects.size, hexColor = "#3B82F6")
                        projectIdsByKey[key] = id
                        id
                    }
                }
                val labelIds = row.labelNames.mapNotNull { name ->
                    if (name.isBlank()) {
                        null
                    } else {
                        val key = name.lowercase()
                        labelIdsByKey[key] ?: run {
                            val id = next++
                            newLabels += Label(id, name, "#3B82F6")
                            labelIdsByKey[key] = id
                            id
                        }
                    }
                }
                val id = next++
                val status = row.status ?: TaskStatus.PENDING
                batch += Task(
                    id = id,
                    uuid = "import-$id-$uuidBase",
                    title = row.title,
                    description = row.description?.takeIf { it.isNotBlank() },
                    projectId = projectId,
                    priority = (row.priority ?: 0).coerceIn(0, 5),
                    status = status,
                    doneAt = row.doneDay ?: if (status == TaskStatus.DONE) today else null,
                    doneAtMs = row.doneAtMs,
                    dueDate = row.dueDate,
                    dueTime = row.dueTime,
                    startDate = row.startDate,
                    startTime = row.startTime,
                    myDayDate = if (row.myDay) today else null,
                    repeatDays = row.repeatDays.coerceAtLeast(0),
                    percentDone = (row.percentDone ?: 0).coerceIn(0, 100),
                    labelIds = labelIds,
                    createdAt = today,
                    updatedAt = nowMs,
                    position = position++,
                )
                imported++
                if (batch.size >= batchSize) {
                    flushBatch()
                    onProgress(index + 1, imported, skipped)
                }
            }
        }
        flushBatch()
        onProgress(rows.size, imported, skipped)
        return CsvImportStats(success = imported, skipped = skipped, notes = notes, cancelled = cancelled)
    }

    /** 兼容旧入口：Orbit 自家 CSV 追加导入，返回成功条数。 */
    fun importCsv(text: String): Int = importCsvPreset(text, CsvImportPreset.ORBIT).success

    fun exportIcs(): String {
        val instantNow = kotlin.time.Clock.System.now()
        val nowUtc = icsUtc(instantNow.toEpochMilliseconds())
        val zone = kotlinx.datetime.TimeZoneContext.System.currentTimeZone()
        val tzId = runCatching { zone.id }.getOrDefault("UTC").ifBlank { "UTC" }
        val localNow = instantNow.toLocalDateTime(zone)
        val utcNow = instantNow.toLocalDateTime(kotlinx.datetime.TimeZone.UTC)
        val localMinutes = localNow.date.epochDay() * 1440 + localNow.hour * 60 + localNow.minute
        val utcMinutes = utcNow.date.epochDay() * 1440 + utcNow.hour * 60 + utcNow.minute
        val offsetMinutes = localMinutes - utcMinutes
        val sign = if (offsetMinutes < 0) "-" else "+"
        val absOffset = kotlin.math.abs(offsetMinutes)
        val offset = "$sign${(absOffset / 60).toString().padStart(2, '0')}${(absOffset % 60).toString().padStart(2, '0')}"
        val sb = StringBuilder()
        sb.append("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Orbit//CMP//CN\r\nCALSCALE:GREGORIAN\r\n")
        // 无条件输出 VTIMEZONE，保证 DUE;TZID=<IANA> 引用始终可解析（对齐 core）。
        sb.append("BEGIN:VTIMEZONE\r\nTZID:").append(tzId).append("\r\nBEGIN:STANDARD\r\nDTSTART:19700101T000000\r\n")
        sb.append("TZOFFSETFROM:").append(offset).append("\r\nTZOFFSETTO:").append(offset)
        sb.append("\r\nTZNAME:").append(tzId).append("\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\nMETHOD:PUBLISH\r\n")
        // 导出全量未删除任务（含归档项目任务），对齐 core export_ics。
        data.tasks.filterNot { it.inTrash }.forEach { task ->
            sb.append("BEGIN:VTODO\r\n")
            sb.append("UID:").append(task.uuid).append("@orbit\r\n")
            sb.append("DTSTAMP:").append(nowUtc).append("\r\n")
            sb.append("SUMMARY:").append(escapeIcsText(task.title)).append("\r\n")
            if (!task.description.isNullOrEmpty()) sb.append("DESCRIPTION:").append(escapeIcsText(task.description)).append("\r\n")
            val project = project(task.projectId)?.title
            if (project != null) sb.append("CATEGORIES:").append(escapeIcsText(project)).append("\r\n")
            task.dueDate?.let { day ->
                val date = cn.wait.orbit.cmp.core.time.dateFromEpochDay(day)
                val dateText = "${date.year}${date.month.number.toString().padStart(2, '0')}${date.day.toString().padStart(2, '0')}"
                // 对齐 core：DUE 一律本地时区带时分表达（纯日期即当地 00:00，导入侧归一为无时刻）。
                val time = task.dueTime ?: 0
                sb.append("DUE;TZID=").append(tzId).append(":").append(dateText).append("T")
                    .append((time / 60).toString().padStart(2, '0'))
                    .append((time % 60).toString().padStart(2, '0'))
                    .append("00\r\n")
            }
            task.startDate?.let { day ->
                val date = cn.wait.orbit.cmp.core.time.dateFromEpochDay(day)
                val dateText = "${date.year}${date.month.number.toString().padStart(2, '0')}${date.day.toString().padStart(2, '0')}"
                val startTime = task.startTime
                if (startTime == null) {
                    sb.append("DTSTART;VALUE=DATE:").append(dateText).append("\r\n")
                } else {
                    sb.append("DTSTART;TZID=").append(tzId).append(":").append(dateText).append("T")
                        .append((startTime / 60).toString().padStart(2, '0'))
                        .append((startTime % 60).toString().padStart(2, '0'))
                        .append("00\r\n")
                }
            }
            // RFC 5545：1 最高 9 最低；任务 5→1 … 1→5，0 省略
            if (task.priority in 1..5) sb.append("PRIORITY:").append(6 - task.priority).append("\r\n")
            if (task.done) {
                val doneMillis = task.doneAtMs ?: task.doneAt?.let { epochDayStartMillis(it) }
                if (doneMillis != null) {
                    sb.append("COMPLETED:").append(icsUtc(doneMillis)).append("\r\n")
                }
                sb.append("STATUS:COMPLETED\r\n")
            } else {
                sb.append(if (task.status == TaskStatus.DOING) "STATUS:IN-PROCESS\r\n" else "STATUS:NEEDS-ACTION\r\n")
            }
            sb.append("END:VTODO\r\n")
        }
        sb.append("END:VCALENDAR\r\n")
        return sb.toString()
    }

    private fun icsUtc(epochMillis: Long): String {
        val dt = kotlin.time.Instant.fromEpochMilliseconds(epochMillis)
            .toLocalDateTime(kotlinx.datetime.TimeZone.UTC)
        return "${dt.year.toString().padStart(4, '0')}${dt.month.number.toString().padStart(2, '0')}" +
            "${dt.day.toString().padStart(2, '0')}T${dt.hour.toString().padStart(2, '0')}" +
            "${dt.minute.toString().padStart(2, '0')}${dt.second.toString().padStart(2, '0')}Z"
    }

    /**
     * 云同步合并：按 uuid 并集、较新 updatedAt 胜出；删除墓碑保留。
     *
     * baselineMs 非空时（上次同步的毫秒时刻）记录「双方都在 baseline 之后
     * 修改过」的真并发冲突，供冲突记录页恢复败方版本；删除/复活裁决不留档。
     * settings 保留本机（凭据/外观不跨设备覆盖）。
     */
    /**
     * 远端快照 ID 重映射（对齐 core 云同步按 uuid 解析父引用）：
     * 同 uuid 复用本机 id，新实体分配 nextId 起的新 id，并同步改写
     * projectId / labelIds / 关系两端 / 模板与筛选器条件里的引用，
     * 避免两端独立自增 id 撞号把任务挂到错误项目/标签/关系上。
     */
    private fun remapRemoteIds(remote: OrbitData, startNext: Long): Pair<OrbitData, Long> {
        var next = startNext
        fun alloc(): Long = next++
        val localProjectByUuid = data.projects.associate { it.uuid to it.id }
        val localLabelByUuid = data.labels.associate { it.uuid to it.id }
        val localTaskByUuid = data.tasks.associate { it.uuid to it.id }
        val localTemplateByUuid = data.templates.associate { it.uuid to it.id }
        val localFilterByUuid = data.savedFilters.associate { it.uuid to it.id }
        val localRelationByUuid = data.relations.associate { it.uuid to it.id }

        val projectMap = HashMap<Long, Long>()
        val projectRemapped =
            remote.projects.map { p ->
                val nid = localProjectByUuid[p.uuid] ?: alloc()
                projectMap[p.id] = nid
                p
            }
        // 两遍映射：父项目可能排在子项目之后，先集齐全部旧→新 id 再改写 parentId
        // （未知/自引用父级置空），避免同步后项目树被拍平或误挂到本机无关项目。
        val projects =
            projectRemapped.map { p ->
                val nid = projectMap.getValue(p.id)
                p.copy(
                    id = nid,
                    parentId = p.parentId?.let { projectMap[it] }?.takeIf { it != nid },
                )
            }
        val labelMap = HashMap<Long, Long>()
        val labels =
            remote.labels.map { l ->
                val nid = localLabelByUuid[l.uuid] ?: alloc()
                labelMap[l.id] = nid
                l.copy(id = nid)
            }
        val taskMap = HashMap<Long, Long>()
        val taskRemapped =
            remote.tasks.map { t ->
                val nid = localTaskByUuid[t.uuid] ?: alloc()
                taskMap[t.id] = nid
                t
            }
        val tasks =
            taskRemapped.map { t ->
                t.copy(
                    id = taskMap.getValue(t.id),
                    projectId = t.projectId?.let { projectMap[it] },
                    labelIds = t.labelIds.mapNotNull { labelMap[it] },
                )
            }
        val templates =
            remote.templates.map { t ->
                t.copy(
                    id = localTemplateByUuid[t.uuid] ?: alloc(),
                    projectId = t.projectId?.let { projectMap[it] },
                    labelIds = t.labelIds.mapNotNull { labelMap[it] },
                )
            }
        val savedFilters =
            remote.savedFilters.map { f ->
                f.copy(
                    id = localFilterByUuid[f.uuid] ?: alloc(),
                    conditions = f.conditions.copy(
                        projectIds = f.conditions.projectIds.mapNotNull { projectMap[it] }.toSet(),
                        labelIds = f.conditions.labelIds.mapNotNull { labelMap[it] }.toSet(),
                    ),
                )
            }
        val relations =
            remote.relations.mapNotNull { r ->
                val taskId = taskMap[r.taskId] ?: return@mapNotNull null
                val otherId = taskMap[r.otherTaskId] ?: return@mapNotNull null
                r.copy(
                    id = localRelationByUuid[r.uuid] ?: alloc(),
                    taskId = taskId,
                    otherTaskId = otherId,
                )
            }
        return remote.copy(
            projects = projects,
            labels = labels,
            tasks = tasks,
            templates = templates,
            savedFilters = savedFilters,
            relations = relations,
        ) to next
    }

    /** 合并远端快照；返回本轮新增的冲突留档条数（同步历史用）。 */
    fun mergeFromRemote(remoteInput: OrbitData, baselineMs: Long? = null): Int {
        val rawRemote = backfillSyncKeys(remoteInput)
        val startNext =
            maxOf(
                data.nextId,
                rawRemote.nextId,
                (data.tasks.map { it.id } + data.projects.map { it.id } + data.labels.map { it.id } +
                    data.templates.map { it.id } + data.savedFilters.map { it.id } + data.relations.map { it.id })
                    .maxOrNull()?.plus(1) ?: 1L,
                (rawRemote.tasks.map { it.id } + rawRemote.projects.map { it.id } + rawRemote.labels.map { it.id } +
                    rawRemote.templates.map { it.id } + rawRemote.savedFilters.map { it.id } + rawRemote.relations.map { it.id })
                    .maxOrNull()?.plus(1) ?: 1L,
            )
        val (remote, remappedNext) = remapRemoteIds(rawRemote, startNext)
        val now = Clock.System.now().toEpochMilliseconds()
        var next = remappedNext
        val recorded = mutableListOf<SyncConflict>()

        fun <T> merge(
            table: String,
            localList: List<T>,
            remoteList: List<T>,
            key: (T) -> String,
            stamp: (T) -> Long,
            deleted: (T) -> Boolean,
            title: (T) -> String,
            encode: (T) -> String,
        ): List<T> {
            val map = LinkedHashMap<String, T>()
            localList.forEach { map[key(it)] = it }
            remoteList.forEach { incoming ->
                val current = map[key(incoming)]
                if (current == null) {
                    map[key(incoming)] = incoming
                    return@forEach
                }
                val localStamp = stamp(current)
                val remoteStamp = stamp(incoming)
                // 毫秒戳同刻（旧版数据迁移后/同毫秒并发）时「删除 vs 编辑」让墓碑胜出，
                // 否则当天创建又删除的条目会被旧设备复活；不同刻严格按毫秒 LWW。
                val remoteWins = if (remoteStamp == localStamp) {
                    if (deleted(current) != deleted(incoming)) deleted(incoming) else true
                } else {
                    remoteStamp > localStamp
                }
                val winner = if (remoteWins) incoming else current
                val loser = if (remoteWins) current else incoming
                val needsRecord = baselineMs != null && !deleted(current) && !deleted(incoming) &&
                    localStamp > baselineMs && remoteStamp > baselineMs && localStamp != remoteStamp
                if (needsRecord &&
                    data.syncConflicts.none {
                        it.resolution == "unresolved" && it.tableName == table && it.recordUuid == key(current) &&
                            it.loserUpdatedAt == minOf(localStamp, remoteStamp) &&
                            it.winnerUpdatedAt == maxOf(localStamp, remoteStamp)
                    } &&
                    recorded.none { it.tableName == table && it.recordUuid == key(current) }
                ) {
                    recorded += SyncConflict(
                        id = next++,
                        tableName = table,
                        recordUuid = key(current),
                        recordTitle = title(winner).take(80),
                        decision = "lww",
                        loserSide = if (remoteWins) "local" else "remote",
                        winnerSide = if (remoteWins) "remote" else "local",
                        loserPayload = encode(loser),
                        winnerPayload = encode(winner),
                        loserUpdatedAt = minOf(localStamp, remoteStamp),
                        winnerUpdatedAt = maxOf(localStamp, remoteStamp),
                        createdAt = now,
                    )
                }
                map[key(incoming)] = winner
            }
            return map.values.toList()
        }

        val mergedTasks = merge(
            table = "task",
            localList = data.tasks,
            remoteList = remote.tasks,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { it.title },
            // 冲突留档剥离附件二进制：base64 整任务复制会在 500 条上限下吃光内存，
            // 恢复败方时保留本机当前附件（Flutter 的附件在独立表，同样不随版本回滚）。
            encode = { json.encodeToString(Task.serializer(), it.copy(attachments = emptyList())) },
        )
        val mergedProjects = merge(
            table = "project",
            localList = data.projects,
            remoteList = remote.projects,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { it.title },
            encode = { json.encodeToString(Project.serializer(), it) },
        )
        val mergedRelations = merge(
            table = "task_relation",
            localList = data.relations,
            remoteList = remote.relations,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { "#${it.taskId}→#${it.otherTaskId}" },
            encode = { json.encodeToString(TaskRelation.serializer(), it) },
        )
        // 标签/模板/筛选器：按同步主键做 LWW 合并，删除留软删墓碑
        // （旧设备带回的编辑若更新则复活，否则删除胜出；墓碑过期后回收）。
        val mergedLabels = merge(
            table = "label",
            localList = data.labels,
            remoteList = remote.labels,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { it.title },
            encode = { json.encodeToString(cn.wait.orbit.cmp.data.model.Label.serializer(), it) },
        )
        val mergedTemplates = merge(
            table = "template",
            localList = data.templates,
            remoteList = remote.templates,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { it.name },
            encode = { json.encodeToString(cn.wait.orbit.cmp.data.model.TaskTemplate.serializer(), it) },
        )
        val mergedSavedFilters = merge(
            table = "saved_filter",
            localList = data.savedFilters,
            remoteList = remote.savedFilters,
            key = { it.uuid },
            stamp = { it.updatedAt },
            deleted = { it.deletedAt != null },
            title = { it.name },
            encode = { json.encodeToString(cn.wait.orbit.cmp.data.model.SavedFilter.serializer(), it) },
        )
        val maxId = (mergedTasks.map { it.id } + mergedProjects.map { it.id } +
            mergedRelations.map { it.id } + mergedLabels.map { it.id } +
            mergedTemplates.map { it.id } + mergedSavedFilters.map { it.id }).maxOrNull() ?: 0L
        val previous = data
        data = data.copy(
            tasks = mergedTasks,
            projects = mergedProjects,
            labels = mergedLabels,
            savedFilters = mergedSavedFilters,
            templates = mergedTemplates,
            relations = mergedRelations,
            syncConflicts = (recorded + data.syncConflicts).take(CONFLICT_LIMIT),
            nextId = maxOf(next, maxId + 1),
        )
        bumpRevisions(previous)
        bumpBusinessWrite(previous, data)
        persistSync()
        scheduleReminderSync()
        return recorded.size
    }

    // ── 同步冲突记录（本地留档，不进云同步） ─────────────

    fun listConflicts(resolution: String?, limit: Int = 200): List<SyncConflict> =
        data.syncConflicts.asSequence()
            .filter { resolution == null || it.resolution == resolution }
            .sortedByDescending { it.createdAt }
            .take(limit.coerceIn(1, CONFLICT_LIMIT))
            .toList()

    fun countConflicts(resolution: String?): Int =
        data.syncConflicts.count { resolution == null || it.resolution == resolution }

    /** 恢复败方整体版本（跳过 id/uuid/created/deleted 元字段），version/updatedAt 前进。 */
    fun restoreConflict(id: Long, now: Long = Clock.System.now().toEpochMilliseconds()): Boolean {
        val conflict = data.syncConflicts.firstOrNull { it.id == id && it.resolution == "unresolved" } ?: return false
        when (conflict.tableName) {
            "task" -> {
                val local = data.tasks.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(Task.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    createdAt = local.createdAt,
                    deletedAt = local.deletedAt,
                    // 冲突载荷刻意剥离附件二进制；恢复败方时保留本机当前附件，
                    // 与 Flutter 附件表独立于任务版本的口径一致。
                    attachments = local.attachments,
                    updatedAt = now,
                )
                mutate { d ->
                    val updated = updateTaskInData(d, local.id) { restored } ?: d
                    updated.copy(
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            "project" -> {
                val local = data.projects.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(Project.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    sortOrder = local.sortOrder,
                    deletedAt = local.deletedAt,
                    updatedAt = now,
                )
                mutate { d ->
                    d.copy(
                        projects = d.projects.map { if (it.id == local.id) restored else it },
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            "label" -> {
                val local = data.labels.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(Label.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    deletedAt = local.deletedAt,
                    updatedAt = now,
                )
                mutate { d ->
                    d.copy(
                        labels = d.labels.map { if (it.id == local.id) restored else it },
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            "template" -> {
                val local = data.templates.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(TaskTemplate.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    deletedAt = local.deletedAt,
                    updatedAt = now,
                )
                mutate { d ->
                    d.copy(
                        templates = d.templates.map { if (it.id == local.id) restored else it },
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            "saved_filter" -> {
                val local = data.savedFilters.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(SavedFilter.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    deletedAt = local.deletedAt,
                    updatedAt = now,
                )
                mutate { d ->
                    d.copy(
                        savedFilters = d.savedFilters.map { if (it.id == local.id) restored else it },
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            "task_relation" -> {
                val local = data.relations.firstOrNull { it.uuid == conflict.recordUuid } ?: return false
                val loser = runCatching {
                    json.decodeFromString(TaskRelation.serializer(), conflict.loserPayload)
                }.getOrNull() ?: return false
                val restored = loser.copy(
                    id = local.id,
                    uuid = local.uuid,
                    taskId = local.taskId,
                    otherTaskId = local.otherTaskId,
                    createdAt = local.createdAt,
                    deletedAt = local.deletedAt,
                    updatedAt = now,
                )
                mutate { d ->
                    d.copy(
                        relations = d.relations.map { if (it.id == local.id) restored else it },
                        syncConflicts = d.syncConflicts.map {
                            if (it.id == id) it.copy(resolution = "restored", resolvedAt = now) else it
                        },
                    )
                }
            }
            else -> return false
        }
        return true
    }

    fun dismissConflict(id: Long, now: Long = Clock.System.now().toEpochMilliseconds()): Boolean {
        if (data.syncConflicts.none { it.id == id && it.resolution == "unresolved" }) return false
        mutate { d ->
            d.copy(syncConflicts = d.syncConflicts.map {
                if (it.id == id) it.copy(resolution = "dismissed", resolvedAt = now) else it
            })
        }
        return true
    }

    fun clearConflicts(resolution: String? = null): Int {
        val count = countConflicts(resolution)
        if (count > 0) {
            mutate { d ->
                d.copy(syncConflicts = d.syncConflicts.filterNot { resolution == null || it.resolution == resolution })
            }
        }
        return count
    }

    // ── 节假日缓存 ────────────────────────────────────────

    fun holiday(dateKey: String): cn.wait.orbit.cmp.data.model.HolidayEntry? =
        data.holidays.firstOrNull { it.date == dateKey }

    fun holidayYears(): List<Int> =
        data.holidays.mapNotNull { it.date.take(4).toIntOrNull() }.distinct().sorted()

    /** 清空节假日缓存（内置 2025-2026 会继续兜底，联网缓存可重新拉取）。 */
    fun clearHolidays() {
        mutate { it.copy(holidays = emptyList()) }
    }

    fun saveHolidays(entries: List<cn.wait.orbit.cmp.data.model.HolidayEntry>) {
        if (entries.isEmpty()) return
        val map = LinkedHashMap<String, cn.wait.orbit.cmp.data.model.HolidayEntry>()
        data.holidays.forEach { map[it.date] = it }
        entries.forEach { map[it.date] = it }
        mutate { it.copy(holidays = map.values.sortedBy { e -> e.date }) }
    }

    fun resetToSeed() {
        val previous = data
        data = SeedData.build()
        lockSyncPassword()
        forgetCachedSyncPassword()
        bumpRevisions(previous)
        persistSync()
    }

    // ── 调试测试数据（对齐 Flutter test_data_page / core dev_seed_api）────

    /**
     * 生成示例数据（仅调试构建入口使用）：先清掉上一批 dev-seed 行再写入，
     * 标题带「【示例】」前缀、uuid 以 `dev-seed-` 开头，与手工数据互不影响。
     */
    fun devSeedDemoData(taskCount: Int): DevSeedResult {
        val started = Clock.System.now().toEpochMilliseconds()
        val count = taskCount.coerceIn(1, 20_000)
        val today = todayLocal().epochDay()
        val cleared = devSeedClearInternal()
        var nextId = if (data.nextId <= 0L) 1L else data.nextId
        val nowMs = Clock.System.now().toEpochMilliseconds()
        val projectColors = listOf("#3B82F6", "#8B5CF6", "#F97316")
        val labelColors = listOf("#EF4444", "#F59E0B", "#22C55E", "#3B82F6", "#8B5CF6", "#EC4899", "#14B8A6", "#6366F1")
        val projects = (0 until 3).map { i ->
            val id = nextId++
            Project(
                id = id,
                uuid = "$DEV_SEED_PREFIX" + "project-$i",
                title = "【示例】项目 ${i + 1}",
                hexColor = projectColors[i],
                sortOrder = i,
                updatedAt = nowMs,
            )
        }
        val labels = (0 until 8).map { i ->
            val id = nextId++
            Label(
                id = id,
                title = "【示例】标签 ${i + 1}",
                hexColor = labelColors[i],
                uuid = "$DEV_SEED_PREFIX" + "label-$i",
                updatedAt = nowMs,
            )
        }
        val tasks = ArrayList<Task>(count)
        val relations = ArrayList<TaskRelation>()
        val taskIds = ArrayList<Long>(count)
        var subtaskCount = 0
        var reminderCount = 0
        var commentCount = 0
        var labelLinkCount = 0
        for (i in 0 until count) {
            val id = nextId++
            val cycle = i % 10
            val due: Int? = when (cycle) {
                0, 1 -> null
                2 -> today - 3 - (i % 25)
                3 -> today
                4 -> today + 1 + (i % 30)
                5 -> today - 1
                6 -> today + 7
                else -> today + (i % 30)
            }
            val done = cycle == 8 || (cycle == 9 && i % 3 == 0)
            val status = when {
                done -> TaskStatus.DONE
                i % 7 == 0 -> TaskStatus.DOING
                else -> TaskStatus.PENDING
            }
            val project = if (i % 5 == 0) null else projects[i % projects.size]
            val taskLabelIds = if (i % 4 == 0) {
                emptyList()
            } else {
                (0..(i % 3)).map { labels[(i + it) % labels.size].id }.distinct()
            }
            labelLinkCount += taskLabelIds.size
            val subtasks = if (i % 4 == 1) {
                (0 until 2 + (i % 2)).map { s ->
                    Subtask(id = nextId++, title = "【示例】子任务 ${i + 1}-${s + 1}", done = s == 0 && i % 8 == 1, position = s)
                }
            } else {
                emptyList()
            }
            subtaskCount += subtasks.size
            val reminders = if (i % 5 == 2) {
                listOf(Reminder(id = nextId++, remindAt = nowMs + (i % 24 + 1) * 3_600_000L, title = "【示例】提醒"))
            } else {
                emptyList()
            }
            reminderCount += reminders.size
            val comments = if (i % 7 == 3) {
                listOf(Comment(id = nextId++, content = "【示例】评论 $i", createdAt = nowMs))
            } else {
                emptyList()
            }
            commentCount += comments.size
            tasks += Task(
                id = id,
                uuid = "$DEV_SEED_PREFIX" + "task-$i",
                title = "【示例】任务 ${i + 1}",
                description = if (i % 3 == 0) "示例任务描述 #$i" else null,
                projectId = project?.id,
                priority = i % 6,
                status = status,
                doneAt = if (done) today else null,
                dueDate = due,
                dueTime = if (cycle == 3) 9 * 60 else null,
                favorite = i % 11 == 0,
                myDayDate = if (i % 9 == 0) today else null,
                durationMinutes = if (i % 6 == 0) 30 else null,
                labelIds = taskLabelIds,
                subtasks = subtasks,
                comments = comments,
                reminders = reminders,
                createdAt = today,
                updatedAt = nowMs,
            )
            taskIds += id
        }
        for (k in 0 until count / 20) {
            val a = taskIds[(k * 2) % count]
            val b = taskIds[(k * 2 + 1) % count]
            if (a != b) {
                relations += TaskRelation(
                    id = nextId++,
                    uuid = "$DEV_SEED_PREFIX" + "relation-$k",
                    taskId = a,
                    otherTaskId = b,
                    createdAt = today,
                    updatedAt = nowMs,
                )
            }
        }
        mutate { d ->
            d.copy(
                projects = d.projects + projects,
                labels = d.labels + labels,
                tasks = d.tasks + tasks,
                relations = d.relations + relations,
                nextId = nextId,
            )
        }
        val created = DevSeedCounts(
            projects = projects.size,
            labels = labels.size,
            tasks = tasks.size,
            subtasks = subtaskCount,
            reminders = reminderCount,
            comments = commentCount,
            taskLabels = labelLinkCount,
            taskRelations = relations.size,
        )
        return DevSeedResult(
            created = created,
            cleared = cleared,
            elapsedMs = Clock.System.now().toEpochMilliseconds() - started,
        )
    }

    /** 清除全部 dev-seed 示例数据（物理删除；手工数据不受影响）。 */
    fun devSeedClear(): DevSeedClearResult {
        val started = Clock.System.now().toEpochMilliseconds()
        val removed = devSeedClearInternal()
        return DevSeedClearResult(removed = removed, elapsedMs = Clock.System.now().toEpochMilliseconds() - started)
    }

    private fun devSeedClearInternal(): DevSeedCounts {
        val d = data
        val removedTasks = d.tasks.filter { it.uuid.startsWith(DEV_SEED_PREFIX) }
        val counts = DevSeedCounts(
            projects = d.projects.count { it.uuid.startsWith(DEV_SEED_PREFIX) },
            labels = d.labels.count { it.uuid.startsWith(DEV_SEED_PREFIX) },
            tasks = removedTasks.size,
            subtasks = removedTasks.sumOf { it.subtasks.size },
            reminders = removedTasks.sumOf { it.reminders.size },
            comments = removedTasks.sumOf { it.comments.size },
            taskLabels = removedTasks.sumOf { it.labelIds.size },
            taskRelations = d.relations.count { it.uuid.startsWith(DEV_SEED_PREFIX) },
        )
        if (counts.total > 0 || d.templates.any { it.uuid.startsWith(DEV_SEED_PREFIX) } || d.savedFilters.any { it.uuid.startsWith(DEV_SEED_PREFIX) }) {
            mutate { data ->
                data.copy(
                    tasks = data.tasks.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                    projects = data.projects.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                    labels = data.labels.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                    relations = data.relations.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                    templates = data.templates.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                    savedFilters = data.savedFilters.filterNot { it.uuid.startsWith(DEV_SEED_PREFIX) },
                )
            }
        }
        return counts
    }

    companion object {
        /** 进程内最近创建的仓库（Android onStop / 桌面关窗 flush 用）。 */
        var active: OrbitRepository? = null
            private set

        /** 通知轨迹本地上限（超出丢弃最旧）。 */
        const val NOTIFICATION_LOG_LIMIT = 500

        /** 同步冲突留档上限（超出丢弃最旧）。 */
        const val CONFLICT_LIMIT = 500

        /** 搜索每类结果上限（对齐 Flutter `globalSearch` 的默认 limit=20）。 */
        const val SEARCH_LIMIT = 20

        /** 不构造仓库即可判断磁盘是否加密（启动门控用）。 */
        fun isEncrypted(storage: OrbitStorage): Boolean =
            isEncrypted(runCatching { storage.read() }.getOrNull())

        /** 已持有原文时直接判断，避免启动门控重复整库读取。 */
        fun isEncrypted(raw: String?): Boolean = EncryptedPayload.isEncrypted(raw)
    }
}

private const val DEV_SEED_PREFIX = "dev-seed-"

/** 示例数据行数（对齐 Flutter DevSeedCounts）。 */
data class DevSeedCounts(
    val projects: Int = 0,
    val labels: Int = 0,
    val tasks: Int = 0,
    val subtasks: Int = 0,
    val reminders: Int = 0,
    val comments: Int = 0,
    val taskLabels: Int = 0,
    val taskRelations: Int = 0,
) {
    val total: Int
        get() = projects + labels + tasks + subtasks + reminders + comments + taskLabels + taskRelations
}

data class DevSeedResult(
    val created: DevSeedCounts,
    val cleared: DevSeedCounts,
    val elapsedMs: Long,
)

data class DevSeedClearResult(
    val removed: DevSeedCounts,
    val elapsedMs: Long,
)
