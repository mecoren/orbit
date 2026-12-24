package cn.wait.orbit.cmp.data

import android.content.Context
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** Application context 由 MainActivity 在 setContent 之前注入。 */
object AndroidAppContext {
    lateinit var context: Context

    /** 当前 Activity（BiometricPrompt 需要 FragmentActivity）；无界面场景为 null。 */
    var activity: androidx.fragment.app.FragmentActivity? = null

    fun isInitialized(): Boolean = this::context.isInitialized
}

/**
 * Android 本机存储：内部存储文件 + 原子写（临时文件 + fsync + rename）。
 *
 * 旧版写 SharedPreferences（`apply` 异步、整串常驻内存、对大体积附件库不友好）；
 * `read` 保留一次迁移读取，成功写文件后清掉旧键。`.bak` 作为主文件损坏的回退。
 */
private class AndroidOrbitStorage : OrbitStorage {
    private val prefs by lazy {
        AndroidAppContext.context.getSharedPreferences("orbit_cmp", Context.MODE_PRIVATE)
    }
    private val dir: File get() = AndroidAppContext.context.filesDir
    private val file: File get() = File(dir, "orbit_cmp_data.json")
    private val backup: File get() = File(dir, "orbit_cmp_data.json.bak")
    private val journal: File get() = File(dir, "orbit_cmp_data.journal")

    override val supportsJournal: Boolean get() = true

    override fun readJournal(): String? =
        runCatching {
            if (journal.isFile) journal.readText() else null
        }.getOrNull()

    override fun appendJournal(line: String) {
        dir.mkdirs()
        FileOutputStream(journal, true).use { out ->
            out.write((line + "\n").encodeToByteArray())
            out.fd.sync()
        }
    }

    override fun writeJournal(text: String) {
        dir.mkdirs()
        val tmp = File(dir, "orbit_cmp_data.journal.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(text.encodeToByteArray())
            out.fd.sync()
        }
        runCatching {
            Files.move(
                tmp.toPath(),
                journal.toPath(),
                StandardCopyOption.ATOMIC_MOVE,
                StandardCopyOption.REPLACE_EXISTING,
            )
        }.onFailure {
            tmp.copyTo(journal, overwrite = true)
            tmp.delete()
        }
    }

    override fun clearJournal() {
        runCatching {
            if (journal.exists()) Files.delete(journal.toPath())
        }
    }

    override fun read(): String? {
        val fromFile = runCatching { if (file.isFile) file.readText() else null }.getOrNull()
        if (fromFile != null) return fromFile
        // 旧版 SharedPreferences 迁移读取（写盘成功后由 write 清理旧键）。
        return runCatching { prefs.getString("data", null) }.getOrNull()
    }

    override fun write(text: String) {
        dir.mkdirs()
        val tmp = File(dir, "orbit_cmp_data.json.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(text.encodeToByteArray())
            out.fd.sync()
        }
        if (file.isFile) {
            runCatching { file.copyTo(backup, overwrite = true) }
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
        prefs.edit().remove("data").apply()
    }

    override fun readBackup(): String? =
        runCatching {
            if (backup.isFile) backup.readText() else null
        }.getOrNull()

    override fun quarantine(text: String): String? =
        runCatching {
            dir.mkdirs()
            val out = File(dir, "orbit_cmp_data.corrupt-${System.currentTimeMillis()}")
            out.writeText(text)
            out.absolutePath
        }.getOrNull()
}

actual fun createOrbitStorage(): OrbitStorage = AndroidOrbitStorage()
