// The side panel's Ithil (board 9): ask, or tell it what to do. What this PC can do itself it does at once and says how things are
// now; the rest goes to Ithil, wherever she's running. An answer can come with cards: every button on one does what it says.
import QtQuick
import "side.js" as S

Item {
    id: pg
    property var sp: null
    property bool menu: false
    function begin() { sp.lookForHer(); input.forceActiveFocus(); down.restart(); }
    function back() { if (sp.asking) { sp.asking = null; input.forceActiveFocus(); return true; } return false; }
    function put(what, text) { input.text = text; }
    function go() { if (sp.ask(input.text)) input.text = ""; }
    function talk() { sp.hear("ithil", "auto", t => { input.text = (input.text === "" ? "" : input.text + " ") + t; input.forceActiveFocus(); }, r => sp.say({ who: "her", text: r.error, buttons: r.missing ? [{ id: "listen", t: "Open Hearth Listen" }] : [] })); }
    readonly property bool hearing: !!sp && sp.earFor === "ithil" && sp.earState !== ""
    Timer { id: down; interval: 40; onTriggered: list.contentY = Math.max(0, list.contentHeight - list.height) }
    Connections { target: pg.sp; function onChatChanged() { down.restart(); } function onThinkingChanged() { down.restart(); } }

    component Bubble: Item {
        id: b
        property string text: ""
        property bool mine: false
        width: tx.width + 40; height: tx.height + 30
        x: mine ? pg.width - width : 0
        Rectangle {
            anchors.fill: parent; radius: Rise.r(28)
            bottomRightRadius: b.mine ? Rise.r(8) : radius; bottomLeftRadius: b.mine ? radius : Rise.r(8)
            color: b.mine ? Rise.p : Rise.a(Rise.k, Rise.light ? 0.72 : 0.46)
            gradient: b.mine && !Rise.android ? fire : null
            border.width: Rise.android || b.mine ? 0 : 1; border.color: Rise.a(Rise.tx, 0.07)
            Gradient { id: fire; GradientStop { position: 0; color: Rise.f1 } GradientStop { position: 0.45; color: Rise.p } GradientStop { position: 1; color: Rise.mix(Rise.p, Rise.f3, 0.7) } }
        }
        TextEdit {      // (can be marked and copied)
            id: tx
            x: 20; y: 15
            width: Math.min(measure.implicitWidth + 2, pg.width * 0.86 - 40)
            text: b.text; textFormat: TextEdit.PlainText; readOnly: true; selectByMouse: true; wrapMode: TextEdit.Wrap; activeFocusOnPress: false
            color: b.mine ? Rise.op : Rise.tx; selectionColor: b.mine ? Rise.op : Rise.p; selectedTextColor: b.mine ? Rise.p : Rise.op
            font.family: Rise.sans; font.pixelSize: 17; font.weight: b.mine ? Font.DemiBold : Font.Medium
            Accessible.role: Accessible.StaticText; Accessible.name: (b.mine ? "You: " : "Ithil: ") + b.text
        }
        Text { id: measure; visible: false; text: b.text; textFormat: Text.PlainText; font: tx.font }
    }

    Flickable {
        id: list
        width: parent.width; height: parent.height - 82
        contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            width: list.width; spacing: 12
            Item {      // nothing said yet: what it can do, each one a press away
                visible: !!pg.sp && pg.sp.chat.length === 0 && !pg.sp.busy
                width: parent.width; height: visible ? hints.height + 20 : 0
                Column {
                    id: hints
                    width: parent.width; spacing: 12
                    RiseText { text: "Ask, or tell it what to do"; face: "wide"; font.pixelSize: 22; topPadding: 8 }
                    RiseText { width: parent.width; quiet: true; wrapMode: Text.Wrap; elide: Text.ElideNone; text: !pg.sp || !pg.sp.her ? "Looking for Ithil" : pg.sp.her.running ? "Ithil is awake" + (pg.sp.her.on ? " on " + pg.sp.her.on : "") + ". What this PC can do itself, it does right away." : "Ithil isn't running, but this PC can still do things itself." }
                    Flow {
                        width: parent.width; spacing: 10
                        Repeater { model: ["What's filling my drive?", "Turn the screen down and play something quiet", "Do not disturb on"]
                            delegate: SideButton { required property string modelData; text: modelData; kind: "k"; pixels: 16; onClicked: pg.sp.ask(modelData) } }
                        SideButton { visible: !!pg.sp && !!pg.sp.her && !pg.sp.her.running; kind: "on"; text: pg.sp && pg.sp.her && pg.sp.her.installed ? "Start Ithil" : "Get Hearth AI"; onClicked: pg.sp.press(pg.sp.startButtons()[0], null) }
                    }
                }
            }
            Repeater {
                model: pg.sp ? pg.sp.chat : []
                delegate: Column {
                    id: msg
                    required property var modelData
                    required property int index
                    width: col.width; spacing: 12
                    Bubble { text: msg.modelData.text; mine: msg.modelData.who === "me" }
                    Repeater {
                        model: msg.modelData.cards || []
                        delegate: Item {
                            id: card
                            required property var modelData
                            width: msg.width; height: inner.height + 44
                            RiseFill { anchors.fill: parent; radius: Rise.r(32); kind: "q" }
                            Column {
                                id: inner
                                x: 22; y: 22; width: parent.width - 44; spacing: 16
                                Item {
                                    width: parent.width; height: Math.max(names.height, 44)
                                    Column { id: names; width: parent.width - big.width - 16
                                        RiseText { width: parent.width; text: card.modelData.title; font.pixelSize: 20; font.weight: Font.Bold }
                                        RiseText { width: parent.width; text: card.modelData.sub } }
                                    RiseText { id: big; anchors.right: parent.right; y: -2; text: card.modelData.big; face: "digits"; font.pixelSize: 40 }
                                }
                                Flow { width: parent.width; spacing: 10
                                    Repeater { model: card.modelData.buttons
                                        delegate: SideButton { required property var modelData; text: modelData.t; kind: modelData.on ? "on" : "k"; why: modelData.why || (modelData.id === "move" && pg.sp.moving ? "another move is going on" : ""); onClicked: pg.sp.press(modelData, card.modelData) } } }
                                RiseText { visible: (card.modelData.note || "") !== ""; width: parent.width; font.pixelSize: 15; opacity: 0.8; wrapMode: Text.Wrap; elide: Text.ElideNone; text: card.modelData.note ? "It can't be moved: " + card.modelData.note + "." : "" }
                            }
                        }
                    }
                    Flow {
                        visible: (msg.modelData.buttons || []).length > 0
                        width: parent.width; spacing: 10
                        Repeater { model: msg.modelData.buttons || []
                            delegate: SideButton { required property var modelData; text: modelData.t; kind: "q"; why: pg.sp.busy ? "one thing at a time" : ""; onClicked: modelData.id === "listen" ? pg.sp.launch("hearth-listen", "Get Hearth Listen in the Hearth Store") : pg.sp.press(modelData, null) } }
                    }
                }
            }
            Item {      // what's going on now
                visible: !!pg.sp && pg.sp.busy
                width: doing.width + 40; height: visible ? 54 : 0
                Rectangle { anchors.fill: parent; radius: Rise.r(28); bottomLeftRadius: Rise.r(8); color: Rise.a(Rise.k, Rise.light ? 0.72 : 0.46) }
                RiseText { id: doing; x: 20; anchors.verticalCenter: parent.verticalCenter; quiet: true; text: (pg.sp && pg.sp.thinking ? pg.sp.thinking.t : "") + dots
                    property string dots: ""
                    Timer { interval: 450; repeat: true; running: !!pg.sp && pg.sp.busy && !Theme.still; onTriggered: doing.dots = doing.dots.length >= 3 ? "" : doing.dots + "." } }
            }
            SideButton { visible: !!pg.sp && pg.sp.chat.length > 0 && !pg.sp.busy; size: 36; pixels: 15; kind: "k"; icon: "trash"; text: "Forget it all"; onClicked: { pg.sp.forget(); input.forceActiveFocus(); } }
        }
    }
    Item {      // moving something: how far it is
        visible: !!pg.sp && !!pg.sp.moving
        anchors { bottom: box.top; bottomMargin: 12 } width: parent.width; height: 54
        Rectangle { anchors.fill: parent; radius: Rise.pill(54); color: Rise.pc }
        RiseText { x: 24; width: parent.width - 48; anchors.verticalCenter: parent.verticalCenter; font.weight: Font.DemiBold; text: pg.sp && pg.sp.moving ? "Moving " + pg.sp.moving.title + " to " + pg.sp.moving.to + (pg.sp.moving.of > 1 ? ", " + pg.sp.moving.n + " of " + pg.sp.moving.of : "") : "" }
    }
    Item {      // ask, or tell it what to do
        id: box
        anchors.bottom: parent.bottom; width: parent.width; height: 68
        RiseFill { anchors.fill: parent; radius: Rise.r(34); kind: "k" }
        Rectangle { visible: input.activeFocus && SettingsNav.input === "pad"; anchors.fill: parent; radius: Rise.r(34); color: "transparent"; border.width: 2; border.color: Rise.p }
        TextInput {
            id: input
            anchors { left: parent.left; leftMargin: 24; right: mic.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
            clip: true; maximumLength: 4000; color: Rise.tx; font.family: Rise.sans; font.pixelSize: 17; selectByMouse: true; selectionColor: Rise.p; selectedTextColor: Rise.op; activeFocusOnTab: true
            Accessible.name: "Ask, or tell it what to do"
            onAccepted: pg.go()
            RiseText { visible: input.text === ""; width: input.width; quiet: true; text: pg.hearing ? (pg.sp.earState === "on" ? "Listening. Press the mic when you're done" : "Writing it down") : "Ask, or tell it what to do" }
        }
        SideButton { id: mic; anchors { right: send.left; rightMargin: 4; verticalCenter: parent.verticalCenter } size: 46; kind: pg.hearing ? "on" : "none"; icon: "mic"; tip: pg.hearing ? "Done talking" : "Say it"; why: pg.sp && pg.sp.earState === "words" ? "writing it down" : ""; onClicked: pg.talk() }
        SideButton { id: send; anchors { right: parent.right; rightMargin: 9; verticalCenter: parent.verticalCenter } size: 52; kind: "on"; icon: "send"; tip: "Send"; why: input.text.trim() === "" ? "nothing is written yet" : pg.sp && pg.sp.busy ? "one thing at a time" : ""; onClicked: pg.go() }
    }

    // ---- "Move it?": nothing goes without this yes
    Item {
        id: sure
        visible: !!pg.sp && !!pg.sp.asking
        anchors.fill: parent
        onVisibleChanged: if (visible) yes.forceActiveFocus()
        Rectangle { anchors.fill: parent; radius: Rise.r(32); color: Rise.s }
        MouseArea { anchors.fill: parent }
        Column {
            anchors.centerIn: parent; width: parent.width - 60; spacing: 16
            RiseText { width: parent.width; face: "wide"; font.pixelSize: 24; wrapMode: Text.Wrap; elide: Text.ElideNone; text: pg.sp && pg.sp.asking ? "Move to " + pg.sp.asking.to + "?" : "" }
            RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.2
                text: { const a = pg.sp ? pg.sp.asking : null; if (!a) return ""; const n = a.thing.files.length;
                    return a.thing.title + ", " + S.size(a.thing.size) + (n > 1 ? ", " + n + " files" : "") + ". " + (n > 1 ? "The newest one stays here. " : "") + "It goes to Downloads › Hearth Link on " + a.to + ". Each file is checked over there first, and only then goes from this PC."; } }
            Row { spacing: 10
                SideButton { id: yes; kind: "on"; size: 52; text: "Move it"; onClicked: { pg.sp.move(); input.forceActiveFocus(); } }
                SideButton { kind: "k"; size: 52; text: "Leave it here"; onClicked: pg.back() } }
        }
    }
}
