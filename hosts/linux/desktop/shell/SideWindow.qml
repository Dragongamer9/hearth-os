// The side panel's window: glass at the right side, 570 wide as on the board, its three tabs, and the page that's open. Keys and a
// controller: Tab and the arrows go from one thing to the next, Enter presses, Ctrl+Tab (LB, RB) goes to the next tab, Esc closes
// what's open, then the panel. What it does is SidePanel.qml's (`sp`).
import QtQuick
import Quickshell
import Quickshell.Wayland
import "side.js" as S

PanelWindow {
    id: win
    property var sp: null
    readonly property alias page: loader.item
    screen: MainScreen.screen
    readonly property real sw: screen ? screen.width : 1920
    readonly property real sh: screen ? screen.height : 1080
    // as on the board on a 1080p screen; smaller on a small one, never wider than it
    readonly property real f: Math.max(0.62, Math.min(1.25, Math.min(sw / 1920, sh / 1080)))
    readonly property int edge: Math.round(Math.min(50 * f, sw * 0.03))
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-side"
    WlrLayershell.keyboardFocus: sp && (sp.boxing || sp.picking) ? WlrKeyboardFocus.None : WlrKeyboardFocus.Exclusive
    visible: !sp || !sp.boxing
    // a click beside it closes it, as with every panel; while a file is being picked everything else works as always
    mask: Region { item: win.sp && win.sp.picking ? card : all }
    Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = win; item.glass = card; item.radius = Qt.binding(() => Rise.r(46) * win.f); item.on = Qt.binding(() => win.visible && !Theme.glassOff && !Settings.reduceSeeThrough); } }

    Item {
        id: all
        anchors.fill: parent
        MouseArea { anchors.fill: parent; onClicked: win.sp.close() }
        FocusScope {
            id: card
            focus: true
            width: Math.min(Math.round(570 * win.f), win.sw - 2 * win.edge)
            x: win.sw - width - win.edge + slide; y: Math.round(DeskState.topInset + 36 * win.f)
            height: Math.min(Math.round(912 * win.f), win.sh - y - DeskState.bottomInset - Math.round(14 * win.f))
            property real slide: Theme.still ? 0 : 60
            opacity: Theme.still || slide === 0 ? 1 : 1 - slide / 60
            NumberAnimation on slide { running: !Theme.still; from: 60; to: 0; duration: 220; easing.type: Easing.OutCubic }
            Accessible.role: Accessible.Dialog; Accessible.name: "Side panel"
            Rectangle {
                anchors.fill: parent; radius: Rise.r(46) * win.f
                color: Rise.a(Rise.s, Settings.reduceSeeThrough ? 1 : DeskState.firebox ? 0.78 : 0.985)
                border.width: Rise.android ? 0 : 1.5; border.color: Rise.a(Rise.tx, 0.2)
            }
            MouseArea { anchors.fill: parent }
            Keys.onPressed: e => {
                const i = S.TABS.findIndex(t => t.id === win.sp.tab);
                if (e.key === Qt.Key_Escape) { if (!(win.page && win.page.back && win.page.back())) win.sp.close(); }
                else if ((e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) && (e.modifiers & Qt.ControlModifier)) win.sp.tab = S.TABS[(i + (e.key === Qt.Key_Backtab || e.modifiers & Qt.ShiftModifier ? 2 : 1)) % 3].id;
                else if (e.key === Qt.Key_PageDown || e.key === Qt.Key_PageUp) win.sp.tab = S.TABS[(i + (e.key === Qt.Key_PageUp ? 2 : 1)) % 3].id;
                else if (e.key === Qt.Key_Down || e.key === Qt.Key_Right) win.step(true);
                else if (e.key === Qt.Key_Up || e.key === Qt.Key_Left) win.step(false);
                else return;
                e.accepted = true;
            }
            Item {   // drawn at the board's size and scaled with the panel
                id: board
                width: 570; height: card.height / scale
                transformOrigin: Item.TopLeft; scale: card.width / 570
                Item {
                    id: tabs
                    x: 18; y: 18; width: 534; height: 64
                    RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "k" }
                    Row {
                        x: 6; y: 6; spacing: 4
                        Repeater {
                            model: S.TABS
                            delegate: Item {
                                id: tb
                                required property var modelData
                                readonly property bool lit: !!win.sp && win.sp.tab === modelData.id
                                width: (522 - 8) / 3; height: 52
                                activeFocusOnTab: true
                                Accessible.role: Accessible.PageTab; Accessible.name: modelData.t; Accessible.selected: lit
                                function go() { win.sp.tab = modelData.id; }
                                Keys.onReturnPressed: go()
                                Keys.onSpacePressed: go()
                                RiseFill { visible: tb.lit || ta.containsMouse; anchors.fill: parent; radius: Rise.pill(52); kind: tb.lit ? "on" : "k" }
                                Rectangle { visible: tb.activeFocus; anchors { fill: parent; margins: -3 } radius: Rise.pill(58); color: "transparent"; border.width: 2; border.color: Rise.tx }
                                Row {
                                    anchors.centerIn: parent; spacing: 10
                                    RiseIcon { name: tb.modelData.icon; size: 23; ink: tb.lit ? Rise.op : Rise.tx; anchors.verticalCenter: parent.verticalCenter }
                                    RiseText { text: tb.modelData.t; font.weight: Font.Bold; color: tb.lit ? Rise.op : Rise.tx; anchors.verticalCenter: parent.verticalCenter }
                                }
                                MouseArea { id: ta; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tb.go() }
                            }
                        }
                    }
                }
                Loader {
                    id: loader
                    x: 18; y: 96; width: 534; height: board.height - 96 - 18
                    focus: true
                    source: !win.sp ? "" : ({ ithil: "SideIthil.qml", translate: "SideTranslate.qml", phone: "SidePhone.qml" })[win.sp.tab]
                    onLoaded: { item.sp = win.sp; item.forceActiveFocus(); if (item.begin) item.begin(); }
                }
            }
        }
    }
    function step(on) {
        const now = card.Window.activeFocusItem || card, n = now.nextItemInFocusChain(on);
        if (n) n.forceActiveFocus(on ? Qt.TabFocusReason : Qt.BacktabFocusReason);
    }
}
