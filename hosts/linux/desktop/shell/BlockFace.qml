// What a block shows (the one block system; desk-02's blocks and the rest of the catalog in blocks.js). One face for
// every place a block goes: the desktop, Today, the gallery's live previews, the room cards and the editor, so a block
// looks the same everywhere. It reads its size and redraws for it (a weather block: 38° → the next hours → five days).
// Everything is read live and only while the face is shown (red flags 18, 19); what can't be read says so.
// A kind with no face of its own yet draws the 1.14 widget it grew from (Widget<Type>.qml); a "kept" block (one the
// move found but this Mantel can't draw) says what it is, and nothing of it is lost.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.UPower
import "blocks.js" as B

Item {
    id: face
    property var block: null                 // { id, kind, w, h, cfg, items }
    property bool preview: false             // in the gallery or a room card: drawn, nothing started
    property bool live: visible && !preview
    readonly property string kind: block ? block.kind : ""
    readonly property var cfg: block && block.cfg ? block.cfg : ({})
    readonly property var meta: B.info(kind)
    // how big it's drawn: everything inside follows (k: 1 at a medium block on a 1080p screen)
    // an app's page of blocks (Files' Home) sets fixedK from its grid's cell, so a block reads like the board in a
    // normal-sized window instead of growing with the window (desk-10)
    property real fixedK: 0
    readonly property real k: fixedK > 0 ? fixedK : Math.max(Theme.whole ? 0.78 : 0.55, Math.min(1.6, Math.min(width / 300, height / (width > height * 3 ? 100 : 200))))
    readonly property bool wide: width > height * 1.7
    readonly property bool tall: height > width * 1.2
    readonly property bool big: width >= 360 && height >= 260
    readonly property string shellDir: decodeURIComponent(Qt.resolvedUrl(".").toString().replace(/^file:\/\//, "")).replace(/\/$/, "")
    clip: true

    // the new Hearth look and the Android style draw their own (RiseFace.qml)
    readonly property bool risen: Rise.on && ["weather", "clock", "printer", "calendar", "media", "pcs"].indexOf(kind) >= 0 && fixedK === 0 && width < height * 1.9
    Component { id: riseFace; RiseFace { kind: face.kind; live: face.live; shellDir: face.shellDir } }
    function t(px) { return Math.round(px * k); }
    component Line: Text { color: Theme.text; font.family: Theme.font; elide: Text.ElideRight; textFormat: Text.PlainText }
    component Muted: Line { color: Theme.muted }

    // ---- shared readings (each only while a face that needs it is shown)
    property var weather: ({})
    Process {
        id: weatherRead
        command: ["hearth-time", "--weather-summary"]
        stdout: StdioCollector { onStreamFinished: { try { face.weather = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { face.weather = {}; } } }
    }
    Timer { interval: 600000; repeat: true; triggeredOnStart: true; running: face.live && (face.kind === "clock" || face.kind === "weather" || face.kind === "stack"); onTriggered: weatherRead.running = true }
    readonly property date now: clockTick.now
    QtObject { id: clockTick; property date now: new Date() }
    Timer { interval: 1000 * (60 - new Date().getSeconds()); repeat: true; running: face.live && face.kind === "clock"; onTriggered: { clockTick.now = new Date(); interval = 60000; } }

    Loader {
        id: body
        anchors { fill: parent; margins: face.kind === "own" || face.risen ? 0 : face.t(18) }
        sourceComponent: face.risen ? riseFace : face.kind === "clock" ? clockFace : face.kind === "printer" ? printerFace : face.kind === "battery" && Theme.whole ? batteriesFace
            : face.kind === "calendar" && Theme.whole && face.width < face.height * 1.25 ? dayFace : face.kind === "weather" ? weatherFace : face.kind === "calendar" ? calendarFace
            : face.kind === "media" ? mediaFace : face.kind === "downloads" || face.kind === "folder" ? filesFace : face.kind === "pcs" ? pcsFace
            : face.kind === "thispc" ? thisPcFace : face.kind === "fixlist" ? fixFace : face.kind === "continue" || face.kind === "friends" || face.kind === "remote" ? playFace : face.kind === "jump" ? jumpFace
            : face.kind === "stack" ? stackFace : face.kind === "timer" ? timerFace : face.kind === "own" ? ownFace : face.kind === "kept" ? keptFace
            : face.meta && face.meta.app === "hearth-files" ? filesOwnFace : face.meta && face.meta.widget ? widgetFace : keptFace
    }

    // ---- Clock and weather (desk-02): the time big, the date; the sky and °F; the next five hours when there's room
    Component {
        id: clockFace
        Item {
            Line { id: tm; text: Qt.formatTime(face.now, Settings.clock24 ? "HH:mm" : "h:mm"); font.pixelSize: face.t(64); font.weight: Font.Bold }
            Muted { anchors.top: tm.bottom; anchors.topMargin: -face.t(4); text: Qt.formatDate(face.now, "dddd, MMMM d"); font.pixelSize: face.t(16); color: Theme.text; opacity: 0.85 }
            Column {
                anchors { right: parent.right; top: parent.top }
                visible: !!face.weather.temp
                spacing: 2
                Icon { anchors.right: parent.right; name: face.weather.day === false ? "moon" : "cloud"; size: face.t(34); color: Theme.text }
                Line { anchors.right: parent.right; text: (face.weather.temp || "") + (face.weather.unit && String(face.weather.temp || "").indexOf("°") >= 0 ? face.weather.unit.replace("°", "") : ""); font.pixelSize: face.t(16); font.weight: Font.DemiBold }
                Muted { anchors.right: parent.right; text: face.weather.text || ""; font.pixelSize: face.t(13) }
            }
            Row {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                visible: face.height > 200 && (face.weather.hours || []).length > 0
                Repeater {
                    model: (face.weather.hours || []).slice(0, 5)
                    delegate: Column {
                        required property var modelData
                        width: parent.width / 5
                        Muted { text: modelData.time || ""; font.pixelSize: face.t(12) }
                        Line { text: modelData.temp || ""; font.pixelSize: face.t(13); font.weight: Font.DemiBold }
                    }
                }
            }
        }
    }
    // ---- Weather: 38° small → the next hours (medium) → five days (tall, large)
    Component {
        id: weatherFace
        ColumnLayout {
            spacing: face.t(4)
            Muted { text: face.weather.place || (face.weather.temp ? "" : "Pick a place in Hearth Weather"); font.pixelSize: face.t(13); Layout.fillWidth: true }
            RowLayout {
                Line { text: face.weather.temp || "—"; font.pixelSize: face.t(52); font.weight: Font.Bold }
                Item { Layout.fillWidth: true }
                Icon { name: face.weather.day === false ? "moon" : "cloud"; size: face.t(36); color: Theme.text }
            }
            Muted { text: face.weather.text || ""; color: Theme.text; font.pixelSize: face.t(14); Layout.fillWidth: true }
            Repeater {
                model: face.tall || face.big ? (face.weather.days || []).slice(0, 5) : []
                delegate: RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    Line { text: modelData.day || ""; font.pixelSize: face.t(13); Layout.preferredWidth: face.t(50) }
                    Item { Layout.fillWidth: true }
                    Line { text: (modelData.hi || "") + " / " + (modelData.lo || ""); font.pixelSize: face.t(13) }
                }
            }
            Item { Layout.fillHeight: true }
        }
    }
    // ---- Up next (desk-02): the next event big, when and how soon, the one after it
    Component {
        id: calendarFace
        Item {
            id: cal
            property var events: []
            Process {
                id: ev
                command: ["python3", face.shellDir + "/hearth-widgets", "events"]
                stdout: StdioCollector { onStreamFinished: { try { cal.events = JSON.parse(text.trim().split("\n").pop()).events || []; } catch (e) { cal.events = []; } } }
            }
            Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: ev.running = true }
            readonly property var next: { const n = Date.now(); return events.filter(e => e.start ? new Date(e.start).getTime() > n - 1800000 : (e.date || "") >= Qt.formatDate(new Date(), "yyyy-MM-dd")).slice(0, 2); }
            function soon(e) {
                if (!e.start) return "All day";
                const s = new Date(e.start), m = Math.round((s.getTime() - Date.now()) / 60000);
                const at = Qt.formatTime(s, Settings.clock24 ? "HH:mm" : "h:mm AP") + (e.end ? " – " + Qt.formatTime(new Date(e.end), Settings.clock24 ? "HH:mm" : "h:mm AP") : "");
                return at + (m > 0 && m < 1440 ? " · in " + (m >= 60 ? Math.floor(m / 60) + " h " : "") + (m % 60) + " min" : "");
            }
            RowLayout {
                id: head
                width: parent.width
                Muted { text: "UP NEXT"; font.pixelSize: face.t(12); font.letterSpacing: 1.2; font.weight: Font.DemiBold }
                Item { Layout.fillWidth: true }
                Icon { name: "calendar"; size: face.t(14); color: Theme.muted }
                Muted { text: "Calendar"; font.pixelSize: face.t(12) }
            }
            Column {
                anchors { top: head.bottom; topMargin: face.t(8); left: parent.left; right: parent.right }
                spacing: face.t(4)
                Line { width: parent.width; text: cal.next.length ? cal.next[0].title : "Nothing coming up"; font.pixelSize: face.t(22); font.weight: Font.Bold }
                Line { width: parent.width; visible: cal.next.length > 0; text: cal.next.length ? cal.soon(cal.next[0]) : ""; font.pixelSize: face.t(14); opacity: 0.85 }
                Item { width: 1; height: face.t(8) }
                Row {
                    visible: cal.next.length > 1
                    spacing: face.t(10)
                    Rectangle { width: 3; height: face.t(34); radius: 1.5; color: "#5aa8ff" }
                    Column {
                        Line { text: cal.next.length > 1 ? cal.next[1].title : ""; font.pixelSize: face.t(13); font.weight: Font.DemiBold }
                        Line { text: cal.next.length > 1 ? cal.soon(cal.next[1]) : ""; font.pixelSize: face.t(12); opacity: 0.8 }
                    }
                }
            }
        }
    }
    // ---- The day (a small calendar in a whole theme; docs/mockups/whole-themes/mac-3-yours): the weekday, the date, what's next
    Component {
        id: dayFace
        Item {
            id: day
            property var events: []
            property date today: new Date()
            Process {
                id: dayRead
                command: ["python3", face.shellDir + "/hearth-widgets", "events"]
                stdout: StdioCollector { onStreamFinished: { try { day.events = JSON.parse(text.trim().split("\n").pop()).events || []; } catch (e) { day.events = []; } } }
            }
            Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: { day.today = new Date(); dayRead.running = true; } }
            readonly property var next: {
                const d = Qt.formatDate(today, "yyyy-MM-dd");
                return events.find(e => e.start ? Qt.formatDate(new Date(e.start), "yyyy-MM-dd") === d && new Date(e.start).getTime() > today.getTime() - 1800000 : e.date === d) || null;
            }
            Line { id: wd; text: Qt.formatDate(day.today, "dddd"); color: Theme.accent; font.pixelSize: Math.round(face.height * 0.1); font.weight: Font.DemiBold }
            Line { anchors { top: wd.bottom; bottom: up.top } verticalAlignment: Text.AlignVCenter; text: day.today.getDate(); font.pixelSize: Math.round(face.height * 0.34) }
            Muted { id: up; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } font.pixelSize: Math.round(face.height * 0.085)
                text: !day.next ? "No plans today" : (day.next.start ? Qt.formatTime(new Date(day.next.start), Settings.clock24 ? "HH:mm" : "h:mm AP") + " " : "") + (day.next.title || "") }
        }
    }
    // ---- Batteries (whole themes): this PC, what's connected to it, your other Hearth devices, each when it says
    Component {
        id: batteriesFace
        Item {
            id: bats
            property var others: []
            property bool asked: false
            Process {
                id: batRead
                command: ["python3", face.shellDir + "/hearth-link-settings", "devices"]
                stdout: StdioCollector { onStreamFinished: {
                    try { bats.others = (JSON.parse(text.trim().split("\n").pop() || "{}").devices || []).filter(d => d && !d.me && d.online !== false && d.battery && typeof d.battery.percent === "number"); } catch (e) { bats.others = []; }
                    bats.asked = true;
                } }
            }
            Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: batRead.running = true }
            readonly property var rows: {
                const l = [], d = UPower.displayDevice;
                if (d && d.isLaptopBattery) l.push({ name: "This PC", icon: "display", pct: Math.round(d.percentage * 100), up: d.state === UPowerDeviceState.Charging });
                for (const x of (UPower.devices ? UPower.devices.values : []))
                    if (x && !x.isLaptopBattery && x.isPresent !== false && x.percentage > 0 && x.type !== UPowerDeviceType.LinePower && x.type !== UPowerDeviceType.Ups && x.type !== UPowerDeviceType.Battery)
                        l.push({ name: x.type === UPowerDeviceType.GamingInput ? "Controller" : x.model || "Device", icon: x.type === UPowerDeviceType.GamingInput ? "pad" : "bt", pct: Math.round(x.percentage * 100), up: x.state === UPowerDeviceState.Charging });
                return l.concat(others.map(o => ({ name: o.name || "Device", icon: "display", pct: Math.round(o.battery.percent), up: !!o.battery.charging })));
            }
            Line { id: bh; text: "Batteries"; font.pixelSize: face.t(16); font.weight: Font.DemiBold }
            Muted { anchors { top: bh.bottom; topMargin: face.t(8); left: parent.left; right: parent.right } visible: bats.rows.length === 0; wrapMode: Text.Wrap; font.pixelSize: face.t(13)
                text: "This PC runs on mains power, and nothing with a battery is connected" }
            Column {
                anchors { top: bh.bottom; topMargin: face.t(12); left: parent.left; right: parent.right }
                spacing: face.t(12)
                Repeater {
                    model: bats.rows.slice(0, Math.max(1, Math.floor((face.height - face.t(66)) / face.t(32))))
                    delegate: RowLayout {
                        required property var modelData
                        width: parent.width
                        spacing: face.t(10)
                        Icon { name: modelData.icon; size: face.t(18); color: Theme.text }
                        Line { text: modelData.name; font.pixelSize: face.t(14); Layout.fillWidth: true }
                        Icon { visible: modelData.up; name: "bolt"; size: face.t(12); color: Theme.text }
                        Line { text: modelData.pct + "%"; font.pixelSize: face.t(14); color: modelData.pct <= 15 && !modelData.up ? Theme.danger : Theme.text }
                    }
                }
            }
        }
    }
    // ---- 3D printer: what it's printing now (hearth_printers.py, the same list as Settings, 3D printers): read live
    // while it's shown, oftener while it prints; a printer that doesn't answer says so.
    Component {
        id: printerFace
        Item {
            id: pr
            property var one: null
            property var st: null
            property bool none: false
            readonly property bool busy: !!st && ["printing", "paused", "heating"].indexOf(st.state) >= 0
            readonly property var pct: busy && typeof st.progress === "number" ? Math.round(st.progress) : null
            function left(s) { if (typeof s !== "number") return ""; const m = Math.max(1, Math.round(s / 60)); return (m >= 60 ? Math.floor(m / 60) + " h " : "") + (m % 60) + " min left"; }
            function parse(t) { try { return JSON.parse(t.trim().split("\n").pop()); } catch (e) { return null; } }
            Process {
                id: prList
                command: ["python3", face.shellDir + "/hearth_printers.py", "list"]
                stdout: StdioCollector { onStreamFinished: {
                    const r = pr.parse(text), l = r && r.printers ? r.printers.filter(p => p.kind === "flashforge-5m") : [];
                    pr.one = l.find(p => p.id === face.cfg.printer) || l.find(p => p.id === r.default) || l[0] || null;
                    pr.none = pr.one === null;
                    if (pr.one) prState.running = true;
                } }
            }
            Process {
                id: prState
                command: ["python3", face.shellDir + "/hearth_printers.py", "state", pr.one ? pr.one.id : ""]
                stdout: StdioCollector { onStreamFinished: pr.st = pr.parse(text) || { ok: false, error: "Couldn't read the printer" } }
            }
            Timer { interval: pr.busy ? 20000 : 120000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: if (!prList.running && !prState.running) prList.running = true }
            Line { id: ph2; width: parent.width; text: pr.one ? pr.one.name || "3D printer" : "3D printer"; font.pixelSize: face.t(16); font.weight: Font.DemiBold }
            Muted {
                anchors { top: ph2.bottom; topMargin: face.t(10); left: parent.left; right: parent.right }
                wrapMode: pr.busy ? Text.NoWrap : Text.Wrap; maximumLineCount: 3; font.pixelSize: face.t(14)
                text: pr.none ? "No printer on your network yet. Add one in Settings, 3D printers" : !pr.st ? (face.preview ? "What it's printing, and how long is left" : "Looking at it…") : pr.st.ok !== true ? pr.st.error || "Couldn't read the printer"
                    : pr.busy ? pr.st.file || pr.st.stateText : pr.st.stateText || "Ready"
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: foot.top; bottomMargin: face.t(14) }
                visible: pr.pct !== null
                height: face.t(6); radius: height / 2; color: Qt.alpha(Theme.text, 0.14)
                Rectangle { height: parent.height; radius: height / 2; width: parent.width * Math.min(100, pr.pct || 0) / 100; color: Theme.accent }
            }
            RowLayout {
                id: foot
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                visible: pr.busy
                Line { text: pr.pct !== null ? pr.pct + "%" : pr.busy ? pr.st.stateText : ""; font.pixelSize: face.t(14); font.weight: Font.DemiBold; Layout.fillWidth: true }
                Muted { text: pr.busy ? (pr.st.state === "paused" ? "Paused" : pr.left(pr.st.left)) : ""; font.pixelSize: face.t(14) }
            }
        }
    }
    // ---- Now playing: cover, title, where from, back / pause / next (MPRIS)
    Component {
        id: mediaFace
        RowLayout {
            id: md
            readonly property var player: Mpris.players.values.find(p => p.isPlaying) || Mpris.players.values.find(p => p.canControl) || null
            property real pos: player && player.positionSupported ? player.position : 0
            Timer { interval: 1000; repeat: true; running: face.live && !!md.player && md.player.isPlaying; onTriggered: md.pos = md.player.position }   // (only while it plays)
            spacing: face.t(14)
            Rectangle {
                Layout.preferredWidth: Math.min(parent.height, face.t(64)); Layout.preferredHeight: Layout.preferredWidth
                radius: face.t(14)
                gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: "#ffb36b" } GradientStop { position: 1; color: "#7a4dff" } }
                Image { anchors.fill: parent; source: md.player ? md.player.trackArtUrl || "" : ""; fillMode: Image.PreserveAspectCrop; visible: status === Image.Ready; sourceSize.width: 128 }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Line { Layout.fillWidth: true; text: md.player ? (md.player.trackTitle || md.player.identity) : "Nothing playing"; font.pixelSize: face.t(17); font.weight: Font.Bold }
                Muted { Layout.fillWidth: true; text: md.player ? [md.player.trackArtist, md.player.identity].filter(x => !!x).join(" · ") : "Play something and it shows here"; font.pixelSize: face.t(13); color: Theme.text; opacity: 0.8 }
                // how far along (hand-2: "Now playing with its progress"), where the player says
                Rectangle {
                    visible: !!md.player && md.player.lengthSupported && md.player.length > 0
                    Layout.preferredWidth: Math.min(parent.width, face.t(150)); Layout.topMargin: face.t(6)
                    implicitHeight: face.t(6); radius: height / 2; color: Qt.rgba(1, 1, 1, 0.25)
                    Rectangle { height: parent.height; radius: height / 2; color: "white"; width: md.player && md.player.length > 0 ? parent.width * Math.min(1, md.pos / md.player.length) : 0 }
                }
                // a playlist dragged out of an app onto the desktop (desk-10): its name, and ▶ plays it
                Line {
                    visible: !!face.cfg.playlist
                    Layout.fillWidth: true
                    text: "▶ " + String(face.cfg.playlist || "").split("/").pop().replace(/\.[^.]+$/, "")
                    font.pixelSize: face.t(13); color: Theme.accent
                    MouseArea { anchors.fill: parent; enabled: !face.preview; cursorShape: Qt.PointingHandCursor; onClicked: Quickshell.execDetached(["xdg-open", face.cfg.playlist]) }
                }
            }
            Repeater {
                model: [["back", "previous"], ["pause", "togglePlaying"], ["forward", "next"]]
                delegate: Icon {
                    required property var modelData
                    name: modelData[0] === "pause" && md.player && !md.player.isPlaying ? "play" : modelData[0]
                    size: face.t(18); color: Theme.text
                    opacity: md.player ? 1 : 0.35
                    MouseArea { anchors.fill: parent; anchors.margins: -8; enabled: !face.preview && !!md.player; onClicked: md.player[modelData[1]]() }
                }
            }
        }
    }
    // ---- Downloads / a folder: the newest files with their icons, "4 new"
    Component {
        id: filesFace
        Item {
            id: fl
            readonly property string dir: face.kind === "downloads" ? (Quickshell.env("HOME") + "/Downloads") : (face.cfg.folder || face.cfg.path || (Quickshell.env("HOME") + "/Downloads"))
            property var files: []
            property bool missing: false
            Process {
                id: ls
                command: ["sh", "-c", 'cd "$1" 2>/dev/null || exit 3; ls -t -p | grep -v /$ | head -8; echo "--"; find . -maxdepth 1 -type f -newermt "-1 day" | wc -l', "sh", fl.dir]
                stdout: StdioCollector { onStreamFinished: { const p = text.split("--"); fl.files = (p[0] || "").split("\n").filter(x => !!x); fl.fresh = parseInt((p[1] || "0").trim()) || 0; } }
                onExited: code => fl.missing = code === 3
            }
            property int fresh: 0
            Timer { interval: 30000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: ls.running = true }
            function icon(n) { const e = (n.split(".").pop() || "").toLowerCase(); return ["png", "jpg", "jpeg", "webp", "gif"].indexOf(e) >= 0 ? "image" : ["mp3", "wav", "flac", "ogg"].indexOf(e) >= 0 ? "headphones" : ["zip", "7z", "rar", "gz", "xz"].indexOf(e) >= 0 ? "box" : "doc"; }
            RowLayout {
                id: hd
                width: parent.width
                Icon { name: "folder"; size: face.t(18); color: Theme.text }
                Line { text: face.kind === "downloads" ? "Downloads" : (fl.dir.split("/").pop() || "Folder"); font.pixelSize: face.t(17); font.weight: Font.Bold; Layout.fillWidth: true }
                Muted { visible: fl.fresh > 0; text: fl.fresh + " new"; font.pixelSize: face.t(12) }
            }
            Muted { anchors.top: hd.bottom; anchors.topMargin: face.t(12); visible: fl.missing || fl.files.length === 0; text: fl.missing ? "This folder isn't there any more" : "Nothing here yet"; font.pixelSize: face.t(13) }
            Grid {
                anchors { top: hd.bottom; topMargin: face.t(14); left: parent.left; right: parent.right }
                columns: Math.max(2, Math.floor(width / face.t(90)))
                rowSpacing: face.t(10)
                Repeater {
                    model: fl.files.slice(0, Math.max(2, Math.floor(parent.width / face.t(90))) * Math.max(1, Math.floor((face.height - face.t(90)) / face.t(80))))
                    delegate: Item {
                        id: fileCell
                        required property string modelData
                        width: parent.width / parent.columns; height: fileCol.implicitHeight
                        Column {
                            id: fileCol
                            width: parent.width
                            spacing: 4
                            Icon { anchors.horizontalCenter: parent.horizontalCenter; name: fl.icon(fileCell.modelData); size: face.t(30); color: Theme.text }
                            Line { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: fileCell.modelData; font.pixelSize: face.t(12) }
                        }
                        MouseArea { anchors.fill: parent; enabled: !face.preview; onClicked: Quickshell.execDetached(["xdg-open", fl.dir + "/" + fileCell.modelData]) }
                    }
                }
            }
        }
    }
    // ---- Your PCs: each with its live state (Hearth Link), "checked just now"
    Component {
        id: pcsFace
        Item {
            id: pcs
            property var st: null
            property bool down: false
            property double at: 0
            Process {
                id: link
                command: ["python3", face.shellDir + "/hearth-link-settings", "status"]
                stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); pcs.st = r.error ? null : r; pcs.down = !!r.error; } catch (e) { pcs.st = null; pcs.down = true; } pcs.at = Date.now(); } }
            }
            Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: link.running = true }
            readonly property var rows: {
                if (!st) return [];
                const me = st.me ? [{ name: st.me.name, line: "This PC", on: true }] : [];
                return me.concat((st.peers || []).filter(p => p.paired !== false).map(p => ({ name: p.name || p.host || "PC", on: !!p.online,
                    line: p.online ? "On" + (typeof p.rttMs === "number" ? " · " + Math.round(p.rttMs) + " ms" : "") + (p.away ? " · away" : "") : p.lastSeen ? "Asleep or off" : "Not reached yet" })));
            }
            RowLayout {
                id: ph
                width: parent.width
                Line { text: "Your PCs"; font.pixelSize: face.t(17); font.weight: Font.Bold; Layout.fillWidth: true }
                Muted { text: pcs.at ? "checked just now" : "checking…"; font.pixelSize: face.t(12) }
            }
            Muted { anchors.top: ph.bottom; anchors.topMargin: face.t(10); visible: pcs.down; width: parent.width; wrapMode: Text.Wrap; text: "Hearth Link isn't running, so your PCs can't be checked. Settings › Hearth › Your devices"; font.pixelSize: face.t(13) }
            Column {
                anchors { top: ph.bottom; topMargin: face.t(10); left: parent.left; right: parent.right }
                spacing: face.t(6)
                Repeater {
                    model: pcs.rows.slice(0, Math.max(1, Math.floor((face.height - face.t(70)) / face.t(26))))
                    delegate: RowLayout {
                        required property var modelData
                        width: parent.width
                        Rectangle { width: face.t(9); height: width; radius: width / 2; color: modelData.on ? "#5ad47a" : "#c9c4d6" }
                        Line { text: modelData.name; font.pixelSize: face.t(14); font.weight: Font.DemiBold; Layout.fillWidth: true }
                        Line { text: modelData.line; font.pixelSize: face.t(13); opacity: 0.85 }
                    }
                }
            }
        }
    }
    // ---- This PC: CPU, graphics, memory (Task Manager's numbers, hearth-tasks sample)
    Component {
        id: thisPcFace
        Item {
            id: tp
            property var last: null
            Process {
                id: sample
                command: ["python3", face.shellDir + "/hearth-tasks", "sample"]
                stdout: StdioCollector {
                    onStreamFinished: {
                        try {
                            const o = JSON.parse(text.trim().split("\n").pop()), t = o.totals || {}, g = (o.gpus || [])[0];
                            tp.last = { cpu: t.cpu || 0, gpu: g ? (t.gpu || g.busy || 0) : -1, memUsed: o.mem ? o.mem.used : 0, memPct: o.mem && o.mem.total ? o.mem.used / o.mem.total * 100 : 0 };
                        } catch (e) {}
                    }
                }
            }
            Timer { interval: 4000; repeat: true; triggeredOnStart: true; running: face.live; onTriggered: sample.running = true }
            RowLayout {
                id: th
                width: parent.width
                Line { text: "This PC"; font.pixelSize: face.t(17); font.weight: Font.Bold; Layout.fillWidth: true }
                Muted { text: "Task Manager's numbers"; font.pixelSize: face.t(12) }
            }
            Row {
                anchors { top: th.bottom; topMargin: face.t(16); left: parent.left; right: parent.right }
                Repeater {
                    model: [["CPU", "cpu"], ["Graphics", "gpu"], ["Memory", "mem"]]
                    delegate: Column {
                        required property var modelData
                        readonly property var l: tp.last
                        readonly property real pct: !l ? 0 : modelData[1] === "mem" ? l.memPct : Math.max(0, l[modelData[1]])
                        width: parent.width / 3
                        spacing: face.t(4)
                        Item {
                            width: face.t(8 * 9); height: face.t(30)
                            Repeater {
                                model: 8
                                delegate: Rectangle {
                                    required property int index
                                    x: index * face.t(9); width: face.t(6); radius: width / 2
                                    height: face.t(8) + face.t(22) * Math.min(1, Math.max(0.1, (pct / 100) * 1.2 - index * 0.02 + (index % 3) * 0.05))
                                    y: parent.height - height
                                    color: Theme.text; opacity: index / 8 < pct / 100 ? 0.95 : 0.35
                                }
                            }
                        }
                        Muted { text: modelData[0]; font.pixelSize: face.t(12) }
                        Line {
                            font.pixelSize: face.t(14); font.weight: Font.Bold
                            text: !l ? "…" : modelData[1] === "mem" ? (l.memUsed / 1073741824).toFixed(1) + " GB" : modelData[1] === "gpu" && l.gpu < 0 ? "—" : Math.round(pct) + " %"
                        }
                    }
                }
            }
        }
    }
    // ---- Fix list: a list you tick off (kept in the block's own settings)
    Component {
        id: fixFace
        Column {
            id: fixList
            spacing: face.t(6)
            readonly property var items: B.asList(face.cfg.items) || []   // (a list from the file, whatever form Qt hands it over in)
            Line { text: face.cfg.title || "Fix list"; font.pixelSize: face.t(17); font.weight: Font.Bold }
            Muted { visible: parent.items.length === 0; text: "Nothing on the list. Add things in its options (X)"; font.pixelSize: face.t(13) }
            Repeater {
                model: parent.items
                delegate: Item {
                    id: fixRow
                    required property var modelData
                    required property int index
                    width: parent.width; height: fixRowIn.implicitHeight
                    Row {
                        id: fixRowIn
                        spacing: face.t(8)
                        Line { text: fixRow.modelData.done ? "☑" : "☐"; font.pixelSize: face.t(15) }
                        Line { text: fixRow.modelData.text || ""; font.pixelSize: face.t(14); font.strikeout: !!fixRow.modelData.done; opacity: fixRow.modelData.done ? 0.6 : 1 }
                    }
                    MouseArea {
                        anchors.fill: parent
                        enabled: !face.preview && !!face.block
                        onClicked: { const l = fixList.items.map(x => Object.assign({}, x)); l[fixRow.index].done = !l[fixRow.index].done; face.setCfg("items", l); }
                    }
                }
            }
        }
    }
    // ---- Jump back in / Continue: what you had last, with when
    Component {
        id: jumpFace
        Item {
            id: jb
            readonly property var recent: (DeskState.recent || []).slice(0, face.kind === "continue" ? 3 : 4)
            RowLayout {
                id: jh
                width: parent.width
                Line { text: face.kind === "continue" ? "Continue" : "Jump back in"; font.pixelSize: face.t(17); font.weight: Font.Bold; Layout.fillWidth: true }
                Muted { text: face.kind === "continue" ? "" : "games, files, pictures"; font.pixelSize: face.t(12) }
            }
            Muted { anchors.top: jh.bottom; anchors.topMargin: face.t(10); visible: jb.recent.length === 0; text: "What you open shows here"; font.pixelSize: face.t(13) }
            Grid {
                anchors { top: jh.bottom; topMargin: face.t(12); left: parent.left; right: parent.right }
                columns: face.kind === "continue" ? 3 : 2
                columnSpacing: face.t(14); rowSpacing: face.t(10)
                Repeater {
                    model: jb.recent
                    delegate: Row {
                        required property var modelData
                        width: (parent.width - parent.columnSpacing * (parent.columns - 1)) / parent.columns
                        spacing: face.t(10)
                        AppIcon { size: face.t(28); appId: modelData }
                        Line { width: parent.width - face.t(40); anchors.verticalCenter: parent.verticalCenter; text: { void AppEntries.rev; const e = AppEntries.byId(modelData); return e ? e.name : modelData; } font.pixelSize: face.t(14); font.weight: Font.DemiBold }
                    }
                }
            }
        }
    }
    // ---- Smart stack: takes turns by itself (blocks.js turn), the one showing drawn with the same face
    Component {
        id: stackFace
        Item {
            id: stk
            readonly property var items: face.block ? face.block.items || [] : []
            readonly property int at: B.turn(items, { hour: face.now.getHours(), playing: Mpris.players.values.some(p => p.isPlaying) }, face.cfg)
            Loader {
                anchors { fill: parent; margins: -face.t(18) }
                source: "BlockFace.qml"
                onLoaded: { item.preview = Qt.binding(() => face.preview); item.block = Qt.binding(() => stk.at >= 0 ? { id: face.block.id + ":" + parent.at, kind: stk.items[stk.at].kind, w: face.block.w, h: face.block.h, cfg: stk.items[stk.at].cfg || {} } : null); }
            }
            Column {   // the stack's page dots, at the right edge
                anchors { right: parent.right; rightMargin: -face.t(8); verticalCenter: parent.verticalCenter }
                spacing: face.t(5)
                Repeater { model: stk.items.length; delegate: Rectangle { required property int index; width: face.t(5); height: index === stk.at ? face.t(14) : face.t(5); radius: width / 2; color: Theme.text; opacity: index === stk.at ? 0.95 : 0.4 } }
            }
            WheelHandler { enabled: !face.preview; onWheel: e => face.setCfg("at", ((face.cfg.at || 0) + (e.angleDelta.y < 0 ? 1 : -1) + stk.items.length) % Math.max(1, stk.items.length)) }
        }
    }
    // ---- Timer (desk-07's Today): its name, the time left big, Start / Pause and +1 min (Reset once it's done). A running
    // timer isn't kept over a restart (as the 1.14 widget); the minutes are the block's own (cfg.minutes, default 5).
    Component {
        id: timerFace
        ColumnLayout {
            id: tmr
            readonly property int minutes: Math.max(1, Number(face.cfg.minutes) || 5)
            property double endsAt: 0
            property double leftMs: minutes * 60000
            property double now: Date.now()
            readonly property double remaining: endsAt > 0 ? Math.max(0, endsAt - now) : leftMs
            readonly property bool done: endsAt === 0 && leftMs === 0
            function mmss(ms) { const s = Math.ceil(ms / 1000); return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0"); }
            Timer {
                interval: 500; repeat: true; running: tmr.endsAt > 0
                onTriggered: {
                    tmr.now = Date.now();
                    if (tmr.remaining <= 0) { tmr.endsAt = 0; tmr.leftMs = 0; Quickshell.execDetached(["notify-send", "-a", "Timer", (face.cfg.label || "Timer") + ": time's up"]); }
                }
            }
            spacing: face.t(2)
            Muted { Layout.alignment: Qt.AlignHCenter; text: face.cfg.label || "Timer"; font.pixelSize: face.t(13) }
            Line { Layout.alignment: Qt.AlignHCenter; text: tmr.done ? "Done" : tmr.mmss(tmr.remaining); font.pixelSize: face.t(40); font.weight: Font.Bold }
            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: face.t(8)
                Repeater {
                    model: tmr.done ? ["Reset"] : [tmr.endsAt > 0 ? "Pause" : "Start", "+1 min"]
                    delegate: Rectangle {
                        required property var modelData
                        implicitWidth: tmrL.implicitWidth + face.t(26); implicitHeight: face.t(32); radius: height / 2
                        color: tmrMa.containsMouse ? Theme.tileOver : Theme.tile; border.width: 1; border.color: Theme.tileEdge
                        Text { id: tmrL; anchors.centerIn: parent; text: modelData; color: Theme.text; font.family: Theme.font; font.pixelSize: face.t(13); font.weight: Font.DemiBold }
                        MouseArea {
                            id: tmrMa; anchors.fill: parent; hoverEnabled: true; enabled: !face.preview; cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                tmr.now = Date.now();
                                if (modelData === "Reset") { tmr.leftMs = tmr.minutes * 60000; }
                                else if (modelData === "+1 min") { if (tmr.endsAt > 0) tmr.endsAt += 60000; else tmr.leftMs += 60000; }
                                else if (tmr.endsAt > 0) { tmr.leftMs = tmr.remaining; tmr.endsAt = 0; }
                                else tmr.endsAt = Date.now() + tmr.leftMs;
                            }
                        }
                    }
                }
            }
        }
    }
    // ---- the couch's blocks (hand-2: BlockFacePlay.qml): Continue with your games' pictures, Friends, Remote Play
    Component {
        id: playFace
        BlockFacePlay { host: face }
    }
    // ---- Hearth Files' own blocks (desk-10: BlockFaceFiles.qml); countsOnly on the lock screen
    property bool countsOnly: false
    Component {
        id: filesOwnFace
        BlockFaceFiles { host: face; countsOnly: face.countsOnly }
    }
    // ---- a 1.14 widget's own drawing (kinds that grew from one)
    Component {
        id: widgetFace
        Loader {
            source: face.meta && face.meta.widget ? "Widget" + face.meta.widget.charAt(0).toUpperCase() + face.meta.widget.slice(1).replace("notes", "Notes") + ".qml" : ""
            onLoaded: { item.cfg = Qt.binding(() => face.cfg); item.live = Qt.binding(() => face.live); }
        }
    }
    // ---- a kept block: what it is, and that nothing of it is lost
    // ---- one you made (Describe it): run boxed in by hearth-layout, its ask on it (OwnBlock.qml); its name in a preview
    Component {
        id: ownFace
        Item {
            readonly property string bid: face.cfg.id || ""
            Loader {
                anchors.fill: parent
                active: face.live && parent.bid !== ""
                Component.onCompleted: setSource("OwnBlock.qml", { blk: { block: "own:" + parent.bid }, st: { corners: 0, size: Math.max(16, face.t(26)) }, bare: true, ink: Theme.text })
            }
            Column {
                visible: !face.live || parent.bid === ""
                anchors { fill: parent; margins: face.t(18) }
                spacing: face.t(4)
                Icon { name: "sparkle"; size: face.t(24); color: Theme.accent }
                Line { width: parent.width; text: face.cfg.name || "Your own"; font.pixelSize: face.t(17); font.weight: Font.DemiBold }
                Muted { width: parent.width; wrapMode: Text.Wrap; text: parent.parent.bid ? "made by your AI" : "Say what it should show in Describe it, in the editor"; font.pixelSize: face.t(12) }
            }
        }
    }
    Component {
        id: keptFace
        Column {
            spacing: face.t(4)
            Line { text: face.block && face.block.from && face.block.from.rec ? (face.block.from.rec.type || face.block.from.rec.block || "A block") : (face.block ? face.block.wanted || "A block" : ""); font.pixelSize: face.t(16); font.weight: Font.Bold }
            Muted { width: parent.width; wrapMode: Text.Wrap; text: "Kept from your old layout. This Mantel can't draw it yet; everything about it is kept."; font.pixelSize: face.t(12) }
        }
    }

    // A block's own setting (its fix list, the stack's page): merged in through the store (only this block's key).
    signal cfgSet(string key, var value)
    function setCfg(key, value) { cfgSet(key, value); }
}
