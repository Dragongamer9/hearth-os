package dev.hearthos.truck.stream

import android.content.Context
import android.util.Base64
import com.limelight.binding.crypto.AndroidCryptoProvider
import com.limelight.nvstream.http.ComputerDetails
import com.limelight.nvstream.http.NvApp
import com.limelight.nvstream.http.NvHTTP
import com.limelight.nvstream.http.PairingManager
import dev.hearthos.truck.data.SafeFile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.File
import java.security.SecureRandom
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate

/** The laptop this screen streams from: where it is, and its Sunshine's certificate once they're paired. */
data class LaptopInfo(val address: String = "", val name: String = "", val cert: String = "") {
    val paired: Boolean get() = address.isNotBlank() && cert.isNotBlank()

    fun toJson(): JSONObject = JSONObject().put("address", address).put("name", name).put("cert", cert)

    companion object {
        fun from(j: JSONObject) = LaptopInfo(j.optString("address"), j.optString("name"), j.optString("cert"))
    }
}

/** Where a laptop's address goes: "192.168.1.20" or "laptop.tail1234.ts.net", with ":port" kept when given. */
fun addressOf(text: String): Pair<String, Int> {
    val t = text.trim().removePrefix("http://").removePrefix("https://").trimEnd('/')
    val host = t.substringBeforeLast(':', t).takeIf { t.count { it == ':' } == 1 } ?: t
    val port = if (t.count { it == ':' } == 1) t.substringAfterLast(':').toIntOrNull() ?: NvHTTP.DEFAULT_HTTP_PORT else NvHTTP.DEFAULT_HTTP_PORT
    return host to port
}

/** How the laptop is doing, checked live each time (never a saved guess). */
sealed class LaptopState(val words: String) {
    data object NotSet : LaptopState("No laptop added yet")
    data object Checking : LaptopState("Looking for the laptop…")
    data class Offline(val why: String) : LaptopState(why)
    data class NotPaired(val name: String) : LaptopState("$name is there, not paired yet")
    data class Pairing(val pin: String) : LaptopState("Type $pin on the laptop")
    data class Ready(val name: String, val apps: List<String>) : LaptopState("$name is ready")
}

/**
 * The laptop's Sunshine, through Moonlight's own connection code: finding it, pairing once with a PIN typed on the
 * laptop (Settings › Remote play › Type Moonlight's PIN), and what it can stream. The pairing is kept in laptop.json
 * the safe way; this screen's own key is Moonlight's (client.crt / client.key in the app's files).
 */
class Laptop(private val context: Context) {
    private val safe = SafeFile(File(context.filesDir, "laptop.json"))
    private val _info = MutableStateFlow(LaptopInfo())
    val info: StateFlow<LaptopInfo> = _info
    private val _state = MutableStateFlow<LaptopState>(LaptopState.NotSet)
    val state: StateFlow<LaptopState> = _state
    var problem: String? = null
        private set
    val crypto by lazy { AndroidCryptoProvider(context) }

    /** This screen's id for Sunshine (made once, kept). */
    val uniqueId: String

    init {
        var id = ""
        when (val l = safe.load()) {
            is SafeFile.Loaded.Good -> { _info.value = LaptopInfo.from(l.json); id = l.json.optString("uniqueId") }
            is SafeFile.Loaded.Broken -> problem = "${l.why}; the laptop's pairing is left as it was."
            SafeFile.Loaded.Missing -> {}
        }
        if (id.isBlank()) {
            id = ByteArray(8).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
            safe.save(JSONObject().put("uniqueId", id))
        }
        uniqueId = id
        if (_info.value.address.isNotBlank()) _state.value = LaptopState.Checking
    }

    fun cert(): X509Certificate? = _info.value.cert.takeIf { it.isNotBlank() }?.let {
        runCatching { CertificateFactory.getInstance("X.509").generateCertificate(ByteArrayInputStream(Base64.decode(it, Base64.NO_WRAP))) as X509Certificate }.getOrNull()
    }

