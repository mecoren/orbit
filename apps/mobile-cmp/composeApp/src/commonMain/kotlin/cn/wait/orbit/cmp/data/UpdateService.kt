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
)

object UpdateService {

    const val LATEST_JSON_URL =
        "https://github.com/mecoren/orbit/releases/latest/download/latest-cmp.json"
    const val RELEASES_PAGE_URL =
        "https://github.com/mecoren/orbit/releases/latest"

    /** 由清单版本号拼 Android APK 直链（与 CMP 发版资产命名逐字一致）。 */
    fun apkDownloadUrl(version: String): String {
        val normalized = version.trim().trimStart('v', 'V').trim()
        return "https://github.com/mecoren/orbit/releases/download/v$normalized/Orbit-CMP_$normalized.apk"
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
            val body = Json.parseToJsonElement(response.bodyAsText()).jsonObject
            val version = body["version"]?.jsonPrimitive?.contentOrNull
                ?.trim()
                ?.takeIf { it.isNotEmpty() }
                ?: error("清单缺少 version")
            return UpdateInfo(
                version = version,
                pubDate = body["pub_date"]?.jsonPrimitive?.contentOrNull,
                notes = body["notes"]?.jsonPrimitive?.contentOrNull,
                downloadUrl = RELEASES_PAGE_URL,
                apkUrl = apkDownloadUrl(version),
            )
        } finally {
            client.close()
        }
    }
}
