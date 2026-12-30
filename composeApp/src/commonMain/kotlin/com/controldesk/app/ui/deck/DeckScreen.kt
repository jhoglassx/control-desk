package com.controldesk.app.ui.deck

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Done
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.controldesk.app.panel.PanelBackHandler
import com.controldesk.app.theme.DeskColors
import com.controldesk.app.util.rememberBase64Image
import com.controldesk.app.util.rememberTextFilePicker
import com.controldesk.app.util.rememberTextFileSaver
import com.controldesk.app.viewmodel.ConnectionUiState
import com.controldesk.app.viewmodel.DeckIntent
import com.controldesk.app.viewmodel.DeckRecording
import com.controldesk.app.viewmodel.DeckTimer
import com.controldesk.app.viewmodel.DeckUiState
import com.controldesk.domain.model.DeckApp
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckPage
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.DeckProfile
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.model.fileName
import com.controldesk.domain.model.linkedTo
import com.controldesk.domain.model.takeWhole
import com.controldesk.domain.model.toFileText

private enum class DeckDialog { NewProfile, ProfileSettings, LinkApp, DeletePage }

@Composable
fun DeckScreen(
    state: DeckUiState,
    timers: Map<String, DeckTimer>,
    connection: ConnectionUiState,
    onIntent: (DeckIntent) -> Unit,
    onSelectHost: (String) -> Unit,
    onSettings: () -> Unit,
) {
    val host = state.host ?: return
    state.editing?.let { edit ->
        DeckKeyEditor(edit, state, host.osType, onIntent)
        return
    }
    // A dialog closes if its profile was removed on another phone.
    var dialog by remember(state.profile?.id) { mutableStateOf<DeckDialog?>(null) }
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(state.feedback) {
        state.feedback?.let {
            snackbar.showSnackbar(it)
            onIntent(DeckIntent.ClearFeedback)
        }
    }
    // A dialog is about the profile on the screen, which must not change under it.
    DisposableEffect(dialog != null) {
        onIntent(DeckIntent.HoldProfile(dialog != null))
        onDispose { onIntent(DeckIntent.HoldProfile(false)) }
    }
    val save = rememberTextFileSaver { onIntent(DeckIntent.ProfileSaved(it)) }
    val openProfile = rememberTextFilePicker { onIntent(DeckIntent.ReadProfile(it)) }
    state.importing?.let { ImportDialog(it, state.canShare, onIntent) }
    when (dialog) {
        DeckDialog.NewProfile -> NewProfileDialog(state.canShare, { dialog = null }) { name, onComputer ->
            dialog = null
            onIntent(DeckIntent.CreateProfile(name, onComputer))
        }
        DeckDialog.ProfileSettings -> state.profile?.let { ProfileDialog(it, state, onIntent, onLinkApp = { dialog = DeckDialog.LinkApp }, onExport = { save(it.fileName, it.toFileText()) }) { dialog = null } }
        DeckDialog.LinkApp -> LinkAppDialog(state, onIntent) { dialog = DeckDialog.ProfileSettings }
        DeckDialog.DeletePage -> ConfirmDialog(
            title = "Remover esta página?",
            text = "As teclas e pastas dela também serão removidas.",
            onDismiss = { dialog = null },
        ) {
            dialog = null
            onIntent(DeckIntent.DeletePage)
        }
        null -> Unit
    }

    Scaffold(
        modifier = Modifier.fillMaxSize().background(DeskColors.ScreenGradient),
        containerColor = Color.Transparent,
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).padding(horizontal = 8.dp)) {
            val recording = state.recording
            if (recording != null) RecordingBar(state, recording, onIntent)
            else DeckTopBar(state, connection.hosts, onIntent, onSelectHost, onSettings, openProfile) { dialog = it }
            if (connection.isLost) {
                Text(
                    "Sem conexão com ${host.name}. Procurando na rede…",
                    color = DeskColors.Warning,
                    fontSize = 13.sp,
                    modifier = Modifier.align(Alignment.CenterHorizontally),
                )
            }
            val profile = state.profile
            when {
                profile != null -> DeckPages(profile, state, timers, connection.volumeMuted, connection.micMuted, onIntent, Modifier.weight(1f))
                state.isLoading -> Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) { CircularProgressIndicator() }
                else -> EmptyDeck(Modifier.weight(1f), openProfile) { dialog = DeckDialog.NewProfile }
            }
            if (state.isEditing && profile != null) {
                Text(
                    if (state.movingSlot == null) "Toque para editar. Segure para mover." else "Toque na nova posição.",
                    color = DeskColors.TextMuted,
                    fontSize = 13.sp,
                    modifier = Modifier.align(Alignment.CenterHorizontally),
                )
                if (state.folder == null) {
                    Row(Modifier.align(Alignment.CenterHorizontally)) {
                        TextButton(onClick = { onIntent(DeckIntent.AddPage) }) { Text("Adicionar página") }
                        if (profile.mainPages.size > 1) {
                            TextButton(onClick = { dialog = DeckDialog.DeletePage }) { Text("Remover página", color = DeskColors.Danger) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DeckTopBar(
    state: DeckUiState,
    hosts: List<PairedHost>,
    onIntent: (DeckIntent) -> Unit,
    onSelectHost: (String) -> Unit,
    onSettings: () -> Unit,
    onImport: () -> Unit,
    onDialog: (DeckDialog) -> Unit,
) {
    var menu by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        if (state.folder != null) {
            BarButton("Sair da pasta", onClick = { onIntent(DeckIntent.CloseFolder) }) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, null, tint = DeskColors.TextPrimary)
            }
        }
        Box(Modifier.weight(1f)) {
            TextButton(onClick = { menu = true }) {
                Text(
                    state.folder?.name?.ifBlank { "Pasta" } ?: state.profile?.name ?: state.host?.name.orEmpty(),
                    color = DeskColors.TextPrimary,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Icon(Icons.Default.ArrowDropDown, null, tint = DeskColors.TextMuted)
            }
            DropdownMenu(menu, onDismissRequest = { menu = false }) {
                state.profiles.forEach { profile ->
                    val place = if (state.shared.any { it.id == profile.id }) "No computador" else "Só neste aparelho"
                    DropdownMenuItem(
                        text = {
                            Column {
                                Text(profile.name)
                                Text(place, fontSize = 12.sp, color = DeskColors.TextMuted)
                            }
                        },
                        trailingIcon = { if (profile.id == state.profile?.id) Icon(Icons.Default.Done, "Selecionado") },
                        onClick = { menu = false; onIntent(DeckIntent.SelectProfile(profile.id)) },
                    )
                }
                if (state.profile != null) {
                    DropdownMenuItem({ Text("Configurar este perfil") }, onClick = { menu = false; onDialog(DeckDialog.ProfileSettings) })
                }
                DropdownMenuItem({ Text("Novo perfil") }, onClick = { menu = false; onDialog(DeckDialog.NewProfile) })
                DropdownMenuItem({ Text("Importar perfil") }, onClick = { menu = false; onImport() })
                if (hosts.size > 1) {
                    HorizontalDivider()
                    hosts.forEach { host ->
                        DropdownMenuItem(
                            text = { Text(host.name) },
                            trailingIcon = { if (host.id == state.host?.id) Icon(Icons.Default.Done, "Selecionado") },
                            onClick = { menu = false; onSelectHost(host.id) },
                        )
                    }
                }
            }
        }
        if (state.profile != null) {
            BarButton(if (state.isEditing) "Concluir edição" else "Editar deck", { onIntent(DeckIntent.SetEditing(!state.isEditing)) }) {
                if (state.isEditing) Icon(Icons.Default.Done, null, tint = DeskColors.Mint)
                else Icon(Icons.Default.Edit, null, tint = DeskColors.TextPrimary)
            }
        }
        BarButton("Configurações", onSettings) { Icon(Icons.Default.Settings, null, tint = DeskColors.TextPrimary) }
    }
}

@Composable
private fun RecordingBar(state: DeckUiState, recording: DeckRecording, onIntent: (DeckIntent) -> Unit) = Column(Modifier.fillMaxWidth()) {
    var discarding by remember { mutableStateOf(false) }
    fun discard() {
        if (recording.count > 0) discarding = true else onIntent(DeckIntent.StopRecording(keep = false))
    }
    PanelBackHandler(true) { if (state.folder != null) onIntent(DeckIntent.CloseFolder) else discard() }
    if (discarding) {
        ConfirmDialog("Descartar a gravação?", "As ações gravadas não vão para a tecla.", { discarding = false }, confirm = "Descartar") {
            onIntent(DeckIntent.StopRecording(keep = false))
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (state.folder != null) {
            BarButton("Sair da pasta", onClick = { onIntent(DeckIntent.CloseFolder) }) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, null, tint = DeskColors.TextPrimary)
            }
        }
        Text(
            "Gravando: ${recording.count} " + if (recording.count == 1) "ação" else "ações",
            Modifier.weight(1f).padding(start = 12.dp).semantics { liveRegion = LiveRegionMode.Polite },
            color = DeskColors.Danger,
            fontWeight = FontWeight.SemiBold,
        )
        TextButton(::discard) { Text("Cancelar") }
        TextButton({ onIntent(DeckIntent.StopRecording(keep = true)) }, enabled = recording.count > 0 && state.runningSlots.isEmpty()) { Text("Concluir") }
    }
    Text(
        "Use as teclas na ordem desejada. Elas funcionam de verdade no computador.",
        Modifier.padding(horizontal = 12.dp),
        color = DeskColors.TextMuted,
        fontSize = 13.sp,
    )
}

@Composable
private fun BarButton(description: String, onClick: () -> Unit, icon: @Composable () -> Unit) {
    IconButton(onClick, Modifier.semantics { contentDescription = description }, content = icon)
}

@Composable
private fun DeckPages(
    profile: DeckProfile,
    state: DeckUiState,
    timers: Map<String, DeckTimer>,
    volumeMuted: Boolean,
    micMuted: Boolean,
    onIntent: (DeckIntent) -> Unit,
    modifier: Modifier,
) {
    val folder = state.folder
    if (folder != null) {
        DeckGrid(profile, folder, state, timers, volumeMuted, micMuted, onIntent, modifier)
        return
    }
    val pages = profile.mainPages
    Column(modifier) {
        key(profile.id) {
            val pager = rememberPagerState(state.pageIndex.coerceIn(0, (pages.size - 1).coerceAtLeast(0))) { pages.size }
            val current by rememberUpdatedState(state.pageIndex)
            LaunchedEffect(state.pageIndex, pages.size) {
                if (pager.currentPage != state.pageIndex && state.pageIndex < pages.size) pager.animateScrollToPage(state.pageIndex)
            }
            LaunchedEffect(pager) {
                snapshotFlow { pager.settledPage }.collect { if (it != current) onIntent(DeckIntent.ShowPage(it)) }
            }
            HorizontalPager(pager, Modifier.weight(1f)) { index ->
                pages.getOrNull(index)?.let { DeckGrid(profile, it, state, timers, volumeMuted, micMuted, onIntent, Modifier.fillMaxSize()) }
            }
            if (pages.size > 1) {
                Row(
                    Modifier.align(Alignment.CenterHorizontally).padding(8.dp)
                        .semantics { contentDescription = "Página ${pager.currentPage + 1} de ${pages.size}" },
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    pages.indices.forEach {
                        Box(Modifier.size(7.dp).clip(CircleShape).background(if (it == pager.currentPage) DeskColors.TextPrimary else DeskColors.Stroke))
                    }
                }
            }
        }
    }
}

@Composable
private fun DeckGrid(
    profile: DeckProfile,
    page: DeckPage,
    state: DeckUiState,
    timers: Map<String, DeckTimer>,
    volumeMuted: Boolean,
    micMuted: Boolean,
    onIntent: (DeckIntent) -> Unit,
    modifier: Modifier,
) {
    BoxWithConstraints(modifier.fillMaxWidth().padding(4.dp), Alignment.Center) {
        val landscape = maxWidth > maxHeight
        fun side(columns: Int, rows: Int) = minOf((maxWidth - GAP * (columns - 1)) / columns, (maxHeight - GAP * (rows - 1)) / rows)
        // Lying down, the grid turns too when that makes the keys larger.
        val turned = landscape && side(profile.rows, profile.columns) > side(profile.columns, profile.rows)
        val (columns, rows) = if (turned) profile.rows to profile.columns else profile.columns to profile.rows
        val side = side(columns, rows)
        Column(verticalArrangement = Arrangement.spacedBy(GAP)) {
            repeat(rows) { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(GAP)) {
                    repeat(columns) { column ->
                        val slot = row * columns + column
                        val stored = page.keyAt(slot)
                        val alternate = !state.isEditing && stored?.next?.id in state.alternated
                        val key = stored?.showing(alternate)
                        DeckKeyTile(
                            key = key,
                            timer = stored?.timer?.let { timers[it.extra] },
                            hasTimer = stored?.timer != null,
                            alternate = alternate,
                            editing = state.isEditing,
                            moving = state.movingSlot == slot,
                            running = (page.id to slot) in state.runningSlots,
                            status = keyStatus(stored?.reportedAction(alternate), volumeMuted, micMuted, state.obs),
                            onClick = { onIntent(DeckIntent.Press(page.id, slot)) },
                            onDoubleClick = { onIntent(DeckIntent.Press(page.id, slot, DeckPress.DOUBLE_TAP)) },
                            onLongClick = {
                                onIntent(if (state.isEditing) DeckIntent.PickUp(slot) else DeckIntent.Press(page.id, slot, DeckPress.HOLD))
                            },
                            modifier = Modifier.size(side),
                        )
                    }
                }
            }
        }
    }
}

private val GAP = 8.dp

/** Keeps the text readable whatever the picture. */
private val CaptionOverPhoto =
    Modifier.background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(6.dp)).padding(horizontal = 5.dp, vertical = 1.dp)

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun DeckKeyTile(
    key: DeckKey?,
    editing: Boolean,
    moving: Boolean,
    running: Boolean,
    status: KeyStatus?,
    onClick: () -> Unit,
    onDoubleClick: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
    timer: DeckTimer? = null,
    /** Also true while an alternating key shows its other side. */
    hasTimer: Boolean = false,
    alternate: Boolean = false,
) {
    val haptics = LocalHapticFeedback.current
    val shape = RoundedCornerShape(14.dp)
    val action = key?.mainAction
    val border = when {
        moving -> DeskColors.Mint
        else -> status?.color ?: DeskColors.Stroke
    }
    val name = key?.title?.ifBlank { null } ?: when {
        key == null -> "Tecla vazia"
        else -> action?.label?.ifBlank { null } ?: deckActionNames.firstOrNull { it.first == action?.type }?.second ?: "Tecla sem título"
    }
    var tile = modifier.clip(shape)
        .background(if (key == null) DeskColors.Surface.copy(alpha = 0.45f) else deckColor(key.color))
        .border(if (moving || status != null) 2.dp else 1.dp, border, shape)
    if (key != null || editing) {
        tile = tile
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = when {
                    editing -> "Mover"
                    key?.hold.isNullOrEmpty() -> "Zerar o tempo"
                    else -> "Segurar"
                },
                // Waiting for a second tap delays the first, so only keys that use it do.
                onDoubleClick = if (!editing && !key?.doubleTap.isNullOrEmpty()) {
                    { haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove); onDoubleClick() }
                } else {
                    null
                },
                onLongClick = if (key != null && (editing || key.hold.isNotEmpty() || hasTimer)) {
                    { haptics.performHapticFeedback(HapticFeedbackType.LongPress); onLongClick() }
                } else {
                    null
                },
                onClick = { haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove); onClick() },
            )
            .semantics { contentDescription = when {
                    status != null -> "$name, ${status.text}"
                    timer != null -> "$name, ${clockText(timer.seconds)}" + if (timer.running) "" else ", pausado"
                    else -> name
                }
                if (alternate) stateDescription = "2ª vez"
                if (!editing && !key?.doubleTap.isNullOrEmpty()) {
                    customActions = listOf(CustomAccessibilityAction("Toque duplo") { onDoubleClick(); true })
                }
            }
    }
    val photo = rememberBase64Image(key?.photo)
    Box(tile, Alignment.Center) {
        if (photo != null) Image(photo, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        if (key == null) {
            if (editing) Icon(Icons.Default.Add, null, tint = DeskColors.TextMuted)
            return@Box
        }
        Column(
            Modifier.fillMaxSize().padding(6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            val picture = rememberBase64Image(key.image)
            Box(Modifier.weight(1f), Alignment.Center) {
                when {
                    timer != null -> Text(
                        clockText(timer.seconds),
                        if (photo != null) CaptionOverPhoto else Modifier,
                        color = if (timer.running) DeskColors.TextPrimary else DeskColors.TextMuted,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                    )
                    photo != null -> Unit
                    key.symbol.isNotBlank() -> Text(key.symbol, fontSize = 28.sp, maxLines = 1)
                    picture != null -> Image(picture, null, Modifier.size(44.dp))
                    else -> Icon(deckIcon(action, status?.off == true), null, Modifier.size(32.dp), tint = status?.color ?: DeskColors.TextPrimary)
                }
            }
            if (key.title.isNotBlank()) {
                Text(
                    key.title,
                    if (photo != null) CaptionOverPhoto else Modifier,
                    color = DeskColors.TextPrimary,
                    fontSize = 12.sp,
                    lineHeight = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    textAlign = TextAlign.Center,
                )
            }
        }
        if (running) CircularProgressIndicator(Modifier.align(Alignment.TopEnd).padding(6.dp).size(14.dp), strokeWidth = 2.dp)
    }
}

@Composable
internal fun TimerEndedDialog(titles: List<String>, onDismiss: () -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text("Tempo esgotado") },
    text = { Text(titles.joinToString("\n") { it.ifBlank { "Temporizador" } }) },
    confirmButton = { TextButton(onClick = onDismiss) { Text("Parar") } },
)

