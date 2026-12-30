package com.controldesk.domain.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

private const val FORMAT = "control-desk-profile"
private const val VERSION = 1

@Serializable
private data class ProfileHeader(val format: String = "", val version: Int = 0)

@Serializable
private data class ProfileFile(val format: String, val version: Int, val profile: DeckProfile)

private val json = Json { ignoreUnknownKeys = true }

/** Everything on the profile, pictures and texts included, ready to be saved to a file. */
fun DeckProfile.toFileText(): String = json.encodeToString(ProfileFile.serializer(), ProfileFile(FORMAT, VERSION, this))

val DeckProfile.fileName: String
    get() = name.map { if (it.isLetterOrDigit() || it in " -_()") it else '_' }.joinToString("").trim().ifEmpty { "perfil" } + ".controldesk.json"

/** Fails with a message for the user. The profile only becomes usable after [DeckProfile.renewed]. */
fun profileFromFile(text: String): Result<DeckProfile> {
    val content = text.removePrefix("\uFEFF")
    val header = runCatching { json.decodeFromString(ProfileHeader.serializer(), content) }.getOrNull()
    fun fail(message: String) = Result.failure<DeckProfile>(IllegalArgumentException(message))
    if (header?.format != FORMAT) return fail("Este arquivo não é um perfil do Control Desk.")
    if (header.version > VERSION) return fail("Este perfil é de uma versão mais nova. Atualize o app.")
    val profile = runCatching { json.decodeFromString(ProfileFile.serializer(), content).profile }.getOrNull()
    if (profile == null || profile.mainPages.isEmpty()) return fail("Este arquivo está danificado.")
    if (profile.pages.size > DeckProfile.MAX_PAGES) return fail("Este perfil tem páginas demais.")
    return Result.success(
        profile.copy(
            name = profile.name.trim().takeWhole(DeckProfile.MAX_NAME).ifEmpty { "Perfil" },
            columns = profile.columns.coerceIn(1, DeckProfile.MAX_COLUMNS),
            rows = profile.rows.coerceIn(1, DeckProfile.MAX_ROWS),
            pages = profile.pages.distinctBy { it.id }.map { page -> page.copy(keys = page.keys.filter { it.slot >= 0 }.distinctBy { it.slot }) },
        ),
    )
}

/** The same profile as another one: nothing in it is confused with the original, not even its timers. */
fun DeckProfile.renewed(): DeckProfile {
    val newId = deckId()
    val newPages = pages.associate { it.id to deckId() }
    fun List<DeckAction>.renewed() = map { action ->
        when (action.type) {
            DeckActionType.FOLDER -> action.copy(value = newPages[action.value] ?: action.value)
            DeckActionType.PROFILE -> if (action.value == id) action.copy(value = newId) else action
            DeckActionType.TIMER, DeckActionType.STOPWATCH -> action.copy(extra = deckId())
            else -> action
        }
    }
    return copy(
        id = newId,
        pages = pages.map { page ->
            page.copy(
                id = newPages.getValue(page.id),
                parentId = page.parentId?.let { newPages[it] ?: it },
                keys = page.keys.map { key ->
                    DeckPress.entries.fold(key.copy(next = key.next?.copy(id = deckId()))) { result, press ->
                        result.withActions(press, key.actionsFor(press).renewed())
                    }
                },
            )
        },
    ).withoutLostFolders()
}
