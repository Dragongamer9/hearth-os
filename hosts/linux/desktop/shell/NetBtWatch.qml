pragma Singleton

// The bar's network and Bluetooth state, read when it changes instead of every 10 and 15 seconds (1.16, the rest
// fixes: docs/LABWC-FEDORA.md). Before, every bar (one per screen, Bar.qml and Islands.qml) started nmcli every 10 s
// and two bluetoothctl runs of up to 3 s each every 15 s, all day, which kept the processor busy at rest. Now:
//  - Network: `nmcli monitor` (NetworkManager tells it about every change; it sleeps otherwise), then one
//    `nmcli -t -f TYPE,STATE,CONNECTION device`, a second after the last change. A change that comes while a reading is
//    still running is read right after it (HP Chromebook, Dec 24, 2026: it was skipped, and the crossed-out icon stayed
//    while Wi-Fi was connected), and there's one more reading a few seconds after the watcher starts, for a change from
//    before it was listening.
//  - Bluetooth: `gdbus monitor` on BlueZ (it wakes only for BlueZ's own signals), then the same bluetoothctl reading
//    as before, two seconds after the last signal; `refreshBt()` right after the bar turns Bluetooth on or off.
//  - When a watcher isn't there or ends, the reading is done every 2 minutes instead (and the watcher tried again
//    then), never faster.
// Reads only; nothing here writes a setting.
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: root
    property string netKind: ""          // "wifi", "ethernet", "mobile" (a phone network, or a phone over Bluetooth) or "" (offline)
    property string netName: ""
    property bool btPresent: false
    property bool btPowered: false
    property var btConnected: []         // names of connected devices

    property bool noNet: false           // nmcli isn't installed
    property bool noBt: false            // bluetoothctl or gdbus isn't installed
    property bool netAgain: false        // something changed while a reading was running: read once more after it
    function refreshNet() {
        if (noNet) return;
        if (nmRead.running) { netAgain = true; return; }
        netAgain = false;
        nmRead.running = true;
    }
    // What `nmcli -t` says, as [kind, name]. "connected (externally)" is connected too, after the ones NetworkManager runs.
    function netOf(text) {
        const kinds = { wifi: "wifi", ethernet: "ethernet", gsm: "mobile", cdma: "mobile", bt: "mobile" };
        let outside = null;
        for (const line of text.split("\n")) {
            const f = line.split(":");
            const k = kinds[f[0]];
            if (!k || !/^connected( |$)/.test(f[1] || "")) continue;
            // (nmcli -t puts a backslash before ":" in names)
            const got = [k, f.slice(2).join(":").replace(/\\(.)/g, "$1")];
            if (f[1] === "connected") return got;
            outside = outside || got;
        }
        return outside || ["", ""];
    }
    function refreshBt() { if (!noBt) btSoon.restart(); }

    // ---------------------------------------------------------------- network
    Process {
        id: nmRead
        // (timeout: one that hangs would keep every later change from being read)
        command: ["timeout", "15", "nmcli", "-t", "-f", "TYPE,STATE,CONNECTION", "device"]
        stdout: StdioCollector { onStreamFinished: { const n = root.netOf(text); root.netKind = n[0]; root.netName = n[1]; } }
        onRunningChanged: if (!running && root.netAgain) netSoon.restart()
    }
    Process {
        id: nmWatch
        running: true
        command: ["sh", "-c", "command -v nmcli >/dev/null || exit 3; exec nmcli monitor"]
        stdout: SplitParser { onRead: _ => netSoon.restart() }
        onStarted: netSettled.restart()
        // (3: nmcli isn't installed: nothing to watch or read, never tried again)
        onExited: (code, status) => { if (code === 3) root.noNet = true; else slow.start(); }
    }
    Timer { id: netSoon; interval: 1000; onTriggered: root.refreshNet() }
    Timer { id: netSettled; interval: 5000; onTriggered: root.refreshNet() }   // once each time the watcher starts

    // ---------------------------------------------------------------- Bluetooth
    Process {
        id: btRead
        command: ["sh", "-c", "command -v bluetoothctl >/dev/null || exit 3; bluetoothctl --timeout 3 show 2>/dev/null | grep -E '^Controller|Powered:'; echo ---; bluetoothctl --timeout 3 devices Connected 2>/dev/null"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("---");
                root.btPresent = /Controller/.test(parts[0] || "");
                root.btPowered = /Powered:\s*yes/.test(parts[0] || "");
                root.btConnected = (parts[1] || "").split("\n").map(l => l.match(/^Device\s+\S+\s+(.+)$/)).filter(Boolean).map(m => m[1].trim());
            }
        }
    }
    Process {
        id: btWatch
        running: true
        command: ["sh", "-c", "command -v gdbus >/dev/null && command -v bluetoothctl >/dev/null || exit 3; exec gdbus monitor --system --dest org.bluez"]
        stdout: SplitParser { onRead: line => { if (/PropertiesChanged|InterfacesAdded|InterfacesRemoved|org\.bluez/.test(line)) btSoon.restart(); } }
        onExited: (code, status) => { if (code === 3) root.noBt = true; else slow.start(); }
    }
    // (a change during a reading, which takes up to 6 s, waits for it instead of being skipped)
    Timer { id: btSoon; interval: 2000; onTriggered: { if (root.noBt) return; if (btRead.running) restart(); else btRead.running = true; } }

    // ---------------------------------------------------------------- the first reading, and the slow fallback
    Component.onCompleted: { nmRead.running = true; btSoon.restart(); }
    Timer {
        id: slow
        interval: 120000
        repeat: true
        onTriggered: {
            if (!root.noNet && !nmWatch.running) { root.refreshNet(); nmWatch.running = true; }
            if (!root.noBt && !btWatch.running) { if (!btRead.running) btRead.running = true; btWatch.running = true; }
            if ((root.noNet || nmWatch.running) && (root.noBt || btWatch.running)) stop();
        }
    }
}
