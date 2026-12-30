package com.controldesk.testing

import com.controldesk.domain.model.ConnectedDevice
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.repository.AgentGateway
import com.controldesk.domain.repository.HostPreferences
import com.controldesk.domain.repository.PairHostRemote
import com.controldesk.domain.repository.PairingResult
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow

class FakeHostPreferences(
    initial: List<PairedHost> = emptyList(),
) : HostPreferences {
    private val hosts = MutableStateFlow(initial)
    override fun observeHosts(): Flow<List<PairedHost>> = hosts.asStateFlow()
    override suspend fun getHosts(): List<PairedHost> = hosts.value
    override suspend fun saveHost(host: PairedHost) {
        hosts.value = hosts.value.filterNot { it.id == host.id } + host
    }
    override suspend fun removeHost(hostId: String) {
        hosts.value = hosts.value.filterNot { it.id == hostId }
    }
}

class FakeAgentGateway : AgentGateway {
    override suspend fun loadDevices(host: PairedHost): List<ConnectedDevice> = emptyList()
    override suspend fun loadInstalledApps(host: PairedHost): List<PinnedAppShortcut> = emptyList()
    override suspend fun browseMacFiles(host: PairedHost, path: String?, extensions: List<String>): MacFileListing =
        MacFileListing(path = path ?: "/Users/test", parentPath = null)
}

class FakePairHostRemote(
    var token: String = "token-1",
    var osType: OsType? = null,
    var failWith: Throwable? = null,
) : PairHostRemote {
    override suspend fun pair(host: String, port: Int, pin: String): PairingResult {
        failWith?.let { throw it }
        return PairingResult(token, osType)
    }
}
