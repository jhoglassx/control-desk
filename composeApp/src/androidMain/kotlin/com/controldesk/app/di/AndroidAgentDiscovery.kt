package com.controldesk.app.di

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import com.controldesk.domain.repository.AgentDiscovery
import com.controldesk.domain.repository.DiscoveredAgent
import java.net.Inet4Address
import java.util.concurrent.atomic.AtomicBoolean

class AndroidAgentDiscovery(context: Context) : AgentDiscovery {
    private val appContext = context.applicationContext

    @Suppress("DEPRECATION")
    override fun start(onChanged: (List<DiscoveredAgent>) -> Unit): AutoCloseable {
        val manager = appContext.getSystemService(Context.NSD_SERVICE) as NsdManager
        val wifi = appContext.applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val multicastLock = wifi.createMulticastLock("control-desk-mdns").apply {
            setReferenceCounted(false)
            acquire()
        }
        val active = AtomicBoolean(true)
        val retries = Handler(Looper.getMainLooper())
        val found = linkedMapOf<String, DiscoveredAgent>()
        val discoveryListener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit
            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                if (active.compareAndSet(true, false)) {
                    runCatching { manager.stopServiceDiscovery(this) }
                    if (multicastLock.isHeld) multicastLock.release()
                }
            }
            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
            override fun onDiscoveryStopped(serviceType: String) = Unit
            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                if (found.remove(serviceInfo.serviceName) != null) onChanged(found.values.toList())
            }
            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                if (!serviceInfo.serviceType.trimEnd('.').equals(SERVICE_TYPE.trimEnd('.'), ignoreCase = true)) return
                resolve(serviceInfo, RESOLVE_ATTEMPTS)
            }

            private fun resolve(service: NsdServiceInfo, attempts: Int) {
                manager.resolveService(service, object : NsdManager.ResolveListener {
                    /** Android may refuse to resolve two computers at once. */
                    override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {
                        if (attempts > 1) retries.postDelayed({ if (active.get()) resolve(service, attempts - 1) }, RETRY_MS)
                    }
                    override fun onServiceResolved(info: NsdServiceInfo) {
                        if (!active.get()) return
                        val address = ipv4(info) ?: return
                        found[info.serviceName] = DiscoveredAgent(
                            name = info.serviceName.removePrefix("ControlDesk-").ifBlank { info.serviceName },
                            host = address,
                            port = info.port,
                        )
                        onChanged(found.values.toList())
                    }
                })
            }
        }
        manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discoveryListener)
        return AutoCloseable {
            if (active.getAndSet(false)) runCatching { manager.stopServiceDiscovery(discoveryListener) }
            if (multicastLock.isHeld) runCatching { multicastLock.release() }
        }
    }

    /** The agent listens on IPv4 only, and a name may resolve to both kinds of address. */
    @Suppress("DEPRECATION")
    private fun ipv4(info: NsdServiceInfo): String? {
        val addresses = if (Build.VERSION.SDK_INT >= 34) info.hostAddresses else listOfNotNull(info.host)
        return addresses.firstOrNull { it is Inet4Address }?.hostAddress
    }

    private companion object {
        const val RESOLVE_ATTEMPTS = 6
        const val RETRY_MS = 500L
        const val SERVICE_TYPE = "_controldesk._tcp."
    }
}
