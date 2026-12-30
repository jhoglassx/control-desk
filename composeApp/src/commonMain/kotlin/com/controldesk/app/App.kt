package com.controldesk.app

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.controldesk.app.panel.LocalPanelMode
import com.controldesk.app.panel.PanelBackHandler
import com.controldesk.app.theme.ControlDeskTheme
import com.controldesk.app.ui.admin.AdminPinDialog
import com.controldesk.app.ui.deck.DeckScreen
import com.controldesk.app.ui.deck.TimerEndedDialog
import com.controldesk.app.ui.desk.DeskScreen
import com.controldesk.app.ui.desk.PinnedAppsScreen
import com.controldesk.app.ui.pair.PairHostScreen
import com.controldesk.app.viewmodel.DeckIntent
import com.controldesk.app.viewmodel.DeckViewModel
import com.controldesk.app.viewmodel.DeskViewModel
import com.controldesk.app.viewmodel.DeskIntent
import com.controldesk.app.viewmodel.PairHostViewModel
import com.controldesk.app.viewmodel.PinnedAppsIntent
import com.controldesk.app.viewmodel.PinnedAppsViewModel
import org.koin.compose.viewmodel.koinViewModel

enum class AppScreen { Deck, Desk, Pair, PinnedApps }

@Composable
fun App() {
    ControlDeskTheme {
        val panelMode = LocalPanelMode.current
        val deskViewModel = koinViewModel<DeskViewModel>()
        val pinnedAppsViewModel = koinViewModel<PinnedAppsViewModel>()
        val pairViewModel = koinViewModel<PairHostViewModel>()
        val deskState by deskViewModel.uiState.collectAsStateWithLifecycle()
        val pinnedAppsState by pinnedAppsViewModel.uiState.collectAsStateWithLifecycle()
        val deckViewModel = koinViewModel<DeckViewModel>()
        val deckState by deckViewModel.uiState.collectAsStateWithLifecycle()
        val deckTimers by deckViewModel.timers.collectAsStateWithLifecycle()
        val pairState by pairViewModel.uiState.collectAsStateWithLifecycle()
        var screen by rememberSaveable { mutableStateOf(AppScreen.Deck) }
        // Settings return to where they were opened from.
        var home by rememberSaveable { mutableStateOf(AppScreen.Deck) }
        var showAdminPin by rememberSaveable { mutableStateOf(false) }

        fun openAdminSettings() {
            if (panelMode.enabled && deskState.hasHosts) {
                showAdminPin = true
            } else {
                screen = AppScreen.Pair
            }
        }

        fun showHome(target: AppScreen) {
            home = target
            screen = target
        }

        val selectedHost = deskState.selectedHost
        LaunchedEffect(selectedHost?.id, selectedHost?.token) { deckViewModel.onIntent(DeckIntent.SelectHost(selectedHost)) }

        PanelBackHandler(panelMode.enabled && screen == AppScreen.Desk) { }
        PanelBackHandler(screen == AppScreen.Deck && (panelMode.enabled || deckState.folder != null)) {
            deckViewModel.onIntent(DeckIntent.CloseFolder)
        }
        PanelBackHandler(panelMode.enabled && screen == AppScreen.Pair) {
            screen = home
        }
        PanelBackHandler(panelMode.enabled && screen == AppScreen.PinnedApps) {
            if (pinnedAppsState.selectedAppId != null) {
                pinnedAppsViewModel.onIntent(PinnedAppsIntent.CancelPathSelection)
            } else {
                screen = AppScreen.Desk
            }
        }

        if (showAdminPin) {
            AdminPinDialog(
                onDismiss = { showAdminPin = false },
                onSuccess = {
                    showAdminPin = false
                    screen = AppScreen.Pair
                },
            )
        }

        if (deckTimers.ended.isNotEmpty()) TimerEndedDialog(deckTimers.ended) { deckViewModel.onIntent(DeckIntent.DismissTimers) }

        // Without a computer both home screens show how to connect one.
        when (if (screen == AppScreen.Deck && deckState.host == null) AppScreen.Desk else screen) {
            AppScreen.Deck -> DeckScreen(
                state = deckState,
                timers = deckTimers.active,
                hosts = deskState.hosts,
                volumeMuted = deskState.volumeMuted,
                micMuted = deskState.micMuted,
                onIntent = deckViewModel::onIntent,
                onSelectHost = deskViewModel::selectHost,
                onShowApps = { showHome(AppScreen.Desk) },
                onSettings = ::openAdminSettings,
            )
            AppScreen.Desk -> DeskScreen(
                onShowDeck = { showHome(AppScreen.Deck) },
                onSelectWindow = { deskViewModel.onIntent(DeskIntent.SelectWindow(it)) },
                onDismissWindowSelection = { deskViewModel.onIntent(DeskIntent.DismissWindowSelection) },
                uiState = deskState,
                onPairHost = ::openAdminSettings,
                onManageHosts = ::openAdminSettings,
                onAdminAccessRequest = ::openAdminSettings,
                onManageShortcuts = {
                    deskState.selectedHost?.let { host ->
                        pinnedAppsViewModel.onIntent(PinnedAppsIntent.LoadInstalledApps(host))
                    }
                    screen = AppScreen.PinnedApps
                },
                onToggleReorganizeApps = { enabled ->
                    deskViewModel.onIntent(DeskIntent.SetReorganizingApps(enabled))
                },
                onSelectAppForReorder = { appId, cellWidth, cellHeight ->
                    deskViewModel.onIntent(DeskIntent.SelectAppForReorder(appId, cellWidth, cellHeight))
                },
                onMoveSelectedAppBy = { deltaX, deltaY ->
                    deskViewModel.onIntent(DeskIntent.MoveSelectedAppBy(deltaX, deltaY))
                },
                onPreviewAppGridPositions = { positions ->
                    deskViewModel.onIntent(DeskIntent.PreviewAppGridPositions(positions))
                },
                onFinishAppReorderDrag = { deskViewModel.onIntent(DeskIntent.FinishAppReorderDrag) },
                onResizeAppTile = { buttonId -> deskViewModel.onIntent(DeskIntent.ResizeAppTile(buttonId)) },
                onRefresh = deskViewModel::refreshRunningApps,
                onSelectHost = deskViewModel::selectHost,
                onDeviceIntent = deskViewModel::onIntent,
                onAppClick = deskViewModel::onButtonClick,
                onAppClose = deskViewModel::onAppClose,
                onVolumeChange = deskViewModel::onVolumeLevelChange,
                onVolumeChangeFinished = deskViewModel::onVolumeAdjustFinished,
                onMuteClick = deskViewModel::onVolumeKnobClick,
                onMicChange = deskViewModel::onMicLevelChange,
                onMicChangeFinished = deskViewModel::onMicAdjustFinished,
                onMicClick = deskViewModel::onMicKnobClick,
                onClearFeedback = deskViewModel::clearFeedback,
            )
            AppScreen.PinnedApps -> deskState.selectedHost?.let { host ->
                PinnedAppsScreen(
                    host = host,
                    state = pinnedAppsState,
                    onBack = { screen = AppScreen.Desk },
                    onIntent = pinnedAppsViewModel::onIntent,
                )
            }
            AppScreen.Pair -> PairHostScreen(
                uiState = pairState,
                onBack = { screen = home },
                onNameChange = pairViewModel::onNameChange,
                onHostChange = pairViewModel::onHostChange,
                onPortChange = pairViewModel::onPortChange,
                onPinChange = pairViewModel::onPinChange,
                onOsTypeChange = pairViewModel::onOsTypeChange,
                showLauncherHint = panelMode.enabled,
                onPair = {
                    pairViewModel.pair {
                        deskViewModel.refreshHosts()
                        screen = home
                    }
                },
                onDiscover = pairViewModel::discoverAgents,
                onSelectDiscovered = pairViewModel::selectDiscoveredAgent,
                onRemoveHost = pairViewModel::removeHost,
            )
        }
    }
}