@Composable
private fun EmptyDeck(modifier: Modifier, onImport: () -> Unit, onCreate: () -> Unit) {
    Column(
        modifier.fillMaxWidth().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
    ) {
        Text("Crie seu deck", color = DeskColors.TextPrimary, fontSize = 22.sp, fontWeight = FontWeight.SemiBold)
        Text(
            "Ele começa com teclas de música, volume e microfone. Depois, coloque o que quiser em cada uma.",
            color = DeskColors.TextMuted,
            textAlign = TextAlign.Center,
        )
        Button(onClick = onCreate) { Text("Criar deck") }
        TextButton(onImport) { Text("Importar perfil") }
    }
}

@Composable
private fun PlacePicker(onComputer: Boolean, canShare: Boolean, onChange: (Boolean) -> Unit) {
    Column {
        Text("Guardar", color = DeskColors.TextMuted, fontSize = 13.sp)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(onComputer, { onChange(true) }, { Text("No computador") }, enabled = canShare)
            FilterChip(!onComputer, { onChange(false) }, { Text("Só neste aparelho") })
        }
        Text(
            when {
                !canShare -> "Atualize o Control Desk no computador para usar o deck."
                onComputer -> "Todos os seus aparelhos usam o mesmo perfil."
                else -> "Os outros aparelhos não veem este perfil. Ele não volta se você conectar este computador de novo com outro endereço."
            },
            color = DeskColors.TextMuted,
            fontSize = 13.sp,
        )
    }
}

