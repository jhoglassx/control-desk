package com.controldesk.app.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.AgentRealtime
import com.controldesk.domain.repository.HostPreferences
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

data class ConnectionUiState(
    val hosts: List<PairedHost> = emptyList(),
    val selected: PairedHost? = null,
    val volumeMuted: Boolean = false,
    val micMuted: Boolean = false,
)

/** Keeps the phone connected to the selected computer. */
class ConnectionViewModel(
    preferences: HostPreferences,
    private val realtime: AgentRealtime,
    coroutineScope: CoroutineScope? = null,
) : ViewModel() {
    private val scope = coroutineScope ?: viewModelScope
    private val _uiState = MutableStateFlow(ConnectionUiState())
    val uiState: StateFlow<ConnectionUiState> = _uiState.asStateFlow()
    private val chosenId = MutableStateFlow<String?>(null)

    init {
        scope.launch {
            combine(preferences.observeHosts(), chosenId) { hosts, id -> hosts.sortedBy { it.sortOrder } to id }
                .collect { (hosts, id) -> show(hosts, hosts.find { it.id == id } ?: hosts.firstOrNull()) }
        }
        scope.launch {
            realtime.events.collect { event ->
                if (event is AgentRealtimeEvent.Audio) {
                    _uiState.update { it.copy(volumeMuted = event.volumeMuted, micMuted = event.micMuted) }
                }
            }
        }
    }

    fun select(hostId: String) {
        chosenId.value = hostId
    }

    private fun show(hosts: List<PairedHost>, next: PairedHost?) {
        val previous = _uiState.value.selected
        _uiState.update { it.copy(hosts = hosts, selected = next) }
        if (previous?.id == next?.id && previous?.token == next?.token && previous?.host == next?.host && previous?.port == next?.port) return
        _uiState.update { it.copy(volumeMuted = false, micMuted = false) }
        if (next == null) realtime.disconnect() else realtime.connect(next, scope)
    }

    override fun onCleared() = realtime.disconnect()
}
