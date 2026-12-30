package com.controldesk.app.ui.deck

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.RadioButtonChecked
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.controldesk.app.panel.PanelBackHandler
import com.controldesk.app.theme.DeskColors
import com.controldesk.app.util.rememberBase64Image
import com.controldesk.app.util.rememberPicturePicker
import com.controldesk.app.viewmodel.DeckIntent
import com.controldesk.app.viewmodel.DeckKeyEdit
import com.controldesk.app.viewmodel.DeckUiState
import com.controldesk.domain.model.DeckAction
import com.controldesk.domain.model.DeckActionType
import com.controldesk.domain.model.DeckHttp
import com.controldesk.domain.model.DeckKey
import com.controldesk.domain.model.DeckNext
import com.controldesk.domain.model.DeckPress
import com.controldesk.domain.model.DeviceKind
import com.controldesk.domain.model.MacFileEntry
import com.controldesk.domain.model.MacFileListing
import com.controldesk.domain.model.ObsCommand
import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.takeWhole
import com.controldesk.domain.model.PinnedAppShortcut
import com.controldesk.domain.model.deckId
import kotlinx.serialization.json.Json

@Composable
internal fun DeckKeyEditor(edit: DeckKeyEdit, state: DeckUiState, os: OsType, onIntent: (DeckIntent) -> Unit) {
    val original = edit.original
    // The view model keeps a copy, so turning the phone does not lose the edit.
    var draft by remember(original) { mutableStateOf(edit.draft) }
    LaunchedEffect(draft) { onIntent(DeckIntent.ChangeDraft(draft)) }
    var choosing by rememberSaveable { mutableStateOf(draft.allActions.isEmpty()) }
    var press by rememberSaveable { mutableStateOf(edit.press ?: DeckPress.entries.firstOrNull { draft.actionsFor(it).isNotEmpty() } ?: DeckPress.TAP) }
    val steps = draft.actionsFor(press)
    // A key that alternates has a second appearance, edited together with its second actions.
    val alternate = press == DeckPress.NEXT_TAP
    val shown = draft.showing(alternate)
    fun look(change: DeckKey.() -> DeckKey) { draft = draft.withLook(alternate, shown.change()) }
    var pictureFailed by remember { mutableStateOf(false) }
    // A photo kept in the cloud takes a while, and belongs to the side it was chosen for.
    var readingPicture by remember { mutableStateOf(false) }
    var pictureIsAlternate by rememberSaveable { mutableStateOf(false) }
    val pickPicture = rememberPicturePicker(onReading = { readingPicture = true }) { picture ->
        readingPicture = false
        pictureFailed = picture == null
        if (picture != null) draft = draft.withLook(pictureIsAlternate, draft.showing(pictureIsAlternate).copy(photo = picture))
    }
    var confirmingLoss by remember { mutableStateOf(false) }
    val opened = draft.allActions.filter { it.type == DeckActionType.FOLDER }.map { it.value }
    val removedFolders = original.allActions.filter { it.type == DeckActionType.FOLDER && it.value !in opened }
    var configuring by rememberSaveable(stateSaver = StepSaver) { mutableStateOf<Pair<Int, DeckAction>?>(null) }
    val exists = original.allActions.isNotEmpty()
    PanelBackHandler(true) { onIntent(DeckIntent.CloseEditor) }

    /** Fills title and picture from the first action, unless the user already chose them. */
    fun put(index: Int, action: DeckAction, picture: String?) {
        // The key looks like the first thing it does: tapping comes before double tap and holding.
        val sameLook = if (alternate) listOf(press) else DeckPress.entries - DeckPress.NEXT_TAP
        val leads = sameLook.takeWhile { it != press }.all { draft.actionsFor(it).isEmpty() }
        val main = leads && index == 0
        val lead = sameLook.firstNotNullOfOrNull { draft.actionsFor(it).firstOrNull() }
        val replacesTitle = shown.title.isBlank() || (main && shown.title == lead?.label)
        val changed = steps.toMutableList().apply { if (index < size) set(index, action) else add(action) }
        val look = shown.copy(
            title = if (replacesTitle && action.type != DeckActionType.DELAY) action.label else shown.title,
            image = if (main) picture else shown.image ?: picture.takeIf { leads },
        )
        draft = draft.withActions(press, changed).withLook(alternate, look)
    }

    if (choosing) {
        ChooseActionDialog(
            onDismiss = { choosing = false; if (draft.allActions.isEmpty()) onIntent(DeckIntent.CloseEditor) },
            // Leaving the editor now would lose the picture that is being opened.
            onRecord = if (readingPicture) null else ({ onIntent(DeckIntent.Record(draft, press)) }),
        ) { type ->
            choosing = false
            val name = deckActionNames.first { it.first == type }.second
            when (type) {
                DeckActionType.FOLDER -> put(steps.size, removedFolders.firstOrNull() ?: DeckAction(type, label = name), null)
                // Its identity goes with the key when it moves.
                DeckActionType.STOPWATCH -> put(steps.size, DeckAction(type, extra = deckId(), label = name), null)
                in SIMPLE_ACTIONS ->
                    put(steps.size, DeckAction(type, label = name), null)
                else -> configuring = steps.size to DeckAction(type)
            }
        }
    }
    configuring?.let { (index, action) ->
        ActionDialog(action, state, os, onIntent, onDismiss = { configuring = null }) { updated, picture ->
            configuring = null
            put(index, updated, picture)
        }
    }

    if (confirmingLoss) {
        ConfirmDialog("Remover a pasta?", "As teclas que estão dentro dela também serão removidas.", { confirmingLoss = false }) {
            onIntent(DeckIntent.ChangeDraft(draft))
            onIntent(DeckIntent.SaveKey)
        }
    }

    Scaffold(Modifier.fillMaxSize().background(DeskColors.ScreenGradient), containerColor = Color.Transparent) { padding ->
        Column(
            Modifier.fillMaxSize().padding(padding).imePadding().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(if (exists) "Editar tecla" else "Nova tecla", Modifier.weight(1f), DeskColors.TextPrimary, 20.sp, fontWeight = FontWeight.SemiBold)
                IconButton({ onIntent(DeckIntent.CloseEditor) }) { Icon(Icons.Default.Close, "Cancelar", tint = DeskColors.TextPrimary) }
            }
            DeckKeyTile(shown, false, false, false, null, {}, {}, {}, Modifier.size(96.dp).align(Alignment.CenterHorizontally))
            OutlinedTextField(shown.title, { look { copy(title = it.takeWhole(30)) } }, Modifier.fillMaxWidth(), label = { Text("Título") }, singleLine = true)
            if (shown.photo == null) {
                OutlinedTextField(
                    shown.symbol,
                    { look { copy(symbol = it.trim().takeWhole(12)) } },
                    Modifier.fillMaxWidth(),
                    label = { Text("Emoji no lugar do ícone (opcional)") },
                    singleLine = true,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton({ pictureFailed = false; pictureIsAlternate = alternate; pickPicture() }, enabled = !readingPicture) {
                    Text(if (readingPicture) "Abrindo a imagem…" else if (shown.photo == null) "Usar uma imagem" else "Trocar imagem")
                }
                if (shown.photo != null) TextButton({ look { copy(photo = null) } }) { Text("Remover imagem") }
            }
            if (pictureFailed) Text("Não foi possível abrir esta imagem. Escolha outra.", color = DeskColors.Warning, fontSize = 13.sp)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                deckKeyColors.forEachIndexed { index, color ->
                    val selected = (shown.color ?: deckKeyColors.first()) == color
                    Box(
                        Modifier.size(40.dp).clip(CircleShape).background(deckColor(color))
                            .border(if (selected) 3.dp else 1.dp, if (selected) DeskColors.TextPrimary else DeskColors.Stroke, CircleShape)
                            .clickable { look { copy(color = color) } }
                            .semantics { contentDescription = "Cor ${index + 1}" + if (selected) ", selecionada" else "" },
                    )
                }
            }
            SwitchRow("Alternar a cada toque", "Um toque faz uma coisa, o próximo faz outra.", draft.next != null) { on ->
                draft = draft.copy(next = if (on) DeckNext(deckId(), color = draft.color) else null)
                press = if (on) DeckPress.NEXT_TAP else DeckPress.TAP
            }
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pressNames.filter { it.first != DeckPress.NEXT_TAP || draft.next != null }.forEach { (value, name) ->
                    val count = draft.actionsFor(value).size
                    FilterChip(press == value, { press = value }, { Text(if (count > 0) "$name ($count)" else name) })
                }
            }
            when {
                alternate -> "Título, imagem e cor também mudam: defina aqui os da segunda vez."
                press == DeckPress.DOUBLE_TAP && steps.isNotEmpty() ->
                    "Com toque duplo, o toque simples demora um instante para responder."
                press == DeckPress.HOLD && steps.isEmpty() && draft.timer != null -> "Sem ações aqui, segurar zera o tempo."
                else -> null
            }?.let { Text(it, color = DeskColors.TextMuted, fontSize = 13.sp) }
            val random = press in draft.random
            Text(
                if (steps.size > 1) (if (random) "Uma destas ações, sorteada" else "Ações, em ordem") else "Ação",
                color = DeskColors.TextMuted,
                fontSize = 13.sp,
            )
            steps.forEachIndexed { index, action ->
                ActionRow(
                    action = action,
                    os = os,
                    canMoveUp = index > 0,
                    onClick = {
                        if (action.type != DeckActionType.FOLDER && action.type !in SIMPLE_ACTIONS) {
                            configuring = index to action
                        }
                    },
                    onMoveUp = {
                        draft = draft.withActions(press, steps.toMutableList().apply { add(index - 1, removeAt(index)) })
                    },
                    onRemove = { draft = draft.withActions(press, steps.filterIndexed { i, _ -> i != index }) },
                )
            }
            if (steps.size > 1) {
                SwitchRow("Sortear uma ação", "Cada toque faz só uma delas. As pausas não entram no sorteio.", random) { on ->
                    draft = draft.copy(random = if (on) draft.random + press else draft.random - press)
                }
            }
            OutlinedButton({ choosing = true }, Modifier.fillMaxWidth()) {
                Text(if (steps.isEmpty()) "Escolher ação" else "Adicionar outra ação")
            }
            draft.validationError()?.let { Text(it, color = DeskColors.Warning, fontSize = 13.sp) }
            Button(
                onClick = {
                    if (removedFolders.isNotEmpty()) {
                        confirmingLoss = true
                    } else {
                        onIntent(DeckIntent.ChangeDraft(draft))
                        onIntent(DeckIntent.SaveKey)
                    }
                },
                enabled = draft.validationError() == null && !readingPicture,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Salvar") }
            if (exists) {
                TextButton({ onIntent(DeckIntent.DeleteKey) }, Modifier.fillMaxWidth()) {
                    val opensFolder = original.allActions.any { it.type == DeckActionType.FOLDER }
                    Text(if (opensFolder) "Remover tecla e o conteúdo da pasta" else "Remover tecla", color = DeskColors.Danger)
                }
            }
        }
    }
}

