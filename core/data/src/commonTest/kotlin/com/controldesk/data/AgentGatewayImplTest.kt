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
import io.ktor.client.engine.mock.toByteArray
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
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
    fun recognizesAComputerWithoutRevealingTheToken() = runTest {
        val other = host.copy(id = "other", token = "other")
        val api = api { request ->
            val body = request.body.toByteArray().decodeToString()
            assertNull(request.headers[HttpHeaders.Authorization])
            assertFalse("token" in body || "token" in request.url.toString())
            val nonce = body.substringAfter("nonce\":\"").substringBefore('"')
            respond("""{"proofs":["00","${proofOf("token", nonce)}"]}""", headers = json)
        }
        val remote = PairHostRemoteImpl(api)
        assertEquals(host, remote.recognize(listOf(other, host), "new", 1))
        assertNull(remote.recognize(listOf(other), "new", 1))
    }

    @Test
    fun anAgentTooOldToIdentifyItselfIsNotRecognized() = runTest {
        val api = api { respond("""{"ok":false,"message":"Not found"}""", HttpStatusCode.NotFound) }
        assertNull(PairHostRemoteImpl(api).recognize(listOf(host), "new", 1))
    }

    /** RFC 4231, test case 2, and the value the agent's own test expects from the hash of a token. */
    @Test
    fun proofUsesStandardAlgorithms() {
        assertEquals(
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            hmacSha256("Jefe".encodeToByteArray(), "what do ya want for nothing?".encodeToByteArray()).toHexString(),
        )
        assertEquals(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            sha256("abc".encodeToByteArray()).toHexString(),
        )
    }

    @Test
    fun cancellationIsPropagatedWithoutBeingMappedToAgentError() = runTest {
        val cancellation = CancellationException("Host selection changed")
        val thrown = runCatching { AgentGatewayImpl(api { throw cancellation }).loadInstalledApps(host) }.exceptionOrNull()
        assertTrue(thrown is CancellationException)
        assertEquals(cancellation.message, thrown.message)
    }
}
