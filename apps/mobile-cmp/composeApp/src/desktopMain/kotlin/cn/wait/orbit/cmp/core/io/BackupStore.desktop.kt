package cn.wait.orbit.cmp.core.io

import java.io.File

/** 桌面：~/.orbit/backups（与数据目录并列，便于用户自查）。 */
actual object BackupStore {
    private fun directory(): File =
        File(System.getProperty("user.home"), ".orbit/backups").apply { mkdirs() }

    actual fun dir(): String = directory().absolutePath

    actual fun write(name: String, content: String): String {
        val file = File(directory(), name)
        file.writeText(content)
        return file.absolutePath
    }

    actual fun list(): List<BackupFileInfo> =
        directory().listFiles()
            ?.filter { it.isFile }
            ?.map { BackupFileInfo(it.name, it.absolutePath, it.length(), it.lastModified()) }
            ?.sortedByDescending { it.modifiedAt }
            .orEmpty()

    actual fun read(path: String): String? = runCatching { File(path).readText() }.getOrNull()

    actual fun delete(path: String): Boolean = runCatching { File(path).delete() }.getOrDefault(false)
}
