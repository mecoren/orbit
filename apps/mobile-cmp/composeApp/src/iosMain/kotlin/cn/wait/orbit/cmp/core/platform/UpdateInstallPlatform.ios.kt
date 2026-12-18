package cn.wait.orbit.cmp.core.platform

import platform.Foundation.NSURL
import platform.UIKit.UIApplication

actual object UpdateInstallPlatform {
    actual fun canInstallPackages(): Boolean = false
    actual fun openInstallPermissionSettings() = Unit
    actual fun openReleasePage(url: String) {
        val nsUrl = NSURL(string = url)
        UIApplication.sharedApplication.openURL(nsUrl)
    }
    actual suspend fun downloadApk(
        url: String,
        version: String,
        expectedSha256: String?,
        onProgress: (received: Long, total: Long) -> Unit,
    ): String = error("应用内更新仅支持 Android")
    actual fun installApk(path: String): Boolean = false
}
