package com.controldesk.domain.model

import kotlinx.serialization.Serializable
import kotlin.random.Random

/** Steps the computer runs use the names the agent expects; the others happen on the phone. */
object DeckActionType {
    const val OPEN = "open"
    const val CLOSE = "close"
    const val WEBSITE = "website"
    const val HTTP = "http"
    const val KEYS = "keys"
    const val VOLUME = "volume"
    const val MIC = "mic"
    const val OUTPUT = "output"
    const val INPUT = "input"
    const val DELAY = "delay"
    const val TEXT = "text"
    const val SOUND = "sound"
    const val STOP_SOUNDS = "stop_sounds"
    const val OBS = "obs"
    const val SYSTEM = "system"
    const val TIMER = "timer"
    const val STOPWATCH = "stopwatch"
    const val FOLDER = "folder"
    const val NEXT_PAGE = "next_page"
    const val PREVIOUS_PAGE = "previous_page"
    const val PROFILE = "profile"

    val onPhone = setOf(FOLDER, NEXT_PAGE, PREVIOUS_PAGE, PROFILE, TIMER, STOPWATCH)
}

/** Values of [DeckActionType.SYSTEM]. */
object SystemCommand {
    const val LOCK = "lock"
    const val SLEEP = "sleep"
}

/** [label] is what the user chose, e.g. the application name behind a path. */
@Serializable
data class DeckAction(
    val type: String,
    val value: String = "",
    val extra: String = "",
    val label: String = "",
) {
    val runsOnComputer: Boolean get() = type !in DeckActionType.onPhone

    fun validationError(): String? = when (type) {
        DeckActionType.OPEN, DeckActionType.CLOSE -> "Escolha um aplicativo.".takeIf { value.isBlank() }
        DeckActionType.WEBSITE -> addressError()
        DeckActionType.HTTP -> addressError() ?: "O endereço é longo demais.".takeIf { value.length > DeckHttp.MAX_URL } ?: DeckHttp.from(extra).validationError()
        DeckActionType.KEYS -> "Informe a tecla do atalho.".takeIf { value.isBlank() || value.endsWith("+") }
        DeckActionType.OUTPUT, DeckActionType.INPUT -> "Escolha um dispositivo de áudio.".takeIf { value.isBlank() }
        DeckActionType.DELAY -> "A pausa deve ter de 1 a 30000 milissegundos.".takeIf { value.toIntOrNull() !in 1..30_000 }
        DeckActionType.TEXT -> when {
            value.isEmpty() -> "Escreva o texto."
            value.length > MAX_TEXT -> "O texto pode ter até $MAX_TEXT caracteres."
            else -> null
        }
        DeckActionType.SOUND -> "Escolha um arquivo de som.".takeIf { value.isBlank() }
        DeckActionType.TIMER -> "O temporizador vai de 1 segundo a 24 horas.".takeIf { value.toIntOrNull() !in 1..86_400 }
        DeckActionType.OBS -> "Escolha o que fazer no OBS.".takeIf { value.isBlank() || (value in ObsCommand.withTarget && extra.isBlank()) }
        DeckActionType.PROFILE -> "Escolha um perfil.".takeIf { value.isBlank() }
        else -> null
    }

    private fun addressError() = "Informe um endereço que comece com http:// ou https://.".takeIf {
        val address = value.trim()
        val host = address.substringAfter("://", "").takeWhile { it !in "/?#" }.substringAfterLast('@')
        address.substringBefore("://").lowercase() !in setOf("http", "https") || host.isEmpty() || host.startsWith(':') || address.any(Char::isWhitespace)
    }

    companion object {
        const val MAX_TEXT = 2_000

        /** Formats that Mac, Windows and Ubuntu play. */
        val SOUND_EXTENSIONS = setOf("mp3", "wav")
    }
}

/** [NEXT_TAP] is the tap after a [TAP], on keys that alternate. */
enum class DeckPress { TAP, NEXT_TAP, DOUBLE_TAP, HOLD }

/** What a key that alternates looks like and does every second tap. */
@Serializable
data class DeckNext(
    /** Follows the key when it moves, so each phone knows which side is showing. */
    val id: String,
    val title: String = "",
    val symbol: String = "",
    val image: String? = null,
    val photo: String? = null,
    val color: String? = null,
    val actions: List<DeckAction> = emptyList(),
)

