package com.controldesk.app.viewmodel

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.controldesk.domain.model.AgentRealtimeEvent
import com.controldesk.domain.model.ConnectedDevice
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckApp
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckPage
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.DeckProfile
import com.controldesk.domain.model.LocalDeck
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.ObsState
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.model.RealtimeConnectionState
import com.controldesk.domain.model.RunningApp
import com.controldesk.domain.model.SharedDeck
import com.controldesk.domain.model.linkedTo
import com.controldesk.domain.model.profileFromFile
import com.controldesk.domain.model.renewed
import com.controldesk.domain.model.takeWhole
import com.controldesk.domain.repository.AgentGateway
import com.controldesk.domain.repository.AgentRealtime
import com.controldesk.domain.repository.DeckAlarm
import com.controldesk.domain.repository.DeckRepository
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlin.random.Random
import kotlin.time.Clock
import kotlin.time.ExperimentalTime

/** Remembers where the key is, since the screen may change while it is edited. */
data class DeckKeyEdit(
    val profileId: String,
    val pageId: String,
    val original: DeckKey,
    val draft: DeckKey = original,
    /** The press to show first; by default, the first one with actions. */
    val press: DeckPress? = null,
)

/** Keys used on the deck become the [steps] of the key in [edit], which was left open. */
data class DeckRecording(
    val edit: DeckKeyEdit,
    val press: DeckPress,
    val steps: List<DeckAction> = emptyList(),
    /** When the last step finished. */
    val lastAt: Long? = null,
    /** Why nothing else fits. */
    val problem: String? = null,
) {
    val count: Int get() = steps.count { it.type != DeckActionType.DELAY }
}

data class DeckUiState(
    val host: PairedHost? = null,
    val shared: List<DeckProfile> = emptyList(),
    val local: List<DeckProfile> = emptyList(),
    /** False when the agent on the computer cannot keep profiles. */
    val canShare: Boolean = true,
    val isLoading: Boolean = false,
    /** Chosen by the user; it comes back when [followedId] no longer applies. */
    val profileId: String? = null,
    /** Shown because of the application in use on the computer. */
    val followedId: String? = null,
    val pageIndex: Int = 0,
    val folders: List<String> = emptyList(),
    val isEditing: Boolean = false,
    val movingSlot: Int? = null,
    val editing: DeckKeyEdit? = null,
    val recording: DeckRecording? = null,
    val runningSlots: Set<Pair<String, Int>> = emptySet(),
    /** Keys, by the id of their alternate side, whose next tap is the alternate one. */
    val alternated: Set<String> = emptySet(),
    val openApps: List<PinnedAppShortcut> = emptyList(),
    val apps: List<PinnedAppShortcut> = emptyList(),
    val audioDevices: List<ConnectedDevice> = emptyList(),
    val isLoadingChoices: Boolean = false,
    val choicesError: String? = null,
    val files: MacFileListing? = null,
    /** What OBS is doing now; null while it is closed. */
    val obs: ObsState? = null,
    val obsChoices: ObsState? = null,
    /** Read from a file and waiting for the user to accept it. */
    val importing: DeckProfile? = null,
    val feedback: String? = null,
) {
    val profiles: List<DeckProfile> get() = (shared + local).distinctBy { it.id }
    val profile: DeckProfile? get() = profiles.let { all ->
        val chosen = all.firstOrNull { it.id == profileId }
        all.firstOrNull { it.id == followedId }
            ?: chosen?.takeIf { it.apps.isEmpty() }
            ?: all.firstOrNull { it.apps.isEmpty() }
            ?: chosen
            ?: all.firstOrNull()
    }
    val isShared: Boolean get() = shared.any { it.id == profile?.id }
    val folder: DeckPage? get() = folders.lastOrNull()?.let { profile?.page(it) }
    val page: DeckPage? get() = folder ?: profile?.mainPages?.let { it.getOrNull(pageIndex) ?: it.lastOrNull() }
}

