package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.net.S3Signer
import cn.wait.orbit.cmp.core.net.createHttpClient
import cn.wait.orbit.cmp.data.model.SyncConfig
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.contentType

/**
 * S3 兼容对象存储客户端（AWS S3 / 阿里云 OSS / MinIO）。
 *
 * 单对象 GET/PUT，SigV4 签名；OSS 的 service 由 endpoint 推断为 `oss`。
 * 同步语义与 WebDAV 一致：整份加密 JSON 覆盖写。
 * ListObjectsV2 只用于云端备份历史列表（prefix 过滤），不做分页游标持久化。
 */
data class S3ObjectEntry(
    val key: String,
    val sizeBytes: Long,
    val lastModified: String?,
)

data class S3ObjectPage(
    val entries: List<S3ObjectEntry>,
    val nextToken: String?,
)

class S3SyncClient(private val config: SyncConfig) {

    private fun validate() {
        if (config.serverUrl.isBlank()) error("Endpoint 不能为空")
        if (config.bucket.isBlank()) error("存储桶不能为空")
        if (config.region.isBlank()) error("Region 不能为空")
        if (config.accessKey.isBlank() || config.secretKey.isBlank()) error("Access Key / Secret Key 不能为空")
    }

    private fun sign(
        method: String,
        payload: ByteArray,
        key: String = config.remotePath,
        query: Map<String, String> = emptyMap(),
    ) = S3Signer.build(
        method = method,
        endpoint = config.serverUrl,
        bucket = config.bucket.trim(),
        region = config.region.trim(),
        accessKey = config.accessKey.trim(),
        secretKey = config.secretKey.trim(),
        sessionToken = config.sessionToken,
        key = key,
        payload = payload,
        query = query,
    )

    /** 只读探针：200 已有数据；404 可达但远端为空；401/403 认证失败。 */
    suspend fun testConnection(): String {
        validate()
        val client = createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val signed = sign(HttpMethod.Get.value, ByteArray(0))
            val response = client.request(signed.url) {
                method = HttpMethod.Get
                signed.headers.forEach { (name, value) -> header(name, value) }
            }
            return when (response.status.value) {
                200 -> "连接成功 · 远端已有同步数据"
                404 -> "连接成功 · 远端尚无同步数据"
                401, 403 -> error("认证失败（Access Key / Secret Key 或权限错误）")
                else -> error("连接失败：HTTP ${response.status.value}")
            }
        } finally {
            client.close()
        }
    }

    /**
     * ListObjectsV2：按 prefix 列对象（云端备份历史）。
     *
     * 只支持单页 100 条；返回 nextToken 供调用方继续拉取。S3 兼容实现
     * （AWS/OSS/MinIO）都返回 XML，字段只取 Key/Size/LastModified。
     */
    suspend fun listObjects(prefix: String, continuationToken: String? = null): S3ObjectPage {
        validate()
        val client = createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val query = linkedMapOf(
                "list-type" to "2",
                "prefix" to prefix,
                "max-keys" to "100",
            )
            if (!continuationToken.isNullOrBlank()) {
                query["continuation-token"] = continuationToken
            }
            val signed = sign(HttpMethod.Get.value, ByteArray(0), key = "", query = query)
            val response = client.request(signed.url) {
                method = HttpMethod.Get
                signed.headers.forEach { (name, value) -> header(name, value) }
            }
            return when (response.status.value) {
                200 -> parseListObjects(response.bodyAsText())
                401, 403 -> error("认证失败（Access Key / Secret Key 或权限错误）")
                else -> error("列出云端备份失败：HTTP ${response.status.value}")
            }
        } finally {
            client.close()
        }
    }

    private fun parseListObjects(xml: String): S3ObjectPage {
        val entries = Regex("<Contents>([\\s\\S]*?)</Contents>")
            .findAll(xml)
            .mapNotNull { block ->
                val body = block.groupValues[1]
                val key = Regex("<Key>([\\s\\S]*?)</Key>")
                    .find(body)?.groupValues?.get(1)?.xmlUnescape()
                    ?: return@mapNotNull null
                val size = Regex("<Size>(\\d+)</Size>")
                    .find(body)?.groupValues?.get(1)?.toLongOrNull() ?: 0L
                val lastModified = Regex("<LastModified>([^<]+)</LastModified>")
                    .find(body)?.groupValues?.get(1)
                S3ObjectEntry(key = key, sizeBytes = size, lastModified = lastModified)
            }
            .toList()
        val truncated = Regex("<IsTruncated>true</IsTruncated>", RegexOption.IGNORE_CASE)
            .containsMatchIn(xml)
        val nextToken = if (truncated) {
            Regex("<NextContinuationToken>([^<]+)</NextContinuationToken>")
                .find(xml)?.groupValues?.get(1)?.xmlUnescape()
        } else {
            null
        }
        return S3ObjectPage(entries = entries, nextToken = nextToken)
    }

    private fun String.xmlUnescape(): String = replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")

    suspend fun download(): ByteArray? {
        validate()
        val client = createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val signed = sign(HttpMethod.Get.value, ByteArray(0))
            val response = client.request(signed.url) {
                method = HttpMethod.Get
                signed.headers.forEach { (name, value) -> header(name, value) }
            }
            return when (response.status.value) {
                200 -> response.bodyAsBytes()
                404 -> null
                401, 403 -> error("认证失败（Access Key / Secret Key 或权限错误）")
                else -> error("下载失败：HTTP ${response.status.value}")
            }
        } finally {
            client.close()
        }
    }

    suspend fun upload(bytes: ByteArray) {
        validate()
        val client = createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val signed = sign(HttpMethod.Put.value, bytes)
            val response = client.request(signed.url) {
                method = HttpMethod.Put
                signed.headers.forEach { (name, value) -> header(name, value) }
                contentType(ContentType.Application.OctetStream)
                setBody(bytes)
            }
            if (response.status.value !in 200..299) {
                val detail = runCatching { response.bodyAsText().take(200) }.getOrNull()
                error("上传失败：HTTP ${response.status.value}${detail?.let { " · $it" }.orEmpty()}")
            }
        } finally {
            client.close()
        }
    }

    /** 删除同步对象（改密前远端为空、重传失败回滚时清理残留）；404 视为已删除。 */
    suspend fun delete() {
        validate()
        val client = createHttpClient(config.timeoutMillis, config.skipTlsVerify)
        try {
            val signed = sign(HttpMethod.Delete.value, ByteArray(0))
            val response = client.request(signed.url) {
                method = HttpMethod.Delete
                signed.headers.forEach { (name, value) -> header(name, value) }
            }
            if (response.status.value !in 200..299 && response.status.value != 404) {
                val detail = runCatching { response.bodyAsText().take(200) }.getOrNull()
                error("清理云端残留失败：HTTP ${response.status.value}${detail?.let { " · $it" }.orEmpty()}")
            }
        } finally {
            client.close()
        }
    }
}
