// Settings › Updates, while this PC has two Hearths (this one and the Hearth OS on Debian it came from): the same two buttons as the card after signing in
// (MoveCards.qml), and which one starts now. Not there on any other PC.
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: mr
    Layout.fillWidth: true
    spacing: 4
    visible: move.choose || (move.there && move.error !== "")
    property bool sure: false
    MoveHere { id: move; onKnownChanged: if (there) status() }
    Timer { interval: 8000; running: mr.sure; onTriggered: mr.sure = false }
    SetHeader { text: "Two Hearths on this PC" }
    SetRow {
        interactive: false; icon: "info"
        title: move.kept ? "This Hearth starts first" : move.st && move.st.first === false ? "The next start is the Hearth from before" : "This PC doesn't say which Hearth starts next"
        sub: move.kept ? "The Hearth from before is still on this PC" : "It stays that way until you choose. Nothing is decided by itself."
    }
    SetRow {
        visible: move.choose && !move.kept
        icon: "check"; title: "Keep using this one"; sub: "It starts from now on. The Hearth from before stays on this PC"
        onActivated: if (!move.busy) move.keep(null)
    }
    SetRow {
        visible: move.choose
        icon: "goback"; title: move.going ? "Restarting into the Hearth from before…" : mr.sure ? "Press again to go back and restart" : "Go back"
        sub: mr.sure ? "Save what's open first. What you added in this Hearth's browser and its own apps stays here; your files are the same ones" : "Restarts into the Hearth from before"
        onActivated: { if (move.busy || move.going) return; if (mr.sure) { mr.sure = false; move.back(); } else mr.sure = true; }
    }
    Text { visible: move.error !== ""; Layout.fillWidth: true; text: move.error; color: Theme.danger; font.family: Theme.font; font.pixelSize: 13; wrapMode: Text.WordWrap }
}