/** Keeps an unfinished action when the device is turned. */
private val ActionSaver = Saver<DeckAction, String>({ Json.encodeToString(DeckAction.serializer(), it) }, { Json.decodeFromString(it) })
private val StepSaver = Saver<Pair<Int, DeckAction>?, List<Any>>(
    { step -> step?.let { listOf(it.first, Json.encodeToString(DeckAction.serializer(), it.second)) } },
    { (it[0] as Int) to Json.decodeFromString<DeckAction>(it[1] as String) },
)

/** Nothing to configure. */
private val SIMPLE_ACTIONS = setOf(DeckActionType.NEXT_PAGE, DeckActionType.PREVIOUS_PAGE, DeckActionType.STOP_SOUNDS, DeckActionType.STOPWATCH)

private val pressNames = listOf(DeckPress.TAP to "Tocar", DeckPress.NEXT_TAP to "2ª vez", DeckPress.DOUBLE_TAP to "Toque duplo", DeckPress.HOLD to "Segurar")

@Composable
private fun SwitchRow(title: String, detail: String, on: Boolean, onChange: (Boolean) -> Unit) = Row(
    Modifier.fillMaxWidth().toggleable(on, role = Role.Switch, onValueChange = onChange),
    verticalAlignment = Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Text(title, color = DeskColors.TextPrimary)
        Text(detail, color = DeskColors.TextMuted, fontSize = 13.sp)
    }
    Switch(on, onCheckedChange = null)
}