@Serializable
data class DeckKey(
    val slot: Int,
    val title: String = "",
    /** Emoji shown instead of the application's icon. */
    val symbol: String = "",
    /** Icon of the chosen application. */
    val image: String? = null,
    /** Picture chosen by the user; it fills the key. */
    val photo: String? = null,
    val color: String? = null,
    val actions: List<DeckAction> = emptyList(),
    val doubleTap: List<DeckAction> = emptyList(),
    val hold: List<DeckAction> = emptyList(),
    val next: DeckNext? = null,
    /** Presses that do just one of their actions, a different draw each time. */
    val random: Set<DeckPress> = emptySet(),
) {
    val allActions: List<DeckAction> get() = DeckPress.entries.flatMap(::actionsFor)
    /** What counts time on this key: a timer or a stopwatch. */
    val timer: DeckAction? get() = allActions.firstOrNull(::countsTime)

    private fun countsTime(action: DeckAction) = action.type == DeckActionType.TIMER || action.type == DeckActionType.STOPWATCH

    fun actionsFor(press: DeckPress): List<DeckAction> = when (press) {
        DeckPress.TAP -> actions
        DeckPress.NEXT_TAP -> next?.actions.orEmpty()
        DeckPress.DOUBLE_TAP -> doubleTap
        DeckPress.HOLD -> hold
    }

    /** What a press does now. A pause alone would seem broken, so it is never drawn. */
    fun stepsFor(press: DeckPress, source: Random = Random): List<DeckAction> {
        val all = actionsFor(press)
        if (press !in random) return all
        return listOfNotNull(all.filter { it.type != DeckActionType.DELAY }.randomOrNull(source))
    }

    fun withActions(press: DeckPress, list: List<DeckAction>): DeckKey = when (press) {
        DeckPress.TAP -> copy(actions = list)
        DeckPress.NEXT_TAP -> copy(next = next?.copy(actions = list))
        DeckPress.DOUBLE_TAP -> copy(doubleTap = list)
        DeckPress.HOLD -> copy(hold = list)
    }

    /** The key as it appears before a [DeckPress.TAP] or, with [alternate], before a [DeckPress.NEXT_TAP]. */
    fun showing(alternate: Boolean): DeckKey {
        val other = next?.takeIf { alternate } ?: return this
        return withLook(false, DeckKey(slot, other.title, other.symbol, other.image, other.photo, other.color)).copy(actions = other.actions)
    }

    /** Takes only the appearance of [look], never its actions. */
    fun withLook(alternate: Boolean, look: DeckKey): DeckKey =
        if (alternate) {
            copy(next = next?.copy(title = look.title, symbol = look.symbol, image = look.image, photo = look.photo, color = look.color))
        } else {
            copy(title = look.title, symbol = look.symbol, image = look.image, photo = look.photo, color = look.color)
        }

    fun validationError(): String? = when {
        allActions.isEmpty() -> "Adicione pelo menos uma ação."
        next != null && (actions.isEmpty() || next.actions.isEmpty()) -> "Para alternar, escolha uma ação para cada vez."
        allActions.count(::countsTime) > 1 -> "Uma tecla pode ter só um temporizador ou cronômetro."
        else -> DeckPress.entries.firstNotNullOfOrNull(::stepsError)
    }

    private fun stepsError(press: DeckPress): String? {
        val steps = actionsFor(press)
        val pauses = steps.filter { it.type == DeckActionType.DELAY }.sumOf { it.value.toIntOrNull() ?: 0 }
        return when {
            steps.size > MAX_ACTIONS -> "Cada toque pode ter até $MAX_ACTIONS ações."
            press !in random && pauses > MAX_PAUSES_MS -> "As pausas de um toque somam no máximo 30 segundos."
            press !in random && steps.filter { it.runsOnComputer }.dropLast(1).any { it.type == DeckActionType.SYSTEM && it.value == SystemCommand.SLEEP } ->
                "Suspender precisa ser a última ação."
            else -> steps.firstNotNullOfOrNull { it.validationError() }
        }
    }

    companion object {
        const val MAX_ACTIONS = 50
        const val MAX_PAUSES_MS = 30_000
    }
}

/** A page with a [parentId] is a folder, opened by a key. */
@Serializable
data class DeckPage(
    val id: String,
    val name: String = "",
    val parentId: String? = null,
    val keys: List<DeckKey> = emptyList(),
) {
    fun keyAt(slot: Int): DeckKey? = keys.firstOrNull { it.slot == slot }
}

/** [path] is empty when the computer only knows the application's name. */
@Serializable
data class DeckApp(val name: String, val path: String = "")

