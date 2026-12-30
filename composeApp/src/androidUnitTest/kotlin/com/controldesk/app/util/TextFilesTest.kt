package com.controldesk.app.util

import java.io.ByteArrayInputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class TextFilesTest {
    private fun read(bytes: ByteArray, limit: Int = MAX_TEXT_FILE) = ByteArrayInputStream(bytes).smallText(limit)

    @Test
    fun readsTextAcrossSeveralReads() {
        val text = "ação 🎛\n".repeat(5_000)
        assertEquals(text, read(text.encodeToByteArray()))
        assertEquals("", read(ByteArray(0)))
    }

    @Test
    fun refusesOnlyFilesOverTheLimit() {
        assertEquals("12345", read("12345".encodeToByteArray(), limit = 5))
        assertNull(read("123456".encodeToByteArray(), limit = 5))
    }

    @Test
    fun refusesWhatIsNotUtf8() = assertNull(read(byteArrayOf(0x7B, 0xE7.toByte(), 0x7D)))

    @Test
    fun dropsTheByteOrderMark() = assertEquals("{}", read("\uFEFF{}".encodeToByteArray()))
}
