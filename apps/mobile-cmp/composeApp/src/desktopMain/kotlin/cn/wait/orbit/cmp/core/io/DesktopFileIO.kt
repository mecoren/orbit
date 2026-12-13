package cn.wait.orbit.cmp.core.io

import java.io.File
import javax.swing.JFileChooser
import javax.swing.filechooser.FileNameExtensionFilter

object DesktopFileIO : PlatformFileIO {
    override fun exportBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit) {
        val chooser = JFileChooser().apply {
            selectedFile = File(fileName)
            dialogTitle = "导出"
        }
        val result = chooser.showSaveDialog(null)
        if (result != JFileChooser.APPROVE_OPTION) {
            onDone(false)
            return
        }
        val ok = runCatching { chooser.selectedFile.writeBytes(bytes) }.isSuccess
        onDone(ok)
    }

    override fun importBytes(mimeTypes: Array<String>, onResult: (ByteArray?, String?) -> Unit) {
        val chooser = JFileChooser().apply {
            dialogTitle = "导入"
            fileFilter = FileNameExtensionFilter("Orbit 数据（json/csv/ics/附件）", "json", "csv", "ics", "txt", "png", "jpg", "jpeg", "pdf")
        }
        val result = chooser.showOpenDialog(null)
        if (result != JFileChooser.APPROVE_OPTION) {
            onResult(null, null)
            return
        }
        val file = chooser.selectedFile
        val bytes = runCatching { file.readBytes() }.getOrNull()
        onResult(bytes, file.name)
    }
}

actual fun createPlatformFileIO(): PlatformFileIO = DesktopFileIO
