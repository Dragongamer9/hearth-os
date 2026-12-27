// One line of the move's cards: a round mark, what it is, a few words, and at the end how it's going (a bar while it's being got) or a button.
//   kind: "ok" | "mid" | "get" | "no"
import QtQuick

Item {
    id: l
    property string kind: "ok"
    property string title
    property string text
    property string value
    property real part: -1                  // 0 to 1: the bar; -1: none
    property string button                  // what the person has to do ("" = nothing)
    property alias buttonItem: btn
    property bool line: true                // a line under it
    signal pressed()
    readonly property color warm: Qt.colorEqual(Theme.accent, "#ff8a3d") ? "#ffae52" : Theme.accent
    readonly property color tone: kind === "ok" ? SetStyle.ok : kind === "no" ? Theme.danger : warm
    implicitHeight: Math.max(36, words.implicitHeight, btn.visible ? btn.height : 0) + 27
    Rectangle {
        id: mark
        anchors.verticalCenter: words.verticalCenter
        width: 36; height: 36; radius: 18
        color: Qt.rgba(l.tone.r, l.tone.g, l.tone.b, 0.16)
        Icon { anchors.centerIn: parent; size: 20; color: l.tone; name: l.kind === "ok" ? "check" : l.kind === "get" ? "download" : l.kind === "no" ? "close" : "warn" }
    }
    Column {
        id: words
        anchors { left: mark.right; leftMargin: 18; right: end.left; rightMargin: end.width > 0 ? 24 : 0; verticalCenter: parent.verticalCenter; verticalCenterOffset: -0.5 }
        spacing: 3
        Text { width: parent.width; text: l.title; color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; wrapMode: Text.WordWrap }
        Text { width: parent.width; text: l.text; color: Theme.muted; font.family: Theme.font; font.pixelSize: 17; wrapMode: Text.WordWrap }
    }
    Row {
        id: end
        anchors { right: parent.right; verticalCenter: words.verticalCenter }
        Rectangle {
            visible: l.part >= 0
            anchors.verticalCenter: parent.verticalCenter
            width: 250; height: 8; radius: 4; clip: true
            color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.08)
            Rectangle {
                height: parent.height; radius: 4
                width: parent.width * Math.max(0, Math.min(1, l.part))
                Behavior on width { enabled: !Theme.still; NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: Qt.colorEqual(Theme.accent, "#ff8a3d") ? "#ff7a2e" : Theme.accent }
                    GradientStop { position: 1; color: Qt.colorEqual(Theme.accent, "#ff8a3d") ? "#ffa34b" : Qt.lighter(Theme.accent, 1.1) }
                }
            }
        }
        Text {
            visible: l.value !== "" && l.button === ""
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(150, implicitWidth); horizontalAlignment: Text.AlignRight
            text: l.value; color: l.kind === "ok" ? SetStyle.ok : Theme.muted; font.family: Theme.font; font.pixelSize: 18; font.weight: Font.DemiBold
        }
        MoveButton { id: btn; visible: l.button !== ""; main: true; small: true; text: l.button; onPressed: l.pressed() }
    }
    Rectangle { visible: l.line; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.06) }
}
