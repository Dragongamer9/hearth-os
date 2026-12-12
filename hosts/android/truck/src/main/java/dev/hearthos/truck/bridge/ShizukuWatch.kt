package dev.hearthos.truck.bridge

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Shizuku's state, live (the owner, Dec 12: "If Shizuku isn't running then my maps etc don't show up on first start").
 * Shizuku hands its binder to Hearth Truck whenever it starts (also long after Hearth Truck did), so the listeners here
 * notice it at once: the Maps card, the stock bars and the door pop-up fill themselves in, no restart. A slow check
 * backs the listeners up. `state` holds Bridge.shizuku()'s words ("Ready", "Shizuku isn't running", …).
 */
object ShizukuWatch {
    private val _state = MutableStateFlow("Checking…")
    val state: StateFlow<String> = _state
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    @Volatile private var started = false

    fun start() {
        if (started) return
        started = true
        runCatching {
            rikka.shizuku.Shizuku.addBinderReceivedListenerSticky { check("Shizuku started") }
            rikka.shizuku.Shizuku.addBinderDeadListener { check("Shizuku stopped") }
            rikka.shizuku.Shizuku.addRequestPermissionResultListener { _, _ -> check("Shizuku permission answered") }
        }.onFailure { dev.hearthos.truck.data.TruckLog.log("shizuku listeners: ${it.message}") }
        scope.launch { while (true) { check(null); delay(SLOW_CHECK_MS) } }
    }

    /** Looks again now (a listener fired, or a button that changes Shizuku was tapped). */
    fun check(why: String?) {
        scope.launch {
            val now = Bridge.shizuku()
            if (now != _state.value) {
                if (why != null || _state.value != "Checking…") dev.hearthos.truck.data.TruckLog.log("shizuku: $now${why?.let { " ($it)" } ?: ""}")
                _state.value = now
            }
        }
    }

    val ready: Boolean get() = _state.value == "Ready"

    /** Waits (however long it takes) until Shizuku is running and lets Hearth Truck use it. */
    suspend fun whenReady() { _state.first { it == "Ready" } }

    const val SLOW_CHECK_MS = 10_000L
}
