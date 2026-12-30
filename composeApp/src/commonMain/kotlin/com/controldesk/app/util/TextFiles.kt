package com.controldesk.app.util

import androidx.compose.runtime.Composable

/** Larger files are refused. */
internal const val MAX_TEXT_FILE = 16 * 1024 * 1024

/** Lets the user choose where to save a file. [onSaved] receives false if it could not be written, and is not called when the user gives up. */
@Composable
expect fun rememberTextFileSaver(onSaved: (Boolean) -> Unit): (name: String, content: String) -> Unit

/** Lets the user choose a file. [onPicked] receives its text, or null if it could not be read, is too large or is not UTF-8. */
@Composable
expect fun rememberTextFilePicker(onPicked: (String?) -> Unit): () -> Unit

/** Without the mark some Windows editors put at the start, which is not part of the text. */
internal fun ByteArray.utf8Text(): String? =
    runCatching { decodeToString(throwOnInvalidSequence = true).removePrefix("\uFEFF") }.getOrNull()
