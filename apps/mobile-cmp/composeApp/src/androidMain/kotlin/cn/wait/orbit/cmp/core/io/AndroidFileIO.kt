package cn.wait.orbit.cmp.core.io

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResultLauncher
import androidx.core.content.FileProvider
import cn.wait.orbit.cmp.data.AndroidAppContext
import java.io.File

/**
 * Android SAF 承载：launcher 由 OrbitActivity 注册后 attach 进来；
 * 导出先缓存字节，用户选完目标文件再写入。拍照走 FileProvider + 系统相机，
 * 结果落 cacheDir/camera 后读回字节并清理临时文件。
 */
object AndroidFileIO : PlatformFileIO {
    private var exportLauncher: ActivityResultLauncher<String>? = null
    private var importLauncher: ActivityResultLauncher<Array<String>>? = null
    private var cameraLauncher: ActivityResultLauncher<Uri>? = null
    private var pendingExport: ByteArray? = null
    private var pendingExportCallback: ((Boolean) -> Unit)? = null
    private var pendingImportCallback: ((ByteArray?, String?) -> Unit)? = null
    private var pendingCameraFile: File? = null
    private var pendingCameraCallback: ((ByteArray?, String?) -> Unit)? = null

    fun attach(
        export: ActivityResultLauncher<String>,
        import: ActivityResultLauncher<Array<String>>,
        camera: ActivityResultLauncher<Uri>? = null,
    ) {
        exportLauncher = export
        importLauncher = import
        cameraLauncher = camera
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

    override fun captureImage(onResult: (bytes: ByteArray?, fileName: String?) -> Unit) {
        val launcher = cameraLauncher ?: run {
            importBytes(arrayOf("image/*"), onResult)
            return
        }
        runCatching {
            val dir = File(AndroidAppContext.context.cacheDir, "camera").apply { mkdirs() }
            val file = File(dir, "orbit-${System.currentTimeMillis()}.jpg")
            val uri = FileProvider.getUriForFile(
                AndroidAppContext.context,
                "${AndroidAppContext.context.packageName}.fileprovider",
                file,
            )
            pendingCameraFile = file
            pendingCameraCallback = onResult
            launcher.launch(uri)
        }.onFailure { onResult(null, null) }
    }

    override fun openBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit) {
        val ok = runCatching {
            val dir = File(AndroidAppContext.context.cacheDir, "open").apply { mkdirs() }
            val safeName = fileName.replace(Regex("[/\\\\:*?\"<>|]"), "_").ifBlank { "attachment" }
            val file = File(dir, safeName).apply { writeBytes(bytes) }
            val uri = FileProvider.getUriForFile(
                AndroidAppContext.context,
                "${AndroidAppContext.context.packageName}.fileprovider",
                file,
            )
            val intent = android.content.Intent(android.content.Intent.ACTION_VIEW).apply {
                setDataAndType(uri, mimeType)
                addFlags(
                    android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or
                        android.content.Intent.FLAG_ACTIVITY_NEW_TASK,
                )
            }
            AndroidAppContext.context.startActivity(intent)
        }.isSuccess
        onDone(ok)
    }

    fun onCameraResult(success: Boolean) {
        val file = pendingCameraFile
        val callback = pendingCameraCallback
        pendingCameraFile = null
        pendingCameraCallback = null
        if (!success || file == null) {
            file?.delete()
            callback?.invoke(null, null)
            return
        }
        val bytes = runCatching { file.readBytes() }.getOrNull()
        callback?.invoke(bytes, if (bytes == null) null else "拍照-${System.currentTimeMillis()}.jpg")
        file.delete()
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
