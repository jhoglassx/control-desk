package com.controldesk.protocol

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.timeout
import io.ktor.client.request.bearerAuth
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType

class AgentApiClient(
    private val httpClient: HttpClient,
) {
    suspend fun devices(baseUrl: String, token: String): DeviceCatalogResponse =
        httpClient.get("$baseUrl/devices") {
            bearerAuth(token)
            timeout { requestTimeoutMillis = 20_000 }
        }.body()

    suspend fun health(baseUrl: String): HealthResponse =
        httpClient.get("$baseUrl/health").body()

    suspend fun pair(baseUrl: String, pin: String): PairResponse =
        httpClient.post("$baseUrl/pair") {
            contentType(ContentType.Application.Json)
            setBody(PairRequest(pin))
        }.body()

    suspend fun identify(baseUrl: String, nonce: String): IdentifyResponse =
        httpClient.post("$baseUrl/identify") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            contentType(ContentType.Application.Json)
            setBody(IdentifyRequest(nonce))
        }.body()

    suspend fun installedApps(baseUrl: String, token: String): InstalledAppsResponse =
        httpClient.get("$baseUrl/apps/installed") {
            timeout { requestTimeoutMillis = 20_000 }
            bearerAuth(token)
        }.body()

    suspend fun browseFiles(baseUrl: String, token: String, request: BrowseFilesRequest): BrowseFilesResponse =
        httpClient.post("$baseUrl/files/browse") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }.body()

    suspend fun deck(baseUrl: String, token: String): DeckDocument =
        httpClient.get("$baseUrl/deck") { bearerAuth(token) }.body()

    suspend fun saveDeck(baseUrl: String, token: String, deck: DeckDocument): DeckDocument =
        httpClient.put("$baseUrl/deck") {
            timeout { requestTimeoutMillis = 20_000 }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(deck)
        }.body()

    suspend fun obs(baseUrl: String, token: String): ObsInfo =
        httpClient.get("$baseUrl/obs") {
            timeout { requestTimeoutMillis = OBS_TIMEOUT_MS }
            bearerAuth(token)
        }.body()

    /** One key may hold 30 seconds of pauses besides its actions, and each HTTP request may take 12. */
    suspend fun runDeck(baseUrl: String, token: String, request: DeckRunRequest) {
        httpClient.post("$baseUrl/deck/run") {
            val limit = 60_000L + 12_000 * request.actions.count { it.type == "http" }
            timeout {
                requestTimeoutMillis = limit
                socketTimeoutMillis = limit
            }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
    }
}

private const val COMMAND_TIMEOUT_MS = 2_500L

private const val OBS_TIMEOUT_MS = 10_000L

fun agentBaseUrl(host: String, port: Int): String = "http://$host:$port"
