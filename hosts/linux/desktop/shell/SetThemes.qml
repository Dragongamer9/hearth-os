// Hearth Settings › Personalization › Themes (docs/mockups/whole-themes/Themes.png): pick a theme and the whole desktop
// looks and works that way. The themes with their pictures, what switches (a part a theme doesn't have yet says so and
// can't be pressed), Switch to this theme (tried first: ThemeQuestion.qml asks), Make your own (today's desktop saved as
// a theme) and Find a theme. Nothing is written by opening this page.
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Themes"
    property string picked: ""
    property string words: ""
    property bool naming: false
    property var off: ({ colors: true })     // the parts left out of the switch ("Colors and wallpaper" starts off: yours stay)
    readonly property var all: Themes.themes
    readonly property var shown: all.filter(t => words === "" || (t.name + " " + t.about).toLowerCase().indexOf(words.toLowerCase()) >= 0)
    readonly property var pick: Themes.find(picked) || all.find(t => !t.inUse) || null
    readonly property bool goingHome: !!pick && (pick.id === "hearth" || pick.usedBefore)
    function has(g) { return !!pick && pick.groups.indexOf(g) >= 0; }
    function picture(t) { return t.mine ? "" : Qt.resolvedUrl("images/themes/" + t.id + ".jpg"); }
    function parts() { return pick.groups.filter(g => !off[g]); }
    Component.onCompleted: Themes.refresh()

    component Picture: Rectangle {
        property var theme: null
        radius: Theme.r(14); color: Theme.bg2; clip: true
        Image { id: im; anchors.fill: parent; source: parent.theme ? page.picture(parent.theme) : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true; sourceSize.width: 960; mipmap: true }
        LayoutMini { visible: im.status !== Image.Ready; anchors { fill: parent; margins: 3 } lay: parent.theme ? parent.theme.layout : null }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        SetField { Layout.fillWidth: true; placeholder: "Find a theme"; onTextChanged: page.words = text.trim() }
        SetButton { icon: "plus"; text: "Make your own"; onActivated: { page.naming = !page.naming; if (page.naming) nameField.forceActiveFocus(); } }
    }
    RowLayout {
        visible: page.naming
        Layout.fillWidth: true
        spacing: 10
        SetField { id: nameField; Layout.fillWidth: true; placeholder: "A name for your desktop as it is now"; onSubmitted: t => save.activated() }
        SetButton { id: save; primary: true; text: "Save"; onActivated: { if (nameField.text.trim() === "") return; Themes.save(nameField.text.trim()); nameField.text = ""; page.naming = false; } }
        SetButton { ghost: true; text: "Cancel"; onActivated: page.naming = false }
    }
    Text {
        visible: Themes.problem !== ""
        Layout.fillWidth: true
        text: Themes.problem; color: Theme.danger; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap
    }

    GridLayout {
        Layout.fillWidth: true
        columns: page.width > 940 ? 2 : 1
        columnSpacing: 26; rowSpacing: 22

        GridLayout {
            id: cards
            Layout.fillWidth: true; Layout.alignment: Qt.AlignTop
            columns: Math.max(1, Math.floor(width / 270))
            columnSpacing: 18; rowSpacing: 22
            Repeater {
                model: page.shown
                Item {
                    id: tc
                    required property var modelData
                    readonly property bool on: !!page.pick && page.pick.id === modelData.id
                    Layout.fillWidth: true; Layout.preferredWidth: 1
                    implicitHeight: pic.height + 58
                    activeFocusOnTab: true
                    Keys.onReturnPressed: page.picked = modelData.id
                    Keys.onSpacePressed: page.picked = modelData.id
                    Picture { id: pic; theme: tc.modelData; x: 5; y: 5; width: parent.width - 10; height: width * 9 / 16 }
                    Rectangle {
                        anchors { fill: pic; margins: -5 }
                        color: "transparent"; radius: Theme.r(18)
                        border.width: tc.on || tc.activeFocus ? 3 : tcArea.containsMouse ? 1 : 0
                        border.color: tc.on ? Theme.accent : tc.activeFocus ? Theme.text : Theme.muted
                    }
                    Column {
                        anchors { left: parent.left; leftMargin: 8; right: chip.left; rightMargin: 8; top: pic.bottom; topMargin: 11 }
                        Text { width: parent.width; elide: Text.ElideRight; text: tc.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold }
                        Text { width: parent.width; elide: Text.ElideRight; text: tc.modelData.about || "Yours"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    }
                    Rectangle {
                        id: chip
                        anchors { right: parent.right; rightMargin: 6; top: pic.bottom; topMargin: 15 }
                        visible: tc.modelData.inUse || tc.on
                        width: visible ? ct.implicitWidth + 24 : 0; height: 28; radius: 14
                        color: tc.modelData.inUse ? Theme.accent : Theme.panel2
                        Text { id: ct; anchors.centerIn: parent; text: tc.modelData.inUse ? "In use" : "Picked"; color: tc.modelData.inUse ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                    }
                    MouseArea { id: tcArea; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: page.picked = tc.modelData.id }
                }
            }
            // More in the Hearth Store: each opens there to Get; one that isn't in the Store's list yet says so
            ColumnLayout {
                readonly property var left: Themes.more.filter(m => !m.have)
                visible: left.length > 0 && page.words === ""
                Layout.columnSpan: cards.columns; Layout.fillWidth: true; Layout.topMargin: 14
                spacing: 12
                Text { text: "More in the Hearth Store"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Flow {
                    Layout.fillWidth: true
                    spacing: 10
                    Repeater {
                        model: parent.parent.left
                        SetButton {
                            required property var modelData
                            text: modelData.name
                            enabled: modelData.inStore
                            opacity: enabled ? 1 : 0.5
                            onActivated: Quickshell.execDetached(["hearth-store-app", "--app", modelData.app])
                        }
                    }
                }
                Text { visible: parent.left.some(m => !m.inStore); Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "The dim ones aren't in the Hearth Store on this PC yet. Open the Store to look for new things."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
            }
            Text { visible: page.shown.length === 0 && page.all.length > 0; text: "No theme is called that."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
        }

        Rectangle {
            visible: !!page.pick
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: page.width <= 940
            Layout.preferredWidth: 370
            implicitHeight: side.implicitHeight + 40
            radius: Theme.r(18); color: Theme.panel; border.width: 1; border.color: Theme.line
            ColumnLayout {
                id: side
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 20 }
                spacing: 12
                Text { Layout.fillWidth: true; text: page.pick ? page.pick.name : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold; elide: Text.ElideRight }
                Picture { theme: page.pick; Layout.fillWidth: true; Layout.preferredHeight: width * 9 / 16 }
                Text { visible: !page.goingHome; text: "What switches"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
                Repeater {
                    model: page.goingHome ? [] : Themes.groups
                    SetSwitch {
                        required property var modelData
                        inset: true
                        showState: false
                        title: modelData.name
                        enabled: page.has(modelData.id)
                        opacity: enabled ? 1 : 0.5
                        sub: enabled ? "" : "Not ready in this theme yet"
                        checked: enabled && !page.off[modelData.id]
                        onToggled: on => { const o = Object.assign({}, page.off); if (on) delete o[modelData.id]; else o[modelData.id] = true; page.off = o; }
                    }
                }
                SetButton {
                    Layout.fillWidth: true
                    primary: true
                    opacity: enabled ? 1 : 0.5
                    enabled: !!page.pick && !page.pick.inUse && !Themes.busy && Themes.trying === null && (page.goingHome || page.parts().length > 0)
                    text: page.pick && page.pick.inUse ? "In use" : Themes.trying !== null ? "Answer the question first" : !page.goingHome && page.pick && page.parts().length === 0 ? "Pick something to switch" : "Switch to this theme"
                    onActivated: Themes.use(page.pick.id, page.goingHome ? [] : page.parts())
                }
                SetButton { visible: !!page.pick && page.pick.mine && !page.pick.inUse; Layout.fillWidth: true; ghost: true; icon: "trash"; text: "Delete this theme"; onActivated: { Themes.remove(page.pick.id); page.picked = ""; } }
                Text {
                    Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                    text: page.goingHome ? "Everything goes back to how you left it here. Your open apps stay open." : "Your open apps stay open. Hearth keeps your own setup, so switching back puts everything where it was."
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                }
                Text { visible: text !== ""; Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; text: page.pick ? page.pick.credit || "" : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
        }
    }
}
