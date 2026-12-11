package dev.hearthos.truck.data

import org.json.JSONObject
import java.io.File

/**
 * The stereo's own door pop-up (the owner, Dec 11: "when I open a door the stock door open shows up, need that not
 * to"). It's the stereo's CAN app's DoorInfoWindow (com.szchoiceway.canbus), and it only listens for door messages
 * (MCU_CAR_DOOR_INFO / ACCORD_DOOR_INFO) when the stereo's own setting `Sys_set_show_door_state` is 1 (read from
 * the CAN app's dex, DoorInfoWindow.registerReceiver). That setting lives in the stereo's settings store,
 * content://com.szchoiceway.eventcenter.SysVarProvider/SysVar (keyname, keyvalue "1"/"0"), the same store the
 * stereo's settings write. Hearth Truck's switch "Hide the stereo's door pop-up" sets it to 0 through Shizuku's
 * `content` command (nothing else on the stereo is touched), remembers what it was, and puts it back when the switch
 * is turned off. The CAN app reads it when it starts, so it takes effect the next time the stereo starts (the truck
 * is switched off and on). Hearth Truck shows its own open doors (the truck picture and the warnings line).
 */
object StereoDoorPopup {
    const val URI = "content://com.szchoiceway.eventcenter.SysVarProvider/SysVar"
    const val KEY = "Sys_set_show_door_state"
    /** `was` when the stereo had no such setting (its default is off), so there's nothing to put back. */
    const val MISSING = "missing"

    /** keyvalue from `content query` ("Row: 0 _id=4, keyname=Sys_set_show_door_state, keyvalue=1"), or null. */
    fun parse(out: String): String? = Regex("""keyname=$KEY, keyvalue=([^,\s]*)""").find(out)?.groupValues?.get(1)
        ?: Regex("""keyvalue=([^,\s]*)""").find(out)?.groupValues?.get(1)

    /** What to write (null: nothing) and what to remember as "what it was" (null: nothing to put back). */
    data class Plan(val write: String?, val was: String?)

    /**
     * Hide: write 0 and remember what it was (only the first time, so turning it on twice never loses the stereo's own
     * value). Show again: put back what it was, then forget it. `now` null: the stereo has no such row.
     */
    fun plan(hide: Boolean, now: String?, was: String?): Plan = when {
        hide && now == "0" -> Plan(null, was)
        hide -> Plan("0", was ?: (now ?: MISSING))
        was == null || was == MISSING -> Plan(null, null)
        now == was -> Plan(null, null)
        else -> Plan(was, null)
    }

    private fun stateFile(dir: File) = SafeFile(File(dir, "stereo-door-popup.json"))

    private fun readWas(dir: File): String? = (stateFile(dir).load() as? SafeFile.Loaded.Good)?.json?.optString("was")?.ifBlank { null }

    /** The stereo's value now (Shizuku), or null; the second is why it couldn't be read. Off the main thread. */
    fun read(): Pair<String?, String?> {
        if (!StereoKeys.shizuku()) return null to "needs Shizuku running"
        val out = dev.hearthos.truck.bridge.Bridge.adb("content query --uri $URI --projection keyname:keyvalue --where \"keyname='$KEY'\"", 15)
        if (out.contains("rror") || out.contains("xception")) return null to out.lines().firstOrNull { it.contains("rror") || it.contains("xception") }?.trim()
        return parse(out) to null
    }

    private fun write(v: String, exists: Boolean): String? {
        val cmd = if (exists) "content update --uri $URI --bind keyvalue:s:$v --where \"keyname='$KEY'\""
        else "content insert --uri $URI --bind keyname:s:$KEY --bind keyvalue:s:$v"
        val out = dev.hearthos.truck.bridge.Bridge.adb(cmd, 15)
        return if (out.contains("rror") || out.contains("xception")) out.lines().firstOrNull { it.contains("rror") || it.contains("xception") }?.trim() ?: "it didn't take" else null
    }

    /**
     * Makes the stereo's setting match the switch. The words say what happened (checked by reading it back), for
     * Settings and the log. Off the main thread.
     */
    fun apply(dir: File, hide: Boolean): String {
        val (now, why) = read()
        if (why != null) return "Couldn't reach the stereo's setting ($why)."
        val was = readWas(dir)
        val p = plan(hide, now, was)
        p.write?.let { v ->
            write(v, now != null)?.let { e -> TruckLog.log("door pop-up: couldn't set $KEY=$v: $e"); return "The stereo didn't take the change ($e)." }
            val back = read().first
            TruckLog.log("door pop-up: $KEY $now → $v (read back $back)")
            if (back != v) return "The stereo's setting didn't change (it reads ${back ?: "nothing"})."
        }
        if (p.was != was) stateFile(dir).save(JSONObject().put("was", p.was ?: JSONObject.NULL))
        return when {
            hide && p.write != null -> "Off on the stereo: its door pop-up stops from the next time the stereo starts."
            hide -> "Off on the stereo (its door pop-up stops once the stereo has started again)."
            p.write != null -> "Back as it was: the stereo's door pop-up shows again from the next time the stereo starts."
            else -> "The stereo's own setting is as it was."
        }
    }
}
