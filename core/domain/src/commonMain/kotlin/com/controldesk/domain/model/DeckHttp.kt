package com.controldesk.domain.model

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** What goes in the `extra` of a [DeckActionType.HTTP] action. [headers] are lines like `Name: value`. */
@Serializable
data class DeckHttp(val method: String = "GET", val headers: List<String> = emptyList(), val body: String = "") {
    fun toExtra(): String = if (this == DeckHttp()) "" else Json.encodeToString(serializer(), this)

    fun validationError(): String? = when {
        method !in METHODS -> "Escolha o tipo do pedido."
        headers.size > MAX_HEADERS -> "Use até $MAX_HEADERS cabeçalhos."
        headers.any { line -> line.substringBefore(':', "").let { it.isEmpty() || !it.all(::isNameCharacter) } } -> "Escreva cada cabeçalho como Nome: valor."
        headers.any { line -> line.any(Char::isISOControl) || line.encodeToByteArray().size > MAX_HEADER } -> "Há um cabeçalho inválido ou longo demais."
        body.encodeToByteArray().size > MAX_BODY -> "O conteúdo do pedido é grande demais."
        else -> null
    }

    private fun isNameCharacter(c: Char) = c in 'a'..'z' || c in 'A'..'Z' || c in '0'..'9' || c in "!#$%&'*+-.^_`|~"

    companion object {
        val METHODS = listOf("GET", "POST", "PUT", "PATCH", "DELETE")
        const val MAX_HEADERS = 20
        const val MAX_HEADER = 4_096
        const val MAX_BODY = 16 * 1024
        const val MAX_URL = 2_000
        private val json = Json { ignoreUnknownKeys = true }

        fun from(extra: String): DeckHttp =
            if (extra.isBlank()) DeckHttp() else runCatching { json.decodeFromString(serializer(), extra) }.getOrDefault(DeckHttp())
    }
}
