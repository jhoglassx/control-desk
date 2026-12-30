package com.controldesk.app.util

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.util.Base64
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

@Composable
actual fun rememberPicturePicker(onReading: () -> Unit, onPicked: (String?) -> Unit): () -> Unit {
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    val reading by rememberUpdatedState(onReading)
    val done by rememberUpdatedState(onPicked)
    val launcher = rememberLauncherForActivityResult(PickVisualMedia()) { uri ->
        if (uri != null) {
            reading()
            scope.launch { done(withContext(Dispatchers.IO) { runCatching { keyPicture(context, uri) }.getOrNull() }) }
        }
    }
    return { launcher.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) }
}

private fun keyPicture(context: Context, uri: Uri): String? {
    fun <T> read(use: (java.io.InputStream) -> T): T? = context.contentResolver.openInputStream(uri)?.use(use)
    val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    read { BitmapFactory.decodeStream(it, null, size) }
    // Large photos are read at a fraction of their size, or they would not fit in memory.
    val options = BitmapFactory.Options().apply {
        inSampleSize = 1
        while (minOf(size.outWidth, size.outHeight) / (inSampleSize * 2) >= KEY_PICTURE_SIZE) inSampleSize *= 2
    }
    val picture = read { BitmapFactory.decodeStream(it, null, options) } ?: return null
    val (turn, mirrored) = when (runCatching { read { ExifInterface(it).getAttributeInt(ExifInterface.TAG_ORIENTATION, 0) } }.getOrNull()) {
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> 0f to true
        ExifInterface.ORIENTATION_ROTATE_180 -> 180f to false
        ExifInterface.ORIENTATION_FLIP_VERTICAL -> 180f to true
        ExifInterface.ORIENTATION_TRANSPOSE -> 90f to true
        ExifInterface.ORIENTATION_ROTATE_90 -> 90f to false
        ExifInterface.ORIENTATION_TRANSVERSE -> 270f to true
        ExifInterface.ORIENTATION_ROTATE_270 -> 270f to false
        else -> 0f to false
    }
    val side = minOf(picture.width, picture.height)
    val scale = KEY_PICTURE_SIZE / side.toFloat()
    val matrix = Matrix().apply { setScale(scale, scale); postRotate(turn); if (mirrored) postScale(-1f, 1f) }
    val square = Bitmap.createBitmap(picture, (picture.width - side) / 2, (picture.height - side) / 2, side, side, matrix, true)
    val bytes = ByteArrayOutputStream()
    if (picture.hasAlpha()) square.compress(Bitmap.CompressFormat.PNG, 100, bytes) else square.compress(Bitmap.CompressFormat.JPEG, 85, bytes)
    return Base64.encodeToString(bytes.toByteArray(), Base64.NO_WRAP)
}
