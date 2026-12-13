package cn.wait.orbit.cmp.core.io

/** iOS 文档选择器尚未接入（需 UIDocumentPickerViewController 桥接）。 */
object IosFileIO : PlatformFileIO {
    override fun exportBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit) {
        onDone(false)
    }

    override fun importBytes(mimeTypes: Array<String>, onResult: (ByteArray?, String?) -> Unit) {
        onResult(null, null)
    }
}

actual fun createPlatformFileIO(): PlatformFileIO = IosFileIO
