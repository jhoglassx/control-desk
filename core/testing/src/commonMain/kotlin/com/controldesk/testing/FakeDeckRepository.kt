package com.controldesk.testing

import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.LocalDeck
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.SharedDeck
import com.controldesk.domain.repository.DeckRepository
import kotlinx.coroutines.CompletableDeferred

/** Behaves like computers that keep decks and refuse outdated copies. */
class FakeDeckRepository : DeckRepository {
    val computers = mutableMapOf<String, SharedDeck>()
    val phones = mutableMapOf<String, LocalDeck>()
    val alternated = mutableMapOf<String, Set<String>>()
    val ran = mutableListOf<List<DeckAction>>()
    var canShare = true
    var failWith: Throwable? = null
    /** The computer saves, but the phone never hears back. */
    var loseNextAnswer = false
    var saveGate: CompletableDeferred<Unit>? = null
    var loadGate: CompletableDeferred<Unit>? = null
    var runGate: CompletableDeferred<Unit>? = null
    private val cache = mutableMapOf<String, SharedDeck>()

    override fun cachedShared(host: PairedHost) = cache[host.id] ?: SharedDeck()

    override suspend fun loadShared(host: PairedHost): SharedDeck? {
        loadGate?.await()
        failWith?.let { throw it }
        if (!canShare) return null
        return (computers[host.id] ?: SharedDeck()).also { cache[host.id] = it }
    }

    override suspend fun saveShared(host: PairedHost, deck: SharedDeck): SharedDeck {
        saveGate?.await()
        failWith?.let { throw it }
        if (deck.revision != (computers[host.id]?.revision ?: 0L)) throw ControlDeskError.Generic("O deck foi alterado em outro aparelho.")
        return deck.copy(revision = deck.revision + 1).also {
            computers[host.id] = it
            if (loseNextAnswer) {
                loseNextAnswer = false
                throw ControlDeskError.Offline()
            }
            cache[host.id] = it
        }
    }

    override fun loadLocal(host: PairedHost) = phones[host.id] ?: LocalDeck()
    override fun saveLocal(host: PairedHost, deck: LocalDeck) {
        phones[host.id] = deck
    }

    override fun loadAlternated(host: PairedHost) = alternated[host.id].orEmpty()
    override fun saveAlternated(host: PairedHost, ids: Set<String>) {
        alternated[host.id] = ids
    }

    var obs: ObsState? = null
    override suspend fun loadObs(host: PairedHost) = obs ?: throw ControlDeskError.Generic("O OBS está fechado.")

    override suspend fun run(host: PairedHost, actions: List<DeckAction>) {
        runGate?.await()
        failWith?.let { throw it }
        ran += actions
    }
}
