package com.controldesk.data

internal expect fun sha256(data: ByteArray): ByteArray

internal expect fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray

/** What a computer paired with this [token] answers to [nonce]. It keeps only the hash of the token. */
internal fun proofOf(token: String, nonce: String): String =
    hmacSha256(sha256(token.encodeToByteArray()).toHexString().encodeToByteArray(), nonce.encodeToByteArray()).toHexString()
