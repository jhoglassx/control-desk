package com.controldesk.app.util

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.cinterop.BetaInteropApi
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.reinterpret
import kotlinx.cinterop.useContents
import platform.CoreFoundation.CFRelease
import platform.CoreFoundation.CFRetain
import platform.CoreFoundation.CFStringRef
import platform.CoreGraphics.CGImageAlphaInfo
import platform.CoreGraphics.CGImageGetAlphaInfo
import platform.CoreGraphics.CGImageRelease
import platform.CoreGraphics.CGRectMake
import platform.CoreGraphics.CGSizeMake
import platform.Foundation.CFBridgingRelease
import platform.Foundation.CFBridgingRetain
import platform.Foundation.NSData
import platform.Foundation.base64EncodedStringWithOptions
import platform.ImageIO.CGImageSourceCopyPropertiesAtIndex
import platform.ImageIO.CGImageSourceCreateThumbnailAtIndex
import platform.ImageIO.CGImageSourceCreateWithData
import platform.ImageIO.kCGImagePropertyPixelHeight
import platform.ImageIO.kCGImagePropertyPixelWidth
import platform.ImageIO.kCGImageSourceCreateThumbnailFromImageAlways
import platform.ImageIO.kCGImageSourceCreateThumbnailWithTransform
import platform.ImageIO.kCGImageSourceThumbnailMaxPixelSize
import platform.PhotosUI.PHPickerConfiguration
import platform.PhotosUI.PHPickerFilter
import platform.PhotosUI.PHPickerResult
import platform.PhotosUI.PHPickerViewController
import platform.PhotosUI.PHPickerViewControllerDelegateProtocol
import platform.UIKit.UIApplication
import platform.UIKit.UIGraphicsImageRenderer
import platform.UIKit.UIGraphicsImageRendererFormat
import platform.UIKit.UIImage
import platform.UIKit.UIImageJPEGRepresentation
import platform.UIKit.UIImagePNGRepresentation
import platform.darwin.NSObject
import platform.darwin.dispatch_async
import platform.darwin.dispatch_get_main_queue
import kotlin.math.ceil

@Composable
actual fun rememberPicturePicker(onReading: () -> Unit, onPicked: (String?) -> Unit): () -> Unit {
    val reading by rememberUpdatedState(onReading)
    val done by rememberUpdatedState(onPicked)
    // The picker does not keep its delegate, so it lives as long as the screen.
    val delegate = remember { PickerDelegate({ reading() }) { done(it) } }
    return {
        val configuration = PHPickerConfiguration().apply { filter = PHPickerFilter.imagesFilter }
        val picker = PHPickerViewController(configuration)
        picker.delegate = delegate
        var top = UIApplication.sharedApplication.keyWindow?.rootViewController
        while (top?.presentedViewController != null) top = top.presentedViewController
        top?.presentViewController(picker, animated = true, completion = null)
    }
}

private class PickerDelegate(
    private val onReading: () -> Unit,
    private val onPicked: (String?) -> Unit,
) : NSObject(), PHPickerViewControllerDelegateProtocol {
    override fun picker(picker: PHPickerViewController, didFinishPicking: List<*>) {
        picker.dismissViewControllerAnimated(true, completion = null)
        val result = didFinishPicking.firstOrNull() as? PHPickerResult ?: return
        onReading()
        result.itemProvider.loadDataRepresentationForTypeIdentifier("public.image") { data, _ ->
            val picture = data?.let(::keyPicture)
            dispatch_async(dispatch_get_main_queue()) { onPicked(picture) }
        }
    }
}

@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
internal fun keyPicture(data: NSData): String? {
    val image = smallImage(data) ?: return null
    val alpha = CGImageGetAlphaInfo(image.CGImage)
    val opaque = alpha == CGImageAlphaInfo.kCGImageAlphaNone ||
        alpha == CGImageAlphaInfo.kCGImageAlphaNoneSkipLast || alpha == CGImageAlphaInfo.kCGImageAlphaNoneSkipFirst
    val (width, height) = image.size.useContents { width to height }
    val side = KEY_PICTURE_SIZE.toDouble()
    val scale = side / minOf(width, height)
    // One pixel per point, whatever the screen.
    val format = UIGraphicsImageRendererFormat().apply { this.scale = 1.0; this.opaque = opaque }
    val square = UIGraphicsImageRenderer(CGSizeMake(side, side), format).imageWithActions {
        image.drawInRect(CGRectMake((side - width * scale) / 2, (side - height * scale) / 2, width * scale, height * scale))
    }
    val bytes = if (opaque) UIImageJPEGRepresentation(square, 0.85) else UIImagePNGRepresentation(square)
    return bytes?.base64EncodedStringWithOptions(0u)
}

/** Large photos are read at a fraction of their size, already turned the right way up. */
@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
private fun smallImage(data: NSData): UIImage? {
    val bytes = CFBridgingRetain(data)
    val source = CGImageSourceCreateWithData(bytes?.reinterpret(), null)
    try {
        if (source == null) return null
        val properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, 0u, null)) as? Map<*, *> ?: return null
        val sizes = listOf(kCGImagePropertyPixelWidth, kCGImagePropertyPixelHeight).map { (properties[it.text()] as? Number)?.toDouble() ?: 0.0 }
        if (sizes.min() <= 0) return null
        // The limit is for the longest side, and the shortest one must still fill the key.
        val limit = ceil(KEY_PICTURE_SIZE * sizes.max() / sizes.min()).toInt()
        val options = CFBridgingRetain(
            mapOf<Any?, Any?>(
                kCGImageSourceCreateThumbnailFromImageAlways.text() to true,
                kCGImageSourceCreateThumbnailWithTransform.text() to true,
                kCGImageSourceThumbnailMaxPixelSize.text() to limit,
            ),
        )
        val thumbnail = CGImageSourceCreateThumbnailAtIndex(source, 0u, options?.reinterpret())
        CFRelease(options)
        return thumbnail?.let { picture -> UIImage.imageWithCGImage(picture).also { CGImageRelease(picture) } }
    } finally {
        source?.let { CFRelease(it) }
        bytes?.let { CFRelease(it) }
    }
}

@OptIn(ExperimentalForeignApi::class, BetaInteropApi::class)
private fun CFStringRef?.text() = CFBridgingRelease(CFRetain(this)) as String
