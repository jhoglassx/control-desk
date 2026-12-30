package com.controldesk.domain.model

enum class DeviceKind { AUDIO_INPUT, AUDIO_OUTPUT }

data class ConnectedDevice(val id: String, val name: String, val kind: DeviceKind)