@Composable
private fun ActionRow(
    action: DeckAction,
    os: OsType,
    canMoveUp: Boolean,
    onClick: () -> Unit,
    onMoveUp: () -> Unit,
    onRemove: () -> Unit,
) {
    val name = deckActionNames.firstOrNull { it.first == action.type }?.second ?: "Ação de uma versão mais nova"
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(DeskColors.SurfaceRaised).clickable(onClick = onClick)
            .padding(start = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(deckIcon(action), null, tint = DeskColors.TextPrimary)
        Column(Modifier.weight(1f).padding(12.dp)) {
            Text(name, color = DeskColors.TextPrimary)
            val detail = describe(action, os)
            if (detail.isNotBlank() && detail != name) Text(detail, color = DeskColors.TextMuted, fontSize = 13.sp, maxLines = 1)
        }
        if (canMoveUp) IconButton(onMoveUp) { Icon(Icons.Default.ArrowUpward, "Mover para cima", tint = DeskColors.TextMuted) }
        IconButton(onRemove) { Icon(Icons.Default.Close, "Remover ação", tint = DeskColors.TextMuted) }
    }
}

@Composable
private fun ChooseActionDialog(onDismiss: () -> Unit, onRecord: (() -> Unit)?, onChoose: (String) -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text("O que a tecla faz?") },
    text = {
        LazyColumn(Modifier.heightIn(max = 420.dp)) {
            if (onRecord != null) {
                item { FileRow("Gravar macro: usar as teclas do deck", Icons.Default.RadioButtonChecked, onRecord) }
            }
            items(deckActionNames) { (type, name) ->
                Row(
                    Modifier.fillMaxWidth().clickable { onChoose(type) }.padding(vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Icon(deckIcon(DeckAction(type)), null)
                    Text(name)
                }
            }
        }
    },
    confirmButton = { TextButton(onDismiss) { Text("Cancelar") } },
)

