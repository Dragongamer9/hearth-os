// Welcome & Tips (hosts/hearth-tools), the tour, the first time Desktop Mode starts on this account. Mantel starts it, in the queue of what
// comes by itself (SettingsNav.calm): after "How do you want your desktop?", before "Pick your browser", never over an open app. (labwc's
// autostart did, six seconds in, whatever was there: it could take the keys from an app just opened.) hearth-tools remembers it was shown
// (~/.local/share/nimbus/welcome-done) and does nothing after that. Not on a live USB (the installer has its own welcome) or a second
// player's seat. Loaded by shell.qml by file name, so a problem here only loses the tour.
import QtQuick
import Quickshell
import Quickshell.Io

Scope {
    id: tour
    property bool waiting: false
    // (its window takes a moment: nothing else comes in between)
    property bool starting: false
    onWaitingChanged: SettingsNav.tourDue = waiting || starting
    onStartingChanged: SettingsNav.tourDue = waiting || starting
    // (Mantel from the Hearth Store on a Hearth OS whose autostart still starts the tour: that one does it, or it came up twice)
    Process {
        running: !Quickshell.env("HEARTH_SEAT")
        command: ["sh", "-c", "[ ! -e /etc/hearth-live ] && [ ! -e \"${XDG_DATA_HOME:-$HOME/.local/share}/nimbus/welcome-done\" ] && command -v hearth-tools >/dev/null && ! grep -qs '^[^#]*hearth-tools --app welcome --first-run' \"${NIMBUS_SHARE:-/usr/local/share/nimbus}/desktop/labwc/autostart\""]
        onExited: code => { if (code === 0) tour.waiting = true; }
    }
    Timer {
        interval: 6000
        running: tour.waiting && SettingsNav.calm
        onTriggered: { tour.starting = true; tour.waiting = false; Quickshell.execDetached(["hearth-tools", "--app", "welcome", "--first-run"]); }
    }
    Timer { interval: 20000; running: tour.starting; onTriggered: tour.starting = false }
}
