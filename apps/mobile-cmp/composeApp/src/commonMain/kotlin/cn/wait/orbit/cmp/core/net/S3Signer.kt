package cn.wait.orbit.cmp.core.net

import dev.whyoleg.cryptography.CryptographyProvider
import dev.whyoleg.cryptography.algorithms.HMAC
import dev.whyoleg.cryptography.algorithms.SHA256
import io.ktor.http.Url
import kotlin.time.Clock
import kotlin.time.Instant
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import cn.wait.orbit.cmp.core.time.number

/** 一次签名后的对象存储请求（URL + 必需的 x-amz-* / Authorization 头）。 */
internal data class SignedS3Request(
    val url: String,
    val headers: Map<String, String>,
    val service: String,
)

/**
 * AWS SigV4 签名（S3 + 阿里云 OSS 兼容）。
 *
 * OSS 的 credential scope service 必须是 `oss`（对齐 core 的 endpoint 推断：
 * `*.aliyuncs.com → oss`，其余 `s3`）；AWS/OSS 用 virtual-hosted 风格，
 * 自建 MinIO 用 path-style。仅支持单对象 GET/PUT（S3 单 PUT 上限 5GB，
 * 无需 multipart）。
 */
internal object S3Signer {

    private const val ALGORITHM = "AWS4-HMAC-SHA256"
    private val provider get() = CryptographyProvider.Default

    fun sha256Hex(bytes: ByteArray): String =
        provider.get(SHA256).hasher().hashBlocking(bytes).toHexLower()

    fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray =
        provider.get(HMAC)
            .keyDecoder(SHA256)
            .decodeFromByteArrayBlocking(HMAC.Key.Format.RAW, key)
            .signatureGenerator()
            .generateSignatureBlocking(data)

    /** 便于测试的纯签名入口：headers 必须含 host 与小写 x-amz-* 头。 */
    fun authorization(
        method: String,
        canonicalUri: String,
        canonicalQuery: String,
        headers: Map<String, String>,
        payloadHash: String,
        amzDate: String,
        dateStamp: String,
        region: String,
        service: String,
        accessKey: String,
        secretKey: String,
    ): String {
        val sorted = headers.toSortedMap()
        val canonicalHeaders = sorted.entries.joinToString("") { "${it.key}:${it.value}\n" }
        val signedHeaders = sorted.keys.joinToString(";")
        val canonicalRequest = listOf(
            method,
            canonicalUri,
            canonicalQuery,
            canonicalHeaders,
            signedHeaders,
            payloadHash,
        ).joinToString("\n")
        val scope = "$dateStamp/$region/$service/aws4_request"
        val stringToSign = listOf(
            ALGORITHM,
            amzDate,
            scope,
            sha256Hex(canonicalRequest.encodeToByteArray()),
        ).joinToString("\n")
        val kDate = hmacSha256(("AWS4$secretKey").encodeToByteArray(), dateStamp.encodeToByteArray())
        val kRegion = hmacSha256(kDate, region.encodeToByteArray())
        val kService = hmacSha256(kRegion, service.encodeToByteArray())
        val kSigning = hmacSha256(kService, "aws4_request".encodeToByteArray())
        val signature = hmacSha256(kSigning, stringToSign.encodeToByteArray()).toHexLower()
        return "$ALGORITHM Credential=$accessKey/$scope, SignedHeaders=$signedHeaders, Signature=$signature"
    }

