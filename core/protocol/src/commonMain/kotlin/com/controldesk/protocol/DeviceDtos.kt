package com.controldesk.protocol

import kotlinx.serialization.Serializable

@Serializable
data class DeviceInfo(val id: String, val name: String, val kind: String)

@Serializable
data class DeviceCatalogResponse(val devices: List<DeviceInfo> = emptyList())
