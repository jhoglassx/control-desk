package com.controldesk.data

import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.ConnectedDevice
import com.controldesk.domain.model.DeviceKind
import com.controldesk.domain.model.MacFileEntry
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.repository.AgentGateway
import com.controldesk.protocol.AgentApiClient
import com.controldesk.protocol.BrowseFilesRequest

class AgentGatewayImpl(
    private val api: AgentApiClient,
) : AgentGateway {

    override suspend fun loadDevices(host: PairedHost): List<ConnectedDevice> = mapErrors {
        requireToken(host)
        api.devices(host.baseUrl(), host.token).devices.mapNotNull { info ->
            DeviceKind.entries.find { it.name == info.kind }?.let { ConnectedDevice(info.id, info.name, it) }
        }
    }

    override suspend fun loadInstalledApps(host: PairedHost): List<PinnedAppShortcut> = mapErrors {
        requireToken(host)
        api.installedApps(host.baseUrl(), host.token).apps.map { app ->
            PinnedAppShortcut(
                id = app.bundlePath,
                name = app.name,
                bundlePath = app.bundlePath,
                iconBase64 = app.iconBase64,
            )
        }
    }

    override suspend fun browseMacFiles(host: PairedHost, path: String?, extensions: List<String>): MacFileListing = mapErrors {
        requireToken(host)
        val result = api.browseFiles(host.baseUrl(), host.token, BrowseFilesRequest(path, extensions))
        MacFileListing(
            path = result.path,
            parentPath = result.parentPath,
            entries = result.entries.map { MacFileEntry(it.name, it.path, it.isDirectory) },
        )
    }

    private fun requireToken(host: PairedHost) {
        if (host.token.isBlank()) throw ControlDeskError.Unauthorized()
    }
}
