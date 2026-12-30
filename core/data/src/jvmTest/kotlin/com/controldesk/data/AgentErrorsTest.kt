package com.controldesk.data

import java.net.SocketException
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class AgentErrorsTest {
    @Test
    fun aDroppedConnectionCountsAsOffline() {
        assertTrue(isOffline(SocketException("Software caused connection abort")))
        assertTrue(isOffline(RuntimeException(SocketException("Connection reset"))))
        assertFalse(isOffline(IllegalStateException("x")))
    }
}
