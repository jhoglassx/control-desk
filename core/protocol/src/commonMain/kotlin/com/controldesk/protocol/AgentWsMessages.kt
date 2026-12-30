package com.controldesk.protocol

import kotlinx.serialization.Serializable

@Serializable
data class WsServerMessage(
    val type: String,
    val apps: List<RunningAppInfo> = emptyList(),
    val audio: AudioInfo? = null,
    val ok: Boolean = true,
    val message: String? = null,
    val deckRevision: Long? = null,
    val obs: ObsInfo? = null,
)

object WsMessageType {
    const val APPS = "apps"
    const val AUDIO = "audio"
    const val DECK = "deck"
    const val OBS = "obs"
}

fun agentWsUrl(host: String, port: Int, token: String): String =
    "ws://$host:$port/ws?token=$token"
