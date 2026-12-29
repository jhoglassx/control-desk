package com.controldesk.data

import com.controldesk.data.network.installControlDeskPlugins
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.PairingResult
import com.controldesk.protocol.AgentApiClient
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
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

    @Test
    fun refusalShowsTheReasonGivenByTheAgent() = runTest {
        val client = HttpClient(MockEngine {
            respond("""{"ok":false,"message":"Este navegador não está instalado"}""", HttpStatusCode.InternalServerError)
        }) { installControlDeskPlugins() }
        val error = runCatching { AgentGatewayImpl(AgentApiClient(client)).openBrowser(host, "https://example.com") }
        assertEquals("Este navegador não está instalado", error.exceptionOrNull()?.message)
        client.close()
    }

    @Test
    fun pairingLearnsTheOperatingSystem() = runTest {
        val client = HttpClient(MockEngine { request ->
            val body = if (request.url.encodedPath == "/health") """{"ok":true,"os":"windows"}""" else """{"ok":true,"token":"t"}"""
            respond(body, headers = headersOf(HttpHeaders.ContentType, "application/json"))
        }) { installControlDeskPlugins() }
        assertEquals(PairingResult("t", OsType.WINDOWS), PairHostRemoteImpl(AgentApiClient(client)).pair("localhost", 8741, "123456"))
        client.close()
    }

    @Test
    fun cancellationIsPropagatedWithoutBeingMappedToAgentError() = runTest {
        val cancellation = CancellationException("Host selection changed")
        val client = HttpClient(MockEngine { throw cancellation }) {
            installControlDeskPlugins()
        }
        val gateway = AgentGatewayImpl(AgentApiClient(client))

        try {
            val thrown = runCatching {
                gateway.setVolume(
                    host = PairedHost(
                        id = "host",
                        name = "Mac",
                        host = "localhost",
                        port = 8741,
                        osType = OsType.MACOS,
                        sortOrder = 0,
                        token = "token",
                    ),
                    level = 50,
                    delta = null,
                    mute = null,
                )
            }.exceptionOrNull()

            assertTrue(thrown is CancellationException)
            assertEquals(cancellation.message, thrown?.message)
        } finally {
            client.close()
        }
    }
}
