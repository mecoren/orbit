package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.net.createHttpClient
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * 应用内「检查更新」只读能力（对齐 Flutter `update_api` 口径）。
 *
 * - 只在用户点「检查更新」时发一次请求，不轮询、不上报设备标识；
 * - 清单是本端自有的 `latest-cmp.json`（由 CMP 发版作业生成并随 Release 上传），
 *   不复用桌面 `latest.json`：桌面清单不保证 Android 资产存在，且两者的
 *   applicationId / APK 资产名不同（`Orbit-CMP_<ver>.apk` 才是本端）。
 * - 下载/安装归 Android 壳层（缓存目录 + FileProvider + 系统安装器），
 *   本文件不落文件、不静默安装。
 */
data class UpdateInfo(
    val version: String,
    val pubDate: String?,
    val notes: String?,
    val downloadUrl: String,
    val apkUrl: String,
    /** 清单 apk 资产名（下载前按命名白名单校验，不信任任意路径）。 */
    val apkName: String,
    /** 清单 APK SHA-256（64 位十六进制；下载完成后必须一致才交给安装器）。 */
    val sha256: String,
)

object UpdateService {

    const val LATEST_JSON_URL =
        "https://github.com/mecoren/orbit/releases/latest/download/latest-cmp.json"
    const val RELEASES_PAGE_URL =
        "https://github.com/mecoren/orbit/releases/latest"

    /** 由清单版本号拼 Android APK 直链（与 CMP 发版资产命名逐字一致）。 */
    fun apkDownloadUrl(version: String, apkName: String? = null): String {
        val normalized = version.trim().trimStart('v', 'V').trim()
        val safeVersion = normalized.replace(Regex("[^0-9A-Za-z._-]"), "_").replace("..", "_")
        val asset = apkName?.takeIf { it.matches(Regex("[0-9A-Za-z._-]+\\.apk")) }
            ?: "Orbit-CMP_$safeVersion.apk"
        return "https://github.com/mecoren/orbit/releases/download/v$safeVersion/$asset"
    }

    /** 解析并校验 `latest-cmp.json`；版本/资产名/哈希任一非法即拒绝更新。 */
    fun parseManifest(raw: String): UpdateInfo {
        val body = Json.parseToJsonElement(raw).jsonObject
        val version = body["version"]?.jsonPrimitive?.contentOrNull
            ?.trim()
            ?.takeIf { it.isNotEmpty() }
            ?: error("清单缺少 version")
        val apk = body["apk"]?.jsonPrimitive?.contentOrNull
            ?.trim()
            ?.takeIf { it.isNotEmpty() }
            ?: error("清单缺少 apk")
        if (!apk.matches(Regex("[0-9A-Za-z._-]+\\.apk"))) error("清单 apk 资产名不合法")
        val sha = body["sha256"]?.jsonPrimitive?.contentOrNull
            ?.trim()
            ?.lowercase()
            ?.takeIf { it.matches(Regex("[0-9a-f]{64}")) }
            ?: error("清单缺少或非法的 sha256")
        return UpdateInfo(
            version = version,
            pubDate = body["pub_date"]?.jsonPrimitive?.contentOrNull,
            notes = body["notes"]?.jsonPrimitive?.contentOrNull,
            downloadUrl = RELEASES_PAGE_URL,
            apkUrl = apkDownloadUrl(version, apk),
            apkName = apk,
            sha256 = sha,
        )
    }

    /** 只比前三段数字；`v` 前缀与 `-beta`/`+42` 后缀忽略。 */
    fun versionParts(version: String): List<Int> {
        val cleaned = version.trim().trimStart('v', 'V')
        val head = cleaned.split('-', '+').first()
        val parts = head.split('.')
        return (0 until 3).map { i -> parts.getOrNull(i)?.toIntOrNull() ?: 0 }
    }

    /** `latest` 严格大于 `current` 才返回 true；相等/更旧一律 false。 */
    fun isNewerVersion(latest: String, current: String): Boolean {
        val l = versionParts(latest)
        val c = versionParts(current)
        for (i in 0 until 3) {
            if (l[i] != c[i]) return l[i] > c[i]
        }
        return false
    }

    suspend fun checkLatest(): UpdateInfo {
        val client = createHttpClient()
        try {
            val response = client.get(LATEST_JSON_URL)
            if (response.status.value !in 200..299) {
                error("HTTP ${response.status.value}")
            }
            return parseManifest(response.bodyAsText())
        } finally {
            client.close()
        }
    }
}
