package cn.wait.orbit.cmp.core.io

import java.io.File

/** 桌面：~/.orbit/backups（与数据目录并列，便于用户自查）。 */
actual object BackupStore {
    private fun directory(): File {
        // 测试/自定义数据目录：优先 -Dorbit.backupDir / ORBIT_BACKUP_DIR，缺省 ~/.orbit/backups。
        val override = System.getProperty("orbit.backupDir")?.takeIf { it.isNotBlank() }
            ?: System.getenv("ORBIT_BACKUP_DIR")?.takeIf { it.isNotBlank() }
        return (if (override != null) File(override) else File(System.getProperty("user.home"), ".orbit/backups"))
            .apply { mkdirs() }
    }

    actual fun dir(): String = directory().absolutePath

    actual fun write(name: String, content: String): String {
        val file = File(directory(), name)
        file.writeText(content)
        return file.absolutePath
    }

    actual fun writeBytes(name: String, bytes: ByteArray): String {
        val file = File(directory(), name)
        file.writeBytes(bytes)
        return file.absolutePath
    }

    actual fun list(): List<BackupFileInfo> =
        directory().listFiles()
            ?.filter { it.isFile }
            ?.map { BackupFileInfo(it.name, it.absolutePath, it.length(), it.lastModified()) }
            ?.sortedByDescending { it.modifiedAt }
            .orEmpty()

    actual fun read(path: String): String? = runCatching { File(path).readText() }.getOrNull()

    actual fun readBytes(path: String): ByteArray? = runCatching { File(path).readBytes() }.getOrNull()

    actual fun delete(path: String): Boolean = runCatching { File(path).delete() }.getOrDefault(false)
}
