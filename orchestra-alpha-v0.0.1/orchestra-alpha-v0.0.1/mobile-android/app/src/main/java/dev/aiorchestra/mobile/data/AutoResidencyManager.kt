package dev.aiorchestra.mobile.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Synchronized automatic model residency manager (Project Omega Section 30).
 * - Never unloads while native generation is actively running (`inFlight`).
 * - Schedules idle unload after configurable timeout (default 5 minutes).
 */
class AutoResidencyManager(
    private val scope: CoroutineScope,
    private val idleTimeoutMs: Long = 5 * 60 * 1000L
) {
    private val inFlight = AtomicBoolean(false)
    private var timerJob: Job? = null

    fun markInferenceStarted() {
        inFlight.set(true)
        timerJob?.cancel()
        timerJob = null
    }

    fun markInferenceFinished() {
        inFlight.set(false)
        scheduleIdleUnload()
    }

    fun scheduleIdleUnload() {
        timerJob?.cancel()
        timerJob = scope.launch {
            delay(idleTimeoutMs.coerceAtLeast(15_000L))
            if (!inFlight.get() && LlamaNativeEngine.isLoaded()) {
                LlamaNativeEngine.unload()
            }
        }
    }

    fun cancel() {
        timerJob?.cancel()
        timerJob = null
    }
}
