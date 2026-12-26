// Quick settings as each whole theme has them (docs/mockups/whole-themes: windows11-2-settings, mac-1-desktop,
// gnome-2-settings, kde-2-settings). Only the drawing: every control's state, press, list and slider are
// QuickAccess.qml's (`q`), so they're as real here (red flags 17 and 18), and Edit opens the same editor.
import QtQuick
import QtQuick.Layouts
import Quickshell
import "quick.js" as Q
import "quick-themes.js" as T

Item {
    id: th
    property var q: null
    readonly property string theme: Settings.theme
    readonly property bool win: theme === "windows11"
    readonly property bool mac: theme === "macos"
    readonly property bool gnome: theme === "gnome"
    readonly property bool kde: theme === "plasma"
    readonly property var set: T.setOf(theme)
    readonly property var tiles: T.tiles(theme, q ? q.themeIds : null)
    readonly property bool atTop: DeskState.barEdge !== "bottom" || DeskState.classicBar
    readonly property int pad: mac ? 13 : kde ? 13 : gnome ? 20 : 22
    // what Firebox blurs behind it
    readonly property var glassShapes: [{ item: sheet, radius: sheet.rad }].concat(win && media.has ? [{ item: mediaSheet, radius: mediaSheet.rad }] : [])
    function info(id) { return T.EXTRA[id] || Q.info(id) || { name: id, icon: "tune" }; }
    function lit(id) { return q.current === id; }
    // ---- Edit, in place: a minus on each button, drag them about, Add a control and Done along the foot
    readonly property bool arranging: !!q && q.arranging
    property var spots: []                     // the buttons as they're drawn now
    property string dragId: ""
    component Spot: Item {
        id: spot
        property string cid: ""
        anchors.fill: parent
        z: 5
        Component.onCompleted: th.spots = th.spots.concat([spot])
        Component.onDestruction: th.spots = th.spots.filter(x => x !== spot)
        Rectangle { visible: th.arranging && (th.dragId === spot.cid || th.q.lifted === spot.cid); anchors { fill: parent; margins: -4 } radius: 14; color: "transparent"; border.width: 2; border.color: Theme.accent }
        Rectangle {
            visible: th.arranging
            x: -7; y: -7; width: 22; height: 22; radius: 11; color: "white"; border.width: 1; border.color: "#30000000"
            Accessible.role: Accessible.Button; Accessible.name: "Take out " + th.info(spot.cid).name
            Rectangle { anchors.centerIn: parent; width: 9; height: 2; radius: 1; color: "#1c1c1e" }
        }
    }

    component Sheet: Rectangle {
        property real rad: th.gnome ? 34 : th.mac ? 20 : 9
        radius: rad
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, th.gnome ? 1 : Math.max(Theme.glassAlpha, 0.86))
        border.width: th.gnome ? 0 : 1; border.color: Theme.line
        MouseArea { anchors.fill: parent }
    }
    component Press: MouseArea {
        property string cid: ""
        hoverEnabled: true; cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: m => { if (m.button === Qt.RightButton) th.q.list(cid); else th.q.activate(cid); }
    }
    component Ring: Rectangle {
        property string cid: ""
        anchors { fill: parent; margins: -3 }
        color: "transparent"; radius: parent.radius + 3
        visible: th.lit(cid); border.width: 2; border.color: Theme.text
    }
    // a small icon button (the head and the foot)
    component IconBtn: Rectangle {
        id: ib
        property string cid: ""
        property bool round: false
        implicitWidth: round ? 42 : 34; implicitHeight: implicitWidth
        radius: round ? width / 2 : Theme.r(8)
        color: ima.containsMouse ? Theme.panel3 : round ? Theme.panel2 : "transparent"
        readonly property var words: ({ edit: ["Edit quick settings", "edit"], settings: ["Settings", "tune"], lock: ["Lock", "lock"], power: ["Power (sleep, restart, shut down)", "power"], capture: ["Capture", "cam"] })[cid] || [cid, "tune"]
        Accessible.role: Accessible.Button
        Accessible.name: words[0]
        Icon { anchors.centerIn: parent; name: ib.words[1]; size: 18; color: Theme.text }
        Ring { cid: ib.cid }
        Press { id: ima; anchors.fill: parent; cid: ib.cid }
    }
    // a slider: the thin line with a knob, or the Mac's thick bar
    component Slide: Item {
        id: sl
        property string cid: ""
        readonly property var st: th.q.stateOf(cid)
        readonly property bool can: !st.why
        readonly property real v: cid === "volume" ? (th.q.audio ? Math.min(1, th.q.audio.volume / Buttons.maxVolume) : 0) : Math.max(0, th.q.brightness) / 100
        readonly property int thick: th.mac ? 20 : th.gnome ? 6 : 4
        Layout.fillWidth: true
        implicitHeight: 24
        opacity: can ? 1 : 0.45
        Accessible.role: Accessible.Slider
        Accessible.name: th.info(cid).name + ", " + (st.d || "")
        function put(x) {
            const p = Math.max(0, Math.min(1, x / width));
            if (cid === "volume") th.q.setVolume(p * Buttons.maxVolume); else if (th.q.brightness >= 0) th.q.setBrightness(Math.round(p * 100));
        }
        Rectangle {
            id: track
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width; height: sl.thick; radius: height / 2; color: Theme.panel3
            Rectangle { width: Math.max(height, parent.width * sl.v); height: parent.height; radius: height / 2; color: Theme.accent; opacity: sl.cid === "volume" && th.q.audio && th.q.audio.muted ? 0.4 : 1 }
        }
        Rectangle {
            visible: !th.mac
            width: th.kde ? 17 : 20; height: width; radius: width / 2; color: "#ffffff"
            border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.25)
            x: Math.max(0, Math.min(parent.width - width, parent.width * sl.v - width / 2)); anchors.verticalCenter: parent.verticalCenter
        }
        Rectangle { anchors { fill: parent; margins: -4 } color: "transparent"; radius: 14; visible: th.lit(sl.cid); border.width: 2; border.color: Theme.text }
        MouseArea {
            anchors.fill: parent; anchors.topMargin: -6; anchors.bottomMargin: -6
            cursorShape: Qt.PointingHandCursor
            onPressed: m => sl.can ? sl.put(m.x) : SettingsNav.toast(sl.st.why)
            onPositionChanged: m => { if (pressed && sl.can) sl.put(m.x); }
            onWheel: w => th.q.adjust(sl.cid, w.angleDelta.y > 0 ? 1 : -1)
        }
    }
    component SlideRow: RowLayout {
        id: sr
        property string cid: ""
        Layout.fillWidth: true
        spacing: 14
        Icon {
            name: sr.cid === "brightness" ? "sun" : th.q.audio && th.q.audio.muted ? "vol-mute" : "vol"; size: 19; color: Theme.text
            MouseArea { anchors { fill: parent; margins: -8 } cursorShape: Qt.PointingHandCursor; onClicked: th.q.activate(sr.cid) }
        }
        Slide { cid: sr.cid }
        Text { visible: th.kde; Layout.preferredWidth: 42; text: th.q.stateOf(sr.cid).why ? "—" : Math.round((sr.cid === "volume" ? (th.q.audio ? th.q.audio.volume * 100 : 0) : th.q.brightness)) + "%"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
        Icon {   // its list: which speakers, the screen's page
            visible: th.win && sr.cid === "volume" || th.gnome && sr.cid === "volume"
            name: "chev"; size: 15; color: Theme.text
            MouseArea { anchors { fill: parent; margins: -8 } cursorShape: Qt.PointingHandCursor; onClicked: th.q.list(sr.cid) }
        }
    }

    // ------------------------------------------------------------------ each theme's own tile
    component WinTile: ColumnLayout {
        id: wt
        property string cid: ""
        readonly property var st: th.q.stateOf(cid)
        spacing: 8
        opacity: st.why ? 0.5 : 1
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 50; radius: Theme.r(6)
            color: wt.st.lit ? (wma.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent) : wma.containsMouse ? Theme.panel3 : Theme.panel2
            border.width: wt.st.lit ? 0 : 1; border.color: Theme.line
            Accessible.role: Accessible.Button
            Accessible.name: th.info(wt.cid).name + ", " + (wt.st.d || "")
            Icon { anchors.centerIn: parent; name: th.info(wt.cid).icon; size: 20; color: wt.st.lit ? Theme.accentInk : Theme.text }
            Spot { cid: wt.cid }
            Ring { cid: wt.cid }
            Press { id: wma; anchors.fill: parent; cid: wt.cid }
        }
        Text {
            Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: wt.cid === "wifi" && th.q.wifiSsid ? th.q.wifiSsid : wt.cid === "performance" ? "Power mode" : th.info(wt.cid).name
            color: Theme.text; font.family: Theme.font; font.pixelSize: 13
        }
    }
    component KdeTile: Rectangle {
        id: kt
        property string cid: ""
        readonly property var st: th.q.stateOf(cid)
        implicitHeight: 70; radius: Theme.r(5)
        opacity: st.why ? 0.5 : 1
        color: st.lit ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, kma.containsMouse ? 0.34 : 0.24) : kma.containsMouse ? Theme.panel3 : "transparent"
        Accessible.role: Accessible.Button
        Accessible.name: th.info(cid).name + ", " + (st.d || "")
        Column {
            anchors.centerIn: parent; width: parent.width - 8; spacing: 7
            Icon { anchors.horizontalCenter: parent.horizontalCenter; name: th.info(kt.cid).icon; size: 23; color: Theme.text }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: kt.cid === "wifi" ? "Networks" : th.info(kt.cid).name; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
        }
        Spot { cid: kt.cid }
        Ring { cid: kt.cid }
        Press { id: kma; anchors.fill: parent; cid: kt.cid }
    }
    component GnomePill: Rectangle {
        id: gp
        property string cid: ""
        readonly property var st: th.q.stateOf(cid)
        readonly property color ink: st.lit ? Theme.accentInk : Theme.text
        readonly property bool more: !!(Q.info(cid) || {}).list
        implicitHeight: 56; radius: 28
        opacity: st.why ? 0.5 : 1
        color: st.lit ? (gma.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent) : gma.containsMouse ? Theme.panel3 : Theme.panel2
        Accessible.role: Accessible.Button
        Accessible.name: th.info(cid).name + ", " + (st.d || "")
        Press { id: gma; anchors { fill: parent; rightMargin: gp.more ? 40 : 0 } cid: gp.cid }
        RowLayout {
            anchors { fill: parent; leftMargin: 18; rightMargin: gp.more ? 46 : 14 }
            spacing: 13
            Icon { name: th.info(gp.cid).icon; size: 20; color: gp.ink }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: gp.cid === "performance" ? "Power mode" : gp.cid === "dark" ? "Dark style" : th.info(gp.cid).name; color: gp.ink; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.Bold }
                Text { Layout.fillWidth: true; visible: text !== "" && text !== "On" && text !== "Off"; elide: Text.ElideRight; text: gp.st.d || ""; color: gp.ink; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
        Item {
            visible: gp.more
            anchors { right: parent.right; top: parent.top; bottom: parent.bottom } width: 40
            Rectangle { width: 1; height: parent.height; color: Qt.rgba(0, 0, 0, 0.2) }
            Icon { anchors.centerIn: parent; name: "chev"; size: 15; color: gp.ink }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: th.q.list(gp.cid) }
        }
        Spot { cid: gp.cid }
        Ring { cid: gp.cid }
    }
    component MacRow: Item {
        id: mr
        property string cid: ""
        readonly property var st: th.q.stateOf(cid)
        implicitHeight: 38
        opacity: st.why ? 0.5 : 1
        Accessible.role: Accessible.Button
        Accessible.name: th.info(cid).name + ", " + (st.d || "")
        RowLayout {
            anchors.fill: parent
            spacing: 11
            Rectangle {
                implicitWidth: 34; implicitHeight: 34; radius: 17
                color: mr.st.lit ? Theme.accent : Theme.panel3
                Icon { anchors.centerIn: parent; name: th.info(mr.cid).icon; size: 17; color: mr.st.lit ? Theme.accentInk : Theme.text }
                Ring { cid: mr.cid }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: mr.cid === "quiet" ? "Focus" : th.info(mr.cid).name; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: mr.st.d || ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
        Press { anchors.fill: parent; cid: mr.cid }
        Spot { cid: mr.cid }
    }
    component MacCard: Rectangle {
        radius: 13; color: Theme.tile
        Layout.fillWidth: true
    }

    // ------------------------------------------------------------------ what's playing: over the Windows 11 style's sheet, else in it
    Sheet {
        id: mediaSheet
        visible: th.win && media.has
        width: sheet.width; height: 88
        x: sheet.x; y: th.atTop ? sheet.y + sheet.height + 12 : sheet.y - height - 12
    }
    QuickMedia {
        id: media
        z: 1
        parent: th.win ? mediaSheet : mediaSpot
        anchors.fill: parent
        anchors.margins: th.win ? 8 : 0
        focused: th.lit("media")
        color: th.win ? "transparent" : Theme.tile
    }

    Rectangle { visible: th.arranging; anchors { fill: sheet; margins: -6 } radius: sheet.radius + 6; color: "transparent"; border.width: 3; border.color: Theme.accent }
    Sheet {
        id: sheet
        width: Math.min(th.width - 24, th.kde ? 420 : th.gnome ? 424 : th.mac ? 348 : 358)
        height: Math.min(th.height - DeskState.topInset - DeskState.bottomInset - 24, col.implicitHeight + th.pad * 2)
        x: DeskState.barEdge === "left" ? DeskState.leftInset + 12 : th.width - width - 12 - DeskState.rightInset
        y: th.atTop ? DeskState.topInset + 10 : th.height - DeskState.bottomInset - height - 12
        Flickable {
            anchors { fill: parent; margins: th.pad }
            contentHeight: col.implicitHeight
            interactive: contentHeight > height + 1 && th.dragId === ""
            clip: contentHeight > height + 1
            // Edit: one place takes every press on the buttons (they're drawn again as they make room, so it can't be theirs)
            MouseArea {
                z: 9
                width: parent.width; height: col.implicitHeight
                enabled: th.arranging; visible: enabled
                preventStealing: th.dragId !== ""
                cursorShape: th.dragId !== "" ? Qt.ClosedHandCursor : Qt.ArrowCursor
                function under(x, y, grow) { return th.spots.find(p => { const q = mapToItem(p, x, y); return p.visible && q.x >= -grow && q.y >= -grow && q.x <= p.width && q.y <= p.height; }) || null; }
                onPressed: m => {
                    const p = under(m.x, m.y, 9);
                    if (!p) { m.accepted = false; return; }
                    const q = mapToItem(p, m.x, m.y);
                    if (q.x < 17 && q.y < 17) { th.q.tileOut(p.cid); return; }
                    th.dragId = p.cid;
                }
                onPositionChanged: m => {
                    if (th.dragId === "") return;
                    const p = under(m.x, m.y, 0);
                    if (p && p.cid !== th.dragId) th.q.tileTo(th.dragId, th.tiles.indexOf(p.cid));
                }
                onReleased: th.dragId = ""
                onCanceled: th.dragId = ""
            }
            ColumnLayout {
                id: col
                width: parent.width
                spacing: th.mac ? 11 : th.gnome ? 18 : th.kde ? 14 : 22

                // ---- the head: GNOME's battery and round buttons, KDE's title
                RowLayout {
                    visible: th.gnome || th.kde
                    Layout.fillWidth: true
                    spacing: 10
                    Text { visible: th.kde; text: "Status and notifications"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                    Rectangle {
                        visible: th.gnome && th.q.hasBatt
                        implicitWidth: gb.implicitWidth + 32; implicitHeight: 42; radius: 21; color: Theme.panel2
                        Row { id: gb; anchors.centerIn: parent; spacing: 9; Icon { anchors.verticalCenter: parent.verticalCenter; name: "batt"; size: 20; color: Theme.text } Text { anchors.verticalCenter: parent.verticalCenter; text: th.q.battLine; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.Bold } }
                    }
                    Item { Layout.fillWidth: true }
                    Repeater { model: th.set.head; delegate: IconBtn { required property string modelData; cid: modelData; round: th.gnome } }
                }
                Rectangle { visible: th.kde; Layout.fillWidth: true; Layout.leftMargin: -th.pad; Layout.rightMargin: -th.pad; implicitHeight: 1; color: Theme.line }

                // ---- GNOME: the sliders first
                ColumnLayout {
                    visible: th.gnome
                    Layout.fillWidth: true
                    spacing: 16
                    Repeater { model: th.gnome ? th.set.sliders : []; delegate: SlideRow { required property string modelData; cid: modelData } }
                }

                // ---- the tiles
                GridLayout {
                    visible: !th.mac
                    Layout.fillWidth: true
                    columns: th.set.cols
                    columnSpacing: th.kde ? 8 : 12; rowSpacing: th.win ? 16 : th.kde ? 8 : 12
                    uniformCellWidths: true
                    Repeater { model: th.win ? th.tiles : []; delegate: WinTile { required property string modelData; cid: modelData; Layout.fillWidth: true; Layout.preferredWidth: 1 } }
                    Repeater { model: th.gnome ? th.tiles : []; delegate: GnomePill { required property string modelData; cid: modelData; Layout.fillWidth: true; Layout.preferredWidth: 1 } }
                    Repeater { model: th.kde ? th.tiles : []; delegate: KdeTile { required property string modelData; cid: modelData; Layout.fillWidth: true; Layout.preferredWidth: 1 } }
                }
                RowLayout {
                    visible: th.mac
                    Layout.fillWidth: true
                    spacing: 11
                    MacCard {
                        Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
                        implicitHeight: mleft.implicitHeight + 22
                        ColumnLayout {
                            id: mleft
                            anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 12 }
                            spacing: 8
                            Repeater { model: th.mac ? th.tiles.slice(0, 3) : []; delegate: MacRow { required property string modelData; cid: modelData; Layout.fillWidth: true } }
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.alignment: Qt.AlignTop
                        spacing: 11
                        Repeater {
                            model: th.mac ? th.tiles.slice(3) : []
                            delegate: MacCard { required property string modelData; implicitHeight: 70; MacRow { cid: parent.modelData; anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: 12 } } }
                        }
                    }
                }

                // ---- the sliders
                ColumnLayout {
                    visible: !th.gnome
                    Layout.fillWidth: true
                    spacing: th.mac ? 11 : th.kde ? 10 : 16
                    Repeater { model: th.gnome || th.mac ? [] : th.set.sliders; delegate: SlideRow { required property string modelData; cid: modelData } }
                    Repeater {
                        model: th.mac ? th.set.sliders : []
                        delegate: MacCard {
                            id: mc
                            required property string modelData
                            implicitHeight: 74
                            ColumnLayout {
                                anchors { fill: parent; margins: 12 }
                                spacing: 4
                                Text { text: mc.modelData === "volume" ? "Sound" : "Display"; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                                SlideRow { cid: mc.modelData }
                            }
                        }
                    }
                }
                Item { id: mediaSpot; visible: !th.win && media.has; Layout.fillWidth: true; implicitHeight: 64 }

                // ---- the foot: the battery, Edit and Settings
                Rectangle { visible: th.win; Layout.fillWidth: true; Layout.leftMargin: -th.pad; Layout.rightMargin: -th.pad; Layout.bottomMargin: -12; implicitHeight: 1; color: Theme.line }
                RowLayout {
                    visible: th.set.foot.length > 0 && !th.arranging
                    Layout.fillWidth: true
                    Layout.bottomMargin: th.win ? -12 : 0
                    Icon { visible: th.win && th.q.hasBatt; name: "batt"; size: 18; color: Theme.text }
                    Text { visible: th.win && th.q.hasBatt; text: th.q.battLine; color: Theme.text; font.family: Theme.font; font.pixelSize: 13 }
                    Item { Layout.fillWidth: true }
                    Repeater { model: th.set.foot; delegate: IconBtn { required property string modelData; cid: modelData } }
                }
                RowLayout {
                    visible: th.arranging
                    Layout.fillWidth: true
                    Rectangle {
                        id: addB
                        implicitWidth: addR.implicitWidth + 20; implicitHeight: 32; radius: Theme.r(8); color: addMa.containsMouse ? Theme.panel3 : "transparent"
                        Accessible.role: Accessible.Button; Accessible.name: "Add a control"
                        Row { id: addR; anchors.centerIn: parent; spacing: 10
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: "plus"; size: 17; color: Theme.text }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: "Add a control"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold } }
                        Ring { cid: "addone" }
                        MouseArea { id: addMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: th.q.addTile(addB) }
                    }
                    Item { Layout.fillWidth: true }
                    Rectangle {
                        implicitWidth: 70; implicitHeight: 31; radius: Theme.r(9); color: Theme.accent
                        Accessible.role: Accessible.Button; Accessible.name: "Done"
                        Text { anchors.centerIn: parent; text: "Done"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                        Ring { cid: "edit" }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: th.q.activate("edit") }
                    }
                }
            }
        }
    }
}
