package com.controldesk.domain.repository

import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.LocalDeck
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.SharedDeck

interface DeckRepository {
    /** Last profiles received from the computer, to show the deck while it does not answer. */
    fun cachedShared(host: PairedHost): SharedDeck

    /** Null when the agent on that computer is too old to keep profiles. */
    suspend fun loadShared(host: PairedHost): SharedDeck?
    suspend fun saveShared(host: PairedHost, deck: SharedDeck): SharedDeck
    fun loadLocal(host: PairedHost): LocalDeck
    fun saveLocal(host: PairedHost, deck: LocalDeck)
    /** Scenes and sources to choose from; fails with the reason when OBS cannot be reached. */
    suspend fun loadObs(host: PairedHost): ObsState
    suspend fun run(host: PairedHost, actions: List<DeckAction>)

    /** Keys of this phone, by [com.controldesk.domain.model.DeckNext.id], whose next tap is the alternate one. */
    fun loadAlternated(host: PairedHost): Set<String>
    fun saveAlternated(host: PairedHost, ids: Set<String>)
}
