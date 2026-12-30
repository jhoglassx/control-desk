package com.controldesk.protocol

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.timeout
import io.ktor.client.request.bearerAuth
import io.ktor.client.request.get
import io.ktor.client.request.parameter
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

    suspend fun deviceAction(baseUrl: String, token: String, request: DeviceActionRequest): DeviceActionResponse =
        httpClient.post("$baseUrl/devices/actions") {
            bearerAuth(token)
            timeout {
                requestTimeoutMillis = 95_000
                socketTimeoutMillis = 95_000
            }
            contentType(ContentType.Application.Json)
            setBody(request)
        }.body()

    suspend fun health(baseUrl: String): HealthResponse =
        httpClient.get("$baseUrl/health").body()

    suspend fun pair(baseUrl: String, pin: String): PairResponse =
        httpClient.post("$baseUrl/pair") {
            contentType(ContentType.Application.Json)
            setBody(PairRequest(pin))
        }.body()

    suspend fun runningApps(baseUrl: String, token: String, includeIcons: Boolean): RunningAppsResponse =
        httpClient.get("$baseUrl/apps/running") {
            bearerAuth(token)
            parameter("icons", if (includeIcons) 1 else 0)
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

    suspend fun launchApp(baseUrl: String, token: String, request: AppLaunchRequest): ActionAck =
        httpClient.post("$baseUrl/apps/launch") {
            timeout { requestTimeoutMillis = APP_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }.body()

    suspend fun closeApp(baseUrl: String, token: String, request: AppCloseRequest): ActionAck =
        httpClient.post("$baseUrl/apps/close") {
            timeout { requestTimeoutMillis = APP_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }.body()

    suspend fun openBrowser(baseUrl: String, token: String, request: BrowserOpenRequest) {
        httpClient.post("$baseUrl/browser/open") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
    }

    suspend fun closeBrowser(baseUrl: String, token: String, request: BrowserCloseRequest = BrowserCloseRequest()) {
        httpClient.post("$baseUrl/browser/close") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
    }

    suspend fun switchBrowserTab(baseUrl: String, token: String, request: BrowserTabSwitchRequest): ActionAck =
        httpClient.post("$baseUrl/browser/tabs/switch") {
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
            timeout { requestTimeoutMillis = APP_TIMEOUT_MS }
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

    suspend fun audio(baseUrl: String, token: String): AudioResponse =
        httpClient.get("$baseUrl/system/audio") {
            timeout { requestTimeoutMillis = 800 }
            bearerAuth(token)
        }.body()

    suspend fun setVolume(baseUrl: String, token: String, request: VolumeRequest) {
        httpClient.post("$baseUrl/system/volume") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
    }

    suspend fun setMic(baseUrl: String, token: String, request: MicRequest) {
        httpClient.post("$baseUrl/system/mic") {
            timeout { requestTimeoutMillis = COMMAND_TIMEOUT_MS }
            bearerAuth(token)
            contentType(ContentType.Application.Json)
            setBody(request)
        }
    }
}

private const val COMMAND_TIMEOUT_MS = 2_500L

/** Opening an application that is not running can take several seconds. */
private const val APP_TIMEOUT_MS = 10_000L

fun agentBaseUrl(host: String, port: Int): String = "http://$host:$port"
