package com.controldesk.domain.repository

import com.controldesk.domain.model.ConnectedDevice
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.PinnedAppShortcut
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
    suspend fun loadDevices(host: PairedHost): List<ConnectedDevice>
    suspend fun loadInstalledApps(host: PairedHost): List<PinnedAppShortcut>
    suspend fun browseMacFiles(host: PairedHost, path: String? = null, extensions: List<String> = emptyList()): MacFileListing
}

/** [osType] is null when the agent does not say which system it runs on. */
data class PairingResult(val token: String, val osType: OsType? = null)

interface PairHostRemote {
    suspend fun pair(host: String, port: Int, pin: String): PairingResult

    /** Which of [hosts] answers at this address, or null. Reveals no token, so any address may be asked. */
    suspend fun recognize(hosts: List<PairedHost>, host: String, port: Int): PairedHost?
}
