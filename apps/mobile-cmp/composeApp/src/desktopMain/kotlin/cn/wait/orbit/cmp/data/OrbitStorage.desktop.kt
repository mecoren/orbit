package cn.wait.orbit.cmp.data

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * 桌面/测试环境：用户目录下 `~/.orbit-mobile-cmp/data.json`。
 *
 * 写入走「临时文件 + fsync + ATOMIC_MOVE」并把上一份留作 `.bak`；
 * `write` 失败向上抛，由仓库记录 `lastPersistError`（不再静默吞错）。
 */
private class DesktopOrbitStorage : OrbitStorage {
    private val dir = File(System.getProperty("user.home"), ".orbit-mobile-cmp")
    private val file = File(dir, "data.json")
    private val backup = File(dir, "data.json.bak")

    override fun read(): String? = runCatching {
        if (file.isFile) file.readText() else null
    }.getOrNull()

    override fun write(text: String) {
        dir.mkdirs()
        val tmp = File(dir, "data.json.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(text.encodeToByteArray())
            out.fd.sync()
        }
        if (file.isFile) {
            runCatching { Files.copy(file.toPath(), backup.toPath(), StandardCopyOption.REPLACE_EXISTING) }
        }
        runCatching {
            Files.move(
                tmp.toPath(),
                file.toPath(),
                StandardCopyOption.ATOMIC_MOVE,
                StandardCopyOption.REPLACE_EXISTING,
            )
        }.onFailure {
            tmp.copyTo(file, overwrite = true)
            tmp.delete()
        }
    }

    override fun readBackup(): String? = runCatching {
        if (backup.isFile) backup.readText() else null
    }.getOrNull()

    override fun quarantine(text: String): String? = runCatching {
        dir.mkdirs()
        val out = File(dir, "data.json.corrupt-${System.currentTimeMillis()}")
        out.writeText(text)
        out.absolutePath
    }.getOrNull()
}

actual fun createOrbitStorage(): OrbitStorage = DesktopOrbitStorage()
