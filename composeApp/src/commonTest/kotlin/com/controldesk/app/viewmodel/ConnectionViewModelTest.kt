package com.controldesk.app.viewmodel

import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.DiscoveredAgent
import com.controldesk.domain.usecase.FindHostUseCase
import com.controldesk.testing.FakeAgentDiscovery
import com.controldesk.testing.FakeAgentRealtime
import com.controldesk.testing.FakeHostPreferences
import com.controldesk.testing.FakePairHostRemote
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class ConnectionViewModelTest {
    private val mac = PairedHost("old:8741", "Mac", "old", 8741, OsType.MACOS, 0, "mac")
    private val pc = PairedHost("pc:8741", "PC", "pc", 8741, OsType.WINDOWS, 1, "pc")
    private val realtime = FakeAgentRealtime()
    private val network = FakeAgentDiscovery()
    private val remote = FakePairHostRemote()

    private fun TestScope.model(preferences: FakeHostPreferences) =
        ConnectionViewModel(preferences, realtime, FindHostUseCase(network, remote, preferences), backgroundScope).also { runCurrent() }

    @Test
    fun followsAComputerThatChangedAddress() = runTest {
        realtime.dead += "old"
        remote.computers["stranger"] = setOf("other")
        remote.computers["new"] = setOf("mac", "another phone")
        network.onNetwork = listOf(DiscoveredAgent("Mac", "old", 8741), DiscoveredAgent("Mac", "stranger", 9000), DiscoveredAgent("Mac", "new", 9000))
        val preferences = FakeHostPreferences(listOf(mac, pc))
        val model = model(preferences)
        assertFalse(model.uiState.value.isLost)

        advanceTimeBy(5_000)

        val moved = mac.copy(host = "new", port = 9000)
        assertEquals(setOf(moved, pc), preferences.getHosts().toSet())
        assertEquals(listOf(mac, moved), realtime.connected)
        assertEquals(moved, model.uiState.value.selected)
        assertFalse(model.uiState.value.isLost)
        assertEquals(listOf("stranger", "new"), remote.asked)
        assertEquals(0, network.running)
        advanceTimeBy(600_000)
        assertEquals(1, network.searches)
    }

    @Test
    fun aComputerThatIsOffIsLookedForLessOften() = runTest {
        realtime.dead += "old"
        val model = model(FakeHostPreferences(listOf(mac)))
        advanceTimeBy(5_000)
        assertTrue(model.uiState.value.isLost)
        advanceTimeBy(3_600_000)
        assertTrue(network.searches in 10..60, "${network.searches} searches in an hour")

        realtime.dead.clear()
        realtime.connect(mac, backgroundScope)
        advanceTimeBy(70_000)
        assertFalse(model.uiState.value.isLost)
        assertEquals(0, network.running)
    }

    @Test
    fun aConnectedComputerIsNotLookedFor() = runTest {
        model(FakeHostPreferences(listOf(mac)))
        advanceTimeBy(600_000)
        assertEquals(0, network.searches)
    }

    @Test
    fun selectsAComputerBeforeItIsListed() = runTest {
        val preferences = FakeHostPreferences(listOf(mac))
        val model = model(preferences)
        model.select(pc.id)
        runCurrent()
        assertEquals(mac, model.uiState.value.selected)
        preferences.saveHost(pc)
        runCurrent()
        assertEquals(pc, model.uiState.value.selected)
        preferences.removeHost(pc.id)
        preferences.removeHost(mac.id)
        runCurrent()
        assertNull(model.uiState.value.selected)
    }

    @Test
    fun muteBelongsToTheSelectedComputer() = runTest {
        val model = model(FakeHostPreferences(listOf(mac, pc)))
        realtime.emit(AgentRealtimeEvent.Audio(volumeMuted = true, micMuted = true))
        runCurrent()
        assertTrue(model.uiState.value.volumeMuted && model.uiState.value.micMuted)
        model.select(pc.id)
        runCurrent()
        assertFalse(model.uiState.value.volumeMuted || model.uiState.value.micMuted)
    }
}
