package dev.hearthos.tv

import android.app.Activity
import android.content.Context
import android.content.Intent
import dev.hearthos.stream.HsLink
import dev.hearthos.stream.HsPlayerActivity
import org.json.JSONObject

/**
 * Hearth Stream on the TV (docs/HEARTH-STREAM.md, "Playing on the TV and the truck"): the shared player
 * (hosts/android-shared/hearth-stream, HsPlayerActivity) with Hearth TV's own Hearth Link. Started by PC Remote Play's
 * "Play on <TV>" (Hearth Link's tv.play, kind "stream": SendToTv) or by Hearth TV's own page (Bridge.streamPc).
 */
class StreamActivity : HsPlayerActivity() {
    override val deviceWord = "TV"
    override val defaultName = "Hearth TV"
    override fun hsLink(): HsLink = object : HsLink {
        override fun available() = Link.available(applicationContext)
        override fun call(cmd: String, args: JSONObject, timeoutMs: Int) = Link.call(applicationContext, cmd, args, timeoutMs)
        override fun log(line: String) = Logs.add(line)
    }

    companion object {
        /** Starts the player for one of your PCs (its Hearth Link id and name). */
        fun open(ctx: Context, pc: String, name: String) {
            val i = Intent(ctx, StreamActivity::class.java).putExtra("pc", pc).putExtra("name", name)
            if (ctx !is Activity) i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            ctx.startActivity(i)
        }
    }
}
