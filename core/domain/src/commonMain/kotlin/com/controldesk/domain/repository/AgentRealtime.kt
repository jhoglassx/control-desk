package com.controldesk.domain.repository

import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RealtimeConnectionState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

interface AgentRealtime {
    val connectionState: StateFlow<RealtimeConnectionState>
    val events: Flow<AgentRealtimeEvent>
    fun connect(host: PairedHost, scope: CoroutineScope)
    fun disconnect()
}
