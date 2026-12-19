package cn.wait.orbit.cmp.core.io

/** 自动备份文件元信息（列表按修改时间倒序）。 */
data class BackupFileInfo(
    val name: String,
    val path: String,
    val sizeBytes: Long,
    val modifiedAt: Long,
)

/**
 * 自动备份本地目录端口。
 *
 * Android：filesDir/backups；桌面：~/.orbit/backups；iOS 暂未接入（空实现）。
 * 只存放自动备份文件（`orbit-auto-*.orbitbak`），手动导出仍走系统文件选择器。
 */
expect object BackupStore {
    fun dir(): String
    fun write(name: String, content: String): String
    fun writeBytes(name: String, bytes: ByteArray): String
    fun list(): List<BackupFileInfo>
    fun read(path: String): String?
    fun readBytes(path: String): ByteArray?
    fun delete(path: String): Boolean
}
