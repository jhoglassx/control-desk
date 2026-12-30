package com.controldesk.data

import com.controldesk.data.network.installControlDeskPlugins
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RealtimeConnectionState
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.net.ServerSocket
import java.net.Socket
import java.security.MessageDigest
import java.util.Base64
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AgentRealtimeLifecycleTest {
    private fun accept(server: ServerSocket): Socket = server.accept().apply {
        soTimeout = 5_000
        val lines = getInputStream().bufferedReader().let { reader -> generateSequence { reader.readLine() }.takeWhile { it.isNotEmpty() }.toList() }
        val key = lines.first { it.startsWith("Sec-WebSocket-Key:", ignoreCase = true) }.substringAfter(':').trim()
        val digest = MessageDigest.getInstance("SHA-1").digest((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").toByteArray())
        val reply = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" +
            "Sec-WebSocket-Accept: ${Base64.getEncoder().encodeToString(digest)}\r\n\r\n"
        getOutputStream().apply { write(reply.toByteArray()); flush() }
    }

    private fun Socket.say(text: String) =
        getOutputStream().run { write(byteArrayOf(0x81.toByte(), text.length.toByte()) + text.toByteArray()); flush() }

    /** The first thing a silent phone sends must be a close frame (or the end of the connection). */
    private fun waitUntilClosed(socket: Socket) {
        val first = try {
            socket.getInputStream().read()
        } catch (error: java.net.SocketTimeoutException) {
            throw AssertionError("socket left open", error)
        }
        assertTrue(first == CLOSE_FRAME || first == -1, "unexpected frame $first")
        socket.close()
    }

    @Test
    fun changingHostAndDisconnectingCloseTheSocket() = runBlocking {
        val http = HttpClient(OkHttp) { installControlDeskPlugins() }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        ServerSocket(0).use { server ->
            val host = PairedHost("h", "PC", "127.0.0.1", server.localPort, OsType.LINUX, 0, "token")
            val client = AgentRealtimeClient(http)
            suspend fun connected() = withTimeout(5_000) { client.connectionState.first { it == RealtimeConnectionState.Connected } }

            client.connect(host, scope)
            val first = accept(server)
            first.say(ALIVE)
            connected()
            client.connect(host, scope)
            waitUntilClosed(first)
            val second = accept(server)
            second.say(ALIVE)
            connected()
            client.disconnect()
            waitUntilClosed(second)
            assertEquals(RealtimeConnectionState.Disconnected, client.connectionState.value)
        }
        scope.cancel()
        http.close()
    }

    @Test
    fun aComputerThatRefusesTheTokenIsNotConnected() = runBlocking {
        val http = HttpClient(OkHttp) { installControlDeskPlugins() }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        ServerSocket(0).use { server ->
            val client = AgentRealtimeClient(http)
            client.connect(PairedHost("h", "PC", "127.0.0.1", server.localPort, OsType.LINUX, 0, "token"), scope)
            accept(server).say("""{"type":"error","ok":false}""")
            Thread.sleep(300)
            assertEquals(RealtimeConnectionState.Connecting, client.connectionState.value)
            client.disconnect()
        }
        scope.cancel()
        http.close()
    }

    private companion object {
        const val ALIVE = """{"type":"alive","ok":true}"""
        const val CLOSE_FRAME = 0x88
    }
}
