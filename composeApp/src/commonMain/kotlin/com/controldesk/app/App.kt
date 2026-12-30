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
import com.controldesk.app.ui.deck.ConnectComputer
import com.controldesk.app.ui.deck.DeckScreen
import com.controldesk.app.ui.deck.TimerEndedDialog
import com.controldesk.app.ui.pair.PairHostScreen
import com.controldesk.app.viewmodel.ConnectionViewModel
import com.controldesk.app.viewmodel.DeckIntent
import com.controldesk.app.viewmodel.DeckViewModel
import com.controldesk.app.viewmodel.PairHostViewModel
import org.koin.compose.viewmodel.koinViewModel

enum class AppScreen { Deck, Pair }

@Composable
fun App() {
    ControlDeskTheme {
        val panelMode = LocalPanelMode.current
        val connectionViewModel = koinViewModel<ConnectionViewModel>()
        val connection by connectionViewModel.uiState.collectAsStateWithLifecycle()
        val pairViewModel = koinViewModel<PairHostViewModel>()
        val pairState by pairViewModel.uiState.collectAsStateWithLifecycle()
        val deckViewModel = koinViewModel<DeckViewModel>()
        val deckState by deckViewModel.uiState.collectAsStateWithLifecycle()
        val deckTimers by deckViewModel.timers.collectAsStateWithLifecycle()
        var screen by rememberSaveable { mutableStateOf(AppScreen.Deck) }
        var showAdminPin by rememberSaveable { mutableStateOf(false) }

        fun openSettings() {
            if (panelMode.enabled && connection.hosts.isNotEmpty()) {
                showAdminPin = true
            } else {
                screen = AppScreen.Pair
            }
        }

        LaunchedEffect(connection.selected) { deckViewModel.onIntent(DeckIntent.SelectHost(connection.selected)) }

        PanelBackHandler(screen == AppScreen.Deck && (panelMode.enabled || deckState.folder != null)) {
            deckViewModel.onIntent(DeckIntent.CloseFolder)
        }
        PanelBackHandler(panelMode.enabled && screen == AppScreen.Pair) {
            screen = AppScreen.Deck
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

        when {
            screen == AppScreen.Pair -> PairHostScreen(
                uiState = pairState,
                onBack = { screen = AppScreen.Deck },
                onNameChange = pairViewModel::onNameChange,
                onHostChange = pairViewModel::onHostChange,
                onPortChange = pairViewModel::onPortChange,
                onPinChange = pairViewModel::onPinChange,
                onOsTypeChange = pairViewModel::onOsTypeChange,
                showLauncherHint = panelMode.enabled,
                onPair = {
                    pairViewModel.pair { host ->
                        connectionViewModel.select(host.id)
                        screen = AppScreen.Deck
                    }
                },
                onDiscover = pairViewModel::discoverAgents,
                onSelectDiscovered = pairViewModel::selectDiscoveredAgent,
                onRemoveHost = pairViewModel::removeHost,
            )
            deckState.host == null -> ConnectComputer(::openSettings)
            else -> DeckScreen(
                state = deckState,
                timers = deckTimers.active,
                connection = connection,
                onIntent = deckViewModel::onIntent,
                onSelectHost = connectionViewModel::select,
                onSettings = ::openSettings,
            )
        }
    }
}
