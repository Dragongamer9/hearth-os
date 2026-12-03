// Server mode › Away from home (board 6 of docs/mockups/home-server): your server's apps and files from anywhere,
// with no router setup: your own devices over Hearth Link (Tailscale), and nothing open to the internet unless you
// share a link. Your devices away (what each is using here, how quick it answers, Connected / Asleep), Add a device (a
// code the phone's camera opens: Tailscale for that phone, signed in with your account), and what each app is using
// (processor, memory, disk, network; from the kernel, hearth-server-apps usage). Tap an app (A) to restart it, pause
// it, or give it more or less memory. Keys: arrows pick, A Select, X Add a device, Y Restart an app, ☰ Settings, B back.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: pg
    property real k: 1
    property string host: ""
    property var who: []              // the dashboard's "who's connected" (which of your services each device uses)
    signal close()
    signal said(string text, bool bad)
    HomeData { id: src; page: "away"; live: pg.visible; every: 4000; onSaid: (t, b) => pg.said(t, b) }
    readonly property var v: src.v || ({})
    readonly property var devs: v.devices || []
    readonly property var apps: (v.usage || {}).apps || []
    readonly property real memTotal: (v.usage || {}).memTotal || 1
    property int sel: 0               // the apps' rows
    property bool acting: false       // the picked app's Restart / Pause / Memory row
    property string code: ""
    onVisibleChanged: { acting = false; code = ""; }
    function using(d) { const w = (pg.who || []).find(x => x.name === d.name); return w && w.what && w.what.length ? w.what.join(", ") : ""; }
    function ago(s) {
        const t = Date.parse(s); if (!t || t < 86400000) return "";
        const m = Math.round((Date.now() - t) / 60000);
        return m < 60 ? m + " minutes ago" : m < 1440 ? Math.round(m / 60) + " hours ago" : Math.round(m / 1440) + (Math.round(m / 1440) === 1 ? " day ago" : " days ago");
    }
    function mem(b) { return b === null || b === undefined ? "—" : b >= 1e9 ? (Math.round(b / 1e8) / 10) + " GB" : Math.round(b / 1e6) + " MB"; }
    function disk(b) { return !b ? "—" : b >= 1e12 ? (Math.round(b / 1e11) / 10) + " TB" : b >= 1e9 ? Math.round(b / 1e9) + " GB" : Math.round(b / 1e6) + " MB"; }
    function net(a) {
        const rx = a.rx || 0, tx = a.tx || 0;
        if (a.rx === null && a.tx === null) return "—";
        const top = Math.max(rx, tx);
        if (top < 50e3) return "—";
        return (top >= 1e6 ? Math.round(top / 1e6) + " MB/s" : Math.round(top / 1e3) + " KB/s") + (tx >= rx ? " ↑" : " ↓");
    }
    readonly property var cur: apps[Math.min(sel, apps.length - 1)] || null
    function act(what) {
        const a = cur; if (!a) return;
        if (a.kind === "service") return pg.said(a.name + " is one of Hearth's own services: restart it from its tile on the dashboard.", false);
        if (what === "memory-more" || what === "memory-less") {
            const now = a.memLimit ? parseInt(a.memLimit) * (a.memLimit.endsWith("g") ? 1024 : 1) : Math.max(512, Math.round((a.mem || 0) / 1048576 / 512 + 1) * 512);
            const next = what === "memory-more" ? now * 2 : Math.max(256, Math.round(now / 2));
            const txt = next >= 1024 ? Math.round(next / 1024) + "g" : next + "m";
            return src.actWith("hearth-server-apps", ["memory", a.id, txt], a.name + " may use " + txt.replace("g", " GB").replace("m", " MB") + " ✓ (it restarts)");
        }
        if (what === "pause") return src.actWith("hearth-server-apps", ["app", a.id, a.paused ? "unpause" : "pause"], a.paused ? a.name + " goes on ✓" : a.name + " paused ✓");
        src.actWith("hearth-server-apps", ["app", a.id, "restart"], "Restarting " + a.name + "…");
    }
    function showCode() { src.act(["device-code"]); codeRead.restart(); }
    Timer { id: codeRead; interval: 900; onTriggered: pg.code = "file://" + (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-server-home/device-code.png?" + Date.now() }
    Component.onCompleted: showCode()
    property int actSel: 0
    readonly property var acts: [["restart", "Restart"], ["pause", "Pause or go on"], ["memory-less", "Less memory"], ["memory-more", "More memory"]]
    function key(n) {
        if (acting) {
            if (n === "b") { acting = false; return true; }
            if (n === "left") actSel = Math.max(0, actSel - 1);
            else if (n === "right") actSel = Math.min(acts.length - 1, actSel + 1);
            else if (n === "a") { act(acts[actSel][0]); acting = false; }
            return true;
        }
        if (n === "b") return false;
        if (n === "up") sel = Math.max(0, sel - 1);
        else if (n === "down") sel = Math.min(apps.length - 1, sel + 1);
        else if (n === "a") { if (cur) { acting = true; actSel = 0; } }
        else if (n === "x") showCode();
        else if (n === "y") act("restart");
        else if (n === "menu") Quickshell.execDetached(["hearth-settings", "hs-tailscale"]);
        return true;
    }

    HomeFrame {
        anchors.fill: parent
        k: pg.k; host: pg.host; icon: "globe"; title: "Away from home"
        sub: "Hearth Link · Tailscale · nothing is open to the internet unless you share a link"
        keys: [["A", "Select", "a"], ["X", "Add a device", "x"], ["Y", "Restart an app", "y"], ["☰", "Settings", "menu"]]
        onPressed: n => { if (!pg.key(n)) pg.close(); }
        corner: [ HomeChip { k: pg.k; size: 18; text: !src.v ? "" : pg.v.tailscale ? "On" : "Off"; tone: pg.v.tailscale ? "ok" : "n" } ]

        RowLayout {
            anchors { left: parent.left; right: parent.right; top: parent.top }
            spacing: 18 * pg.k
            ColumnLayout {
                Layout.fillWidth: false; Layout.preferredWidth: 760 * pg.k; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                HomeCard {
                    k: pg.k; label: "YOUR DEVICES AWAY"
                    Repeater {
                        model: pg.devs.slice(0, 6)
                        delegate: HomeLine {
                            required property var modelData
                            required property int index
                            k: pg.k; first: index === 0; title: modelData.name
                            sub: modelData.online ? [modelData.os, pg.using(modelData), modelData.ms !== null && modelData.ms !== undefined ? modelData.ms + " ms" : ""].filter(x => x).join(" · ")
                                                  : (pg.ago(modelData.lastSeen) ? "Last seen " + pg.ago(modelData.lastSeen) : "Not connected")
                            HomeChip { k: pg.k; text: modelData.online ? "Connected" : "Asleep"; tone: modelData.online ? "ok" : "n" }
                        }
                    }
                    Text { visible: !pg.devs.length; Layout.bottomMargin: 4 * pg.k; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k
                        text: !src.v ? "…" : !pg.v.installed ? "Tailscale isn't on this PC." : !pg.v.tailscale ? "Tailscale is off: Settings › Home server › Tailscale." : "None of your devices are on Tailscale yet: add one below." }
                }
                HomeCard {
                    k: pg.k; label: "ADD A DEVICE"
                    RowLayout { Layout.fillWidth: true; Layout.bottomMargin: 4 * pg.k; spacing: 22 * pg.k
                        Rectangle { implicitWidth: 150 * pg.k; implicitHeight: 150 * pg.k; radius: 12 * pg.k; color: "#f1ece6"
                            Image { anchors { fill: parent; margins: 8 * pg.k } source: pg.code; fillMode: Image.PreserveAspectFit; smooth: false; cache: false } }
                        ColumnLayout { Layout.fillWidth: true; spacing: 6 * pg.k
                            Text { text: "Scan with the phone's camera"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 21 * pg.k; font.weight: Font.Bold }
                            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; lineHeight: 1.2; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                                text: "Installs Hearth Link (or the Tailscale app) and signs it in to your home. No passwords to type, no router settings." } } }
                }
            }
            HomeCard {
                k: pg.k; label: "WHAT EACH APP IS USING"
                Layout.alignment: Qt.AlignTop
                RowLayout { Layout.fillWidth: true; Layout.bottomMargin: 2 * pg.k; spacing: 0
                    Repeater { model: [["App", 214], ["Processor", 184], ["Memory", 200], ["Disk", 164], ["Network", 0]]
                        delegate: Text { required property var modelData; Layout.preferredWidth: modelData[1] * pg.k; Layout.fillWidth: modelData[1] === 0
                            text: modelData[0]; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 16 * pg.k } } }
                Repeater {
                    model: pg.apps
                    delegate: ColumnLayout {
                        id: row
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        spacing: 0
                        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: HomeLook.line }
                        Item {
                            Layout.fillWidth: true; implicitHeight: 46 * pg.k
                            Rectangle { anchors.fill: parent; anchors.leftMargin: -12 * pg.k; anchors.rightMargin: -12 * pg.k; visible: pg.sel === row.index; color: "transparent"; border.color: HomeLook.accent; border.width: 3 * pg.k; radius: 8 * pg.k }
                            MouseArea { anchors.fill: parent; onClicked: { pg.sel = row.index; pg.acting = true; pg.actSel = 0; } }
                            RowLayout { anchors { fill: parent; leftMargin: 0 } spacing: 0
                                Text { Layout.preferredWidth: 214 * pg.k; text: row.modelData.name + (row.modelData.paused ? " (paused)" : ""); color: HomeLook.text; font.family: Theme.font; font.pixelSize: 18 * pg.k; elide: Text.ElideRight }
                                RowLayout { Layout.preferredWidth: 184 * pg.k; spacing: 14 * pg.k
                                    HomeBar { k: pg.k; Layout.preferredWidth: 100 * pg.k; value: (row.modelData.cpu || 0) / 100 }
                                    Text { Layout.preferredWidth: 60 * pg.k; text: row.modelData.cpu === null ? "—" : Math.round(row.modelData.cpu) + "%"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k } }
                                RowLayout { Layout.preferredWidth: 184 * pg.k; spacing: 14 * pg.k
                                    HomeBar { k: pg.k; Layout.preferredWidth: 100 * pg.k; fill: "#7aa7ff"; value: (row.modelData.mem || 0) / pg.memTotal * 4 }
                                    Text { Layout.preferredWidth: 70 * pg.k; text: pg.mem(row.modelData.mem); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k; wrapMode: Text.NoWrap } }
                                Item { Layout.preferredWidth: 16 * pg.k }
                                Text { Layout.preferredWidth: 164 * pg.k; text: pg.disk(row.modelData.disk); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k }
                                Text { Layout.fillWidth: true; text: pg.net(row.modelData); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k } }
                        }
                        // Tap an app: what it can do
                        Row {
                            visible: pg.acting && pg.sel === row.index
                            Layout.bottomMargin: 8 * pg.k
                            spacing: 10 * pg.k
                            Repeater { model: pg.acts
                                delegate: HomeButton { required property var modelData; required property int index; k: pg.k; size: 16; text: modelData[1]; picked: pg.actSel === index
                                    onClicked: { pg.act(modelData[0]); pg.acting = false; } } }
                        }
                    }
                }
                Text { visible: !pg.apps.length; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k; text: src.v ? "No server app is running." : "…" }
                Text { Layout.topMargin: 14 * pg.k; Layout.bottomMargin: 4 * pg.k; text: "Tap an app to restart it, pause it, or give it more or less memory."; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k }
            }
        }
    }
}
