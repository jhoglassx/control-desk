package com.controldesk.app.ui.deck

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.NavigateBefore
import androidx.compose.material.icons.automirrored.filled.NavigateNext
import androidx.compose.material.icons.automirrored.filled.VolumeDown
import androidx.compose.material.icons.automirrored.filled.VolumeOff
import androidx.compose.material.icons.automirrored.filled.VolumeUp
import androidx.compose.material.icons.filled.Apps
import androidx.compose.material.icons.filled.AvTimer
import androidx.compose.material.icons.filled.Bedtime
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Dashboard
import androidx.compose.material.icons.filled.FiberManualRecord
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.HourglassEmpty
import androidx.compose.material.icons.filled.Http
import androidx.compose.material.icons.filled.Keyboard
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.MicOff
import androidx.compose.material.icons.filled.Movie
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Podcasts
import androidx.compose.material.icons.filled.Replay
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.Speaker
import androidx.compose.material.icons.filled.Stop
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material.icons.filled.Timer
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import com.controldesk.app.theme.DeskColors
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckHttp
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.ObsCommand
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.SystemCommand

internal val deckKeyColors = listOf(
    "#1C2430", "#1D4ED8", "#0F766E", "#15803D", "#A16207", "#C2410C", "#B91C1C", "#BE185D", "#6D28D9",
)

internal fun deckColor(hex: String?): Color =
    hex?.removePrefix("#")?.takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }
        ?: DeskColors.SurfaceRaised

internal val deckActionNames = listOf(
    DeckActionType.OPEN to "Abrir aplicativo",
    DeckActionType.CLOSE to "Fechar aplicativo",
    DeckActionType.WEBSITE to "Abrir site",
    DeckActionType.HTTP to "Enviar pedido HTTP",
    DeckActionType.KEYS to "Atalho de teclado ou mídia",
    DeckActionType.TEXT to "Digitar texto",
    DeckActionType.SOUND to "Tocar som no computador",
    DeckActionType.STOP_SOUNDS to "Parar todos os sons",
    DeckActionType.TIMER to "Temporizador",
    DeckActionType.STOPWATCH to "Cronômetro",
    DeckActionType.OBS to "OBS: gravar, transmitir, cenas",
    DeckActionType.SYSTEM to "Bloquear ou suspender",
    DeckActionType.VOLUME to "Volume",
    DeckActionType.MIC to "Microfone",
    DeckActionType.OUTPUT to "Trocar saída de áudio",
    DeckActionType.INPUT to "Trocar microfone",
    DeckActionType.DELAY to "Pausa entre ações",
    DeckActionType.FOLDER to "Pasta",
    DeckActionType.NEXT_PAGE to "Próxima página",
    DeckActionType.PREVIOUS_PAGE to "Página anterior",
    DeckActionType.PROFILE to "Trocar de perfil",
)

internal val systemCommands = listOf(SystemCommand.LOCK to "Bloquear a tela", SystemCommand.SLEEP to "Suspender o computador")

internal val obsCommands = listOf(
    ObsCommand.SCENE to "Trocar de cena",
    ObsCommand.RECORD to "Gravar",
    ObsCommand.RECORD_PAUSE to "Pausar gravação",
    ObsCommand.STREAM to "Transmitir ao vivo",
    ObsCommand.MUTE to "Silenciar áudio",
    ObsCommand.SOURCE to "Mostrar ou esconder fonte",
    ObsCommand.VIRTUAL_CAMERA to "Câmera virtual",
    ObsCommand.REPLAY_SAVE to "Salvar replay",
)

/** What the computer says about a key. [off] is something silenced; the others are something in progress. */
internal data class KeyStatus(val text: String, val color: Color, val off: Boolean = false)

internal fun keyStatus(action: DeckAction?, volumeMuted: Boolean, micMuted: Boolean, obs: ObsState?): KeyStatus? {
    val muted = KeyStatus("mudo", DeskColors.Danger, off = true)
    return when {
        action?.type == DeckActionType.VOLUME && action.value == "mute" -> muted.takeIf { volumeMuted }
        action?.type == DeckActionType.MIC && action.value == "mute" -> muted.takeIf { micMuted }
        action?.type != DeckActionType.OBS || obs == null -> null
        else -> when (action.value) {
            ObsCommand.SCENE -> KeyStatus("cena atual", DeskColors.Accent).takeIf { obs.scene == action.extra }
            ObsCommand.RECORD, ObsCommand.RECORD_PAUSE -> when {
                obs.recordingPaused -> KeyStatus("gravação pausada", DeskColors.Warning)
                action.value == ObsCommand.RECORD && obs.recording -> KeyStatus("gravando", DeskColors.Danger)
                else -> null
            }
            ObsCommand.STREAM -> KeyStatus("ao vivo", DeskColors.Danger).takeIf { obs.streaming }
            ObsCommand.VIRTUAL_CAMERA -> KeyStatus("ligada", DeskColors.Accent).takeIf { obs.virtualCamera }
            ObsCommand.MUTE -> muted.takeIf { obs.inputs.any { it.name == action.extra && it.muted } }
            else -> null
        }
    }
}

/** A pause says nothing about the key, so it only counts when there is nothing else. */
internal val DeckKey.mainAction: DeckAction?
    get() = allActions.let { all -> all.firstOrNull { it.type != DeckActionType.DELAY } ?: all.firstOrNull() }

