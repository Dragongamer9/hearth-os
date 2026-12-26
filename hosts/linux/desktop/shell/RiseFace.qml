// The widgets the new Hearth look and the Android style are drawn with (board 1 of docs/mockups/mantel-rise and android-style):
// the weather with its next days, a clock in the look's own shape, the 3D printer, the day with what's next, what's playing,
// and your devices. BlockFace.qml shows these in place of its own faces for those kinds; every other block keeps its face in
// this look's type and colors. The readings are RiseLive.qml's, read only while the widget shows.
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Quickshell
import Quickshell.Io
import "rise.js" as R

Item {
    id: rf
    property string kind: ""
    property bool live: true
    property string shellDir: ""
    readonly property real k: Math.max(0.55, Math.min(width / 300, height / ({ weather: 300, clock: 300, printer: 200, calendar: 200, media: 396, pcs: 200 }[kind] || 200)))
    function t(px) { return Math.round(px * k); }
    // Everything the bar already reads comes from it; a screen without the bar (the gallery's preview) shows it as unknown
    readonly property var from: DeskState.riseBar ? DeskState.riseBar.liveData : null

    Loader { anchors.fill: parent; sourceComponent: rf.kind === "weather" ? weather : rf.kind === "clock" ? dial : rf.kind === "printer" ? printer : rf.kind === "calendar" ? day : rf.kind === "media" ? media : rf.kind === "pcs" ? devices : null }

    Component {
        id: weather
        Item {
            readonly property var w: rf.from ? rf.from.weather : ({})
            RiseText { id: say; x: rf.t(24); y: rf.t(22); width: parent.width - rf.t(110); text: parent.w.text || "The weather"; font.pixelSize: rf.t(17); font.weight: Font.Bold }
            RiseText { x: rf.t(23); y: rf.t(42); text: String(parent.w.temp || "–").replace(/[FC]$/, ""); face: "digits"; font.pixelSize: rf.t(64) }
            RiseIcon { anchors { right: parent.right; rightMargin: rf.t(24); top: parent.top; topMargin: rf.t(20) } tile: "on"; petals: 9; size: rf.t(62); name: rf.from ? rf.from.sky : "sun" }
            RiseText { visible: !parent.w.temp; anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: rf.t(24) } wrapMode: Text.Wrap; quiet: true; font.pixelSize: rf.t(15); text: "Pick a place in Hearth Weather and it shows here" }
            Column {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: rf.t(24); rightMargin: rf.t(24); bottomMargin: rf.t(20) }
                spacing: rf.t(8)
                Repeater {
                    model: rf.height > rf.t(230) ? (parent.parent.w.days || []).slice(1, 4) : []
                    delegate: RowLayout {
                        required property var modelData
                        width: parent.width
                        RiseText { text: modelData.day || ""; font.pixelSize: rf.t(17); Layout.preferredWidth: rf.t(48) }
                        Item { Layout.fillWidth: true }
                        RiseIcon { size: rf.t(21); name: /rain|shower|drizzle/i.test(modelData.text || "") ? "rain" : /snow/i.test(modelData.text || "") ? "snow" : /cloud|fog/i.test(modelData.text || "") ? "cloud" : "sun" }
                        Item { Layout.fillWidth: true }
                        RiseText { text: modelData.hi || ""; font.pixelSize: rf.t(17); font.weight: Font.Bold }
                        RiseText { text: modelData.lo || ""; quiet: true; font.pixelSize: rf.t(17); Layout.preferredWidth: rf.t(44); horizontalAlignment: Text.AlignRight }
                    }
                }
            }
        }
    }
    // A clock with hands: in the arch, or the scalloped round
    Component {
        id: dial
        Item {
            id: dl
            readonly property real s: Math.min(width, height)
            SystemClock { id: now; precision: SystemClock.Minutes }
            Accessible.name: Qt.formatTime(now.date, "h:mm")
            Item {
                anchors.centerIn: parent
                width: dl.s; height: dl.s
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: Rise.android ? -1 : dl.s * 0.023; strokeColor: Rise.mix(Rise.pc, Rise.tx, 0.86); fillColor: Rise.a(Rise.s, DeskState.firebox ? 0.74 : 0.92)
                        PathSvg { path: { if (Rise.android) return R.scallop(dl.s, dl.s, 12, 0.035); const m = dl.s * 0.0115, w = dl.s - 2 * m, r = w / 2, b = dl.s * 0.11;
                            return "M" + m + " " + (m + r) + " A" + r + " " + r + " 0 0 1 " + (m + w) + " " + (m + r) + " L" + (m + w) + " " + (m + w - b) + " A" + b + " " + b + " 0 0 1 " + (m + w - b) + " " + (m + w) + " L" + (m + b) + " " + (m + w) + " A" + b + " " + b + " 0 0 1 " + m + " " + (m + w - b) + " Z"; } }
                    }
                }
                Repeater {
                    model: 12
                    delegate: Item {
                        required property int index
                        anchors.centerIn: parent; width: 1; height: dl.s * 0.78; rotation: index * 30
                        Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: dl.s * (parent.index % 3 ? 0.013 : 0.023); height: dl.s * (parent.index % 3 ? 0.037 : 0.067); radius: width / 2; color: parent.index % 3 ? Rise.dim : Rise.tx }
                    }
                }
                component Hand: Item { property real len: 0; property real thick: 0; property color tint: Rise.tx; anchors.centerIn: parent; width: thick; height: len * 2
                    Rectangle { width: parent.thick; height: parent.len; radius: width / 2; color: parent.tint } }
                Hand { len: dl.s * 0.21; thick: dl.s * 0.047; tint: Rise.android ? Rise.p : Rise.tx; rotation: (now.date.getHours() % 12) * 30 + now.date.getMinutes() / 2 }
                Hand { len: dl.s * 0.3; thick: dl.s * 0.034; tint: Rise.android ? Rise.tx : Rise.p; rotation: now.date.getMinutes() * 6 }
                Rectangle { anchors.centerIn: parent; width: dl.s * 0.067; height: width; radius: width / 2; color: Rise.t }
            }
        }
    }
    Component {
        id: printer
        Item {
            readonly property var p: rf.from ? rf.from.printing : null
            RiseText { x: rf.t(24); y: rf.t(30); width: parent.width - rf.t(100); text: rf.from && rf.from.printerName !== "" ? rf.from.printerName : "3D printer"; font.pixelSize: rf.t(17); font.weight: Font.Bold }
            RiseIcon { anchors { right: parent.right; rightMargin: rf.t(24); top: parent.top; topMargin: rf.t(18) } tile: "t"; size: rf.t(50); name: "printer" }
            RiseText { visible: !parent.p; anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: rf.t(24) } wrapMode: Text.Wrap; quiet: true; font.pixelSize: rf.t(15); text: rf.from && rf.from.printerName !== "" ? "Nothing printing" : "Add your printer in Settings and what it's printing shows here" }
            Column {
                visible: !!parent.p
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: rf.t(24); rightMargin: rf.t(24); bottomMargin: rf.t(16) }
                spacing: rf.t(8)
                Item { width: parent.width; height: rf.t(48)
                    RiseText { anchors.bottom: parent.bottom; text: rf.from && rf.from.printing ? rf.from.printing.pct + "%" : ""; face: "digits"; font.pixelSize: rf.t(46) }
                    RiseText { anchors { right: parent.right; bottom: parent.bottom; bottomMargin: rf.t(6) } quiet: true; font.pixelSize: rf.t(16); text: rf.from && rf.from.printing && rf.from.printing.left > 0 ? R.soon(rf.from.printing.left).replace("minutes", "min") + " left" : "" } }
                RiseProgress { width: parent.width; implicitHeight: rf.t(12); height: implicitHeight; second: Rise.android; value: rf.from && rf.from.printing ? rf.from.printing.pct / 100 : 0 }
                RiseText { width: parent.width; quiet: true; font.pixelSize: rf.t(15); text: rf.from && rf.from.printing ? rf.from.printing.file : "" }
            }
        }
    }
    Component {
        id: day
        Item {
            id: dy
            SystemClock { id: today; precision: SystemClock.Minutes }
            readonly property var next: { void today.date; return rf.from ? rf.from.plans(0)[0] || null : null; }
            readonly property string word: Qt.formatDate(today.date, "dddd")
            readonly property int ofYear: Math.round((new Date(today.date.getFullYear(), today.date.getMonth(), today.date.getDate()) - new Date(today.date.getFullYear(), 0, 1)) / 86400000) + 1
            readonly property int inYear: new Date(today.date.getFullYear(), 1, 29).getMonth() === 1 ? 366 : 365
            RiseText { x: rf.t(28); y: rf.t(22); text: Qt.formatDate(today.date, Theme.usDates ? "MMMM d" : "d MMMM"); quiet: true; font.pixelSize: rf.t(16) }
            RiseText { anchors { right: parent.right; rightMargin: rf.t(28) } y: rf.t(22); text: dy.ofYear + " of " + dy.inYear; quiet: true; font.pixelSize: rf.t(16) }
            RiseDay { anchors { left: parent.left; right: parent.right; leftMargin: rf.t(26); rightMargin: rf.t(20); verticalCenter: parent.verticalCenter } word: dy.word; size: rf.t(64) }
            RowLayout {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: rf.t(28); rightMargin: rf.t(20); bottomMargin: rf.t(20) }
                spacing: rf.t(10)
                Rectangle { implicitWidth: rf.t(10); implicitHeight: implicitWidth; radius: width / 2; color: Rise.t }
                RiseText { Layout.fillWidth: true; font.pixelSize: rf.t(16); text: dy.next ? (dy.next.start ? rf.from.when(dy.next) + ", " : "") + (dy.next.title || "a plan") : "Nothing planned today" }
            }
        }
    }
    Component {
        id: media
        Item {
            readonly property var p: rf.from ? rf.from.player : null
            RiseArt { anchors.horizontalCenter: parent.horizontalCenter; y: rf.t(18); size: Math.min(rf.t(200), parent.height - rf.t(190)); player: parent.p }
            Column {
                anchors { left: parent.left; right: parent.right; bottom: line.top; leftMargin: rf.t(18); rightMargin: rf.t(18); bottomMargin: rf.t(4) }
                RiseText { width: parent.width; horizontalAlignment: Text.AlignHCenter; font.pixelSize: rf.t(22); font.weight: Font.Bold; text: rf.from && rf.from.song !== "" ? rf.from.song : "Nothing playing" }
                RiseText { width: parent.width; horizontalAlignment: Text.AlignHCenter; quiet: true; font.pixelSize: rf.t(16); text: rf.from && rf.from.song !== "" ? rf.from.who : "Play something and it shows here" }
            }
            Item { id: line; anchors { left: parent.left; right: parent.right; bottom: keys.top; leftMargin: rf.t(60); rightMargin: rf.t(60); bottomMargin: rf.t(4) } height: 20
                property real pos: 0
                Timer { interval: 1000; repeat: true; triggeredOnStart: true; running: rf.live && !!parent.parent.p && parent.parent.p.isPlaying; onTriggered: line.pos = parent.parent.p.positionSupported ? parent.parent.p.position : 0 }
                RiseProgress { visible: !!parent.parent.p && parent.parent.p.lengthSupported && parent.parent.p.length > 0; song: true; width: parent.width; value: parent.parent.p && parent.parent.p.length > 0 ? line.pos / parent.parent.p.length : 0 } }
            RowLayout {
                id: keys
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: rf.t(20) }
                spacing: rf.t(10)
                RiseButton { Layout.fillWidth: true; size: rf.t(56); kind: "on"; icon: parent.parent.p && parent.parent.p.isPlaying ? "pause" : "play"; tip: "Play or pause"; why: parent.parent.p && parent.parent.p.canTogglePlaying ? "" : "nothing is playing"; onClicked: parent.parent.p.togglePlaying() }
                RiseButton { size: rf.t(56); icon: "forward"; tip: "The next song"; why: parent.parent.p && parent.parent.p.canGoNext ? "" : "nothing after this"; onClicked: parent.parent.p.next() }
            }
        }
    }
    Component {
        id: devices
        Item {
            id: dv
            property var st: null
            property bool down: false
            Process { id: link; command: ["python3", rf.shellDir + "/hearth-link-settings", "status"]
                stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); dv.st = r.error ? null : r; dv.down = !!r.error; } catch (e) { dv.st = null; dv.down = true; } } } }
            Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: rf.live; onTriggered: if (!link.running) link.running = true }
            readonly property var rows: !st ? [] : (st.peers || []).filter(p => p.paired !== false).map(p => ({ name: p.name || p.host || "PC", kind: p.kind || "", on: !!p.online, line: p.online ? "On" : p.lastSeen ? "Asleep or off" : "Not reached yet" })).sort((a, b) => b.on - a.on)
            RiseText { id: head; x: rf.t(24); y: rf.t(20); text: "Your devices"; face: "wide"; font.pixelSize: rf.t(19) }
            RiseText { visible: dv.rows.length === 0; anchors { left: parent.left; right: parent.right; top: head.bottom; margins: rf.t(24); topMargin: rf.t(10) } wrapMode: Text.Wrap; quiet: true; font.pixelSize: rf.t(15); text: dv.down ? "Hearth Link isn't running, so your devices can't be checked" : dv.st ? "No other device yet: add one in Settings, Your devices" : "Looking for them" }
            Column {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; top: head.bottom; leftMargin: rf.t(22); rightMargin: rf.t(24); topMargin: rf.t(14) }
                spacing: rf.t(12)
                Repeater {
                    model: dv.rows.slice(0, Math.max(1, Math.floor((rf.height - rf.t(56)) / rf.t(56))))
                    delegate: RowLayout {
                        required property var modelData
                        width: parent.width; spacing: rf.t(14)
                        RiseIcon { tile: modelData.on ? "on" : "q"; shape: "round"; size: rf.t(44); name: modelData.kind === "handheld" ? "pad" : modelData.kind === "phone" ? "phone" : modelData.kind === "tv" ? "tv" : "display" }
                        RiseText { Layout.fillWidth: true; text: modelData.name; font.pixelSize: rf.t(17); font.weight: Font.Bold }
                        RiseText { text: modelData.line; quiet: true; font.pixelSize: rf.t(15) }
                    }
                }
            }
        }
    }
}
