// "Welcome to Hearth: make your account" (os-bases/scratch, the first start). Your name, the short name programs use (filled in
// by itself), a password twice, and how signing in goes. hearth-people makes the account (an administrator; only while
// this PC has none), then you're signed in. The password goes straight to it and to greetd: never written anywhere here.
// Works with a keyboard, a mouse, touch and a controller (hearth-greeter-pad makes its buttons keys): Up and Down move,
// Enter picks, and the Keyboard button opens the on-screen keyboard.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd

Item {
    id: root
    readonly property string assets: "/usr/share/sddm/themes/hearth"
    readonly property string runDir: Quickshell.env("XDG_RUNTIME_DIR") || "/tmp"
    property string mode: "start"
    property bool nameTouched: false
    property bool showPassword: false
    property bool busy: false
    property bool oskOpen: false
    property string message: ""
    property bool wrong: false
    property var fieldList: [full, name, pass, again]
    property Item last: full          // the field the on-screen keyboard types into

    function say(t, bad) { message = t; wrong = !!bad; }
    function nameFrom(t) {
        const n = t.trim().split(/\s+/)[0].toLowerCase().normalize("NFD").replace(/[^a-z0-9]/g, "").slice(0, 31);
        return /^[a-z]/.test(n) ? n : "";
    }
    function problem() {
        console.warn('PAGE', Date.now(), 'asked', full.text.length, name.text, pass.text.length, again.text.length);
        if (full.text.trim() === "") return [full, "Type your name first."];
        if (/[:,]/.test(full.text)) return [full, "Your name can't have a colon or a comma in it."];
        if (!/^[a-z][a-z0-9_-]{0,30}$/.test(name.text)) return [name, "The account name can have small letters, numbers, - and _, and starts with a letter."];
        if (pass.text !== again.text) return [again, "The two passwords aren't the same."];
        if (pass.text === "" && mode !== "auto") return [pass, "Type a password, or pick \"Go straight to the desktop\" to do without one."];
        return null;
    }
    function go() {
        if (busy) return;
        const p = problem();
        if (p) { say(p[1], true); p[0].take(); return; }
        busy = true; say("Making your account…");
        make.answer = "";
        make.running = true;
    }

    Process {
        id: make
        property string answer: ""
        property bool second: false
        command: ["/bin/hearth-people", "first"]
        stdinEnabled: true
        onStarted: {
            console.warn('PAGE', Date.now(), 'started', processId, full.text.length, name.text.length, pass.text.length);
            write(JSON.stringify({ full: full.text.trim(), name: name.text, password: pass.text, mode: root.mode }) + "\n");
            // (left open: hearth-people reads one line. Once, on a slow PC, what was sent hadn't arrived, and nobody knows where it went:
            // then it's sent once more by itself, and the log says so.)
        }
        stdout: StdioCollector { id: out }
        onExited: code => {
            console.warn('PAGE', Date.now(), 'ended', code, out.text);
            stdinEnabled = true;
            let a = {};
            try { a = JSON.parse(out.text); } catch (e) {}
            if (code === 0 && a.ok) { root.say("Signing you in…"); Greetd.createSession(a.user); }
            else if (a.lost && !make.second) { make.second = true; console.warn("what was typed didn't reach hearth-people: sent again"); Qt.callLater(() => { make.running = true; }); }
            else { root.busy = false; make.second = false; root.say(a.error || "The account couldn't be made. Try again.", true); }
        }
    }
    Connections {
        target: Greetd
        function onAuthMessage(message, error, responseRequired, echoResponse) {
            if (responseRequired) Greetd.respond(pass.text);
        }
        // The account is there: the login screen (greetd starts it when this ends) takes it from here.
        function onAuthFailure(message) { Qt.quit(); }
        function onError(error) { Qt.quit(); }
        function onReadyToLaunch() {
            Greetd.launch(["/usr/libexec/nimbus/hearth-session-start", "nimbus.desktop"],
                ["XDG_SESSION_TYPE=wayland", "XDG_SESSION_DESKTOP=nimbus", "DESKTOP_SESSION=nimbus", "HEARTH_LOGIN_MODE=desktop"]);
        }
    }
    // On the screen: hearth-login goes by this.
    Process { id: ready; command: ["sh", "-c", ": > \"$0/hearth-greeter-ready\"", root.runDir] }
    Timer { interval: 900; running: true; onTriggered: { ready.running = true; full.take(); } }
    Process { id: power }

    // ---------------------------------------------------------------- the fireside
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: "#17110e" }
            GradientStop { position: 0.7; color: "#0f0b09" }
            GradientStop { position: 1.0; color: "#2a140a" }
        }
    }
    Image {
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom
        width: parent.width * 1.2; height: parent.height * 0.6
        source: "file://" + root.assets + "/ember-glow.png"; opacity: 0.5
    }

    component Field: Rectangle {
        id: f
        property alias text: input.text
        property string label: ""
        property string hint: ""
        property bool secret: false
        property bool typedHere: false
        signal edited()
        function take() { input.forceActiveFocus(); root.last = f; Nav.ring = false; }
        function put(t) { input.insert(input.cursorPosition, t); f.typedHere = true; f.edited(); }
        function cut(n) { input.remove(Math.max(0, input.cursorPosition - n), input.cursorPosition); f.typedHere = true; f.edited(); }
        Layout.fillWidth: true
        implicitHeight: Theme.px(70)
        radius: Theme.px(12)
        color: Theme.panel2
        border.width: input.activeFocus ? 3 : 1
        border.color: input.activeFocus ? Theme.accent : Theme.line
        Text {
            x: Theme.px(16); y: Theme.px(9); text: f.label; color: Theme.muted
            font.family: Theme.font; font.pixelSize: Theme.px(13)
        }
        Text {
            x: Theme.px(16); y: Theme.px(33); visible: input.text === "" && f.hint !== ""; text: f.hint; color: Theme.muted; opacity: 0.7
            font.family: Theme.font; font.pixelSize: Theme.px(18)
        }
        TextInput {
            id: input
            x: Theme.px(16); y: Theme.px(32); width: parent.width - Theme.px(32); clip: true
            color: Theme.text; selectionColor: Theme.accent; selectedTextColor: Theme.accentInk
            font.family: Theme.font; font.pixelSize: Theme.px(19)
            echoMode: f.secret && !root.showPassword ? TextInput.Password : TextInput.Normal
            maximumLength: 128
            enabled: !root.busy
            Accessible.role: Accessible.EditableText; Accessible.name: f.label
            onTextEdited: { f.typedHere = true; f.edited(); }
            onActiveFocusChanged: if (activeFocus) root.last = f
            Keys.onPressed: e => {
                const i = root.fieldList.indexOf(f);
                if (e.key === Qt.Key_Down || e.key === Qt.Key_Tab || ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter) && i < root.fieldList.length - 1)) {
                    if (i < root.fieldList.length - 1) root.fieldList[i + 1].take(); else root.toChips();
                    e.accepted = true;
                } else if (e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) {
                    if (i > 0) root.fieldList[i - 1].take();
                    e.accepted = true;
                } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                    root.go(); e.accepted = true;
                } else if (e.key === Qt.Key_Escape) {
                    root.toChips(); e.accepted = true;
                }
            }
        }
        MouseArea { anchors.fill: parent; enabled: !input.activeFocus; onPressed: f.take() }
    }

    // The buttons, from the keyboard or a controller.
    function toChips() { keys.forceActiveFocus(); Nav.ring = true; Nav.setLayer("main", root); }
    Item {
        id: keys
        Keys.onPressed: e => {
            const osk = root.oskOpen && Nav.layer === "osk" && board.item;
            const dir = e.key === Qt.Key_Up ? "up" : e.key === Qt.Key_Down ? "down" : e.key === Qt.Key_Left ? "left" : e.key === Qt.Key_Right ? "right" : "";
            e.accepted = true;
            if (osk) {
                if (dir) board.item.press(dir);
                else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) board.item.press("a");
                else if (e.key === Qt.Key_Backspace) board.item.press("x");
                else if (e.key === Qt.Key_Escape) root.closeOsk();
                else e.accepted = false;
                return;
            }
            if (dir) { if (!Nav.move(dir, root) && dir === "up") root.last.take(); }
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { const c = Nav.ensure(root); if (c) c.activated(); }
            else if (e.key === Qt.Key_Backtab || e.key === Qt.Key_Escape) root.last.take();
            else if (e.key === Qt.Key_Tab) Nav.move("right", root) || Nav.move("down", root);
            else e.accepted = false;
        }
    }
    function openOsk() { if (!board.item) return; oskOpen = true; board.item.reset(); keys.forceActiveFocus(); Nav.setLayer("osk", root); }
    function closeOsk() { oskOpen = false; toChips(); }

    // ---------------------------------------------------------------- the page
    Flickable {
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: root.oskOpen ? oskBox.top : parent.bottom }
        contentHeight: Math.max(height, page.implicitHeight + Theme.px(60)); clip: true
        contentY: root.oskOpen ? Math.max(0, Math.min(contentHeight - height, root.last.mapToItem(page, 0, 0).y - Theme.px(40))) : 0
        ColumnLayout {
            id: page
            anchors.centerIn: parent
            width: Math.min(parent.width - Theme.px(60), Theme.px(560))
            spacing: Theme.px(12)
            Image { Layout.alignment: Qt.AlignHCenter; source: "file://" + root.assets + "/hearth-logo.png"; Layout.preferredWidth: Theme.px(64); Layout.preferredHeight: Theme.px(64); fillMode: Image.PreserveAspectFit }
            Text { Layout.alignment: Qt.AlignHCenter; text: "Welcome to Hearth"; color: Theme.text; font.family: Theme.font; font.pixelSize: Theme.px(34); font.weight: Font.DemiBold }
            Text { Layout.alignment: Qt.AlignHCenter; text: "Make your account. It's kept on this PC."; color: Theme.muted; font.family: Theme.font; font.pixelSize: Theme.px(16) }
            Field { id: full; label: "Your name"; onEdited: if (!name.typedHere) name.text = root.nameFrom(text) }
            Field { id: name; label: "Account name (your folder in Users)"; hint: "small letters" }
            RowLayout {
                Layout.fillWidth: true; spacing: Theme.px(12)
                Field { id: pass; label: "Password"; secret: true }
                Field { id: again; label: "The password again"; secret: true }
            }
            Text { text: "When this PC starts"; color: Theme.muted; font.family: Theme.font; font.pixelSize: Theme.px(14); Layout.topMargin: Theme.px(4) }
            Flow {
                Layout.fillWidth: true; spacing: Theme.px(8)
                Chip { text: "Ask for my password"; checked: root.mode === "start"; preferred: true; enabled: !root.busy; onActivated: root.mode = "start" }
                Chip { text: "Ask, and when it wakes up too"; checked: root.mode === "always"; enabled: !root.busy; onActivated: root.mode = "always" }
                Chip { text: "Go straight to the desktop"; checked: root.mode === "auto"; enabled: !root.busy; onActivated: root.mode = "auto" }
            }
            Text {
                Layout.fillWidth: true; wrapMode: Text.WordWrap; visible: text !== ""; horizontalAlignment: Text.AlignHCenter
                text: root.message; color: root.wrong ? Theme.danger : Theme.text; font.family: Theme.font; font.pixelSize: Theme.px(16)
                Accessible.role: Accessible.AlertMessage; Accessible.name: text
            }
            RowLayout {
                Layout.fillWidth: true; Layout.topMargin: Theme.px(6); spacing: Theme.px(8)
                Chip { text: root.showPassword ? "Hide password" : "Show password"; onActivated: root.showPassword = !root.showPassword }
                Chip { text: "Keyboard"; name: "On-screen keyboard"; visible: board.item !== null; onActivated: root.oskOpen ? root.closeOsk() : root.openOsk() }
                Chip { text: "Shut down"; enabled: !root.busy; onActivated: { power.command = ["systemctl", "poweroff"]; power.running = true; } }
                Item { Layout.fillWidth: true }
                Chip { text: "Start using Hearth"; primary: true; enabled: !root.busy; onActivated: root.go() }
            }
        }
    }
    Item {
        id: oskBox
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.px(16) }
        height: Math.min(parent.height * 0.42, Theme.px(380)); visible: root.oskOpen
        Loader {
            id: board
            anchors.fill: parent
            source: "GreeterOsk.qml"
            onLoaded: item.layouts = ["us"]
        }
        Connections {
            target: board.item
            ignoreUnknownSignals: true
            function onTyped(text) { root.last.put(text); }
            function onBack(n) { root.last.cut(n); }
            function onEnter() { const i = root.fieldList.indexOf(root.last); if (i < root.fieldList.length - 1) root.last = root.fieldList[i + 1]; else { root.closeOsk(); root.go(); } }
            function onHide() { root.closeOsk(); }
            function onLeave() { root.toChips(); }
        }
    }
}
