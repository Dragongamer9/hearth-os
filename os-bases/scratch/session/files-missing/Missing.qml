// "Your files can't be opened" (docs/mockups/move-from-debian/4-files-cant-be-opened.png): why, restart and try again, start the Hearth from
// before, and what to do when that doesn't help. Nobody can sign in here, so nothing is saved in the wrong place (init/src/home.rs).
// A keyboard, a mouse, touch or a controller (hearth-greeter-pad makes its buttons keys): the arrows move, Enter picks.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
    id: root
    // (another place for it: pictures and tests)
    readonly property string test: Quickshell.env("HEARTH_MISSING_TEST") || ""
    readonly property string runDir: Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"
    readonly property string wall: Quickshell.env("HEARTH_MISSING_WALL") || "/usr/share/backgrounds/hearth/hearth-peaks.jpg"
    property string why: ""
    property string error: ""
    property bool busy: false
    property int at: 0
    readonly property var picks: [again, before, off]
    // The board's measure (1920 x 1080 dots): as much of the screen's height as there.
    readonly property real u: Math.max(0.42, Math.min(1, width / 1060, height / 1080))
    readonly property color warm: "#ff9a52"
    readonly property color danger: "#ff5d5d"

    FileView {
        path: root.test !== "" ? root.test + "/home-missing" : "/run/hearth/home-missing"
        printErrors: false
        onLoaded: {
            // "Your files can't be opened: REASON. Hearth hasn't changed them. ..."
            // (what the kernel called it is for the log, not for here)
            const m = /^Your files can't be opened: ([\s\S]*?)\. Hearth hasn't changed them/.exec(text().replace(/doesn't open \(.*\)(?=\. Hearth)/, "doesn't open"));
            root.why = m ? m[1].charAt(0).toUpperCase() + m[1].slice(1) : "";
        }
    }
    SystemClock { id: clock; precision: SystemClock.Minutes }
    readonly property date now: root.test !== "" ? new Date(2026, 11, 26, 9, 41) : clock.date

    function press(i) {
        if (busy) return;
        at = i; error = "";
        if (i === 1) { busy = true; back.running = true; return; }
        go(i === 0 ? "reboot" : "poweroff");
    }
    function go(what) { busy = true; power.what = what; power.command = test !== "" ? ["sh", "-c", "echo \"$1\" >> \"$0/did\"", test, what] : ["systemctl", what]; power.running = true; }
    Process {
        id: power
        property string what
        onExited: code => { if (code !== 0) { root.busy = false; root.error = (what === "reboot" ? "This PC didn't restart." : "This PC didn't turn off.") + " Hold its power button for ten seconds to turn it off."; } }
    }
    // The Hearth from before starts first again, and then the PC restarts into it.
    // (the login screen's account has no shell, and pkexec refuses somebody whose SHELL isn't a real one)
    Process {
        id: back
        command: root.test !== "" ? [root.test + "/hearth-move", "back"] : ["env", "-u", "SHELL", "pkexec", "/bin/hearth-move", "back"]
        stdout: StdioCollector { id: said }
        stderr: StdioCollector { id: complained }
        onExited: code => {
            if (code === 0) { root.go("reboot"); return; }
            root.busy = false;
            console.warn("hearth-move back (" + code + "): " + said.text + complained.text);
            const e = said.text.split("\n").find(l => l.startsWith("error: "));
            root.error = "The Hearth from before couldn't be picked" + (e ? ": " + e.slice(7) : "") + ". You can also pick it in this PC's own start menu.";
        }
    }
    // On the screen: hearth-login goes by this.
    Process { id: ready; command: ["sh", "-c", ": > \"$0/hearth-greeter-ready\"", root.runDir] }
    Timer { interval: 900; running: true; onTriggered: ready.running = true }

    focus: true
    Component.onCompleted: forceActiveFocus()
    Keys.onPressed: e => {
        const k = e.key;
        e.accepted = true;
        if (k === Qt.Key_Left || k === Qt.Key_Up || k === Qt.Key_Backtab) at = Math.max(0, at - 1);
        else if (k === Qt.Key_Right || k === Qt.Key_Down || k === Qt.Key_Tab) at = Math.min(2, at + 1);
        else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space) press(at);
        else e.accepted = false;
    }

    component Ico: Image {
        property string d
        property color ink
        property real size
        width: size; height: size; sourceSize: Qt.size(Math.ceil(size * 2), Math.ceil(size * 2))
        source: "data:image/svg+xml;utf8," + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='" + ink + "' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'>" + d + "</svg>")
    }
    component Words: Text { font.family: Theme.font; color: Theme.text }
    component Btn: Rectangle {
        id: b
        property int n
        property string text
        property string d
        property bool main: false
        property bool small: false
        readonly property bool lit: root.at === n
        implicitWidth: row.implicitWidth + (small ? 40 : 76) * root.u; implicitHeight: (small ? 45 : 68) * root.u
        radius: height / 2
        opacity: root.busy ? 0.5 : 1
        color: over.hovered ? Qt.rgba(1, 1, 1, 0.13) : Qt.rgba(1, 1, 1, 0.055)
        gradient: main ? fire : null
        Gradient { id: fire; orientation: Gradient.Horizontal; GradientStop { position: 0; color: "#ff7a2e" } GradientStop { position: 1; color: "#ffa34b" } }
        Accessible.role: Accessible.Button; Accessible.name: text; Accessible.focusable: true; Accessible.focused: lit; Accessible.onPressAction: root.press(n)
        Repeater {
            // the soft light around it
            model: b.lit ? 15 : 0
            Rectangle {
                required property int index
                anchors { fill: parent; margins: -(9 + index * 3) * root.u; topMargin: -(3 + index * 3) * root.u; bottomMargin: -(13 + index * 3) * root.u }
                radius: height / 2; color: "transparent"; border.width: 3 * root.u; border.color: Qt.rgba(1, 0.54, 0.24, 0.17 * Math.pow(1 - index / 15, 2))
            }
        }
        Rectangle { visible: b.lit; anchors { fill: parent; margins: -6 * root.u } radius: height / 2; color: "transparent"; border.width: 3 * root.u; border.color: root.warm }
        Row {
            id: row
            anchors.centerIn: parent; spacing: (b.small ? 10 : 12) * root.u
            Ico { d: b.d; ink: words.color; size: (b.small ? 25 : 30) * root.u; anchors.verticalCenter: parent.verticalCenter }
            Words { id: words; text: b.text; color: b.main ? "#2a1206" : Theme.text; font.pixelSize: (b.small ? 19 : 23) * root.u; font.weight: b.small ? Font.Normal : Font.Bold; anchors.verticalCenter: parent.verticalCenter }
        }
        HoverHandler { id: over; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.press(b.n) }
    }

    Rectangle { anchors.fill: parent; color: Theme.bg }
    Image {
        // (as the board: a little bigger than the screen, from a bit above the middle)
        width: root.width * 1.12; height: width * 9 / 16
        x: -root.width * 0.06; y: (root.height - height) * 0.3
        visible: height >= root.height; source: "file://" + root.wall; fillMode: Image.PreserveAspectCrop; sourceSize.width: Math.ceil(width)
    }
    Image { anchors.fill: parent; visible: root.width * 1.12 * 9 / 16 < root.height; source: visible ? "file://" + root.wall : ""; fillMode: Image.PreserveAspectCrop }
    Rectangle { anchors.fill: parent; color: Qt.rgba(0.04, 0.027, 0.02, 0.55) }

    readonly property bool low: height < 1000 * u          // no room for the clock over the card
    Column {
        visible: !root.low
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(12, card.y - height - 90 * root.u)
        Words { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatTime(root.now, "h:mm AP").replace(/ .*/, ""); font.pixelSize: 112 * root.u; font.weight: Font.Bold; font.letterSpacing: -3.4 * root.u }
        Words { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatDate(root.now, "dddd, MMMM d"); font.pixelSize: 25 * root.u; opacity: 0.85 }
    }
    Rectangle {
        id: card
        anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: root.low ? -20 * root.u : 70 * root.u }
        width: Math.min(root.width - 40, 980 * root.u); height: col.implicitHeight + 88 * root.u
        radius: 22 * root.u
        color: Qt.rgba(0.106, 0.078, 0.063, 0.94)
        border.width: 1; border.color: Qt.rgba(1, 0.365, 0.365, 0.4)
        Column {
            id: col
            anchors { left: parent.left; right: parent.right; margins: 50 * root.u; verticalCenter: parent.verticalCenter }
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 82 * root.u; height: width; radius: width / 2; color: Qt.rgba(1, 0.365, 0.365, 0.16)
                Ico { anchors.centerIn: parent; size: 42 * root.u; ink: root.danger; d: "<path d='M12 4l9 16H3zM12 10v4M12 17h.01'/>" }
            }
            Item { width: 1; height: 22 * root.u }
            Words { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; text: "Your files can't be opened"; font.pixelSize: 40 * root.u; font.weight: Font.Bold; font.letterSpacing: -1 * root.u; Accessible.role: Accessible.Heading; Accessible.name: text }
            Words {
                width: parent.width; topPadding: 12 * root.u; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; lineHeight: 1.24
                text: (root.why !== "" ? root.why + ". " : "") + "Hearth hasn't changed them. You can't sign in without them, so nothing gets saved in the wrong place."
                color: Theme.muted; font.pixelSize: 21 * root.u
            }
            Item { width: 1; height: 32 * root.u }
            Flow {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(parent.width, again.implicitWidth + before.implicitWidth + spacing + 2); spacing: 18 * root.u
                Btn { id: again; n: 0; main: true; text: "Restart and try again"; d: "<path d='M20 12a8 8 0 1 1-2.3-5.7L20 8.5M20 4v4.5h-4.5'/>" }
                Btn { id: before; n: 1; text: "Start the Hearth from before"; d: "<path d='M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2'/>" }
            }
            Words {
                width: parent.width; topPadding: 26 * root.u; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                text: root.error !== "" ? root.error : root.busy ? "One moment…" : "Still there after a restart? Start this PC from the Hearth USB stick and choose “Repair the Hearth OS on this PC”."
                color: root.error !== "" ? root.danger : Theme.muted; font.pixelSize: 17 * root.u
                Accessible.role: root.error !== "" ? Accessible.AlertMessage : Accessible.StaticText; Accessible.name: text
            }
        }
    }
    Btn {
        id: off
        n: 2; small: true; text: "Turn off"; d: "<path d='M12 3v9M6.5 7a8 8 0 1 0 11 0'/>"
        anchors { right: parent.right; bottom: parent.bottom; rightMargin: 60 * root.u; bottomMargin: 50 * root.u }
    }
    IpcHandler {
        target: "missing"
        function state(): string { return JSON.stringify({ at: root.at, spots: root.picks.map(b => { const p = b.mapToItem(null, b.width / 2, b.height / 2); return [b.text, p.x / root.width, p.y / root.height]; }), why: root.why, error: root.error, busy: root.busy, fits: card.y >= 0 && card.y + card.height <= root.height && card.y + card.height <= off.y + (card.x + card.width < off.x ? 9999 : 0), w: root.width, h: root.height }); }
        function key(k: string): void { if (k === "a") root.press(root.at); else root.at = Math.max(0, Math.min(2, root.at + (k === "right" || k === "down" ? 1 : -1))); }
    }
}
