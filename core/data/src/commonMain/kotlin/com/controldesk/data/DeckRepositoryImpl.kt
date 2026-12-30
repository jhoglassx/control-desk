package com.controldesk.data

import com.controldesk.data.storage.FileStore
import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckProfile
import com.controldesk.domain.model.LocalDeck
import com.controldesk.domain.model.ObsInput
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.SharedDeck
import com.controldesk.domain.repository.DeckRepository
import com.controldesk.logging.ControlDeskLog
import com.controldesk.protocol.AgentApiClient
import com.controldesk.protocol.DeckDocument
import com.controldesk.protocol.DeckRunRequest
import com.controldesk.protocol.DeckStep
import com.controldesk.protocol.ObsInfo
import io.ktor.client.plugins.ResponseException
import io.ktor.http.HttpStatusCode
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray

internal fun ObsInfo.toState() = ObsState(
    scenes, scene, sources, inputs.map { ObsInput(it.name, it.muted) }, recording, recordingPaused, streaming, virtualCamera,
)

class DeckRepositoryImpl(
    private val api: AgentApiClient,
    private val files: FileStore,
) : DeckRepository {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = false
    }

    override fun cachedShared(host: PairedHost): SharedDeck =
        read(sharedFile(host)) { decode(json.decodeFromString(it)) } ?: SharedDeck()

    override suspend fun loadShared(host: PairedHost): SharedDeck? = mapErrors {
        try {
            keep(host, api.deck(host.baseUrl(), host.token))
        } catch (error: ResponseException) {
            if (error.response.status == HttpStatusCode.NotFound) null else throw error
        }
    }

    override suspend fun saveShared(host: PairedHost, deck: SharedDeck): SharedDeck = mapErrors {
        val profiles = json.encodeToJsonElement(profileList, deck.profiles).jsonArray
        keep(host, api.saveDeck(host.baseUrl(), host.token, DeckDocument(deck.revision, profiles)))
    }

    override fun loadLocal(host: PairedHost): LocalDeck =
        read(localFile(host)) { json.decodeFromString<LocalDeck>(it) } ?: LocalDeck()

    override fun saveLocal(host: PairedHost, deck: LocalDeck) =
        files.writeText(localFile(host), json.encodeToString(LocalDeck.serializer(), deck))

    override fun loadAlternated(host: PairedHost): Set<String> =
        read(alternatedFile(host)) { json.decodeFromString<Set<String>>(it) }.orEmpty()

    override fun saveAlternated(host: PairedHost, ids: Set<String>) = files.writeText(alternatedFile(host), json.encodeToString(ids))

    override suspend fun loadObs(host: PairedHost): ObsState = mapErrors {
        try {
            api.obs(host.baseUrl(), host.token).toState()
        } catch (error: ResponseException) {
            if (error.response.status != HttpStatusCode.NotFound) throw error
            throw ControlDeskError.Generic("Atualize o Control Desk no computador para usar o OBS.")
        }
    }

    override suspend fun run(host: PairedHost, actions: List<DeckAction>) = mapErrors {
        if (host.token.isBlank()) throw ControlDeskError.Unauthorized()
        val steps = actions.map { DeckStep(it.type, it.value, if (it.type == DeckActionType.CLOSE) it.label else it.extra) }
        try {
            api.runDeck(host.baseUrl(), host.token, DeckRunRequest(steps))
        } catch (error: ResponseException) {
            if (error.response.status != HttpStatusCode.NotFound) throw error
            throw ControlDeskError.Generic("Atualize o Control Desk no computador para usar o deck.")
        }
    }

    private fun decode(document: DeckDocument) =
        SharedDeck(document.revision, json.decodeFromJsonElement(profileList, document.profiles))

    private fun keep(host: PairedHost, document: DeckDocument): SharedDeck {
        val deck = decode(document)
        files.writeText(sharedFile(host), json.encodeToString(DeckDocument.serializer(), document))
        return deck
    }

    /** A damaged file is kept aside, so saving afterwards does not destroy it. */
    private fun <T> read(name: String, decode: (String) -> T): T? {
        val raw = files.readText(name) ?: return null
        return runCatching { decode(raw) }.onFailure {
            ControlDeskLog.gateway.e { "Deck file is invalid; a copy was kept." }
            files.writeText("$name.invalid", raw)
        }.getOrNull()
    }

    private fun name(host: PairedHost) = host.id.map { if (it.isLetterOrDigit()) it else '_' }.joinToString("")
    private fun sharedFile(host: PairedHost) = "deck_shared_${name(host)}.json"
    private fun alternatedFile(host: PairedHost) = "deck_alternated_${name(host)}.json"
    private fun localFile(host: PairedHost) = "deck_local_${name(host)}.json"

    private companion object {
        val profileList = kotlinx.serialization.builtins.ListSerializer(DeckProfile.serializer())
    }
}
