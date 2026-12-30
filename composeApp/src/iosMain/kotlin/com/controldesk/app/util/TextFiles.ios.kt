package com.controldesk.app.util

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.cinterop.BetaInteropApi
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.usePinned
import platform.Foundation.NSFileHandle
import platform.Foundation.NSFileManager
import platform.Foundation.NSString
import platform.Foundation.NSTemporaryDirectory
import platform.Foundation.NSURL
import platform.Foundation.NSUTF8StringEncoding
import platform.Foundation.create
import platform.Foundation.fileHandleForReadingFromURL
import platform.Foundation.writeToURL
import platform.UIKit.UIApplication
import platform.UIKit.UIDocumentPickerDelegateProtocol
import platform.UIKit.UIDocumentPickerViewController
import platform.UIKit.UIViewController
import platform.UniformTypeIdentifiers.UTTypeData
import platform.darwin.DISPATCH_QUEUE_PRIORITY_DEFAULT
import platform.darwin.NSObject
import platform.darwin.dispatch_async
import platform.darwin.dispatch_get_global_queue
import platform.darwin.dispatch_get_main_queue
import platform.posix.memcpy

@Composable
actual fun rememberTextFileSaver(onSaved: (Boolean) -> Unit): (name: String, content: String) -> Unit {
    val done by rememberUpdatedState(onSaved)
    return save@{ name, content ->
        val screen = topScreen()
        // A second tap would replace the file the first one is waiting to save.
        if (screen is UIDocumentPickerViewController) return@save
        val file = temporaryFile(name, content)
        if (screen == null || file == null) {
            clearTemporaryFile()
            done(false)
        } else {
            screen.show(UIDocumentPickerViewController(forExportingURLs = listOf(file), asCopy = true)) { place ->
                clearTemporaryFile()
                if (place != null) done(true)
            }
        }
    }
}

@Composable
actual fun rememberTextFilePicker(onPicked: (String?) -> Unit): () -> Unit {
    val done by rememberUpdatedState(onPicked)
    return pick@{
        val screen = topScreen()
        if (screen is UIDocumentPickerViewController) return@pick
        if (screen == null) {
            done(null)
            return@pick
        }
        // Any file can be chosen, as on Android: the type of a .json file is not always known.
        screen.show(UIDocumentPickerViewController(forOpeningContentTypes = listOf(UTTypeData), asCopy = true)) { file ->
            if (file != null) {
                dispatch_async(dispatch_get_global_queue(DISPATCH_QUEUE_PRIORITY_DEFAULT.toLong(), 0u)) {
                    val text = smallText(file)
                    // The system made this copy for the app.
                    remove(file)
                    dispatch_async(dispatch_get_main_queue()) { done(text) }
                }
            }
        }
    }
}

/** The picker does not keep its delegate, and the screen that opened it may go away first. */
private var openDelegate: FileDelegate? = null

private fun topScreen(): UIViewController? {
    var top = UIApplication.sharedApplication.keyWindow?.rootViewController
    while (top?.presentedViewController != null) top = top.presentedViewController
    return top
}

/** [onClosed] receives null when the user gives up. */
private fun UIViewController.show(picker: UIDocumentPickerViewController, onClosed: (NSURL?) -> Unit) {
    val delegate = FileDelegate(onClosed)
    openDelegate = delegate
    picker.delegate = delegate
    presentViewController(picker, animated = true, completion = null)
}

private class FileDelegate(private val onClosed: (NSURL?) -> Unit) : NSObject(), UIDocumentPickerDelegateProtocol {
    override fun documentPicker(controller: UIDocumentPickerViewController, didPickDocumentsAtURLs: List<*>) =
        close(didPickDocumentsAtURLs.firstOrNull() as? NSURL)

    override fun documentPickerWasCancelled(controller: UIDocumentPickerViewController) = close(null)

    private fun close(file: NSURL?) {
        if (openDelegate === this) openDelegate = null
        onClosed(file)
    }
}

private val temporaryFolder get() = NSURL.fileURLWithPath(NSTemporaryDirectory() + "text-file-to-save", isDirectory = true)

private fun clearTemporaryFile() = remove(temporaryFolder)

/** The system copies a file that already exists, and suggests its name. */
@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
private fun temporaryFile(name: String, content: String): NSURL? {
    clearTemporaryFile()
    val folder = temporaryFolder
    if (!NSFileManager.defaultManager.createDirectoryAtURL(folder, true, null, null)) return null
    val file = folder.URLByAppendingPathComponent(name.replace('/', '-')) ?: return null
    return file.takeIf { NSString.create(string = content).writeToURL(it, true, NSUTF8StringEncoding, null) }
}

@OptIn(ExperimentalForeignApi::class)
private fun remove(file: NSURL) {
    NSFileManager.defaultManager.removeItemAtURL(file, null)
}

/** One byte over the limit is enough to refuse a file without reading the rest. */
@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
internal fun smallText(file: NSURL, limit: Int = MAX_TEXT_FILE): String? {
    val handle = NSFileHandle.fileHandleForReadingFromURL(file, null) ?: return null
    val data = handle.readDataUpToLength((limit + 1).toULong(), null)
    handle.closeAndReturnError(null)
    val size = data?.length?.toInt() ?: return null
    if (size > limit) return null
    val bytes = ByteArray(size)
    if (size > 0) bytes.usePinned { memcpy(it.addressOf(0), data.bytes, data.length) }
    return bytes.utf8Text()
}
