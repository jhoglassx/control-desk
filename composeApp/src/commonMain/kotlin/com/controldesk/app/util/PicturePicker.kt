package com.controldesk.app.util

import androidx.compose.runtime.Composable

/** Side of the square pictures kept in the deck: sharp on a tablet key and only a few kilobytes. */
internal const val KEY_PICTURE_SIZE = 192

/**
 * Lets the user choose a picture of the device; the app never sees the others.
 * [onReading] comes once a picture is chosen; then [onPicked] receives a small square in Base64, or null if the picture could not be read.
 */
@Composable
expect fun rememberPicturePicker(onReading: () -> Unit, onPicked: (String?) -> Unit): () -> Unit
