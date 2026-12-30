package com.controldesk.domain.model

import kotlinx.serialization.Serializable

/** Decks are kept by [id], which does not change with the address. */
@Serializable
data class PairedHost(
    val id: String,
    val name: String,
    val host: String,
    val port: Int,
    val osType: OsType,
    val sortOrder: Int,
    val token: String,
)

data class PinnedAppShortcut(
    val id: String,
    val name: String,
    val bundlePath: String,
    val iconBase64: String? = null,
)

data class MacFileEntry(
    val name: String,
    val path: String,
    val isDirectory: Boolean,
)

data class MacFileListing(
    val path: String,
    val parentPath: String? = null,
    val entries: List<MacFileEntry> = emptyList(),
)

data class RunningApp(
    val appName: String,
    val iconBase64: String? = null,
    val isActive: Boolean = false,
    val isVisible: Boolean = true,
    val bundlePath: String? = null,
)