@Composable
private fun NewProfileDialog(canShare: Boolean, onDismiss: () -> Unit, onCreate: (String, Boolean) -> Unit) {
    var name by remember { mutableStateOf("") }
    var onComputer by remember { mutableStateOf(canShare) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Novo perfil") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(name, { name = it.takeWhole(DeckProfile.MAX_NAME) }, label = { Text("Nome") }, placeholder = { Text("Meu deck") }, singleLine = true)
                PlacePicker(onComputer, canShare) { onComputer = it }
            }
        },
        confirmButton = { TextButton(onClick = { onCreate(name, onComputer) }) { Text("Criar") } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancelar") } },
    )
}

@Composable
private fun ImportDialog(profile: DeckProfile, canShare: Boolean, onIntent: (DeckIntent) -> Unit) {
    var onComputer by rememberSaveable { mutableStateOf(canShare) }
    AlertDialog(
        onDismissRequest = { onIntent(DeckIntent.CancelImport) },
        title = { Text("Importar “${profile.name}”?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("${profile.pages.sumOf { it.keys.size }} tecla(s). Elas podem abrir programas, digitar e enviar pedidos: só importe de quem você confia.")
                PlacePicker(onComputer, canShare) { onComputer = it }
            }
        },
        confirmButton = { TextButton({ onIntent(DeckIntent.ImportProfile(onComputer)) }) { Text("Importar") } },
        dismissButton = { TextButton({ onIntent(DeckIntent.CancelImport) }) { Text("Cancelar") } },
    )
}

