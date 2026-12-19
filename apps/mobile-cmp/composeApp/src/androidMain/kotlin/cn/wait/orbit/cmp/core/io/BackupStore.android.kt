package cn.wait.orbit.cmp.core.io

import cn.wait.orbit.cmp.data.AndroidAppContext
import java.io.File

/** Android：应用私有 filesDir/backups（随应用卸载清理）。 */
actual object BackupStore {
    private fun directory(): File =
        File(AndroidAppContext.context.filesDir, "backups").apply { mkdirs() }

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
