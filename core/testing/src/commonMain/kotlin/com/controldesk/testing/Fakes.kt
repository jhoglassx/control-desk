package com.controldesk.testing

import com.controldesk.domain.model.AudioState
import com.controldesk.domain.model.GridButton
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RunningApp
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.OsType
import com.controldesk.domain.repository.AgentGateway
import com.controldesk.domain.repository.HostPreferences
import com.controldesk.domain.repository.PairHostRemote
import com.controldesk.domain.repository.PairingResult
import com.controldesk.domain.repository.RunningAppIconCache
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

class FakeAgentGateway(
    var apps: List<RunningApp> = emptyList(),
    var appsByHost: Map<String, List<RunningApp>> = emptyMap(),
    var audio: AudioState = AudioState(),
    var failWith: Throwable? = null,
    var removeOnClose: Boolean = true,
) : AgentGateway {
    var devices = com.controldesk.domain.model.DeviceCatalog()
    var deviceCommandGate: kotlinx.coroutines.CompletableDeferred<Unit>? = null
    val deviceCommands = mutableListOf<com.controldesk.domain.model.DeviceCommand>()
    override suspend fun loadDevices(host: PairedHost) = result(devices)
    override suspend fun executeDeviceCommand(host: PairedHost, command: com.controldesk.domain.model.DeviceCommand): com.controldesk.domain.model.ConnectedDevice {
        result(Unit)
        deviceCommands += command
        deviceCommandGate?.await()
        val device = devices.devices.single { it.id == command.deviceId }
        val updated = when (command.action) {
            com.controldesk.domain.model.DeviceCapability.SET_ENABLED -> device.copy(enabled = command.booleanValue)
            com.controldesk.domain.model.DeviceCapability.SET_MUTED -> device.copy(muted = command.booleanValue)
            com.controldesk.domain.model.DeviceCapability.SET_LEVEL -> device.copy(level = command.level)
            com.controldesk.domain.model.DeviceCapability.SET_DEFAULT -> device.copy(isDefault = true)
            com.controldesk.domain.model.DeviceCapability.REQUEST_CAMERA_ACCESS -> device.copy(settings = device.settings + ("authorization" to "authorized"))
            else -> {
                val action = command.action.name
                val key = when {
                    action.startsWith("FOCUS_") -> "focusMode"
                    action.startsWith("EXPOSURE_") -> "exposureMode"
                    else -> "whiteBalanceMode"
                }
                device.copy(settings = device.settings + (key to action.substringAfterLast('_').lowercase()))
            }
        }
        devices = devices.copy(devices = devices.devices.map { if (it.id == updated.id) updated else it })
        return updated
    }
    var runningAppsLoadCount = 0
    val launched = mutableListOf<GridButton>()
    val openedUrls = mutableListOf<String>()
    val closed = mutableListOf<GridButton>()
    val volumes = mutableListOf<Triple<Int?, Int?, Boolean?>>()
    val mics = mutableListOf<Triple<Boolean?, Boolean, Int?>>()

    private fun <T> result(value: T): T {
        failWith?.let { throw it }
        return value
    }

    override suspend fun loadRunningApps(host: PairedHost, includeIcons: Boolean): List<RunningApp> {
        runningAppsLoadCount += 1
        return result(appsByHost[host.id] ?: apps)
    }
    override suspend fun loadInstalledApps(host: PairedHost): List<PinnedAppShortcut> = result(emptyList())
    override suspend fun browseMacFiles(host: PairedHost, path: String?, extensions: List<String>): MacFileListing =
        result(MacFileListing(path = path ?: "/Users/test", parentPath = null))

    override suspend fun fetchHealth(host: PairedHost): Boolean? = result(true)
    override suspend fun fetchAudio(host: PairedHost): AudioState = result(audio)
    override suspend fun launchApp(host: PairedHost, button: GridButton): List<RunningApp> {
        result(Unit)
        launched += button
        return appsByHost[host.id] ?: apps
    }
    override suspend fun closeApp(host: PairedHost, button: GridButton): List<RunningApp> {
        result(Unit)
        closed += button
        if (!removeOnClose) return appsByHost[host.id] ?: apps
        val target = button.payload["target"] ?: return appsByHost[host.id] ?: apps
        apps = apps.filterNot { it.appName.equals(target, ignoreCase = true) }
        return appsByHost[host.id] ?: apps
    }
    override suspend fun switchBrowserTab(host: PairedHost, button: GridButton): List<RunningApp> {
        result(Unit)
        launched += button
        return appsByHost[host.id] ?: apps
    }
    override suspend fun openBrowser(host: PairedHost, url: String) { result(Unit); openedUrls += url }
    override suspend fun closeBrowser(host: PairedHost) { result(Unit) }
    override suspend fun setVolume(host: PairedHost, level: Int?, delta: Int?, mute: Boolean?) {
        result(Unit)
        volumes += Triple(level, delta, mute)
    }
    override suspend fun setMic(host: PairedHost, mute: Boolean?, toggle: Boolean, level: Int?) {
        result(Unit)
        mics += Triple(mute, toggle, level)
    }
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

class FakeIconCache : RunningAppIconCache {
    private val icons = mutableMapOf<String, String>()
    override suspend fun load(): Map<String, String> = icons.toMap()
    override suspend fun putIfAbsent(buttonId: String, base64: String) {
        if (buttonId !in icons) icons[buttonId] = base64
    }
    override suspend fun replace(buttonId: String, base64: String) {
        icons[buttonId] = base64
    }
    override fun peek(buttonId: String): String? = icons[buttonId]
}
