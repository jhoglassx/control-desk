package com.controldesk.data

import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.convert
import kotlinx.cinterop.refTo
import kotlinx.cinterop.usePinned
import platform.CoreCrypto.CCHmac
import platform.CoreCrypto.CC_SHA256
import platform.CoreCrypto.CC_SHA256_DIGEST_LENGTH
import platform.CoreCrypto.kCCHmacAlgSHA256

@OptIn(ExperimentalForeignApi::class)
internal actual fun sha256(data: ByteArray): ByteArray {
    val result = UByteArray(CC_SHA256_DIGEST_LENGTH)
    CC_SHA256(data.refTo(0), data.size.convert(), result.refTo(0))
    return result.toByteArray()
}

@OptIn(ExperimentalForeignApi::class)
internal actual fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray {
    val result = ByteArray(CC_SHA256_DIGEST_LENGTH)
    result.usePinned {
        CCHmac(kCCHmacAlgSHA256, key.refTo(0), key.size.convert(), data.refTo(0), data.size.convert(), it.addressOf(0))
    }
    return result
}
