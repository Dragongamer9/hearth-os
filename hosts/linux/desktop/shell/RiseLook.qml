// "Look", the settings of the new Hearth look and the Android style (board 10 of docs/mockups/mantel-rise and android-style, and
// docs/mockups/whole-themes/android-1-yours): the real desktop at the top, changing as you change it, and pages down the
// left: Colors, Bar and dashboard, Wallpaper, Widgets, Lock screen, Icons and fonts, Sounds. The Android style has the rest of
// its own list too (Quick, Pop-ups, Services, Open the look file). Every change is kept at once in desktop.json, like Settings'.
//   quickshell ipc -p <shell folder> call riselook open [page] | close
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "rise.js" as R

Scope {
    id: rk
    property bool shown: false
    property string page: "bar"
    property string words: ""
    readonly property var pages: [
        { id: "colors", t: "Colors", icon: "contrast", w: "light dark wallpaper accent mix see-through apps terminal" },
        { id: "bar", t: "Bar and dashboard", icon: "display", w: "height corners hide top bottom left right clock dashboard swell point press roundness shapes motion" },
        { id: "wall", t: "Wallpaper", icon: "image", w: "background picture slideshow" },
        { id: "widgets", t: "Widgets", icon: "folder", w: "desktop blocks" },
        { id: "lock", t: "Lock screen", icon: "lock", w: "stays on clock" },
        { id: "icons", t: "Icons and fonts", icon: "store", w: "type letters" },
        { id: "sounds", t: "Sounds", icon: "vol", w: "chime quiet" },
        { id: "routines", t: "Routines", icon: "bolt", w: "automatic by itself when battery headphones game time" }]
        .concat(Rise.android ? [{ id: "quick", t: "Quick settings", icon: "bolt", w: "tiles wifi" }, { id: "popups", t: "Pop-ups", icon: "bell", w: "notifications do not disturb" }, { id: "services", t: "Services", icon: "share", w: "weather calendar phone" }] : [])
    readonly property var found: pages.filter(p => words === "" || (p.t + " " + p.w).toLowerCase().indexOf(words.toLowerCase()) >= 0)
    function open(p) { if (p && pages.some(x => x.id === p)) page = p; if (Rise.on) shown = true; else SettingsNav.openPage("themes"); }
    IpcHandler { target: "riselook"; function open(page: string): void { rk.open(page); } function close(): void { rk.shown = false; } function state(): string { return JSON.stringify({ shown: rk.shown, page: rk.page }); } }
    Component.onCompleted: SettingsNav.riseLook = rk

    component Head: RiseText { face: "wide"; font.pixelSize: 21; Layout.fillWidth: true }
    component Say: RiseText { quiet: true; font.pixelSize: 15; wrapMode: Text.WordWrap; elide: Text.ElideNone; Layout.fillWidth: true }
    component Panel: Item {
        id: pn
        default property alias content: col.data
        property alias gap: col.spacing
        Layout.fillWidth: true
        implicitHeight: col.implicitHeight + 40
        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
        ColumnLayout { id: col; anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20; leftMargin: 22; rightMargin: 22 } spacing: 14 }
    }
    // One of a few, side by side; the picked one in the main color
    component Pick: Flow {
        id: pk
        property var options: []         // [value, words, icon]
        property var value
        signal picked(var v)
        spacing: 8
        Layout.fillWidth: true
        Repeater { model: pk.options; delegate: RiseButton { required property var modelData; size: 44; pixels: 16; text: modelData[1]; icon: modelData[2] || (pk.value === modelData[0] ? "check" : ""); kind: pk.value === modelData[0] ? "on" : "q"; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: pk.picked(modelData[0]); Keys.onSpacePressed: pk.picked(modelData[0]); onClicked: pk.picked(modelData[0]) } }
    }
    component Toggle: RowLayout {
        id: tg
        property string text: ""
        property string sub: ""
        property bool on: false
        signal flipped(bool v)
        spacing: 16
        Layout.fillWidth: true
        ColumnLayout { spacing: 1; Layout.fillWidth: true; RiseText { text: tg.text; font.weight: Font.DemiBold; Layout.fillWidth: true } Say { visible: tg.sub !== ""; text: tg.sub } }
        RiseSwitch { on: tg.on; tip: tg.text; onFlipped: v => tg.flipped(v) }
    }
    component Go: RowLayout {            // a row that opens the full page in Settings
        id: gr
        property string text: ""
        property string sub: ""
        property string to: ""
        Layout.fillWidth: true
        ColumnLayout { spacing: 1; Layout.fillWidth: true; RiseText { text: gr.text; font.weight: Font.DemiBold; Layout.fillWidth: true } Say { visible: gr.sub !== ""; text: gr.sub } }
        RiseButton { text: "Open"; size: 42; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: SettingsNav.openPage(gr.to) }
    }

    LazyLoader {
        active: rk.shown
        FloatingWindow {
            id: win
            title: "Look"
            readonly property var scr: MainScreen.screen
            implicitWidth: Math.min(1400, (scr ? scr.width : 1920) - 60); implicitHeight: Math.min(826, (scr ? scr.height : 1080) - 170)
            color: Rise.s
            visible: true
            onVisibleChanged: if (!visible) rk.shown = false
            readonly property bool slim: width < 1000
            readonly property int side: slim ? 74 : 310

            // ---- its own title: the look's shape, the name, and the buttons
            Item {
                id: head
                x: 20; y: 16; width: parent.width - 40; height: 54
                MouseArea { anchors.fill: parent; onPressed: win.startSystemMove(); onDoubleClicked: win.maximized = !win.maximized }
                RiseIcon { tile: "on"; size: 54; name: "contrast" }
                RiseText { x: 68; anchors.verticalCenter: parent.verticalCenter; text: "Look"; face: "wide"; font.pixelSize: 28 }
                Row {
                    anchors.right: parent.right; spacing: 8
                    RiseButton { visible: Rise.android && !win.slim; size: 52; pixels: 16; icon: "edit"; text: "Open the look file"; onClicked: Quickshell.execDetached(["xdg-open", Quickshell.env("HOME") + "/.local/share/nimbus/desktop.json"]) }
                    RiseButton { size: 52; kind: "k"; tip: "Minimize"; onClicked: win.minimized = true; Rectangle { anchors.centerIn: parent; width: 14; height: 2; radius: 1; color: Rise.tx } }
                    RiseButton { size: 52; kind: "k"; tip: "Maximize"; onClicked: win.maximized = !win.maximized; Rectangle { anchors.centerIn: parent; width: 14; height: 14; radius: 3; color: "transparent"; border.width: 2; border.color: Rise.tx } }
                    RiseButton { size: 52; kind: "k"; tip: "Close"; onClicked: rk.shown = false; Repeater { model: [45, -45]; delegate: Rectangle { required property int modelData; anchors.centerIn: parent; width: 18; height: 2; radius: 1; rotation: modelData; antialiasing: true; color: Rise.tx } } }
                }
            }

            // ---- the list
            ColumnLayout {
                id: nav
                x: 20; y: 88; width: win.side; height: parent.height - 108
                spacing: rk.pages.length > 8 ? 3 : 6
                Item {
                    visible: !win.slim
                    Layout.fillWidth: true; implicitHeight: 56; Layout.bottomMargin: 6
                    RiseFill { anchors.fill: parent; radius: Rise.r(28); kind: "k" }
                    RiseIcon { x: 20; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 22; ink: Rise.dim }
                    TextInput { id: find; anchors { left: parent.left; leftMargin: 54; right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter } clip: true; color: Rise.tx; font.family: Rise.sans; font.pixelSize: 17; selectByMouse: true; activeFocusOnTab: true
                        onTextChanged: { rk.words = text.trim(); if (rk.words !== "" && rk.found.length && !rk.found.some(p => p.id === rk.page)) rk.page = rk.found[0].id; }
                        RiseText { visible: find.text === ""; text: "Find a setting"; quiet: true } }
                }
                Repeater {
                    model: rk.found
                    delegate: Item {
                        id: nv
                        required property var modelData
                        readonly property bool on: rk.page === modelData.id
                        Layout.fillWidth: true; implicitHeight: rk.pages.length > 8 ? 45 : 56
                        activeFocusOnTab: true
                        Accessible.role: Accessible.PageTab; Accessible.name: modelData.t
                        Keys.onReturnPressed: rk.page = modelData.id
                        RiseFill { anchors.fill: parent; radius: Rise.r(28); kind: "on"; visible: nv.on }
                        Rectangle { anchors.fill: parent; radius: Rise.r(28); visible: !nv.on && na.containsMouse; color: Rise.a(Rise.tx, 0.07) }
                        Rectangle { anchors.fill: parent; radius: Rise.r(28); visible: nv.activeFocus; color: "transparent"; border.width: 2; border.color: Rise.tx }
                        RiseIcon { x: win.slim ? (parent.width - width) / 2 : 9; anchors.verticalCenter: parent.verticalCenter; tile: "q"; shape: "round"; size: rk.pages.length > 8 ? 34 : 40; name: nv.modelData.icon }
                        RiseText { visible: !win.slim; x: 63; width: parent.width - 74; anchors.verticalCenter: parent.verticalCenter; text: nv.modelData.t; font.weight: Font.Bold; color: nv.on ? Rise.op : Rise.tx }
                        MouseArea { id: na; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: rk.page = nv.modelData.id }
                    }
                }
                Item { Layout.fillHeight: true }
                Item {   // colors follow your wallpaper
                    visible: !win.slim && nav.height > 700
                    Layout.fillWidth: true; implicitHeight: rk.pages.length > 8 ? 146 : 176
                    clip: true
                    RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "q" }
                    RiseText { x: 22; y: 20; width: parent.width - 40; text: "Colors follow\nyour wallpaper"; face: "wide"; font.pixelSize: 20; elide: Text.ElideNone }
                    Row { x: 22; anchors { bottom: parent.bottom; bottomMargin: 24 } spacing: 7
                        Repeater { model: [Rise.p, Rise.t, Rise.tc, Rise.s]; delegate: RiseSwatch { required property var modelData; tint: modelData; size: 32 } } }
                    RiseSwitch { anchors { right: parent.right; rightMargin: 22; bottom: parent.bottom; bottomMargin: 22 } on: Rise.follows && Rise.ownColors; tip: "Colors follow your wallpaper"; onFlipped: v => rk.follow(v) }
                }
            }

            // ---- the page
            Flickable {
                id: body
                anchors { left: nav.right; leftMargin: 16; right: parent.right; rightMargin: 20; top: head.bottom; topMargin: 18; bottom: parent.bottom; bottomMargin: 20 }
                contentHeight: pageCol.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
                ColumnLayout {
                    id: pageCol
                    width: body.width
                    spacing: 14
                    RisePreview { visible: rk.page === "bar" || rk.page === "colors" || rk.page === "widgets"; Layout.fillWidth: true; implicitHeight: Math.min(330, body.height * 0.48); dash: rk.page === "bar" }
                    Loader { Layout.fillWidth: true; sourceComponent: ({ colors: colors, bar: barPage, wall: wallPage, widgets: widgetsPage, lock: lockPage, icons: iconsPage, sounds: soundsPage, routines: routinesPage, quick: quickPage, popups: popupsPage, services: servicesPage })[rk.page] || null }
                }
            }
            onWidthChanged: body.returnToBounds()
            Connections { target: rk; function onPageChanged() { body.contentY = 0; } }
        }
    }
    function follow(v) {
        if (v) { if (!Rise.ownColors) { Settings.look = "_" + Rise.style; } Settings.accentFrom = ""; Settings.accent = ""; }
        else Settings.accent = "" + Rise.c.p;      // the colors as they are now, whatever the wallpaper does next
    }

    // ================================================================ the pages
    Component {
        id: colors
        ColumnLayout {
            spacing: 14
            Panel {
                Head { text: "From your wallpaper" }
                Flow {
                    Layout.fillWidth: true; spacing: 14
                    Repeater {
                        // the wallpaper's own, then each of the drawn sets and a few more, as an accent you pick
                        model: [""].concat(["#ff8a3d", "#5cb0ff", "#5fd98a", "#e07ff5", "#e8c34a", "#ee6a7c", "#a89f98"])
                        delegate: Item {
                            id: pie
                            required property string modelData
                            readonly property var set: R.colors(Rise.style, Rise.ownColors ? Rise.wall : "/", Rise.foundFor === Rise.wall ? Rise.found : "", modelData, Rise.light)
                            readonly property bool on: modelData === "" ? Rise.follows : Settings.accent.toLowerCase() === modelData
                            width: 74; height: 74
                            activeFocusOnTab: true
                            Accessible.role: Accessible.RadioButton; Accessible.name: modelData === "" ? "The wallpaper's own colors" : "Colors from " + modelData
                            function take() { if (!Rise.ownColors) Settings.look = "_" + Rise.style; Settings.accentFrom = ""; Settings.accent = modelData; }
                            Keys.onReturnPressed: take()
                            RiseFill { anchors.fill: parent; radius: pie.on ? 37 : Rise.r(24); kind: "q" }
                            Rectangle { visible: pie.on || pie.activeFocus; anchors { fill: parent; margins: -5 } radius: 42; color: "transparent"; border.width: 3; border.color: pie.on ? Rise.p : Rise.tx }
                            Rectangle { anchors.centerIn: parent; width: 46; height: 46; radius: 23; color: pie.set.p }
                            Rectangle { x: 37; y: 14; width: 23; height: 23; topRightRadius: 23; color: pie.set.t }
                            Rectangle { x: 37; y: 37; width: 23; height: 23; bottomRightRadius: 23; color: Rise.android ? pie.set.tc : pie.set.f3 }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: pie.take() }
                        }
                    }
                    RiseButton { size: 74; radius: Rise.r(24); icon: "plus"; tip: "Any other color"; onClicked: SettingsNav.openPage("appearance") }
                }
            }
            Panel { Head { text: "How it mixes them" } Pick { options: R.MIXES.map(m => [m.id, m.name]); value: Settings.riseMix; onPicked: v => Settings.riseMix = v } }
            RowLayout {
                spacing: 14
                Panel {
                    Layout.alignment: Qt.AlignTop
                    Head { text: "Light or dark" }
                    Pick { options: [["light", "Light", "sun"], ["dark", "Dark", "moon"]]; value: Settings.sunset ? "" : Settings.mode; onPicked: v => { Settings.sunset = false; Settings.mode = v; } }
                    Head { text: "See-through"; Layout.topMargin: 6 }
                    Toggle { text: "Panels let the wallpaper through"; on: !Settings.reduceSeeThrough; onFlipped: v => Settings.reduceSeeThrough = !v }
                    RiseSlider { Layout.fillWidth: true; implicitHeight: 40; icon: "eye"; label: "How see-through"; value: Settings.glassClear / 100; why: Settings.reduceSeeThrough ? "turn see-through on first" : ""; onMoved: v => Settings.glassClear = Math.round(v * 100) }
                }
                Panel {
                    Layout.alignment: Qt.AlignTop
                    Head { text: "Color your apps too" }
                    Toggle { text: "Files, Settings, older apps"; sub: "Window frames and every app that takes a color"; on: Settings.appsFollow; onFlipped: v => Settings.appsFollow = v }
                    Toggle { text: "The terminal"; on: Settings.terminalFollows; onFlipped: v => Settings.terminalFollows = v }
                }
            }
        }
    }
    Component {
        id: barPage
        ColumnLayout {
            spacing: 14
            RowLayout {
                spacing: 12
                Repeater {
                    model: [["", "sun", "Point at it", "The clock opens the dashboard"], ["press", "display", "Press it", "Only when you click"], ["key", "window", "Super+D only", "The clock just tells time"]]
                    delegate: Item {
                        id: op
                        required property var modelData
                        readonly property bool on: Settings.riseOpens === modelData[0]
                        Layout.fillWidth: true; implicitHeight: 134; Layout.preferredWidth: 10
                        activeFocusOnTab: true
                        Accessible.role: Accessible.RadioButton; Accessible.name: modelData[2]; Accessible.checked: on
                        Keys.onReturnPressed: Settings.riseOpens = modelData[0]
                        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: op.on ? "on" : "k"; over: oa.containsMouse && !op.on }
                        Rectangle { visible: op.activeFocus; anchors { fill: parent; margins: -3 } radius: Rise.r(32); color: "transparent"; border.width: 2; border.color: Rise.tx }
                        RiseIcon { x: 20; y: 18; size: 30; name: op.modelData[1]; ink: op.on ? Rise.op : Rise.tx }
                        RiseIcon { visible: op.on; anchors { right: parent.right; rightMargin: 20 } y: 20; size: 24; name: "check"; ink: Rise.op }
                        Column { x: 20; width: parent.width - 32; anchors { bottom: parent.bottom; bottomMargin: 18 }
                            RiseText { width: parent.width; text: op.modelData[2]; font.pixelSize: 19; font.weight: Font.Bold; color: op.on ? Rise.op : Rise.tx }
                            RiseText { width: parent.width; text: op.modelData[3]; font.pixelSize: 15; color: op.on ? Rise.op : Rise.tx } }
                        MouseArea { id: oa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Settings.riseOpens = op.modelData[0] }
                    }
                }
            }
            RowLayout {
                spacing: 12
                Item {
                    Layout.fillWidth: true; Layout.preferredWidth: 10; implicitHeight: 178
                    RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
                    readonly property int now: Settings.riseHeight >= 56 && Settings.riseHeight <= 110 ? Settings.riseHeight : 88
                    RiseText { x: 22; y: 20; text: "Bar height"; font.weight: Font.Bold }
                    RiseText { x: 22; anchors { bottom: parent.bottom; bottomMargin: 14 } text: parent.now; face: "digits"; font.pixelSize: 56 }
                    Row { anchors { right: parent.right; rightMargin: 20; bottom: parent.bottom; bottomMargin: 20 } spacing: 8
                        RiseButton { size: 54; tip: "Smaller"; why: parent.parent.now <= 56 ? "it's as small as it goes" : ""; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: Settings.riseHeight = Math.max(56, parent.parent.now - 4); Rectangle { anchors.centerIn: parent; width: 18; height: 3; radius: 1.5; color: Rise.tx } }
                        RiseButton { size: 54; icon: "plus"; tip: "Bigger"; why: parent.parent.now >= 110 ? "it's as big as it goes" : ""; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: Settings.riseHeight = Math.min(110, parent.parent.now + 4) } }
                }
                Item {
                    Layout.fillWidth: true; Layout.preferredWidth: 10; implicitHeight: 178
                    RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
                    RiseText { x: 22; y: 20; text: "Roundness"; font.weight: Font.Bold }
                    RiseText { anchors { right: parent.right; rightMargin: 22 } y: 20; quiet: true; text: Rise.round < 26 ? "Square" : Rise.round < 56 ? "Soft" : "Round" }
                    RiseSlider { anchors { left: parent.left; right: parent.right; margins: 20; bottom: parent.bottom } implicitHeight: 48; icon: "contrast"; label: "Roundness"; value: Rise.round / 100; activeFocusOnTab: true; focused: activeFocus; onMoved: v => Settings.riseRound = Math.round(v * 100) }
                }
                Item {
                    Layout.fillWidth: true; Layout.preferredWidth: 10; implicitHeight: 178
                    RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "q" }
                    RiseText { x: 22; y: 20; text: "What's in it"; font.weight: Font.Bold }
                    RiseText { anchors { right: parent.right; rightMargin: 22 } y: 16; text: Rise.barHas.length; face: "digits"; font.pixelSize: 30 }
                    RiseButton { x: 20; anchors { bottom: parent.bottom; bottomMargin: 20 } kind: "on"; text: "Edit with Blocks"; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: what.shownNow = !what.shownNow }
                }
            }
            Panel {
                id: what
                property bool shownNow: Rise.android
                visible: shownNow
                Head { text: "What's in it" }
                Flow { Layout.fillWidth: true; spacing: 8
                    Repeater { model: R.PARTS; delegate: RiseButton { required property var modelData; readonly property bool on: Rise.barHas.indexOf(modelData.id) >= 0; size: 44; pixels: 16; icon: modelData.icon; text: modelData.name; kind: on ? "on" : "q"; tip: modelData.name + (on ? ", in the bar" : ", not in the bar"); activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked()
                        onClicked: { const l = Rise.barHas.filter(x => x !== modelData.id); if (!on) l.push(modelData.id); Settings.riseBarHas = l.length ? l : ["none"]; } } } }
            }
            RowLayout {
                spacing: 14
                Panel {
                    Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 10
                    Head { text: "Where" }
                    Pick { options: [["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]]; value: Theme.barEdge; onPicked: v => Settings.barEdge = v }
                    Say { visible: Theme.barVertical; text: "Down a side there's no room for the dashboard: it's a plain bar there." }
                    Head { text: "Corners" }
                    Pick { options: [["hug", "Hug"], ["", "Float"], ["flat", "Flat"]]; value: Settings.riseCorners; onPicked: v => Settings.riseCorners = v }
                    Toggle { text: "Hide by itself"; on: Theme.dockAutoHide; onFlipped: v => Settings.dockMode = v ? "autohide" : "shown" }
                }
                Panel {
                    Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 10; gap: 9
                    Head { text: "The bar swells for" }
                    Repeater { model: R.SWELLS; delegate: Toggle { required property var modelData; text: modelData.name; on: Rise.swellOff.indexOf(modelData.id) < 0; onFlipped: v => { const l = Rise.swellOff.filter(x => x !== modelData.id); if (!v) l.push(modelData.id); Settings.swellOff = l; } } }
                }
            }
            Panel { Head { text: "Motion" } Toggle { text: "Reduce motion"; sub: "The bar changes at once, and the fire stands still"; on: Settings.reduceMotion; onFlipped: v => Settings.reduceMotion = v } }
        }
    }
    Component {
        id: wallPage
        ColumnLayout {
            spacing: 14
            Panel {
                Head { text: "Pick a wallpaper" }
                Say { text: Rise.follows && Rise.ownColors ? "Your colors change with it." : "Your colors stay as they are (Colors, From your wallpaper)." }
                GridLayout {
                    Layout.fillWidth: true; columns: Math.max(2, Math.floor(width / 240)); columnSpacing: 12; rowSpacing: 12
                    Repeater {
                        model: [["rise-dusk", "Cabin at dusk"], ["rise-morning", "Clear morning"], ["rise-pines", "Northern pines"], ["rise-heather", "Heather evening"], ["hearth-dusk", "Hearth at dusk"], ["slate-dusk", "Slate dusk"], ["slate-horizon", "Slate horizon"], ["slate-nebula", "Slate nebula"]]
                        delegate: Item {
                            id: wp
                            required property var modelData
                            readonly property bool on: Theme.wall === "builtin:" + modelData[0]
                            Layout.fillWidth: true; implicitHeight: width * 0.5625 + 30
                            activeFocusOnTab: true
                            Accessible.role: Accessible.RadioButton; Accessible.name: modelData[1]
                            Keys.onReturnPressed: Settings.wallpaper = "builtin:" + modelData[0]
                            Image { width: parent.width; height: width * 0.5625; source: Qt.resolvedUrl("images/wallpapers/" + wp.modelData[0] + ".jpg"); sourceSize.width: 480; asynchronous: true; fillMode: Image.PreserveAspectCrop }
                            Rectangle { width: parent.width; height: width * 0.5625; color: "transparent"; border.width: wp.on || wp.activeFocus ? 4 : 0; border.color: wp.on ? Rise.p : Rise.tx }
                            RiseText { anchors.bottom: parent.bottom; text: wp.modelData[1]; font.pixelSize: 15; font.weight: wp.on ? Font.Bold : Font.Medium }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Settings.wallpaper = "builtin:" + wp.modelData[0] }
                        }
                    }
                }
            }
            Panel { Go { text: "Your own pictures"; sub: "Any picture, moving wallpapers and the rest"; to: "appearance" } Go { text: "One for each screen, a slideshow, a new one each day"; to: "wallpaper-more" } }
        }
    }
    Component {
        id: widgetsPage
        ColumnLayout {
            spacing: 14
            Panel {
                Head { text: "Widgets on the desktop" }
                Say { text: "What you add or move here stays with this theme: " + (BlockStore.surface(Activities.blocksRoom, "desktop").blocks.length) + " on it now." }
                RowLayout { spacing: 10
                    RiseButton { kind: "on"; text: "Edit with Blocks"; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: { rk.shown = false; Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "blocks", "edit"]); } }
                    RiseButton { text: "Describe it"; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: { rk.shown = false; if (SettingsNav.blocks) SettingsNav.blocks.say("", ""); } } }
            }
        }
    }
    Component {
        id: lockPage
        ColumnLayout {
            spacing: 14
            Item {
                Layout.fillWidth: true; implicitHeight: width * 0.42; clip: true
                Loader { anchors.centerIn: parent; width: 1920; height: 1080; scale: parent.width / 1920; source: "RiseLock.qml"; Image { z: -1; anchors.fill: parent; source: Qt.resolvedUrl("images/wallpapers/" + (Theme.wall.startsWith("builtin:") ? Theme.wall.slice(8) : "rise-dusk") + ".jpg"); sourceSize.width: 640; fillMode: Image.PreserveAspectCrop } }
            }
            Panel {
                Toggle { text: "It stays on"; sub: "A dim clock on black instead of a dark screen, while this PC is plugged in"; on: Settings.lockStayOn; onFlipped: v => Settings.lockStayOn = v }
                Toggle { text: "This theme's lock screen"; sub: "Off: Hearth's own"; on: Settings.lockSet === Rise.style; onFlipped: v => Settings.lockSet = v ? Rise.style : "" }
                RowLayout { RiseText { text: "See it now: it asks for your password"; Layout.fillWidth: true } RiseButton { text: "Lock"; size: 42; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "lock", "lock"]) } }
                Go { text: "Lock screen"; sub: "Make your own from blocks, what it shows, when it locks"; to: "signin" }
            }
        }
    }
    Component {
        id: iconsPage
        ColumnLayout {
            spacing: 14
            Panel {
                Head { text: "App icons" }
                Row { spacing: 14; Repeater { model: ["hearth-files", "hearth-browser", "hearth-gamestore", "hearth-settings", "hearth-notes", "hearth-player", "hearth-photos"]; delegate: Image { required property string modelData; width: 54; height: 54; sourceSize: Qt.size(108, 108); source: AppIcons.fromIcon(modelData) } } }
                Pick { options: [["rise", "Hearth, in your colors"], ["android", "Round and plain"], ["", "As they come"]]; value: Settings.iconSet; onPicked: v => Settings.iconSet = v }
            }
            Panel {
                Head { text: "Type" }
                Pick { options: [["Hearth Sans", "Hearth Sans"], ["Hearth Soft", "Hearth Soft"], ["", "The look's own"]]; value: Settings.fontFamily; onPicked: v => Settings.fontFamily = v }
                Go { text: "Fonts, pointer and older apps' icons"; to: "fonts" }
            }
        }
    }
    Component {
        id: soundsPage
        Panel {
            Head { text: "The sounds" }
            Pick { options: [["hearth", "Hearth"], ["soft", "Soft"], ["glass", "Glass"], ["freedesktop", "Classic"], ["off", "None"]]; value: Settings.soundSet; onPicked: v => Settings.soundSet = v }
            Go { text: "Which moments make a sound"; to: "sounds" }
        }
    }
    Component {
        id: routinesPage
        Panel {
            readonly property var ro: SettingsNav.routines
            Head { text: "Routines" }
            Say { text: "When something happens, your PC does a few things by itself and puts them back after. " + (!ro ? "They couldn't be loaded." : ro.list.length ? ro.list.filter(r => r.on).length + " of " + ro.list.length + " are on." : "You have none yet.") }
            RiseButton { kind: "on"; text: "Open Routines"; why: SettingsNav.routines ? "" : "they couldn't be loaded"; activeFocusOnTab: true; focused: activeFocus; Keys.onReturnPressed: clicked(); onClicked: { rk.shown = false; SettingsNav.routines.open(); } }
        }
    }
    Component { id: quickPage; Panel { Head { text: "Quick settings" } Say { text: "The buttons and sliders that open from Wi-Fi, sound and battery in the bar." }
        RiseButton { kind: "on"; text: "Edit them"; onClicked: { rk.shown = false; Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "quick", "edit"]); } } } }
    Component { id: popupsPage; Panel { Head { text: "Pop-ups" } Toggle { text: "Do Not Disturb"; sub: "Nothing pops up and the bar stays put; it all waits for you"; on: DeskState.dnd; onFlipped: v => DeskState.setDnd(v) } Go { text: "Each app's notifications, quiet hours"; to: "notifications" } } }
    Component { id: servicesPage; Panel { Head { text: "Services" } Go { text: "Weather and calendar"; sub: "Where you are, and the accounts your plans come from"; to: "accounts" } Go { text: "Your phone"; to: "phone" } Go { text: "Your devices"; to: "link" } Go { text: "3D printers"; to: "printers3d" } } }
}
