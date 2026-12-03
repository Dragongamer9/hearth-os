// Server mode › Sharing (board 5 of docs/mockups/home-server): shared folders for your home (Windows, Macs, TVs; on
// your home Wi-Fi and Tailscale), links for anyone else (an end date, a most-downloads, a password, "can upload too";
// for anyone, anywhere once Links for anyone is on: Tailscale Funnel, links only), the drop zone, and the locked
// folder (a locked Briefcase: encrypted on the drives, opens only with your password, locks again by itself after 15
// minutes and when the PC sleeps). Everything goes through hearth-server-home (the home server's own shares and
// links, hearth-briefcase for the lock). Keys: arrows pick, A Select, X New link, Y Lock or unlock, ☰ Settings, B back.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: pg
    property real k: 1
    property string host: ""
    signal close()
    signal said(string text, bool bad)
    HomeData { id: data; page: "sharing"; live: pg.visible; onSaid: (t, b) => { pg.said(t, b); if (!b) { pg.typing = ""; pg.pw = ""; } } }
    readonly property var v: data.v || ({})
    readonly property var shares: v.shares || []
    readonly property var links: v.links || []
    readonly property var lk: v.locked || ({})
    property int sel: 0               // the shares, then the links, then the locked folder
    property string typing: ""        // "unlock" | "setup" | "link"
    property string pw: ""
    property var draft: ({ path: "", for: "", days: 7, max: 0, upload: false })
    readonly property int rows: shares.length + links.length + 1
    onVisibleChanged: { typing = ""; pw = ""; }
    function copy(url) { Quickshell.execDetached(["sh", "-c", "printf %s \"$1\" | wl-copy", "sh", url]); pg.said("Copied ✓", false); }
    function lockOrUnlock() {
        if (!lk.made) { typing = "setup"; pwBox.forceActiveFocus(); return; }
        if (lk.open) data.act(["lock"], "Locked ✓");
        else { typing = "unlock"; pwBox.forceActiveFocus(); }
    }
    function newLink() {
        const s = shares[Math.min(sel, shares.length - 1)];
        if (!s) return pg.said("Share a folder first (Settings › Home server › Shared folders)", true);
        draft = { path: s.path || "", name: s.name, for: "", days: 7, max: 0, upload: false };
        typing = "link"; forBox.forceActiveFocus();
    }
    function makeLink() {
        data.act(["link-new"], "Link made ✓ (Copy it from the list)", JSON.stringify({ path: draft.path, for: forBox.text, days: draft.days, max: draft.max, upload: draft.upload, password: pw }));
    }
    function enter() {
        if (sel < shares.length) { const s = shares[sel]; data.act(["share", s.id, s.on ? "off" : "on"], s.name + (s.on ? " isn't shared now" : " is shared ✓")); }
        else if (sel < shares.length + links.length) copy(links[sel - shares.length].url);
        else lockOrUnlock();
    }
    function key(n) {
        if (typing !== "") { if (n === "b") { typing = ""; pw = ""; } return true; }
        if (n === "b") return false;
        if (n === "up") sel = Math.max(0, sel - 1);
        else if (n === "down") sel = Math.min(rows - 1, sel + 1);
        else if (n === "a") enter();
        else if (n === "x") newLink();
        else if (n === "y") lockOrUnlock();
        else if (n === "menu") Quickshell.execDetached(["hearth-settings", "hs-files"]);
        return true;
    }

    HomeFrame {
        anchors.fill: parent
        k: pg.k; host: pg.host; icon: "share"; title: "Sharing"
        sub: !data.v ? "Looking at your shares…" : (pg.v.counts.shares + " shared folder" + (pg.v.counts.shares === 1 ? "" : "s") + " · " + pg.v.counts.links + " link" + (pg.v.counts.links === 1 ? "" : "s") + " · " + pg.v.counts.locked + " locked folder")
        keys: [["A", "Select", "a"], ["X", "New link", "x"], ["Y", "Lock or unlock", "y"], ["☰", "Settings", "menu"]]
        onPressed: n => { if (!pg.key(n)) pg.close(); }
        corner: [ HomeButton { k: pg.k; primary: true; text: "+ New link"; onClicked: pg.newLink() } ]

        RowLayout {
            anchors { left: parent.left; right: parent.right; top: parent.top }
            spacing: 18 * pg.k
            ColumnLayout {
                Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                HomeCard {
                    k: pg.k; label: "SHARED FOLDERS · ON YOUR HOME WI-FI AND TAILSCALE"
                    Repeater {
                        model: pg.shares
                        delegate: HomeLine {
                            required property var modelData
                            required property int index
                            k: pg.k; first: index === 0; icon: "folder"; picked: pg.sel === index
                            title: modelData.name; sub: modelData.line
                            onClicked: pg.sel = index
                            HomeChip { k: pg.k; text: modelData.chip; tone: "n" }
                            HomeSwitch { k: pg.k; on: modelData.on; onToggled: { pg.sel = index; pg.enter(); } }
                        }
                    }
                    Text { visible: !pg.shares.length; Layout.bottomMargin: 4 * pg.k; text: "Nothing is shared yet: Settings › Home server › Shared folders."; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k }
                }
                HomeCard {
                    k: pg.k; label: "LINKS · FOR ANYONE, ANYWHERE"
                    Repeater {
                        model: pg.links
                        delegate: HomeLine {
                            required property var modelData
                            required property int index
                            k: pg.k; first: index === 0; icon: "link"; picked: pg.sel === pg.shares.length + index
                            title: modelData.name; sub: modelData.urlText + " · " + modelData.line
                            onClicked: pg.sel = pg.shares.length + index
                            HomeChip { k: pg.k; text: modelData.chip; tone: "a" }
                            HomeButton { k: pg.k; text: "Copy"; size: 17; onClicked: pg.copy(modelData.url) }
                        }
                    }
                    Text { visible: !pg.links.length; Layout.bottomMargin: 4 * pg.k; text: "No links yet: X makes one for the picked folder."; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k }
                    Text { visible: !!data.v && !pg.v["public"]; Layout.topMargin: 8 * pg.k; Layout.bottomMargin: 4 * pg.k; Layout.fillWidth: true; wrapMode: Text.WordWrap
                        text: "These links work at home and on Tailscale. For anyone, anywhere: Settings › Home server › Files & links › Links for anyone."
                        color: HomeLook.dim; font.family: Theme.font; font.pixelSize: 16 * pg.k }
                }
            }
            ColumnLayout {
                Layout.fillWidth: false; Layout.preferredWidth: 620 * pg.k; Layout.alignment: Qt.AlignTop
                spacing: 18 * pg.k
                // New link (X): who it's for, how long, the most downloads, can upload too, a password
                HomeCard {
                    k: pg.k; label: "NEW LINK · " + (pg.draft.name || "").toUpperCase(); visible: pg.typing === "link"
                    RowLayout { Layout.fillWidth: true; spacing: 12 * pg.k
                        Text { text: "For"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k }
                        Rectangle { Layout.fillWidth: true; implicitHeight: 40 * pg.k; radius: 8 * pg.k; color: HomeLook.card2; border.color: HomeLook.line
                            TextInput { id: forBox; anchors { fill: parent; margins: 8 * pg.k } color: HomeLook.text; font.family: Theme.font; font.pixelSize: 18 * pg.k; Keys.onReturnPressed: pwBox.forceActiveFocus() } } }
                    Flow { Layout.fillWidth: true; Layout.topMargin: 12 * pg.k; spacing: 10 * pg.k
                        Repeater { model: [[1, "1 day"], [7, "7 days"], [30, "30 days"], [0, "No end date"]]
                            delegate: HomeButton { required property var modelData; k: pg.k; size: 16; text: modelData[1]; primary: pg.draft.days === modelData[0]
                                onClicked: pg.draft = Object.assign({}, pg.draft, { days: modelData[0] }) } }
                        HomeButton { k: pg.k; size: 16; text: pg.draft.max ? "Ends after " + pg.draft.max + " downloads" : "No download limit"; primary: !!pg.draft.max
                            onClicked: pg.draft = Object.assign({}, pg.draft, { max: pg.draft.max === 0 ? 20 : pg.draft.max === 20 ? 100 : 0 }) }
                        HomeButton { k: pg.k; size: 16; text: "Can upload too"; primary: pg.draft.upload; onClicked: pg.draft = Object.assign({}, pg.draft, { upload: !pg.draft.upload }) } }
                    Text { Layout.topMargin: 12 * pg.k; text: "Password (optional, 6 or more)"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k }
                    HomeButton { Layout.topMargin: 12 * pg.k; Layout.bottomMargin: 4 * pg.k; k: pg.k; primary: true; text: "Make the link"; onClicked: pg.makeLink() }
                }
                // the drop zone
                Rectangle {
                    Layout.fillWidth: true; implicitHeight: 180 * pg.k; radius: 16 * pg.k
                    color: Qt.rgba(1, 0.54, 0.24, 0.04)
                    border.color: HomeLook.accent; border.width: 2 * pg.k
                    Column { anchors.centerIn: parent; spacing: 6 * pg.k
                        Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "share"; size: 40 * pg.k; color: Theme.text }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "Drop files here"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 24 * pg.k; font.weight: Font.Bold }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: "or on any shared folder · from this PC, your phone, or a link's page"; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k } }
                    DropArea {
                        anchors.fill: parent
                        onDropped: d => {
                            const s = pg.shares[Math.min(pg.sel, pg.shares.length - 1)];
                            if (!s || !d.hasUrls) return;
                            Quickshell.execDetached(["sh", "-c", "for f in \"$@\"; do cp -n -- \"${f#file://}\" \"$0\"/; done", s.path].concat(d.urls.map(u => decodeURIComponent(u.toString()))));
                            pg.said("Copied into " + s.name + " ✓", false);
                        }
                    }
                }
                HomeCard {
                    k: pg.k; label: "LOCKED FOLDER"
                    Rectangle { visible: pg.sel === pg.rows - 1; Layout.fillWidth: true; Layout.preferredHeight: 3 * pg.k; color: HomeLook.accent; radius: 2 }
                    RowLayout { Layout.fillWidth: true; spacing: 14 * pg.k
                        Icon { name: "lock"; size: 32 * pg.k; color: Theme.accent }
                        ColumnLayout { Layout.fillWidth: true; spacing: 1
                            Text { text: pg.lk.name || "Private"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 22 * pg.k; font.weight: Font.Bold }
                            Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                                text: !pg.lk.made ? "Not made yet · Y makes it with a password of yours" : pg.lk.open ? "Open now · locks again by itself" : "Locked · opens with your password · encrypted on the drives" } }
                        HomeButton { k: pg.k; text: !pg.lk.made ? "Make it" : pg.lk.open ? "Lock" : "Unlock"; onClicked: pg.lockOrUnlock() } }
                    Rectangle { visible: pg.typing === "unlock" || pg.typing === "setup" || pg.typing === "link"; Layout.fillWidth: true; Layout.topMargin: 12 * pg.k; implicitHeight: 44 * pg.k; radius: 8 * pg.k; color: HomeLook.card2; border.color: HomeLook.accent
                        TextInput { id: pwBox; anchors { fill: parent; margins: 10 * pg.k } echoMode: TextInput.Password; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 18 * pg.k
                            onTextChanged: pg.pw = text
                            Keys.onReturnPressed: { if (pg.typing === "unlock") data.act(["unlock"], "Unlocked ✓", text); else if (pg.typing === "setup") data.act(["locked-setup"], "Locked folder made ✓", text); else pg.makeLink(); text = ""; }
                            Keys.onEscapePressed: { pg.typing = ""; text = ""; } }
                        Text { anchors { left: parent.left; verticalCenter: parent.verticalCenter; leftMargin: 10 * pg.k } visible: pwBox.text === ""; color: HomeLook.dim; font.family: Theme.font; font.pixelSize: 17 * pg.k
                            text: pg.typing === "link" ? "The link's password (Enter makes the link)" : pg.typing === "setup" ? "A password for it (Enter)" : "Your password (Enter)" } }
                    Text { Layout.fillWidth: true; Layout.topMargin: 14 * pg.k; Layout.bottomMargin: 4 * pg.k; wrapMode: Text.WordWrap; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k
                        text: "Locks again by itself after " + (pg.lk.minutes || 15) + " minutes, and when this PC sleeps.\nWithout your password nobody can read it, not even from the drives." }
                }
            }
        }
    }
}
