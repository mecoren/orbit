package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.crypto.OrbitCrypto
import cn.wait.orbit.cmp.core.crypto.b64
import cn.wait.orbit.cmp.core.time.epochDayOfMillis
import cn.wait.orbit.cmp.data.model.OrbitData
import cn.wait.orbit.cmp.data.model.SyncConfig
import cn.wait.orbit.cmp.data.model.SyncHistoryEntry
import io.ktor.client.HttpClient
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsBytes
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.contentType
import kotlin.time.Clock
import kotlinx.serialization.json.Json

/**
 * WebDAV 云同步（端到端加密）。
 *
 * 协议：单个文件 `orbit/orbit-sync.enc`，内容为
 * AES-256-GCM(PBKDF2(同步口令, 固定域盐, 210k), 全量 JSON)。
 * 同步 = 先按 uuid 合并远端（较新 updatedAt 胜出），再整体上传；
 * 删除墓碑随 JSON 一起同步。S3/OSS 与冲突记录未在本端实现（见 PARITY）。
 */
class CloudSyncService(private val repo: OrbitRepository) {

    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    /** 同步会话口令：未解锁时抛 SyncLockedException；派生密钥复用仓库解锁缓存（仅首次 PBKDF2）。 */
    private fun sessionKey(): ByteArray = repo.requireSyncKey()

    private fun record(
        mode: String,
        config: SyncConfig,
        ok: Boolean,
        message: String,
        bytes: Long = 0L,
        conflicts: Int = 0,
    ) {
        repo.recordSyncHistory(
            SyncHistoryEntry(
                at = Clock.System.now().toEpochMilliseconds(),
                mode = mode,
                protocol = config.protocol,
                ok = ok,
                message = message.take(160),
                bytes = bytes,
                conflicts = conflicts,
            ),
        )
    }

    private fun remoteUrl(config: SyncConfig): String =
        config.serverUrl.trimEnd('/') + "/" + config.remotePath.trimStart('/')

    private fun authHeader(config: SyncConfig): String =
        "Basic " + "${config.username}:${config.password}".encodeToByteArray().b64()

    private suspend fun HttpClient.requestWithAuth(config: SyncConfig, method: HttpMethod, url: String) =
        request(url) {
            this.method = method
            header(HttpHeaders.Authorization, authHeader(config))
        }