sealed interface DeckIntent {
    data class SelectHost(val host: PairedHost?) : DeckIntent
    data class Press(val pageId: String, val slot: Int, val press: DeckPress = DeckPress.TAP) : DeckIntent
    data class ShowPage(val index: Int) : DeckIntent
    data object CloseFolder : DeckIntent
    data class SelectProfile(val id: String) : DeckIntent
    data class CreateProfile(val name: String, val onComputer: Boolean) : DeckIntent
    data class RenameProfile(val name: String) : DeckIntent
    data class ResizeProfile(val columns: Int, val rows: Int) : DeckIntent
    data class MoveProfile(val toComputer: Boolean) : DeckIntent
    data object DeleteProfile : DeckIntent
    data object DuplicateProfile : DeckIntent
    data class ProfileSaved(val worked: Boolean) : DeckIntent
    /** [text] is null when the chosen file could not be read. */
    data class ReadProfile(val text: String?) : DeckIntent
    data class ImportProfile(val onComputer: Boolean) : DeckIntent
    data object CancelImport : DeckIntent
    data class LinkApp(val app: DeckApp) : DeckIntent
    data class UnlinkApp(val app: DeckApp) : DeckIntent
    /** While true, applications opened on the computer do not change the profile. */
    data class HoldProfile(val hold: Boolean) : DeckIntent
    data class SetEditing(val enabled: Boolean) : DeckIntent
    data class PickUp(val slot: Int) : DeckIntent
    data class ChangeDraft(val key: DeckKey) : DeckIntent
    /** Leaves the editor so that the next keys used become actions of [press]. */
    data class Record(val draft: DeckKey, val press: DeckPress) : DeckIntent
    data class StopRecording(val keep: Boolean) : DeckIntent
    data object SaveKey : DeckIntent
    data object DeleteKey : DeckIntent
    data object CloseEditor : DeckIntent
    data object LoadChoices : DeckIntent
    data object LoadObs : DeckIntent
    data class BrowseFiles(val path: String?) : DeckIntent
    data object DismissTimers : DeckIntent
    data object AddPage : DeckIntent
    data object DeletePage : DeckIntent
    data object ClearFeedback : DeckIntent
}