@Composable
private fun ActionDialog(
    initial: DeckAction,
    state: DeckUiState,
    os: OsType,
    onIntent: (DeckIntent) -> Unit,
    onDismiss: () -> Unit,
    onDone: (DeckAction, String?) -> Unit,
) {
    var action by rememberSaveable(initial, stateSaver = ActionSaver) { mutableStateOf(initial) }
    var search by remember { mutableStateOf("") }
    val name = deckActionNames.firstOrNull { it.first == initial.type }?.second.orEmpty()
    val picksApp = initial.type == DeckActionType.OPEN || initial.type == DeckActionType.CLOSE
    val picksDevice = initial.type == DeckActionType.OUTPUT || initial.type == DeckActionType.INPUT
    LaunchedEffect(initial.type) {
        if (picksApp || picksDevice) onIntent(DeckIntent.LoadChoices)
        if (initial.type == DeckActionType.SOUND) onIntent(DeckIntent.BrowseFiles(null))
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(name) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                when {
                    picksApp -> {
                        OutlinedTextField(search, { search = it }, label = { Text("Procurar") }, singleLine = true)
                        Choices(state) {
                            val found = state.apps.filter { it.name.contains(search.trim(), ignoreCase = true) }
                            LazyColumn(Modifier.heightIn(max = 340.dp)) {
                                items(found, key = { it.id }) { app ->
                                    AppRow(app) { onDone(DeckAction(initial.type, app.bundlePath, initial.extra, app.name), app.iconBase64) }
                                }
                            }
                        }
                    }
                    picksDevice -> Choices(state) {
                        val kind = if (initial.type == DeckActionType.OUTPUT) DeviceKind.AUDIO_OUTPUT else DeviceKind.AUDIO_INPUT
                        state.audioDevices.filter { it.kind == kind }.forEach { device ->
                            Text(
                                device.name,
                                Modifier.fillMaxWidth().clickable { onDone(DeckAction(initial.type, device.id, label = device.name), null) }
                                    .padding(vertical = 12.dp),
                            )
                        }
                    }
                    initial.type == DeckActionType.WEBSITE -> OutlinedTextField(
                        action.value,
                        { action = action.copy(value = it.trim()) },
                        label = { Text("Endereço") },
                        placeholder = { Text("https://") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                    )
                    initial.type == DeckActionType.HTTP -> HttpFields(action) { action = it }
                    initial.type == DeckActionType.TEXT -> {
                        OutlinedTextField(
                            action.value,
                            { action = action.copy(value = it.takeWhole(DeckAction.MAX_TEXT)) },
                            label = { Text("Texto") },
                            minLines = 3,
                            maxLines = 8,
                        )
                        Text(
                            "Uma nova linha aperta Enter. Não use para senhas: o texto fica guardado sem proteção.",
                            color = DeskColors.TextMuted,
                            fontSize = 13.sp,
                        )
                    }
                    initial.type == DeckActionType.SOUND -> Choices(state) {
                        SoundFiles(state.files, { onIntent(DeckIntent.BrowseFiles(it)) }) { file ->
                            onDone(DeckAction(initial.type, file.path, label = file.name.substringBeforeLast('.')), null)
                        }
                    }
                    initial.type == DeckActionType.OBS -> ObsFields(action, state, onIntent, { action = it }) { onDone(it, null) }
                    initial.type == DeckActionType.SYSTEM -> {
                        systemCommands.forEach { (value, label) ->
                            val chosen = DeckAction(initial.type, value, label = label.substringBefore(" "))
                            FileRow(label, deckIcon(chosen)) { onDone(chosen, null) }
                        }
                        Text("O celular não acorda o computador: use o teclado ou o mouse dele.", color = DeskColors.TextMuted, fontSize = 13.sp)
                    }
                    initial.type == DeckActionType.TIMER -> TimerFields(action) { action = it }
                    initial.type == DeckActionType.KEYS -> ShortcutFields(action, os) { action = it }
                    initial.type == DeckActionType.DELAY -> OutlinedTextField(
                        action.value,
                        { action = action.copy(value = it.filter(Char::isDigit).take(5)) },
                        label = { Text("Milissegundos (1000 = 1 segundo)") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    )
                    initial.type == DeckActionType.PROFILE -> state.profiles.filter { it.id != state.profile?.id }.let { others ->
                        if (others.isEmpty()) Text("Crie outro perfil primeiro.")
                        others.forEach { profile ->
                            Text(
                                profile.name,
                                Modifier.fillMaxWidth().clickable { onDone(DeckAction(initial.type, profile.id, label = profile.name), null) }
                                    .padding(vertical = 12.dp),
                            )
                        }
                    }
                    else -> listOf("mute" to "Ligar/desligar mudo", "+5" to "Aumentar", "-5" to "Diminuir", "25" to "Ir para 25%", "50" to "Ir para 50%", "100" to "Ir para 100%")
                        .forEach { (value, label) ->
                            Text(
                                label,
                                Modifier.fillMaxWidth().clickable { onDone(DeckAction(initial.type, value, label = if (value == "mute") "Mudo" else "$name $value"), null) }
                                    .padding(vertical = 12.dp),
                            )
                        }
                }
            }
        },
        confirmButton = {
            if (initial.type in setOf(DeckActionType.WEBSITE, DeckActionType.HTTP, DeckActionType.KEYS, DeckActionType.DELAY, DeckActionType.TEXT, DeckActionType.TIMER)) {
                TextButton(
                    enabled = action.validationError() == null,
                    onClick = {
                        val label = when (action.type) {
                            DeckActionType.WEBSITE -> hostOf(action.value)
                            DeckActionType.HTTP -> hostOf(action.value)
                            DeckActionType.TEXT -> action.value.trim().lineSequence().first().takeWhole(30).ifBlank { "Texto" }
                            else -> describe(action, os)
                        }
                        // The timer keeps its identity when the key moves or its duration changes.
                        val extra = if (action.type == DeckActionType.TIMER) action.extra.ifBlank { deckId() } else action.extra
                        onDone(action.copy(label = label, extra = extra), null)
                    },
                ) { Text("Usar") }
            }
        },
        dismissButton = { TextButton(onDismiss) { Text("Cancelar") } },
    )
}

