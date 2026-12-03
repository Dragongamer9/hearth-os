// Server mode › Photo backup (board 4 of docs/mockups/home-server): every new photo and video on your phones comes to
// this PC by itself (Immich, a server app). Phones (each one's last backup, how many today, Backing up), Add phone (a
// code the Immich app scans: this PC's Immich address on Tailscale), Today (the newest pictures, from Immich's own
// previews), From iCloud (Hearth's iCloud mover: its copy's progress) and Keep safe. Counts come from Immich's own
// database (hearth-server-home view photos); nothing here changes your photos. Keys: arrows pick, A Select, X Add a
// phone, Y Open Immich (its address as a code), ☰ Settings, B back.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: pg
    property real k: 1
    property string host: ""
    signal close()
    signal said(string text, bool bad)
    signal openApps()
    HomeData { id: data; page: "photos"; live: pg.visible; onSaid: (t, b) => pg.said(t, b) }
    readonly property var v: data.v || ({})
    property int sel: 0               // the phones, then Add phone, then the Keep safe switches
    property string code: ""
    property string codeTitle: ""
    readonly property var phones: v.phones || []
    readonly property var ic: v.icloudApp || ({})
    readonly property var safe: [["secondCopy", "A second copy on Hearth Storage"], ["freeUp", "Free up space on the phone after backup"], ["videos", "Videos too"]]
    readonly property int rows: phones.length + 1 + safe.length
    onVisibleChanged: { code = ""; sel = 0; }
    function n(x) { return (x || 0).toLocaleString(Qt.locale("en_US"), "f", 0); }
    function showCode(cmd, title) { codeTitle = title; data.act([cmd]); codeRead.restart(); }
    Timer { id: codeRead; interval: 900; onTriggered: pg.code = "file://" + (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-server-home/phone-code.png?" + Date.now() }
    function safeOn(id) { return id === "secondCopy" ? !!pg.v.secondCopy : !!(pg.v.phoneSettings || {})[id]; }
    function toggleSafe(id) {
        if (id === "secondCopy") data.act(["set", "secondCopy", pg.v.secondCopy ? "off" : "on"], "Saved ✓");
        else pg.said("That one is the Immich app's own setting on each phone: Settings › Backup in the Immich app.", false);
    }
    function key(n) {
        if (n === "b") { if (code !== "") { code = ""; return true; } return false; }
        if (n === "up") sel = Math.max(0, sel - 1);
        else if (n === "down") sel = Math.min(rows - 1, sel + 1);
        else if (n === "a") {
            if (sel === phones.length) showCode("phone-code", "Scan this in the Immich app (Server URL)");
            else if (sel > phones.length) toggleSafe(safe[sel - phones.length - 1][0]);
        }
        else if (n === "x") showCode("phone-code", "Scan this in the Immich app (Server URL)");
        else if (n === "y") showCode("phone-code", "Immich's address: open it on your phone or PC");
        else if (n === "menu") Quickshell.execDetached(["hearth-settings", "hs-apps"]);
        return true;
    }

    HomeFrame {
        anchors.fill: parent
        k: pg.k; host: pg.host; icon: "image"; title: "Photo backup"
        sub: !data.v ? "Looking at Immich…" : !pg.v.installed ? "Immich isn't here yet: Get it in Server apps, then add your phones"
             : !pg.v.running ? "Immich is off: turn it on in Server apps"
             : "Immich · " + pg.n(pg.v.photos) + " photos and " + pg.n(pg.v.videos) + " videos" + (pg.v.bytesText ? " · " + pg.v.bytesText + " on the Drives pool" : "")
        keys: [["A", "Select", "a"], ["X", "Add a phone", "x"], ["Y", "Open Immich", "y"], ["☰", "Settings", "menu"]]
        onPressed: n => { if (!pg.key(n)) pg.close(); }
        corner: [ HomeChip { k: pg.k; size: 18; text: pg.v.running ? "Up to date" : pg.v.installed ? "Off" : ""; tone: pg.v.running ? "ok" : "n" } ]

        RowLayout {
            anchors { left: parent.left; right: parent.right; top: parent.top }
            spacing: 18 * pg.k
            ColumnLayout {
                Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                HomeCard {
                    k: pg.k; label: "PHONES"
                    Repeater {
                        model: pg.phones
                        delegate: HomeLine {
                            required property var modelData
                            required property int index
                            k: pg.k; first: index === 0; picked: pg.sel === index
                            title: modelData.name
                            sub: (modelData.lastText ? "Last backup " + modelData.lastText : "No backup yet") + " · " + modelData.today + " today"
                            onClicked: pg.sel = index
                            HomeChip { k: pg.k; text: modelData.backing ? "Backing up" : "Not lately"; tone: modelData.backing ? "ok" : "n" }
                            HomeSwitch { k: pg.k; on: modelData.backing; onToggled: pg.said("A phone's backup is turned on or off in the Immich app on that phone.", false) }
                        }
                    }
                    HomeLine {
                        k: pg.k; first: !pg.phones.length; picked: pg.sel === pg.phones.length
                        title: pg.phones.length ? "Another phone or tablet" : "Your phone"
                        sub: "Not set up · scan the code in the Immich app"
                        onClicked: pg.showCode("phone-code", "Scan this in the Immich app (Server URL)")
                        HomeButton { k: pg.k; text: "Add phone"; onClicked: pg.showCode("phone-code", "Scan this in the Immich app (Server URL)") }
                    }
                }
                HomeCard {
                    k: pg.k; label: "TODAY"
                    visible: pg.v.running
                    Grid {
                        Layout.fillWidth: true
                        columns: 8; spacing: 10 * pg.k
                        readonly property real cw: (parent.width - 7 * 10 * pg.k) / 8
                        Repeater {
                            model: 8
                            delegate: Rectangle {
                                required property int index
                                width: parent.cw; height: 120 * pg.k; radius: 8 * pg.k; clip: true
                                color: ["#4b5d8a", "#3e6a4a", "#7a4b7a", "#8a6a3e", "#3e5a8a", "#8a4b4b", "#5a7a3e", "#4b4b8a"][index]
                                opacity: (pg.v.today || [])[index] ? 1 : 0.35
                                Image { anchors.fill: parent; source: (pg.v.today || [])[index] ? "file://" + pg.v.today[index] : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 320 }
                            }
                        }
                    }
                    Text { Layout.topMargin: 12 * pg.k; Layout.bottomMargin: 4 * pg.k; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                        text: pg.n(pg.v.todayCount) + " new · faces and places found by the AI on this PC, nothing leaves home" }
                }
            }
            ColumnLayout {
                Layout.fillWidth: false; Layout.preferredWidth: 620 * pg.k; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                HomeCard {
                    k: pg.k; label: pg.code !== "" ? "ADD A PHONE" : "FROM ICLOUD"
                    visible: pg.code !== ""
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: pg.codeTitle; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 20 * pg.k; font.weight: Font.Bold }
                    Image { source: pg.code; Layout.preferredWidth: 220 * pg.k; Layout.preferredHeight: 220 * pg.k; Layout.topMargin: 10 * pg.k; Layout.bottomMargin: 6 * pg.k; fillMode: Image.PreserveAspectFit; smooth: false; cache: false }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "The phone needs Tailscale on with your account (Away from home › Add a device)."; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 16 * pg.k; Layout.bottomMargin: 4 * pg.k }
                }
                HomeCard {
                    k: pg.k; label: "FROM ICLOUD"
                    Text { text: "Bring your iCloud photos home"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 22 * pg.k; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                        text: "A one-time copy of everything in iCloud Photos, then new ones keep coming (Hearth's iCloud mover)" }
                    HomeBar { k: pg.k; Layout.fillWidth: true; Layout.topMargin: 14 * pg.k; value: pg.v.icloud ? pg.v.icloud.copied / Math.max(1, pg.v.icloud.total) : 0 }
                    Text { Layout.topMargin: 8 * pg.k; Layout.bottomMargin: 4 * pg.k; Layout.fillWidth: true; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                        text: pg.v.icloud && pg.v.icloud.signIn ? "Sign in to Apple on its own page: " + pg.v.icloud.address + " (your password and code go to it, never through Hearth)"
                            : pg.v.icloud && pg.v.icloud.total ? pg.n(pg.v.icloud.copied) + " of " + pg.n(pg.v.icloud.total) + " copied" + (pg.v.icloud.left ? " · about " + pg.v.icloud.left + " left" : "")
                            : pg.v.icloud ? "Starting…"
                            : pg.ic.installing ? "Getting the iCloud mover… " + pg.ic.progress + "%"
                            : pg.ic.error ? pg.ic.error
                            : "Not started yet" }
                    // Not started: your Apple ID (its email), then Bring them home (the iCloud mover, one press)
                    RowLayout {
                        visible: !pg.v.icloud && !pg.ic.installing
                        Layout.fillWidth: true; Layout.topMargin: 6 * pg.k; Layout.bottomMargin: 4 * pg.k; spacing: 12 * pg.k
                        Rectangle { visible: (pg.ic.needs || []).length > 0; Layout.fillWidth: true; implicitHeight: 42 * pg.k; radius: 8 * pg.k; color: HomeLook.card2; border.color: HomeLook.line
                            TextInput { id: appleId; anchors { fill: parent; margins: 10 * pg.k } color: HomeLook.text; font.family: Theme.font; font.pixelSize: 17 * pg.k; inputMethodHints: Qt.ImhEmailCharactersOnly }
                            Text { anchors { left: parent.left; verticalCenter: parent.verticalCenter; leftMargin: 10 * pg.k } visible: appleId.text === ""; text: "Your Apple ID (email)"; color: HomeLook.dim; font.family: Theme.font; font.pixelSize: 17 * pg.k } }
                        HomeButton { k: pg.k; primary: true; text: pg.ic.installed ? "Bring them home" : "Get the iCloud mover"
                            onClicked: data.act(["icloud-start"], pg.ic.installed ? "The iCloud mover is on ✓: sign in to Apple on its page" : "Getting the iCloud mover… it starts when it's downloaded", appleId.text) }
                    }
                }
                HomeCard {
                    k: pg.k; label: "KEEP SAFE"
                    Repeater {
                        model: pg.safe
                        delegate: HomeLine {
                            required property var modelData
                            required property int index
                            k: pg.k; first: index === 0; title: modelData[1]
                            picked: pg.sel === pg.phones.length + 1 + index
                            onClicked: { pg.sel = pg.phones.length + 1 + index; pg.toggleSafe(modelData[0]); }
                            HomeSwitch { k: pg.k; on: pg.safeOn(modelData[0]); onToggled: pg.toggleSafe(modelData[0]) }
                        }
                    }
                }
            }
        }
    }
}
