package dev.hearthos.truck.data

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

/**
 * A USB CAN adapter on the CAN wires behind the stereo (no OBD-II port; the owner, Dec 11). Adapters that speak
 * slcan (the Lawicel text protocol) over USB serial (CDC-ACM): CANable / CANable 2 with slcan firmware, and the like.
 * Opened listen-only ("L"): the adapter never sends a frame or even acknowledges one, so it can't change anything
 * on the truck. NOT TESTED on the truck yet (the owner doesn't have one): marked so on the page.
 *
 * Not supported: candleLight / gs_usb firmware (a different, binary protocol; flash slcan firmware instead), and
 * GM's single-wire bus (one wire, 33.3k; needs a single-wire transceiver, which these adapters don't have).
 */
object Slcan {
    /** The speeds slcan knows ("S0" … "S8"), in bits a second. */
    val SPEEDS = listOf(10_000, 20_000, 50_000, 100_000, 125_000, 250_000, 500_000, 800_000, 1_000_000)
    fun speedCommand(bps: Int): String? = SPEEDS.indexOf(bps).takeIf { it >= 0 }?.let { "S$it" }

    sealed class Line {
        data class Frame(val id: Int, val data: ByteArray, val extended: Boolean) : Line()
        data object Ok : Line()
        data object Error : Line()
        data object Other : Line()
    }

    private fun hex(s: String) = s.isNotEmpty() && s.all { it.isDigit() || it in 'A'..'F' || it in 'a'..'f' }

    /**
     * One line from the adapter (without its "\r"): "t0C98000…" (11-bit id, length, data, maybe a 4-digit time),
     * "T18DAF1108…" (29-bit), "r"/"R" (remote frames: no data), "" or "z"/"Z" (OK), "\u0007" (error).
     */
    fun line(raw: String): Line {
        val t = raw.trim('\n', ' ')
        if (t.isEmpty() || t == "z" || t == "Z") return Line.Ok
        if (t[0] == '\u0007') return Line.Error
        val (idLen, ext) = when (t[0]) { 't', 'r' -> 3 to false; 'T', 'R' -> 8 to true; else -> return Line.Other }
        if (t.length < 1 + idLen + 1) return Line.Other
        val id = t.substring(1, 1 + idLen).takeIf(::hex)?.toLong(16)?.toInt() ?: return Line.Other
        val len = t[1 + idLen].digitToIntOrNull() ?: return Line.Other
        if (len > 8) return Line.Other
        if (t[0] == 'r' || t[0] == 'R') return Line.Frame(id, ByteArray(0), ext)
        val dataStart = 2 + idLen
        val dataHex = t.substring(dataStart).take(len * 2)
        if (dataHex.length != len * 2 || !hex(dataHex) && len > 0) return Line.Other
        return Line.Frame(id, ByteArray(len) { dataHex.substring(it * 2, it * 2 + 2).toInt(16).toByte() }, ext)
    }

    /** Lines from a chunk of the adapter's output, keeping an unfinished last line for the next chunk. */
    fun split(buffer: StringBuilder, chunk: String): List<String> {
        buffer.append(chunk)
        val out = ArrayList<String>()
        var at = buffer.indexOfAny(charArrayOf('\r', '\u0007'))
        while (at >= 0) {
            out.add(if (buffer[at] == '\u0007') "\u0007" else buffer.substring(0, at))
            buffer.delete(0, at + 1)
            at = buffer.indexOfAny(charArrayOf('\r', '\u0007'))
        }
        if (buffer.length > 4096) buffer.setLength(0)
        return out
    }

    /**
     * RED FLAG: Hearth Truck never writes to the truck. To the adapter it only sends: close (C), a speed (S0–S8),
     * open listen-only (L), timestamps off (Z0), and asks for the version (V, v, N) or status (F). Never "O" (open
     * normally: it would take part on the bus), never "t", "T", "r", "R" (send a frame), never custom timing ("s").
     */
    fun refuse(command: String): String? = when {
        command == "C" || command == "L" || command == "Z0" || command in setOf("V", "v", "N", "F") -> null
        Regex("S[0-8]").matches(command) -> null
        command.startsWith("O") -> "opening normally takes part on the bus; Hearth Truck opens listen-only (L)"
        command.isNotEmpty() && command[0] in "tTrR" -> "sending frames writes to the truck"
        else -> "\"$command\" isn't on the read-only list"
    }

    /** How the reader is doing, for the page. */
    data class Status(val state: String = "No USB CAN adapter", val device: String = "", val speed: Int = 0, val frames: Long = 0, val errors: Int = 0, val running: Boolean = false)
    val status = MutableStateFlow(Status())

    /** USB serial adapters this reader can open: CDC-ACM (a data interface with a bulk in and a bulk out). */
    fun usable(d: UsbDevice): Boolean = cdcData(d) != null

    private fun cdcData(d: UsbDevice): UsbInterface? = (0 until d.interfaceCount).map { d.getInterface(it) }.firstOrNull { i ->
        i.interfaceClass == UsbConstants.USB_CLASS_CDC_DATA && (0 until i.endpointCount).any { i.getEndpoint(it).type == UsbConstants.USB_ENDPOINT_XFER_BULK && i.getEndpoint(it).direction == UsbConstants.USB_DIR_IN }
    }