@Composable
private fun SoundFiles(listing: MacFileListing?, onOpen: (String) -> Unit, onChoose: (MacFileEntry) -> Unit) {
    if (listing == null) return
    val entries = listing.entries.filter {
        it.isDirectory || it.name.substringAfterLast('.', "").lowercase() in DeckAction.SOUND_EXTENSIONS
    }.distinctBy { it.path }
    LazyColumn(Modifier.heightIn(max = 360.dp)) {
        listing.parentPath?.let { parent ->
            item { FileRow("Voltar", Icons.Default.ArrowUpward) { onOpen(parent) } }
        }
        items(entries, key = { it.path }) { entry ->
            if (entry.isDirectory) FileRow(entry.name, Icons.Default.Folder) { onOpen(entry.path) }
            else FileRow(entry.name, Icons.Default.MusicNote) { onChoose(entry) }
        }
        if (entries.none { !it.isDirectory }) {
            item {
                Text(
                    "Nenhum som nesta pasta. Formatos: ${DeckAction.SOUND_EXTENSIONS.joinToString(", ")}.",
                    color = DeskColors.TextMuted,
                    fontSize = 13.sp,
                )
            }
        }
    }
}

@Composable
private fun FileRow(name: String, icon: ImageVector, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 12.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(12.dp),
) {
    Icon(icon, null)
    Text(name)
}

