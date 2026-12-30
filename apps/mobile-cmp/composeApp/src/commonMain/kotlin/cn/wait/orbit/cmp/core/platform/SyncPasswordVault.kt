package cn.wait.orbit.cmp.core.platform

/**
 * 同步密码的本机持久会话缓存（对齐桌面系统钥匙串 / PiggyCount 的 secure storage 口径）。
 *
 * 冷启动时用它静默恢复同步会话，避免进程被回收后每次都要重新输入：
 * - Android：Android Keystore AES-GCM 加密后存 SharedPreferences；
 * - iOS：Keychain（ThisDeviceOnly，不随 iCloud 同步）；
 * - 桌面 JVM 壳：用户目录下仅本用户可读的会话文件（正式桌面端走系统钥匙串）。
 *
 * 约定：读失败（Keystore 密钥失效、条目损坏、换机恢复等）必须清掉损坏条目并返回 null，
 * 不得抛异常阻塞启动；明文密码只在内存与受保护存储间流转，不进入业务快照/导出 JSON。
 */
interface SyncPasswordVault {
    /** 保存同步密码；失败返回 false（不影响当前会话）。 */
    fun save(password: String): Boolean

    /** 读取缓存的同步密码；无缓存或失效返回 null。 */
    fun read(): String?

    /** 清除本机缓存（忘记缓存 / 数据重置 / 密码失效自愈）。 */
    fun clear()
}

expect fun createSyncPasswordVault(): SyncPasswordVault