    /** 构建对象请求：endpoint/bucket/region 由调用方校验非空。 */
    fun build(
        method: String,
        endpoint: String,
        bucket: String,
        region: String,
        accessKey: String,
        secretKey: String,
        sessionToken: String?,
        key: String,
        payload: ByteArray,
        query: Map<String, String> = emptyMap(),
        now: Instant = Clock.System.now(),
    ): SignedS3Request {
        val endpointUrl = Url(normalizeEndpoint(endpoint))
        val scheme = endpointUrl.protocol.name.lowercase()
        val host = endpointUrl.host
        val port = endpointUrl.port
        val defaultPort = if (scheme == "http") 80 else 443
        val hostHeader = if (port == defaultPort) host else "$host:$port"
        val virtualHosted = host.endsWith(".amazonaws.com") || host.endsWith(".aliyuncs.com")
        val service = if (host.endsWith(".aliyuncs.com")) "oss" else "s3"
        val requestHost = if (virtualHosted) "$bucket.$host" else host
        val requestHostHeader = if (port == defaultPort) requestHost else "$requestHost:$port"

        val endpointPath = endpointUrl.encodedPath.trimEnd('/')
        val objectKey = key.trimStart('/')
        val encodedKey = uriEncode(objectKey, encodeSlash = false)
        val objectPath = if (virtualHosted) {
            "/$encodedKey"
        } else {
            "/${uriEncode(bucket, encodeSlash = true)}/$encodedKey"
        }
        val canonicalUri = endpointPath + objectPath
        val canonicalQuery = query.entries
            .map { uriEncode(it.key, encodeSlash = true) to uriEncode(it.value, encodeSlash = true) }
            .sortedWith(compareBy({ it.first }, { it.second }))
            .joinToString("&") { "${it.first}=${it.second}" }
        val url = "$scheme://$requestHostHeader$canonicalUri" +
            if (canonicalQuery.isEmpty()) "" else "?$canonicalQuery"

        val payloadHash = sha256Hex(payload)
        val (amzDate, dateStamp) = amzDates(now)
        val headers = linkedMapOf(
            "host" to requestHostHeader,
            "x-amz-content-sha256" to payloadHash,
            "x-amz-date" to amzDate,
        )
        if (!sessionToken.isNullOrBlank()) headers["x-amz-security-token"] = sessionToken.trim()
        val auth = authorization(
            method = method,
            canonicalUri = canonicalUri,
            canonicalQuery = canonicalQuery,
            headers = headers,
            payloadHash = payloadHash,
            amzDate = amzDate,
            dateStamp = dateStamp,
            region = region,
            service = service,
            accessKey = accessKey,
            secretKey = secretKey,
        )
        return SignedS3Request(
            url = url,
            headers = headers.filterKeys { it != "host" } + mapOf("Authorization" to auth),
            service = service,
        )
    }

    private fun normalizeEndpoint(raw: String): String {
        val cleaned = raw
            .trim()
            .trimStart('\uFEFF')
            .filterNot { it.code == 0x200B || it.code == 0x200C || it.code == 0x200D }
            .trimEnd('/')
        if (cleaned.isEmpty()) error("Endpoint 不能为空")
        return if (cleaned.startsWith("http://", true) || cleaned.startsWith("https://", true)) {
            cleaned
        } else {
            "https://$cleaned"
        }
    }

    private fun amzDates(now: Instant): Pair<String, String> {
        val dt = now.toLocalDateTime(TimeZone.UTC)
        fun pad(v: Int) = v.toString().padStart(2, '0')
        val date = "${dt.year}${pad(dt.month.number)}${pad(dt.day)}"
        return "${date}T${pad(dt.hour)}${pad(dt.minute)}${pad(dt.second)}Z" to date
    }

    private const val HEX = "0123456789abcdef"

    private fun ByteArray.toHexLower(): String {
        val sb = StringBuilder(size * 2)
        for (b in this) {
            val v = b.toInt() and 0xFF
            sb.append(HEX[v ushr 4]).append(HEX[v and 0x0F])
        }
        return sb.toString()
    }

    /** AWS RFC3986：仅保留 A-Z a-z 0-9 - _ . ~（路径中 / 可保留）。 */
    private fun uriEncode(value: String, encodeSlash: Boolean): String {
        val sb = StringBuilder()
        for (byte in value.encodeToByteArray()) {
            val v = byte.toInt() and 0xFF
            val ch = v.toChar()
            val keep = (v < 128 && (ch in 'A'..'Z' || ch in 'a'..'z' || ch in '0'..'9')) ||
                ch == '-' || ch == '_' || ch == '.' || ch == '~' ||
                (!encodeSlash && ch == '/')
            if (keep) {
                sb.append(ch)
            } else {
                sb.append('%').append(HEX[v ushr 4].uppercaseChar()).append(HEX[v and 0x0F].uppercaseChar())
            }
        }
        return sb.toString()
    }
}