    fun devices(context: Context): List<UsbDevice> {
        val m = context.getSystemService(Context.USB_SERVICE) as? UsbManager ?: return emptyList()
        return m.deviceList.values.filter(::usable)
    }

    private const val ASK = "dev.hearthos.truck.USB_CAN_PERMISSION"
    private var job: Job? = null

    /** Asks Android for the adapter (it shows "Allow Hearth Truck to access…"), then reads. */
    fun start(context: Context, scope: CoroutineScope, device: UsbDevice, speed: Int = 500_000) {
        val m = context.getSystemService(Context.USB_SERVICE) as UsbManager
        if (m.hasPermission(device)) { read(context, scope, m, device, speed); return }
        status.value = Status("Waiting for Android's Allow", device.productName ?: device.deviceName)
        val app = context.applicationContext
        val r = object : BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) {
                runCatching { app.unregisterReceiver(this) }
                if (i?.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false) == true) read(app, scope, m, device, speed)
                else status.value = Status("Android's Allow wasn't pressed: tap Use this adapter to ask again", device.productName ?: device.deviceName)
            }
        }
        val f = IntentFilter(ASK)
        if (android.os.Build.VERSION.SDK_INT >= 33) app.registerReceiver(r, f, Context.RECEIVER_NOT_EXPORTED) else app.registerReceiver(r, f)
        val flags = if (android.os.Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        m.requestPermission(device, PendingIntent.getBroadcast(app, 0, Intent(ASK).setPackage(app.packageName), flags))
    }

    fun stop() {
        job?.cancel(); job = null
        status.value = status.value.copy(state = "Stopped", running = false)
    }

    private fun send(conn: UsbDeviceConnection, out: UsbEndpoint, command: String): Boolean {
        refuse(command)?.let { TruckLog.log("usb can: refused to send $command: $it"); return false }
        val b = "$command\r".toByteArray()
        return conn.bulkTransfer(out, b, b.size, 500) == b.size
    }

    private fun read(context: Context, scope: CoroutineScope, m: UsbManager, device: UsbDevice, speed: Int) {
        job?.cancel()
        val name = device.productName ?: device.deviceName
        job = scope.launch(Dispatchers.IO) {
            val data = cdcData(device) ?: run { status.value = Status("This USB device isn't a USB serial (slcan) adapter", name); return@launch }
            val conn = m.openDevice(device) ?: run { status.value = Status("Android wouldn't open the adapter: unplug it and try again", name); return@launch }
            try {
                val control = (0 until device.interfaceCount).map { device.getInterface(it) }.firstOrNull { it.interfaceClass == UsbConstants.USB_CLASS_COMM }
                control?.let { conn.claimInterface(it, true) }
                conn.claimInterface(data, true)
                val inEp = (0 until data.endpointCount).map { data.getEndpoint(it) }.first { it.type == UsbConstants.USB_ENDPOINT_XFER_BULK && it.direction == UsbConstants.USB_DIR_IN }
                val outEp = (0 until data.endpointCount).map { data.getEndpoint(it) }.firstOrNull { it.type == UsbConstants.USB_ENDPOINT_XFER_BULK && it.direction == UsbConstants.USB_DIR_OUT }
                    ?: run { status.value = Status("The adapter has no way to set it up (no bulk out)", name); return@launch }
                val ctlIndex = control?.id ?: 0
                // USB serial line: 115200 8N1, then DTR/RTS on (CDC SET_LINE_CODING, SET_CONTROL_LINE_STATE)
                conn.controlTransfer(0x21, 0x20, 0, ctlIndex, byteArrayOf(0x00, 0xC2.toByte(), 0x01, 0x00, 0x00, 0x00, 0x08), 7, 500)
                conn.controlTransfer(0x21, 0x22, 0x03, ctlIndex, null, 0, 500)
                val sCmd = speedCommand(speed) ?: "S6"
                for (c in listOf("C", sCmd, "Z0", "L")) { send(conn, outEp, c); Thread.sleep(50) }
                var st = Status("Listening (listen-only) at ${speed / 1000}k", name, speed, running = true)
                status.value = st
                TruckLog.log("usb can: listening to $name at ${speed / 1000}k, listen-only")
                val buf = ByteArray(16384)
                val pending = StringBuilder()
                val batch = ArrayList<Pair<Int, ByteArray>>()
                var since = System.currentTimeMillis()
                while (isActive) {
                    val n = conn.bulkTransfer(inEp, buf, buf.size, 200)
                    if (n > 0) for (l in split(pending, String(buf, 0, n, Charsets.ISO_8859_1))) when (val x = line(l)) {
                        is Line.Frame -> if (!x.extended) batch.add(x.id to x.data)
                        Line.Error -> st = st.copy(errors = st.errors + 1)
                        else -> {}
                    }
                    val now = System.currentTimeMillis()
                    if (now - since >= 250) {
                        if (batch.isNotEmpty()) {
                            CanBus.heard(ArrayList(batch), now - since, now, Source.UsbCan)
                            st = st.copy(frames = st.frames + batch.size)
                            batch.clear()
                        }
                        status.value = st
                        since = now
                    }
                }
            } catch (e: Exception) {
                status.value = Status("The adapter stopped: ${e.message ?: "unplugged?"}", name)
            } finally {
                runCatching { conn.close() }
                if (status.value.running) status.value = status.value.copy(running = false, state = "Stopped")
            }
        }
    }
}
