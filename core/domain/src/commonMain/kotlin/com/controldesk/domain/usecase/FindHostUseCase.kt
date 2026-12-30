package com.controldesk.domain.usecase

import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.AgentDiscovery
import com.controldesk.domain.repository.DiscoveredAgent
import com.controldesk.domain.repository.HostPreferences
import com.controldesk.domain.repository.PairHostRemote
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withTimeoutOrNull

/** Looks on the network for a paired computer whose address changed, and saves the new one. */
class FindHostUseCase(
    private val discovery: AgentDiscovery,
    private val remote: PairHostRemote,
    private val preferences: HostPreferences,
) {
    suspend operator fun invoke(host: PairedHost) {
        val found = Channel<DiscoveredAgent>(Channel.UNLIMITED)
        val search = runCatching { discovery.start { agents -> agents.forEach { found.trySend(it) } } }.getOrNull() ?: return
        val agent = try {
            withTimeoutOrNull(WINDOW_MS) { find(host, found) }
        } finally {
            search.close()
        } ?: return
        // The user may have removed it meanwhile.
        val saved = preferences.getHosts().find { it.id == host.id && it.token == host.token } ?: return
        preferences.saveHost(saved.copy(host = agent.host, port = agent.port))
    }

    private suspend fun find(host: PairedHost, found: Channel<DiscoveredAgent>): DiscoveredAgent {
        val asked = mutableSetOf(host.host to host.port)
        while (true) {
            val agent = found.receive()
            if (asked.add(agent.host to agent.port) && remote.recognize(listOf(host), agent.host, agent.port) != null) return agent
        }
    }

    private companion object {
        const val WINDOW_MS = 8_000L
    }
}
