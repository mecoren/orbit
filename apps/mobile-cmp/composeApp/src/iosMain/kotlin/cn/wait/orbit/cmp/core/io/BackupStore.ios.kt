package cn.wait.orbit.cmp.core.io

/** iOS：自动备份目录尚未接入（与文件选择器同边界），恒为空。 */
actual object BackupStore {
    actual fun dir(): String = ""
    actual fun write(name: String, content: String): String = ""
    actual fun list(): List<BackupFileInfo> = emptyList()
    actual fun read(path: String): String? = null
    actual fun delete(path: String): Boolean = false
}
