package cn.wait.orbit.cmp.core.platform

import java.io.File
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions

/**
 * 桌面 JVM 预览壳的同步密码持久缓存：`~/.orbit-mobile-cmp/sync-session`（仅本用户读写）。
 *
 * 正式桌面端（GPUI / Rune / NSH / Tauri）走系统钥匙串（Windows Credential Manager /
 * macOS Keychain / Linux Secret Service）；本壳没有平台钥匙串依赖，退化为用户目录下的
 * 受限文件（POSIX 0600 / Windows 仅当前用户可读写），保证冷启动能自动恢复会话。
 */
private class DesktopSyncPasswordVault : SyncPasswordVault {
    private val dir = File(System.getProperty("user.home"), ".orbit-mobile-cmp")
    private val file = File(dir, "sync-session")

    override fun save(password: String): Boolean =
        runCatching {
            dir.mkdirs()
            val tmp = File(dir, "sync-session.tmp")
            tmp.writeText(password)
            restrict(tmp)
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
            restrict(file)
            true
        }.getOrDefault(false)

    override fun read(): String? =
        runCatching {
            if (file.isFile) file.readText().takeIf { it.isNotEmpty() } else null
        }.getOrNull()

    override fun clear() {
        runCatching { Files.deleteIfExists(file.toPath()) }
    }

    private fun restrict(target: File) {
        runCatching {
            val path = target.toPath()
            if ("posix" in path.fileSystem.supportedFileAttributeViews()) {
                Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("rw-------"))
            } else {
                target.setReadable(false, false)
                target.setWritable(false, false)
                target.setExecutable(false, false)
                target.setReadable(true, true)
                target.setWritable(true, true)
            }
        }
    }
}

actual fun createSyncPasswordVault(): SyncPasswordVault = DesktopSyncPasswordVault()
