package dev.hearthos.truck.data

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Binder
import android.os.IBinder
import android.os.Parcel
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * The stereo's cloud SIM (GlocalMe, a virtual SIM). Its app turns Wi-Fi off before it starts the SIM, and its background
 * service (com.ucloudlink.uservice) drops the SIM when Wi-Fi connects unless "keep the cloud SIM on with Wi-Fi" is set.
 * That setting has no switch in GlocalMe, so Hearth Truck sends it to the service itself, the same way GlocalMe talks
 * to it: a bound service ("com.sprd.ui.IUcloudMsgDecode") taking protobuf messages (the owner, Dec 6: "Do what you need
 * to do so I can keep it on with WiFi"). Our own code, written from how the stereo's app talks to the service.
 */
object CloudSim {
    const val PKG = "com.ucloudlink.uservice"
    const val ACTION = "com.ucloudlink.refact.product.mifi.connect.aidl.UIMsgAidlService"
    const val DECODE = "com.sprd.ui.IUcloudMsgDecode"
    const val ENCODE = "com.sprd.ui.IUcloudMsgEncode"
    // IUcloudMsgDecode calls
    const val REGISTER = 1
    const val SEND = 3
    // IUcloudMsgEncode calls (the service answering)
    const val REPLY = 1
    const val READY = 2

    // message ids (uc_msg_id_e)
    const val REQ_SET_CLOUD_ENABLE_CONFIG = 1004
    const val REQ_UI_CONFIG = 1006
    const val REQ_CLOUD_CARD_STATE = 1003
    // config keys (ConfigKey)
    const val WHEN_WIFI = 3
    const val WHEN_PHY = 4

    fun installed(context: Context): Boolean = runCatching { context.packageManager.getPackageInfo(PKG, 0); true }.getOrDefault(false)

    // ---- protobuf, by hand: just the few fields these messages use ----
    private fun varint(out: ByteArrayOutputStream, v: Long) { var x = v; while (true) { if (x and 0x7FL.inv() == 0L) { out.write(x.toInt()); return }; out.write(((x and 0x7F) or 0x80).toInt()); x = x ushr 7 } }
    private fun tag(out: ByteArrayOutputStream, field: Int, wire: Int) = varint(out, ((field shl 3) or wire).toLong())
    private fun int(out: ByteArrayOutputStream, field: Int, v: Int) { tag(out, field, 0); varint(out, v.toLong()) }
    private fun bytes(out: ByteArrayOutputStream, field: Int, b: ByteArray) { tag(out, field, 2); varint(out, b.size.toLong()); out.write(b) }

    /** uc_msg_api { msg_id = id (1), token = 2 (2), config = UcConfig { key (1), value (2) } (2004) }. */
    fun message(id: Int, configKey: Int? = null, configValue: String? = null): ByteArray {
        val out = ByteArrayOutputStream()
        int(out, 1, id)
        int(out, 2, 2)
        if (configKey != null) {
            val c = ByteArrayOutputStream()
            int(c, 1, configKey)
            if (configValue != null) bytes(c, 2, configValue.toByteArray())
            bytes(out, 2004, c.toByteArray())
        }
        return out.toByteArray()
    }

    fun keepOnWithWifi(on: Boolean) = message(REQ_SET_CLOUD_ENABLE_CONFIG, WHEN_WIFI, if (on) "1" else "0")

    const val VSIM_FORBIDDEN = 143
    const val REQ_ENABLE_CLOUD_CARD = 1001

    /** 143 WEB_REQ_VSIM_FORBIDDEN { enable 0 } ("the cloud SIM isn't forbidden"): sent before 1001. */
    fun allowMessage(): ByteArray {
        val out = ByteArrayOutputStream()
        int(out, 1, VSIM_FORBIDDEN)
        int(out, 2, 2)
        val c = ByteArrayOutputStream()
        int(c, 1, 0)
        bytes(out, VSIM_FORBIDDEN, c.toByteArray())
        return out.toByteArray()
    }

    /**
     * Starts the cloud SIM the way that worked on the owner's stereo (Dec 7: 143 {enable 0} then 1001), straight
     * through the service and never through GlocalMe's own Start button, which turns the stereo's Wi-Fi off first.
     */
    fun startMessages(): List<ByteArray> = listOf(allowMessage(), message(REQ_ENABLE_CLOUD_CARD))

    /**
     * Why the service said no, in plain words, from its answers (exception 204 {1 state, 2 err_code}); null when none
     * of its answers was a refusal. 1061: it won't start while the stereo is on Wi-Fi (seen Dec 7). Progress
     * answers (204 with err_code 0) aren't refusals.
     */
    fun refusal(answers: String): String? {
        // 204 also reports progress while it starts (err_code 0, run step 10..100: Dec 11); only a non-zero code is a no
        val m = Regex("""204=\{([^}]*)\}""").findAll(answers).firstOrNull { f ->
            Regex("""(?:^| )2=(\d+)""").find(f.groupValues[1])?.groupValues?.get(1).let { it == null || it != "0" }
        } ?: return null
        val code = Regex("""(?:^| )2=(\d+)""").find(m.groupValues[1])?.groupValues?.get(1)
        return when (code) {
            "1061" -> "the cloud SIM service won't start while the stereo is on Wi-Fi"
            null -> "the cloud SIM service said no (${m.groupValues[1].trim()})"
            else -> "the cloud SIM service said no (error $code)"
        }
    }

    /** Reads a reply's fields as "field=value" (nested messages shown in {}); enough to see what the service said. */
    fun describe(b: ByteArray, depth: Int = 0): String {
        val sb = StringBuilder(); var i = 0
        fun rv(): Long { var r = 0L; var s = 0; while (i < b.size) { val x = b[i++].toInt() and 0xFF; r = r or ((x and 0x7F).toLong() shl s); if (x < 0x80) break; s += 7 }; return r }
        try {
            while (i < b.size) {
                val t = rv(); val f = (t ushr 3).toInt(); val w = (t and 7).toInt()
                when (w) {
                    0 -> sb.append(f).append('=').append(rv()).append(' ')
                    2 -> {
                        val n = rv().toInt(); val sub = b.copyOfRange(i, minOf(b.size, i + n)); i += n
                        val text = String(sub)
                        if (sub.isNotEmpty() && text.all { it.code in 32..126 }) sb.append(f).append("=\"").append(text).append("\" ")
                        else if (depth < 4) sb.append(f).append("={").append(describe(sub, depth + 1).trim()).append("} ")
                        else sb.append(f).append("=[").append(sub.size).append(" bytes] ")
                    }
                    1 -> { sb.append(f).append("=8 bytes "); i += 8 }
                    5 -> { sb.append(f).append("=4 bytes "); i += 4 }
                    else -> { sb.append("?"); break }
                }
            }
        } catch (_: Exception) { sb.append("…") }
        return sb.toString().trim()
    }

    fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }
    fun unhex(s: String): ByteArray = s.replace(" ", "").chunked(2).map { it.toInt(16).toByte() }.toByteArray()

    /**
     * Binds the service, registers to hear its answers, sends each message, waits [waitSeconds] for answers and
     * unbinds. Returns what happened in plain lines (sent, each answer described); never throws.
     */
    fun talk(context: Context, messages: List<ByteArray>, waitSeconds: Long = 6): String {
        val log = StringBuilder()
        if (!installed(context)) return "The cloud SIM service isn't on this stereo"
        val answers = mutableListOf<String>()
        val callback = object : Binder() {
            override fun onTransact(code: Int, data: Parcel, reply: Parcel?, flags: Int): Boolean {
                if (code == INTERFACE_TRANSACTION) { reply?.writeString(ENCODE); return true }
                return runCatching {
                    data.enforceInterface(ENCODE)
                    when (code) {
                        REPLY -> { val b = data.createByteArray() ?: ByteArray(0); synchronized(answers) { answers.add(describe(b)) } }
                        READY -> synchronized(answers) { answers.add("(the service says it's ready)") }
                        else -> synchronized(answers) { answers.add("(call $code)") }
                    }
                    reply?.writeNoException()
                    true
                }.getOrDefault(false)
            }
        }
        val bound = CountDownLatch(1)
        var service: IBinder? = null
        val conn = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName?, b: IBinder?) { service = b; bound.countDown() }
            override fun onServiceDisconnected(name: ComponentName?) { service = null }
        }
        val intent = Intent(ACTION).setPackage(PKG)
        val ok = runCatching { context.applicationContext.bindService(intent, conn, Context.BIND_AUTO_CREATE) }.getOrElse { log.appendLine("couldn't reach it: ${it.message}"); false }
        if (!ok) return log.append("The cloud SIM service didn't let Hearth Truck connect").toString()
        try {
            if (!bound.await(8, TimeUnit.SECONDS) || service == null) return log.append("The cloud SIM service didn't answer").toString()
            val s = service!!
            call(s, REGISTER) { it.writeStrongBinder(callback) }?.let { log.appendLine("register: $it") }
            Thread.sleep(500)
            for (m in messages) {
                val err = call(s, SEND) { it.writeByteArray(m) }
                log.appendLine("sent ${describe(m)}" + (err?.let { " — $it" } ?: ""))
            }
            Thread.sleep(waitSeconds * 1000)
            call(s, 2) { it.writeStrongBinder(callback) } // unRegisterCallback
        } finally {
            runCatching { context.applicationContext.unbindService(conn) }
        }
        synchronized(answers) { if (answers.isEmpty()) log.appendLine("no answer") else answers.forEach { log.appendLine("answer: $it") } }
        return log.toString().trim()
    }

    /** One call on the service; null when it went through, otherwise what went wrong. */
    private fun call(s: IBinder, code: Int, write: (Parcel) -> Unit): String? {
        val data = Parcel.obtain(); val reply = Parcel.obtain()
        return try {
            data.writeInterfaceToken(DECODE); write(data)
            s.transact(code, data, reply, 0)
            reply.readException(); null
        } catch (e: Exception) { e.message ?: e.javaClass.simpleName } finally { data.recycle(); reply.recycle() }
    }
}