/** First what to do, then on what, when it needs a scene, an input or a source. */
@Composable
private fun ObsFields(
    action: DeckAction,
    state: DeckUiState,
    onIntent: (DeckIntent) -> Unit,
    onChange: (DeckAction) -> Unit,
    onDone: (DeckAction) -> Unit,
) {
    if (action.value !in ObsCommand.withTarget) {
        LazyColumn(Modifier.heightIn(max = 420.dp)) {
            items(obsCommands) { (command, name) ->
                val chosen = DeckAction(action.type, command, label = name)
                FileRow(name, deckIcon(chosen)) { if (command in ObsCommand.withTarget) onChange(chosen) else onDone(chosen) }
            }
        }
        return
    }
    LaunchedEffect(action.value) { onIntent(DeckIntent.LoadObs) }
    val name = obsCommands.first { it.first == action.value }.second
    Text(name, color = DeskColors.TextMuted, fontSize = 13.sp)
    Choices(state) {
        val obs = state.obsChoices ?: return@Choices
        val targets = when (action.value) {
            ObsCommand.SCENE -> obs.scenes
            ObsCommand.MUTE -> obs.inputs.map { it.name }
            else -> obs.sources
        }
        if (action.value == ObsCommand.SOURCE) {
            Text("Vale para a cena que estiver no ar.", color = DeskColors.TextMuted, fontSize = 13.sp)
        }
        if (targets.isEmpty()) Text("O OBS não tem nada para escolher aqui.")
        LazyColumn(Modifier.heightIn(max = 340.dp)) {
            items(targets) { target -> FileRow(target, deckIcon(action)) { onDone(action.copy(extra = target, label = target)) } }
        }
    }
    TextButton({ onChange(DeckAction(action.type)) }) { Text("Escolher outra ação do OBS") }
}

@Composable
private fun HttpFields(action: DeckAction, onChange: (DeckAction) -> Unit) {
    val request = DeckHttp.from(action.extra)
    // Lines still being typed stay as they are; only the others are sent.
    var headers by rememberSaveable { mutableStateOf(request.headers.joinToString("\n")) }
    fun change(changed: DeckHttp) = onChange(action.copy(extra = changed.toExtra()))
    Column(Modifier.heightIn(max = 400.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        OutlinedTextField(
            action.value,
            { onChange(action.copy(value = it.trim())) },
            label = { Text("Endereço") },
            placeholder = { Text("http://") },
            maxLines = 3,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
        )
        ChipRow(DeckHttp.METHODS.map { it to it }, { it == request.method }) { change(request.copy(method = it)) }
        OutlinedTextField(
            headers,
            {
                headers = it
                change(request.copy(headers = it.lines().map(String::trim).filter(String::isNotEmpty)))
            },
            label = { Text("Cabeçalhos (opcional)") },
            placeholder = { Text("Authorization: Bearer …") },
            maxLines = 4,
        )
        OutlinedTextField(request.body, { change(request.copy(body = it)) }, label = { Text("Conteúdo (opcional)") }, placeholder = { Text("{ }") }, maxLines = 6)
        action.takeIf { it.value.isNotBlank() }?.validationError()?.let { Text(it, color = DeskColors.Warning, fontSize = 13.sp) }
        Text(
            "Quem envia é o computador. O endereço e as chaves ficam guardados sem proteção, para todos os aparelhos que usam este perfil.",
            color = DeskColors.TextMuted,
            fontSize = 13.sp,
        )
    }
}

@Composable
private fun TimerFields(action: DeckAction, onChange: (DeckAction) -> Unit) {
    val total = action.value.toIntOrNull() ?: 0
    fun change(minutes: Int, seconds: Int) = onChange(action.copy(value = (minutes * 60 + seconds).toString()))
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("Minutos" to total / 60, "Segundos" to total % 60).forEach { (label, value) ->
            OutlinedTextField(
                value.takeIf { it > 0 }?.toString().orEmpty(),
                { text ->
                    val number = text.filter(Char::isDigit).take(4).toIntOrNull() ?: 0
                    if (label == "Minutos") change(number, total % 60) else change(total / 60, number.coerceAtMost(59))
                },
                Modifier.weight(1f),
                label = { Text(label) },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            )
        }
    }
    ChipRow(listOf(1, 5, 10, 25, 60).map { (it * 60).toString() to "$it min" }, { it == action.value }) { onChange(action.copy(value = it)) }
    Text(
        "Toque para iniciar ou pausar e segure para zerar. O alarme toca neste aparelho, com o Control Desk aberto.",
        color = DeskColors.TextMuted,
        fontSize = 13.sp,
    )
}

