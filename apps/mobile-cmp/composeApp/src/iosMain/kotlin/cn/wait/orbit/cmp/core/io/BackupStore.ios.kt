package cn.wait.orbit.cmp.core.io

import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.readBytes
import kotlinx.cinterop.usePinned
import platform.Foundation.NSApplicationSupportDirectory
import platform.Foundation.NSData
import platform.Foundation.NSDate
import platform.Foundation.NSFileManager
import platform.Foundation.NSFileModificationDate
import platform.Foundation.NSFileSize
import platform.Foundation.NSNumber
import platform.Foundation.NSString
import platform.Foundation.NSURL
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.NSTemporaryDirectory
import platform.Foundation.NSUserDomainMask
import platform.Foundation.dataWithBytes
import platform.Foundation.stringWithContentsOfFile
import platform.Foundation.timeIntervalSince1970
import platform.Foundation.writeToFile

/**
 * iOS 自动备份目录：Application Support/backups（沙盒内）。
 * JSON 通过 NSData atomically 写盘。
 */
@OptIn(ExperimentalForeignApi::class)
actual object BackupStore {
    private val fm get() = NSFileManager.defaultManager

    private fun ensureDir(): String {
        val urls = fm.URLsForDirectory(NSApplicationSupportDirectory, NSUserDomainMask)
        val base = (urls.firstOrNull() as? NSURL)?.path ?: NSTemporaryDirectory()
        val dir = "$base/backups"
        if (!fm.fileExistsAtPath(dir)) {
            fm.createDirectoryAtPath(dir, withIntermediateDirectories = true, attributes = null, error = null)
        }
        return dir
    }

    actual fun dir(): String = ensureDir()

    actual fun write(name: String, content: String): String =
        writeBytes(name, content.encodeToByteArray())

    actual fun writeBytes(name: String, bytes: ByteArray): String {
        val path = "${ensureDir()}/$name"
        if (bytes.isEmpty()) {
            NSData().writeToFile(path, atomically = true)
        } else {
            bytes.usePinned { pinned ->
                NSData.dataWithBytes(pinned.addressOf(0), bytes.size.toULong())
                    .writeToFile(path, atomically = true)
            }
        }
        return path
    }

    actual fun list(): List<BackupFileInfo> {
        val dir = ensureDir()
        val names = fm.contentsOfDirectoryAtPath(dir, error = null) ?: return emptyList()
        return names.mapNotNull { item ->
            val name = item as? String ?: return@mapNotNull null
            val path = "$dir/$name"
            val attrs = fm.attributesOfItemAtPath(path, error = null) ?: return@mapNotNull null
            val size = (attrs[NSFileSize] as? NSNumber)?.longLongValue ?: 0L
            val modified = (attrs[NSFileModificationDate] as? NSDate)
                ?.timeIntervalSince1970?.times(1000)?.toLong() ?: 0L
            BackupFileInfo(name, path, size, modified)
        }.sortedByDescending { it.modifiedAt }
    }

    actual fun read(path: String): String? =
        NSString.stringWithContentsOfFile(path, encoding = NSUTF8StringEncoding, error = null)

    actual fun readBytes(path: String): ByteArray? {
        val data = NSData.dataWithContentsOfFile(path) ?: return null
        val size = data.length.toInt()
        if (size == 0) return ByteArray(0)
        return data.bytes!!.readBytes(size)
    }

    actual fun delete(path: String): Boolean = fm.removeItemAtPath(path, error = null)
}
