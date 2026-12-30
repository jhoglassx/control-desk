package com.controldesk.domain.model

import kotlinx.serialization.Serializable

@Serializable
enum class OsType {
    MACOS,
    WINDOWS,
    LINUX,
}

fun OsType.osShortLabel(): String = when (this) {
    OsType.MACOS -> "MAC"
    OsType.WINDOWS -> "WIN"
    OsType.LINUX -> "LIN"
}