@Serializable
data class DeckProfile(
    val id: String,
    val name: String,
    val columns: Int = 3,
    val rows: Int = 5,
    val pages: List<DeckPage> = emptyList(),
    /** The profile shows by itself while one of these is in use on the computer. */
    val apps: List<DeckApp> = emptyList(),
) {
    val mainPages: List<DeckPage> get() = pages.filter { it.parentId == null }
    fun page(id: String): DeckPage? = pages.firstOrNull { it.id == id }

    fun withKey(pageId: String, key: DeckKey): DeckProfile {
        var added = emptyList<DeckPage>()
        fun List<DeckAction>.withFolders() = map { action ->
            if (action.type != DeckActionType.FOLDER || page(action.value) != null) return@map action
            val folder = DeckPage(deckId(), key.title, parentId = pageId)
            added = added + folder
            action.copy(value = folder.id)
        }
        val saved = DeckPress.entries.fold(key) { result, press ->
            result.withActions(press, key.actionsFor(press).withFolders())
        }
        val opened = saved.allActions.filter { it.type == DeckActionType.FOLDER }.map { it.value }.toSet()
        return copy(
            pages = pages.map { page ->
                when (page.id) {
                    pageId -> page.copy(keys = page.keys.filterNot { it.slot == key.slot } + saved)
                    in opened -> page.copy(name = key.title)
                    else -> page
                }
            } + added,
        ).withoutLostFolders()
    }

    fun withoutKey(pageId: String, slot: Int): DeckProfile =
        editPage(pageId) { page -> page.copy(keys = page.keys.filterNot { it.slot == slot }) }.withoutLostFolders()

    /** Exchanges two positions; either may be empty. */
    fun swap(pageId: String, from: Int, to: Int): DeckProfile = editPage(pageId) { page ->
        page.copy(
            keys = page.keys.map {
                when (it.slot) {
                    from -> it.copy(slot = to)
                    to -> it.copy(slot = from)
                    else -> it
                }
            },
        )
    }

    fun withNewPage(): DeckProfile = copy(pages = pages + DeckPage(deckId()))

    /** The last main page always stays. */
    fun withoutPage(pageId: String): DeckProfile =
        if (mainPages.size <= 1 || page(pageId)?.parentId != null) this
        else copy(pages = pages.filterNot { it.id == pageId }).withoutLostFolders()

    /** Keys that the current size does not show. They come back when the grid grows. */
    val hiddenKeys: Int get() = pages.sumOf { page -> page.keys.count { it.slot >= columns * rows } }

    private fun editPage(pageId: String, edit: (DeckPage) -> DeckPage) =
        copy(pages = pages.map { if (it.id == pageId) edit(it) else it })

    internal fun withoutLostFolders(): DeckProfile {
        var kept = pages
        while (true) {
            val opened = kept.flatMap { it.keys }.flatMap { it.allActions }.filter { it.type == DeckActionType.FOLDER }.map { it.value }.toSet()
            val ids = kept.map { it.id }.toSet()
            val reachable = kept.filter { it.parentId == null || (it.id in opened && it.parentId in ids) }
            if (reachable.size == kept.size) break
            kept = reachable
        }
        return if (kept.size == pages.size) this else copy(pages = kept)
    }

    companion object {
        const val MAX_NAME = 40
        const val MAX_PAGES = 200
        const val MAX_COLUMNS = 6
        const val MAX_ROWS = 10

        /** Common sizes: columns and rows with the device upright. */
        val SIZES = listOf(2 to 3, 2 to 4, 3 to 5, 4 to 6, 4 to 8)

        fun starter(name: String = "Meu deck"): DeckProfile {
            fun key(slot: Int, title: String, type: String, value: String) =
                DeckKey(slot, title, actions = listOf(DeckAction(type, value)))
            return DeckProfile(
                id = deckId(),
                name = name,
                pages = listOf(
                    DeckPage(
                        deckId(),
                        keys = listOf(
                            key(0, "Anterior", DeckActionType.KEYS, "previous"),
                            key(1, "Tocar", DeckActionType.KEYS, "playpause"),
                            key(2, "Próxima", DeckActionType.KEYS, "next"),
                            key(3, "Volume −", DeckActionType.VOLUME, "-5"),
                            key(4, "Mudo", DeckActionType.VOLUME, "mute"),
                            key(5, "Volume +", DeckActionType.VOLUME, "+5"),
                            key(6, "Microfone", DeckActionType.MIC, "mute"),
                        ),
                    ),
                ),
            )
        }
    }
}

/** Profiles kept by the computer. [revision] stops one phone from overwriting another. */
data class SharedDeck(val revision: Long = 0, val profiles: List<DeckProfile> = emptyList())

/** Profiles of this phone only, and the profile it was showing. */
@Serializable
data class LocalDeck(val selectedProfileId: String? = null, val profiles: List<DeckProfile> = emptyList())

/** The same file may be written in different ways; without one that matches, the name decides. */
fun List<DeckProfile>.linkedTo(name: String, path: String?): DeckProfile? {
    fun String.normal() = trimEnd('/', '\\').lowercase()
    val wanted = path?.normal().orEmpty()
    return firstOrNull { profile -> wanted.isNotEmpty() && profile.apps.any { it.path.normal() == wanted } }
        ?: firstOrNull { profile -> profile.apps.any { it.name.equals(name, ignoreCase = true) } }
}

fun deckId(): String = Random.nextLong().toULong().toString(36)

/** Shortens without cutting an emoji in half. */
fun String.takeWhole(length: Int): String = take(length).let { if (it.lastOrNull()?.isHighSurrogate() == true) it.dropLast(1) else it }
