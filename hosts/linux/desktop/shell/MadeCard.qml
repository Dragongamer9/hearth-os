// A block your AI just made (Build anything board 5), over the Blocks editor's stage: the block itself, live; what you
// asked; that it runs on its own, so nothing else can break; what it asks to reach (Allow, Just this once, No); Keep
// this, Change it…, Try again, Undo and Share it with Hearth….
import QtQuick
import QtQuick.Layouts
import Quickshell

Item {
    id: mc
    property var made: null                  // {block, asks, asked}
    signal kept()
    signal changeIt(string words)            // back to Describe it with these words
    signal again(string words)               // ask the same again
    signal undone()
    signal shared()
    signal answered()                        // its ask was answered
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }
    Frame { anchors.fill: parent; rad: 34; solid: true }
    Flickable {
        anchors { fill: parent; margins: 30 }
        contentHeight: grid.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
        GridLayout {
            id: grid
            width: parent.width
            columns: width >= 820 ? 2 : 1
            columnSpacing: 40; rowSpacing: 20
            ColumnLayout {
                Layout.fillWidth: true; Layout.preferredWidth: 10; Layout.alignment: Qt.AlignTop
                spacing: 14
                Text { text: "MADE FOR YOU BY YOUR AI · NEW"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Bold; font.letterSpacing: 1.2 }
                Loader {
                    id: prev
                    Layout.fillWidth: true; Layout.preferredHeight: width * 0.52
                    active: !!mc.made
                    sourceComponent: Component { OwnBlock { blk: ({ block: "own:" + mc.made.block.id }); st: ({ corners: 22 }); ink: Theme.text; askHere: false } }
                }
                Text {
                    Layout.fillWidth: true; wrapMode: Text.WordWrap; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14
                    text: mc.made ? mc.made.block.name + " as a block on your desktop. Made by " + (mc.made.block.by || "your AI") + "; it's yours, no one else's desktop changes." : ""
                }
            }
            ColumnLayout {
                Layout.fillWidth: true; Layout.preferredWidth: 10; Layout.alignment: Qt.AlignTop
                spacing: 12
                Head { text: "WHAT YOU ASKED" }
                Text { Layout.fillWidth: true; wrapMode: Text.WordWrap; text: mc.made ? "\"" + mc.made.asked + "\"" : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 18 }
                Head { text: "IT RUNS ON ITS OWN, SO NOTHING ELSE CAN BREAK" }
                Repeater {
                    model: ["Its own small program: stopped by itself if it uses too much processor or memory", "Can't touch starting up, Hearth's system or your settings", "Turn it off any time in Settings › Your desktop › Your blocks"]
                    delegate: Text { required property var modelData; Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "✓  " + modelData; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                }
                Rectangle {
                    visible: !!mc.made && !!mc.made.asks
                    Layout.fillWidth: true; implicitHeight: askCol.implicitHeight + 32; radius: 20
                    color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14); border.width: 1; border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)
                    Column {
                        id: askCol
                        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
                        spacing: 8
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: mc.made && mc.made.asks ? mc.made.asks.title : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.DemiBold }
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: mc.made && mc.made.asks ? mc.made.asks.sub : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                        Flow {
                            width: parent.width; spacing: 8
                            Repeater {
                                model: [{ t: "Allow", a: "always" }, { t: "Just this once", a: "once" }, { t: "No", a: "no" }]
                                delegate: Btn {
                                    required property var modelData
                                    label: modelData.t; primary: modelData.a === "always"
                                    onClicked: {
                                        if (modelData.a !== "once") Quickshell.execDetached(ScreenLayout.layoutCmd(["block-allow", mc.made.block.id, modelData.a]));
                                        else if (prev.item) { prev.item.once = true; prev.item.look(); prev.item.once = false; }
                                        mc.answered();
                                    }
                                }
                            }
                        }
                    }
                }
                Flow {
                    Layout.fillWidth: true; spacing: 8
                    Btn { label: "Keep this"; primary: true; onClicked: mc.kept() }
                    Btn { label: "Change it…"; onClicked: mc.changeIt(mc.made.asked + ", and ") }
                    Btn { label: "Try again"; onClicked: mc.again(mc.made.asked) }
                    Btn { label: "Undo"; onClicked: mc.undone() }
                    Btn { label: "Share it with Hearth…"; onClicked: mc.shared() }
                }
            }
        }
    }
    component Head: Text { color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.2; topPadding: 4 }
    component Btn: Rectangle {
        id: bt
        property string label: ""
        property bool primary: false
        signal clicked()
        width: btT.implicitWidth + 30; height: 38; radius: 19
        color: primary ? Theme.accent : btMa.containsMouse ? Theme.tileOver : Theme.tile; border.width: primary ? 0 : 1; border.color: Theme.tileEdge
        Accessible.role: Accessible.Button; Accessible.name: label
        Text { id: btT; anchors.centerIn: parent; text: bt.label; color: bt.primary ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        MouseArea { id: btMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bt.clicked() }
    }
}
