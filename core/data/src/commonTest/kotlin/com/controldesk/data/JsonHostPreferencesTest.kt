package com.controldesk.data

import com.controldesk.data.storage.FileStore
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFails

class JsonHostPreferencesTest {
    @Test
    fun recoversPreviousHostsWhenWriteWasInterrupted() = runTest {
        val store = InterruptingFileStore()
        val preferences = JsonHostPreferences(store)
        val first = pairedHost("10.0.0.1:8741", 0)
        preferences.saveHost(first)
        store.interruptNextHostsWrite = true

        assertFails { preferences.saveHost(pairedHost("10.0.0.2:8741", 1)) }

        val restarted = JsonHostPreferences(store)
        assertEquals(listOf(first.id), restarted.getHosts().map { it.id })
        assertEquals(store.files[JsonHostPreferences.HOSTS_FILE + ".bak"], store.files[JsonHostPreferences.HOSTS_FILE])
    }

    @Test
    fun readsComputersSavedByTheFirstVersion() = runTest {
        val store = InterruptingFileStore()
        store.files[JsonHostPreferences.HOSTS_FILE] = """{"hosts":[{"id":"10.0.0.1:8741","name":"Mac","host":"10.0.0.1","port":8741,
            "osType":"MACOS","sortOrder":0,"token":"token","buttons":[{"id":"a","label":"b","actionType":"REMOTE_VOLUME"}],
            "appOrder":["terminal"],"controlShortcuts":[{"type":"device"}],"appGridPositions":{"a":7}}]}"""
        val host = JsonHostPreferences(store).getHosts().single()
        assertEquals(PairedHost("10.0.0.1:8741", "Mac", "10.0.0.1", 8741, OsType.MACOS, 0, "token"), host)
    }

    private fun pairedHost(id: String, order: Int) = PairedHost(
        id = id,
        name = "Mac $order",
        host = id.substringBefore(':'),
        port = 8741,
        osType = OsType.MACOS,
        sortOrder = order,
        token = "token-$order",
    )

    private class InterruptingFileStore : FileStore {
        val files = mutableMapOf<String, String>()
        var interruptNextHostsWrite = false

        override fun readText(name: String): String? = files[name]

        override fun writeText(name: String, content: String) {
            if (name == JsonHostPreferences.HOSTS_FILE && interruptNextHostsWrite) {
                interruptNextHostsWrite = false
                files[name] = "{ truncated"
                error("simulated process interruption")
            }
            files[name] = content
        }
    }
}
