package com.controldesk.app.viewmodel

import com.controldesk.domain.error.ControlDeskError
import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckApp
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckNext
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.DeckProfile
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.RunningApp
import com.controldesk.domain.model.SharedDeck
import com.controldesk.domain.model.SystemCommand
import com.controldesk.domain.model.toFileText
import com.controldesk.domain.repository.DeckAlarm
import com.controldesk.testing.FakeAgentGateway
import com.controldesk.testing.FakeAgentRealtime
import com.controldesk.testing.FakeDeckRepository
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class DeckViewModelTest {
    private val pc = host("pc")
    private val repository = FakeDeckRepository()
    private val realtime = FakeAgentRealtime()
    private var ringing = false
    private val alarm = object : DeckAlarm {
        override fun start() { ringing = true }
        override fun stop() { ringing = false }
    }

    private fun host(id: String) = PairedHost(id, id, id, 8741, OsType.WINDOWS, 0, "token")

    private fun deckTest(block: suspend TestScope.(DeckViewModel) -> Unit) = runTest {
        val model = DeckViewModel(repository, FakeAgentGateway(), realtime, alarm, backgroundScope, Random(1), StandardTestDispatcher(testScheduler)) { testScheduler.currentTime }
        send(model, DeckIntent.SelectHost(pc))
        block(model)
    }

    private val DeckViewModel.state get() = uiState.value
    private fun TestScope.send(model: DeckViewModel, intent: DeckIntent) {
        model.onIntent(intent)
        runCurrent()
    }
    private fun TestScope.save(model: DeckViewModel, slot: Int, title: String, vararg actions: DeckAction) {
        val editing = model.state.isEditing
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(model.state.page!!.id, slot))
        send(model, DeckIntent.ChangeDraft(DeckKey(slot, title, actions = actions.toList())))
        send(model, DeckIntent.SaveKey)
        send(model, DeckIntent.SetEditing(editing))
    }

    @Test
    fun profilesGoWhereTheUserChose() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        send(model, DeckIntent.CreateProfile("Meu", onComputer = false))
        assertEquals(listOf("Casa"), repository.computers["pc"]?.profiles?.map { it.name })
        assertEquals(listOf("Meu"), repository.phones["pc"]?.profiles?.map { it.name })
        assertEquals("Meu", model.state.profile?.name)

        send(model, DeckIntent.MoveProfile(toComputer = true))
        assertEquals(listOf("Casa", "Meu"), repository.computers["pc"]?.profiles?.map { it.name })
        assertEquals(0, repository.phones["pc"]?.profiles?.size)
        send(model, DeckIntent.MoveProfile(toComputer = false))
        assertEquals(listOf("Casa"), repository.computers["pc"]?.profiles?.map { it.name })
        assertEquals(listOf("Meu"), repository.phones["pc"]?.profiles?.map { it.name })
        assertEquals("Meu", model.state.profile?.name)
    }

    @Test
    fun keyRunsOnTheComputerThenNavigates() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 9, "Jogar", DeckAction(DeckActionType.OPEN, "/apps/Game", label = "Game"), DeckAction(DeckActionType.FOLDER))
        val page = model.state.page!!.id
        send(model, DeckIntent.Press(page, 9))
        assertEquals(listOf("open"), repository.ran.single().map { it.type })
        assertEquals("Jogar", model.state.folder?.name)
        send(model, DeckIntent.CloseFolder)

        repository.failWith = ControlDeskError.Generic("Aplicativo não encontrado")
        send(model, DeckIntent.Press(page, 9))
        assertNull(model.state.folder, "a failed key does not move on")
        assertEquals("Aplicativo não encontrado", model.state.feedback)
        assertTrue(model.state.runningSlots.isEmpty())
    }

    @Test
    fun editingNeverRunsTheKey() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = false))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 0))
        assertEquals("Anterior", model.state.editing?.original?.title)
        send(model, DeckIntent.CloseEditor)
        send(model, DeckIntent.PickUp(0))
        send(model, DeckIntent.Press(page, 14))
        assertEquals("Anterior", model.state.page?.keyAt(14)?.title)
        assertNull(model.state.page?.keyAt(0))
        assertTrue(repository.ran.isEmpty())
        save(model, 1, "Vazia")
        assertNotNull(model.state.feedback)
        assertEquals("Tocar", model.state.page?.keyAt(1)?.title)
    }

    @Test
    fun anotherPhonesChangeAppearsAndIsNotOverwritten() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        val changed = repository.computers.getValue("pc").let { SharedDeck(it.revision + 1, it.profiles.map { p -> p.copy(name = "Sala") }) }
        repository.computers["pc"] = changed
        send(model, DeckIntent.RenameProfile("Quarto"))
        assertEquals("Sala", repository.computers["pc"]?.profiles?.single()?.name)
        assertEquals("Sala", model.state.profile?.name, "shows what the computer has")
        assertTrue(model.state.feedback.orEmpty().startsWith("A alteração não foi salva"))

        repository.computers["pc"] = SharedDeck(9, changed.profiles + DeckProfile.starter("Novo"))
        realtime.emit(AgentRealtimeEvent.DeckChanged(9))
        runCurrent()
        assertEquals(2, model.state.profiles.size)
    }

    @Test
    fun changingComputersDoesNotLoseTheLastEdit() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        val gate = CompletableDeferred<Unit>()
        repository.saveGate = gate
        send(model, DeckIntent.RenameProfile("Sala"))
        send(model, DeckIntent.SelectHost(host("mac")))
        gate.complete(Unit)
        runCurrent()
        assertEquals("Sala", repository.computers["pc"]?.profiles?.single()?.name)
        assertNull(repository.computers["mac"])
        assertTrue(model.state.profiles.isEmpty())
    }

    @Test
    fun pagesWrapAroundAndMissingPlacesAreCorrected() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 8, "Próxima", DeckAction(DeckActionType.NEXT_PAGE))
        val first = model.state.page!!.id
        send(model, DeckIntent.AddPage)
        assertEquals(1, model.state.pageIndex)
        send(model, DeckIntent.DeletePage)
        assertEquals(first, model.state.page?.id)
        send(model, DeckIntent.Press(first, 8))
        assertEquals(0, model.state.pageIndex)
        send(model, DeckIntent.DeleteProfile)
        assertTrue(model.state.profiles.isEmpty())
    }

    @Test
    fun movingBackAtOnceKeepsTheProfile() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Meu", onComputer = false))
        val gate = CompletableDeferred<Unit>()
        repository.saveGate = gate
        send(model, DeckIntent.MoveProfile(toComputer = true))
        send(model, DeckIntent.MoveProfile(toComputer = false))
        gate.complete(Unit)
        runCurrent()
        assertEquals(listOf("Meu"), repository.computers["pc"]?.profiles?.map { it.name })
        assertEquals(listOf("Meu"), model.state.profiles.map { it.name })
    }

    @Test
    fun aLostAnswerWhileMovingToThePhoneKeepsTheOnlyCopy() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        repository.loseNextAnswer = true
        send(model, DeckIntent.MoveProfile(toComputer = false))
        assertEquals(0, repository.computers["pc"]?.profiles?.size)
        assertEquals(listOf("Casa"), repository.phones["pc"]?.profiles?.map { it.name })
        assertEquals(listOf("Casa"), model.state.profiles.map { it.name })
    }

    @Test
    fun aKeyIsNeverSavedOnAnotherPage() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        send(model, DeckIntent.AddPage)
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(model.state.page!!.id, 0))
        send(model, DeckIntent.ChangeDraft(DeckKey(0, "Nova", actions = listOf(DeckAction(DeckActionType.NEXT_PAGE)))))
        val deck = repository.computers.getValue("pc")
        repository.computers["pc"] = SharedDeck(50, deck.profiles.map { it.withoutPage(it.mainPages.last().id) })
        realtime.emit(AgentRealtimeEvent.DeckChanged(50))
        runCurrent()
        send(model, DeckIntent.SaveKey)
        assertEquals("Anterior", model.state.page?.keyAt(0)?.title)
        assertEquals("Esta página foi removida em outro aparelho.", model.state.feedback)
        assertNull(model.state.editing)
    }

    @Test
    fun eachPressRunsItsOwnActions() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = false))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        fun type(text: String) = listOf(DeckAction(DeckActionType.TEXT, text))
        send(model, DeckIntent.ChangeDraft(DeckKey(9, "T", actions = type(" um "), doubleTap = type("dois"), hold = type("três"))))
        send(model, DeckIntent.SaveKey)
        send(model, DeckIntent.SetEditing(false))
        DeckPress.entries.forEach { send(model, DeckIntent.Press(page, 9, it)) }
        assertEquals(listOf(" um ", "dois", "três"), repository.ran.map { it.single().value })
        send(model, DeckIntent.Press(page, 0, DeckPress.HOLD))
        assertEquals(3, repository.ran.size, "a press without actions does nothing")
    }

    @Test
    fun timerPausesContinuesResetsAndRings() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 9, "Chá", DeckAction(DeckActionType.TIMER, "10", extra = "t"))
        val page = model.state.page!!.id
        fun timer() = model.timers.value.active["t"]
        fun wait(ms: Long) { advanceTimeBy(ms); runCurrent() }
        send(model, DeckIntent.Press(page, 9))
        wait(3_000)
        assertEquals(DeckTimer(7, true), timer())
        send(model, DeckIntent.Press(page, 9))
        wait(60_000)
        assertEquals(DeckTimer(7, false), timer())
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.SelectHost(host("mac")))
        wait(6_999)
        assertEquals(false, ringing)
        wait(1)
        assertTrue(ringing, "it rings even while another computer is selected")
        assertEquals(listOf("Chá"), model.timers.value.ended)
        assertNull(timer())
        send(model, DeckIntent.DismissTimers)
        assertEquals(false, ringing)

        send(model, DeckIntent.SelectHost(pc))
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.Press(page, 9, DeckPress.HOLD))
        wait(20_000)
        assertNull(timer())
        assertEquals(false, ringing)
        assertTrue(repository.ran.isEmpty(), "the computer is not involved")
    }

    @Test
    fun aRemovedOrChangedTimerDoesNotRingLater() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val timer = DeckAction(DeckActionType.TIMER, "10", extra = "t")
        save(model, 9, "Chá", timer)
        val page = model.state.page!!.id
        send(model, DeckIntent.Press(page, 9))
        save(model, 9, "Café", timer)
        assertTrue("t" in model.timers.value.active, "a new title keeps it running")
        save(model, 9, "Chá", timer.copy(value = "600"))
        assertTrue(model.timers.value.active.isEmpty())
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.DeleteProfile)
        advanceTimeBy(700_000)
        assertEquals(false, ringing)
    }

    private suspend fun TestScope.use(name: String?, path: String? = name?.let { "/apps/$it" }) {
        val finder = RunningApp("Outro", isActive = false)
        realtime.emit(AgentRealtimeEvent.Apps(listOf(finder) + listOfNotNull(name?.let { RunningApp(it, isActive = true, bundlePath = path) })))
        runCurrent()
    }

    @Test
    fun theProfileFollowsTheApplicationInUse() = deckTest { model ->
        fun shown() = model.state.profile?.name
        send(model, DeckIntent.CreateProfile("Edição", onComputer = true))
        send(model, DeckIntent.LinkApp(DeckApp("Editor", "/apps/Editor/")))
        assertEquals("Edição", shown(), "linking does not leave the profile")
        send(model, DeckIntent.CreateProfile("Geral", onComputer = false))
        use("Navegador")
        assertEquals("Geral", shown())

        use("Editor", "/APPS/editor")
        assertEquals("Edição", shown())
        assertEquals(repository.phones["pc"]?.selectedProfileId, model.state.profileId, "only the user's choice is kept")
        use(null)
        assertEquals("Edição", shown(), "nothing in use changes nothing")
        use("Navegador")
        assertEquals("Geral", shown())

        // The user's choice stays until the application changes.
        use("Editor")
        send(model, DeckIntent.SelectProfile(model.state.profileId!!))
        use("Editor")
        assertEquals("Geral", shown())
        send(model, DeckIntent.SelectProfile(model.state.shared.single().id))
        assertEquals("Edição", shown())
        use("Navegador")
        assertEquals("Geral", shown(), "a visited profile is not the one to come back to")
    }

    @Test
    fun theProfileNeverChangesUnderAnEdit() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Edição", onComputer = true))
        send(model, DeckIntent.LinkApp(DeckApp("Editor")))
        send(model, DeckIntent.CreateProfile("Geral", onComputer = true))
        send(model, DeckIntent.HoldProfile(true))
        use("Editor", path = null)
        assertEquals("Geral", model.state.profile?.name)
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.HoldProfile(false))
        assertEquals("Geral", model.state.profile?.name)
        send(model, DeckIntent.SetEditing(false))
        assertEquals("Edição", model.state.profile?.name)
        // Another computer starts without the application of this one.
        realtime.connect(pc, backgroundScope)
        runCurrent()
        realtime.disconnect()
        runCurrent()
        repository.computers["mac"] = repository.computers.getValue("pc")
        send(model, DeckIntent.SelectHost(host("mac")))
        assertEquals("Geral", model.state.profile?.name)
    }

    @Test
    fun aKeyAlternatesOnlyWhenItWorks() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val page = model.state.page!!.id
        fun key(value: String) = listOf(DeckAction(DeckActionType.TEXT, value))
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.ChangeDraft(DeckKey(9, "Ligar", actions = key("on"), hold = key("hold"), next = DeckNext("n", "Desligar", actions = key("off")))))
        send(model, DeckIntent.SaveKey)
        send(model, DeckIntent.SetEditing(false))
        fun ran() = repository.ran.last().single().value
        send(model, DeckIntent.Press(page, 9))
        assertEquals("on", ran())
        assertEquals(setOf("n"), repository.alternated["pc"])
        send(model, DeckIntent.Press(page, 9, DeckPress.HOLD))
        assertEquals("hold", ran())
        repository.failWith = ControlDeskError.Offline()
        send(model, DeckIntent.Press(page, 9))
        repository.failWith = null
        send(model, DeckIntent.Press(page, 9))
        assertEquals("off", ran(), "a failed tap is repeated")
        send(model, DeckIntent.Press(page, 9))
        assertEquals("on", ran())
    }

    @Test
    fun anotherPhoneDoesNotChangeTheProfileUnderADialog() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Outro", onComputer = true))
        send(model, DeckIntent.CreateProfile("Geral", onComputer = true))
        val page = model.state.page!!.id
        send(model, DeckIntent.HoldProfile(true))
        suspend fun fromAnotherPhone(edit: (List<DeckProfile>) -> List<DeckProfile>) {
            val deck = repository.computers.getValue("pc")
            repository.computers["pc"] = SharedDeck(deck.revision + 1, edit(deck.profiles))
            realtime.emit(AgentRealtimeEvent.DeckChanged(deck.revision + 1))
            runCurrent()
        }
        fromAnotherPhone { list -> list.map { if (it.name == "Geral") it.copy(apps = listOf(DeckApp("Editor"))) else it } }
        assertEquals("Geral", model.state.profile?.name)
        assertEquals(page, model.state.page?.id)

        send(model, DeckIntent.SetEditing(true))
        fromAnotherPhone { list -> list.filter { it.name != "Geral" } }
        assertEquals("Outro", model.state.profile?.name)
        assertEquals(false, model.state.isEditing, "the edit does not go on in another profile")
    }

    @Test
    fun aNewChoiceWinsOverAnEarlierChangeOfApplication() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Edição", onComputer = true))
        send(model, DeckIntent.LinkApp(DeckApp("Editor")))
        send(model, DeckIntent.HoldProfile(true))
        use("Editor")
        send(model, DeckIntent.CreateProfile("Novo", onComputer = true))
        send(model, DeckIntent.HoldProfile(false))
        assertEquals("Novo", model.state.profile?.name)
    }

    @Test
    fun aKeyThatEndsAfterLeavingItsComputerStillAlternates() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val stop = listOf(DeckAction(DeckActionType.STOP_SOUNDS))
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(model.state.page!!.id, 9))
        send(model, DeckIntent.ChangeDraft(DeckKey(9, actions = stop, next = DeckNext("n", actions = stop))))
        send(model, DeckIntent.SaveKey)
        send(model, DeckIntent.SetEditing(false))
        val gate = CompletableDeferred<Unit>()
        repository.runGate = gate
        send(model, DeckIntent.Press(model.state.page!!.id, 9))
        send(model, DeckIntent.SelectHost(host("mac")))
        gate.complete(Unit)
        runCurrent()
        assertEquals(emptySet(), model.state.alternated)
        send(model, DeckIntent.SelectHost(pc))
        assertEquals(setOf("n"), model.state.alternated)
    }

    @Test
    fun aDrawDoesOneActionAtATimeAndReachesAll() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val steps = listOf("a", "b", "c").map { DeckAction(DeckActionType.TEXT, it) } + DeckAction(DeckActionType.DELAY, "100")
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(model.state.page!!.id, 9))
        send(model, DeckIntent.ChangeDraft(DeckKey(9, actions = steps, hold = steps, random = setOf(DeckPress.TAP))))
        send(model, DeckIntent.SaveKey)
        send(model, DeckIntent.SetEditing(false))
        repeat(40) { send(model, DeckIntent.Press(model.state.page!!.id, 9)) }
        assertEquals(setOf("a", "b", "c"), repository.ran.map { it.single().value }.toSet())
        send(model, DeckIntent.Press(model.state.page!!.id, 9, DeckPress.HOLD))
        assertEquals(steps, repository.ran.last(), "holding still does everything")
    }

    @Test
    fun obsIsShownOnlyWhileItIsReachable() = deckTest { model ->
        realtime.connect(pc, backgroundScope)
        runCurrent()
        realtime.emit(AgentRealtimeEvent.Obs(ObsState(scene = "Jogo", recording = true)))
        runCurrent()
        assertEquals(true, model.state.obs?.recording)
        realtime.disconnect()
        runCurrent()
        assertNull(model.state.obs)
        send(model, DeckIntent.LoadObs)
        assertEquals("O OBS está fechado.", model.state.choicesError)
        repository.obs = ObsState(scenes = listOf("Jogo"))
        send(model, DeckIntent.LoadObs)
        assertEquals(listOf("Jogo"), model.state.obsChoices?.scenes)
        assertNull(model.state.choicesError)
    }

    @Test
    fun aSlowReloadDoesNotDelayOtherEvents() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        val gate = CompletableDeferred<Unit>()
        repository.loadGate = gate
        realtime.emit(AgentRealtimeEvent.DeckChanged(99))
        runCurrent()
        realtime.emit(AgentRealtimeEvent.Obs(ObsState(recording = true)))
        runCurrent()
        assertEquals(true, model.state.obs?.recording)
        realtime.emit(AgentRealtimeEvent.Obs(null))
        runCurrent()
        assertNull(model.state.obs)
        gate.complete(Unit)
    }

    @Test
    fun stopwatchKeepsExactTimeAcrossPauses() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = false))
        save(model, 9, "Treino", DeckAction(DeckActionType.STOPWATCH, extra = "s"))
        val page = model.state.page!!.id
        fun time() = model.timers.value.active["s"]
        repeat(4) {
            send(model, DeckIntent.Press(page, 9))
            advanceTimeBy(750)
            send(model, DeckIntent.Press(page, 9))
            advanceTimeBy(5_000)
        }
        assertEquals(DeckTimer(3, false), time())
        send(model, DeckIntent.Press(page, 9))
        advanceTimeBy(1_001)
        assertEquals(DeckTimer(4, true), time())
        send(model, DeckIntent.Press(page, 9, DeckPress.HOLD))
        assertNull(time())
        advanceTimeBy(3_000)
        assertNull(time())
        assertTrue(repository.ran.isEmpty())
    }

    @Test
    fun aMacroKeepsWhatWasUsedAndItsPace() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 8, "Pasta", DeckAction(DeckActionType.FOLDER))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.Record(model.state.editing!!.draft, DeckPress.HOLD))
        assertNull(model.state.editing)
        send(model, DeckIntent.Press(page, 1))
        advanceTimeBy(700)
        send(model, DeckIntent.Press(page, 5))
        repository.failWith = ControlDeskError.Offline()
        send(model, DeckIntent.Press(page, 4))
        repository.failWith = null
        advanceTimeBy(60_000)
        send(model, DeckIntent.Press(page, 5))
        send(model, DeckIntent.Press(page, 8))
        assertNotNull(model.state.folder)
        assertEquals(3, model.state.recording?.count)

        send(model, DeckIntent.StopRecording(keep = true))
        assertNull(model.state.folder)
        val draft = model.state.editing!!.draft
        assertEquals("Macro", draft.title)
        assertEquals(listOf("playpause", "700", "+5", "5000", "+5"), draft.hold.map { it.value })
        send(model, DeckIntent.SaveKey)
        assertEquals(5, repository.computers["pc"]!!.profiles.single().page(page)!!.keyAt(9)!!.hold.size)
    }

    @Test
    fun aCancelledMacroLeavesTheKeyAsItWas() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 0))
        val draft = model.state.editing!!.draft.copy(title = "Novo nome")
        send(model, DeckIntent.Record(draft, DeckPress.TAP))
        send(model, DeckIntent.Press(page, 1))
        send(model, DeckIntent.StopRecording(keep = false))
        assertEquals(draft, model.state.editing?.draft)
        assertTrue(model.state.isEditing)
    }

    @Test
    fun aMacroStopsWhereAKeyIsFull() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.Record(model.state.editing!!.draft, DeckPress.TAP))
        repeat(40) {
            send(model, DeckIntent.Press(page, 5))
            advanceTimeBy(5_000)
        }
        send(model, DeckIntent.StopRecording(keep = true))
        assertNull(model.state.editing!!.draft.validationError())
    }

    @Test
    fun aSlowKeyNeitherChangesTheOrderNorReachesAcrossARecording() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 8, "Jogos", DeckAction(DeckActionType.OPEN, "/apps/Game"), DeckAction(DeckActionType.FOLDER))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        val draft = model.state.editing!!.draft
        send(model, DeckIntent.Record(draft, DeckPress.TAP))
        val gate = CompletableDeferred<Unit>()
        repository.runGate = gate
        send(model, DeckIntent.Press(page, 8))
        send(model, DeckIntent.Press(page, 5))
        assertEquals(1, model.state.runningSlots.size, "the second key waits for the first")
        send(model, DeckIntent.StopRecording(keep = false))
        send(model, DeckIntent.Record(draft, DeckPress.TAP))
        gate.complete(Unit)
        runCurrent()
        assertEquals(0, model.state.recording?.count)
        assertNull(model.state.folder)
    }

    @Test
    fun aMacroRefusesWhatCouldNotBeSaved() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("", onComputer = true))
        save(model, 8, "Tela", DeckAction(DeckActionType.SYSTEM, SystemCommand.SLEEP))
        val page = model.state.page!!.id
        send(model, DeckIntent.SetEditing(true))
        send(model, DeckIntent.Press(page, 9))
        send(model, DeckIntent.Record(model.state.editing!!.draft, DeckPress.TAP))
        send(model, DeckIntent.Press(page, 8))
        send(model, DeckIntent.Press(page, 5))
        assertNotNull(model.state.recording?.problem)
        val ran = repository.ran.size
        send(model, DeckIntent.Press(page, 5))
        assertEquals(ran, repository.ran.size, "nothing else runs without being recorded")
        send(model, DeckIntent.StopRecording(keep = true))
        assertEquals(listOf("sleep"), model.state.editing!!.draft.actions.map { it.value })
    }

    @Test
    fun profilesAreCopiedAndImportedWithoutTakingLinkedApps() = deckTest { model ->
        send(model, DeckIntent.CreateProfile("Casa", onComputer = true))
        send(model, DeckIntent.CreateProfile("Jogos", onComputer = false))
        send(model, DeckIntent.LinkApp(DeckApp("Game", "/apps/Game")))
        val games = model.state.profile!!
        val file = games.toFileText()
        send(model, DeckIntent.DuplicateProfile)
        assertEquals(listOf("Jogos", "Jogos (cópia)"), repository.phones["pc"]!!.profiles.map { it.name })
        assertEquals("Jogos (cópia)", model.state.profile?.name)
        assertTrue(model.state.profile!!.apps.isEmpty())

        send(model, DeckIntent.ReadProfile("outra coisa"))
        assertNull(model.state.importing)
        assertEquals("Este arquivo não é um perfil do Control Desk.", model.state.feedback)
        send(model, DeckIntent.ReadProfile(null))
        assertEquals("Não foi possível ler este arquivo.", model.state.feedback)

        send(model, DeckIntent.ReadProfile(file))
        assertEquals(1, repository.computers["pc"]!!.profiles.size, "nothing changes before the user agrees")
        send(model, DeckIntent.CancelImport)
        send(model, DeckIntent.SelectProfile(games.id))
        send(model, DeckIntent.DeleteProfile)
        send(model, DeckIntent.ReadProfile(file))
        send(model, DeckIntent.ImportProfile(onComputer = true))
        assertNull(model.state.importing)
        send(model, DeckIntent.ReadProfile(file))
        send(model, DeckIntent.ImportProfile(onComputer = false))
        assertEquals("Jogos (2)", model.state.profile?.name)
        val imported = repository.computers["pc"]!!.profiles.last()
        assertEquals(listOf(DeckApp("Game", "/apps/Game")), imported.apps)
        assertEquals("Jogos", imported.name)
        assertTrue(imported.id != games.id)
    }
}
