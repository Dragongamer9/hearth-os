// The bar of the new Hearth look and the Android style (docs/mockups/checklists/mantel-rise.md, android-style.md): one piece of
// glass along the bottom that swells. Loaded by shell.qml in place of Islands.qml while one of the two themes is on, with the
// same names and signals, so everything that opens from the bar still does; if it can't load, the classic taskbar comes up.
//   left    Hearth (the app menu), the room (once there are several), your apps (TaskStrip.qml)
//   middle  the clock with the day and the weather: point at it (or press it, or Super+D; Settings › Look) and the bar rises
//           into the dashboard (RiseDash.qml)
//   right   what's playing, Game Mode, apps' tray icons, camera and microphone while in use, Wi-Fi, sound and battery
//           (quick settings), how many notifications wait
// Swells (RiseSwell.qml; rise.js SWELLS): a new song, the volume and brightness, a timer, a 3D print or a download,
// headphones, the charger. In a full-screen game or with Do Not Disturb on it stays put, but the volume keys still show.
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import "rise.js" as R

PanelWindow {
    id: bar
    signal launcherRequested()
    signal quickRequested()
    signal keyboardRequested()
    signal calendarRequested()
    signal settingsRequested(string page)
    signal menuSearchRequested()
    property string menuQuery: ""
    readonly property bool menuSearchShown: false
    property var menu: null
    property bool primary: false
    property bool tvBig: false
    property bool quickOpen: false
    property bool menuOpen: false
    property bool calendarOpen: false
    property string edge: "bottom"
    property bool holdsApps: true
    property bool vertical: false

    // ---- its size: 88 on a 1080p screen (Settings › Look › Bar height, 56-110), smaller on a small screen; u scales the rest
    readonly property real sw: screen ? screen.width : 1920
    readonly property real sh: screen ? screen.height : 1080
    readonly property real fit: Math.max(0.62, Math.min(1.25, Math.min(sw / 1920, sh / 1080) * (tvBig ? 1.3 : 1)))
    readonly property int wantH: Settings.riseHeight >= 56 && Settings.riseHeight <= 110 ? Settings.riseHeight : 88
    readonly property int barH: Math.round(wantH * fit)
    readonly property real u: barH / 88
    readonly property string corners: Settings.riseCorners
    readonly property bool floats: corners !== "hug" && corners !== "flat"
    readonly property int gap: floats ? Math.round(22 * fit) : 0
    readonly property int side: floats ? Math.round(30 * fit) : 0
    readonly property bool autoHide: Theme.barAutoHide || DeskState.gameFront
    readonly property int reserved: autoHide ? 0 : barH + gap + (floats ? Math.round(8 * fit) : 0)

    // ---- how far it has risen, and to what
    property bool open: false            // the dashboard
    property bool byPoint: false         // opened by pointing: leaving it closes it
    readonly property string swell: open ? "" : drawing ? (drawTools ? "draw" : "") : R.shown(({ song: hold.song, volume: hold.volume, timer: !!Rise.timer, job: job !== null, headphones: hold.headphones, charger: hold.charger }), Rise.swellOff, NotifyHub.quiet || DeskState.gameFront, true)
    // drawing on the screen (RiseDraw.qml): the bar holds its tools, and steps aside while a picture of it is taken
    readonly property bool drawing: primary && !!SettingsNav.riseDraw && SettingsNav.riseDraw.on
    readonly property bool drawTools: drawing && !SettingsNav.riseDraw.picture
    onDrawingChanged: if (drawing) hide()
    property string shownSwell: ""       // kept while it settles back
    onSwellChanged: if (swell !== "") shownSwell = swell
    readonly property int panelW: Math.round(open || goal === 0 && lastDash ? dashW : (shownSwell === "draw" ? 980 : shownSwell === "timer" ? 560 : 520) * u)
    readonly property int dashW: Math.min(sw - 2 * side - 120 * fit, Math.round(1200 * fit))
    readonly property int dashH: Math.min(sh - barH - gap - 40 * fit, Math.round(744 * fit))
    readonly property int goal: open ? dashH : swell !== "" ? Math.round((swell === "draw" ? 108 : 96) * u) : 0
    property bool lastDash: false
    onOpenChanged: if (open) lastDash = true
    property real up: 0                  // pixels above the bar now
    onGoalChanged: { if (goal > 0 && !open) lastDash = false; swellTo.stop(); swellTo.to = goal; swellTo.start(); }
    NumberAnimation { id: swellTo; target: bar; property: "up"; duration: Theme.still ? 0 : bar.open || bar.lastDash ? 340 : 260; easing.type: Easing.BezierSpline; easing.bezierCurve: bar.goal > 0 ? Theme.springCurve : [0.3, 0, 0.1, 1, 1, 1] }
    readonly property real x0: (sw - panelW) / 2
    readonly property real x1: x0 + panelW
    readonly property bool tall: up > 0.5 || goal > 0

    function show() { byPoint = false; open = true; }
    function hide() { open = false; byPoint = false; }
    function toggleDash() { open ? hide() : show(); }

    // along the top instead (Settings › Look › Where): the same bar turned over, the dashboard coming down out of it. Down a side
    // it's Islands.qml, in these colors (shell.qml): there's no room there for a dashboard.
    readonly property bool topSide: edge === "top"
    anchors { bottom: !bar.topSide; top: bar.topSide; left: true; right: true }
    implicitHeight: tall ? Math.round(sh) : barH + gap + Math.round((corners === "hug" ? 30 : 16) * u)
    exclusiveZone: reserved
    color: "transparent"
    WlrLayershell.namespace: "hearth-islands"
    WlrLayershell.layer: open || drawing ? WlrLayer.Overlay : WlrLayer.Top
    WlrLayershell.keyboardFocus: open && !byPoint ? WlrKeyboardFocus.Exclusive : open ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.None
    property bool settingsReady: Settings.loaded
    Timer { interval: 4000; running: !bar.settingsReady; onTriggered: bar.settingsReady = true }
    visible: settingsReady && !SettingsNav.fireholdDesk && !SettingsNav.fireholdCouch

    // ---- hidden (auto-hide, or a game in front): a thin edge brings it back
    readonly property bool hiddenNow: autoHide && !hov.hovered && !quickOpen && !calendarOpen && !open && swell === "" && !drawing && !DeskState.dockPeek && !DeskState.overlayShown
    // Only the bar and what it swelled into take clicks; with the dashboard open on purpose, a click anywhere else closes it
    mask: Region { item: bar.open && !bar.byPoint ? everywhere : bar.hiddenNow ? lip : barBox
        Region { item: bar.tall && !(bar.open && !bar.byPoint) ? riseBox : null } }
    Item { id: everywhere; anchors.fill: parent
        MouseArea { anchors.fill: parent; enabled: bar.open && !bar.byPoint; onClicked: bar.hide() } }
    Item { id: lip; width: parent.width; height: 3; y: bar.topSide ? 0 : parent.height - 3 }
    Item { id: barBox; x: bar.side; width: bar.width - 2 * bar.side; height: bar.barH + bar.gap; y: bar.topSide ? bar.barY - bar.gap : bar.barY }
    Item { id: riseBox; x: bar.x0; width: bar.panelW; y: bar.topSide ? bar.barY + bar.barH - 2 : bar.barY - bar.up; height: bar.up + 2 }
    HoverHandler { id: hov }
    property real slide: hiddenNow ? barH + gap + 6 : 0
    Behavior on slide { NumberAnimation { duration: Theme.still ? 0 : Theme.calm; easing.type: Easing.OutCubic } }
    readonly property real barY: topSide ? gap - slide : height - gap - barH + slide
    readonly property real artY: topSide ? height - barY - barH : barY       // where it is in the drawing, which is turned over whole

    function claim() {
        if (!primary) return;
        DeskState.barOwner = bar; DeskState.classicBar = false; DeskState.riseBar = bar;
        DeskState.barEdge = edge; DeskState.barLeft = 0; DeskState.barRight = 0;
        DeskState.barTop = topSide ? reserved : 0; DeskState.barBottom = topSide ? 0 : reserved;
    }
    onPrimaryChanged: claim()
    onReservedChanged: claim()
    Component.onCompleted: claim()
    Component.onDestruction: {
        if (DeskState.riseBar === bar) DeskState.riseBar = null;
        if (DeskState.barOwner === bar) { DeskState.barOwner = null; DeskState.barBottom = 0; DeskState.barTop = 0; }
    }

    // ---- the colors come from the wallpaper on show here
    readonly property string wall: WallShow.forScreen(screen ? screen.name : "")
    onWallChanged: readWall()
    function readWall() { if (!primary) return; Rise.wall = wall; wallAccent.compute(wall); }
    WallAccent { id: wallAccent; onFound: s => { if (s.length) { Rise.found = s[0]; Rise.foundFor = bar.wall; } } }
    Timer { interval: 1; running: bar.primary; onTriggered: bar.readWall() }
    RiseLive { id: live; open: bar.open }
    readonly property var liveData: live

    // ---- what makes it swell
    QtObject { id: hold; property bool song: false; property bool volume: false; property bool headphones: false; property bool charger: false }
    property var said: ({})
    function swellFor(kind, d) {
        if (!started) return;
        said = d || {};
        hold.song = kind === "song"; hold.volume = kind === "volume"; hold.headphones = kind === "headphones"; hold.charger = kind === "charger";
        stay.interval = R.STAY[kind] || 4000; stay.restart();
    }
    Timer { id: stay; onTriggered: if (riseHover.hovered) restart(); else bar.settle() }
    function settle() { hold.song = false; hold.volume = false; hold.headphones = false; hold.charger = false; }
    property bool started: false         // what's already so when Mantel starts isn't news
    Timer { interval: 6000; running: true; onTriggered: { bar.started = true; bar.lastSong = live.song; bar.lastHead = live.headphones ? live.headphones.name : ""; } }
    property string lastSong: ""
    Connections {
        target: live
        function onSongChanged() { if (live.song !== "" && live.song !== bar.lastSong && live.player && live.player.isPlaying) bar.swellFor("song"); if (live.song !== "") bar.lastSong = live.song; }
        function onHeadphonesChanged() { const n = live.headphones ? live.headphones.name : ""; if (n !== "" && n !== bar.lastHead) bar.swellFor("headphones", live.headphones); bar.lastHead = n; }
    }
    property string lastHead: ""
    readonly property var batt: UPower.displayDevice
    readonly property bool hasBatt: !!batt && batt.isLaptopBattery
    readonly property int battPct: hasBatt ? Math.round(batt.percentage * 100) : -1
    readonly property bool plugged: UPower.onBattery === false
    // the charger: once when it goes in; how long it needs comes from UPower a few seconds later
    onPluggedChanged: if (plugged && hasBatt) swellFor("charger", charge())
    function charge() { return { pct: battPct, full: !!batt && batt.state === UPowerDeviceState.FullyCharged, sec: batt ? batt.timeToFull : 0 }; }
    Connections { target: bar.batt; function onTimeToFullChanged() { if (hold.charger) bar.said = bar.charge(); } }
    Connections { target: Buttons; enabled: bar.primary; function onOsd(v, m) { bar.swellFor("volume", { v: v, muted: m, bright: false }); } }
    function brightnessSaid(v) { swellFor("volume", { v: v, muted: false, bright: true }); }
    // a 3D print, or the copy or download that has run for more than a few seconds
    readonly property var running: NotifyHub.runningJobs.length ? NotifyHub.runningJobs[0] : null
    property bool jobLong: false
    onRunningChanged: if (!running) { jobLong = false; jobWait.stop(); } else if (!jobLong && !jobWait.running) jobWait.start()
    Timer { id: jobWait; interval: 3000; onTriggered: bar.jobLong = bar.running !== null }
    property bool jobPut: false          // you settled this one back (a press on it)
    readonly property var job: jobPut ? null : live.printing ? { print: true, title: live.printing.file, pct: live.printing.pct, left: live.printing.left > 0 ? R.soon(live.printing.left) : "" }
        : running && jobLong ? { print: false, title: running.title, pct: running.percent, left: running.speed > 0 && running.unit === "bytes" && running.total > 0 ? R.soon((running.total - running.processed) / running.speed) : "" } : null
    readonly property string jobKey: live.printing ? "p" + live.printing.file : running ? "j" + running.id : ""
    onJobKeyChanged: jobPut = false

    // ------------------------------------------------------------------ the glass, in one piece
    FocusScope {
        id: all
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: bar.hide()

        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = bar; item.items = Qt.binding(() => bar.blurs); item.on = Qt.binding(() => bar.visible && !Theme.glassOff && !Settings.reduceSeeThrough); } }
        Item {
            id: art
            anchors.fill: parent
            transform: Scale { origin.y: art.height / 2; yScale: bar.topSide ? -1 : 1 }
            Shape {
                id: glass
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: Rise.android ? -1 : 1.5; strokeColor: Rise.a(Rise.tx, 0.16)
                    fillColor: Rise.a(Rise.s, Settings.reduceSeeThrough ? 1 : DeskState.firebox ? 0.74 : 0.94)
                    PathSvg { path: R.outline(bar.width, bar.side, bar.artY, bar.barH, bar.x0, bar.x1, bar.up, Rise.r(46) * bar.u, false, bar.corners, Rise.pill(100) / 50) }
                }
            }
            // Hearth's lit line: along the top of the bar, up and over what it swelled into
            Shape {
                visible: !Rise.android && bar.up >= 1
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath { strokeWidth: 7; strokeColor: Rise.a(Rise.p, 0.16); fillColor: "transparent"; PathSvg { path: R.outline(bar.width, bar.side, bar.artY, bar.barH, bar.x0, bar.x1, bar.up, Rise.r(46) * bar.u, true) } }
                ShapePath { strokeWidth: 3; strokeColor: Rise.p; fillColor: "transparent"; startX: 0; PathSvg { path: bar.bump } }
            }
            Rectangle { visible: !Rise.android; x: bar.floats ? bar.side + Rise.pill(bar.barH) : 0; y: bar.artY - 1.5; height: 3; width: (bar.up >= 1 ? bar.x0 - Math.min(36, bar.up / 2) : bar.width / 2) - x
                gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Rise.a(Rise.f3, 0.25) } GradientStop { position: 0.7; color: Rise.p } GradientStop { position: 1; color: bar.up >= 1 ? Rise.p : Rise.f1 } } }
            Rectangle { visible: !Rise.android; x: bar.up >= 1 ? bar.x1 + Math.min(36, bar.up / 2) : bar.width / 2; y: bar.artY - 1.5; height: 3; width: bar.width - (bar.floats ? bar.side + Rise.pill(bar.barH) : 0) - x
                gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: bar.up >= 1 ? Rise.p : Rise.f1 } GradientStop { position: 0.3; color: Rise.p } GradientStop { position: 1; color: Rise.a(Rise.f3, 0.25) } } }
        }

        // ---- what it swelled into
        Item {
            id: risen
            x: bar.x0; width: bar.panelW; y: bar.topSide ? bar.barY + bar.barH : bar.barY - bar.up; height: bar.up
            clip: true
            HoverHandler { id: riseHover }
            Loader {
                id: dash
                active: bar.lastDash
                width: bar.dashW; height: bar.dashH; y: bar.topSide ? bar.up - height : 0
                opacity: bar.up < bar.dashH * 0.35 ? 0 : Math.min(1, (bar.up / bar.dashH - 0.35) / 0.5)
                source: "RiseDash.qml"
                onLoaded: { item.live = live; item.bar = bar; }
                onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: the dashboard (RiseDash.qml) couldn't load"); bar.hide(); }
            }
            Loader {
                active: bar.shownSwell === "draw" && bar.up > 1
                source: "RiseDrawTools.qml"
                transformOrigin: Item.Center; scale: bar.u
                x: (parent.width - width) / 2; y: (bar.topSide ? bar.up - 108 * bar.u : 0) + (108 * bar.u - height) / 2
                onLoaded: item.draw = Qt.binding(() => SettingsNav.riseDraw)
            }
            Loader {
                active: !bar.lastDash && bar.shownSwell !== "" && bar.shownSwell !== "draw" && bar.up > 1
                width: Math.round(520 * bar.u); height: Math.round(96 * bar.u); x: (parent.width - width) / 2; y: bar.topSide ? bar.up - height : 0
                sourceComponent: Item {
                    // a print or a download can take hours: a press puts it back into the bar until the next one
                    MouseArea { anchors.fill: parent; enabled: bar.shownSwell === "job"; cursorShape: Qt.PointingHandCursor; onClicked: bar.jobPut = true; Accessible.role: Accessible.Button; Accessible.name: "Put it away" }
                    RiseSwell {
                        width: bar.shownSwell === "timer" ? 560 : 520; height: 96
                        transformOrigin: Item.TopLeft; scale: bar.u; x: (parent.width - width * scale) / 2
                        kind: bar.shownSwell; live: bar.liveData
                        data_: bar.shownSwell === "job" ? (bar.job || {}) : bar.said
                    }
                }
            }
        }

        // ---- the bar itself: drawn at its 1080p size and scaled (u), so every piece keeps its place
        Item {
            id: row
            x: bar.side; y: bar.barY
            width: (bar.width - 2 * bar.side) / bar.u; height: 88
            transformOrigin: Item.TopLeft; scale: bar.u

            RowLayout {
                id: left
                anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 12
                Item {
                    id: start
                    implicitWidth: 68; implicitHeight: 68
                    Accessible.role: Accessible.Button; Accessible.name: "Hearth, your apps"
                    Image { visible: !Rise.android; anchors.fill: parent; source: AppIcons.fromIcon("hearth"); sourceSize: Qt.size(136, 136); smooth: true; scale: startArea.containsMouse && !Theme.still ? 1.06 : 1; Behavior on scale { NumberAnimation { duration: Theme.quick } } }
                    RiseIcon { visible: Rise.android; anchors.centerIn: parent; tile: "on"; size: 66; petals: 9; name: "" }
                    RiseFlame { visible: Rise.android; anchors.centerIn: parent; width: 22; height: 32; still: true; source: "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 168 254" width="168" height="254"><path d="' + R.FLAME[0] + '" fill="' + Rise.c.op + '"/></svg>') }
                    Rectangle { visible: bar.menuOpen; anchors { fill: parent; margins: -3 } radius: 22; color: "transparent"; border.width: 2; border.color: Rise.p }
                    MouseArea { id: startArea; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor
                        onClicked: m => { if (m.button === Qt.RightButton && SettingsNav.winTools) SettingsNav.winTools.winxFrom(bar.screen, start, bar.edge); else bar.launcherRequested(); } }
                }
                Loader { active: Activities.many && !Settings.roomsOff; visible: active; source: "ActivityChip.qml"; onStatusChanged: if (status === Loader.Error) active = false }
                Item {
                    visible: Rise.barHas.indexOf("apps") >= 0
                    // your apps, smaller when there are more than fit beside the clock (nothing is ever cut off, red flag 16)
                    readonly property real room: row.width / 2 - middle.width / 2 - left.x - x - 16
                    readonly property int one: Math.max(30, Math.min(54, Math.floor(room / Math.max(1, apps.taskItems.length) / 1.17)))
                    implicitWidth: apps.implicitWidth; implicitHeight: 54
                    TaskStrip {
                        id: apps
                        anchors.verticalCenter: parent.verticalCenter
                        menu: bar.menu; screen: bar.screen; primary: bar.primary
                        side: parent.one; edge: bar.edge
                        barW: bar.width; barH: bar.height
                    }
                }
            }

            // ---- the middle: the clock, the day, the weather
            Item {
                id: middle
                anchors.centerIn: parent
                width: Math.max(300, mid.implicitWidth + 52); height: 66
                Accessible.role: Accessible.Button; Accessible.name: "The dashboard"
                RiseFill { anchors.fill: parent; radius: Rise.pill(height); kind: "k"; over: midArea.containsMouse }
                RowLayout {
                    id: mid
                    anchors.centerIn: parent
                    spacing: 16
                    RiseText { visible: Rise.barHas.indexOf("clock") >= 0; text: Qt.formatTime(clock.date, Settings.clock24 ? "HH:mm" : "h:mm AP").replace(/ .*/, ""); face: "digits"; font.pixelSize: 35; color: Rise.android ? Rise.tx : Rise.p }
                    ColumnLayout {
                        spacing: 0
                        RiseText { text: Qt.formatDate(clock.date, "dddd"); font.pixelSize: 16; font.weight: Font.Bold }
                        RiseText { text: Qt.formatDate(clock.date, Theme.usDates ? "MMM d" : "d MMM"); font.pixelSize: 15; quiet: true }
                    }
                    RiseIcon { visible: !!live.weather.temp && Rise.barHas.indexOf("weather") >= 0; name: live.sky; size: 24 }
                    RiseText { visible: !!live.weather.temp && Rise.barHas.indexOf("weather") >= 0; text: String(live.weather.temp || "").replace(/[FC]$/, ""); font.weight: Font.Bold }
                }
                SystemClock { id: clock; precision: SystemClock.Minutes }
                MouseArea {
                    id: midArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: m => { rest.stop(); if (m.button === Qt.RightButton) bar.clockMenu(); else if (Rise.opens === "key") bar.calendarRequested(); else if (bar.open && bar.byPoint) bar.byPoint = false; else bar.toggleDash(); }
                    onContainsMouseChanged: if (containsMouse && Rise.opens === "point" && !bar.open) rest.restart(); else rest.stop()
                }
                Timer { id: rest; interval: 260; onTriggered: { bar.byPoint = true; bar.open = true; } }
            }

            // ---- the right
            RowLayout {
                id: right
                anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                spacing: 9
                readonly property real room: row.width / 2 - middle.width / 2 - 30
                Item {   // what's playing: gives way first when the bar is short
                    visible: Rise.barHas.indexOf("music") >= 0 && !!live.player && live.song !== "" && right.room > rest1.implicitWidth + 170
                    implicitWidth: Math.min(210, Math.max(150, right.room - rest1.implicitWidth - 18)); implicitHeight: 60
                    RiseFill { anchors.fill: parent; radius: Rise.pill(height); kind: "k"; over: playArea.containsMouse }
                    MouseArea { id: playArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bar.show() }
                    RowLayout {
                        anchors { fill: parent; leftMargin: 7; rightMargin: 16 }
                        spacing: 11
                        RiseArt { size: 46; round: true; player: live.player }
                        ColumnLayout {
                            spacing: 0; Layout.fillWidth: true
                            RiseText { Layout.fillWidth: true; text: live.song; font.pixelSize: 15; font.weight: Font.Bold }
                            RiseText { Layout.fillWidth: true; text: live.player ? live.player.trackArtist || live.player.identity : ""; font.pixelSize: 14; quiet: true; visible: text !== "" }
                        }
                        RiseIcon { name: live.player && live.player.isPlaying ? "pause" : "play"; size: 22
                            Accessible.role: Accessible.Button; Accessible.name: "Play or pause"
                            MouseArea { anchors { fill: parent; margins: -12 } cursorShape: Qt.PointingHandCursor; onClicked: if (live.player && live.player.canTogglePlaying) live.player.togglePlaying() } }
                    }
                }
                RowLayout {
                    id: rest1
                    spacing: 9
                    RiseButton { visible: !Settings.gameModeOff; size: 60; icon: "pad"; text: row.width > 1500 ? "Game Mode" : ""; tip: "Game Mode"; pixels: 16; onClicked: Quickshell.execDetached(["nimbus-mode", "game"]) }
                    RiseButton { visible: Rise.barHas.indexOf("capture") >= 0; size: 52; icon: "cam"; tip: "Take a picture of the screen"; onClicked: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "capture", "take"]) }
                    Item {   // CPU and memory: read every 5 seconds, only while it's in the bar
                        visible: Rise.barHas.indexOf("cpu") >= 0
                        implicitWidth: cm.implicitWidth + 30; implicitHeight: 60
                        Accessible.role: Accessible.Button; Accessible.name: "CPU and memory"
                        Stats { id: busy; running: bar.visible && Rise.barHas.indexOf("cpu") >= 0 && !DeskState.locked && !DeskState.screenOff }
                        RiseFill { anchors.fill: parent; radius: Rise.pill(height); kind: "k"; over: cma.containsMouse }
                        Row { id: cm; anchors.centerIn: parent; spacing: 9
                            RiseIcon { name: "cpu"; size: 21 } RiseText { text: busy.cpu < 0 ? "–" : busy.cpu + "%"; font.pixelSize: 15; font.weight: Font.Bold }
                            RiseText { text: busy.ram < 0 ? "–" : busy.ram.toFixed(1) + " GB"; font.pixelSize: 15; quiet: true } }
                        MouseArea { id: cma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "tasks", "tab", "performance"]) }
                    }
                    RowLayout {   // apps' own tray icons
                        visible: trayRep.count > 0
                        spacing: 4
                        Repeater {
                            id: trayRep
                            model: SystemTray.items
                            delegate: Item {
                                id: tray
                                required property SystemTrayItem modelData
                                implicitWidth: 32; implicitHeight: 40
                                function showMenu() { const p = tray.mapToItem(null, 0, 0); modelData.display(bar, p.x, p.y - 8); }
                                IconImage { anchors.centerIn: parent; implicitSize: 22; source: tray.modelData.icon }
                                MouseArea { anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                                    onClicked: m => { if (m.button === Qt.MiddleButton) tray.modelData.secondaryActivate(); else if (tray.modelData.hasMenu && (m.button === Qt.RightButton || tray.modelData.onlyMenu)) tray.showMenu(); else if (m.button === Qt.LeftButton) tray.modelData.activate(); else tray.modelData.secondaryActivate(); }
                                    onWheel: w => tray.modelData.scroll(w.angleDelta.y, false) }
                            }
                        }
                    }
                    Item {   // Wi-Fi, sound and battery: quick settings
                        id: status
                        implicitWidth: st.implicitWidth + 36; implicitHeight: 60
                        Accessible.role: Accessible.Button; Accessible.name: "Quick settings"
                        RiseFill { anchors.fill: parent; radius: Rise.pill(height); kind: "k"; over: stArea.containsMouse }
                        Rectangle { visible: bar.quickOpen; anchors.fill: parent; radius: height / 2; color: "transparent"; border.width: 2; border.color: Rise.p }
                        MouseArea { id: stArea; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton; cursorShape: Qt.PointingHandCursor
                            onClicked: m => { if (m.button === Qt.MiddleButton) { if (live.audio) live.audio.muted = !live.audio.muted; } else if (m.button === Qt.RightButton) bar.statusMenu(); else bar.quickRequested(); }
                            onWheel: w => { if (live.audio) live.audio.volume = Math.max(0, Math.min(Buttons.maxVolume, live.audio.volume + (w.angleDelta.y > 0 ? 0.05 : -0.05))); } }
                        RowLayout {
                            id: st
                            anchors.centerIn: parent
                            spacing: 13
                            RiseIcon { visible: NotifyHub.cameraApps.length > 0; name: "cam"; size: 21; ink: Rise.p }
                            RiseIcon { visible: NotifyHub.micApps.length > 0; name: "mic"; size: 21; ink: Rise.p }
                            RiseText { visible: (NotifyHub.layout.layouts || []).length > 1; text: NotifyHub.layoutShort; font.pixelSize: 14; font.weight: Font.Bold }
                            RiseIcon { name: NetBtWatch.netKind === "wifi" ? "wifi" : NetBtWatch.netKind ? "wired" : "offline"; size: 22 }
                            RiseIcon { visible: live.audio !== null; name: !live.audio || live.audio.muted ? "vol-mute" : live.audio.volume > 0.33 ? "vol" : "vol-low"; size: 22 }
                            RowLayout { visible: bar.hasBatt && Rise.barHas.indexOf("battery") >= 0; spacing: 7
                                RiseIcon { name: bar.batt && bar.batt.state === UPowerDeviceState.Charging ? "batt-charging" : bar.battPct > 20 ? "batt" : "batt-low"; size: 23 }
                                RiseText { text: bar.battPct; font.pixelSize: 16; font.weight: Font.Bold } }
                        }
                    }
                    Item {   // how many notifications wait
                        implicitWidth: 52; implicitHeight: 52
                        Accessible.role: Accessible.Button; Accessible.name: DeskState.unseen > 0 ? DeskState.unseen + " notifications" : "Notifications"
                        RiseIcon { anchors.fill: parent; size: 52; petals: 9; tile: DeskState.unseen > 0 && !NotifyHub.quiet ? "on" : "q"; name: DeskState.unseen > 0 && !NotifyHub.quiet ? "" : NotifyHub.quiet ? "bell-off" : "bell"; glyph: 0.42 }
                        RiseText { visible: DeskState.unseen > 0 && !NotifyHub.quiet; anchors.centerIn: parent; anchors.verticalCenterOffset: 1; text: DeskState.unseen > 99 ? "99" : DeskState.unseen; face: "digits"; font.pixelSize: DeskState.unseen > 9 ? 19 : 23; color: Rise.op }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: m => { if (m.button === Qt.RightButton) DeskState.setDnd(!DeskState.dnd); else bar.calendarRequested(); } }
                    }
                }
            }
        }
    }
    readonly property string bump: { const f = Math.min(36, up / 2); return R.outline(width, side, artY, barH, x0, x1, up, Rise.r(46) * u, true).replace(/^M\S+ \S+ L/, "M").replace(/ L\S+ \S+$/, ""); }
    readonly property var blurs: [{ item: blurBar, radius: floats ? Rise.pill(barH) : 0 }].concat(up > 40 ? [{ item: riseBox, radius: Math.min(Rise.r(46) * u, up / 2) }] : [])
    Item { id: blurBar; x: bar.side; y: bar.barY; width: bar.width - 2 * bar.side; height: bar.barH }

    // opened by pointing: gone a moment after the pointer leaves the bar's middle and the dashboard
    readonly property bool inside: riseHover.hovered || midArea.containsMouse
    onInsideChanged: if (inside) leave.stop(); else if (open && byPoint) leave.restart()
    Timer { id: leave; interval: 420; onTriggered: if (bar.byPoint && !bar.inside) bar.hide() }

    function menuAt(item, title, list) {
        if (!menu) return;
        const p = item.mapToItem(null, item.width / 2, 0);
        menu.popup(screen, Math.max(8, Math.min(sw - 300, p.x - menu.cardWidth / 2)), topSide ? p.y + item.height * u + 8 : sh - height + p.y - 6, { title: title, above: !topSide }, list);
    }
    function clockMenu() { menuAt(middle, Qt.formatDate(clock.date, "dddd, MMMM d"), [
        { label: "The dashboard", icon: "grid", run: () => bar.show() }, { label: "Draw on the screen", icon: "edit", run: () => { if (SettingsNav.riseDraw) SettingsNav.riseDraw.open(); } }, { label: "Notifications and calendar", icon: "bell", run: () => bar.calendarRequested() },
        { separator: true }, { label: "Date and time settings", icon: "gear", run: () => bar.settingsRequested("datetime") }]); }
    function statusMenu() { menuAt(status, "Quick settings", [
        { label: "Wi-Fi settings", icon: "wifi", run: () => bar.settingsRequested("wifi") }, { label: "Bluetooth settings", icon: "bt", run: () => bar.settingsRequested("bluetooth") },
        { label: "Sound settings", icon: "vol", run: () => bar.settingsRequested("sound") }, { label: "Power settings", icon: "power", run: () => bar.settingsRequested("power") },
        { separator: true }, { label: "On-screen keyboard", icon: "kbd", run: () => bar.keyboardRequested() }]); }
}
