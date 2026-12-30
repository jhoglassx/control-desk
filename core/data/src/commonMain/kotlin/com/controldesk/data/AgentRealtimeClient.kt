package com.controldesk.data

import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RealtimeConnectionState
import com.controldesk.domain.model.RunningApp
import com.controldesk.domain.repository.AgentRealtime
import com.controldesk.logging.ControlDeskLog
import com.controldesk.protocol.AgentJson
import com.controldesk.protocol.WsMessageType
import com.controldesk.protocol.WsServerMessage
import com.controldesk.protocol.agentWsUrl
import io.ktor.client.HttpClient
import io.ktor.client.plugins.websocket.webSocketSession
import io.ktor.websocket.Frame
import io.ktor.websocket.WebSocketSession
import io.ktor.websocket.readText
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout

/** What the computer tells the phone while they are connected. */
class AgentRealtimeClient(
    private val httpClient: HttpClient,
) : AgentRealtime {
    private val _connectionState = MutableStateFlow(RealtimeConnectionState.Disconnected)
    override val connectionState: StateFlow<RealtimeConnectionState> = _connectionState.asStateFlow()

    private val _events = MutableSharedFlow<AgentRealtimeEvent>(extraBufferCapacity = 64)
    override val events = _events.asSharedFlow()

    private var connectJob: Job? = null

    override fun connect(host: PairedHost, scope: CoroutineScope) {
        val previous = connectJob
        disconnect()
        if (host.token.isBlank()) return
        connectJob = scope.launch {
            previous?.join() // its cleanup must not touch the new session
            while (isActive) {
                var ws: WebSocketSession? = null
                try {
                    _connectionState.value = RealtimeConnectionState.Connecting
                    // The agent only speaks of OBS while it is open. In this stream, the reset keeps its order.
                    _events.emit(AgentRealtimeEvent.Obs(null))
                    ws = httpClient.webSocketSession(agentWsUrl(host.host, host.port, host.token))
                    while (true) {
                        // The agent speaks every 10 seconds. A computer that changed address just goes silent.
                        val frame = withTimeout(SILENCE_MS) { ws.incoming.receive() }
                        if (frame is Frame.Text) handleServerMessage(frame.readText())
                    }
                } catch (error: Throwable) {
                    ControlDeskLog.gateway.w { "websocket disconnected: ${error.message}" }
                } finally {
                    // Without this the socket stays open and the agent keeps serving it.
                    ws?.cancel()
                    _connectionState.value = RealtimeConnectionState.Disconnected
                }
                delay(RECONNECT_MS)
            }
        }
    }

    override fun disconnect() {
        connectJob?.cancel()
        connectJob = null
        _connectionState.value = RealtimeConnectionState.Disconnected
    }

    private suspend fun handleServerMessage(raw: String) {
        val message = AgentJson.decodeFromString<WsServerMessage>(raw)
        if (!message.ok) {
            ControlDeskLog.gateway.w { "websocket error: ${message.message}" }
            return
        }
        // Only now, because a computer that refuses the token also opens the socket.
        _connectionState.value = RealtimeConnectionState.Connected
        val event = when (message.type) {
            WsMessageType.APPS -> AgentRealtimeEvent.Apps(
                message.apps.map { RunningApp(it.appName, it.iconBase64, it.isActive, it.isVisible, it.bundlePath) },
            )
            WsMessageType.AUDIO -> message.audio?.let { AgentRealtimeEvent.Audio(it.volumeMuted, it.micMuted) }
            WsMessageType.OBS -> AgentRealtimeEvent.Obs(message.obs?.toState())
            WsMessageType.DECK -> message.deckRevision?.let { AgentRealtimeEvent.DeckChanged(it) }
            else -> null
        }
        event?.let { _events.emit(it) }
    }

    private companion object {
        const val RECONNECT_MS = 500L
        const val SILENCE_MS = 25_000L
    }
}
