// The lock screen's strip in the new Hearth look and the Android style (board 7): the battery, the next alarm, your password as
// shapes, unlock, Game Mode (opened once you've unlocked, never before), sleep and power (asked twice). It only draws and
// passes presses on: LockPassword.qml has what's typed, and Lock.qml checks it (PAM).
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import "rise.js" as R

Item {
    id: rs
    property var pw: null
    readonly property real f: Math.min(1.3, Math.max(0.62, width / 1240))
    readonly property int typed: pw ? (pw.preview ? 3 : pw.typed.length) : 0
    readonly property bool resting: DeskState.idle && typed === 0
    property double alarm: 0
    property bool askPower: false
    Process { id: next; running: !!rs.pw && !rs.pw.preview; command: ["hearth-time", "--next-alarm"]; stdout: StdioCollector { onStreamFinished: { try { rs.alarm = JSON.parse(text).at || 0; } catch (e) { rs.alarm = 0; } } } }
    readonly property var batt: UPower.displayDevice
    readonly property bool hasBatt: !!batt && batt.isLaptopBattery
    readonly property string say: !pw ? "" : pw.message || (askPower ? "Press power again to turn this PC off" : DeskState.gameAfterUnlock ? "Game Mode opens when you've unlocked" : pw.hint)
    opacity: resting ? 0 : 1
    Behavior on opacity { NumberAnimation { duration: Theme.still ? 0 : 400 } }

    Item {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 18 * rs.f }
        width: strip.width * rs.f; height: 84 * rs.f
        RiseText { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.top; bottomMargin: 14 } text: rs.say; font.pixelSize: 17; color: rs.pw && rs.pw.message ? "#ff9d9d" : Rise.tx }
        Rectangle {
            id: strip
            transformOrigin: Item.TopLeft; scale: rs.f
            width: row.implicitWidth + 24; height: 84; radius: 42
            color: Rise.a(Rise.s, 0.86); border.width: Rise.android ? 0 : 1.5; border.color: Rise.a(Rise.tx, 0.16)
            RowLayout {
                id: row
                anchors.centerIn: parent
                spacing: 10
                Item {
                    visible: rs.hasBatt; implicitWidth: 60; implicitHeight: 60
                    Accessible.name: "Battery"
                    RiseIcon { size: 60; tile: "on"; name: "" }
                    RiseText { anchors.centerIn: parent; anchors.verticalCenterOffset: 1; text: rs.hasBatt ? Math.round(rs.batt.percentage * 100) : ""; face: "digits"; font.pixelSize: text.length > 2 ? 19 : 24; color: Rise.op }
                }
                Item {
                    visible: rs.alarm > Date.now() && rs.alarm - Date.now() < 86400000
                    implicitWidth: al.implicitWidth + 40; implicitHeight: 60
                    RiseFill { anchors.fill: parent; radius: 30; kind: "q" }
                    Row { id: al; anchors.centerIn: parent; spacing: 9; RiseIcon { name: "bell"; size: 22 } RiseText { text: Qt.formatTime(new Date(rs.alarm), Settings.clock24 ? "HH:mm" : "h:mm AP"); font.weight: Font.Bold } }
                }
                Item {
                    id: box
                    implicitWidth: 420; implicitHeight: 60
                    Accessible.role: Accessible.EditableText; Accessible.name: "Password, " + rs.typed + " typed"
                    RiseFill { anchors.fill: parent; radius: 30; kind: "k" }
                    Rectangle { visible: !!rs.pw && rs.pw.message !== ""; anchors.fill: parent; radius: 30; color: "transparent"; border.width: 2; border.color: "#ff6b6b" }
                    MouseArea { anchors.fill: parent; enabled: !!rs.pw && !rs.pw.preview; onClicked: rs.pw.keys() }
                    RiseText { visible: rs.typed === 0; x: 24; anchors.verticalCenter: parent.verticalCenter; quiet: true; text: rs.pw && rs.pw.busy ? "Checking…" : "Password" }
                    Item {
                        x: 22; height: parent.height; width: parent.width - 86; clip: true
                        Row {
                            id: marks
                            anchors.verticalCenter: parent.verticalCenter; spacing: 11
                            x: Math.min(0, parent.width - width)
                            Repeater {
                                model: rs.typed
                                delegate: Shape {
                                    id: mk
                                    required property int index
                                    width: 19; height: 19
                                    preferredRendererType: Shape.CurveRenderer
                                    scale: 0; Component.onCompleted: scale = 1
                                    Behavior on scale { NumberAnimation { duration: Theme.still ? 0 : 160; easing.type: Easing.OutBack } }
                                    ShapePath { strokeWidth: -1; fillColor: [Rise.p, Rise.t, Rise.tx][mk.index % 3]
                                        PathSvg { path: mk.index % 3 === 0 ? "M5 0 L14 0 A5 5 0 0 1 19 5 L19 14 A5 5 0 0 1 14 19 L5 19 A5 5 0 0 1 0 14 L0 5 A5 5 0 0 1 5 0 Z" : mk.index % 3 === 1 ? (Rise.android ? R.scallop(19, 19, 6, 0.12) : R.arch(19, 19)) : R.scallop(19, 19, 1, 0) } }
                                }
                            }
                            Rectangle { width: 3; height: 26; radius: 1.5; anchors.verticalCenter: parent.verticalCenter; color: Rise.p; visible: rs.typed > 0 }
                        }
                    }
                    RiseButton { anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter } size: 48; kind: "on"; icon: "chev"; tip: "Unlock"; onClicked: if (rs.pw && !rs.pw.preview) rs.pw.unlock() }
                }
                RiseButton { visible: !Settings.gameModeOff; size: 60; icon: "pad"; kind: DeskState.gameAfterUnlock ? "on" : "q"; tip: "Game Mode, once you've unlocked"; onClicked: if (rs.pw && !rs.pw.preview) DeskState.gameAfterUnlock = !DeskState.gameAfterUnlock }
                RiseButton { size: 60; icon: "moon"; tip: "Sleep"; onClicked: if (rs.pw && !rs.pw.preview) Buttons.sleep("the lock screen") }
                RiseButton { size: 60; icon: "power"; tip: "Turn this PC off"; kind: rs.askPower ? "on" : "q"; onClicked: { if (!rs.pw || rs.pw.preview) return; if (rs.askPower) rs.pw.shutDown(); else { rs.askPower = true; calm.restart(); } } }
            }
        }
    }
    Timer { id: calm; interval: 5000; onTriggered: rs.askPower = false }
}
