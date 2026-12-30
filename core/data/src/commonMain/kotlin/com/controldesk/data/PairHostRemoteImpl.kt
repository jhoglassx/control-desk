package com.controldesk.data

import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.PairHostRemote
import com.controldesk.domain.repository.PairingResult
import com.controldesk.protocol.AgentApiClient
import com.controldesk.protocol.agentBaseUrl
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.ResponseException
import io.ktor.http.HttpStatusCode
import io.ktor.util.network.UnresolvedAddressException
import kotlinx.coroutines.CancellationException
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

class PairHostRemoteImpl(
    private val api: AgentApiClient,
) : PairHostRemote {
    override suspend fun pair(host: String, port: Int, pin: String): PairingResult {
        val baseUrl = agentBaseUrl(host, port)
        try {
            val system = when (api.health(baseUrl).os?.lowercase()) {
                "macos" -> OsType.MACOS
                "windows" -> OsType.WINDOWS
                "linux" -> OsType.LINUX
                else -> null
            }
            val response = api.pair(baseUrl, pin)
            val token = response.token
            if (!response.ok || token.isNullOrBlank()) {
                throw ControlDeskError.Unauthorized(response.message ?: "PIN inválido")
            }
            return PairingResult(token, system)
        } catch (error: ControlDeskError) {
            throw error
        } catch (error: ResponseException) {
            if (error.response.status == HttpStatusCode.Unauthorized) {
                throw ControlDeskError.Unauthorized("PIN inválido")
            }
            if (error.response.status == HttpStatusCode.TooManyRequests) {
                throw ControlDeskError.Unauthorized("Muitas tentativas. Aguarde 5 minutos antes de tentar novamente.")
            }
            throw ControlDeskError.Generic(error.message ?: "Falha no pareamento")
        } catch (error: Throwable) {
            val offline = error is HttpRequestTimeoutException ||
                error is UnresolvedAddressException ||
                error.message?.contains("Failed to connect", ignoreCase = true) == true ||
                error.message?.contains("Connection refused", ignoreCase = true) == true
            if (offline) throw ControlDeskError.Offline()
            throw ControlDeskError.Generic(error.message ?: "Falha no pareamento")
        }
    }

    @OptIn(ExperimentalUuidApi::class)
    override suspend fun recognize(hosts: List<PairedHost>, host: String, port: Int): PairedHost? {
        val known = hosts.filter { it.token.isNotBlank() }
        if (known.isEmpty()) return null
        val nonce = Uuid.random().toHexString()
        val proofs = try {
            api.identify(agentBaseUrl(host, port), nonce).proofs
        } catch (error: CancellationException) {
            throw error
        } catch (error: Throwable) {
            return null // off, or too old to identify itself
        }
        return known.find { proofOf(it.token, nonce) in proofs }
    }
}
