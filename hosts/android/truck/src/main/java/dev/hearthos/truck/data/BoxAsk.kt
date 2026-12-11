package dev.hearthos.truck.data

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.IBinder
import android.os.Parcel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * Asking the CAN box for a reading (the owner, Dec 11: "Get reading from each using the canbox").
 *
 * The stereo's CAN app asks the box for a kind of message with Raise's data request, `2E 90 01 <kind> <checksum>`
 * (checksum = (0x90 + 0x01 + kind) XOR 0xFF), wrapped for the event center as `0D 08 …` and handed to its
 * IEventService.sendCanbusData (transaction 48), which writes it to the box's serial line (read from the CAN app's
 * code: GMOld/BuickCanService.getCanData, CanApp.getEvtService). Hearth Truck does exactly the same, and nothing else:
 * [refuse] lets through only that request, for a kind on [ASKABLE]. The box answers on MCU_MSG_CAN_ALL_INFO, which
 * [CanBox] already hears. Slow: one request every few seconds, never a flood.
 */
object BoxAsk {
    const val SERVICE_ACTION = "com.szchoiceway.eventcenter.EventService"
    const val SERVICE_PACKAGE = "com.szchoiceway.eventcenter"
    const val DESCRIPTOR = "com.szchoiceway.eventcenter.IEventService"
    const val SEND_CANBUS_DATA = 48

    /**
     * The kinds Hearth Truck may ask for: the ones the stereo's GM handler reads or asks for itself (0x03, 0x04, 0x13,
     * 0x24, 0x30, 0x60 are its own start-up requests), the dashboard and vehicle-info kinds, and the other GM kinds the
     * same app reads for this box family.
     */
    val ASKABLE: Set<Int> = setOf(
        0x03, 0x04, 0x0B, 0x13, 0x14, 0x15, 0x22, 0x23, 0x24, 0x26, 0x28, 0x29, 0x30, 0x31, 0x36, 0x5E, 0x60,
        // the same box family's other GM kinds (the CAN app's GMOld/GMCanService reads them): engine speed with
        // instant fuel use, tire pressures (two layouts), vehicle settings state, seatbelts
        0x32, 0x33, 0x43, 0x61, 0x65,
    )

    /** The box's data request for `kind` (2E 90 01 kind checksum). */
    fun request(kind: Int): ByteArray {
        val k = kind and 0xFF
        val cs = ((0x90 + 0x01 + k) and 0xFF) xor 0xFF
        return byteArrayOf(0x2E, 0x90.toByte(), 0x01, k.toByte(), cs.toByte())
    }

    /** As the event center takes it (0D 08 in front, as the CAN app sends on Android 7.1 and newer). */
    fun wrapped(kind: Int): ByteArray = byteArrayOf(0x0D, 0x08) + request(kind)

    /**
     * RED FLAG: only reads. The one thing that may be handed to the event center is a data request for a kind on
     * [ASKABLE], framed exactly as [wrapped] makes it. Anything else (climate keys, settings, volume, raw CAN, any
     * other box command) is refused. Returns why, or null when it may be sent.
     */
    fun refuse(bytes: ByteArray): String? {
        if (bytes.size != 7) return "not a data request (length ${bytes.size})"
        val kind = bytes[5].toInt() and 0xFF
        if (!bytes.contentEquals(wrapped(kind))) return "not exactly the box's data request"
        if (kind !in ASKABLE) return "kind 0x%02X isn't on the list Hearth Truck may ask for".format(kind)
        return null
    }

    data class Status(val state: String = "Not asking", val asked: Long = 0, val answered: Set<Int> = emptySet(), val silent: Set<Int> = emptySet())
    val status = MutableStateFlow(Status())

    /** When each kind was last asked for (ms), to tell an answer from a message the box sent by itself. */
    private val askedAt = HashMap<Int, Long>()
    /** Kinds the box sends by itself (heard with no request out): their readings stay "CAN box". */
    private val onItsOwn = HashSet<Int>()

    /** Whether a message of `kind` heard now is the answer to our request (so its readings are "CAN box (asked)"). */
    @Synchronized fun isAnswer(kind: Int, now: Long = System.currentTimeMillis()): Boolean {
        val at = askedAt[kind]
        val answer = at != null && now - at < 1500
        if (!answer) onItsOwn.add(kind)
        if (answer) status.value = status.value.copy(answered = status.value.answered + kind, silent = status.value.silent - kind)
        return answer && kind !in onItsOwn
    }

    @Synchronized private fun asked(kind: Int, now: Long) { askedAt[kind] = now }

    /** The order to ask in: everything once (to learn what answers), then only the kinds that answered. */
    fun next(round: Int, answered: Set<Int>, tried: Set<Int>): Int? {
        val untried = ASKABLE.filter { it !in tried }.sorted()
        if (untried.isNotEmpty()) return untried.first()
        val useful = answered.filter { it in ASKABLE }.sorted()
        if (useful.isEmpty()) return null
        return useful[round % useful.size]
    }

    @Volatile private var binder: IBinder? = null
    private var job: Job? = null

    private val conn = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, service: IBinder?) { binder = service }
        override fun onServiceDisconnected(name: ComponentName?) { binder = null }
    }

    /** Hands one request to the event center; false (and why, in the log) when it can't. */
    fun send(kind: Int): Boolean {
        val bytes = wrapped(kind)
        refuse(bytes)?.let { TruckLog.log("can box: refused to ask: $it"); return false }
        val b = binder ?: return false
        val data = Parcel.obtain(); val reply = Parcel.obtain()
        return try {
            data.writeInterfaceToken(DESCRIPTOR)
            data.writeByteArray(bytes)
            b.transact(SEND_CANBUS_DATA, data, reply, 0)
            reply.readException()
            asked(kind, System.currentTimeMillis())
            true
        } catch (e: Exception) {
            TruckLog.log("can box: the event center didn't take the request: ${e.message}")
            false
        } finally { data.recycle(); reply.recycle() }
    }

    /** Starts asking, one kind every `everyMs` (3 s), for as long as the app runs. */
    fun start(context: Context, scope: CoroutineScope, everyMs: Long = 3000) {
        if (job != null) return
        val app = context.applicationContext
        val ok = runCatching { app.bindService(Intent(SERVICE_ACTION).setPackage(SERVICE_PACKAGE), conn, Context.BIND_AUTO_CREATE) }.getOrDefault(false)
        if (!ok) {
            status.value = Status("The stereo's event service won't let Hearth Truck ask (only what the box sends by itself is read)")
            TruckLog.log("can box: couldn't reach the event service; not asking")
            return
        }
        job = scope.launch(Dispatchers.IO) {
            val tried = HashSet<Int>()
            var round = 0
            var sent = 0L
            delay(4000)
            while (isActive) {
                if (binder == null) { status.value = status.value.copy(state = "Waiting for the stereo's event service"); delay(5000); continue }
                val st = status.value
                // a kind tried twice with no answer is silent on this truck
                val kind = next(round, st.answered, tried)
                if (kind == null) { status.value = st.copy(state = "The box answered none of the requests"); delay(30_000); continue }
                if (send(kind)) {
                    sent++
                    if (kind !in tried) {
                        tried.add(kind)
                        scope.launch { delay(2000); if (kind !in status.value.answered) status.value = status.value.copy(silent = status.value.silent + kind) }
                    }
                    status.value = status.value.copy(state = "Asking the box, one reading every ${everyMs / 1000} s", asked = sent)
                }
                round++
                delay(everyMs)
            }
        }
    }
}
