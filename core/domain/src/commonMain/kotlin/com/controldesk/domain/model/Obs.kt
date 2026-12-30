package com.controldesk.domain.model

/** Names the agent expects. The target goes in [DeckAction.extra]. */
object ObsCommand {
    const val SCENE = "scene"
    const val RECORD = "record"
    const val RECORD_PAUSE = "record_pause"
    const val STREAM = "stream"
    const val VIRTUAL_CAMERA = "virtual_camera"
    const val REPLAY_SAVE = "replay_save"
    const val MUTE = "mute"
    const val SOURCE = "source"

    /** They act on a scene, an audio input or a source. */
    val withTarget = setOf(SCENE, MUTE, SOURCE)
}

data class ObsInput(val name: String, val muted: Boolean)

/** What OBS Studio is doing on the computer. */
data class ObsState(
    val scenes: List<String> = emptyList(),
    val scene: String? = null,
    val sources: List<String> = emptyList(),
    val inputs: List<ObsInput> = emptyList(),
    val recording: Boolean = false,
    val recordingPaused: Boolean = false,
    val streaming: Boolean = false,
    val virtualCamera: Boolean = false,
)
