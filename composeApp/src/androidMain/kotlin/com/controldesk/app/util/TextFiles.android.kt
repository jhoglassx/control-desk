package com.controldesk.app.util

import android.content.ActivityNotFoundException
import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream

/** Outlives the screen: turning the tablet must not interrupt a file the user has already chosen. */
private val fileScope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

private val waitingLock = Mutex()

/**
 * What is about to be saved. The system may recreate the screen, or end the app, while the user chooses the place,
 * and the text is too large for the saved state.
 */
private fun waitingFile(context: Context) = File(context.cacheDir, "text-file-to-save")

@Composable
actual fun rememberTextFileSaver(onSaved: (Boolean) -> Unit): (name: String, content: String) -> Unit {
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    val done by rememberUpdatedState(onSaved)
    var choosing by remember { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(CreateDocument("application/json")) { uri ->
        choosing = false
        fileScope.launch {
            val saved = withContext(Dispatchers.IO) { waitingLock.withLock { saveWaiting(context, uri) } }
            if (uri != null) done(saved)
        }
    }
    return { name, content ->
        // A second tap would replace the text the first one is waiting to save.
        if (!choosing) {
            choosing = true
            scope.launch {
                val opened = withContext(Dispatchers.IO) {
                    waitingLock.withLock { runCatching { waitingFile(context).writeText(content) }.isSuccess }
                } && launched { launcher.launch(name) }
                if (!opened) {
                    choosing = false
                    withContext(Dispatchers.IO) { waitingLock.withLock { waitingFile(context).delete() } }
                    done(false)
                }
            }
        }
    }
}

@Composable
actual fun rememberTextFilePicker(onPicked: (String?) -> Unit): () -> Unit {
    val context = LocalContext.current.applicationContext
    val done by rememberUpdatedState(onPicked)
    val launcher = rememberLauncherForActivityResult(OpenDocument()) { uri ->
        if (uri != null) {
            fileScope.launch {
                done(withContext(Dispatchers.IO) { runCatching { context.contentResolver.openInputStream(uri)?.use { it.smallText() } }.getOrNull() })
            }
        }
    }
    // Many apps do not know the type of a .json file, so any file can be chosen.
    return { if (!launched { launcher.launch(arrayOf("*/*")) }) done(null) }
}

/** False on devices without the system's file screen. */
private fun launched(launch: () -> Unit): Boolean = try {
    launch()
    true
} catch (_: ActivityNotFoundException) {
    false
}

/** Without a [uri] the user gave up, and the text is only thrown away. */
private fun saveWaiting(context: Context, uri: Uri?): Boolean {
    val waiting = waitingFile(context)
    val saved = uri != null && runCatching {
        // The text is opened first: if the system has cleared it, the chosen file is left as it was.
        waiting.inputStream().use { text ->
            checkNotNull(context.contentResolver.openOutputStream(uri, "wt")).use { text.copyTo(it) }
        }
    }.isSuccess
    waiting.delete()
    return saved
}

/** The size is counted while reading, since the one an app declares may be missing or wrong. */
internal fun InputStream.smallText(limit: Int = MAX_TEXT_FILE): String? {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
    while (true) {
        val count = read(buffer)
        if (count < 0) return bytes.toByteArray().utf8Text()
        if (bytes.size() + count > limit) return null
        bytes.write(buffer, 0, count)
    }
}
