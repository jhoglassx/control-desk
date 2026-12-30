package com.controldesk.app.viewmodel

import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.testing.FakeAgentRealtime
import com.controldesk.testing.FakeHostPreferences
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.TestScope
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

    private fun TestScope.model(preferences: FakeHostPreferences) =
        ConnectionViewModel(preferences, realtime, backgroundScope).also { runCurrent() }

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
