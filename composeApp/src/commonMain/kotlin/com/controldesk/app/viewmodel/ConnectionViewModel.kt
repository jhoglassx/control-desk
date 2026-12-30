package com.controldesk.app.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RealtimeConnectionState
import com.controldesk.domain.repository.AgentRealtime
import com.controldesk.domain.repository.HostPreferences
import com.controldesk.domain.usecase.FindHostUseCase
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

data class ConnectionUiState(
    val hosts: List<PairedHost> = emptyList(),
    val selected: PairedHost? = null,
    /** The selected computer has not answered for some seconds. */
    val isLost: Boolean = false,
    val volumeMuted: Boolean = false,
    val micMuted: Boolean = false,
)

/** Keeps the phone connected to the selected computer, even when its address changes. */
class ConnectionViewModel(
    preferences: HostPreferences,
    private val realtime: AgentRealtime,
    private val findHost: FindHostUseCase,
    coroutineScope: CoroutineScope? = null,
) : ViewModel() {
    private val scope = coroutineScope ?: viewModelScope
    private val _uiState = MutableStateFlow(ConnectionUiState())
    val uiState: StateFlow<ConnectionUiState> = _uiState.asStateFlow()
    private val chosenId = MutableStateFlow<String?>(null)
    private var watchJob: Job? = null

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
        _uiState.update { it.copy(isLost = false, volumeMuted = false, micMuted = false) }
        watchJob?.cancel()
        if (next == null) {
            realtime.disconnect()
        } else {
            realtime.connect(next, scope)
            watchJob = scope.launch { watch(next) }
        }
    }

    /** Searching wakes the network, so a computer that is off is looked for less and less often. */
    private suspend fun watch(host: PairedHost) {
        var patience = FIRST_WAIT_MS
        while (true) {
            if (withTimeoutOrNull(patience) { realtime.connectionState.first { it == RealtimeConnectionState.Connected } } != null) {
                _uiState.update { it.copy(isLost = false) }
                patience = FIRST_WAIT_MS
                realtime.connectionState.first { it != RealtimeConnectionState.Connected }
            } else {
                _uiState.update { it.copy(isLost = true) }
                searchUntilConnected(host)
                patience = (patience * 2).coerceAtMost(LONGEST_WAIT_MS)
            }
        }
    }

    private suspend fun searchUntilConnected(host: PairedHost) = coroutineScope {
        val search = launch { findHost(host) }
        val back = launch {
            realtime.connectionState.first { it == RealtimeConnectionState.Connected }
            search.cancel()
        }
        search.join()
        back.cancel()
    }

    override fun onCleared() = realtime.disconnect()

    private companion object {
        const val FIRST_WAIT_MS = 4_000L
        const val LONGEST_WAIT_MS = 60_000L
    }
}
