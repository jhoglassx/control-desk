package com.controldesk.data

import com.controldesk.data.network.installControlDeskPlugins
import com.controldesk.data.storage.MemoryFileStore
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckProfile
import com.controldesk.domain.model.LocalDeck
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.SharedDeck
import com.controldesk.protocol.AgentApiClient
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DeckRepositoryImplTest {
    private val host = PairedHost("10.0.0.2:8741", "PC", "10.0.0.2", 8741, OsType.LINUX, 0, "token")
    private val json = headersOf(HttpHeaders.ContentType, "application/json")

    @Test
    fun profilesSurviveTheRoundTripAndStayAvailableOffline() = runTest {
        var stored = """{"revision":0,"profiles":[]}"""
        var online = true
        val client = HttpClient(MockEngine { request ->
            if (!online) error("Failed to connect")
            if (request.method == HttpMethod.Put) {
                stored = request.body.toByteArray().decodeToString().replace("\"revision\":0", "\"revision\":1")
            }
            respond(stored, headers = json)
        }) { installControlDeskPlugins() }
        val files = MemoryFileStore()
        val repository = DeckRepositoryImpl(AgentApiClient(client), files)
        val profile = DeckProfile.starter()

        assertEquals(1, repository.saveShared(host, SharedDeck(0, listOf(profile))).revision)
        assertEquals(listOf(profile), repository.loadShared(host)?.profiles)
        online = false
        assertTrue(runCatching { repository.loadShared(host) }.isFailure)
        assertEquals(SharedDeck(1, listOf(profile)), DeckRepositoryImpl(AgentApiClient(client), files).cachedShared(host))
        client.close()
    }

    @Test
    fun anOlderAgentLeavesOnlyLocalProfiles() = runTest {
        val client = HttpClient(MockEngine { respond("", HttpStatusCode.NotFound) }) { installControlDeskPlugins() }
        val files = MemoryFileStore()
        val repository = DeckRepositoryImpl(AgentApiClient(client), files)
        assertNull(repository.loadShared(host))
        val error = runCatching { repository.run(host, listOf(DeckAction("volume", "+5"))) }.exceptionOrNull()
        assertTrue(error?.message.orEmpty().startsWith("Atualize o Control Desk"))
        val local = LocalDeck("p", listOf(DeckProfile.starter()))
        repository.saveLocal(host, local)
        assertEquals(local, repository.loadLocal(host))
        client.close()
    }

    @Test
    fun aKeySendsItsStepsInOrder() = runTest {
        var sent = ""
        val client = HttpClient(MockEngine { request ->
            sent = request.body.toByteArray().decodeToString()
            respond("""{"ok":true}""", headers = json)
        }) { installControlDeskPlugins() }
        DeckRepositoryImpl(AgentApiClient(client), MemoryFileStore())
            .run(host, listOf(DeckAction("open", "/apps/Mail", label = "Mail"), DeckAction("delay", "200")))
        assertEquals(
            """{"actions":[{"type":"open","value":"/apps/Mail","extra":""},{"type":"delay","value":"200","extra":""}]}""",
            sent,
        )
        client.close()
    }

    @Test
    fun obsStateIsReadAndItsTargetsAreSentUnchanged() = runTest {
        var sent = ""
        var status = HttpStatusCode.OK
        val client = HttpClient(MockEngine { request ->
            sent = request.body.toByteArray().decodeToString()
            respond("""{"scenes":["A "],"scene":"A ","inputs":[{"name":"Mic","muted":true}],"recording":true,"future":1}""", status, json)
        }) { installControlDeskPlugins() }
        val repository = DeckRepositoryImpl(AgentApiClient(client), MemoryFileStore())
        val state = repository.loadObs(host)
        assertEquals("A ", state.scene)
        assertTrue(state.recording && state.inputs.single().muted)
        repository.run(host, listOf(DeckAction("obs", "scene", "A ", label = "A")))
        assertTrue("\"extra\":\"A \"" in sent, sent)
        status = HttpStatusCode.NotFound
        assertTrue(runCatching { repository.loadObs(host) }.exceptionOrNull()?.message.orEmpty().startsWith("Atualize"))
        client.close()
    }
}
