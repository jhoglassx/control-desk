package com.controldesk.app.viewmodel

import com.controldesk.domain.repository.DeckAlarm
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** [seconds] left on a timer or passed on a stopwatch. */
data class DeckTimer(val seconds: Int, val running: Boolean)

/** [ended] holds the titles of finished timers until the user dismisses them. */
data class DeckTimersState(val active: Map<String, DeckTimer> = emptyMap(), val ended: List<String> = emptyList())

/** Timers run on this device and go on while the user is on another page, profile or computer. */
class DeckTimers(private val scope: CoroutineScope, private val alarm: DeckAlarm, private val now: () -> Long) {
    private val _state = MutableStateFlow(DeckTimersState())
    val state: StateFlow<DeckTimersState> = _state.asStateFlow()
    private val jobs = mutableMapOf<String, Job>()
    private var silence: Job? = null

    /** Moment each running stopwatch would have started without pauses, and exact time of each paused one. */
    private val started = mutableMapOf<String, Long>()
    private val paused = mutableMapOf<String, Long>()

    /** Starts, pauses or continues. */
    fun toggle(id: String, title: String, seconds: Int) {
        val current = _state.value.active[id]
        if (current?.running == true) {
            jobs.remove(id)?.cancel()
            show(id, current.copy(running = false))
            return
        }
        val total = current?.seconds ?: seconds
        val end = now() + total * 1000L
        show(id, DeckTimer(total, true))
        jobs[id] = scope.launch {
            // Counting towards a fixed moment avoids drifting.
            while (true) {
                val left = end - now()
                if (left <= 0) break
                show(id, DeckTimer(((left + 999) / 1000).toInt(), true))
                delay((left - 1) % 1000 + 1)
            }
            jobs.remove(id)
            _state.update { it.copy(active = it.active - id, ended = it.ended + title) }
            alarm.start()
            silence?.cancel()
            silence = scope.launch {
                delay(MAX_RINGING_MS)
                alarm.stop()
            }
        }
    }

    /** Starts, pauses or continues. */
    fun toggleStopwatch(id: String) {
        started.remove(id)?.let { start ->
            jobs.remove(id)?.cancel()
            val passed = (now() - start).coerceAtLeast(0)
            paused[id] = passed
            show(id, DeckTimer((passed / 1000).toInt(), false))
            return
        }
        val start = now() - (paused.remove(id) ?: 0)
        started[id] = start
        jobs[id] = scope.launch {
            while (true) {
                val passed = (now() - start).coerceAtLeast(0) // the clock may be corrected backwards
                show(id, DeckTimer((passed / 1000).toInt(), true))
                delay(1000 - passed % 1000)
            }
        }
    }

    fun reset(id: String) {
        jobs.remove(id)?.cancel()
        started.remove(id)
        paused.remove(id)
        _state.update { it.copy(active = it.active - id) }
    }

    fun dismissEnded() {
        silence?.cancel()
        alarm.stop()
        _state.update { it.copy(ended = emptyList()) }
    }

    private fun show(id: String, timer: DeckTimer) = _state.update { it.copy(active = it.active + (id to timer)) }

    private companion object {
        const val MAX_RINGING_MS = 60_000L
    }
}
