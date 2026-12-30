package com.controldesk.data

import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.PairedHost
import com.controldesk.logging.ControlDeskLog
import com.controldesk.protocol.AgentJson
import com.controldesk.protocol.agentBaseUrl
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.ResponseException
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpStatusCode
import io.ktor.util.network.UnresolvedAddressException
import kotlinx.coroutines.CancellationException
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

internal fun PairedHost.baseUrl(): String = agentBaseUrl(host, port)

/** The agent explains refusals in Portuguese, e.g. a browser that is not installed. */
internal suspend fun agentMessage(error: ResponseException): String? = runCatching {
    AgentJson.parseToJsonElement(error.response.bodyAsText())
        .jsonObject["message"]?.jsonPrimitive?.content?.takeIf { it.isNotBlank() }
}.getOrNull()

/** Turns network and agent failures into messages the user can read. */
internal suspend inline fun <T> mapErrors(block: () -> T): T {
    try {
        return block()
    } catch (error: ControlDeskError) {
        throw error
    } catch (error: ResponseException) {
        if (error.response.status == HttpStatusCode.Unauthorized) {
            throw ControlDeskError.Unauthorized()
        }
        throw ControlDeskError.Generic(agentMessage(error) ?: "Erro do agente (${error.response.status.value})")
    } catch (error: CancellationException) {
        // Host changes and screen refreshes intentionally cancel stale requests.
        // Preserve structured concurrency and avoid reporting them as agent failures.
        throw error
    } catch (error: Throwable) {
        if (error !is ControlDeskError) {
            ControlDeskLog.gateway.e(error) { "agent request failed: ${error.message}" }
        }
        if (isOffline(error) || isUnauthorizedBody(error)) {
            if (isUnauthorizedBody(error)) throw ControlDeskError.Unauthorized()
            throw ControlDeskError.Offline()
        }
        throw ControlDeskError.Generic(error.message ?: "Erro inesperado")
    }
}

internal fun isUnauthorizedBody(error: Throwable): Boolean {
    val text = error.message.orEmpty()
    return text.contains("401") && (
        text.contains("Unauthorized", ignoreCase = true) ||
            text.contains("NoTransformationFound", ignoreCase = true)
        )
}

internal fun isOffline(error: Throwable): Boolean {
    var current: Throwable? = error
    while (current != null) {
        if (current is HttpRequestTimeoutException ||
            current is UnresolvedAddressException ||
            current::class.simpleName?.contains("Connect", ignoreCase = true) == true ||
            current::class.simpleName?.contains("IOException", ignoreCase = true) == true ||
            current::class.simpleName == "SocketException" // the phone changed networks or came back from sleep
        ) {
            return true
        }
        current = current.cause
    }
    return error.message?.contains("Failed to connect", ignoreCase = true) == true ||
        error.message?.contains("Connection refused", ignoreCase = true) == true
}
