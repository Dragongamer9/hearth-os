// The dashboard the bar rises into (board 2 of docs/mockups/mantel-rise and android-style): Edit, restart, settings and power,
// your phone, headphones, the clock, music, volume and brightness, the weather, today and tomorrow, and how hard the PC is
// working. Drawn at its size on the board (1200 x 744) and scaled to the bar's. Each press leads somewhere; what can't be
// read or done here says so. Keys and controller: arrows move, Enter presses, ← → change a slider, Esc closes.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "rise.js" as R

Item {
    id: d
    property var live: null
    property var bar: null
    readonly property real f: Math.min(width / 1200, height / 744)
    function go(page) { bar.hide(); bar.settingsRequested(page); }
    function run(cmd) { bar.hide(); Quickshell.execDetached(cmd); }
    function calendar() { const e = AppEntries.byId("hearth-calendar") || AppEntries.byId("hearth-calendar.desktop"); bar.hide(); if (e) e.execute(); else SettingsNav.toast("Get Hearth Calendar in the Hearth Store to add plans"); }
    function app(id, missing) { const e = AppEntries.byId(id) || AppEntries.byId(id + ".desktop"); bar.hide(); if (e) e.execute(); else SettingsNav.toast(missing); }

    // ---- moving with the keys or a controller: by where things are on the board
    readonly property var stops: [
        { id: "edit", x: 60, y: 35 }, { id: "restart", x: 190, y: 35 }, { id: "settings", x: 60, y: 113 }, { id: "power", x: 190, y: 113 }, { id: "phone", x: 126, y: 195 }, { id: "clock", x: 126, y: 460 },
        { id: "head", x: 407, y: 74 }, { id: "back", x: 330, y: 660 }, { id: "play", x: 400, y: 660 }, { id: "next", x: 500, y: 660 },
        { id: "volume", x: 850, y: 32 }, { id: "bright", x: 850, y: 100 }, { id: "weather", x: 705, y: 280 }, { id: "add", x: 1090, y: 180 }, { id: "plans", x: 1000, y: 300 },
        { id: "cpu", x: 630, y: 580 }, { id: "memory", x: 780, y: 580 }, { id: "drive", x: 930, y: 580 }, { id: "gpu", x: 1080, y: 580 }]
    property string at: ""
    readonly property bool ring: at !== ""
    function step(dx, dy) {
        const c = stops.find(s => s.id === at);
        if (!c) { at = "volume"; return; }
        if (dx && (at === "volume" || at === "bright")) { slide(at, dx * 0.05); return; }
        let best = null, bd = 1e9;
        for (const s of stops) {
            const ax = (s.x - c.x) * dx + (s.y - c.y) * dy, off = Math.abs(dx ? s.y - c.y : s.x - c.x);
            if (s === c || ax < 12) continue;
            const v = ax + off * 2.2; if (v < bd) { bd = v; best = s; }
        }
        if (best) at = best.id;
    }
    function slide(id, by) { if (id === "volume") { if (live.audio) live.setVolume(Math.max(0, Math.min(1, live.audio.volume / Buttons.maxVolume + by))); } else if (live.brightness >= 0) live.setBrightness(live.brightness / 100 + by); }
    function press(id) {
        switch (id) {
        case "edit": bar.hide(); if (SettingsNav.riseLook) SettingsNav.riseLook.open("bar"); else bar.settingsRequested("themes"); break;
        case "restart": case "power": bar.hide(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "power", "menu"]); break;
        case "settings": go(""); break;
        case "phone": if (SettingsNav.side) SettingsNav.side.open("phone"); else go("phone"); break;
        case "clock": bar.hide(); bar.calendarRequested(); break;
        case "head": go("bluetooth"); break;
        case "play": if (live.player && live.player.canTogglePlaying) live.player.togglePlaying(); break;
        case "next": if (live.player && live.player.canGoNext) live.player.next(); break;
        case "back": if (live.player && live.player.canGoPrevious) live.player.previous(); break;
        case "weather": app("hearth-weather", "Get Hearth Weather in the Hearth Store"); break;
        case "add": case "plans": calendar(); break;
        case "cpu": case "memory": case "gpu": case "drive": bar.hide(); Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "tasks", "tab", id === "drive" ? "performance:disk" : "performance:" + id]); break;
        }
    }
    focus: true
    Keys.onPressed: e => {
        const k = { [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0], [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1] }[e.key];
        if (k) { step(k[0], k[1]); e.accepted = true; }
        else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { if (at !== "") press(at); e.accepted = true; }
        else if (e.key === Qt.Key_Tab) { const i = stops.findIndex(s => s.id === at); at = stops[(i + 1) % stops.length].id; e.accepted = true; }
        else if (e.key === Qt.Key_Escape) { bar.hide(); e.accepted = true; }
    }
    Connections { target: d.bar; function onOpenChanged() { if (d.bar.open) { d.at = ""; d.forceActiveFocus(); } } }
    onBarChanged: if (bar && bar.open) forceActiveFocus()

    component Card: Item {
        id: card
        property string stop: ""
        property bool quiet: false       // nothing to press
        default property alias content: inner.data
        RiseFill { anchors.fill: parent; radius: Rise.r(Rise.android ? 30 : 26); kind: "k"; over: ca.containsMouse && !card.quiet }
        Rectangle { visible: d.at === card.stop && card.stop !== ""; anchors { fill: parent; margins: -3 } radius: 30; color: "transparent"; border.width: 2; border.color: Rise.tx }
        MouseArea { id: ca; anchors.fill: parent; enabled: !card.quiet && card.stop !== ""; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: d.press(card.stop) }
        Item { id: inner; anchors.fill: parent }
    }

    Item {
        id: board
        width: 1148; height: 700
        x: (d.width - width * d.f) / 2; y: 26 * d.f
        transformOrigin: Item.TopLeft; scale: d.f

        // ---------------------------------------------------------- the first column
        Grid {
            columns: 2; spacing: 10
            Repeater {
                model: [["edit", "edit", "Edit the bar"], ["restart", "restart", "Restart"], ["settings", "tune", "Settings"], ["power", "power", "Power"]]
                delegate: RiseButton { required property var modelData; width: 121; size: 69; icon: modelData[1]; tip: modelData[2]; focused: d.at === modelData[0]; onClicked: d.press(modelData[0]) }
            }
        }
        Card {
            stop: "phone"; y: 162; width: 252; height: 68
            RowLayout {
                anchors { fill: parent; leftMargin: 11; rightMargin: 16 } spacing: 13
                RiseIcon { tile: "q"; shape: "round"; size: 46; name: "phone" }
                ColumnLayout { spacing: 0; Layout.fillWidth: true
                    RiseText { Layout.fillWidth: true; text: d.live && d.live.phone ? d.live.phone.name : "Your phone"; font.pixelSize: 16; font.weight: Font.Bold }
                    RiseText { Layout.fillWidth: true; quiet: true; font.pixelSize: 15; text: !d.live || !d.live.phoneAsked ? "Looking for it" : d.live.phone ? (d.live.pct(d.live.phone.battery) >= 0 ? d.live.pct(d.live.phone.battery) + "%" : "Connected") : "Not connected" } }
                RiseIcon { name: "chev"; size: 18 }
            }
        }
        Card {
            stop: "clock"; y: 244; width: 252; height: 456
            RiseClock { anchors.centerIn: parent; size: 196; scale: Rise.android ? 1.02 : 1.06 }
        }

        // ---------------------------------------------------------- the second
        Card {
            stop: "head"; x: 266; width: 282; height: 148
            RiseIcon { x: 20; y: 18; tile: "t"; petals: 7; size: 54; name: "headphones" }
            RiseText { anchors { left: parent.left; leftMargin: 20; right: big.left; bottom: parent.bottom; bottomMargin: 20 } font.weight: Font.DemiBold; text: d.live && d.live.headphones ? d.live.headphones.name : "No headphones" }
            RiseText { id: big; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } visible: !!d.live && !!d.live.headphones; text: d.live && d.live.headphones ? d.live.headphones.pct + "%" : ""; face: "digits"; font.pixelSize: 58 }
        }
        Card {
            quiet: true; x: 266; y: 162; width: 282; height: 538
            RiseArt { x: (parent.width - size) / 2; y: 22; size: 226; player: d.live ? d.live.player : null }
            Column {
                anchors { left: parent.left; right: parent.right; margins: 18 } y: 286; spacing: 4
                RiseText { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: d.live && d.live.song !== "" ? d.live.song : "Nothing playing"; font.pixelSize: 23; font.weight: Font.Bold }
                RiseText { width: parent.width; horizontalAlignment: Text.AlignHCenter; quiet: true; text: d.live && d.live.song !== "" ? d.live.who : "Play something and it shows here"; wrapMode: d.live && d.live.song !== "" ? Text.NoWrap : Text.Wrap }
            }
            RiseProgress { visible: !!d.live && d.live.played >= 0; song: true; x: 28; y: 392; width: parent.width - 56; value: d.live ? d.live.played : 0 }
            RowLayout {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 22 } spacing: 10
                readonly property var p: d.live ? d.live.player : null
                RiseButton { size: 58; icon: "back"; tip: "The song before"; focused: d.at === "back"; why: parent.p && parent.p.canGoPrevious ? "" : "nothing before this"; onClicked: d.press("back") }
                RiseButton { Layout.fillWidth: true; size: 58; kind: "on"; icon: parent.p && parent.p.isPlaying ? "pause" : "play"; tip: "Play or pause"; focused: d.at === "play"; why: parent.p && parent.p.canTogglePlaying ? "" : "nothing is playing"; onClicked: d.press("play") }
                RiseButton { size: 58; icon: "forward"; tip: "The next song"; focused: d.at === "next"; why: parent.p && parent.p.canGoNext ? "" : "nothing after this"; onClicked: d.press("next") }
            }
        }

        // ---------------------------------------------------------- the third
        RiseSlider { x: 562; y: 6; width: 586; icon: d.live && d.live.audio && !d.live.audio.muted ? "vol" : "vol-mute"; label: "Volume"; focused: d.at === "volume"
            value: d.live && d.live.audio && !d.live.audio.muted ? d.live.audio.volume / Buttons.maxVolume : 0; why: d.live && d.live.audio ? "" : "no speakers found"; onMoved: v => d.live.setVolume(v) }
        RiseSlider { id: bright; x: 562; y: 74; width: 586; icon: "sun"; label: "Brightness"; focused: d.at === "bright"
            value: d.live && d.live.brightness >= 0 ? d.live.brightness / 100 : 0; why: d.live && d.live.brightness >= 0 ? "" : "set on the screen itself"; onMoved: v => d.live.setBrightness(v)
            RiseText { visible: bright.why !== ""; anchors.centerIn: parent; text: "This screen's brightness is set on the screen itself"; font.pixelSize: 15 } }
        Card {
            id: sky
            stop: "weather"; x: 562; y: 146; width: 286; height: 268
            readonly property var w: d.live ? d.live.weather : ({})
            RiseText { x: 24; y: 20; width: 170; text: sky.w.text || "The weather"; font.weight: Font.Bold }
            RiseText { x: 24; y: 40; text: String(sky.w.temp || "–").replace(/[FC]$/, ""); face: "digits"; font.pixelSize: 62 }
            RiseIcon { anchors { right: parent.right; rightMargin: 24; top: parent.top; topMargin: 20 } tile: "on"; petals: 9; size: 62; name: d.live ? d.live.sky : "sun" }
            Column {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 24; bottomMargin: 18 } spacing: 7
                RiseText { visible: !sky.w.temp; width: parent.width; wrapMode: Text.Wrap; quiet: true; font.pixelSize: 15; text: "Pick a place in Hearth Weather and it shows here" }
                Repeater {
                    model: (sky.w.days || []).slice(1, 4)
                    delegate: RowLayout { required property var modelData; width: parent.width
                        RiseText { text: String(modelData.day || "").slice(0, 3); Layout.preferredWidth: 46 }
                        RiseIcon { name: /rain|shower|drizzle/i.test(modelData.text || "") ? "rain" : /snow/i.test(modelData.text || "") ? "snow" : /cloud|fog/i.test(modelData.text || "") ? "cloud" : "sun"; size: 21 }
                        Item { Layout.fillWidth: true }
                        RiseText { text: String(modelData.hi || "").replace(/[FC]$/, ""); font.weight: Font.Bold }
                        RiseText { text: String(modelData.lo || "").replace(/[FC]$/, ""); quiet: true; Layout.preferredWidth: 38; horizontalAlignment: Text.AlignRight } }
                }
            }
        }
        Card {
            id: plans
            stop: "plans"; x: 862; y: 146; width: 286; height: 268
            readonly property var today: d.live ? d.live.plans(0) : []
            readonly property var tomorrow: d.live ? d.live.plans(1) : []
            component Plan: Item {
                id: pl
                property var e: null
                property string none: ""
                property string kind: "q"
                width: 242; height: 62
                RiseFill { visible: !!pl.e; anchors.fill: parent; radius: Rise.android ? 20 : 16; kind: pl.kind }
                Column { visible: !!pl.e; anchors { left: parent.left; right: parent.right; leftMargin: 16; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    RiseText { width: parent.width; text: pl.e ? pl.e.title || "A plan" : ""; font.pixelSize: 16; font.weight: Font.Bold; color: pl.kind === "t" && !Rise.android ? Rise.t : Rise.tx }
                    RiseText { width: parent.width; text: pl.e && d.live ? d.live.when(pl.e) : ""; font.pixelSize: 15; color: pl.kind === "t" && !Rise.android ? Rise.t : Rise.tx } }
                RiseText { visible: !pl.e; anchors.verticalCenter: parent.verticalCenter; text: pl.none; quiet: true }
            }
            RiseText { x: 22; y: 22; text: "Today"; face: "wide"; font.pixelSize: 20 }
            RiseButton { anchors { right: parent.right; rightMargin: 20 } y: 16; size: 38; icon: "plus"; tip: "Add a plan"; focused: d.at === "add"; onClicked: d.press("add") }
            Plan { x: 22; y: 62; e: plans.today[0] || null; none: "Nothing planned"; kind: "t" }
            RiseText { x: 22; y: 138; text: "Tomorrow"; face: "wide"; font.pixelSize: 20 }
            Plan { x: 22; y: 176; e: plans.tomorrow[0] || null; none: "Nothing planned" }
        }
        Repeater {
            model: [["cpu", "CPU", "cpu"], ["memory", "Memory", "drive"], ["drive", "Drive", "folder"], ["gpu", "Graphics", "pad"]]
            delegate: RiseMeter {
                required property var modelData
                required property int index
                x: 562 + index * 150; y: 428; width: 136; height: 272
                label: modelData[1]; icon: modelData[2]; second: index === 2
                value: !d.live ? -1 : d.live[modelData[0]]
                onPressed: d.press(modelData[0])
                Rectangle { visible: d.at === parent.modelData[0]; anchors { fill: parent; margins: -3 } radius: 30; color: "transparent"; border.width: 2; border.color: Rise.tx }
            }
        }
    }
}
