package cn.wait.orbit.cmp.core.platform

actual object UpdateInstallPlatform {
    actual fun canInstallPackages(): Boolean = false
    actual fun openInstallPermissionSettings() = Unit
    actual fun openReleasePage(url: String) {
        runCatching { java.awt.Desktop.getDesktop().browse(java.net.URI(url)) }
    }
    actual suspend fun downloadApk(
        url: String,
        version: String,
        expectedSha256: String?,
        onProgress: (received: Long, total: Long) -> Unit,
    ): String = error("应用内更新仅支持 Android")
    actual fun installApk(path: String): Boolean = false
}
