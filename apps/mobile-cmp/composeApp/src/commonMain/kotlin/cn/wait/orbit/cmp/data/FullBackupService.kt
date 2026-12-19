package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.BuildInfo
import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.crypto.unb64
import cn.wait.orbit.cmp.core.io.BackupStore
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import kotlin.time.Clock
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.random.Random

/**
 * 全量加密备份（`.orfullsync`，对齐 Flutter full_sync_backup 语义）。
 *
 * 与「导出 JSON」的区别：备份体先用同步密码做 PBKDF2(210k)+AES-256-GCM，
 * 只有同一同步密码能读；容器头只留创建时间（明文），任务内容不落明文。
 *
 * 本端容器为 JSON 信封 `{magic, createdAt, cipher}`（Flutter 侧是 Rust 二进制
 * 容器，两者不保证字节级互通，见 PARITY 差距表的架构边界）。
 */
@Serializable
data class FullBackupEnvelope(
    val magic: String = MAGIC,
    val createdAt: Long = 0L,
    val cipher: String = "",
    /** 导出设备的稳定标识（仅元数据；旧备份无此字段时回退备份内 settings.deviceId）。 */
    val deviceId: String = "",
    /** 备份结构版本（当前 1），与 CURRENT_SCHEMA_VERSION 不同则恢复页追加第三段确认。 */
    val schemaVersion: Int = CURRENT_SCHEMA_VERSION,
    val appVersion: String = "",
) {
    companion object {
        const val MAGIC = "ORFULLSYNC2"
        const val EXTENSION = ".orfullsync"
        const val CURRENT_SCHEMA_VERSION = 1
    }
}

/** 预览抽样任务（标题 + 所属项目 + 完成态，对齐 Flutter BackupPreviewTask）。 */
data class BackupSampleTask(
    val title: String,
    val project: String? = null,
    val done: Boolean = false,
)

/** 恢复预览（解密后抽样，不写库）。 */
data class FullBackupPreview(
    val createdAt: Long,
    val sourceDevice: String = "",
    val appVersion: String = "",
    val schemaVersion: Int = FullBackupEnvelope.CURRENT_SCHEMA_VERSION,
    val currentSchemaVersion: Int = FullBackupEnvelope.CURRENT_SCHEMA_VERSION,
    val tasks: Int,
    val alive: Int = tasks,
    val done: Int = 0,
    val deleted: Int = 0,
    val projects: Int,
    val labels: Int,
    val templates: Int,
    val savedFilters: Int,
    val attachments: Int,
    val sampleTitles: List<String>,
    val sampleTasks: List<BackupSampleTask> = sampleTitles.map { BackupSampleTask(it) },
) {
    val schemaMismatch: Boolean get() = schemaVersion != currentSchemaVersion
}

/** 云端备份条目（WebDAV 列表 / S3 单槽）。 */
data class CloudBackupEntry(
    val name: String,
    val url: String,
    val sizeBytes: Long = 0L,
)