    private fun save(i: LaptopInfo): Boolean {
        val r = safe.save(i.toJson())
        if (r.isSuccess) _info.value = i else problem = r.exceptionOrNull()?.message
        return r.isSuccess
    }

    private fun http(address: String, cert: X509Certificate?): NvHTTP {
        val (host, port) = addressOf(address)
        return NvHTTP(ComputerDetails.AddressTuple(host, port), 0, uniqueId, cert, crypto)
    }

    /** Looks at the laptop now: there or not, paired or not, and what it can stream. */
    suspend fun check(address: String = _info.value.address) = withContext(Dispatchers.IO) {
        if (address.isBlank()) { _state.value = LaptopState.NotSet; return@withContext }
        _state.value = LaptopState.Checking
        _state.value = try {
            val h = http(address, if (address == _info.value.address) cert() else null)
            val serverInfo = h.getServerInfo(true)
            val name = h.getComputerDetails(serverInfo).name ?: address
            if (h.getPairState(serverInfo) == PairingManager.PairState.PAIRED && address == _info.value.address && _info.value.cert.isNotBlank()) {
                LaptopState.Ready(name, h.appList.map { it.appName })
            } else LaptopState.NotPaired(name)
        } catch (e: Exception) {
            LaptopState.Offline(offlineWords(e))
        }
    }

    /** Pairs: shows a PIN, waits while it's typed on the laptop, then keeps the laptop's certificate. */
    suspend fun pair(address: String) = withContext(Dispatchers.IO) {
        val pin = PairingManager.generatePinString()
        _state.value = LaptopState.Pairing(pin)
        _state.value = try {
            val h = http(address, null)
            val serverInfo = h.getServerInfo(true)
            val name = h.getComputerDetails(serverInfo).name ?: address
            when (h.pairingManager.pair(serverInfo, pin)) {
                PairingManager.PairState.PAIRED -> {
                    val c = h.pairingManager.pairedCert
                    if (c != null && save(LaptopInfo(address, name, Base64.encodeToString(c.encoded, Base64.NO_WRAP)))) {
                        val again = http(address, c)
                        LaptopState.Ready(name, runCatching { again.appList.map { it.appName } }.getOrDefault(listOf("Desktop")))
                    } else LaptopState.Offline("Paired, but the pairing couldn't be saved: ${problem ?: "no certificate"}. Try again.")
                }
                PairingManager.PairState.PIN_WRONG -> LaptopState.Offline("The PIN didn't match. Try again and type the new one on the laptop.")
                PairingManager.PairState.ALREADY_IN_PROGRESS -> LaptopState.Offline("The laptop is already pairing with something. Wait a minute and try again.")
                else -> LaptopState.Offline("The laptop didn't finish pairing. Check Settings › Remote play is on there, then try again.")
            }
        } catch (e: Exception) {
            LaptopState.Offline(offlineWords(e))
        }
    }

    /** Forgets the laptop's pairing (the laptop's own list keeps this screen until it's removed there). */
    fun forget() { if (save(LaptopInfo(_info.value.address, _info.value.name, ""))) _state.value = LaptopState.NotPaired(_info.value.name.ifBlank { _info.value.address }) }

    fun app(name: String): NvApp = NvApp(name)

    companion object {
        fun offlineWords(e: Exception): String = when (e) {
            is java.net.UnknownHostException -> "Can't find that laptop name. Check the address, or use its number (like 192.168.1.20)."
            is java.net.ConnectException, is java.net.NoRouteToHostException -> "The laptop didn't answer. Is it on, on the same Wi-Fi, with Settings › Remote play turned on?"
            is java.net.SocketTimeoutException -> "The laptop took too long to answer. Is it awake and on the same Wi-Fi?"
            else -> "Couldn't reach the laptop (${e.message ?: e.javaClass.simpleName}). Check it's on and Remote play is turned on."
        }
    }
}
