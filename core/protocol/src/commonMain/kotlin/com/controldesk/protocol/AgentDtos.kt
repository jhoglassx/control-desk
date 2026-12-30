package com.controldesk.protocol

import kotlinx.serialization.Serializable

@Serializable
data class HealthResponse(val os: String? = null)

@Serializable
data class PairRequest(
    val pin: String,
)

@Serializable
data class PairResponse(
    val ok: Boolean = true,
    val token: String? = null,
    val message: String? = null,
)

@Serializable
data class IdentifyRequest(val nonce: String)

/** One proof for each phone paired with that computer. */
@Serializable
data class IdentifyResponse(val proofs: List<String> = emptyList())

@Serializable
data class InstalledAppInfo(
    val name: String,
    val bundlePath: String,
    val iconBase64: String? = null,
)

@Serializable
data class InstalledAppsResponse(val apps: List<InstalledAppInfo> = emptyList())

@Serializable
data class BrowseFilesRequest(val path: String? = null, val extensions: List<String> = emptyList())

@Serializable
data class BrowseFileEntry(val name: String, val path: String, val isDirectory: Boolean)

@Serializable
data class BrowseFilesResponse(
    val path: String,
    val parentPath: String? = null,
    val entries: List<BrowseFileEntry> = emptyList(),
)

@Serializable
data class AudioInfo(
    val volumeMuted: Boolean = false,
    val micMuted: Boolean = false,
)

@Serializable
data class RunningAppInfo(
    val name: String,
    val appName: String = name,
    val iconBase64: String? = null,
    val isActive: Boolean = false,
    val isVisible: Boolean = true,
    val bundlePath: String? = null,
)
