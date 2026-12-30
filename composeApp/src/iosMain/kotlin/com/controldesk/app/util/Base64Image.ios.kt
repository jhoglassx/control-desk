package com.controldesk.app.util

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.toComposeImageBitmap
import org.jetbrains.skia.Image
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

private const val MAX_SIDE = 2048

@OptIn(ExperimentalEncodingApi::class)
actual fun decodeBase64Image(base64: String): ImageBitmap? {
    return runCatching {
        val cleaned = base64.substringAfter("base64,").replace("\\s".toRegex(), "")
        val bytes = Base64.decode(cleaned)
        // An imported profile may bring any picture; the size is known before the pixels take up memory.
        Image.makeFromEncoded(bytes).takeIf { maxOf(it.width, it.height) <= MAX_SIDE }?.toComposeImageBitmap()
    }.getOrNull()
}
