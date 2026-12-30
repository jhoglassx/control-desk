package com.controldesk.data

import com.controldesk.data.network.installControlDeskPlugins
import com.controldesk.domain.model.ConnectedDevice
import com.controldesk.domain.model.DeviceKind
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.PairingResult
import com.controldesk.protocol.AgentApiClient
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandler
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AgentGatewayImplTest {
    private val host = PairedHost("host", "PC", "localhost", 8741, OsType.WINDOWS, 0, "token")
    private val json = headersOf(HttpHeaders.ContentType, "application/json")

    private fun api(answer: MockRequestHandler) = AgentApiClient(HttpClient(MockEngine(answer)) { installControlDeskPlugins() })

    @Test
    fun refusalShowsTheReasonGivenByTheAgent() = runTest {
        val api = api { respond("""{"ok":false,"message":"A pasta não existe"}""", HttpStatusCode.InternalServerError) }
        val error = runCatching { AgentGatewayImpl(api).browseMacFiles(host) }
        assertEquals("A pasta não existe", error.exceptionOrNull()?.message)
    }

    @Test
    fun listsOnlyKnownAudioDevices() = runTest {
        val api = api { request ->
            assertEquals("Bearer token", request.headers[HttpHeaders.Authorization])
            respond(
                """{"devices":[{"id":"1","name":"Mic","kind":"AUDIO_INPUT","muted":false},{"id":"2","name":"Webcam","kind":"CAMERA"}]}""",
                headers = json,
            )
        }
        assertEquals(listOf(ConnectedDevice("1", "Mic", DeviceKind.AUDIO_INPUT)), AgentGatewayImpl(api).loadDevices(host))
    }

    @Test
    fun pairingLearnsTheOperatingSystem() = runTest {
        val api = api { request ->
            val body = if (request.url.encodedPath == "/health") """{"ok":true,"os":"windows"}""" else """{"ok":true,"token":"t"}"""
            respond(body, headers = json)
        }
        assertEquals(PairingResult("t", OsType.WINDOWS), PairHostRemoteImpl(api).pair("localhost", 8741, "123456"))
    }

    @Test
    fun cancellationIsPropagatedWithoutBeingMappedToAgentError() = runTest {
        val cancellation = CancellationException("Host selection changed")
        val thrown = runCatching { AgentGatewayImpl(api { throw cancellation }).loadInstalledApps(host) }.exceptionOrNull()
        assertTrue(thrown is CancellationException)
        assertEquals(cancellation.message, thrown.message)
    }
}
