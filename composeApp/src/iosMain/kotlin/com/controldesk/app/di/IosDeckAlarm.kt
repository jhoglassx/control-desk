package com.controldesk.app.di

import com.controldesk.domain.repository.DeckAlarm
import platform.AudioToolbox.AudioServicesPlayAlertSound
import platform.Foundation.NSTimer

class IosDeckAlarm : DeckAlarm {
    private var timer: NSTimer? = null

    override fun start() {
        stop()
        AudioServicesPlayAlertSound(ALARM)
        timer = NSTimer.scheduledTimerWithTimeInterval(1.5, repeats = true) { AudioServicesPlayAlertSound(ALARM) }
    }

    override fun stop() {
        timer?.invalidate()
        timer = null
    }

    private companion object {
        /** The system's short alarm; it also vibrates. */
        const val ALARM = 1005u
    }
}
