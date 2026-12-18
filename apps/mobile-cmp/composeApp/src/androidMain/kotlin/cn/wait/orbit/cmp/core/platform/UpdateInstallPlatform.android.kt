package cn.wait.orbit.cmp.core.platform

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import cn.wait.orbit.cmp.data.AndroidAppContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

actual object UpdateInstallPlatform {

    private val context get() = AndroidAppContext.context

    actual fun canInstallPackages(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            context.packageManager.canRequestPackageInstalls()
        } else {
            true
        }

    actual fun openInstallPermissionSettings() {
        val intent = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(intent) }
    }

    actual fun openReleasePage(url: String) {
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(intent) }
    }

    actual suspend fun downloadApk(
        url: String,
        version: String,
        expectedSha256: String?,
        onProgress: (received: Long, total: Long) -> Unit,
    ): String = withContext(Dispatchers.IO) {
        require(url.startsWith("https://") || url.startsWith("http://")) { "更新地址不合法" }
        val dir = File(context.cacheDir, "update")
        if (dir.exists()) dir.deleteRecursively()
        if (!dir.mkdirs() && !dir.exists()) error("无法创建更新缓存目录")

        val safe = version.trim()
            .trimStart('v', 'V')
            .replace(Regex("[^0-9A-Za-z._-]"), "_")
            .replace("..", "_")
            .ifBlank { "unknown" }
        val target = File(dir, "Orbit_$safe.apk")
        val part = File(dir, "$target.name.part")

        val connection = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 30_000
            readTimeout = 120_000
            instanceFollowRedirects = true
            setRequestProperty("User-Agent", "orbit-android-updater")
            setRequestProperty("Accept", "*/*")
        }
        try {
            if (connection.responseCode != HttpURLConnection.HTTP_OK) {
                error("HTTP ${connection.responseCode}")
            }
            val total = connection.contentLengthLong
            var received = 0L
            var lastReport = 0L
            val digest = expectedSha256?.takeIf { it.isNotBlank() }?.let { MessageDigest.getInstance("SHA-256") }
            connection.inputStream.use { input ->
                part.outputStream().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        // 取消下载：协程取消后每个分块边界抛 CancellationException，
                        // finally 会关闭连接并删除 .part 半成品。
                        currentCoroutineContext().ensureActive()
                        val read = input.read(buffer)
                        if (read < 0) break
                        output.write(buffer, 0, read)
                        digest?.update(buffer, 0, read)
                        received += read
                        val now = System.currentTimeMillis()
                        if (now - lastReport >= 200) {
                            lastReport = now
                            onProgress(received, total)
                        }
                    }
                }
            }
            if (total > 0 && received < total) error("下载不完整（$received/$total 字节）")
            if (digest != null) {
                val actual = digest.digest().joinToString("") { "%02x".format(it) }
                if (!actual.equals(expectedSha256, ignoreCase = true)) {
                    error("更新包 SHA-256 校验失败")
                }
            }
            val header = ByteArray(4)
            val headerRead = part.inputStream().use { it.read(header) }
            if (headerRead != 4 ||
                header[0] != 0x50.toByte() || header[1] != 0x4B.toByte() ||
                header[2] != 0x03.toByte() || header[3] != 0x04.toByte()
            ) {
                error("下载内容不是有效 APK")
            }
            if (target.exists()) target.delete()
            if (!part.renameTo(target)) error("更新包落盘失败")
            onProgress(received, total)
            target.absolutePath
        } finally {
            connection.disconnect()
            if (part.exists()) part.delete()
        }
    }

    actual fun installApk(path: String): Boolean = runCatching {
        val file = File(path)
        check(file.isFile) { "安装包不存在" }
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        true
    }.getOrDefault(false)
}
