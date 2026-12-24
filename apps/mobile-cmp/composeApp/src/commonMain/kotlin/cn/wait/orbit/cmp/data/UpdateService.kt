package cn.wait.orbit.cmp.data

import cn.wait.orbit.cmp.core.net.createHttpClient
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** 应用内更新通道：稳定版读正式 Release 清单，预览版读 `cmp-beta` 滚动预发布清单。 */
enum class UpdateChannel(
    val label: String,
) {
    STABLE("稳定版"),
    BETA("预览版"),
    ;

    companion object {
        fun fromName(name: String?): UpdateChannel = entries.firstOrNull { it.name == name } ?: STABLE
    }
}

/**
 * 应用内「检查更新」只读能力（对齐 Flutter `update_api` 口径）。
 *
 * - 只在用户点「检查更新」时发一次请求，不轮询、不上报设备标识；
 * - 稳定通道清单是本端自有的 `latest-cmp.json`（由 CMP 发版作业生成并随 Release 上传），
 *   不复用桌面 `latest.json`：桌面清单不保证 Android 资产存在，且两者的
 *   applicationId / APK 资产名不同（`Orbit-CMP_<ver>.apk` 才是本端）；
 * - 预览通道清单是 `latest-cmp-beta.json`（第四条轮：main 推送构建的滚动 prerelease
 *   `cmp-beta` 资产），版本形如 `X.Y.(Z+1)-beta.<run>`、`tag` 字段指向 `cmp-beta`；
 * - 清单可选 `version_code` 与 `tag`（缺省兼容旧稳定清单：tag 回落 `v<version>`）；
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
    /** 清单可选 versionCode（同版本名时用于判断新旧；旧稳定清单缺省为 null）。 */
    val versionCode: Int? = null,
    /** 清单可选 Release tag（预览通道为 `cmp-beta`；稳定清单缺省）。 */
    val tag: String? = null,
)

object UpdateService {
    const val LATEST_JSON_URL =
        "https://github.com/mecoren/orbit/releases/latest/download/latest-cmp.json"
    const val BETA_MANIFEST_URL =
        "https://github.com/mecoren/orbit/releases/download/cmp-beta/latest-cmp-beta.json"
    const val BETA_RELEASE_TAG = "cmp-beta"
    const val RELEASES_PAGE_URL =
        "https://github.com/mecoren/orbit/releases/latest"

    /** 按通道解析更新清单地址。 */
    fun manifestUrl(channel: UpdateChannel): String =
        when (channel) {
            UpdateChannel.STABLE -> LATEST_JSON_URL
            UpdateChannel.BETA -> BETA_MANIFEST_URL
        }

    /** 发布页地址：带 tag 时直达该 Release，缺省为最新正式 Release。 */
    fun releasePageUrl(tag: String? = null): String {
        val safeTag = tag?.trim()?.takeIf { it.isNotEmpty() && it.matches(Regex("[0-9A-Za-z._-]+")) }
        return if (safeTag == null) RELEASES_PAGE_URL else "https://github.com/mecoren/orbit/releases/tag/$safeTag"
    }

    /** 由清单版本号/资产名拼 Android APK 直链（与 CMP 发版资产命名逐字一致）。 */
    fun apkDownloadUrl(
        version: String,
        apkName: String? = null,
        tag: String? = null,
    ): String {
        val normalized = version.trim().trimStart('v', 'V').trim()
        val safeVersion = normalized.replace(Regex("[^0-9A-Za-z._-]"), "_").replace("..", "_")
        val asset =
            apkName?.takeIf { it.matches(Regex("[0-9A-Za-z._-]+\\.apk")) }
                ?: "Orbit-CMP_$safeVersion.apk"
        val safeTag =
            tag?.trim()?.takeIf { it.isNotEmpty() && it.matches(Regex("[0-9A-Za-z._-]+")) }
                ?: "v$safeVersion"
        return "https://github.com/mecoren/orbit/releases/download/$safeTag/$asset"
    }