class FullBackupService(private val repo: OrbitRepository) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = false
    }

    private fun key(): ByteArray = repo.requireSyncKey()

    /** 导出为 `.orfullsync` 文本（密文信封；调用方负责落盘/选目录）。 */
    fun exportPayload(): String {
        val deviceId = ensureDeviceId()
        val envelope = FullBackupEnvelope(
            createdAt = Clock.System.now().toEpochMilliseconds(),
            cipher = OrbitCrypto.encrypt(key(), repo.exportJson().encodeToByteArray()).b64(),
            deviceId = deviceId,
            schemaVersion = FullBackupEnvelope.CURRENT_SCHEMA_VERSION,
            appVersion = BuildInfo.VERSION,
        )
        return json.encodeToString(FullBackupEnvelope.serializer(), envelope)
    }

    /** 本机设备标识：首次需要时生成并落设置，之后跨备份/重启稳定。 */
    fun ensureDeviceId(): String {
        val existing = repo.settings.deviceId
        if (existing.isNotBlank()) return existing
        val hex = "0123456789abcdef"
        val generated = "cmp-" + buildString { repeat(16) { append(hex[Random.nextInt(16)]) } }
        repo.updateSettings { it.copy(deviceId = generated) }
        return generated
    }

    /** 解析并解密备份；口令错误/损坏/非本格式统一给可读错误。 */
    fun peek(payload: String): FullBackupPreview {
        val data = decrypt(payload)
        val envelope = runCatching {
            json.decodeFromString(FullBackupEnvelope.serializer(), payload)
        }.getOrNull() ?: FullBackupEnvelope()
        val projectsById = data.projects.associate { it.id to it.title }
        val sample = data.tasks.take(5).map {
            BackupSampleTask(it.title, it.projectId?.let(projectsById::get), it.done)
        }
        return FullBackupPreview(
            createdAt = envelope.createdAt,
            sourceDevice = envelope.deviceId.ifBlank { data.settings.deviceId },
            appVersion = envelope.appVersion,
            schemaVersion = envelope.schemaVersion,
            currentSchemaVersion = FullBackupEnvelope.CURRENT_SCHEMA_VERSION,
            tasks = data.tasks.size,
            alive = data.tasks.count { !it.inTrash && !it.done },
            done = data.tasks.count { !it.inTrash && it.done },
            deleted = data.tasks.count { it.inTrash },
            projects = data.projects.count { it.deletedAt == null },
            labels = data.labels.count { it.deletedAt == null },
            templates = data.templates.count { it.deletedAt == null },
            savedFilters = data.savedFilters.count { it.deletedAt == null },
            attachments = data.tasks.sumOf { task -> task.attachments.size },
            sampleTitles = sample.map { it.title },
            sampleTasks = sample,
        )
    }

    /** 全量覆盖恢复；返回导入任务数（事务性由内存快照一次性替换保证）。 */
    fun restore(payload: String): Int {
        val plain = decryptPlain(payload)
        return repo.importJson(plain)
    }

    private fun decrypt(payload: String): OrbitData =
        runCatching { json.decodeFromString(OrbitData.serializer(), decryptPlain(payload)) }
            .getOrElse { error("备份内容无法解析：$it") }

    private fun decryptPlain(payload: String): String {
        val envelope = runCatching {
            json.decodeFromString(FullBackupEnvelope.serializer(), payload)
        }.getOrElse { error("不是有效的 .orfullsync 备份") }
        if (envelope.magic != FullBackupEnvelope.MAGIC) error("不是有效的 .orfullsync 备份")
        val plain = runCatching { OrbitCrypto.decrypt(key(), envelope.cipher.unb64()) }
            .getOrElse { error("同步密码错误或备份文件损坏") }
        return plain.decodeToString()
    }

    // ── 本机备份文件 ─────────────────────────────────────

    /** 本机 backups 目录里的 `.orfullsync`（最新在前；本机目录仅本应用可见，不混云端其它端文件）。 */
    fun listLocal(): List<cn.wait.orbit.cmp.core.io.BackupFileInfo> =
        BackupStore.list().filter { it.name.endsWith(FullBackupEnvelope.EXTENSION) }

    /** 写入本机 backups 目录；返回文件路径。 */
    fun saveLocal(payload: String): String {
        val name = "orbit-cmp-${Clock.System.now().toEpochMilliseconds()}${
            FullBackupEnvelope.EXTENSION
        }"
        return BackupStore.write(name, payload)
    }

    fun deleteLocal(path: String): Boolean = BackupStore.delete(path)

    fun readLocal(path: String): String? = BackupStore.read(path)

    // ── 云端备份副本 ─────────────────────────────────────

    /** 备份到云端：WebDAV 时间戳命名 + `latest` 槽；S3 单槽 `latest`。 */
    suspend fun uploadCloud(config: SyncConfig, payload: String): String {
        if (config.isS3) {
            S3SyncClient(config.copy(remotePath = latestKey(config))).upload(payload.encodeToByteArray())
            return "已备份到云端（S3 单槽 latest）"
        }
        val client = cn.wait.orbit.cmp.core.net.createHttpClient()
        try {
            val base = config.serverUrl.trimEnd('/')
            val dir = backupDir(config)
            client.mkcol("$base/$dir")
            val stamp = Clock.System.now().toEpochMilliseconds()
            val name = "orbit-cmp-$stamp${FullBackupEnvelope.EXTENSION}"
            client.putBytes("$base/$dir/$name", payload.encodeToByteArray(), auth(config))
            // 单槽 latest：兜底给列表不可用的服务端。
            client.putBytes("$base/$dir/latest${FullBackupEnvelope.EXTENSION}", payload.encodeToByteArray(), auth(config))
            return "已备份到云端：$dir/$name"
        } finally {
            client.close()
        }
    }

    /** 云端可用备份：WebDAV 按文件名倒序；S3 ListObjectsV2 按 key 倒序。 */
    suspend fun listCloud(config: SyncConfig): List<CloudBackupEntry> {
        if (config.isS3) {
            val prefix = backupDir(config).trimEnd('/') + "/"
            val page = S3SyncClient(config).listObjects(prefix)
            // Flutter 备份命名为 backup<date>-*.orfullsync，CMP 为 orbit-*/latest；只列自家格式，
            // 避免把 Flutter 二进制容器列进 CMP 恢复列表（恢复必失败）。
            val all = page.entries.filter {
                isCmpBackupName(it.key.substringAfterLast('/'))
            }
            val historical = all
                .filterNot { it.key.substringAfterLast('/') == "latest${FullBackupEnvelope.EXTENSION}" }
                .sortedByDescending { it.key }
            return (historical.ifEmpty { all }).map {
                CloudBackupEntry(
                    name = it.key.substringAfterLast('/'),
                    // S3 分支的 url 存对象 key；downloadCloud 用它构造 remotePath。
                    url = it.key,
                    sizeBytes = it.sizeBytes,
                )
            }
        }
        val client = cn.wait.orbit.cmp.core.net.createHttpClient()
        try {
            val base = config.serverUrl.trimEnd('/')
            val dir = backupDir(config)
            val body = client.propfind("$base/$dir", auth(config)) ?: return emptyList()
            val hrefs = Regex("<[^>]*href[^>]*>([^<]+)</[^>]*href>", RegexOption.IGNORE_CASE)
                .findAll(body)
                .map { it.groupValues[1] }
                .toList()
            return hrefs
                .filter { isCmpBackupName(it.substringAfterLast('/')) }
                .distinct()
                .sortedDescending()
                .map { href ->
                    val name = href.substringAfterLast('/')
                    CloudBackupEntry(name = name, url = if (href.startsWith("http")) href else "$base/$dir/$name")
                }
        } finally {
            client.close()
        }
    }

    /** 仅 CMP 自有备份名（`orbit-*` 历史/新前缀与 `latest` 槽）；排除 Flutter `backup*.orfullsync`。 */
    private fun isCmpBackupName(name: String): Boolean =
        name.endsWith(FullBackupEnvelope.EXTENSION) &&
            (name == "latest${FullBackupEnvelope.EXTENSION}" || name.startsWith("orbit-"))

    /** 从云端恢复：取最新一份（或指定条目），先预览后由调用方确认。 */
    suspend fun downloadCloud(config: SyncConfig, entry: CloudBackupEntry? = null): String {
        if (config.isS3) {
            val key = entry?.url?.takeIf { it.isNotBlank() } ?: latestKey(config)
            val bytes = S3SyncClient(config.copy(remotePath = key)).download()
                ?: error("云端还没有备份")
            return bytes.decodeToString()
        }
        val target = entry ?: listCloud(config).firstOrNull() ?: error("云端还没有备份")
        val client = cn.wait.orbit.cmp.core.net.createHttpClient()
        try {
            val response = client.getBytes(target.url, auth(config))
            return response ?: error("备份不存在或已被删除")
        } finally {
            client.close()
        }
    }

    private fun backupDir(config: SyncConfig): String {
        val syncPath = config.remotePath.trim('/')
        val dir = syncPath.substringBeforeLast('/', "")
        return if (dir.isBlank()) "orbit" else "$dir/backups"
    }

    private fun latestKey(config: SyncConfig): String =
        "${backupDir(config)}/latest${FullBackupEnvelope.EXTENSION}"

    private fun auth(config: SyncConfig): String? =
        if (config.username.isBlank() && config.password.isBlank()) {
            null
        } else {
            "Basic " + "${config.username}:${config.password}".encodeToByteArray().b64()
        }
}

