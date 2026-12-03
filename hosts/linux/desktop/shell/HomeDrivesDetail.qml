// Server mode › Drives (board 3 of docs/mockups/home-server): your drives as one pool. The pool's bar (how much of it
// is used, and by what: Media, Photos, Games, Server apps), each drive (Healthy / Watch it and its temperature, from
// the root helper's nightly self-check), the warning for one wearing out, and Add a drive when an empty one is plugged
// in: More space, Safe copy, Fast drive for apps or Its own drive, then Set it up (asked twice: the second press names
// the drive) or Not now. hearth-server-home drive-setup does it through the root helper, which never touches the
// system drive or a drive in use. Keys: arrows pick, A Select, X Check a drive now, Y What's using the space, ☰ Drive
// settings, B back.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io

Item {
    id: pg
    property real k: 1
    property string host: ""
    signal close()
    signal said(string text, bool bad)
    HomeData { id: data; page: "drives"; live: pg.visible; onSaid: (t, b) => { pg.said(t, b); if (!b) pg.plan = null; } }
    readonly property var v: data.v || ({})
    readonly property var pool: v.pool || null
    readonly property var nd: v.new || null
    readonly property var uses: [["grow", "More space"], ["safe", "Safe copy"], ["apps", "Fast drive for apps"], ["own", "Its own drive"]]
    property int choice: 1            // Safe copy, as on the board
    property int sel: 1               // 0..3 the choices, 4 Set it up, 5 Not now
    property var plan: null           // Set it up asked once: the drive's name to confirm
    property bool notNow: false
    property bool showUse: false
    onVisibleChanged: { plan = null; notNow = false; showUse = false; }
    readonly property bool asking: !!nd && !notNow

    function sizeOf(b) { if (!b) return "0 GB"; const u = b >= 1e12 ? ["TB", 1e12] : ["GB", 1e9]; const x = b / u[1]; return (x >= 10 ? Math.round(x) : Math.round(x * 10) / 10) + " " + u[0]; }
    function useLine(u) {
        if (!nd) return "";
        if (u === "grow") return pool ? "Add its " + nd.sizeText + " to " + pool.label + (pool.mirrored ? " (mirrored like the rest)" : " (it isn't protected until it has a partner)") : "Start a pool with it (it isn't protected until it has a partner)";
        if (u === "safe") return pool ? "Mirror " + pool.label + " onto it (safe if one dies)" : "Mirror it with the next drive you add (safe if one dies)";
        if (u === "apps") return "Server apps and their data live here; nightly copy to the pool";
        return "Keep it apart, as drive " + (v.pools ? String.fromCharCode(68 + v.pools.length) : "E") + ": on Hearth OS";
    }
    function setUp() {
        if (!nd) return;
        if (!plan) { planRead.running = true; return; }
        data.act(["drive-setup"], plan.what + ": set up ✓", JSON.stringify({ device: nd.device, use: uses[choice][0], step: "do", confirm: plan.confirm }));
    }
    // The plan's answer (what to confirm) is read back from the helper's last answer.
    Process {
        id: planRead
        command: ["python3", data.dir("hearth-server-home"), "drive-setup"]
        environment: ({ HEARTH_INPUT: JSON.stringify({ device: pg.nd ? pg.nd.device : "", use: pg.uses[pg.choice][0], step: "plan" }) })
        stdout: StdioCollector { onStreamFinished: { try { const j = JSON.parse(text); if (j.ok === false) pg.said(j.error, true); else if (!j.canFormat) pg.said(j.why, true); else pg.plan = j; } catch (e) {} } }
    }
    function key(n) {
        if (n === "b") { if (plan) { plan = null; return true; } if (showUse) { showUse = false; return true; } return false; }
        if (asking) {
            if (n === "up") sel = sel === 5 ? 3 : Math.max(0, sel - 1);
            else if (n === "down") sel = Math.min(4, sel + 1);
            else if (n === "right" && sel === 4) sel = 5;
            else if (n === "left" && sel === 5) sel = 4;
            else if (n === "a") { if (sel < 4) { choice = sel; plan = null; } else if (sel === 4) setUp(); else { notNow = true; plan = null; } }
        }
        if (n === "x") { data.actWith("hearth-home-server", ["drives"], "Checked ✓"); }
        else if (n === "y") showUse = !showUse;
        else if (n === "menu") Quickshell.execDetached(["hearth-settings", "hs-drives"]);
        return true;
    }

    HomeFrame {
        anchors.fill: parent
        k: pg.k; host: pg.host; icon: "drive"; title: "Drives"
        sub: pg.pool ? "Pool “" + pg.pool.label + "” · " + pg.pool.count + " drive" + (pg.pool.count === 1 ? "" : "s") + " · " + pg.pool.kindText
                     : (data.v ? "No pool yet: plug in a drive and pick Safe copy to start one" : "Looking at your drives…")
        keys: [["A", "Select", "a"], ["X", "Check a drive now", "x"], ["Y", "What's using the space", "y"], ["☰", "Drive settings", "menu"]]
        onPressed: n => { if (!pg.key(n)) pg.close(); }
        corner: [ HomeChip { k: pg.k; size: 18; text: !pg.v.level ? "" : pg.v.level === "ok" ? "Healthy" : pg.v.level === "watch" ? "Watch" : "Failing"; tone: pg.v.level === "ok" ? "ok" : "warn" } ]

        RowLayout {
            anchors { left: parent.left; right: parent.right; top: parent.top }
            spacing: 18 * pg.k
            ColumnLayout {
                Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                HomeCard {
                    k: pg.k
                    label: pg.pool ? (pg.pool.label + " · " + pg.sizeOf(pg.pool.used) + " of " + pg.sizeOf(pg.pool.total) + " used").toUpperCase() : "THE POOL"
                    visible: !!pg.pool
                    HomeBar { k: pg.k; Layout.fillWidth: true; Layout.preferredHeight: 18 * pg.k; value: pg.pool ? pg.pool.used / Math.max(1, pg.pool.total) : 0 }
                    Flow {
                        Layout.fillWidth: true; Layout.topMargin: 12 * pg.k; Layout.bottomMargin: 4 * pg.k
                        spacing: 28 * pg.k
                        Repeater {
                            model: pg.v.usage || []
                            delegate: Row { required property var modelData; spacing: 6 * pg.k
                                Rectangle { width: 12 * pg.k; height: width; color: HomeLook.text; anchors.verticalCenter: parent.verticalCenter }
                                Text { text: modelData.name + " " + modelData.text; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 19 * pg.k } }
                        }
                        Text { text: pg.pool ? pg.sizeOf(pg.pool.free) + " free" : ""; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 19 * pg.k }
                    }
                }
                HomeCard {
                    k: pg.k; label: "THE DRIVES"
                    Flow {
                        Layout.fillWidth: true; Layout.bottomMargin: 4 * pg.k
                        spacing: 16 * pg.k
                        Repeater {
                            model: pg.v.drives || []
                            delegate: Rectangle {
                                required property var modelData
                                width: 230 * pg.k; height: dcol.implicitHeight + 32 * pg.k; radius: 14 * pg.k
                                color: HomeLook.card2; border.color: HomeLook.line; border.width: 1
                                ColumnLayout {
                                    id: dcol
                                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 * pg.k }
                                    spacing: 4 * pg.k
                                    Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 84 * pg.k; radius: 10 * pg.k
                                        gradient: Gradient { GradientStop { position: 0; color: "#3a3532" } GradientStop { position: 1; color: "#2a2624" } }
                                        Icon { anchors.centerIn: parent; name: "drive"; size: 30 * pg.k; color: Theme.text } }
                                    Text { Layout.topMargin: 8 * pg.k; text: modelData.title || "Drive"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 20 * pg.k; font.weight: Font.Bold }
                                    Text { Layout.fillWidth: true; text: modelData.name + " · " + modelData.sizeText; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k; elide: Text.ElideRight }
                                    RowLayout { Layout.topMargin: 6 * pg.k; spacing: 14 * pg.k
                                        HomeChip { k: pg.k; text: modelData.chip; tone: modelData.level === "ok" ? "ok" : modelData.level === "unknown" ? "n" : "warn" }
                                        Text { visible: modelData.temp !== null && modelData.temp !== undefined; text: modelData.temp + " °C"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k } }
                                }
                            }
                        }
                    }
                    Repeater {
                        model: pg.v.warnings || []
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true; Layout.topMargin: 16 * pg.k; Layout.bottomMargin: 4 * pg.k
                            implicitHeight: wt.implicitHeight + 24 * pg.k; radius: 10 * pg.k; color: HomeLook.warnBg
                            Text { id: wt; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 16 * pg.k }
                                text: "⚠ " + modelData; wrapMode: Text.WordWrap; color: HomeLook.warn; font.family: Theme.font; font.pixelSize: 18 * pg.k }
                        }
                    }
                    Text { visible: !(pg.v.drives || []).length; text: data.v ? "No drives checked yet: Hearth looks at them every night (X: check now)." : "…"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k }
                }
                HomeCard {
                    k: pg.k; label: "WHAT'S USING THE SPACE"; visible: pg.showUse
                    Repeater {
                        model: pg.v.usage || []
                        delegate: HomeLine { required property var modelData; required property int index; k: pg.k; first: index === 0; title: modelData.name
                            Text { text: modelData.text; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 19 * pg.k } }
                    }
                }
            }
            // Add a drive
            HomeCard {
                visible: pg.asking
                k: pg.k; label: "ADD A DRIVE"
                Layout.fillWidth: false; Layout.preferredWidth: 620 * pg.k; Layout.alignment: Qt.AlignTop
                Text { text: pg.nd ? "New drive found: " + pg.nd.name + " · " + pg.nd.sizeText : ""; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 24 * pg.k; font.weight: Font.Bold; Layout.fillWidth: true; elide: Text.ElideRight }
                Text { text: pg.nd ? "Empty" + (pg.nd.port ? " · plugged into " + pg.nd.port : "") : ""; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k; Layout.bottomMargin: 16 * pg.k }
                Repeater {
                    model: pg.uses
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true; Layout.bottomMargin: 12 * pg.k
                        implicitHeight: oc.implicitHeight + 28 * pg.k; radius: 12 * pg.k
                        color: HomeLook.card2; border.color: pg.choice === index || pg.sel === index ? HomeLook.accent : HomeLook.line
                        border.width: pg.sel === index ? 4 * pg.k : pg.choice === index ? 2 * pg.k : 1
                        ColumnLayout { id: oc; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 18 * pg.k } spacing: 2
                            Text { text: modelData[1]; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 20 * pg.k; font.weight: Font.Bold }
                            Text { Layout.fillWidth: true; text: pg.useLine(modelData[0]); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k; wrapMode: Text.WordWrap } }
                        MouseArea { anchors.fill: parent; onClicked: { pg.sel = index; pg.choice = index; pg.plan = null; } }
                    }
                }
                Text { Layout.fillWidth: true; Layout.topMargin: 6 * pg.k; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                    text: pg.plan ? "Press Set it up again to set up " + pg.plan.confirm + " as " + pg.plan.what + "." : "Nothing on a drive with files on it is ever wiped without asking twice, and showing what's on it." }
                RowLayout { Layout.topMargin: 14 * pg.k; Layout.bottomMargin: 4 * pg.k; spacing: 14 * pg.k
                    HomeButton { k: pg.k; primary: true; picked: pg.sel === 4; text: pg.plan ? "Yes, set it up" : "Set it up"; onClicked: { pg.sel = 4; pg.setUp(); } }
                    HomeButton { k: pg.k; picked: pg.sel === 5; text: "Not now"; onClicked: { pg.notNow = true; pg.plan = null; } } }
            }
        }
    }
}
