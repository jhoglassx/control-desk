package com.controldesk.protocol

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray

/** The agent stores profiles exactly as sent, so their format belongs to the app. */
@Serializable
data class DeckDocument(val revision: Long = 0, val profiles: JsonArray = JsonArray(emptyList()))

@Serializable
data class ObsInputInfo(val name: String, val muted: Boolean = false)

@Serializable
data class ObsInfo(
    val scenes: List<String> = emptyList(),
    val scene: String? = null,
    val sources: List<String> = emptyList(),
    val inputs: List<ObsInputInfo> = emptyList(),
    val recording: Boolean = false,
    val recordingPaused: Boolean = false,
    val streaming: Boolean = false,
    val virtualCamera: Boolean = false,
)

@Serializable
data class DeckStep(val type: String, val value: String = "", val extra: String = "")

@Serializable
data class DeckRunRequest(val actions: List<DeckStep>)
