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

    /** The cutout's insets Android reports (left, top, right, bottom), from `dumpsys window displays`, or null. */
    fun insets(dump: String): List<Int>? = Regex("mDisplayCutout=DisplayCutout\\{insets=Rect\\((-?\\d+), (-?\\d+) - (-?\\d+), (-?\\d+)\\)")
        .find(dump)?.groupValues?.drop(1)?.map { it.toInt() }

    /** The safety net's limit: other apps keep at least this share of the screen's width and height. */
    const val MIN_SHARE = 0.7

    /** Before applying: why this thickness can't be used on a screen `seenW` x `seenH` (null when it's fine). */
    fun tooBig(area: Area, seenW: Int, seenH: Int): String? {
        val across = if (area.edge == Edge.Left || area.edge == Edge.Right) seenW else seenH
        return if (across - area.thickness < across * MIN_SHARE) "${area.thickness} px would leave other apps less than 70 % of the screen; pick less space." else null
    }

    /**
     * After applying: whether Android's insets are exactly the strip asked for (only that edge, that deep, within 2
     * px). Null when right, else what went wrong (then it's taken off again).
     */
    fun checkInsets(area: Area, ins: List<Int>?): String? {
        if (ins == null) return "Android didn't say where it put the space."
        val want = when (area.edge) { Edge.Left -> listOf(area.thickness, 0, 0, 0); Edge.Top -> listOf(0, area.thickness, 0, 0); Edge.Right -> listOf(0, 0, area.thickness, 0); Edge.Bottom -> listOf(0, 0, 0, area.thickness) }
        return if (ins.zip(want).all { (a, b) -> kotlin.math.abs(a - b) <= 2 }) null
        else "Android put the space somewhere else (left ${ins[0]}, top ${ins[1]}, right ${ins[2]}, bottom ${ins[3]} px instead of ${area.thickness} px on the ${area.edge.name.lowercase()}), so it was taken off again."
    }

    /** Where our bar sits and how thick it is (pixels), from the picked bar and its real size on screen. */
    data class Area(val edge: Edge, val thickness: Int)

    /**
     * The area the picked bar takes: a bottom strip at the bar's height for bottom bars (floating ones, Pill, Curved,
     * Corners, Dock, Glass: from the bottom up to the top of what they cover), an edge strip at its width for the Side
     * bar. `measured` is our bar window's real size (width, height) when it's up; else the bar's design size.
     */
    fun area(style: BarStyle, sideLeft: Boolean, measured: Pair<Int, Int>? = null, bottomSpace: Int = -1, sideSpace: Int = -1): Area =
        if (style == BarStyle.Side) Area(if (sideLeft) Edge.Left else Edge.Right, sideSpace.takeIf { it >= 0 } ?: measured?.first?.takeIf { it > 0 } ?: SIDE_WIDTH)
        else Area(Edge.Bottom, bottomSpace.takeIf { it >= 0 } ?: measured?.second?.takeIf { it > 0 } ?: designHeight(style))

    /** The bar's own size on that edge (what Bottom space / Side space start from), and the sliders' top (2x). */
    fun barSize(style: BarStyle, measured: Pair<Int, Int>?): Int = area(style, false, measured).thickness

    /** The Side bar's width (140 units) in pixels at 1200 across. */
    const val SIDE_WIDTH = 140

    /** Each bottom bar's height on a 1200-wide screen (the overlay window's height: the bar and its margins). */
    fun designHeight(style: BarStyle): Int = when (style) {
        BarStyle.One -> 182      // 150 and 16 above and below (seen on the stereo: 1738–1920)
        BarStyle.Curved -> 180   // the raised Home stands above the 180 strip
        BarStyle.Side -> 0
        BarStyle.Knobs -> 240
        BarStyle.Pill -> 245     // the floating pill and the space under it
        BarStyle.Hearth -> 286   // Arcade's is 268, the floating one with its margins 286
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
            // a side needs Android's bind marker, or it's taken as a top cutout as deep as the path goes down (the
            // 11:35 try: a 601-pixel strip; bridge jobs cutout-try2/3 read each shape back on the stereo)
            Edge.Left -> "@bind_left_cutout M -$hw,${hh - 1} L ${-hw + t},${hh - 1} L ${-hw + t},${hh + 1} L -$hw,${hh + 1} Z"
            Edge.Right -> "@bind_right_cutout M ${hw - t},${hh - 1} L $hw,${hh - 1} L $hw,${hh + 1} L ${hw - t},${hh + 1} Z"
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
        // the screen as he sees it: the panel's size, turned
        val (seenW, seenH) = if (rotation % 2 == 1) h to w else w to h
        tooBig(area, seenW, seenH)?.let { return it }
        if (area.thickness == 0) return remove()
        val s = spec(naturalEdge(area.edge, rotation), area.thickness, w, h)
        val out = sh(applyCommand(s), 20)
        Thread.sleep(1500)
        val ins = insets(sh("dumpsys window displays | grep -m1 mDisplayCutout=", 15))
        TruckLog.log("bar cutout: ${area.edge} ${area.thickness}px (rotation $rotation, panel ${w}x$h): $s → insets $ins ${out.lines().drop(1).joinToString(" ").take(160)}")
        if (state() != true) return "Android didn't turn it on (${out.lines().drop(1).joinToString(" ").take(120).ifBlank { "no answer" }})."
        // the safety net: anything but the asked-for strip is taken off at once
        checkInsets(area, ins)?.let { why -> remove(); return why }
        return null
    }

    /** His tap off (or Full screen picked): the cutout goes. Null when it's off, else why not. */
    fun remove(): String? {
        if (!StereoKeys.shizuku()) return "needs Shizuku running"
        sh(REMOVE, 15)
        TruckLog.log("bar cutout: removed")
        return if (state() == false) null else "Android didn't turn it off."
    }
}
