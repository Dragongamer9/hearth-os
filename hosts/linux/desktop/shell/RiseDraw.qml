// Drawing on the screen (board 6 of docs/mockups/mantel-rise and android-style): a pen, an arrow, a box, a spotlight, zoom and an
// eraser over whatever is on the screen, four colors, undo, a picture of it, and done. The bar swells to hold the tools
// (RiseBar.qml, RiseDrawTools.qml). Nothing is kept: closing it wipes the screen clean; a picture goes with your screenshots.
//   quickshell ipc -p <shell folder> call draw toggle | open | close        Super+Shift+D
// Keys: 1-6 the tools, Ctrl+Z undo, the wheel the spotlight's size, Esc done.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "rise-draw.js" as D

Scope {
    id: dr
    property bool on: false
    property string tool: "pen"          // what a drag does: pen | arrow | box | erase
    property bool spot: false            // the light on one place, the rest darker
    property bool spotSet: false         // it stays where you put it; until then it follows the pointer
    property real spotX: 0
    property real spotY: 0
    property real spotR: 176
    property int zoom: 1                 // 1, 2, 3 times
    property real zx: 0
    property real zy: 0
    property color ink: D.INKS[0]
    property string inkHex: D.INKS[0]
    property var strokes: []
    property var undone: []              // the lists before each change, for Undo
    property bool picture: false         // a picture of it is being taken: the tools step aside
    signal changed()
    onOnChanged: if (!on) wipe()
    function wipe() { strokes = []; undone = []; spot = false; spotSet = false; zoom = 1; tool = "pen"; }
    function open() { if (Rise.on && DeskState.riseBar) on = true; else SettingsNav.toast("Drawing on the screen comes with the Mantel Rise and Android style themes"); }
    function close() { on = false; }
    function toggle() { on ? close() : open(); }
    function pick(id) {
        if (id === "spot") { spot = !spot; spotSet = false; if (spot && surface.item) { spotX = surface.item.px; spotY = surface.item.py; } }
        else if (id === "zoom") { if (zoom === 1 && surface.item) surface.item.fresh(); zoom = zoom >= 3 ? 1 : zoom + 1; }
        else tool = id;
    }
    function put(list) { undone = undone.concat([strokes]).slice(-60); strokes = list; changed(); }
    function undo() { if (!undone.length) return; strokes = undone[undone.length - 1]; undone = undone.slice(0, -1); changed(); }
    function save() { picture = true; shoot.restart(); }
    Timer { id: shoot; interval: 420; onTriggered: { Quickshell.execDetached(["sh", Quickshell.shellDir + "/../open.sh", "screenshot"]); after.restart(); } }
    Timer { id: after; interval: 1100; onTriggered: dr.picture = false }
    IpcHandler {
        target: "draw"
        function toggle(): void { dr.toggle(); }
        function open(): void { dr.open(); }
        function close(): void { dr.close(); }
        // for the checks' pictures: strokes given as JSON {"list": [...]} (a bare list is split up by quickshell's own command line), the spotlight put somewhere
        function strokes(json: string): void { try { dr.strokes = JSON.parse(json).list; dr.changed(); } catch (e) {} }
        function light(x: real, y: real): void { dr.spot = true; dr.spotSet = true; dr.spotX = x; dr.spotY = y; dr.changed(); }
        function state(): string { return JSON.stringify({ on: dr.on, tool: dr.tool, strokes: dr.strokes.length, zoom: dr.zoom, spot: dr.spot }); }
    }
    Component.onCompleted: SettingsNav.riseDraw = dr

    LazyLoader {
        id: surface
        active: dr.on
        PanelWindow {
            id: win
            screen: MainScreen.screen
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            color: "transparent"
            // under the bar (which holds the tools), over everything else
            WlrLayershell.layer: WlrLayer.Top
            WlrLayershell.namespace: "hearth-draw"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
            property real px: width / 2
            property real py: height / 2
            // zoomed, a still picture of the screen is what's drawn on (RiseShot.qml); the drawing steps aside while it's taken
            property bool hiding: false
            function fresh() { if (!shot.item) return; hiding = true; grab.restart(); }
            Timer { id: grab; interval: 70; onTriggered: { shot.item.take(); back.restart(); } }
            Timer { id: back; interval: 120; onTriggered: win.hiding = false }
            function at(x, y) { return dr.zoom === 1 ? Qt.point(x, y) : Qt.point(dr.zx + (x - dr.zx) / dr.zoom, dr.zy + (y - dr.zy) / dr.zoom); }

            Item {
                id: keys
                anchors.fill: parent
                focus: true
                Keys.onPressed: e => {
                    if (e.key === Qt.Key_Escape) dr.close();
                    else if (e.key === Qt.Key_Z && (e.modifiers & Qt.ControlModifier)) dr.undo();
                    else if (e.key >= Qt.Key_1 && e.key <= Qt.Key_6) dr.pick(D.TOOLS[e.key - Qt.Key_1].id);
                    else return;
                    e.accepted = true;
                }
                Component.onCompleted: forceActiveFocus()
                Item {
                    anchors.fill: parent
                    transform: Scale { origin.x: dr.zx; origin.y: dr.zy; xScale: dr.zoom; yScale: dr.zoom }
                    Loader { id: shot; anchors.fill: parent; source: "RiseShot.qml"; visible: dr.zoom > 1; onLoaded: item.screen = Qt.binding(() => win.screen) }
                }
                Canvas {   // the spotlight: everything else half dark, a white ring round it
                    id: light
                    anchors.fill: parent
                    visible: dr.spot && !win.hiding
                    readonly property string where: dr.spot + "/" + Math.round(dr.spotX) + "/" + Math.round(dr.spotY) + "/" + dr.spotR
                    onWhereChanged: requestPaint()
                    onVisibleChanged: if (visible) requestPaint()
                    onPaint: {
                        const g = getContext("2d"); g.reset();
                        g.fillStyle = "rgba(12,5,16,0.5)"; g.fillRect(0, 0, width, height);
                        g.globalCompositeOperation = "destination-out"; g.beginPath(); g.arc(dr.spotX, dr.spotY, dr.spotR, 0, Math.PI * 2); g.fillStyle = "#000"; g.fill();
                        g.globalCompositeOperation = "source-over"; g.beginPath(); g.arc(dr.spotX, dr.spotY, dr.spotR, 0, Math.PI * 2); g.lineWidth = 4; g.strokeStyle = "#ffffff"; g.stroke();
                    }
                }
                Item {
                    id: board
                    anchors.fill: parent
                    transform: Scale { origin.x: dr.zx; origin.y: dr.zy; xScale: dr.zoom; yScale: dr.zoom }
                    Canvas {
                        id: page
                        anchors.fill: parent
                        visible: !win.hiding
                        property var now: null
                        onPaint: { const g = getContext("2d"); g.reset(); D.paint(g, now ? dr.strokes.concat([now]) : dr.strokes); }
                        Connections { target: dr; function onChanged() { page.requestPaint(); } }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.CrossCursor
                    onPositionChanged: m => {
                        win.px = m.x; win.py = m.y;
                        if (dr.spot && !dr.spotSet) { dr.spotX = m.x; dr.spotY = m.y; }
                        if (!pressed) { if (dr.zoom > 1 && !page.now) { dr.zx = m.x; dr.zy = m.y; } return; }
                        const p = win.at(m.x, m.y);
                        if (dr.tool === "erase") { const l = D.erase(dr.strokes, p.x, p.y, 16); if (l.length !== dr.strokes.length) dr.put(l); }
                        else if (page.now) { page.now = D.add(page.now, p.x, p.y); page.requestPaint(); }
                    }
                    onPressed: m => {
                        if (dr.spot && !dr.spotSet) { dr.spotSet = true; return; }
                        const p = win.at(m.x, m.y);
                        if (dr.tool === "erase") { const l = D.erase(dr.strokes, p.x, p.y, 16); if (l.length !== dr.strokes.length) dr.put(l); return; }
                        page.now = { t: dr.tool, c: dr.inkHex, w: 12 / dr.zoom, pts: [p.x, p.y] };
                    }
                    onReleased: { const s = page.now; page.now = null; if (s && D.worth(s)) dr.put(dr.strokes.concat([s])); else page.requestPaint(); }
                    onWheel: w => { if (dr.spot) dr.spotR = Math.max(60, Math.min(520, dr.spotR + (w.angleDelta.y > 0 ? 16 : -16))); }
                }
            }
        }
    }
}
