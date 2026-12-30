package com.controldesk.domain.usecase

import com.controldesk.domain.model.OsType
import com.controldesk.domain.model.PairedHost
import com.controldesk.domain.repository.HostPreferences
import com.controldesk.domain.repository.PairHostRemote

class PairHostUseCase(
    private val remote: PairHostRemote,
    private val preferences: HostPreferences,
) {
    suspend operator fun invoke(
        name: String,
        host: String,
        port: String,
        pin: String,
        osType: OsType,
    ): Result<PairedHost> {
        val trimmedName = name.trim()
        val trimmedHost = host.trim()
        val trimmedPin = pin.trim()
        if (trimmedName.isEmpty()) {
            return Result.failure(IllegalArgumentException("Nome é obrigatório"))
        }
        if (trimmedHost.isEmpty()) {
            return Result.failure(IllegalArgumentException("IP / hostname é obrigatório"))
        }
        val portInt = port.trim().toIntOrNull()
            ?: return Result.failure(IllegalArgumentException("Porta inválida"))
        if (trimmedPin.length < 4) {
            return Result.failure(IllegalArgumentException("PIN deve ter pelo menos 4 caracteres"))
        }
        return runCatching {
            val pairing = remote.pair(trimmedHost, portInt, trimmedPin)
            val hosts = preferences.getHosts()
            // The same computer keeps its decks, even when paired again at another address.
            val existing = remote.recognize(hosts, trimmedHost, portInt)
                // Another computer may have received the address of one that is off.
                ?: hosts.find { it.host == trimmedHost && it.port == portInt && it.name.equals(trimmedName, ignoreCase = true) }
            val paired = PairedHost(
                id = existing?.id ?: newId("$trimmedHost:$portInt", hosts),
                name = trimmedName,
                host = trimmedHost,
                port = portInt,
                osType = pairing.osType ?: osType,
                sortOrder = existing?.sortOrder ?: ((hosts.maxOfOrNull { it.sortOrder } ?: -1) + 1),
                token = pairing.token,
            )
            preferences.saveHost(paired)
            paired
        }
    }

    /** A computer that moved away keeps the id made from its first address. */
    private fun newId(address: String, hosts: List<PairedHost>): String =
        generateSequence(1) { it + 1 }
            .map { if (it == 1) address else "$address-$it" }
            .first { id -> hosts.none { it.id == id } }
}
