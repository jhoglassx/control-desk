package com.controldesk.domain.error

sealed class ControlDeskError(message: String) : Exception(message) {
    class Unauthorized(message: String = SESSION_EXPIRED) : ControlDeskError(message)
    class Offline(message: String = AGENT_OFFLINE) : ControlDeskError(message)
    class Generic(message: String) : ControlDeskError(message)

    companion object {
        const val SESSION_EXPIRED =
            "Sessão expirada. Vá em + Parear, use o PIN do agente e pareie o PC de novo."
        const val AGENT_OFFLINE =
            "Agente offline. Abra o Control Desk no computador."
        const val EMPTY_WINDOWS =
            "Nenhuma janela detectada. No computador, abra o Control Desk e permita o controle de janelas."
        const val ACCESSIBILITY_OFF =
            "No computador, abra o Control Desk e permita o controle de janelas."
    }
}
