package cn.wait.orbit.cmp.core.io

/**
 * 文件导入/导出端口：Android 走 SAF（CreateDocument/OpenDocument），
 * 桌面走 JFileChooser；回调式，避免把平台 Activity 生命周期泄漏到页面。
 */
interface PlatformFileIO {
    fun exportBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit)
    fun importBytes(mimeTypes: Array<String>, onResult: (bytes: ByteArray?, fileName: String?) -> Unit)

    /**
     * 用系统关联应用打开附件（非图片附件的「打开」端口）：Android 走
     * FileProvider + ACTION_VIEW，桌面走 Desktop.open；无能力平台回落为另存。
     */
    fun openBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit = {}) {
        exportBytes(fileName, bytes, mimeType, onDone)
    }

    /**
     * 拍照取图；平台无相机端口时回落为文件选择（桌面/iOS）。
     * 回调语义与 [importBytes] 一致：null = 取消。
     */
    fun captureImage(onResult: (bytes: ByteArray?, fileName: String?) -> Unit) {
        importBytes(arrayOf("image/*"), onResult)
    }

    fun exportText(fileName: String, content: String, mimeType: String = "text/plain", onDone: (Boolean) -> Unit = {}) {
        exportBytes(fileName, content.encodeToByteArray(), mimeType, onDone)
    }

    fun importText(onResult: (String?) -> Unit) {
        importBytes(arrayOf("application/json", "text/plain", "text/csv", "text/calendar")) { bytes, _ ->
            onResult(bytes?.decodeToString())
        }
    }
}

expect fun createPlatformFileIO(): PlatformFileIO

fun mimeTypeOf(fileName: String): String = when (fileName.substringAfterLast('.', "").lowercase()) {
    "json" -> "application/json"
    "csv" -> "text/csv"
    "ics" -> "text/calendar"
    "png" -> "image/png"
    "jpg", "jpeg" -> "image/jpeg"
    "pdf" -> "application/pdf"
    "txt", "md" -> "text/plain"
    else -> "application/octet-stream"
}
