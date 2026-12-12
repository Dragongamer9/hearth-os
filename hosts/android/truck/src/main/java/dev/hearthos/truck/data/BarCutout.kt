package dev.hearthos.truck.data

/**
 * "Apps stop above our bar" (the owner, Dec 12): a display cutout where our bar is, so other apps lay themselves out
 * beside it (full-screen apps still use the whole screen). Made with Android's own `cmd overlay fabricate` through
 * Shizuku's root shell, so it's removable (`cmd overlay disable`), never part of the system files.
 *
 * The cutout is drawn in the panel's natural coordinates: this stereo's panel is natively landscape (1920x1200) and
 * turned to portrait, so the first try (Dec 12, 10:06), drawn at the natural "bottom", landed on a side. The edge he
 * sees is turned into the panel's edge by the display's rotation.
 */
object BarCutout {
    const val NAME = "HearthBarCutout"
    const val ID = "com.android.shell:$NAME"
    const val RES = "android:string/config_mainBuiltInDisplayCutout"

    /** Edges, clockwise from the top (the order the rotation math needs). */
    enum class Edge { Top, Right, Bottom, Left }

    /**
     * The panel's own edge for the edge he sees, at Android's display rotation (0–3, Surface.ROTATION_*). The
     * rotation is how far the device was turned counter-clockwise from its natural way up: at ROTATION_90 the panel's
     * left edge is at the bottom.
     */
    fun naturalEdge(seen: Edge, rotation: Int): Edge = Edge.entries[(seen.ordinal + Math.floorMod(rotation, 4)) % 4]

    /** Where our bar sits and how thick it is (pixels), from the picked bar and its real size on screen. */
    data class Area(val edge: Edge, val thickness: Int)

    /**
     * The area the picked bar takes: a bottom strip at the bar's height for bottom bars (floating ones, Pill, Curved,
     * Corners, Dock, Glass: from the bottom up to the top of what they cover), an edge strip at its width for the Side
     * bar. `measured` is our bar window's real size (width, height) when it's up; else the bar's design size.
     */
    fun area(style: BarStyle, sideLeft: Boolean, measured: Pair<Int, Int>? = null): Area =
        if (style == BarStyle.Side) Area(if (sideLeft) Edge.Left else Edge.Right, measured?.first?.takeIf { it > 0 } ?: SIDE_WIDTH)
        else Area(Edge.Bottom, measured?.second?.takeIf { it > 0 } ?: designHeight(style))

    /** The Side bar's width (140 units) in pixels at 1200 across. */
    const val SIDE_WIDTH = 140

    /** Each bottom bar's height on a 1200-wide screen (the overlay window's height: the bar and its margins). */
    fun designHeight(style: BarStyle): Int = when (style) {
        BarStyle.One -> 182      // 150 and 16 above and below (seen on the stereo: 1738–1920)
        BarStyle.Curved -> 180   // the raised Home stands above the 180 strip
        BarStyle.Side -> 0
        BarStyle.Knobs -> 240
        BarStyle.Pill -> 245     // the floating pill and the space under it
        BarStyle.Slim -> 300     // big when touched (96 while driving)
        else -> style.height.takeIf { it > 0 } ?: 182
    }

    /**
     * The cutout path in the panel's natural coordinates (origin top-centre, pixels): a 2-pixel-long sliver at the
     * middle of the edge, `thickness` deep, which makes Android keep apps `thickness` away from that whole edge.
     * `w` x `h` is the panel's natural size.
     */
    fun spec(natural: Edge, thickness: Int, w: Int, h: Int): String {
        val t = thickness.coerceIn(1, minOf(w, h) / 2)
        val hw = w / 2; val hh = h / 2
        return when (natural) {
            Edge.Top -> "M -1,0 L 1,0 L 1,$t L -1,$t Z"
            Edge.Bottom -> "@bottom M -1,0 L 1,0 L 1,-$t L -1,-$t Z"
            Edge.Left -> "M -$hw,${hh - 1} L ${-hw + t},${hh - 1} L ${-hw + t},${hh + 1} L -$hw,${hh + 1} Z"
            Edge.Right -> "M ${hw - t},${hh - 1} L $hw,${hh - 1} L $hw,${hh + 1} L ${hw - t},${hh + 1} Z"
        }
    }

    /** The shell line that makes (or remakes) and turns on the cutout. */
    fun applyCommand(spec: String): String =
        "cmd overlay fabricate --target android --name $NAME $RES 0x03 '$spec' && cmd overlay enable --user 0 $ID"

    const val REMOVE = "cmd overlay disable --user 0 $ID"

    /** Whether the cutout is on now, from `cmd overlay list android` ("[x] com.android.shell:HearthBarCutout"). */
    fun isOn(list: String): Boolean = list.lines().any { it.trim() == "[x] $ID" }

    // ---- on the stereo (Shizuku's root shell; only on his tap in Settings) ----

    private fun sh(cmd: String, t: Long = 20) = dev.hearthos.truck.bridge.Bridge.adb(cmd, t)

    /** Live: on or off, or null when it can't tell (no Shizuku). Off the main thread. */
    fun state(): Boolean? = if (!StereoKeys.shizuku()) null else isOn(sh("cmd overlay list android", 15))

    /**
     * His tap: the cutout where the bar is. `rotation` and the panel's natural size are read live by the caller. Null
     * when it's on, else why not. Takes effect straight away on this stereo (seen Dec 12); a restart makes sure.
     */
    fun apply(area: Area, rotation: Int, w: Int, h: Int): String? {
        if (!StereoKeys.shizuku()) return "needs Shizuku running"
        val s = spec(naturalEdge(area.edge, rotation), area.thickness, w, h)
        val out = sh(applyCommand(s), 20)
        TruckLog.log("bar cutout: ${area.edge} ${area.thickness}px (rotation $rotation, panel ${w}x$h): $s → ${out.lines().drop(1).joinToString(" ").take(200)}")
        return if (state() == true) null else "Android didn't turn it on (${out.lines().drop(1).joinToString(" ").take(120).ifBlank { "no answer" }})."
    }

    /** His tap off (or Full screen picked): the cutout goes. Null when it's off, else why not. */
    fun remove(): String? {
        if (!StereoKeys.shizuku()) return "needs Shizuku running"
        sh(REMOVE, 15)
        TruckLog.log("bar cutout: removed")
        return if (state() == false) null else "Android didn't turn it off."
    }
}
