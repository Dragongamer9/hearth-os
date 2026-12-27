// Firebox (Hearth's compositor, hosts/firebox, based on labwc; the compositor Mantel runs on since Dec 12, 2026):
// Settings › Personalization › Glass › Blur and Settings › Hearth › Firebox › Blur quality go to it (Hearth's app
// windows' automatic glass follows the same Blur), so the windows
// behind the glass are blurred as much as the glass's own blur. Written to ~/.config/hearth/firebox.conf
// ("blur=25" and "quality=auto|full|light", atomically), only when it differs; on Firebox it then reloads Firebox's
// settings (SIGHUP to Firebox's own process, HEARTH_DESKTOP_PID: the same as labwc's --reconfigure, which needs the
// program on PATH and the Session part's copy isn't). While the glass is solid (Solid glass on battery while on battery,
// Reduce see-through, Panel transparency Solid: Theme.glassOff) or Glass is off it says blur=0, so Firebox blurs nothing at all, for
// any app (red flag 19). Your Blur setting itself is never changed. Under stock labwc the file is only kept ready.
// own_frames=org.quickshell: Mantel's app windows bring their own frame (WindowChrome.qml: Minimize, Maximize and Close
// in their top row, moved by it, resized from the edges), so Firebox draws no title bar or border for them; a Mantel
// older than this never writes it and keeps Firebox's title bars.
// animations=off|fast|normal|slow and reduce_motion=0|1: Firebox's window animations (hosts/firebox/src/motion.c).
// ring=#rrggbb: the look's highlight, for the ring Firebox draws for dwell click (Settings › Accessibility).
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: fl
    readonly property int blur: !Settings.loaded ? -1 : (Theme.glassOff || Settings.reduceSeeThrough || !(Theme.glassOn || (Rise.on && Settings.glassMaterial !== "off"))) ? 0 : Math.max(0, Math.min(100, Settings.glassBlur))
    readonly property string quality: ["auto", "full", "light"].indexOf(Settings.fireboxQuality) >= 0 ? Settings.fireboxQuality : "auto"
    readonly property string ring: "#" + [Theme.flame.r, Theme.flame.g, Theme.flame.b].map(v => ("0" + Math.round(v * 255).toString(16)).slice(-2)).join("")
    readonly property string animations: ["off", "fast", "slow"].indexOf(Settings.windowAnimations) >= 0 ? Settings.windowAnimations : "normal"
    readonly property bool still: Settings.reduceMotion
    onAnimationsChanged: if (blur >= 0) later.restart()
    // A whole theme's round windows: Hearth's apps cut round by Firebox (window_radius), as much as the theme's own frames
    readonly property int corner: !Theme.whole || Settings.appSet === "" ? 0 : Rise.on ? Math.round(Rise.r(30)) : Math.round(Theme.lookDef.windowCorner || 0)
    onCornerChanged: if (blur >= 0) later.restart()
    // The Mac theme: a minimized window pours into the dock
    readonly property bool pour: Settings.minimizeWith === "" ? Settings.theme === "macos" : Settings.minimizeWith === "pour"
    onPourChanged: if (blur >= 0) later.restart()
    onStillChanged: if (blur >= 0) later.restart()
    onBlurChanged: if (blur >= 0) later.restart()
    onQualityChanged: if (blur >= 0) later.restart()
    onRingChanged: if (blur >= 0) later.restart()
    Component.onCompleted: if (blur >= 0) later.restart()
    // GNOME's "Tile windows" extension (GnomeTools.qml): Firebox arranges the windows while this file is there
    // (hosts/firebox/src/tiling.c); it's in RAM, so it's put there again at each sign-in while it's on.
    readonly property bool tile: Settings.theme === "gnome" && (Settings.themeExtras || {}).tile === true && (Settings.themeExtras || {}).off !== true
    readonly property bool tileKnown: Settings.loaded && DeskState.firebox
    onTileChanged: if (tileKnown) tileFile.restart()
    onTileKnownChanged: if (tileKnown && tile) tileFile.restart()
    Timer { id: tileFile; interval: 200; onTriggered: Quickshell.execDetached(["sh", "-c", (fl.tile ? ": >" : "rm -f") + " \"${XDG_RUNTIME_DIR:?}/hearth-tile\"; [ -n \"$HEARTH_DESKTOP_PID\" ] && kill -HUP \"$HEARTH_DESKTOP_PID\""]) }
    Timer { id: later; interval: 400; onTriggered: { send.running = false; send.running = true; } }
    Process {
        id: send
        command: ["sh", "-c", 'd="${XDG_CONFIG_HOME:-$HOME/.config}/hearth"; f="$d/firebox.conf"; want=$(printf "blur=%s\\nquality=%s\\nown_frames=org.quickshell\\nring=%s\\nanimations=%s\\nreduce_motion=%s" "$1" "$2" "$4" "$5" "$6"); [ "$7" = 1 ] && want="$want$(printf "\\nminimize=pour")"; [ "${8:-0}" -gt 0 ] && want="$want$(printf "\\nwindow_radius=%s" "$8")"; '
            + '[ "$(cat "$f" 2>/dev/null)" = "$want" ] && exit 0; '
            + 'mkdir -p "$d" && printf "%s\\n" "$want" > "$f.tmp" && mv -f "$f.tmp" "$f" || exit 1; '
            + 'if [ "$3" = 1 ] && [ -n "$HEARTH_DESKTOP_PID" ]; then kill -HUP "$HEARTH_DESKTOP_PID"; fi',
            "sh", String(fl.blur), fl.quality, DeskState.firebox ? "1" : "0", fl.ring, fl.animations, fl.still ? "1" : "0", fl.pour ? "1" : "0", String(fl.corner)]
    }
}