@OptIn(ExperimentalTime::class)
class DeckViewModel(
    private val repository: DeckRepository,
    private val gateway: AgentGateway,
    private val realtime: AgentRealtime,
    alarm: DeckAlarm,
    coroutineScope: CoroutineScope? = null,
    private val random: Random = Random,
    private val background: CoroutineDispatcher = Dispatchers.Default,
    private val now: () -> Long = { Clock.System.now().toEpochMilliseconds() },
) : ViewModel() {
    private val scope = coroutineScope ?: viewModelScope
    private val _uiState = MutableStateFlow(DeckUiState())
    val uiState: StateFlow<DeckUiState> = _uiState.asStateFlow()
    private val clocks = DeckTimers(scope, alarm, now)
    val timers: StateFlow<DeckTimersState> = clocks.state

    /** One exchange with the computer at a time, so each save starts from the latest revision. */
    private val sharing = Mutex()
    private val revisions = mutableMapOf<String, Long>()
    private var pendingSaves = 0
    private var hostJob: Job? = null
    private var choicesJob: Job? = null

    private var activeApp: RunningApp? = null
    /** The connection ended, so [activeApp] may belong to another computer. */
    private var activeAppIsOld = false
    private var holdingProfile = false
    /** What was on the screen before recording. */
    private var beforeRecording: DeckUiState? = null
    /** Changes when a recording starts or ends, so a slow key does not reach across. */
    private var recordings = 0
    /** The application changed and the profile did not follow it yet. */
    private var mustFollow = false

    init {
        scope.launch {
            // Reloading waits for the network, and later events must not wait with it.
            realtime.events.collect { event ->
                when (event) {
                    is AgentRealtimeEvent.DeckChanged -> _uiState.value.host?.let { launch { reload(it, event.revision) } }
                    is AgentRealtimeEvent.Apps -> showApps(event.apps)
                    is AgentRealtimeEvent.Obs -> _uiState.update { it.copy(obs = event.state) }
                    else -> Unit
                }
            }
        }
        scope.launch {
            realtime.connectionState.collect { connection ->
                // Anything may have changed while the phone was away.
                if (connection == RealtimeConnectionState.Connected) _uiState.value.host?.let { launch { reload(it) } }
                else {
                    activeAppIsOld = true
                    _uiState.update { it.copy(obs = null) }
                }
            }
        }
    }

    fun onIntent(intent: DeckIntent) {
        val shown = _uiState.value.profile
        when (intent) {
            is DeckIntent.SelectHost -> selectHost(intent.host)
            is DeckIntent.Press -> press(intent.pageId, intent.slot, intent.press)
            is DeckIntent.ShowPage -> _uiState.update { it.copy(pageIndex = intent.index, movingSlot = null) }
            DeckIntent.CloseFolder -> _uiState.update { it.copy(folders = it.folders.dropLast(1), movingSlot = null) }
            is DeckIntent.SelectProfile -> selectProfile(intent.id)
            is DeckIntent.CreateProfile -> createProfile(intent.name, intent.onComputer)
            is DeckIntent.RenameProfile -> editProfile { it.copy(name = intent.name.trim().ifEmpty { it.name }) }
            is DeckIntent.ResizeProfile -> editProfile { it.copy(columns = intent.columns, rows = intent.rows) }
            is DeckIntent.MoveProfile -> moveProfile(intent.toComputer)
            DeckIntent.DeleteProfile -> deleteProfile()
            DeckIntent.DuplicateProfile -> shown?.let {
                addProfile(it.copy(name = "${it.name.takeWhole(DeckProfile.MAX_NAME - COPY.length)}$COPY"), _uiState.value.isShared)
            }
            is DeckIntent.ProfileSaved -> _uiState.update {
                it.copy(feedback = if (intent.worked) "Perfil exportado." else "Não foi possível salvar o arquivo.")
            }
            is DeckIntent.ReadProfile -> scope.launch {
                // Many pictures make a large file.
                val read = withContext(background) { intent.text?.let(::profileFromFile) }
                _uiState.update {
                    it.copy(
                        importing = read?.getOrNull(),
                        feedback = if (read == null) "Não foi possível ler este arquivo." else read.exceptionOrNull()?.message ?: it.feedback,
                    )
                }
            }
            is DeckIntent.ImportProfile -> {
                _uiState.value.importing?.let { addProfile(it, intent.onComputer && _uiState.value.canShare) }
                _uiState.update { it.copy(importing = null) }
            }
            DeckIntent.CancelImport -> _uiState.update { it.copy(importing = null) }
            is DeckIntent.LinkApp -> {
                editProfile { it.copy(apps = it.apps - intent.app + intent.app) }
                // It was on the screen, so it stays there.
                _uiState.update { it.copy(followedId = shown?.id) }
            }
            is DeckIntent.UnlinkApp -> {
                editProfile { it.copy(apps = it.apps - intent.app) }
                _uiState.update { it.copy(followedId = shown?.id) }
            }
            is DeckIntent.HoldProfile -> {
                holdingProfile = intent.hold
                followActiveApp()
            }
            is DeckIntent.SetEditing -> {
                _uiState.update { it.copy(isEditing = intent.enabled, movingSlot = null) }
                followActiveApp()
            }
            is DeckIntent.PickUp -> _uiState.update { it.copy(movingSlot = intent.slot.takeIf { _ -> it.isEditing }) }
            is DeckIntent.ChangeDraft -> _uiState.update { it.copy(editing = it.editing?.copy(draft = intent.key)) }
            is DeckIntent.Record -> record(intent.draft, intent.press)
            is DeckIntent.StopRecording -> stopRecording(intent.keep)
            DeckIntent.SaveKey -> {
                val problem = _uiState.value.editing?.draft?.validationError()
                if (problem == null) finishEditing { profile, edit -> profile.withKey(edit.pageId, edit.draft) }
                else _uiState.update { it.copy(feedback = problem) }
            }
            DeckIntent.DeleteKey -> finishEditing { profile, edit -> profile.withoutKey(edit.pageId, edit.original.slot) }
            DeckIntent.CloseEditor -> _uiState.update { it.copy(editing = null) }
            DeckIntent.LoadChoices -> loadChoices()
            DeckIntent.LoadObs -> fetchChoices { host ->
                val obs = attempt { repository.loadObs(host) }
                return@fetchChoices { copy(obsChoices = obs.getOrNull(), choicesError = obs.exceptionOrNull()?.message) }
            }
            is DeckIntent.BrowseFiles -> browse(intent.path)
            DeckIntent.DismissTimers -> clocks.dismissEnded()
            DeckIntent.AddPage -> {
                editProfile { it.withNewPage() }
                _uiState.update { it.copy(pageIndex = (it.profile?.mainPages?.size ?: 1) - 1, folders = emptyList()) }
            }
            DeckIntent.DeletePage -> {
                val page = _uiState.value.page ?: return
                editProfile { it.withoutPage(page.id) }
                _uiState.update { it.copy(pageIndex = it.pageIndex.coerceAtMost((it.profile?.mainPages?.size ?: 1) - 1)) }
            }
            DeckIntent.ClearFeedback -> _uiState.update { it.copy(feedback = null) }
        }
    }

    private fun selectHost(host: PairedHost?) {
        val current = _uiState.value.host
        if (current != null && current.id == host?.id && current.token == host.token) {
            _uiState.update { it.copy(host = host) } // at most, its address or name changed
            return
        }
        hostJob?.cancel()
        choicesJob?.cancel()
        if (activeAppIsOld) activeApp = null
        mustFollow = activeApp != null
        if (host == null) {
            _uiState.value = DeckUiState()
            return
        }
        val local = repository.loadLocal(host)
        val cached = repository.cachedShared(host)
        revisions.getOrPut(host.id) { cached.revision }
        _uiState.value = DeckUiState(
            host = host,
            shared = cached.profiles,
            local = local.profiles,
            profileId = local.selectedProfileId,
            alternated = repository.loadAlternated(host),
            obs = _uiState.value.obs,
            openApps = if (activeAppIsOld) emptyList() else _uiState.value.openApps,
            isLoading = true,
        )
        hostJob = scope.launch { reload(host) }
    }

    /** [newRevision] is the one announced by the computer; the phone's own saves are already known. */
    private suspend fun reload(host: PairedHost, newRevision: Long? = null) = sharing.withLock {
        if (_uiState.value.host?.id != host.id || newRevision == revisions[host.id] || pendingSaves > 0) return@withLock
        val result = attempt { repository.loadShared(host) }
        // An edit made meanwhile is about to be saved, and only against the version it was made from.
        if (_uiState.value.host?.id != host.id || pendingSaves > 0) return@withLock
        result.onSuccess { deck ->
            revisions[host.id] = deck?.revision ?: 0
            val profiles = deck?.profiles.orEmpty()
            _uiState.update {
                it.copy(
                    shared = profiles,
                    local = it.local.filterNot { mine -> profiles.any { shared -> shared.id == mine.id } },
                    canShare = deck != null,
                    isLoading = false,
                ).keepingProfileOf(it).withValidPlace()
            }
        }.onFailure { error -> _uiState.update { it.copy(isLoading = false, feedback = error.message) } }
        followActiveApp()
    }

    // ---- following the application in use ----

    private fun showApps(running: List<RunningApp>) {
        activeAppIsOld = false
        val open = running.filter { it.isVisible || it.isActive }.distinctBy { it.bundlePath ?: it.appName }
            .map { PinnedAppShortcut(it.bundlePath ?: it.appName, it.appName, it.bundlePath.orEmpty(), iconBase64 = it.iconBase64) }
        _uiState.update { it.copy(openApps = open) }
        // Without one, e.g. on the desktop, the deck stays as it is.
        val active = running.firstOrNull { it.isActive } ?: return
        val same = active.appName == activeApp?.appName && active.bundlePath == activeApp?.bundlePath
        activeApp = active
        if (same) return
        mustFollow = true
        followActiveApp()
    }

    /** Never while the user is changing something, which would then reach the wrong profile. */
    private fun followActiveApp() {
        val active = activeApp ?: return
        val state = _uiState.value
        if (!mustFollow || holdingProfile || state.isEditing || state.editing != null || state.recording != null || state.isLoading) return
        mustFollow = false
        showProfile { it.copy(followedId = it.profiles.linkedTo(active.appName, active.bundlePath)?.id) }
    }

    /** Another profile starts on its first page; the same one stays where it was. */
    private fun showProfile(change: (DeckUiState) -> DeckUiState) = _uiState.update {
        val changed = change(it)
        if (changed.profile?.id == it.profile?.id) changed else changed.copy(pageIndex = 0, folders = emptyList(), movingSlot = null)
    }

    // ---- using ----

    private fun press(pageId: String, slot: Int, press: DeckPress) {
        val state = _uiState.value
        val host = state.host ?: return
        val key = state.profile?.page(pageId)?.keyAt(slot)
        if (state.isEditing) {
            when (val from = state.movingSlot) {
                null -> state.profile?.let { profile ->
                    _uiState.update { it.copy(editing = DeckKeyEdit(profile.id, pageId, key ?: DeckKey(slot))) }
                }
                else -> {
                    _uiState.update { it.copy(movingSlot = null) }
                    if (from != slot) editProfile { it.swap(pageId, from, slot) }
                }
            }
            return
        }
        val running = pageId to slot
        if (key == null || running in state.runningSlots) return
        // One at a time, or a slow key would be recorded after the next one.
        if (state.recording != null && state.runningSlots.isNotEmpty()) return
        val recordingNow = recordings
        val alternate = key.next?.id?.takeIf { press == DeckPress.TAP }
        val steps = key.stepsFor(if (alternate in state.alternated) DeckPress.NEXT_TAP else press, random)
        val title = key.showing(alternate in state.alternated).title
        val origin = state.profile?.id
        val timer = key.timer
        if (press == DeckPress.HOLD && steps.isEmpty() && timer != null) {
            clocks.reset(timer.extra)
            return
        }
        val remote = steps.filter { it.runsOnComputer }
        val onPhone = steps.filterNot { it.runsOnComputer }
        fun finish() {
            alternate?.let { alternate(host, it) }
            // Another computer may be on the screen by now.
            if (_uiState.value.host?.id != host.id) return
            onPhone.forEach {
                when {
                    it.type == DeckActionType.STOPWATCH -> clocks.toggleStopwatch(it.extra)
                    it.type == DeckActionType.TIMER -> clocks.toggle(it.extra, title, it.value.toIntOrNull() ?: return@forEach)
                    // The first steps may have opened an application that has its own profile.
                    it.type == DeckActionType.PROFILE || _uiState.value.profile?.id == origin -> if (recordingNow == recordings) navigate(it.type, it.value)
                }
            }
        }
        if (remote.isEmpty()) {
            finish()
            return
        }
        state.recording?.problem?.let { problem ->
            _uiState.update { it.copy(feedback = "$problem Conclua a gravação.") }
            return
        }
        _uiState.update { it.copy(runningSlots = it.runningSlots + running) }
        val pressedAt = now()
        scope.launch {
            val result = attempt { repository.run(host, remote) }
            _uiState.update {
                it.copy(
                    runningSlots = it.runningSlots - running,
                    feedback = result.exceptionOrNull()?.let { error -> error.message ?: "A tecla não funcionou" } ?: it.feedback,
                )
            }
            if (result.isSuccess) {
                if (recordingNow == recordings) keepInRecording(remote, pressedAt)
                finish()
            }
        }
    }

    private fun record(draft: DeckKey, press: DeckPress) {
        val state = _uiState.value
        val edit = state.editing ?: return
        beforeRecording = state
        recordings++
        _uiState.value = state.copy(isEditing = false, editing = null, recording = DeckRecording(edit.copy(draft = draft, press = press), press))
    }

    /** Only what the computer did, with the time between keys, so that it happens again at the same pace. */
    private fun keepInRecording(done: List<DeckAction>, pressedAt: Long) {
        val recording = _uiState.value.recording ?: return
        val draft = recording.edit.draft
        val before = draft.actionsFor(recording.press) + recording.steps
        val used = (before + done).filter { it.type == DeckActionType.DELAY }.sumOf { it.value.toIntOrNull() ?: 0 }
        val waited = recording.lastAt?.let { pressedAt - it } ?: 0
        val pause = waited.coerceAtMost(minOf(MAX_RECORDED_PAUSE_MS, DeckKey.MAX_PAUSES_MS - used).toLong())
        val steps = listOfNotNull(DeckAction(DeckActionType.DELAY, "$pause").takeIf { pause >= MIN_RECORDED_PAUSE_MS }) + done
        val random = if (recording.press in draft.random) setOf(DeckPress.TAP) else emptySet()
        val problem = DeckKey(0, actions = before + steps, random = random).validationError()
        _uiState.update {
            if (problem == null) it.copy(recording = recording.copy(steps = recording.steps + steps, lastAt = now()))
            else it.copy(recording = recording.copy(problem = problem), feedback = "A última tecla não entrou na macro. $problem")
        }
    }

    private fun stopRecording(keep: Boolean) {
        val recording = _uiState.value.recording ?: return
        val before = beforeRecording ?: return
        beforeRecording = null
        recordings++
        val draft = recording.edit.draft
        val recorded = draft.withActions(recording.press, draft.actionsFor(recording.press) + recording.steps)
        val alternate = recording.press == DeckPress.NEXT_TAP
        val look = recorded.showing(alternate)
        val named = if (look.title.isBlank()) recorded.withLook(alternate, look.copy(title = "Macro")) else recorded
        // The keys used may have changed the page or the profile.
        _uiState.update {
            it.copy(
                recording = null,
                isEditing = true,
                editing = recording.edit.copy(draft = if (keep && recording.steps.isNotEmpty()) named else draft),
                profileId = before.profileId,
                followedId = recording.edit.profileId.takeIf { id -> it.profiles.any { p -> p.id == id } } ?: before.followedId,
                pageIndex = before.pageIndex,
                folders = before.folders,
            ).withValidPlace()
        }
        saveLocal()
    }

    private fun alternate(host: PairedHost, id: String) {
        val before = repository.loadAlternated(host)
        val after = if (id in before) before - id else before + id
        repository.saveAlternated(host, after)
        _uiState.update { if (it.host?.id == host.id) it.copy(alternated = after) else it }
    }

    private fun navigate(type: String, value: String) {
        when (type) {
            DeckActionType.FOLDER -> _uiState.update {
                if (it.profile?.page(value) == null) it else it.copy(folders = it.folders + value)
            }
            DeckActionType.PROFILE ->
                if (_uiState.value.profiles.any { it.id == value }) selectProfile(value)
                else _uiState.update { it.copy(feedback = "O perfil desta tecla não existe mais. Edite a tecla.") }
            else -> _uiState.update {
                val pages = it.profile?.mainPages?.size ?: 1
                val step = if (type == DeckActionType.NEXT_PAGE) 1 else pages - 1
                it.copy(pageIndex = (it.pageIndex + step) % pages.coerceAtLeast(1), folders = emptyList())
            }
        }
    }

    // ---- profiles ----

    private fun selectProfile(id: String) {
        mustFollow = false // the choice is newer than the application's change
        _uiState.update {
            // A profile that belongs to an application never becomes the one to come back to.
            val visiting = it.profiles.any { p -> p.id == id && p.apps.isNotEmpty() } && it.profiles.any { p -> p.apps.isEmpty() }
            it.copy(
                profileId = if (visiting) it.profileId else id,
                followedId = id.takeIf { visiting },
                pageIndex = 0,
                folders = emptyList(),
                movingSlot = null,
            )
        }
        saveLocal()
    }

    private fun createProfile(name: String, onComputer: Boolean) {
        insertProfile(DeckProfile.starter(name.trim().ifEmpty { "Meu deck" }), onComputer)
    }

    /** An application opens one profile only, so the copy leaves out those that already have theirs. */
    private fun addProfile(profile: DeckProfile, onComputer: Boolean) {
        val free = profile.apps.filter { _uiState.value.profiles.linkedTo(it.name, it.path) == null }
        val taken = _uiState.value.profiles.map { it.name }
        val name = if (profile.name !in taken) profile.name else generateSequence(2) { it + 1 }
            .map { n -> " ($n)".let { profile.name.takeWhole(DeckProfile.MAX_NAME - it.length) + it } }.first { it !in taken }
        insertProfile(profile.renewed().copy(name = name, apps = free), onComputer)
    }

    private fun insertProfile(profile: DeckProfile, onComputer: Boolean) {
        _uiState.update {
            if (onComputer) it.copy(shared = it.shared + profile) else it.copy(local = it.local + profile)
        }
        selectProfile(profile.id)
        if (onComputer) saveShared()
    }

    private fun editProfile(id: String? = _uiState.value.profile?.id, edit: (DeckProfile) -> DeckProfile) {
        val current = _uiState.value.profiles.firstOrNull { it.id == id } ?: return
        val shared = _uiState.value.shared.any { it.id == id }
        fun List<DeckProfile>.edited() = map { if (it.id == current.id) edit(it) else it }
        _uiState.update {
            (if (shared) it.copy(shared = it.shared.edited()) else it.copy(local = it.local.edited())).withValidPlace()
        }
        stopLostTimers(current, _uiState.value.profiles.firstOrNull { it.id == id })
        if (shared) saveShared() else saveLocal()
    }

    private fun deleteProfile() {
        val current = _uiState.value.profile ?: return
        val shared = _uiState.value.isShared
        _uiState.update {
            it.copy(shared = it.shared - current, local = it.local - current, isEditing = false, pageIndex = 0, folders = emptyList())
        }
        stopLostTimers(current, null)
        saveLocal()
        if (shared) saveShared()
    }

    /** The profile leaves its old place only after the new one has it. */
    private fun moveProfile(toComputer: Boolean) {
        val state = _uiState.value
        val profile = state.profile ?: return
        val host = state.host ?: return
        if (state.isShared == toComputer) return
        // Moving back before the first move is stored could remove both copies.
        if (pendingSaves > 0) {
            _uiState.update { it.copy(feedback = "Aguarde a última alteração ser salva.") }
            return
        }
        if (toComputer) {
            _uiState.update { it.copy(shared = it.shared + profile) }
            saveShared {
                _uiState.update { it.copy(local = it.local.filterNot { p -> p.id == profile.id }) }
                saveLocal()
            }
        } else {
            repository.saveLocal(host, state.localDeck().copy(profiles = state.local.filterNot { it.id == profile.id } + profile))
            _uiState.update { it.copy(local = it.local.filterNot { p -> p.id == profile.id } + profile, shared = it.shared - profile) }
            saveShared()
        }
    }

    private fun finishEditing(change: (DeckProfile, DeckKeyEdit) -> DeckProfile) {
        val edit = _uiState.value.editing ?: return
        val exists = _uiState.value.profiles.firstOrNull { it.id == edit.profileId }?.page(edit.pageId) != null
        _uiState.update {
            it.copy(editing = null, feedback = if (exists) it.feedback else "Esta página foi removida em outro aparelho.")
        }
        if (exists) editProfile(edit.profileId) { change(it, edit) }
    }

    private fun saveLocal() {
        val state = _uiState.value
        state.host?.let { repository.saveLocal(it, state.localDeck()) }
    }

    private fun DeckUiState.localDeck() = LocalDeck(profileId, local)

    /** Each save carries its own copy, so changing computers does not lose the last edit. */
    private fun saveShared(onSaved: () -> Unit = {}) {
        val host = _uiState.value.host ?: return
        val profiles = _uiState.value.shared
        pendingSaves++
        scope.launch {
            val failure = sharing.withLock {
                val result = attempt { repository.saveShared(host, SharedDeck(revisions[host.id] ?: 0, profiles)) }
                pendingSaves--
                result.onSuccess { revisions[host.id] = it.revision }.exceptionOrNull()
            }
            if (_uiState.value.host?.id != host.id) return@launch
            if (failure == null) {
                // An earlier failed save may have put an older copy on the screen.
                if (pendingSaves == 0) _uiState.update { it.copy(shared = profiles, isLoading = false).withValidPlace() }
                onSaved()
                return@launch
            }
            // Show what the computer really has instead of an edit that was not kept.
            val kept = repository.cachedShared(host)
            _uiState.update { state ->
                state.copy(
                    shared = kept.profiles,
                    feedback = "A alteração não foi salva. ${failure.message.orEmpty()}",
                ).keepingProfileOf(state).withValidPlace()
            }
            // Copies on this phone stay until the computer confirms what it has.
            reload(host)
        }
    }

    private fun loadChoices() = fetchChoices { host ->
        val apps = attempt { gateway.loadInstalledApps(host) }
        val devices = attempt { gateway.loadDevices(host) }
        return@fetchChoices {
            copy(
                apps = apps.getOrDefault(this.apps),
                audioDevices = devices.getOrDefault(audioDevices),
                choicesError = (apps.exceptionOrNull() ?: devices.exceptionOrNull())?.message,
            )
        }
    }

    private fun browse(path: String?) = fetchChoices { host ->
        val listing = attempt { gateway.browseMacFiles(host, path, DeckAction.SOUND_EXTENSIONS.toList()) }
        return@fetchChoices { copy(files = listing.getOrDefault(files), choicesError = listing.exceptionOrNull()?.message) }
    }

    /** Only the latest request counts, and only for the computer it was made to. */
    private fun fetchChoices(load: suspend (PairedHost) -> (DeckUiState.() -> DeckUiState)) {
        val host = _uiState.value.host ?: return
        choicesJob?.cancel()
        _uiState.update { it.copy(isLoadingChoices = true, choicesError = null) }
        choicesJob = scope.launch {
            val apply = load(host)
            _uiState.update { if (it.host?.id == host.id) it.apply().copy(isLoadingChoices = false) else it }
        }
    }

    /** A timer that was removed or changed must not ring later without its key. */
    private fun stopLostTimers(before: DeckProfile, after: DeckProfile?) {
        fun DeckProfile?.timers() = this?.pages.orEmpty().flatMap { it.keys }.mapNotNull { it.timer }.associate { it.extra to it.value }
        val kept = after.timers()
        before.timers().forEach { (id, value) -> if (kept[id] != value) clocks.reset(id) }
    }

    override fun onCleared() = clocks.dismissEnded()

    /** Another phone may link or remove the profile that is being changed here. */
    private fun DeckUiState.keepingProfileOf(before: DeckUiState): DeckUiState {
        val shown = before.profile?.id
        return when {
            shown == null || !(holdingProfile || isEditing || editing != null || recording != null) -> this
            profiles.any { it.id == shown } -> copy(followedId = shown)
            else -> copy(isEditing = false, movingSlot = null, folders = emptyList())
        }
    }

    private fun DeckUiState.withValidPlace(): DeckUiState = copy(
        pageIndex = pageIndex.coerceIn(0, ((profile?.mainPages?.size ?: 1) - 1).coerceAtLeast(0)),
        folders = folders.takeWhile { profile?.page(it) != null },
    )

    private companion object {
        const val COPY = " (cópia)"
        const val MIN_RECORDED_PAUSE_MS = 100
        const val MAX_RECORDED_PAUSE_MS = 5_000
    }

    private suspend fun <T> attempt(block: suspend () -> T): Result<T> = try {
        Result.success(block())
    } catch (error: CancellationException) {
        throw error
    } catch (error: Throwable) {
        Result.failure(error)
    }
}
