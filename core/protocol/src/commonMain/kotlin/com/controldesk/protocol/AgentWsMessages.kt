package com.controldesk.protocol

import kotlinx.serialization.Serializable

@Serializable
data class WsClientMessage(
    val type: String,
    val id: String? = null,
    val launch: AppLaunchRequest? = null,
    val close: AppCloseRequest? = null,
    val tab: BrowserTabSwitchRequest? = null,
    val volume: VolumeRequest? = null,
    val mic: MicRequest? = null,
)

@Serializable
data class WsServerMessage(
    val type: String,
    val id: String? = null,
    val apps: List<RunningAppInfo> = emptyList(),
    val audio: AudioResponse? = null,
    val ok: Boolean = true,
    val message: String? = null,
    val accessibilityEnabled: Boolean? = null,
    val deckRevision: Long? = null,
    val obs: ObsInfo? = null,
)

object WsMessageType {
    const val LAUNCH = "launch"
    const val CLOSE = "close"
    const val SWITCH_TAB = "switch_tab"
    const val VOLUME = "volume"
    const val MIC = "mic"
    const val APPS = "apps"
    const val AUDIO = "audio"
    const val ACK = "ack"
    const val ERROR = "error"
    const val HEALTH = "health"
    const val DECK = "deck"
    const val OBS = "obs"
}

fun agentWsUrl(host: String, port: Int, token: String): String =
    "ws://$host:$port/ws?token=$token"
