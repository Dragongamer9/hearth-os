// The lock screen for Desktop Mode (Mantel): Super+L, "Lock" in the power menu, or by itself when the device
// wakes from sleep (Hearth Settings › Sign-in › Lock when waking). Covers every screen (the compositor keeps
// everything else hidden until it's unlocked) and checks your password with the system (PAM), like the login
// screen. It has its own keyboard on screen (tap, or move with the arrow keys / D-pad and press Enter), since
// the regular on-screen keyboard can't show over a locked screen. On KWin it hands locking to KWin's locker with
// Hearth's own lock screen in it (desktop/kwin-lock, docs/KWIN-INPUT.md).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pam

Scope {
    id: root
    property bool locked: false
    onLockedChanged: {
        if (locked && onKwin) lockedAt = new Date();   // lockedAt: KWin's locker said so
        DeskState.locked = locked;
        // logind's LockedHint (what Phone link and other apps read to know it's locked; KWin's locker sets its own).
        // Only a hint: whatever happens to it, locking itself doesn't depend on it.
        if (!onKwin) Quickshell.execDetached(["busctl", "call", "--system", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto",
                                              "org.freedesktop.login1.Session", "SetLockedHint", "b", locked ? "true" : "false"]);
        // 1.14: vaults set to lock with the screen are locked (hearth-vaults), and the fingerprint (if you turned it on)
        // is asked for next to the password. Leaving the lock screen stops the fingerprint.
        if (locked) { noPassCheck.running = false; noPassCheck.running = true; keysShown = false; vaultLock.running = false; vaultLock.running = true; fpTries = 0; fpInfo = ""; if (!onKwin) { fpCheck.running = false; fpCheck.running = true; } }
        else {
            if (fpPam.active) fpPam.abort();
            // A vault that couldn't lock with the screen (files open in it): said once you're back, so it's not a surprise.
            if (vaultProblems.length) {
                const t = vaultProblems.join(" ");
                vaultProblems = [];
                Quickshell.execDetached(["notify-send", "-a", "Hearth", "-i", "dialog-warning", "A vault stayed unlocked", t + " Lock it from the bar's vault button or Settings › Vaults."]);
            }
        }
    }
    property var vaultProblems: []     // what hearth-vaults lock-all --screen couldn't lock
    readonly property string vaultsHelper: decodeURIComponent(Qt.resolvedUrl("hearth-vaults").toString().replace(/^file:\/\//, ""))
    Process {
        id: vaultLock
        command: ["sh", "-c", "[ -e \"$HOME/.config/nimbus/vaults.json\" ] || exit 0; exec python3 \"$0\" lock-all --screen", root.vaultsHelper]
        stdout: StdioCollector {
            onStreamFinished: {
                try { const o = JSON.parse(text.trim().split("\n").pop() || "{}"); root.vaultProblems = (o && Array.isArray(o.problems)) ? o.problems : []; }
                catch (e) { root.vaultProblems = []; }
            }
        }
    }

    // ---- Fingerprint (1.14, docs/FINGERPRINT.md): a second PAM conversation (service hearth-fingerprint) NEXT TO the
    // password one, never in its place: the password always unlocks. Only when your name is in
    // /etc/nimbus/fingerprint/lock (Settings › Sign-in options); a few tries, then the reader rests until the next lock.
    property bool fpOn: false
    property string fpInfo: ""
    property int fpTries: 0
    Process {
        id: fpCheck
        command: ["sh", "-c", "grep -qx -- \"$1\" \"$0\" 2>/dev/null && command -v fprintd-list >/dev/null && echo on", "/etc/nimbus/fingerprint/lock", Quickshell.env("USER") || ""]
        stdout: StdioCollector {
            onStreamFinished: {
                root.fpOn = text.trim() === "on";
                if (root.fpOn && root.locked && !root.onKwin) root.startFp();
            }
        }
    }
    function startFp() {
        if (fpPam.active || !locked) return;
        fpInfo = "Or touch the fingerprint reader";
        fpPam.start();
    }
    Timer { id: fpRetry; interval: 1500; onTriggered: root.startFp() }
    PamContext {
        id: fpPam
        config: "hearth-fingerprint"
        onPamMessage: {
            if (fpPam.responseRequired) fpPam.respond("");      // pam_fprintd asks nothing; never the password here
            else if (fpPam.message !== "") root.fpInfo = /place|swipe|touch/i.test(fpPam.message) ? "Or touch the fingerprint reader" : fpPam.message;
        }
        onCompleted: result => {
            if (result === PamResult.Success) { root.locked = false; root.typed = ""; root.fpInfo = ""; return; }
            root.fpTries++;
            HearthLog.say("unlocking with a finger", "it wasn't recognised", "warn");
            root.fpInfo = root.fpTries < 3 ? "That finger wasn't recognised. Try again, or type your password" : "Type your password (the reader rests until the next lock)";
            if (root.fpTries < 3 && root.locked) fpRetry.start();
        }
        onError: root.fpInfo = ""
    }
    property string typed: ""
    // 1.18: on a lock screen made of blocks the on-screen keys show when asked for (the password box, or the arrows /
    // D-pad); typing on a keyboard always works.
    property bool keysShown: false
    property string message: ""
    property bool busy: false
    property bool caps: false              // Caps Lock, as the letters typed show it (like the login screen)
    // A red "isn't right" goes with the first letter of the next try.
    onTypedChanged: if (typed !== "" && message !== "") message = ""
    // The key that wakes a dark screen isn't part of the password, and only that one key: the screen comes on with it, a
    // moment before the key gets here or a moment after.
    readonly property bool dark: DeskState.screenOff
    property bool wakeKey: false           // the next key is (or was, once wakeSeen) the one that woke it
    property bool wakeSeen: false
    property real litAt: 0
    onDarkChanged: {
        if (dark) { wakeKey = true; wakeSeen = false; }
        else { litAt = Date.now(); if (wakeSeen) wakeKey = false; }
    }
    function wakes() {
        if (!wakeKey || wakeSeen) return false;
        if (dark) { wakeSeen = true; return true; }
        wakeKey = false;
        return Date.now() - litAt < 400;
    }
    // On KWin (HEARTH_WM=kwin) there's no ext-session-lock-v1, so WlSessionLock would cover nothing: KWin's own
    // locker locks instead (fail-safe: it stays covered even if its screen crashes), showing Hearth's lock screen
    // (desktop/kwin-lock). `locked` then follows KWin's locker (org.freedesktop.ScreenSaver ActiveChanged).
    readonly property bool onKwin: Quickshell.env("HEARTH_WM") === "kwin"

    property var lockedAt: new Date()     // when it locked (system-settings); KWin's locker: when it said so
    function lock() {
        if (onKwin) { kwinLock.running = false; kwinLock.running = true; return; }
        if (!locked) { typed = ""; message = ""; again = false; caps = false; lockedAt = new Date(); locked = true; }
    }

    // KWin: first hearth-lockcheck (is KWin's locker there, and will it show Hearth's lock screen? If it couldn't, KWin
    // would keep the screen covered by its emergency screen: on a handheld without a keyboard, a lockout). Only then
    // lock through KWin's locker, and check it really locked. Either failing: say so loudly, never a silent "locked".
    readonly property string lockcheck: decodeURIComponent(Qt.resolvedUrl("hearth-lockcheck").toString().replace(/^file:\/\//, ""))
    Process {
        id: kwinLock
        command: ["sh", "-c", "out=$(python3 \"$0\") || { echo \"nolock $out\"; exit 0; }; gdbus call --session --dest org.freedesktop.ScreenSaver --object-path /ScreenSaver --method org.freedesktop.ScreenSaver.Lock >/dev/null 2>&1; for i in 1 2 3 4 5 6 7 8 9 10; do gdbus call --session --dest org.freedesktop.ScreenSaver --object-path /ScreenSaver --method org.freedesktop.ScreenSaver.GetActive 2>/dev/null | grep -q true && { echo locked; exit 0; }; sleep 0.5; done; echo failed", root.lockcheck]
        stdout: SplitParser {
            onRead: l => {
                const line = l.trim();
                if (line === "locked") { root.locked = true; return; }
                root.locked = false;
                let why = "KWin's screen locker didn't answer";
                if (line.indexOf("nolock ") === 0) {
                    try { why = JSON.parse(line.slice(7)).why || why; } catch (e) { why = "the lock screen isn't ready"; }
                    why += ". Hearth didn't lock, so you can't be locked out";
                }
                console.warn("Lock: not locked: " + why);
                SettingsNav.toast("The screen isn't locked: " + why);
                Quickshell.execDetached(["notify-send", "-u", "critical", "-a", "Hearth", "The screen isn't locked",
                    why + ". Nothing is covering your desktop. Try Lock again, or sign out."]);
            }
        }
    }
    // Warms hearth-lockcheck's test of the lock screen at start, so the first lock doesn't wait for it.
    Process { running: root.onKwin; command: ["python3", root.lockcheck] }
    Process {
        running: root.onKwin
        command: ["gdbus", "monitor", "--session", "--dest", "org.freedesktop.ScreenSaver", "--object-path", "/ScreenSaver"]
        stdout: SplitParser {
            onRead: l => {
                if (l.indexOf("ActiveChanged (true") >= 0) root.locked = true;
                else if (l.indexOf("ActiveChanged (false") >= 0) root.locked = false;
            }
        }
    }
    // Dec 4, 2026 (the owner locked his laptop by accident and, with no password on his account, couldn't get back
    // in): the password is checked first the way every other Hearth password check is (hearth-admin, hearth-core,
    // Firehold's lock): pam_unix's own helper with nullok, so an account with no password unlocks with nothing typed,
    // whatever PAM's "login" stack says about empty passwords. Only if that says no does PAM get asked (so anything
    // else PAM allows still unlocks). Never a lock that can't be unlocked.
    // Dec 24, 2026 ("That password isn't right" for the right one): what's being checked is put aside (asked) and the box is
    // free at once. Before, letters typed while a wrong password (or an Enter that only woke the screen) was still being
    // checked, a second or two, were wiped when the answer came, and the rest of the right password was then wrong too.
    property string asked: ""
    property bool again: false             // Enter came while it was checking: what was typed since is checked next
    function tryUnlock() {
        if (busy) { again = typed !== ""; return; }
        busy = true; message = ""; again = false;
        asked = typed; typed = "";
        chk.payload = asked;
        chk.stdinEnabled = true;
        chk.running = true;
    }
    readonly property string me: Quickshell.env("USER") || ""
    Process {
        id: chk
        property string payload: ""
        command: ["sh", "-c", "for c in /usr/sbin/unix_chkpwd /sbin/unix_chkpwd /usr/bin/unix_chkpwd /usr/libexec/unix_chkpwd; do [ -x \"$c\" ] && exec \"$c\" \"$0\" nullok; done; cat >/dev/null; exit 9", root.me]
        onStarted: { chk.write(chk.payload + "\u0000"); chk.payload = ""; chk.stdinEnabled = false; }
        onExited: (code, status) => {
            if (code === 0 && root.me !== "") { root.openPasswords(root.asked); root.busy = false; root.locked = false; root.typed = ""; root.asked = ""; root.again = false; }
            else pam.start();
        }
    }
    // The helper above only says yes or no, so the saved passwords (GNOME Keyring, which PAM's "login" opens) never heard the
    // password: after signing in by itself they stayed shut however often you unlocked, and every app waited on them. PAM hears
    // it now, after the screen is open already: whatever it answers, or if it never does, changes nothing about the lock.
    function openPasswords(word) {
        if (word === "") return;
        if (keyringPam.active) keyringPam.abort();
        keyringPam.word = word;
        if (keyringPam.start()) keyringLate.restart(); else keyringPam.word = "";
    }
    PamContext {
        id: keyringPam
        property string word: ""
        onPamMessage: { if (keyringPam.responseRequired) { const w = keyringPam.word; keyringPam.word = ""; keyringPam.respond(w); } }
        onCompleted: { keyringPam.word = ""; keyringLate.stop(); }
        onError: { keyringPam.word = ""; keyringLate.stop(); }
    }
    Timer { id: keyringLate; interval: 20000; onTriggered: { keyringPam.word = ""; if (keyringPam.active) keyringPam.abort(); } }
    // Whether this account has a password at all (an empty one passes the helper): when it doesn't, the lock screen
    // says "No password: press Enter" instead of asking for one.
    property bool noPassword: false
    Process {
        id: noPassCheck
        command: ["sh", "-c", "for c in /usr/sbin/unix_chkpwd /sbin/unix_chkpwd /usr/bin/unix_chkpwd /usr/libexec/unix_chkpwd; do [ -x \"$c\" ] && { printf '\\0' | \"$c\" \"$0\" nullok && echo none; exit 0; }; done", root.me]
        stdout: StdioCollector { onStreamFinished: root.noPassword = text.trim() === "none" }
    }

    PamContext {
        id: pam
        onPamMessage: { if (pam.responseRequired) pam.respond(root.asked); }
        onCompleted: result => {
            root.busy = false;
            if (result === PamResult.Success) { root.locked = false; root.typed = ""; }
            else root.refused(root.asked === "" ? "Type your password" : "That password isn't right");
            root.asked = "";
        }
        onError: { root.busy = false; root.asked = ""; root.refused("Couldn't check the password"); }
    }

    // Not let in: what was typed meanwhile stays (never cleared here), and is checked when its Enter came already.
    function refused(why) {
        HearthLog.say("unlocking", why, "warn");
        message = why;
        if (again) { again = false; Qt.callLater(tryUnlock); }
    }

    // Lock when going to sleep (so it's locked when the device wakes), if that's turned on.
    Process {
        running: Settings.lockOnWake
        command: ["gdbus", "monitor", "--system", "--dest", "org.freedesktop.login1", "--object-path", "/org/freedesktop/login1"]
        stdout: SplitParser { onRead: l => { if (l.indexOf("PrepareForSleep (true") >= 0) root.lock(); } }
    }

    // `loginctl lock-session` (and apps that ask the system to lock, like a password manager's "lock now"): this
    // session's Lock signal from logind.
    Process {
        running: true
        command: ["sh", "-c", "p=$(busctl --system call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager GetSession s \"${XDG_SESSION_ID:-auto}\" 2>/dev/null | cut -d' ' -f2 | tr -d '\"'); [ -n \"$p\" ] && exec gdbus monitor --system --dest org.freedesktop.login1 --object-path \"$p\""]
        // Unlock too (`loginctl unlock-session`, what logind sends when the session is unlocked from elsewhere, like
        // another sign-in on a text screen with Ctrl+Alt+F3): a way back in that doesn't depend on this screen.
        stdout: SplitParser { onRead: l => { if (l.indexOf(".Session.Lock (") >= 0) root.lock(); else if (l.indexOf(".Session.Unlock (") >= 0 && !root.onKwin) { root.locked = false; root.typed = ""; root.busy = false; } } }
    }

    WlSessionLock {
        id: session
        locked: root.locked && !root.onKwin

        WlSessionLockSurface {
            id: surface
            color: Theme.bg

            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#17110e" }
                    GradientStop { position: 0.7; color: "#0f0b09" }
                    GradientStop { position: 1.0; color: "#2a140a" }
                }
            }
            Image { anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; width: parent.width * 1.2; height: parent.height * 0.6; source: Qt.resolvedUrl("images/ember-glow.png"); opacity: 0.5 }

            // 1.18: the lock screen made of blocks (docs/mockups/checklists/lock-screen-blocks.md). LockBlocks.qml only
            // draws (no focus, nothing opens anything) and LockPassword.qml only shows what this file has; the password
            // is still typed into and checked by this file (PAM, above). Either file failing to load, or no lock layout,
            // leaves this plain lock screen as it always was: never a lock that can't be unlocked.
            Loader {
                id: blocksLoader
                anchors.fill: parent
                active: root.locked
                source: "LockBlocks.qml"
                onLoaded: item.lockedAt = Qt.binding(() => root.lockedAt)
            }
            readonly property bool blocksReady: blocksLoader.status === Loader.Ready && !!blocksLoader.item && blocksLoader.item.ready === true
            readonly property bool blocksOn: blocksReady && pwLoader.status === Loader.Ready && !!pwLoader.item
            Loader {
                id: pwLoader
                z: 5
                active: surface.blocksReady
                source: "LockPassword.qml"
                x: surface.blocksReady ? blocksLoader.item.pwRect.x : 0
                y: surface.blocksReady ? blocksLoader.item.pwRect.y : 0
                width: surface.blocksReady ? blocksLoader.item.pwRect.width : 0
                height: surface.blocksReady ? blocksLoader.item.pwRect.height : 0
                onLoaded: {
                    item.typed = Qt.binding(() => root.typed);
                    item.busy = Qt.binding(() => root.busy);
                    item.message = Qt.binding(() => root.message);
                    item.hint = Qt.binding(() => (root.caps && root.typed !== "" ? "Caps Lock is on" : "") || root.fpInfo || (root.noPassword ? "No password on this account: press Enter" : root.fpOn ? "Fingerprint, or your password" : "Your password"));
                    item.retro = Qt.binding(() => surface.blocksReady && blocksLoader.item.pwRetro);
                    item.st = Qt.binding(() => surface.blocksReady ? blocksLoader.item.pwBlock.style : ({}));
                    item.unlock.connect(() => root.tryUnlock());
                    item.keys.connect(() => { root.keysShown = !root.keysShown; kb.forceActiveFocus(); });
                    item.shutDown.connect(() => Quickshell.execDetached(["systemctl", "poweroff"]));
                }
            }

            ColumnLayout {
                anchors.horizontalCenter: parent.horizontalCenter
                y: surface.blocksOn ? parent.height - height - 30 : (parent.height - height) / 2
                z: 6
                width: Math.min(parent.width - 80, 760)
                spacing: 14

                Text {
                    id: clock
                    visible: !surface.blocksOn
                    Layout.alignment: Qt.AlignHCenter
                    color: Theme.text; font.family: Theme.font; font.pixelSize: 84; font.weight: Font.DemiBold
                    text: Settings.clockTime(new Date())
                    Timer { interval: 5000; running: root.locked; repeat: true; triggeredOnStart: true
                        onTriggered: { clock.text = Settings.clockTime(new Date()); date.text = Qt.formatDate(new Date(), "dddd, MMMM d"); } }
                }
                Text { id: date; visible: !surface.blocksOn; Layout.alignment: Qt.AlignHCenter; color: Theme.muted; font.family: Theme.font; font.pixelSize: 20 }
                // Notifications from apps you let show here (Settings › Notifications, 1.14; none unless you turn it on
                // for an app): the three newest since the screen locked, the app's name and the title only.
                Repeater {
                    model: root.locked && !surface.blocksOn ? DeskState.history.filter(h => h.lock && h.time >= root.lockedAt).slice(0, 3) : []
                    delegate: Rectangle {
                        required property var modelData
                        Layout.alignment: Qt.AlignHCenter
                        Layout.preferredWidth: 420; implicitHeight: 52; radius: 12
                        color: Theme.panel2; border.color: Theme.line
                        Column {
                            anchors.verticalCenter: parent.verticalCenter; anchors.left: parent.left; anchors.leftMargin: 14
                            width: parent.width - 28
                            Text { text: modelData.app; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; elide: Text.ElideRight; width: parent.width }
                            Text { text: modelData.summary; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; elide: Text.ElideRight; width: parent.width }
                        }
                    }
                }

                Rectangle {
                    visible: !surface.blocksOn
                    Layout.alignment: Qt.AlignHCenter; Layout.topMargin: 24
                    Layout.preferredWidth: 420; Layout.preferredHeight: 56; radius: 14
                    color: Theme.panel2; border.color: root.message ? Theme.danger : Theme.line; border.width: 2
                    Text {
                        anchors.centerIn: parent
                        text: root.busy && !root.typed.length ? "Checking…" : root.typed.length ? "•".repeat(root.typed.length) : "Password"
                        color: root.typed.length ? Theme.text : Theme.muted; font.family: Theme.font; font.pixelSize: 22
                    }
                }
                Text { Layout.alignment: Qt.AlignHCenter; visible: root.message !== "" && !surface.blocksOn; text: root.message; color: Theme.danger; font.family: Theme.font; font.pixelSize: 14 }
                Text { Layout.alignment: Qt.AlignHCenter; visible: root.caps && root.typed !== "" && !surface.blocksOn; text: "Caps Lock is on"; color: Theme.accent; font.family: Theme.font; font.pixelSize: 14 }
                Row {
                    Layout.alignment: Qt.AlignHCenter
                    visible: root.fpInfo !== "" && !surface.blocksOn
                    spacing: 8
                    Icon { anchors.verticalCenter: parent.verticalCenter; name: "fingerprint"; size: 20; color: Theme.accent }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: root.fpInfo; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14 }
                }

                // Its own keyboard: tap, or arrows / D-pad and Enter.
                Item {
                    id: kb
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredWidth: Math.min(surface.width - 80, 760)
                    Layout.preferredHeight: !surface.blocksOn || root.keysShown ? 5 * 54 : 0
                    focus: true
                    property bool upper: false
                    property bool sym: false
                    property int r: 1
                    property int c: 0
                    readonly property var letters: [
                        ["1","2","3","4","5","6","7","8","9","0"],
                        ["q","w","e","r","t","y","u","i","o","p"],
                        ["a","s","d","f","g","h","j","k","l","⌫"],
                        ["⇧","z","x","c","v","b","n","m","#+=","Unlock"]]
                    readonly property var symbols: [
                        ["!","@","#","$","%","^","&","*","(",")"],
                        ["-","_","=","+","[","]","{","}","\\","|"],
                        [";",":","'","\"",",",".","<",">","/","⌫"],
                        ["⇧","?","~","`"," ","€","£","¥","abc","Unlock"]]
                    readonly property var rows: sym ? symbols : letters
                    function label(k) { return (upper && k.length === 1 && /[a-z]/.test(k)) ? k.toUpperCase() : (k === " " ? "Space" : k); }
                    function press(k) {
                        if (k === "⌫") root.typed = root.typed.slice(0, -1);
                        else if (k === "⇧") upper = !upper;
                        else if (k === "#+=" ) sym = true;
                        else if (k === "abc") sym = false;
                        else if (k === "Unlock") root.tryUnlock();
                        else { root.typed += label(k) === "Space" ? " " : label(k); if (upper) upper = false; }
                    }
                    Keys.onPressed: e => {
                        if (root.wakes()) { e.accepted = true; return; }
                        if (e.key === Qt.Key_Left) c = Math.max(0, c - 1);
                        else if (e.key === Qt.Key_Right) c = Math.min(rows[r].length - 1, c + 1);
                        else if (e.key === Qt.Key_Up) r = Math.max(0, r - 1);
                        else if (e.key === Qt.Key_Down) r = Math.min(rows.length - 1, r + 1);
                        else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                            // Moving around the keys: Enter presses the lit key. Typing: Enter unlocks.
                            if (navigating) press(rows[r][c]); else root.tryUnlock();
                        }
                        else if (e.key === Qt.Key_Backspace) root.typed = root.typed.slice(0, -1);
                        else if (e.key === Qt.Key_Escape) root.typed = "";
                        else if (e.text && e.text.length === 1 && e.text >= " ") {                   // a real keyboard
                            const t = e.text;
                            if (t.toLowerCase() !== t.toUpperCase()) root.caps = (t === t.toUpperCase()) !== !!(e.modifiers & Qt.ShiftModifier);
                            root.typed += t;
                        }
                        else return;
                        if (e.key === Qt.Key_Left || e.key === Qt.Key_Right || e.key === Qt.Key_Up || e.key === Qt.Key_Down) { navigating = true; root.keysShown = true; }
                        else if (e.key !== Qt.Key_Return && e.key !== Qt.Key_Enter) navigating = false;
                        e.accepted = true;
                    }
                    property bool navigating: false

                    Column {
                        anchors.fill: parent
                        visible: !surface.blocksOn || root.keysShown
                        spacing: 6
                        Repeater {
                            model: kb.rows
                            delegate: Row {
                                id: line
                                required property var modelData
                                required property int index
                                spacing: 6
                                Repeater {
                                    model: line.modelData
                                    delegate: Rectangle {
                                        id: key
                                        required property string modelData
                                        required property int index
                                        readonly property bool lit: kb.navigating && kb.r === line.index && kb.c === index
                                        width: (kb.width - 9 * 6) / 10; height: 48; radius: 10
                                        color: modelData === "Unlock" ? Theme.accent : (modelData === "⇧" && kb.upper) ? Theme.panel3 : tap.pressed ? Theme.panel3 : Theme.panel2
                                        border.width: 2; border.color: lit ? Theme.accent : "transparent"
                                        Text {
                                            anchors.centerIn: parent; text: kb.label(key.modelData)
                                            color: key.modelData === "Unlock" ? Theme.accentInk : Theme.text
                                            font.family: Theme.font; font.pixelSize: key.modelData.length > 1 ? 15 : 20; font.weight: Font.Medium
                                        }
                                        MouseArea { id: tap; anchors.fill: parent; onClicked: { kb.r = line.index; kb.c = key.index; kb.press(key.modelData); kb.forceActiveFocus(); } }
                                    }
                                }
                            }
                        }
                    }
                }
                Text {
                    visible: !surface.blocksOn || root.keysShown
                    Layout.alignment: Qt.AlignHCenter
                    text: root.noPassword ? "No password on this account: press Enter (or pick Unlock with the D-pad and A)" : "Type your password, or pick keys with the D-pad / right stick and A"
                    color: Theme.muted; font.family: Theme.font; font.pixelSize: 13
                }
            }
            Component.onCompleted: kb.forceActiveFocus()
        }
    }
}
