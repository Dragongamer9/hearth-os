// Firebox (Hearth's compositor, hosts/firebox, based on labwc): Settings › Personalization › Glass › Blur goes to it,
// so the windows behind the glass are blurred as much as the glass's own blur. Written to
// ~/.config/hearth/firebox.conf ("blur=25", atomically), only when it differs; on Firebox it then reloads Firebox's
// settings (firebox --reconfigure, the same as labwc's). Under stock labwc the file is only kept ready.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: fl
    readonly property int blur: Settings.loaded ? Math.max(0, Math.min(100, Settings.glassBlur)) : -1
    onBlurChanged: if (blur >= 0) later.restart()
    Component.onCompleted: if (blur >= 0) later.restart()
    Timer { id: later; interval: 400; onTriggered: { send.running = false; send.running = true; } }
    Process {
        id: send
        command: ["sh", "-c", 'd="${XDG_CONFIG_HOME:-$HOME/.config}/hearth"; f="$d/firebox.conf"; [ "$(cat "$f" 2>/dev/null)" = "blur=$1" ] && exit 0; '
            + 'mkdir -p "$d" && printf "blur=%s\\n" "$1" > "$f.tmp" && mv -f "$f.tmp" "$f" || exit 1; '
            + 'if [ "$2" = 1 ]; then firebox --reconfigure; fi', "sh", String(fl.blur), DeskState.firebox ? "1" : "0"]
    }
}
