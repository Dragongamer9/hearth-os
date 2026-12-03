// Server mode › Server apps (board 2 of docs/mockups/home-server, checklist docs/mockups/checklists/home-server.md):
// home-server apps that install with one press. The kinds along the top (All, Yours, Media, Photos, Files, Smart home,
// Games, Downloads, Tools; LB / RB), the apps as cards (a coloured letter, Running / Update / Get, one line on what it
// does), and the picked one's panel: its size and memory, what Hearth will set up, Get (or Open: its address as a code
// for your phone) and More about it. The list is hearth-server-apps' (the Hearth Store's list joined to the built-in
// one); Hearth's own services that are server apps too (Jellyfin, Sunshine, AdGuard Home) come from the dashboard.
// Keys: arrows pick, A Get or open, X Settings for this app, Y Search, LB RB Kinds, B back.
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: pg
    property real k: 1
    property string host: ""
    property var tiles: []            // the dashboard's tiles (Jellyfin's, Sunshine's and AdGuard Home's state)
    signal close()
    signal said(string text, bool bad)
    signal dashAct(var args, string ok)
    HomeData { id: data; page: "apps"; live: pg.visible; onSaid: (t, b) => pg.said(t, b) }

    property int kind: 0              // 0 All, 1 Yours, then the kinds
    property int sel: 0
    property bool more: false
    property bool searching: false
    property string query: ""
    property string code: ""          // the picked app's address as a QR (Open)
    property bool askSure: false
    readonly property var v: data.v || ({})
    readonly property var kinds: [{ id: "all", name: "All" }, { id: "yours", name: "Yours" }].concat(v.kinds || [])
    function tileOf(id) { return (pg.tiles || []).find(t => t.id === id) || null; }
    // Hearth's own services, as cards beside the catalog's
    readonly property var natives: {
        const out = [];
        const add = (id, tid, name, cat, card, color, size) => {
            const t = tileOf(tid);
            const on = !!t && t.state !== "off";
            out.push({ id: id, native: tid, name: name, cat: cat, card: card, color: color, size: size, installed: on, on: on,
                       running: !!t && (t.state === "running" || t.state === "warn"), update: false, desc: card, memory: "",
                       will: "Hearth will: turn on " + name + " for your home network and Tailscale (not the internet), and keep it updated with Hearth.",
                       addresses: [] });
        };
        add("jellyfin", "media", "Jellyfin", "media", "Your films and shows on every TV and phone", "#7b3fd8", "about 400 MB");
        add("sunshine", "remote", "Sunshine", "games", "Stream games from this PC", "#d8632a", "about 100 MB");
        add("adguard", "ads", "AdGuard Home", "tools", "Ads blocked on the whole Wi-Fi", "#4a9a68", "about 100 MB");
        return out;
    }
    readonly property var all: {
        const a = (v.apps || []).slice();
        const order = ["jellyfin", "immich", "nextcloud", "homeassistant", "sunshine", "adguard", "paperless", "vaultwarden", "minecraft", "qbittorrent", "navidrome", "uptimekuma"];
        const list = natives.concat(a);
        list.sort((x, y) => { const i = order.indexOf(x.id), j = order.indexOf(y.id); return (i < 0 ? 99 : i) - (j < 0 ? 99 : j); });
        return list;
    }
    readonly property var shown: {
        const kd = kinds[kind] ? kinds[kind].id : "all";
        const q = query.toLowerCase();
        return all.filter(a => (kd === "all" || (kd === "yours" ? a.installed : a.cat === kd))
                               && (q === "" || (a.name + " " + (a.card || "") + " " + (a.desc || "")).toLowerCase().indexOf(q) >= 0));
    }
    readonly property var cur: shown[Math.min(sel, shown.length - 1)] || null
    readonly property int yours: all.filter(a => a.installed).length
    readonly property int runningCount: all.filter(a => a.running).length
    onKindChanged: { sel = 0; more = false; code = ""; }
    onSelChanged: { more = false; code = ""; askSure = false; }
    onVisibleChanged: if (!visible) { searching = false; code = ""; }

    function chipOf(a) {
        if (a.installing) return [(a.progress || 0) + "%", "n"];
        if (a.update) return ["Update", "a"];
        if (a.running) return ["Running", "ok"];
        if (a.installed && a.native) return ["Off", "n"];
        if (a.installed) return [a.on ? "Starting" : "Off", "n"];
        return ["Get", "get"];
    }
    function sizeLine(a) {
        const bits = [];
        if (a.size) bits.push(a.size.charAt(0).toUpperCase() + a.size.slice(1));
        if (a.memory) bits.push("uses " + a.memory.replace(/g$/, " GB").replace(/m$/, " MB") + " memory");
        const from = a.images && a.images.length ? a.images[0].split("/").slice(-1)[0].split(":")[0] : "";
        if (from && from.toLowerCase() !== a.name.toLowerCase().replace(/ /g, "")) bits.push("from " + (a.id === "paperless" ? "Paperless-ngx" : from));
        return bits.join(" · ");
    }
    // A: Get it (install and turn on), Update, Open (its address as a code), or turn on one that's off.
    function enter() {
        const a = cur;
        if (!a) return;
        if (a.native) {
            if (a.running) return;
            if (a.native === "ads") return pg.dashAct(["dns", "ads", "on"], "Ad blocker on ✓");
            if (a.native === "media") return data.actWith("hearth-home-server", ["app-install", "jellyfin"], "Getting Jellyfin…");
            return Quickshell.execDetached(["hearth-settings", "hs-services"]);
        }
        if (a.installing) return;
        if (a.update) return data.actWith("hearth-server-apps", ["update", a.id], "Updating " + a.name + "…");
        if (!a.installed) return data.actWith("hearth-server-apps", ["get", a.id], "Getting " + a.name + "… it turns on when it's downloaded");
        if (!a.on) return data.actWith("hearth-server-apps", ["set", a.id, "on", "on"], a.name + " on ✓");
        data.act(["app-code", a.id]);
        codeRead.running = true;
    }
    Timer { id: codeRead; interval: 900; onTriggered: pg.code = "file://" + (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/hearth-server-home/app-code.png?" + Date.now() }
    function settingsFor() { Quickshell.execDetached(["hearth-settings", "hs-apps"]); pg.said("Opening its settings…", false); }
    readonly property int cols: 6
    function key(n) {
        if (searching) {
            if (n === "b") { searching = false; query = ""; return true; }
            if (n === "a" || n === "down") { searching = false; return true; }
            return true;
        }
        if (n === "b") { if (code !== "" || more) { code = ""; more = false; return true; } return false; }
        if (n === "left") sel = Math.max(0, sel - 1);
        else if (n === "right") sel = Math.min(shown.length - 1, sel + 1);
        else if (n === "up") sel = Math.max(0, sel - cols);
        else if (n === "down") sel = Math.min(shown.length - 1, sel + cols);
        else if (n === "lb") kind = (kind + kinds.length - 1) % kinds.length;
        else if (n === "rb") kind = (kind + 1) % kinds.length;
        else if (n === "a") enter();
        else if (n === "x") settingsFor();
        else if (n === "y") { searching = true; search.forceActiveFocus(); }
        else if (n === "menu") settingsFor();
        return true;
    }

    HomeFrame {
        anchors.fill: parent
        k: pg.k; host: pg.host; icon: "grid"; title: "Server apps"
        sub: pg.runningCount + " running on this PC · each in its own container · their settings backed up every night"
        keys: [["A", "Get or open", "a"], ["X", "Settings for this app", "x"], ["Y", "Search", "y"], ["LB RB", "Kinds", "rb"]]
        onPressed: n => { if (!pg.key(n)) pg.close(); }
        corner: [
            Rectangle {
                implicitWidth: sr.implicitWidth + 40 * pg.k; implicitHeight: 42 * pg.k; radius: 10 * pg.k
                color: HomeLook.neutralBg; border.width: pg.searching ? 2 : 0; border.color: HomeLook.accent
                Row { id: sr; anchors.centerIn: parent; spacing: 8 * pg.k
                    Icon { name: "search"; size: 16 * pg.k; color: Theme.text; anchors.verticalCenter: parent.verticalCenter }
                    Text { visible: !pg.searching; text: pg.query !== "" ? pg.query : "Search apps"; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 18 * pg.k; font.weight: Font.DemiBold }
                    TextInput { id: search; visible: pg.searching; width: 220 * pg.k; text: pg.query; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 18 * pg.k
                        onTextChanged: { pg.query = text; pg.sel = 0; } Keys.onEscapePressed: pg.key("b"); Keys.onReturnPressed: pg.key("a") } }
                MouseArea { anchors.fill: parent; enabled: !pg.searching; onClicked: pg.key("y") }
            }
        ]

        ColumnLayout {
            anchors.fill: parent
            spacing: 18 * pg.k
            // the kinds
            Row {
                spacing: 14 * pg.k
                Repeater {
                    model: pg.kinds
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        readonly property bool on: pg.kind === index
                        implicitWidth: kt.implicitWidth + 32 * pg.k; implicitHeight: 32 * pg.k; radius: 6 * pg.k
                        color: on ? HomeLook.accentBg : HomeLook.neutralBg
                        Text { id: kt; anchors.centerIn: parent; font.family: Theme.font; font.pixelSize: 18 * pg.k
                            color: parent.on ? HomeLook.accent : HomeLook.muted
                            text: modelData.name + (index === 0 ? " · " + pg.all.length : index === 1 ? " · " + pg.yours : "") }
                        MouseArea { anchors.fill: parent; onClicked: pg.kind = index }
                    }
                }
            }
            // the apps (two rows show; the picked one is always in view)
            Flickable {
                id: fl
                Layout.fillWidth: true
                Layout.preferredHeight: 2 * 184 * pg.k + 18 * pg.k + 8 * pg.k
                clip: true
                contentHeight: grid.implicitHeight + 8 * pg.k
                interactive: true
                readonly property real gap: 18 * pg.k
                readonly property real cw: (width - 8 * pg.k - gap * (pg.cols - 1)) / pg.cols
                function follow() { const r = Math.floor(pg.sel / pg.cols), y = r * (184 * pg.k + gap); if (y < contentY) contentY = y; else if (y + 184 * pg.k > contentY + height) contentY = y + 184 * pg.k - height + 8 * pg.k; }
                Connections { target: pg; function onSelChanged() { fl.follow(); } }
                Grid {
                    id: grid
                    x: 4 * pg.k; y: 4 * pg.k
                    columns: pg.cols; columnSpacing: fl.gap; rowSpacing: fl.gap
                    Repeater {
                        model: pg.shown
                        delegate: Rectangle {
                            id: card
                            required property var modelData
                            required property int index
                            readonly property var ch: pg.chipOf(modelData)
                            width: fl.cw; height: 184 * pg.k; radius: 16 * pg.k
                            color: HomeLook.card; border.color: HomeLook.line; border.width: 1
                            Rectangle { anchors.fill: parent; anchors.margins: -4 * pg.k; visible: pg.sel === card.index; color: "transparent"; border.color: HomeLook.accent; border.width: 4 * pg.k; radius: 19 * pg.k }
                            ColumnLayout {
                                anchors { fill: parent; margins: 18 * pg.k }
                                spacing: 10 * pg.k
                                RowLayout {
                                    Rectangle { implicitWidth: 56 * pg.k; implicitHeight: 56 * pg.k; radius: 14 * pg.k; color: card.modelData.color || "#6e6e6e"
                                        Text { anchors.centerIn: parent; text: (card.modelData.name || "?").charAt(0).toUpperCase(); color: "#ffffff"; font.family: Theme.font; font.pixelSize: 22 * pg.k; font.weight: Font.Black } }
                                    Item { Layout.fillWidth: true }
                                    Rectangle {
                                        visible: card.ch[1] === "get"
                                        implicitWidth: gt.implicitWidth + 28 * pg.k; implicitHeight: gt.implicitHeight + 12 * pg.k; radius: 8 * pg.k; color: HomeLook.accent
                                        Text { id: gt; anchors.centerIn: parent; text: "Get"; color: HomeLook.accentInk; font.family: Theme.font; font.pixelSize: 17 * pg.k; font.weight: Font.DemiBold }
                                    }
                                    HomeChip { visible: card.ch[1] !== "get"; k: pg.k; text: card.ch[0]; tone: card.ch[1] }
                                }
                                Text { Layout.fillWidth: true; text: card.modelData.name; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 22 * pg.k; font.weight: Font.Bold; elide: Text.ElideRight }
                                Text { Layout.fillWidth: true; Layout.fillHeight: true; text: card.modelData.card || card.modelData.desc || ""; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight }
                            }
                            MouseArea { anchors.fill: parent; onClicked: { if (pg.sel === card.index) pg.enter(); else pg.sel = card.index; } }
                        }
                    }
                }
            }
            Text { visible: !pg.shown.length; text: data.v ? (pg.query !== "" ? "No app matches “" + pg.query + "”." : "Nothing here yet.") : (data.error || "Looking at your apps…"); color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 19 * pg.k }
            Item { Layout.fillHeight: true }
        }
        // the picked app's panel
        Rectangle {
            visible: !!pg.cur
            anchors { right: parent.right; bottom: parent.bottom }
            width: 560 * pg.k
            height: pc.implicitHeight + 44 * pg.k
            radius: 16 * pg.k; color: HomeLook.card; border.color: HomeLook.line; border.width: 1
            ColumnLayout {
                id: pc
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 24 * pg.k; topMargin: 22 * pg.k }
                spacing: 14 * pg.k
                RowLayout {
                    spacing: 14 * pg.k
                    Rectangle { implicitWidth: 64 * pg.k; implicitHeight: 64 * pg.k; radius: 16 * pg.k; color: pg.cur ? pg.cur.color || "#6e6e6e" : "transparent"
                        Text { anchors.centerIn: parent; text: pg.cur ? pg.cur.name.charAt(0).toUpperCase() : ""; color: "#ffffff"; font.family: Theme.font; font.pixelSize: 26 * pg.k; font.weight: Font.Black } }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Text { text: pg.cur ? pg.cur.name : ""; color: HomeLook.text; font.family: Theme.font; font.pixelSize: 24 * pg.k; font.weight: Font.Bold }
                        Text { Layout.fillWidth: true; text: pg.cur ? pg.sizeLine(pg.cur) : ""; color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 17 * pg.k; wrapMode: Text.WordWrap }
                    }
                }
                Text {
                    Layout.fillWidth: true; wrapMode: Text.WordWrap; textFormat: Text.StyledText; lineHeight: 1.15
                    color: HomeLook.muted; font.family: Theme.font; font.pixelSize: 18 * pg.k
                    text: !pg.cur ? "" : pg.more ? pg.cur.desc : pg.cur.installed && pg.cur.addresses && pg.cur.addresses.length
                          ? "Its address: <b><font color='#f1ece6'>" + pg.cur.addresses[0] + "</font></b>" + (pg.cur.autoPassword ? "<br>Sign in with your name; its password is in Settings for this app." : "")
                          : (pg.cur.will || "").replace(/<b>/g, "<b><font color='#f1ece6'>").replace(/<\/b>/g, "</font></b>")
                }
                Image { visible: pg.code !== ""; source: pg.code; Layout.preferredWidth: 180 * pg.k; Layout.preferredHeight: 180 * pg.k; fillMode: Image.PreserveAspectFit; smooth: false; cache: false }
                Text { visible: !!pg.cur && !!pg.cur.error && !pg.cur.installed; Layout.fillWidth: true; wrapMode: Text.WordWrap; text: pg.cur ? "Didn't install: " + (pg.cur.error || "") : ""; color: HomeLook.warn; font.family: Theme.font; font.pixelSize: 16 * pg.k }
                RowLayout {
                    spacing: 14 * pg.k
                    HomeButton {
                        k: pg.k; primary: true
                        text: !pg.cur ? "" : pg.cur.installing ? "Getting it… " + (pg.cur.progress || 0) + "%" : pg.cur.update ? "Update " + pg.cur.name
                              : pg.cur.running ? (pg.cur.native ? "Running" : "Open") : pg.cur.installed ? "Turn on" : "Get " + pg.cur.name
                        onClicked: pg.enter()
                    }
                    HomeButton { k: pg.k; text: pg.more ? "Less" : "More about it"; onClicked: pg.more = !pg.more }
                }
            }
        }
    }
}
