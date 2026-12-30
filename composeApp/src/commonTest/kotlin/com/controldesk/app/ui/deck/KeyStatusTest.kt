package com.controldesk.app.ui.deck

import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.ObsCommand
import com.controldesk.domain.model.ObsState
import kotlin.test.Test
import kotlin.test.assertEquals

class KeyStatusTest {
    private val record = DeckAction(DeckActionType.OBS, ObsCommand.RECORD)
    private val scene = DeckAction(DeckActionType.OBS, ObsCommand.SCENE, "Jogo")
    private val pause = DeckAction(DeckActionType.DELAY, "10")

    private fun text(key: DeckKey, obs: ObsState?) = keyStatus(key.reportedAction(false), false, false, obs)?.text

    @Test
    fun keysTellWhatObsIsDoing() {
        assertEquals("gravando", text(DeckKey(0, actions = listOf(pause, record)), ObsState(recording = true)))
        assertEquals("gravação pausada", text(DeckKey(0, actions = listOf(record)), ObsState(recording = true, recordingPaused = true)))
        assertEquals("cena atual", text(DeckKey(0, actions = listOf(scene)), ObsState(scene = "Jogo")))
        assertEquals(null, text(DeckKey(0, actions = listOf(scene)), ObsState(scene = "Pausa")))
        assertEquals(null, text(DeckKey(0, actions = listOf(record)), null))
    }

    @Test
    fun aDrawReportsNothingUnlessOnlyOneActionIsLeft() {
        val obs = ObsState(recording = true)
        assertEquals(null, text(DeckKey(0, hold = listOf(record, scene), random = setOf(DeckPress.HOLD)), obs))
        assertEquals("gravando", text(DeckKey(0, actions = listOf(record), random = setOf(DeckPress.TAP)), obs))
    }
}