    /** 解析并校验 `latest-cmp.json` / `latest-cmp-beta.json`；版本/资产名/哈希任一非法即拒绝更新。 */
    fun parseManifest(raw: String): UpdateInfo {
        val body = Json.parseToJsonElement(raw).jsonObject
        val version =
            body["version"]
                ?.jsonPrimitive
                ?.contentOrNull
                ?.trim()
                ?.takeIf { it.isNotEmpty() }
                ?: error("清单缺少 version")
        val apk =
            body["apk"]
                ?.jsonPrimitive
                ?.contentOrNull
                ?.trim()
                ?.takeIf { it.isNotEmpty() }
                ?: error("清单缺少 apk")
        if (!apk.matches(Regex("[0-9A-Za-z._-]+\\.apk"))) error("清单 apk 资产名不合法")
        val sha =
            body["sha256"]
                ?.jsonPrimitive
                ?.contentOrNull
                ?.trim()
                ?.lowercase()
                ?.takeIf { it.matches(Regex("[0-9a-f]{64}")) }
                ?: error("清单缺少或非法的 sha256")
        val versionCodeRaw = body["version_code"]?.jsonPrimitive?.contentOrNull?.trim()
        val versionCode =
            if (versionCodeRaw.isNullOrEmpty()) {
                null
            } else {
                versionCodeRaw.toIntOrNull()?.takeIf { it > 0 } ?: error("清单 version_code 非法")
            }
        val tagRaw = body["tag"]?.jsonPrimitive?.contentOrNull?.trim()
        val tag =
            if (tagRaw.isNullOrEmpty()) {
                null
            } else {
                if (!tagRaw.matches(Regex("[0-9A-Za-z._-]+"))) error("清单 tag 非法")
                tagRaw
            }
        return UpdateInfo(
            version = version,
            pubDate = body["pub_date"]?.jsonPrimitive?.contentOrNull,
            notes = body["notes"]?.jsonPrimitive?.contentOrNull,
            downloadUrl = releasePageUrl(tag),
            apkUrl = apkDownloadUrl(version, apk, tag),
            apkName = apk,
            sha256 = sha,
            versionCode = versionCode,
            tag = tag,
        )
    }

    private data class Semver(
        val core: List<Int>,
        val pre: String,
    )

    private fun parseSemver(version: String): Semver {
        val cleaned = version.trim().trimStart('v', 'V')
        val withoutBuild = cleaned.substringBefore('+')
        val core = withoutBuild.substringBefore('-')
        val pre = if ('-' in withoutBuild) withoutBuild.substringAfter('-') else ""
        val parts = core.split('.').map { it.toIntOrNull() ?: 0 }
        return Semver(
            core = (0 until 3).map { index -> parts.getOrElse(index) { 0 } },
            pre = pre,
        )
    }

    private fun comparePrerelease(
        a: String,
        b: String,
    ): Int {
        if (a == b) return 0
        if (a.isEmpty()) return 1 // 同核心版本：正式版高于预发布版
        if (b.isEmpty()) return -1
        val asParts = a.split('.')
        val bsParts = b.split('.')
        for (index in 0 until maxOf(asParts.size, bsParts.size)) {
            val left = asParts.getOrNull(index) ?: return -1
            val right = bsParts.getOrNull(index) ?: return 1
            if (left == right) continue
            val leftNum = left.toIntOrNull()
            val rightNum = right.toIntOrNull()
            if (leftNum != null && rightNum != null) {
                if (leftNum != rightNum) return if (leftNum > rightNum) 1 else -1
            } else if (leftNum != null) {
                return -1 // 数字标识符 < 字母数字标识符（SemVer 2.0）
            } else if (rightNum != null) {
                return 1
            } else {
                return if (left < right) -1 else 1
            }
        }
        return 0
    }

    /** SemVer 2.0 比较：主次修订数值比较，预发布标识按数字/字典序，缺省预发布高于预发布。 */
    fun compareVersions(
        left: String,
        right: String,
    ): Int {
        val l = parseSemver(left)
        val r = parseSemver(right)
        for (index in 0 until 3) {
            if (l.core[index] != r.core[index]) return if (l.core[index] > r.core[index]) 1 else -1
        }
        return comparePrerelease(l.pre, r.pre)
    }

    /** 只比前三段数字；`v` 前缀与 `-beta`/`+42` 后缀忽略（兼容旧调用）。 */
    fun versionParts(version: String): List<Int> = parseSemver(version).core

    /** `latest` 严格大于 `current` 才返回 true；相等/更旧一律 false（含预发布 SemVer 规则）。 */
    fun isNewerVersion(
        latest: String,
        current: String,
    ): Boolean = compareVersions(latest, current) > 0

    /**
     * 带 versionCode 的新旧判定：版本名按 SemVer 比较；版本名相同且双方 versionCode 都有时
     * 再比 versionCode（预览通道同版本重打/滚动构建用）。
     */
    fun isNewerVersion(
        latest: String,
        current: String,
        latestCode: Int?,
        currentCode: Int?,
    ): Boolean {
        val cmp = compareVersions(latest, current)
        if (cmp != 0) return cmp > 0
        if (latestCode != null && currentCode != null && latestCode > 0 && currentCode > 0) {
            return latestCode > currentCode
        }
        return false
    }

    suspend fun checkLatest(channel: UpdateChannel = UpdateChannel.STABLE): UpdateInfo {
        val client = createHttpClient()
        try {
            val response = client.get(manifestUrl(channel))
            if (response.status.value !in 200..299) {
                error("HTTP ${response.status.value}")
            }
            return parseManifest(response.bodyAsText())
        } finally {
            client.close()
        }
    }
}
