package com.controldesk.domain.model

sealed interface AgentRealtimeEvent {
    data class Apps(val apps: List<RunningApp>) : AgentRealtimeEvent
    data class Audio(val volumeMuted: Boolean, val micMuted: Boolean) : AgentRealtimeEvent
    /** Null when OBS closed. */
    data class Obs(val state: ObsState?) : AgentRealtimeEvent
    data class DeckChanged(val revision: Long) : AgentRealtimeEvent
}

enum class RealtimeConnectionState {
    Disconnected,
    Connecting,
    Connected,
}
