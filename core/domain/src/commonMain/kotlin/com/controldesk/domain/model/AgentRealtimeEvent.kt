package com.controldesk.domain.model

sealed interface AgentRealtimeEvent {
    data class Apps(val apps: List<RunningApp>) : AgentRealtimeEvent
    data class Audio(val state: AudioState) : AgentRealtimeEvent
    data class Accessibility(val enabled: Boolean?) : AgentRealtimeEvent
    /** Null when OBS closed. */
    data class Obs(val state: ObsState?) : AgentRealtimeEvent
    data class DeckChanged(val revision: Long) : AgentRealtimeEvent
}

enum class RealtimeConnectionState {
    Disconnected,
    Connecting,
    Connected,
}
