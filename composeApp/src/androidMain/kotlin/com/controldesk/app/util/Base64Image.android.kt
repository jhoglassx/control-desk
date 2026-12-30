package com.controldesk.app.util

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap

private const val MAX_SIDE = 1024

actual fun decodeBase64Image(base64: String): ImageBitmap? {
    return runCatching {
        val cleaned = base64.substringAfter("base64,").replace("\\s".toRegex(), "")
        val bytes = Base64.decode(cleaned, Base64.DEFAULT)
        // An imported profile may bring any picture, and Android crashes when it draws one that is too large.
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        options.inSampleSize = 1
        while (maxOf(options.outWidth, options.outHeight) / options.inSampleSize > MAX_SIDE) options.inSampleSize *= 2
        options.inJustDecodeBounds = false
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)?.asImageBitmap()
    }.getOrNull()
}
