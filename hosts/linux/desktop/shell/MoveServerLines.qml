// How far each part of a home server that moved is (hearth-move finish --state, asked again every 3 seconds while this shows and it isn't done), with
// "Sign in" where only a person can go on: Tailscale's own code and link then come up right here. In the card after signing in and in
// Settings › Home server.
import QtQuick
import Quickshell

Column {
    id: sl
    required property var move               // MoveHere
    property bool on: visible                // showing now
    readonly property var lines: move.fin && move.fin.lines ? move.fin.lines : []
    property var login: null                 // hearth-home-server ts-signin: {authUrl, qr, state}
    property string said: ""
    readonly property bool asking: ts.busy
    Timer { interval: 3000; repeat: true; triggeredOnStart: true; running: sl.on && !(sl.move.fin && sl.move.fin.done); onTriggered: sl.move.finish() }
    SetJob { id: ts; helper: Quickshell.env("HEARTH_MOVE_TS") || "hearth-home-server" }
    function signIn() {
        if (ts.busy) return;
        said = "";
        ts.run(["ts-signin"], r => { sl.login = r.authUrl ? r : null; if (!r.authUrl && r.state !== "Running") sl.said = "Tailscale didn't give a sign-in link. Check the internet, then press Sign in again."; }, e => sl.said = e);
    }
    readonly property bool needs: lines.some(l => l.state === "you")
    onNeedsChanged: if (!needs) { login = null; said = ""; }
    function first() { for (let i = 0; i < rep.count; i++) { const it = rep.itemAt(i); if (it && it.button !== "") return it.buttonItem; } return null; }

    Repeater {
        id: rep
        // (by number: a line keeps its place and its focus while what it says changes)
        model: sl.lines.length
        delegate: MoveLine {
            required property int index
            readonly property var d: sl.lines[index] || ({})
            readonly property bool sized: d.all > 0
            function mb(n) { return Math.round(n / 1e6); }
            width: sl.width
            line: index < sl.lines.length - 1 || !!sl.login || sl.said !== ""
            kind: d.state === "on" ? "ok" : d.state === "getting" ? "get" : "mid"
            title: d.title || ""
            text: d.state === "you" && ts.busy ? "Asking Tailscale for a sign-in link…" : d.text || ""
            part: sized ? d.here / d.all : -1
            value: sized ? mb(d.here) + " of " + mb(d.all) + " MB" : d.value || ""
            button: d.state === "you" ? "Sign in" : ""
            onPressed: sl.signIn()
        }
    }
    Text { visible: sl.said !== ""; width: parent.width; topPadding: 12; text: sl.said; color: Theme.danger; font.family: Theme.font; font.pixelSize: 17; wrapMode: Text.WordWrap }
    Row {
        visible: !!sl.login
        width: parent.width
        topPadding: 16; spacing: 24
        Rectangle {
            visible: !!sl.login && !!sl.login.qr
            width: 190; height: 190; radius: 14; color: "white"
            Image { anchors { fill: parent; margins: 8 } source: sl.login && sl.login.qr ? "file://" + sl.login.qr : ""; cache: false; smooth: false; fillMode: Image.PreserveAspectFit }
        }
        Column {
            width: parent.width - 214; spacing: 8
            Text { width: parent.width; text: "Scan it with your phone and sign in there, or open the page here. This goes on by itself then."; color: Theme.text; font.family: Theme.font; font.pixelSize: 18; wrapMode: Text.WordWrap }
            Text { width: parent.width; text: sl.login ? sl.login.authUrl : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 16; wrapMode: Text.WrapAnywhere }
            Item { width: 1; height: 4 }
            MoveButton { small: true; text: "Open it here"; onPressed: Quickshell.execDetached(["xdg-open", sl.login.authUrl]) }
        }
    }
}
