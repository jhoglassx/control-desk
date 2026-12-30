package com.controldesk.testing

import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RealtimeConnectionState
import com.controldesk.domain.repository.AgentRealtime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow

class FakeAgentRealtime : AgentRealtime {
    private val _connectionState = MutableStateFlow(RealtimeConnectionState.Disconnected)
    override val connectionState: StateFlow<RealtimeConnectionState> = _connectionState.asStateFlow()

    private val _events = MutableSharedFlow<AgentRealtimeEvent>(extraBufferCapacity = 16)
    override val events: Flow<AgentRealtimeEvent> = _events.asSharedFlow()

    /** Addresses that do not answer. */
    val dead = mutableSetOf<String>()
    val connected = mutableListOf<PairedHost>()

    override fun connect(host: PairedHost, scope: CoroutineScope) {
        connected += host
        _connectionState.value = if (host.host in dead) RealtimeConnectionState.Disconnected else RealtimeConnectionState.Connected
    }

    override fun disconnect() {
        _connectionState.value = RealtimeConnectionState.Disconnected
    }

    suspend fun emit(event: AgentRealtimeEvent) = _events.emit(event)
}
