package com.controldesk.domain.repository

import com.controldesk.domain.model.AudioState
import com.controldesk.domain.model.GridButton
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RunningApp
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.model.MacFileListing
import kotlinx.coroutines.flow.Flow

data class DiscoveredAgent(val name: String, val host: String, val port: Int)

interface AgentDiscovery {
    fun start(onChanged: (List<DiscoveredAgent>) -> Unit): AutoCloseable
}

interface HostPreferences {
    fun observeHosts(): Flow<List<PairedHost>>
    suspend fun getHosts(): List<PairedHost>
    suspend fun saveHost(host: PairedHost)
    suspend fun removeHost(hostId: String)
}

interface AgentGateway {
    suspend fun loadDevices(host: PairedHost): com.controldesk.domain.model.DeviceCatalog =
        throw com.controldesk.domain.error.ControlDeskError.Generic("Atualize o agente para listar dispositivos.")
    suspend fun executeDeviceCommand(host: PairedHost, command: com.controldesk.domain.model.DeviceCommand): com.controldesk.domain.model.ConnectedDevice =
        throw com.controldesk.domain.error.ControlDeskError.Generic("Atualize o agente para controlar dispositivos.")
    suspend fun fetchHealth(host: PairedHost): Boolean?
    suspend fun loadRunningApps(host: PairedHost, includeIcons: Boolean): List<RunningApp>
    suspend fun loadInstalledApps(host: PairedHost): List<PinnedAppShortcut>
    suspend fun browseMacFiles(host: PairedHost, path: String? = null, extensions: List<String> = emptyList()): MacFileListing
    suspend fun fetchAudio(host: PairedHost): AudioState
    suspend fun launchApp(host: PairedHost, button: GridButton): List<RunningApp>
    suspend fun closeApp(host: PairedHost, button: GridButton): List<RunningApp>
    suspend fun switchBrowserTab(host: PairedHost, button: GridButton): List<RunningApp>
    suspend fun openBrowser(host: PairedHost, url: String)
    suspend fun closeBrowser(host: PairedHost)
    suspend fun setVolume(host: PairedHost, level: Int? = null, delta: Int? = null, mute: Boolean? = null)
    suspend fun setMic(host: PairedHost, mute: Boolean? = null, toggle: Boolean = false, level: Int? = null)
}

/** [osType] is null when the agent does not say which system it runs on. */
data class PairingResult(val token: String, val osType: OsType? = null)

interface PairHostRemote {
    suspend fun pair(host: String, port: Int, pin: String): PairingResult
}

interface RunningAppIconCache {
    suspend fun load(): Map<String, String>
    suspend fun putIfAbsent(buttonId: String, base64: String)
    suspend fun replace(buttonId: String, base64: String) = putIfAbsent(buttonId, base64)
    fun peek(buttonId: String): String?
}