/** The action whose state the key shows. A draw between several has no single thing to report. */
internal fun DeckKey.reportedAction(alternate: Boolean): DeckAction? {
    fun real(press: DeckPress) = actionsFor(press).filter { it.type != DeckActionType.DELAY }
    val press = if (alternate) DeckPress.NEXT_TAP else DeckPress.entries.firstOrNull { real(it).isNotEmpty() } ?: return null
    return real(press).let { if (press in random && it.size > 1) null else it.firstOrNull() }
}

internal val mediaKeys = listOf("previous" to "Anterior", "playpause" to "Tocar/pausar", "next" to "Próxima")

internal fun deckIcon(action: DeckAction?, muted: Boolean = false): ImageVector = when (action?.type) {
    DeckActionType.CLOSE -> Icons.Default.Close
    DeckActionType.WEBSITE -> Icons.Default.Language
    DeckActionType.HTTP -> Icons.Default.Http
    DeckActionType.KEYS -> when (action.value) {
        "playpause" -> Icons.Default.PlayArrow
        "next" -> Icons.Default.SkipNext
        "previous" -> Icons.Default.SkipPrevious
        else -> Icons.Default.Keyboard
    }
    DeckActionType.VOLUME -> when {
        action.value == "mute" -> if (muted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp
        action.value.startsWith("-") -> Icons.AutoMirrored.Filled.VolumeDown
        else -> Icons.AutoMirrored.Filled.VolumeUp
    }
    DeckActionType.MIC -> if (muted) Icons.Default.MicOff else Icons.Default.Mic
    DeckActionType.OUTPUT -> Icons.Default.Speaker
    DeckActionType.INPUT -> Icons.Default.Mic
    DeckActionType.DELAY -> Icons.Default.HourglassEmpty
    DeckActionType.TIMER -> Icons.Default.Timer
    DeckActionType.STOPWATCH -> Icons.Default.AvTimer
    DeckActionType.SYSTEM -> if (action.value == SystemCommand.SLEEP) Icons.Default.Bedtime else Icons.Default.Lock
    DeckActionType.TEXT -> Icons.Default.TextFields
    DeckActionType.SOUND -> Icons.Default.MusicNote
    DeckActionType.STOP_SOUNDS -> Icons.Default.Stop
    DeckActionType.OBS -> when (action.value) {
        ObsCommand.SCENE -> Icons.Default.Movie
        ObsCommand.RECORD_PAUSE -> Icons.Default.Pause
        ObsCommand.STREAM -> Icons.Default.Podcasts
        ObsCommand.MUTE -> if (muted) Icons.AutoMirrored.Filled.VolumeOff else Icons.AutoMirrored.Filled.VolumeUp
        ObsCommand.SOURCE -> Icons.Default.Visibility
        ObsCommand.VIRTUAL_CAMERA -> Icons.Default.Videocam
        ObsCommand.REPLAY_SAVE -> Icons.Default.Replay
        else -> Icons.Default.FiberManualRecord
    }
    DeckActionType.FOLDER -> Icons.Default.Folder
    DeckActionType.NEXT_PAGE -> Icons.AutoMirrored.Filled.NavigateNext
    DeckActionType.PREVIOUS_PAGE -> Icons.AutoMirrored.Filled.NavigateBefore
    DeckActionType.PROFILE -> Icons.Default.Dashboard
    else -> Icons.Default.Apps
}

/** Without the rest of the address, which may carry a key. */
internal fun hostOf(address: String) = address.substringAfter("://").takeWhile { it !in "/?#" }.substringAfterLast('@').removePrefix("www.")

internal fun clockText(seconds: Int): String {
    fun two(value: Int) = value.toString().padStart(2, '0')
    val hours = seconds / 3600
    return (if (hours > 0) "$hours:" else "") + "${two(seconds / 60 % 60)}:${two(seconds % 60)}"
}

/** `primary` is Command on a Mac and Ctrl elsewhere. */
internal fun modifierNames(os: OsType): List<Pair<String, String>> =
    if (os == OsType.MACOS) {
        listOf("primary" to "⌘ Command", "shift" to "⇧ Shift", "alt" to "⌥ Option", "ctrl" to "⌃ Control")
    } else {
        listOf("primary" to "Ctrl", "shift" to "Shift", "alt" to "Alt", "meta" to if (os == OsType.WINDOWS) "Windows" else "Super")
    }

internal fun describe(action: DeckAction, os: OsType): String = when (action.type) {
    DeckActionType.KEYS -> mediaKeys.firstOrNull { it.first == action.value }?.second
        ?: action.value.split("+").joinToString(" + ") { part ->
            modifierNames(os).firstOrNull { it.first == part }?.second ?: part.uppercase()
        }
    DeckActionType.VOLUME, DeckActionType.MIC ->
        if (action.value == "mute") "Ligar/desligar mudo" else "${action.value}%"
    DeckActionType.DELAY -> "${action.value} ms"
    DeckActionType.HTTP -> "${DeckHttp.from(action.extra).method} ${hostOf(action.value)}"
    DeckActionType.OBS -> listOf(obsCommands.firstOrNull { it.first == action.value }?.second.orEmpty(), action.extra)
        .filter { it.isNotBlank() }.joinToString(": ")
    DeckActionType.TIMER -> clockText(action.value.toIntOrNull() ?: 0)
    else -> action.label.ifBlank { action.value }
}