/** 云端备份要用到的最小 WebDAV 动作（MKCOL / PUT / PROPFIND / GET）。 */
private suspend fun io.ktor.client.HttpClient.mkcol(url: String) {
    runCatching {
        request(url) {
            method = HttpMethod("MKCOL")
        }
    }
}

private suspend fun io.ktor.client.HttpClient.putBytes(url: String, bytes: ByteArray, auth: String?) {
    val response = request(url) {
        method = HttpMethod.Put
        if (auth != null) header(HttpHeaders.Authorization, auth)
        setBody(bytes)
    }
    if (response.status.value !in 200..299 && response.status.value != 204) {
        error("上传失败：HTTP ${response.status.value}")
    }
}

private suspend fun io.ktor.client.HttpClient.propfind(url: String, auth: String?): String? {
    val response = request(url) {
        method = HttpMethod("PROPFIND")
        if (auth != null) header(HttpHeaders.Authorization, auth)
        header("Depth", "1")
    }
    if (response.status.value !in 200..299) return null
    return response.bodyAsText()
}

private suspend fun io.ktor.client.HttpClient.getBytes(url: String, auth: String?): String? {
    val response = request(url) {
        method = HttpMethod.Get
        if (auth != null) header(HttpHeaders.Authorization, auth)
    }
    if (response.status.value !in 200..299) return null
    return response.bodyAsText()
}