@Composable
internal fun Choices(state: DeckUiState, content: @Composable () -> Unit) {
    if (state.isLoadingChoices) {
        CircularProgressIndicator(Modifier.size(28.dp))
    } else {
        state.choicesError?.let { Text(it, color = DeskColors.Danger) }
        content()
    }
}

@Composable
internal fun AppRow(app: PinnedAppShortcut, note: String? = null, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(enabled = note == null, onClick = onClick).padding(vertical = 8.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(12.dp),
) {
    rememberBase64Image(app.iconBase64)?.let { Image(it, null, Modifier.size(32.dp)) }
    Column {
        Text(app.name)
        note?.let { Text(it, color = DeskColors.TextMuted, fontSize = 12.sp) }
    }
}

private val namedKeys = listOf(
    "enter" to "Enter", "esc" to "Esc", "tab" to "Tab", "space" to "Espaço", "delete" to "Delete", "backspace" to "Backspace",
    "up" to "↑", "down" to "↓", "left" to "←", "right" to "→", "home" to "Home", "end" to "End", "pageup" to "Page Up", "pagedown" to "Page Down",
) + (1..12).map { "f$it" to "F$it" }

@Composable
private fun ShortcutFields(action: DeckAction, os: OsType, onChange: (DeckAction) -> Unit) {
    val parts = action.value.split("+").filter { it.isNotBlank() }
    val names = modifierNames(os)
    val modifiers = parts.filter { part -> names.any { it.first == part } }
    val key = parts.lastOrNull { part -> names.none { it.first == part } }.orEmpty()
    fun change(newModifiers: List<String>, newKey: String) {
        // Media keys never take modifiers. A trailing "+" marks a shortcut that still lacks its key.
        val value = if (mediaKeys.any { it.first == newKey }) newKey else names.map { it.first }.filter { it in newModifiers }.plus(newKey).joinToString("+")
        onChange(action.copy(value = value))
    }
    Column(Modifier.heightIn(max = 400.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Mídia", color = DeskColors.TextMuted, fontSize = 13.sp)
        ChipRow(mediaKeys, { it == key }) { change(emptyList(), it) }
        Text("Segurando", color = DeskColors.TextMuted, fontSize = 13.sp)
        ChipRow(names, { it in modifiers }) { change(if (it in modifiers) modifiers - it else modifiers + it, key) }
        OutlinedTextField(
            value = key.takeIf { it.length == 1 }.orEmpty().uppercase(),
            onValueChange = { text ->
                val letter = text.lastOrNull()?.lowercaseChar()
                if (letter == null) change(modifiers, "")
                else if (letter in 'a'..'z' || letter in '0'..'9' || letter in "-=[]\\;',./`") change(modifiers, letter.toString())
            },
            label = { Text("Letra ou número") },
            singleLine = true,
        )
        Text("Ou outra tecla", color = DeskColors.TextMuted, fontSize = 13.sp)
        ChipRow(namedKeys, { it == key }) { change(modifiers, it) }
    }
}

@Composable
private fun ChipRow(options: List<Pair<String, String>>, selected: (String) -> Boolean, onClick: (String) -> Unit) =
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEach { (value, label) -> FilterChip(selected(value), { onClick(value) }, { Text(label) }) }
    }
