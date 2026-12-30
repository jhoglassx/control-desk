package com.controldesk.app.di

import android.content.Context
import android.media.AudioAttributes
import android.media.Ringtone
import android.media.RingtoneManager
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import com.controldesk.domain.repository.DeckAlarm

class AndroidDeckAlarm(private val context: Context) : DeckAlarm {
    private var ringtone: Ringtone? = null

    @Suppress("DEPRECATION") // The replacement needs Android 12.
    private val vibrator get() = context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator

    override fun start() {
        stop()
        val sound = RingtoneManager.getActualDefaultRingtoneUri(context, RingtoneManager.TYPE_ALARM)
            ?: RingtoneManager.getActualDefaultRingtoneUri(context, RingtoneManager.TYPE_NOTIFICATION)
        ringtone = sound?.let { RingtoneManager.getRingtone(context, it) }?.apply {
            audioAttributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) isLooping = true
            play()
        }
        vibrator?.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 500, 700), 0))
    }

    override fun stop() {
        ringtone?.stop()
        ringtone = null
        vibrator?.cancel()
    }
}