    /** 只读探针：401/403 认证失败；404 表示可达但远端还没有数据。 */
    suspend fun testConnection(config: SyncConfig): String {
        if (config.isS3) return S3SyncClient(config).testConnection()
        val client = cn.wait.orbit.cmp.core.net.createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val response = client.requestWithAuth(config, HttpMethod.Get, remoteUrl(config))
            return when (response.status.value) {
                200, 207 -> "连接成功 · 远端已有同步数据"
                404 -> "连接成功 · 远端尚无同步数据"
                401, 403 -> error("认证失败（用户名或密码错误）")
                else -> error("连接失败：HTTP ${response.status.value}")
            }
        } finally {
            client.close()
        }
    }

    /**
     * 修改同步密码并重传云端（对齐 Flutter/core v2 改密语义）：
     * 旧口令校验 → 更新本地密钥方案 → 已配置云同步时立即用新密钥全量覆盖上传；
     * 上传失败回滚本地密码与校验器，避免云端旧密文与新密钥分叉。
     */
    suspend fun changePasswordAndRekey(
        oldPassword: String,
        newPassword: String,
        onStage: (String) -> Unit = {},
    ): String {
        val oldMeta = repo.settings.syncCrypto
        if (!repo.changeSyncPassword(oldPassword, newPassword)) error("当前同步密码错误")
        val config = repo.settings.syncConfig
        if (config.serverUrl.isBlank()) return "同步密码已修改（尚未配置云同步，仅本机生效）"
        return try {
            onStage("用新密钥重传云端")
            pushOnly(config, onStage)
            "同步密码已修改，云端数据已用新密钥重传"
        } catch (e: Throwable) {
            repo.restoreSyncCrypto(oldMeta, oldPassword)
            error("云端重传失败，已恢复原同步密码：${e.message ?: "未知错误"}")
        }
    }

    /** 双向同步；[onStage] 只上报阶段文案（UI 进度条/取消入口共用，不落库）。 */
    suspend fun sync(config: SyncConfig, onStage: (String) -> Unit = {}): String {
        if (config.isS3) return syncS3(config, onStage)
        val key = sessionKey()
        val client = cn.wait.orbit.cmp.core.net.createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            onStage("连接云端")
            ensureCollections(client, config)
            onStage("下载云端数据")
            val remote = download(client, config, key)
            var conflicts = 0
            val merged = if (remote != null) {
                val remoteData = json.decodeFromString(OrbitData.serializer(), remote)
                onStage("合并数据")
                conflicts = repo.mergeFromRemote(remoteData, baselineDay(config))
                "已合并远端数据"
            } else {
                "远端无数据，已创建"
            }
            onStage("上传本机数据")
            val sent = upload(client, config, key)
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "$merged · 上传 ${repo.data.tasks.size} 项任务"
            record("sync", config, true, message, sent.toLong(), conflicts)
            return message
        } catch (e: Throwable) {
            repo.updateSettings { it.copy(syncConfig = config.copy(lastError = e.message ?: "同步失败")) }
            record("sync", config, false, e.message ?: "同步失败")
            throw e
        } finally {
            client.close()
        }
    }

    suspend fun pushOnly(config: SyncConfig, onStage: (String) -> Unit = {}): String {
        if (config.isS3) return pushS3(config, onStage)
        val key = sessionKey()
        val client = cn.wait.orbit.cmp.core.net.createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            onStage("连接云端")
            ensureCollections(client, config)
            onStage("上传本机数据")
            val sent = upload(client, config, key)
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "已上传 ${repo.data.tasks.size} 项任务"
            record("push", config, true, message, sent.toLong())
            return message
        } catch (e: Throwable) {
            record("push", config, false, e.message ?: "上传失败")
            throw e
        } finally {
            client.close()
        }
    }

    suspend fun pullOnly(config: SyncConfig, onStage: (String) -> Unit = {}): String {
        if (config.isS3) return pullS3(config, onStage)
        val key = sessionKey()
        val client = cn.wait.orbit.cmp.core.net.createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            onStage("下载云端数据")
            val remote = download(client, config, key) ?: run {
                record("pull", config, true, "远端没有同步数据")
                return "远端没有同步数据"
            }
            onStage("合并数据")
            val conflicts = repo.mergeFromRemote(
                json.decodeFromString(OrbitData.serializer(), remote),
                baselineDay(config),
            )
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "已拉取并合并远端数据"
            record("pull", config, true, message, remote.encodeToByteArray().size.toLong(), conflicts)
            return message
        } catch (e: Throwable) {
            record("pull", config, false, e.message ?: "拉取失败")
            throw e
        } finally {
            client.close()
        }
    }

    private suspend fun ensureCollections(client: HttpClient, config: SyncConfig) {
        // 逐级 MKCOL；已存在（405/301/409）或不支持 MKCOL 都不拦，PUT 时再报真实错误。
        val segments = config.remotePath.trim('/').split('/').dropLast(1)
        var base = config.serverUrl.trimEnd('/')
        segments.forEach { segment ->
            base += "/$segment"
            client.requestWithAuth(config, MKCOL, base)
        }
    }

    private suspend fun download(client: HttpClient, config: SyncConfig, key: ByteArray): String? {
        val response = client.requestWithAuth(config, HttpMethod.Get, remoteUrl(config))
        return when (response.status.value) {
            200 -> {
                val bytes = response.bodyAsBytes()
                kotlin.runCatching { OrbitCrypto.decrypt(key, bytes).decodeToString() }
                    .getOrElse { error("同步口令错误或远端文件损坏") }
            }
            404 -> null
            401, 403 -> error("认证失败（用户名或密码错误）")
            else -> error("下载失败：HTTP ${response.status.value}")
        }
    }

    /** 上传加密快照；返回密文字节数（写同步历史）。 */
    private suspend fun upload(client: HttpClient, config: SyncConfig, key: ByteArray): Int {
        val plain = repo.exportSyncJson().encodeToByteArray()
        val cipher = OrbitCrypto.encrypt(key, plain)
        val response = client.request(remoteUrl(config)) {
            method = HttpMethod.Put
            header(HttpHeaders.Authorization, authHeader(config))
            contentType(ContentType.Application.OctetStream)
            setBody(cipher)
        }
        if (response.status.value !in 200..299 && response.status.value != 204) {
            error("上传失败：HTTP ${response.status.value}")
        }
        return cipher.size
    }

    private suspend fun syncS3(config: SyncConfig, onStage: (String) -> Unit): String {
        val key = sessionKey()
        val client = S3SyncClient(config)
        try {
            onStage("下载云端数据")
            val remote = client.download()
            var conflicts = 0
            val merged = if (remote != null) {
                onStage("合并数据")
                conflicts = repo.mergeFromRemote(
                    json.decodeFromString(OrbitData.serializer(), decryptRemote(key, remote)),
                    baselineDay(config),
                )
                "已合并远端数据"
            } else {
                "远端无数据，已创建"
            }
            onStage("上传本机数据")
            val cipher = OrbitCrypto.encrypt(key, repo.exportSyncJson().encodeToByteArray())
            client.upload(cipher)
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "$merged · 上传 ${repo.data.tasks.size} 项任务"
            record("sync", config, true, message, cipher.size.toLong(), conflicts)
            return message
        } catch (e: Throwable) {
            repo.updateSettings { it.copy(syncConfig = config.copy(lastError = e.message ?: "同步失败")) }
            record("sync", config, false, e.message ?: "同步失败")
            throw e
        }
    }

    private suspend fun pushS3(config: SyncConfig, onStage: (String) -> Unit): String {
        val key = sessionKey()
        return try {
            onStage("上传本机数据")
            val cipher = OrbitCrypto.encrypt(key, repo.exportSyncJson().encodeToByteArray())
            S3SyncClient(config).upload(cipher)
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "已上传 ${repo.data.tasks.size} 项任务"
            record("push", config, true, message, cipher.size.toLong())
            message
        } catch (e: Throwable) {
            record("push", config, false, e.message ?: "上传失败")
            throw e
        }
    }

    private suspend fun pullS3(config: SyncConfig, onStage: (String) -> Unit): String {
        val key = sessionKey()
        return try {
            onStage("下载云端数据")
            val remote = S3SyncClient(config).download()
            if (remote == null) {
                record("pull", config, true, "远端没有同步数据")
                return "远端没有同步数据"
            }
            onStage("合并数据")
            val conflicts = repo.mergeFromRemote(
                json.decodeFromString(OrbitData.serializer(), decryptRemote(key, remote)),
                baselineDay(config),
            )
            val now = Clock.System.now().toEpochMilliseconds()
            repo.updateSettings { it.copy(syncConfig = config.copy(lastSyncAt = now, lastError = null)) }
            val message = "已拉取并合并远端数据"
            record("pull", config, true, message, remote.size.toLong(), conflicts)
            message
        } catch (e: Throwable) {
            record("pull", config, false, e.message ?: "拉取失败")
            throw e
        }
    }

    private fun decryptRemote(key: ByteArray, bytes: ByteArray): String =
        runCatching { OrbitCrypto.decrypt(key, bytes).decodeToString() }
            .getOrElse { error("同步口令错误或远端文件损坏") }

    companion object {
        private val MKCOL = HttpMethod("MKCOL")

        /** 上次同步时刻 → 本地日序号；0 = 从未同步（不判真并发）。 */
        private fun baselineDay(config: SyncConfig): Int? =
            config.lastSyncAt.takeIf { it > 0 }?.let { epochDayOfMillis(it) }
    }
}
