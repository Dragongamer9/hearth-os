// Hearth Settings › Bluetooth (BlueZ, through bluetoothctl): turn on/off, your devices, pair new ones.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "settings-rules.js" as R

SetPage {
    id: page
    title: "Bluetooth"
    property bool on: false
    property var paired: []        // [{mac, name, connected}]
    property var found: []
    property bool scanning: false
    property string busy: ""
    property string message: ""

    function parseDevices(text) {
        return text.split("\n").map(l => l.match(/^Device ([0-9A-F:]{17}) (.*)$/i)).filter(Boolean).map(m => ({ mac: m[1], name: m[2] }));
    }
    function refresh() { show.running = true; pairedProc.running = true; }
    Component.onCompleted: refresh()
    Timer { interval: 8000; running: page.visible; repeat: true; onTriggered: page.refresh() }

    Process {
        id: show
        command: ["bluetoothctl", "--timeout", "5", "show"]
        stdout: StdioCollector { onStreamFinished: page.on = /Powered: yes/.test(text) }
    }
    Process {
        id: pairedProc
        command: ["sh", "-c", "bluetoothctl --timeout 5 devices Paired; echo ---; bluetoothctl --timeout 5 devices Connected"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("---"), p = parts[0], c = parts[1];
                const conn = page.parseDevices(c || "").map(d => d.mac);
                page.replaceList("paired", page.parseDevices(p || "").map(d => ({ mac: d.mac, name: d.name, connected: conn.includes(d.mac) })));
            }
        }
    }
    // What bluetoothctl said while looking is kept (#@scan), so a search that never ran says so instead of quietly
    // listing the devices it already knew (bug hunt #121; R.btScan).
    Process {
        id: scanProc
        command: ["sh", "-c", R.BT_SCAN]
        stdout: StdioCollector {
            onStreamFinished: {
                const r = R.btScan(text);
                const known = page.paired.map(d => d.mac);
                page.replaceList("found", page.parseDevices(r.list).filter(d => !known.includes(d.mac) && !/^([0-9A-F]{2}-){5}/i.test(d.name)));
                if (r.failed) page.message = "Couldn't look for new devices: " + r.failed + ". Press Look for devices to try again, or turn Bluetooth off and on.";
                page.scanning = false;
            }
        }
    }
    Process {
        id: action
        property string okText
        stdout: StdioCollector { id: actOut }
        onExited: code => { page.busy = ""; page.message = code === 0 ? action.okText : (actOut.text.trim().split("\n").pop() || "That didn't work"); page.refresh(); }
    }
    // Pairing needs a pairing agent (the owner's report, Dec 9, 2026: an Xbox controller that had lost its bond
    // couldn't be paired here; bluetoothd said "No agent available for request type 2"): bluetoothctl registers one
    // only when asked to (--agent), so Pair asks for one. NoInputNoOutput: the device pairs with no code to type.
    // Every bluetoothctl call has a --timeout: without one, "pair" waits for ever when the device never answers
    // (or asks for a code nobody can type here), and the row stays on "Pairing…" until Settings is closed. And
    // with the Bluetooth service stopped or missing, every call (even "show") waits for ever for it to appear.
    function run(cmd, okText) { action.okText = okText; action.command = ["sh", "-c", cmd]; action.running = true; }

    SetSwitch {
        icon: "bt"; title: "Bluetooth"; sub: page.on ? (page.paired.some(d => d.connected) ? page.paired.filter(d => d.connected).map(d => d.name).join(", ") + " connected" : "On") : "Off"
        checked: page.on
        onToggled: v => { page.on = v; page.run("bluetoothctl --timeout 10 power " + (v ? "on" : "off"), v ? "Bluetooth on" : "Bluetooth off"); }
    }
    Text { visible: page.message !== ""; text: page.message; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; Layout.leftMargin: 4 }

    SetHeader { text: "Your devices"; visible: page.on }
    Repeater {
        model: page.on ? page.paired : []
        delegate: SetRow {
            required property var modelData
            icon: "pad"
            title: modelData.name
            sub: page.busy === modelData.mac ? "Working…" : modelData.connected ? "Connected · select to disconnect" : "Not connected · select to connect"
            value: modelData.connected ? "Connected" : ""
            onActivated: { page.busy = modelData.mac; page.run("bluetoothctl --timeout 20 " + (modelData.connected ? "disconnect " : "connect ") + modelData.mac, modelData.name + (modelData.connected ? " disconnected" : " connected")); }
        }
    }
    // 1.14: each device's battery, Trust and Block, and sending files (SetBtDevices.qml).
    SetRow {
        visible: page.on && page.paired.length > 0
        icon: "gear"; chevron: true; title: "Trust, block, batteries and sending files"
        sub: "Each paired device's settings"
        onActivated: SettingsNav.openPage("bluetooth-devices")
    }
    Text { visible: page.on && !page.paired.length; text: "No devices yet. Put a controller or headphones in pairing mode, then look for devices."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap; Layout.fillWidth: true }

    SetHeader { text: page.scanning ? "New devices · looking…" : "New devices"; visible: page.on }
    SetRow {
        visible: page.on
        icon: "bt"; title: page.scanning ? "Looking for devices…" : "Look for devices"; sub: "Put the device in pairing mode first"; chevron: false
        onActivated: if (!page.scanning) { page.scanning = true; page.found = []; page.message = ""; scanProc.running = true; }
    }
    Repeater {
        model: page.on ? page.found : []
        delegate: SetRow {
            required property var modelData
            icon: "dot"; title: modelData.name; sub: page.busy === modelData.mac ? "Pairing…" : "Select to pair"
            onActivated: { page.busy = modelData.mac; page.run(`bluetoothctl --agent=NoInputNoOutput --timeout 40 pair ${modelData.mac} && bluetoothctl --timeout 10 trust ${modelData.mac} && bluetoothctl --timeout 20 connect ${modelData.mac}`, modelData.name + " is paired"); }
        }
    }
    SetHeader { text: "Manage"; visible: page.on && page.paired.length > 0 }
    Repeater {
        model: page.on ? page.paired : []
        delegate: SetRow {
            required property var modelData
            icon: "close"; danger: true; title: "Forget " + modelData.name; chevron: false
            onActivated: page.run("bluetoothctl --timeout 10 remove " + modelData.mac, modelData.name + " forgotten")
        }
    }
}
