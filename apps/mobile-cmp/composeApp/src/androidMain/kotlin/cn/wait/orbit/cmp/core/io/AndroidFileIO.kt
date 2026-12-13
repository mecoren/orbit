package cn.wait.orbit.cmp.core.io

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResultLauncher
import cn.wait.orbit.cmp.data.AndroidAppContext

/**
 * Android SAF 承载：launcher 由 OrbitActivity 注册后 attach 进来；
 * 导出先缓存字节，用户选完目标文件再写入。
 */
object AndroidFileIO : PlatformFileIO {
    private var exportLauncher: ActivityResultLauncher<String>? = null
    private var importLauncher: ActivityResultLauncher<Array<String>>? = null
    private var pendingExport: ByteArray? = null
    private var pendingExportCallback: ((Boolean) -> Unit)? = null
    private var pendingImportCallback: ((ByteArray?, String?) -> Unit)? = null

    fun attach(
        export: ActivityResultLauncher<String>,
        import: ActivityResultLauncher<Array<String>>,
    ) {
        exportLauncher = export
        importLauncher = import
    }

    override fun exportBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit) {
        pendingExport = bytes
        pendingExportCallback = onDone
        val launcher = exportLauncher
        if (launcher == null) {
            onDone(false)
        } else {
            launcher.launch(fileName)
        }
    }

    override fun importBytes(mimeTypes: Array<String>, onResult: (bytes: ByteArray?, fileName: String?) -> Unit) {
        pendingImportCallback = onResult
        val launcher = importLauncher
        if (launcher == null) onResult(null, null) else launcher.launch(mimeTypes)
    }

    fun onExportResult(uri: Uri?) {
        val callback = pendingExportCallback
        val data = pendingExport
        pendingExport = null
        pendingExportCallback = null
        if (uri == null || data == null) {
            callback?.invoke(false)
            return
        }
        val ok = runCatching {
            AndroidAppContext.context.contentResolver.openOutputStream(uri)?.use { it.write(data) }
        }.isSuccess
        callback?.invoke(ok)
    }

    fun onImportResult(uri: Uri?) {
        val callback = pendingImportCallback
        pendingImportCallback = null
        if (uri == null) {
            callback?.invoke(null, null)
            return
        }
        val resolver = AndroidAppContext.context.contentResolver
        val name = runCatching {
            resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) cursor.getString(0) else null
            }
        }.getOrNull()
        val bytes = runCatching { resolver.openInputStream(uri)?.use { it.readBytes() } }.getOrNull()
        callback?.invoke(bytes, name)
    }
}

actual fun createPlatformFileIO(): PlatformFileIO = AndroidFileIO
