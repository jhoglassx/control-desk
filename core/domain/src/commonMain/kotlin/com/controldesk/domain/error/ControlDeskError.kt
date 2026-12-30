package com.controldesk.domain.error

sealed class ControlDeskError(message: String) : Exception(message) {
    class Unauthorized(message: String = SESSION_EXPIRED) : ControlDeskError(message)
    class Offline(message: String = AGENT_OFFLINE) : ControlDeskError(message)
    class Generic(message: String) : ControlDeskError(message)

    companion object {
        const val SESSION_EXPIRED =
            "Este aparelho não está mais conectado a este computador. Em Configurações, conecte de novo com o PIN."
        const val AGENT_OFFLINE =
            "Agente offline. Abra o Control Desk no computador."
    }
}
