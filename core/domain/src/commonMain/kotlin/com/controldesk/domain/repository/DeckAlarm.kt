package com.controldesk.domain.repository

/** Calls the user when a timer ends, until it is stopped. */
interface DeckAlarm {
    fun start()
    fun stop()
}
