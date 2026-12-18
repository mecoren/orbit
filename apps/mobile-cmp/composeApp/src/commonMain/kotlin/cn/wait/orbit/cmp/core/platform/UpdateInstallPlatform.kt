package cn.wait.orbit.cmp.core.platform

/**
 * 应用内更新安装通道（平台能力边界）。
 *
 * Android：缓存目录下载 APK → FileProvider content:// → 系统安装器；
 * 桌面/iOS：不提供应用内安装（返回 false / 抛可读错误），由发布页兜底。
 */
expect object UpdateInstallPlatform {
    /** Android 8.0+ 是否已允许本应用安装未知应用；其它平台 false。 */
    fun canInstallPackages(): Boolean

    /** 跳转本应用的「安装未知应用」授权页。 */
    fun openInstallPermissionSettings()

    /** 打开发布页（检查失败/需要手动安装时的兜底出口）。 */
    fun openReleasePage(url: String)

    /**
     * 下载 APK 到应用缓存并返回路径。
     *
     * [onProgress] 可能从 IO 线程回调；UI 如需更新状态请自行切主线程。
     */
    suspend fun downloadApk(
        url: String,
        version: String,
        expectedSha256: String?,
        onProgress: (received: Long, total: Long) -> Unit,
    ): String

    /** 把已下载 APK 交给系统安装器；返回是否成功拉起。 */
    fun installApk(path: String): Boolean
}