@Composable
private fun Stepper(label: String, value: Int, max: Int, onChange: (Int) -> Unit) = Row(verticalAlignment = Alignment.CenterVertically) {
    Text(label, Modifier.weight(1f))
    IconButton({ onChange(value - 1) }, enabled = value > 1) { Icon(Icons.Default.Remove, "Menos ${label.lowercase()}") }
    Text("$value", Modifier.width(24.dp).semantics { contentDescription = "$value ${label.lowercase()}" }, textAlign = TextAlign.Center)
    IconButton({ onChange(value + 1) }, enabled = value < max) { Icon(Icons.Default.Add, "Mais ${label.lowercase()}") }
}

@Composable
private fun ProfileDialog(
    profile: DeckProfile,
    state: DeckUiState,
    onIntent: (DeckIntent) -> Unit,
    onLinkApp: () -> Unit,
    onExport: (DeckProfile) -> Unit,
    onDismiss: () -> Unit,
) {
    var name by remember(profile.id) { mutableStateOf(profile.name) }
    var deleting by remember { mutableStateOf(false) }
    var exporting by remember { mutableStateOf(false) }
    if (deleting) {
        ConfirmDialog(
            title = "Apagar “${profile.name}”?",
            text = if (state.isShared) "Ele some de todos os seus aparelhos. Não dá para desfazer." else "Não dá para desfazer.",
            onDismiss = { deleting = false },
        ) {
            onDismiss()
            onIntent(DeckIntent.DeleteProfile)
        }
        return
    }
    if (exporting) {
        AlertDialog(
            onDismissRequest = { exporting = false },
            title = { Text("Exportar “${profile.name}”?") },
            text = {
                Text("O arquivo leva tudo o que está no perfil, sem proteção: textos, endereços, imagens e senhas ou chaves de pedidos HTTP. Só envie a quem pode ver isso.")
            },
            confirmButton = { TextButton({ onDismiss(); onExport(profile) }) { Text("Salvar arquivo") } },
            dismissButton = { TextButton({ exporting = false }) { Text("Cancelar") } },
        )
        return
    }
    fun rename() {
        if (name.trim() != profile.name) onIntent(DeckIntent.RenameProfile(name))
    }
    fun close() {
        rename()
        onDismiss()
    }
    AlertDialog(
        onDismissRequest = ::close,
        title = { Text("Configurar perfil") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(name, { name = it.takeWhole(DeckProfile.MAX_NAME) }, label = { Text("Nome") }, singleLine = true)
                Text("Teclas por página: ${profile.columns * profile.rows}", color = DeskColors.TextMuted, fontSize = 13.sp)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    DeckProfile.SIZES.forEach { (columns, rows) ->
                        FilterChip(
                            selected = profile.columns == columns && profile.rows == rows,
                            onClick = { onIntent(DeckIntent.ResizeProfile(columns, rows)) },
                            label = { Text("${columns * rows}") },
                        )
                    }
                }
                Stepper("Colunas", profile.columns, DeckProfile.MAX_COLUMNS) { onIntent(DeckIntent.ResizeProfile(it, profile.rows)) }
                Stepper("Linhas", profile.rows, DeckProfile.MAX_ROWS) { onIntent(DeckIntent.ResizeProfile(profile.columns, it)) }
                Text("Com o aparelho em pé. As teclas mantêm a ordem.", color = DeskColors.TextMuted, fontSize = 13.sp)
                if (profile.hiddenKeys > 0) {
                    Text("${profile.hiddenKeys} tecla(s) não cabem neste tamanho. Elas voltam se você aumentar.", color = DeskColors.Warning, fontSize = 13.sp)
                }
                LinkedApps(profile, onIntent) { rename(); onLinkApp() }
                PlacePicker(state.isShared, state.canShare) { onIntent(DeckIntent.MoveProfile(it)) }
                FlowRow {
                    TextButton({ rename(); onDismiss(); onIntent(DeckIntent.DuplicateProfile) }) { Text("Duplicar perfil") }
                    TextButton({ exporting = true }) { Text("Exportar perfil") }
                }
                TextButton(onClick = { deleting = true }) { Text("Apagar perfil", color = DeskColors.Danger) }
            }
        },
        confirmButton = { TextButton(onClick = ::close) { Text("Concluir") } },
    )
}

