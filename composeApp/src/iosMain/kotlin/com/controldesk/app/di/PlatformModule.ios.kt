package com.controldesk.app.di

import com.controldesk.data.network.installControlDeskPlugins
import com.controldesk.data.storage.FileStore
import com.controldesk.domain.repository.AgentDiscovery
import com.controldesk.domain.repository.DeckAlarm
import io.ktor.client.HttpClient
import io.ktor.client.engine.darwin.Darwin
import org.koin.core.module.Module
import org.koin.dsl.module

actual fun platformModule(): Module = module {
    single<FileStore> { IosFileStore() }
    single<DeckAlarm> { IosDeckAlarm() }
    single<AgentDiscovery> {
        object : AgentDiscovery {
            // Each search needs its own, because two can run at the same time.
            override fun start(onChanged: (List<com.controldesk.domain.repository.DiscoveredAgent>) -> Unit): AutoCloseable =
                IosAgentDiscovery().start(onChanged)
        }
    }
    single { HttpClient(Darwin) { installControlDeskPlugins() } }
}
