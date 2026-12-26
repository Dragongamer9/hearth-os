// Hearth Recovery's main screen for Hearth OS from scratch (docs/mockups/move-from-debian/5-recovery.png): the same health check, tools and
// ways of using it as shell.qml's, drawn as that board. shell.qml shows it when the engine says the Hearth OS on the drive is put back from
// this USB stick ("offline"); for Hearth OS on Debian its own screen stays as it was.
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes

Item {
    id: board
    required property var app              // shell.qml: its state, activate(), colours
    required property var win              // ... and its window: `u` is the screen's size against 1920 x 1080
    readonly property real u: win.u
    readonly property color warm: "#ffae52"
    readonly property color okay: "#7fd88f"
    readonly property color no: "#ff5d5d"
    readonly property var items: app.pg.items
    readonly property var fx: app.health && app.health.fix ? app.health.fix : null
    // What couldn't be told comes last: what was found is what matters.
    readonly property var checks: app.health && app.health.checks ? app.health.checks.filter(c => c.state !== "unknown").concat(app.health.checks.filter(c => c.state === "unknown")) : []
    readonly property var focused: items[app.sel] && !items[app.sel].fix ? items[app.sel] : null
    // The controller's own presses, and the arrows', move the orange ring; the mouse and a finger press right away.

    // Where each button is, as a part of the screen (for a test's pretend finger).
    function spots() {
        const at = (n, i) => { const p = i.mapToItem(null, i.width / 2, i.height / 2); return [n, p.x / board.width, p.y / board.height]; };
        const v = fx ? [at(fx.button, go)] : [];
        for (let i = 0; i < tools.count; i++) { const t = tools.itemAt(i); if (t && t.visible) v.push(at(t.modelData.short || t.modelData.label, t)); }
        return v;
    }
    component Glow: Shape {
        id: glow
        property real cx
        property real cy
        property real rx
        property real ry
        anchors.fill: parent
        ShapePath {
            strokeWidth: -1
            fillGradient: RadialGradient {
                centerX: glow.cx; centerY: glow.cy; focalX: glow.cx; focalY: glow.cy; centerRadius: glow.rx
                GradientStop { position: 0; color: Qt.rgba(1, 0.54, 0.24, 0.20) }
                GradientStop { position: 0.35; color: Qt.rgba(1, 0.54, 0.24, 0.11) }
                GradientStop { position: 0.66; color: Qt.rgba(1, 0.54, 0.24, 0) }
            }
            startX: 0; startY: 0
            PathLine { x: glow.width; y: 0 }
            PathLine { x: glow.width; y: glow.height }
            PathLine { x: 0; y: glow.height }
            PathLine { x: 0; y: 0 }
        }
    }
    component Ico: Image {
        property string name
        property real size: 26 * board.u
        source: Qt.resolvedUrl("icons/" + name + ".svg")
        width: size; height: size
        sourceSize: Qt.size(Math.ceil(size * 2), Math.ceil(size * 2))
    }
    component Words: Text { font.family: "Inter" }
    component Eye: Words {
        color: board.warm
        font.pixelSize: 17 * board.u; font.weight: Font.Bold; font.letterSpacing: 2.7 * board.u
    }
    component Pill: Rectangle {
        id: pill
        property string icon
        property string label
        radius: height / 2
        color: Qt.rgba(1, 1, 1, 0.055)
        implicitHeight: 44 * board.u
        implicitWidth: pillRow.implicitWidth + 40 * board.u
        Row {
            id: pillRow
            anchors.centerIn: parent
            spacing: 10 * board.u
            Ico { name: pill.icon; size: 25 * board.u; anchors.verticalCenter: parent.verticalCenter }
            Words { text: pill.label; color: board.app.text; font.pixelSize: 19 * board.u; anchors.verticalCenter: parent.verticalCenter }
        }
    }
    component Hint: Row {
        id: hint
        property string key
        property string label
        spacing: 8 * board.u
        Rectangle {
            width: 34 * board.u; height: width; radius: width / 2; color: Qt.rgba(1, 1, 1, 0.1)
            Words { anchors.centerIn: parent; text: hint.key; color: board.app.text; font.pixelSize: 16 * board.u; font.weight: Font.Bold }
        }
        Words { text: hint.label; color: board.app.muted; font.pixelSize: 19 * board.u; anchors.verticalCenter: parent.verticalCenter }
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: "#17110e" }
            GradientStop { position: 1; color: "#0f0b09" }
        }
    }
    Glow { cx: width * 0.78; cy: height * 0.6; rx: 1250 * board.u }
    Glow { cx: width * 0.5; cy: height * 1.1; rx: 1000 * board.u }

    // ---- the top line
    Row {
        id: topRow
        anchors { left: parent.left; leftMargin: 70 * board.u; top: parent.top; topMargin: 34 * board.u }
        spacing: 16 * board.u
        Image { source: Qt.resolvedUrl("icons/mark.svg"); width: 46 * board.u; height: width; sourceSize: Qt.size(Math.ceil(width * 2), Math.ceil(width * 2)); fillMode: Image.PreserveAspectFit }
        Words { text: "Hearth Recovery"; color: board.app.text; font.pixelSize: 25 * board.u; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
        Words { text: "Repair the Hearth OS on this PC"; color: board.app.muted; font.pixelSize: 20 * board.u; anchors.verticalCenter: parent.verticalCenter }
    }
    Row {
        anchors { right: parent.right; rightMargin: 70 * board.u; verticalCenter: topRow.verticalCenter }
        spacing: 12 * board.u
        Pill { icon: "usb"; label: "No internet needed" }
        Pill { icon: "pad"; label: board.app.pads > 1 ? board.app.pads + " controllers" : board.app.pads === 1 ? "Controller" : "No controller" }
    }

    // ---- left: what was found
    Column {
        id: leftCol
        x: 88 * board.u; y: 138 * board.u
        width: (board.width - 176 * board.u) * 0.453
        Eye { text: "HEALTH CHECK" }
        Item { width: 1; height: 12 * board.u }
        Words {
            width: parent.width; wrapMode: Text.WordWrap; lineHeight: 1.05
            text: !board.app.health ? "Checking this PC…" : board.app.health.error ? "The check couldn't finish" : board.app.health.title
            color: board.app.text; font.pixelSize: 52 * board.u; font.weight: Font.Bold; font.letterSpacing: -1.2 * board.u
        }
        Words {
            width: parent.width; wrapMode: Text.WordWrap; topPadding: 12 * board.u
            visible: !board.app.health || !!board.app.health.error
            text: !board.app.health ? "Looking at the drive and the last starts. Nothing is changed." : board.app.health.error ? board.app.health.error.charAt(0).toUpperCase() + board.app.health.error.slice(1) + ". The tools on the right still work." : ""
            color: board.app.muted; font.pixelSize: 20 * board.u
        }
        Item { width: 1; height: 20 * board.u }
        Repeater {
            model: board.checks
            delegate: Item {
                id: chk
                required property var modelData
                required property int index
                width: leftCol.width
                height: Math.max(36 * board.u, words.implicitHeight) + 27 * board.u
                readonly property color tint: modelData.state === "ok" ? board.okay : modelData.state === "bad" ? board.no : modelData.state === "warn" ? board.warm : board.app.muted
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 36 * board.u; height: width; radius: width / 2
                    color: Qt.rgba(chk.tint.r, chk.tint.g, chk.tint.b, 0.16)
                    Ico { anchors.centerIn: parent; size: 20 * board.u; name: chk.modelData.state === "ok" ? "check" : chk.modelData.state === "bad" ? "x" : chk.modelData.state === "warn" ? "warn" : "ask" }
                }
                Column {
                    id: words
                    anchors { left: parent.left; leftMargin: 54 * board.u; right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 3 * board.u
                    Words { width: parent.width; text: chk.modelData.title; color: board.app.text; font.pixelSize: 20 * board.u; font.weight: Font.DemiBold; elide: Text.ElideRight }
                    Words { width: parent.width; text: chk.modelData.detail || ""; visible: text !== ""; color: board.app.muted; font.pixelSize: 17 * board.u; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight }
                }
                Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; visible: chk.index < board.checks.length - 1; color: Qt.rgba(1, 1, 1, 0.06) }
            }
        }
    }
    // What the new tool is for; when another tool has the ring, what that one does.
    Rectangle {
        id: about
        anchors { left: leftCol.left; right: leftCol.right; bottom: parent.bottom; bottomMargin: 88 * board.u }
        height: aboutCol.implicitHeight + 56 * board.u
        visible: y > leftCol.y + leftCol.height + 8 * board.u
        radius: 22 * board.u
        color: Qt.rgba(0.149, 0.114, 0.094, 0.78)
        border.color: Qt.rgba(1, 0.54, 0.24, 0.12)
        Column {
            id: aboutCol
            anchors { left: parent.left; right: parent.right; margins: 32 * board.u; verticalCenter: parent.verticalCenter }
            spacing: 8 * board.u
            readonly property var it: board.focused && board.focused.act !== "resetsystem" ? board.focused : null
            Words { width: parent.width; text: aboutCol.it ? aboutCol.it.label : "New: Put the system settings back"; color: board.app.text; font.pixelSize: 20 * board.u; font.weight: Font.DemiBold; elide: Text.ElideRight }
            Words {
                width: parent.width; wrapMode: Text.WordWrap; lineHeight: 1.25
                text: aboutCol.it ? (aboutCol.it.sub || "") : "For a PC that broke after changing something in the system. Accounts, passwords, Wi-Fi and the PC's name stay; everything else in the system's own settings goes back to how Hearth comes. A copy is kept. Files and apps aren't touched."
                visible: text !== ""
                color: board.app.muted; font.pixelSize: 18 * board.u
            }
        }
    }

    // ---- right: the suggested fix, and the tools
    Column {
        id: rightCol
        anchors { right: parent.right; rightMargin: 88 * board.u }
        y: 138 * board.u
        width: (board.width - 176 * board.u) * 0.4954
        Rectangle {
            width: parent.width
            visible: !!board.app.health && !board.app.health.error
            height: visible ? fixCol.implicitHeight + 70 * board.u : 0
            radius: 22 * board.u
            color: board.fx ? Qt.rgba(0.259, 0.149, 0.094, 0.62) : Qt.rgba(0.149, 0.114, 0.094, 0.78)
            border.color: board.fx ? Qt.rgba(1, 0.54, 0.24, 0.3) : Qt.rgba(1, 0.54, 0.24, 0.12)
            Column {
                id: fixCol
                anchors { left: parent.left; right: parent.right; margins: 40 * board.u; verticalCenter: parent.verticalCenter }
                Eye { text: board.fx ? "SUGGESTED FIX" : "NOTHING TO FIX"; color: board.fx ? board.warm : board.okay }
                Item { width: 1; height: 12 * board.u }
                Words { width: parent.width; wrapMode: Text.WordWrap; text: board.fx ? board.fx.title : "Hearth OS looks fine from here"; color: board.app.text; font.pixelSize: 36 * board.u; font.weight: Font.Bold; font.letterSpacing: -0.5 * board.u }
                Words { width: parent.width; wrapMode: Text.WordWrap; topPadding: 12 * board.u; lineHeight: 1.25; text: board.fx ? board.fx.body : "If something still isn't right, send the logs or try one of the tools below."; color: board.app.muted; font.pixelSize: 20 * board.u }
                Item { width: 1; height: board.fx ? 26 * board.u : 0 }
                Item {
                    visible: !!board.fx
                    width: go.width; height: visible ? go.height : 0
                    Repeater {
                        // the soft light around it
                        model: board.app.sel === 0 ? 15 : 0
                        Rectangle {
                            required property int index
                            anchors { fill: go; margins: -(9 + index * 3) * board.u; topMargin: -(3 + index * 3) * board.u; bottomMargin: -(13 + index * 3) * board.u }
                            radius: height / 2; color: "transparent"; border.width: 3 * board.u; border.color: Qt.rgba(1, 0.54, 0.24, 0.17 * Math.pow(1 - index / 15, 2))
                        }
                    }
                    Rectangle { visible: board.app.sel === 0; anchors { fill: go; margins: -6 * board.u } radius: height / 2; color: "transparent"; border.color: "#ff9a52"; border.width: 3 * board.u }
                    Rectangle {
                        id: go
                        width: goText.implicitWidth + 76 * board.u; height: 66 * board.u; radius: height / 2
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0; color: "#ff7a2e" }
                            GradientStop { position: 1; color: "#ffa34b" }
                        }
                        Words { id: goText; anchors.centerIn: parent; text: board.fx ? board.fx.button : ""; color: "#2a1206"; font.pixelSize: 23 * board.u; font.weight: Font.Bold }
                        MouseArea { anchors.fill: parent; onClicked: board.app.activate(0) }
                    }
                }
            }
        }
        Item { width: 1; height: 26 * board.u }
        Eye { text: "OTHER TOOLS"; color: board.app.muted }
        Item { width: 1; height: 12 * board.u }
        Grid {
            columns: 2
            columnSpacing: 12 * board.u; rowSpacing: 12 * board.u
            Repeater {
                id: tools
                model: board.items
                delegate: Rectangle {
                    id: tool
                    required property var modelData
                    required property int index
                    readonly property bool lit: board.app.sel === index
                    visible: !modelData.fix
                    width: (rightCol.width - 12 * board.u) / 2; height: 78 * board.u
                    radius: 16 * board.u
                    opacity: modelData.off ? 0.45 : 1
                    color: Qt.rgba(0.188, 0.129, 0.098, 0.7)
                    border.color: lit ? "#ff9a52" : Qt.rgba(1, 0.54, 0.24, 0.12)
                    border.width: lit ? 3 * board.u : 1
                    Rectangle {
                        id: chip
                        anchors { left: parent.left; leftMargin: 20 * board.u; verticalCenter: parent.verticalCenter }
                        width: 46 * board.u; height: width; radius: 14 * board.u; color: Qt.rgba(1, 0.54, 0.24, 0.14)
                        Ico { anchors.centerIn: parent; name: tool.modelData.board || tool.modelData.icon; size: 27 * board.u }
                    }
                    Words {
                        anchors { left: chip.right; leftMargin: 18 * board.u; right: parent.right; rightMargin: 16 * board.u; verticalCenter: parent.verticalCenter }
                        text: tool.modelData.short || tool.modelData.label
                        color: tool.modelData.danger ? "#ff8a80" : board.app.text
                        font.pixelSize: 20 * board.u; elide: Text.ElideRight
                    }
                    MouseArea { anchors.fill: parent; onClicked: board.app.activate(tool.index) }
                }
            }
        }
    }

    // ---- what the buttons do
    Words {
        anchors { left: parent.left; leftMargin: 88 * board.u; bottom: parent.bottom; bottomMargin: 37 * board.u; right: hints.left; rightMargin: 40 * board.u }
        text: board.app.padProblem ? board.app.padProblem : board.app.pads === 0 ? "No controller? Volume buttons move, Power selects. Touch works too." : ""
        color: board.app.muted; font.pixelSize: 17 * board.u; elide: Text.ElideRight
    }
    Row {
        id: hints
        anchors { right: parent.right; rightMargin: 70 * board.u; bottom: parent.bottom; bottomMargin: 26 * board.u }
        spacing: 28 * board.u
        Hint { key: "A"; label: "Select" }
        Hint { key: "B"; label: "Back" }
        Hint { key: "Y"; label: "Check again"; TapHandler { onTapped: board.app.key("y") } }
    }
}