@Composable
private fun LinkedApps(profile: DeckProfile, onIntent: (DeckIntent) -> Unit, onLinkApp: () -> Unit) = Column {
    Text("Aparecer junto com um aplicativo", color = DeskColors.TextMuted, fontSize = 13.sp)
    profile.apps.forEach { app ->
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(app.name, Modifier.weight(1f))
            IconButton({ onIntent(DeckIntent.UnlinkApp(app)) }) { Icon(Icons.Default.Close, "Não usar com ${app.name}", tint = DeskColors.TextMuted) }
        }
    }
    TextButton(onLinkApp) { Text("Escolher aplicativo") }
    Text(
        if (profile.apps.isEmpty()) "O perfil aparece sozinho quando você usa o aplicativo no computador."
        else "Em outros aplicativos, volta o último perfil que você escolheu.",
        color = DeskColors.TextMuted,
        fontSize = 13.sp,
    )
}

/** Applications in use come first: their identity is exactly the one the computer reports. */
@Composable
private fun LinkAppDialog(state: DeckUiState, onIntent: (DeckIntent) -> Unit, onDismiss: () -> Unit) {
    var search by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { onIntent(DeckIntent.LoadChoices) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Qual aplicativo?") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(search, { search = it }, label = { Text("Procurar") }, singleLine = true)
                val openNames = state.openApps.map { it.name.lowercase() }.toSet()
                val others = state.apps.filter { it.name.lowercase() !in openNames }
                fun List<PinnedAppShortcut>.found() = filter { it.name.contains(search.trim(), ignoreCase = true) }
                @Composable
                fun AppChoice(app: PinnedAppShortcut) {
                    val owner = state.profiles.linkedTo(app.name, app.bundlePath)
                    AppRow(app, owner?.let { "Já usa o perfil ${it.name}" }) {
                        onIntent(DeckIntent.LinkApp(DeckApp(app.name, app.bundlePath)))
                        onDismiss()
                    }
                }
                LazyColumn(Modifier.heightIn(max = 340.dp)) {
                    if (state.openApps.found().isNotEmpty()) item { Text("Abertos agora", color = DeskColors.TextMuted, fontSize = 13.sp) }
                    items(state.openApps.found(), key = { "open:" + it.id }) { AppChoice(it) }
                    item { Choices(state) { if (others.found().isNotEmpty()) Text("Outros", color = DeskColors.TextMuted, fontSize = 13.sp) } }
                    if (!state.isLoadingChoices) items(others.found(), key = { it.id }) { AppChoice(it) }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Cancelar") } },
    )
}

@Composable
internal fun ConfirmDialog(title: String, text: String, onDismiss: () -> Unit, confirm: String = "Remover", onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = { TextButton(onClick = onConfirm) { Text(confirm, color = DeskColors.Danger) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Cancelar") } },
    )
}
