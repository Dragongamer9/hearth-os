// Everything about the block picked on a whole-screen layout (BlockEditor.qml › This block; Build anything board 4 and
// the lock screen's board 3): Shows, Look, Place, When pressed, or on the lock screen Shows, Look and the whole lock
// screen's Privacy. Each change is on the screen at once and is one Undo; nothing is kept until Keep this.
import QtQuick
import QtQuick.Layouts
import "blocks.js" as B

ColumnLayout {
    id: ins
    property var ed: null                    // BlockEditor.qml
    property var se: null                    // ScreenEdit.qml
    readonly property var cur: ed.cur
    readonly property string b: cur ? cur.kind.slice(4) : ""
    readonly property var rec: se.rec
    readonly property var st: se.style
    readonly property bool lock: se.lock
    readonly property var def: B.screenDef(b, lock) || ({})
    readonly property var colours: ["", "#ffffff", "#2f9e5a", "#ff7a2f", "#5b8cff", "#b07cff", "#f2c14e", "#e05a6a", "#0b3a44", "#1f3a2e", "#00000000"]
    readonly property var fonts: ["", "Inter", "Inter Display", "Noto Serif", "Noto Sans Mono", "Pixel", "Rounded", "Condensed"].map(f => [f, f || "The look's own"])
    readonly property var focuses: [["grow", "Grows, white outline"], ["outline", "White outline"], ["glow", "Glows"], ["lift", "Lifts"], ["none", "Nothing"]]
    readonly property var sounds: [["", "The look's own"], ["soft", "Soft click (Hearth's)"], ["click", "Click"], ["pop", "Pop"], ["chime", "Chime"], ["wood", "Wood"], ["retro", "Retro"], ["none", "No sound"]]
    readonly property var anims: [["", "The look's own"], ["slide-left", "Slides in from the left"], ["slide-right", "Slides in from the right"], ["slide-up", "Slides up"], ["slide-down", "Slides down"], ["fade", "Fades in"], ["zoom", "Zooms in"], ["none", "Just there"]]
    readonly property var presses: [["", "What it does anyway"], ["play", "Play it"], ["menu", "Open the app menu"], ["game-mode", "Game Mode"], ["quickaccess", "Quick Access"], ["overview", "All your windows"], ["screenshot", "Take a screenshot"], ["lock", "Lock the screen"], ["none", "Nothing"]]
    readonly property var privNotes: [["names", "names only"], ["messages", "messages too"], ["count", "just how many"], ["none", "hidden"]]
    spacing: 10

    Text { visible: !ins.cur; Layout.fillWidth: true; wrapMode: Text.WordWrap; text: "Pick a block on the screen, or add one from Blocks."; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
    Text { visible: !!ins.cur; Layout.fillWidth: true; elide: Text.ElideRight; text: ins.cur ? ed.name(ins.cur) : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.Bold }

    // ---- Shows
    Head { visible: !!ins.cur; text: "SHOWS" }
    Pick {
        visible: !!ins.cur && !ins.lock && (ins.def.shows || []).length > 1
        label: "Shows"; options: ins.def.shows || []; value: ins.rec.shows || ""
        onPicked: v => se.setField("shows", v)
    }
    Text {
        visible: !!ins.cur && ((!ins.lock && (ins.def.shows || []).length < 2) || (ins.lock && words !== ""))
        readonly property string words: !ins.lock ? ((ins.def.shows || [])[0] || ["", ins.b.indexOf("own:") === 0 ? "What your AI made it for" : ""])[1]
            : ({ date: "Today's date", media: "What's playing", notifications: "While you were away", downloads: "Your downloads", battery: "This device and controllers", calendar: "Today and what's next", friends: "Who's online" })[ins.b] || ""
        Layout.fillWidth: true; wrapMode: Text.WordWrap; text: words; color: Theme.text; font.family: Theme.font; font.pixelSize: 14
    }
    Pick { visible: ins.lock && ins.b === "clock"; label: "Shows"; options: [["", "the time"], ["ring", "the time in a ring"]]; value: ins.rec.shows || ""; onPicked: v => se.setField("shows", v) }
    Pick { visible: ins.lock && ins.b === "password"; label: "Look"; options: [["", "Hearth's card"], ["window", "a 1995 window"]]; value: ins.rec.shows || ""; onPicked: v => se.setField("shows", v) }
    Field {
        visible: ins.lock && ins.b === "weather"
        label: "Place"; value: ins.rec.place || ""; hint: Settings.nightPlace || "Type a place"
        onDone: t => { if (t.trim() !== (ins.rec.place || "")) se.findPlace(t); }
    }
    Flip { visible: ins.lock && ins.b === "weather"; label: "Tonight too"; on: ins.rec.tonight !== false; onFlipped: se.setField("tonight", ins.rec.tonight === false) }
    Field {
        visible: !ins.lock && ["notes", "text", "tilerow", "hero", "windows", "activity"].indexOf(ins.b) >= 0
        label: "Its title"; value: ins.rec.title || ""; hint: "\"Jump back in\""
        onDone: t => { if (t !== (ins.rec.title || "")) se.setField("title", t); }
    }
    Rectangle {
        visible: ["notes", "text", "picture"].indexOf(ins.b) >= 0
        Layout.fillWidth: true
        implicitHeight: ins.b === "picture" ? 42 : 100
        radius: 14; color: Qt.rgba(0, 0, 0, Theme.dark ? 0.28 : 0.06)
        TextEdit {
            id: valueEdit
            anchors { fill: parent; margins: 11 } clip: true; wrapMode: TextEdit.WordWrap; selectByMouse: true
            text: ins.rec.value || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14
            property string whose: ""
            onActiveFocusChanged: { if (activeFocus) whose = ins.cur ? ins.cur.id : ""; else if (ins.cur && ins.cur.id === whose && text !== (ins.rec.value || "")) se.setField("value", text); }
            Text { anchors.fill: parent; visible: !parent.text; text: ins.b === "picture" ? "A picture of yours (~/Pictures/…)" : "Your words"; color: Theme.muted; font: parent.font }
        }
    }

    // ---- Look
    Head { visible: !!ins.cur; text: "LOOK" }
    Flow {
        visible: !!ins.cur && !ins.lock
        Layout.fillWidth: true; spacing: 8
        Repeater {
            model: ins.colours
            delegate: Rectangle {
                required property string modelData
                readonly property bool on: (ins.st.colour || "") === modelData
                width: 32; height: 32; radius: 16
                color: modelData || "transparent"
                border.width: on ? 3 : 1; border.color: on ? Theme.accent : Theme.tileEdge
                Accessible.role: Accessible.Button; Accessible.name: modelData === "" ? "The look's own colour" : modelData === "#00000000" ? "No colour" : modelData
                Text { anchors.centerIn: parent; visible: parent.modelData === "" || parent.modelData === "#00000000"; text: parent.modelData === "" ? "A" : "–"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: se.setStyle("colour", parent.modelData) }
            }
        }
    }
    Slide { visible: !!ins.cur; label: "Corners"; max: ins.lock ? 32 : 64; value: ins.st.corners !== undefined ? ins.st.corners : ins.lock ? 18 : 0; onChosen: v => se.setStyle("corners", v) }
    Slide { visible: !!ins.cur; label: "See-through"; max: 100; unit: "%"; value: ins.st.seeThrough || 0; onChosen: v => se.setStyle("seeThrough", v) }
    Pick { visible: !!ins.cur; label: "Font"; options: ins.fonts; value: ins.st.font || ""; onPicked: v => se.setStyle("font", v) }
    Pick { visible: !!ins.cur && !ins.lock; label: "On focus"; options: ins.focuses; value: ins.st.focus || "grow"; onPicked: v => se.setStyle("focus", v) }
    Pick { visible: !!ins.cur && !ins.lock; label: "Sound"; options: ins.sounds; value: ins.st.sound || ""; onPicked: v => { se.setStyle("sound", v); if (v && v !== "none") Sounds.preview("block-" + v, "hearth"); } }
    Pick { visible: !!ins.cur && !ins.lock; label: "Animation"; options: ins.anims; value: ins.st.animation || ""; onPicked: v => se.setStyle("animation", v) }

    // ---- Place, When pressed
    Head { visible: !!ins.cur && !ins.lock; text: "PLACE" }
    Text { visible: !!ins.cur; text: ins.cur ? "Column " + (ins.cur.x + 1) + ", row " + (ins.cur.y + 1) + " · " + ins.cur.w + " × " + ins.cur.h + " squares" : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
    Flip { visible: !!ins.cur && !ins.lock; label: "Above other windows"; on: ins.st.aboveWindows === true; onFlipped: se.setStyle("aboveWindows", ins.st.aboveWindows === true ? "" : true) }
    Head { visible: !!ins.cur && !ins.lock; text: "WHEN PRESSED" }
    Pick { visible: !!ins.cur && !ins.lock; label: "Does"; options: ins.presses; value: ins.rec.press ? ins.rec.press.action || "" : ""; onPicked: v => se.setField("press", v ? { action: v } : "") }

    // ---- the whole lock screen's privacy, and the rule
    Head { visible: ins.lock; text: "PRIVACY" }
    Pick { visible: ins.lock; label: "Notifications"; options: ins.privNotes; value: se.privacy.notifications || "names"; onPicked: v => se.setPrivacy("notifications", v) }
    Flip { visible: ins.lock; label: "Media controls"; on: se.privacy.media !== false; onFlipped: se.setPrivacy("media", se.privacy.media === false) }
    Text {
        visible: ins.lock
        Layout.fillWidth: true; wrapMode: Text.WordWrap
        text: "Nothing on the lock screen can open an app, a file or a setting. Blocks only show; the password block unlocks."
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
    }
    Rectangle {
        visible: !!ins.cur && ins.b !== "password"
        implicitWidth: rmT.implicitWidth + 30; implicitHeight: 38; radius: 19
        color: rmMa.containsMouse ? Theme.tileOver : Theme.tile; border.width: 1; border.color: Theme.tileEdge
        Text { id: rmT; anchors.centerIn: parent; text: "Remove this block"; color: Theme.danger; font.family: Theme.font; font.pixelSize: 14 }
        MouseArea { id: rmMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ed.remove(ins.cur.id) }
    }

    // ---- small parts
    component Head: Text { topPadding: 6; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.3 }
    component Line: RowLayout {
        property string label: ""
        Layout.fillWidth: true
        spacing: 10
        Text { text: parent.label; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; Layout.preferredWidth: 112; elide: Text.ElideRight }
    }
    // one of a few, in a drop-down
    component Pick: Line {
        id: pk
        property var options: []
        property string value: ""
        signal picked(string v)
        Rectangle {
            id: pkBtn
            Layout.fillWidth: true; implicitHeight: 36; radius: 18
            color: pkMa.containsMouse ? Theme.tileOver : Theme.tile; border.width: 1; border.color: Theme.tileEdge
            Accessible.role: Accessible.ComboBox; Accessible.name: pk.label + ", " + pkT.text
            Text { id: pkT; anchors { left: parent.left; right: parent.right; leftMargin: 15; rightMargin: 12; verticalCenter: parent.verticalCenter } elide: Text.ElideRight; text: ((pk.options.find(o => o[0] === pk.value) || ["", pk.value || "—"])[1]) + " ▾"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
            MouseArea { id: pkMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: { const p = pkBtn.mapToItem(null, 0, pkBtn.height); DeskState.popMenu.popup(ins.ed.screen, p.x, p.y + 4, { title: "" }, pk.options.map(o => ({ label: o[1], checked: o[0] === pk.value, run: () => pk.picked(o[0]) }))); } }
        }
    }
    component Flip: Line {
        id: fp
        property bool on: false
        signal flipped()
        Item { Layout.fillWidth: true }
        Rectangle {
            implicitWidth: 50; implicitHeight: 28; radius: 14
            color: fp.on ? Theme.accent : Theme.tile; border.width: 1; border.color: Theme.tileEdge
            Accessible.role: Accessible.CheckBox; Accessible.name: fp.label; Accessible.checked: fp.on
            Rectangle { width: 22; height: 22; radius: 11; y: 3; x: fp.on ? parent.width - 25 : 3; color: "white" }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: fp.flipped() }
        }
    }
    component Field: Line {
        id: fd
        property string value: ""
        property string hint: ""
        signal done(string t)
        Rectangle {
            Layout.fillWidth: true; implicitHeight: 36; radius: 18
            color: Qt.rgba(0, 0, 0, Theme.dark ? 0.28 : 0.06); clip: true
            TextInput {
                anchors { left: parent.left; right: parent.right; leftMargin: 14; rightMargin: 14; verticalCenter: parent.verticalCenter }
                text: fd.value; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; selectByMouse: true
                property string whose: ""
                onActiveFocusChanged: if (activeFocus) whose = ins.cur ? ins.cur.id : ""
                onEditingFinished: { if (ins.cur && ins.cur.id === whose) fd.done(text); text = Qt.binding(() => fd.value); }
                Text { visible: !parent.text; text: fd.hint; color: Theme.muted; font: parent.font }
            }
        }
    }
    // a slider: the value while it's dragged is only here, and it's one change when it's let go
    component Slide: Line {
        id: sl
        property int value: 0
        property int max: 64
        property string unit: ""
        property int held: -1
        signal chosen(int v)
        Rectangle {
            id: slTrack
            Layout.fillWidth: true; implicitHeight: 26; radius: 13
            color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
            readonly property int now: sl.held >= 0 ? sl.held : sl.value
            Rectangle { width: Math.max(26, parent.width * Math.min(1, slTrack.now / sl.max)); height: parent.height; radius: 13; color: Qt.rgba(1, 1, 1, 0.55) }
            Accessible.role: Accessible.Slider; Accessible.name: sl.label + " " + now
            MouseArea {
                anchors.fill: parent; cursorShape: Qt.PointingHandCursor; preventStealing: true
                function at(x) { return Math.round(sl.max * Math.max(0, Math.min(1, x / width))); }
                onPressed: m => sl.held = at(m.x)
                onPositionChanged: m => { if (pressed) sl.held = at(m.x); }
                onReleased: { const v = sl.held; sl.held = -1; if (v !== sl.value) sl.chosen(v); }
                onCanceled: sl.held = -1
            }
        }
        Text { text: slTrack.now + sl.unit; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 42 }
    }
}
