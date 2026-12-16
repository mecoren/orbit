@file:OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)

package cn.wait.orbit.cmp.core.io

import kotlinx.cinterop.addressOf
import kotlinx.cinterop.readBytes
import kotlinx.cinterop.usePinned
import platform.Foundation.*
import platform.UIKit.*
import platform.darwin.NSObject
import platform.UniformTypeIdentifiers.UTTypeItem

/** UIDocumentPickerViewController 回调桥：Kotlin 侧持有强引用防被释放。 */
private class DocumentPickerDelegate(
    private val onResult: (ByteArray?, String?) -> Unit,
    private val onExportDone: ((Boolean) -> Unit)? = null,
) : NSObject(), UIDocumentPickerDelegateProtocol {
    override fun documentPicker(controller: UIDocumentPickerViewController, didPickDocumentsAtURLs: List<*>) {
        val url = didPickDocumentsAtURLs.firstOrNull() as? NSURL
        val data = url?.let { NSData.dataWithContentsOfURL(it) }
        val bytes = data?.let { d ->
            val size = d.length.toInt()
            if (size == 0) ByteArray(0) else d.bytes!!.readBytes(size)
        }
        onResult(bytes, url?.lastPathComponent)
        controller.dismissViewControllerAnimated(true, completion = null)
    }

    override fun documentPickerWasCancelled(controller: UIDocumentPickerViewController) {
        onResult(null, null)
        controller.dismissViewControllerAnimated(true, completion = null)
    }

    override fun documentPicker(controller: UIDocumentPickerViewController, didPickDocumentAtURL: NSURL) {
        documentPicker(controller, listOf(didPickDocumentAtURL))
    }
}

/**
 * iOS 文件导入/导出：UIDocumentPickerViewController。
 * 导出写临时文件后交系统文档选择器；导入按 asCopy 拷贝到沙盒临时区读取。
 */
private object IosFileIOImpl : PlatformFileIO {
    private var activeDelegate: DocumentPickerDelegate? = null

    private fun topViewController(): UIViewController? {
        var root = UIApplication.sharedApplication.keyWindow?.rootViewController
        while (root?.presentedViewController != null) root = root.presentedViewController
        return root
    }

    override fun exportBytes(fileName: String, bytes: ByteArray, mimeType: String, onDone: (Boolean) -> Unit) {
        val root = topViewController()
        if (root == null) {
            onDone(false)
            return
        }
        val dir = NSSearchPathForDirectoriesInDomains(NSCachesDirectory, NSUserDomainMask, true)
            .firstOrNull() as? String ?: NSTemporaryDirectory()
        val path = "$dir/$fileName"
        val data = if (bytes.isEmpty()) NSData() else bytes.usePinned {
            NSData.dataWithBytes(it.addressOf(0), bytes.size.toULong())
        }
        data.writeToFile(path, atomically = true)
        val url = NSURL.fileURLWithPath(path)
        val controller = UIDocumentPickerViewController(forExportingURLs = listOf(url), asCopy = true)
        activeDelegate = DocumentPickerDelegate({ _, _ -> }, onExportDone = onDone)
        controller.delegate = activeDelegate
        root.presentViewController(controller, animated = true, completion = null)
        onDone(true)
    }

    override fun importBytes(mimeTypes: Array<String>, onResult: (ByteArray?, String?) -> Unit) {
        val root = topViewController()
        if (root == null) {
            onResult(null, null)
            return
        }
        val controller = UIDocumentPickerViewController(
            forOpeningContentTypes = listOf(UTTypeItem),
            asCopy = true,
        )
        val delegate = DocumentPickerDelegate(onResult)
        activeDelegate = delegate
        controller.delegate = delegate
        root.presentViewController(controller, animated = true, completion = null)
    }
}

actual fun createPlatformFileIO(): PlatformFileIO = IosFileIOImpl
