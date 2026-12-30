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
            val id = "$trimmedHost:$portInt"
            val paired = PairedHost(
                id = id,
                name = trimmedName,
                host = trimmedHost,
                port = portInt,
                osType = pairing.osType ?: osType,
                sortOrder = hosts.find { it.id == id }?.sortOrder ?: hosts.size,
                token = pairing.token,
            )
            preferences.saveHost(paired)
            paired
        }
    }
}
