// The side panel's Phone (board 9): its battery, its notifications with an answer, files both ways, a picture from its camera
// (Hearth Connect's service, over its own socket), and an Android phone's live screen to click and type on, its sound and its
// mic (scrcpy, which you get here the first time: hearth-layout side phone-*). Only what this phone can really do is shown.
import QtQuick
import Quickshell
import Quickshell.Io
import "side.js" as S

Item {
    id: pg
    property var sp: null
    property var link: null              // hearth-phone state: { installed, enabled, running }
    property var st: null                // the service's state, live
    readonly property var phone: S.theOne(st)
    readonly property bool near: !!phone && phone.reachable === true
    readonly property var can: S.can(phone)
    readonly property var note: S.newest(phone)
    readonly property int pct: S.battery(phone)
    property string sheet: ""            // "" | notes | files | setup
    property string said: ""
    property bool answering: false
    function begin() { look(); if (keys.visible) keys.forceActiveFocus(); else bell.forceActiveFocus(); }
    function back() {
        if (answering) { answering = false; reply.forceActiveFocus(); return true; }
        if (sheet !== "") { sheet = ""; said = ""; bell.forceActiveFocus(); return true; }
        if (keys.activeFocus) { bigB.forceActiveFocus(); return true; }
        return false;
    }
    function put(what, text) { if (what === "sheet") sheet = text; else if (what === "live") live(text); else if (what === "press") { const p = text.split(","); tell({ t: "down", x: +p[0], y: +p[1] }); tell({ t: "up", x: +p[0], y: +p[1] }); } else if (what === "type") tell({ text: text }); else if (what === "reply") answer(text); else if (what === "sound") hearIt(false); else if (what === "mic") hearIt(true); }
    function state_() { return { phone: phone ? phone.name : "", battery: pct, near: near, note: note ? note.title : "", can: can, live: frame !== "", w: fw, h: fh, tools: tools, sheet: sheet, said: said, sound: !!sound, mic: !!mic }; }
    function tellMe(t) { said = t; }

    // ---------------------------------------------------------------- Hearth Connect's service
    function look() { sp.helper(["hearth-phone", "state"], v => { if (!pg) return; pg.link = v; if (v && v.state) pg.st = v.state; sock.connected = !!v && v.running === true; if (pg.can.live && pg.near) pg.lookTools(true); }); }
    property int seq: 0
    property var waiting: ({})
    Socket {
        id: sock
        path: Quickshell.env("HEARTH_CONNECT_SOCKET") || pg.sp && pg.sp.runDir + "/hearth/connect.sock" || ""
        connected: false
        parser: SplitParser { onRead: l => {
            let v = null; try { v = JSON.parse(l); } catch (e) { return; }
            if (v.event) { if (v.event === "send-failed") pg.said = "It couldn't be sent: " + (v.data.error || "the phone didn't answer"); else if (v.event === "sent") pg.said = "Sent to " + v.data.to; ask.start(); return; }
            const c = pg.waiting[v.id]; if (c) { const w = Object.assign({}, pg.waiting); delete w[v.id]; pg.waiting = w; c(v); }
        } }
    }
    Timer { id: ask; interval: 150; onTriggered: pg.call("state", {}, v => { if (v.ok) pg.st = v.data; }) }      // (several changes at once are one look)
    function call(cmd, args, cb) {
        if (!sock.connected) { if (cb) cb({ ok: false, error: "Phone link isn't running" }); return; }
        const id = ++seq; if (cb) waiting = Object.assign({}, waiting, { [id]: cb });
        sock.write(JSON.stringify({ id: id, cmd: cmd, args: args }) + "\n"); sock.flush();
    }
    function act(cmd, args, ok) { call(cmd, Object.assign({ id: phone.id }, args), v => { pg.said = v.ok ? ok : v.error; }); }
    function answer(t) { if (!note || !note.replyId || t.trim() === "") return; call("reply", { id: phone.id, replyId: note.replyId, message: t.trim() }, v => { pg.said = v.ok ? "Your answer is on its way" : v.error; }); answering = false; reply.forceActiveFocus(); }
    function sendFiles() { sp.pickFiles("Send to " + phone.name, l => { if (l.length) act("share", { paths: l }, l.length === 1 ? "Sending 1 file" : "Sending " + l.length + " files"); }); }
    readonly property var files: { const l = st && st.files && phone ? st.files.filter(f => f.device === phone.id) : []; return l; }
    readonly property var got: { const l = st && st.log && phone ? st.log.filter(e => e.event === "file-saved" && e.data && (!e.data.device || e.data.device === phone.id)) : []; return l.slice(0, 20); }

    // ---------------------------------------------------------------- the live screen
    property var tools: null
    property string serial: ""
    property var stream: null
    property string frame: ""
    property int fw: 0
    property int fh: 0
    property string liveNote: ""
    function lookTools(start) { sp.run(["phone-tools"], null, r => { if (!r.ok) { pg.tools = null; pg.liveNote = r.error; return; } pg.tools = r; if (r.here) pg.sp.adbUsed = true; pg.serial = S.serialFor(pg.phone, r.phones); if (start && pg.serial !== "" && !pg.stream) pg.live(pg.serial); }); }
    function live(s) {
        if (stream || !tools || !tools.picture || sp.bigger) return;
        serial = s; liveNote = "Starting its screen"; sheet = "";
        stream = sp.run(["phone-screen", s], null, r => { pg.stream = null; pg.frame = ""; pg.liveNote = r.ok ? "" : r.error; }, v => { if (v.frame) { pg.fw = v.w; pg.fh = v.h; pg.frame = "file://" + v.frame + "?" + v.n; } });
    }
    function tell(o) { if (stream) stream.write(JSON.stringify(o) + "\n"); }
    function bigger() { if (stream) { sp.stop(stream); stream = null; frame = ""; } sp.openBig(serial, phone ? phone.name : "Phone"); }
    property var sound: null
    property var mic: null
    property bool soundOn: false
    property bool micOn: false
    function hearIt(m) {
        const now = m ? mic : sound;
        if (now) { sp.stop(now); if (m) { mic = null; micOn = false; } else { sound = null; soundOn = false; } return; }
        const p = sp.run([m ? "phone-mic" : "phone-sound", serial], null, r => { if (m) { pg.mic = null; pg.micOn = false; } else { pg.sound = null; pg.soundOn = false; } if (!r.ok) pg.said = r.error; }, v => { if (v.on) { if (m) pg.micOn = true; else pg.soundOn = true; } });
        if (m) { mic = p; said = "Apps can pick the microphone “Phone” while this panel is open"; } else sound = p;
    }
    Component.onDestruction: if (sp) for (const p of [stream, sound, mic]) sp.stop(p)
    readonly property string liveWhy: !near ? "the phone isn't connected" : !tools || !tools.here || serial === "" ? "set up the live screen first" : ""

    // ============================================================ the phone itself
    Item {
        id: head
        width: parent.width; height: 86
        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
        RiseIcon { x: 13; y: 13; size: 60; tile: "on"; petals: 8; name: "phone" }
        Column { x: 89; width: parent.width - 89 - (big.visible ? big.implicitWidth : 0) - 36; anchors.verticalCenter: parent.verticalCenter
            RiseText { width: parent.width; font.pixelSize: 20; font.weight: Font.Bold; text: pg.phone ? pg.phone.name : "Your phone" }
            RiseText { width: parent.width; quiet: true; text: !pg.link ? "Looking for it" : pg.link.installed === false ? "Phone link isn't on this PC" : !pg.link.running ? "Phone link is off" : !pg.phone ? "No phone is linked yet" : !pg.near ? "Not connected" : /^10\.77\./.test(pg.phone.ip || "") ? "Over Hearth Link" : "Over Wi-Fi" } }
        RiseText { id: big; anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter } visible: pg.near && pg.pct >= 0; text: pg.pct + "%"; face: "digits"; font.pixelSize: 40 }
    }
    Row {
        y: 100; spacing: 9
        Repeater {
            id: four
            model: [["notes", "bell", "Its notifications"], ["send", "file", "Send it a file"], ["files", "download", "Files from it"], ["photo", "scan", "A picture from its camera"]]
            delegate: SideButton {
                required property var modelData
                required property int index
                width: (pg.width - 27) / 4; size: 66; radius: index % 3 === 0 ? Rise.pill(66) : Rise.r(22); kind: pg.sheet === modelData[0] ? "on" : "q"; icon: modelData[1]; tip: modelData[2]
                why: pg.sheet === modelData[0] ? "" : !pg.near ? "the phone isn't connected" : modelData[0] === "notes" && !pg.can.notes ? "an iPhone doesn't share its notifications" : modelData[0] === "photo" && !pg.can.photo ? "this phone doesn't take pictures for a PC" : modelData[0] === "send" && !pg.can.files ? "this phone doesn't take files" : ""
                onClicked: { pg.said = ""; switch (modelData[0]) { case "send": pg.sendFiles(); break; case "photo": pg.act("photo", {}, "Take the picture on your phone. It comes here by itself."); break; default: pg.sheet = pg.sheet === modelData[0] ? "" : modelData[0]; } }
            }
        }
    }
    readonly property Item bell: four.count ? four.itemAt(0) : head
    readonly property real y0: 180
    readonly property real below: height - y0

    // ============================================================ nothing to show yet: what to do about it
    Item {
        visible: pg.sheet === "" && !!pg.link && !pg.phone
        y: pg.y0; width: parent.width; height: pg.below
        RiseFill { anchors.fill: parent; radius: Rise.r(34); kind: "k" }
        Column {
            anchors.centerIn: parent; width: parent.width - 80; spacing: 18
            RiseText { width: parent.width; face: "wide"; font.pixelSize: 22; wrapMode: Text.Wrap; elide: Text.ElideNone; text: pg.link && pg.link.installed === false ? "Phone link isn't on this PC" : pg.link && !pg.link.running ? "Phone link is off" : "Link your phone" }
            RiseText { width: parent.width; quiet: true; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.2; text: pg.link && pg.link.installed === false ? "Get Hearth Connect in the Hearth Store." : pg.link && !pg.link.running ? "Turn it on and your phone shows here when it's on the same Wi-Fi." : "Get the free app KDE Connect on your phone (Android or iPhone), open it on the same Wi-Fi, and pick this PC." }
            SideButton { kind: "on"; text: pg.link && pg.link.installed === false ? "Open the Hearth Store" : pg.link && !pg.link.running ? "Turn on Phone link" : "Link a phone"
                onClicked: { if (pg.link.installed === false) { pg.sp.close(); Quickshell.execDetached(["sh", pg.sp.dir + "/../open.sh", "store"]); } else if (!pg.link.running) { pg.link = null; pg.sp.helper(["hearth-phone", "on"], () => pg.look()); } else { pg.sp.close(); SettingsNav.openPage("phone:pair"); } } }
        }
    }

    // ============================================================ the live screen
    Item {
        id: glass
        visible: pg.sheet === "" && !!pg.phone && !pg.can.apple
        y: pg.y0; width: 268; height: pg.below
        Rectangle { anchors.fill: parent; radius: Rise.r(40); color: "#0c0507" }
        Rectangle { visible: keys.activeFocus; anchors.fill: parent; radius: Rise.r(40); color: "transparent"; border.width: 3; border.color: Rise.p }
        Item {
            id: keys
            // the phone's own shape inside the frame, whatever way it's turned
            readonly property real fit: pg.fw > 0 && pg.fh > 0 ? Math.min(252 / pg.fw, (glass.height - 16) / pg.fh) : 1
            width: pg.fw * fit; height: pg.fh * fit; anchors.centerIn: parent
            visible: pg.frame !== ""
            activeFocusOnTab: true
            Accessible.role: Accessible.Graphic; Accessible.name: "The phone's screen. What you type goes to it; Escape comes back here"
            Image { anchors.fill: parent; source: pg.frame; cache: false; asynchronous: false; smooth: true; mipmap: true }
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Escape || e.modifiers & (Qt.ControlModifier | Qt.MetaModifier)) return;
                if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) return;
                const k = { [Qt.Key_Return]: "enter", [Qt.Key_Enter]: "enter", [Qt.Key_Backspace]: "backspace", [Qt.Key_Delete]: "delete", [Qt.Key_Left]: "left", [Qt.Key_Right]: "right", [Qt.Key_Up]: "up", [Qt.Key_Down]: "down", [Qt.Key_Home]: "home" }[e.key];
                if (k) pg.tell({ key: k }); else if (e.text !== "" && e.text.charCodeAt(0) >= 32) pg.tell({ text: e.text }); else return;
                e.accepted = true;
            }
            MouseArea {
                anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                property bool down: false
                property double last: 0
                function at(t, m) { pg.tell({ t: t, x: Math.max(0, Math.min(1, m.x / width)), y: Math.max(0, Math.min(1, m.y / height)) }); }
                onPressed: m => { keys.forceActiveFocus(); if (m.button === Qt.LeftButton) { down = true; at("down", m); } else pg.tell({ key: m.button === Qt.RightButton ? "back" : "home" }); }
                onPositionChanged: m => { if (!down || Date.now() - last < 16) return; last = Date.now(); at("move", m); }
                onReleased: m => { if (down) { down = false; at("up", m); } }
                onCanceled: { if (down) { down = false; pg.tell({ t: "up", x: 0.5, y: 0.5 }); } }
                onWheel: w => pg.tell({ wheel: w.angleDelta.y / 120, x: w.x / width, y: w.y / height })
            }
        }
        Column {
            visible: pg.frame === ""
            anchors.centerIn: parent; width: parent.width - 44; spacing: 16
            RiseText { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; elide: Text.ElideNone; color: "#ffffff"; opacity: 0.85
                text: pg.stream ? "Starting its screen. Unlock the phone if it's locked." : !pg.near ? "The phone's screen shows here when it's connected." : pg.sp && pg.sp.bigger ? "Its screen is open in a window." : pg.tools && pg.tools.here && !pg.tools.picture ? "Showing it here needs ffmpeg, and this PC doesn't have it. Bigger works without." : pg.liveNote !== "" && pg.tools ? pg.liveNote : pg.tools && S.waiting(pg.tools.phones) ? "On the phone, press Allow to let this PC in." : pg.serial !== "" ? "" : "See your phone's screen here, and click and type on it." }
            SideButton { anchors.horizontalCenter: parent.horizontalCenter; visible: pg.near && !pg.stream && !(pg.sp && pg.sp.bigger); kind: "on"; text: pg.serial !== "" ? "Show its screen" : pg.tools && S.waiting(pg.tools.phones) ? "I pressed it" : "Set it up"; why: pg.serial !== "" && pg.tools && !pg.tools.picture ? "ffmpeg isn't here" : ""
                onClicked: { if (pg.serial !== "") pg.live(pg.serial); else if (pg.tools && S.waiting(pg.tools.phones)) pg.lookTools(true); else { pg.sheet = "setup"; pg.lookTools(false); } } }
        }
    }
    Column {
        id: side
        visible: glass.visible
        x: 282; y: pg.y0 + 1; width: 252; spacing: 10
        RiseText { text: "Live screen"; face: "wide"; font.pixelSize: 20 }
        RiseText { text: "Click and type right on it"; quiet: true; bottomPadding: 0 }
        component Wide: SideButton {
            id: wd
            property bool lit: false
            property string words: ""
            width: 252; size: 46; radius: Rise.pill(46); kind: lit ? "on" : "q"; tip: words
            opacity: why === "" ? 1 : 0.5
            property string pic: ""
            RiseIcon { x: 22; anchors.verticalCenter: parent.verticalCenter; size: 21; name: wd.pic; ink: wd.lit ? Rise.op : Rise.tx }
            RiseText { x: 53; width: parent.width - 66; anchors.verticalCenter: parent.verticalCenter; font.weight: Font.Bold; text: wd.words; color: wd.lit ? Rise.op : Rise.tx }
        }
        Wide { id: bigB; lit: true; pic: "square"; words: "Bigger"; why: pg.liveWhy !== "" ? pg.liveWhy : pg.sp && pg.sp.bigger ? "it's open already" : ""; onClicked: pg.bigger() }
        Wide { lit: pg.soundOn; pic: "vol"; words: pg.sound ? (pg.soundOn ? "Its sound is here" : "Getting its sound") : "Its sound"; why: pg.liveWhy; onClicked: pg.hearIt(false) }
        Wide { lit: pg.micOn; pic: "mic"; words: pg.mic ? (pg.micOn ? "Its mic is on" : "Getting its mic") : "Use its mic"; why: pg.liveWhy; onClicked: pg.hearIt(true) }
        RiseText { visible: pg.said !== "" && pg.sheet === ""; width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; font.pixelSize: 15; color: Rise.android ? Rise.p : Rise.f1; text: pg.said }
    }
    // ---- an iPhone: why the rest isn't there
    Item {
        visible: pg.sheet === "" && !!pg.phone && pg.can.apple
        y: pg.y0; width: parent.width; height: why.height + 48
        RiseFill { anchors.fill: parent; radius: Rise.r(30); kind: "k" }
        Column { id: why; x: 24; y: 24; width: parent.width - 48; spacing: 10
            RiseText { text: "What an iPhone can do here"; face: "wide"; font.pixelSize: 20 }
            RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.2; text: pg.can.why }
            RiseText { visible: pg.said !== ""; width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; color: Rise.android ? Rise.p : Rise.f1; text: pg.said } }
    }
    // ---- the newest message, and answering it
    Item {
        id: msg
        visible: glass.visible && !!pg.note
        x: 282; width: 252; height: mt.height + 32; anchors { bottom: reply.top; bottomMargin: 10 }
        RiseFill { anchors.fill: parent; radius: Rise.r(28); kind: "k" }
        Column { id: mt; x: 20; y: 16; width: parent.width - 40; spacing: 2
            Item { width: parent.width; height: who.height
                RiseText { id: who; width: parent.width - when.width - 10; font.weight: Font.Bold; text: pg.note ? pg.note.title || pg.note.appName : "" }
                RiseText { id: when; anchors.right: parent.right; font.pixelSize: 15; quiet: true; text: pg.note ? Qt.formatTime(new Date(pg.note.time), Settings.clock24 ? "HH:mm" : "h:mm AP").replace(/ [AP]M$/i, "") : "" } }
            RiseText { width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 4; text: pg.note ? pg.note.text : "" } }
    }
    SideButton {
        id: reply
        visible: glass.visible && !!pg.note && !pg.answering
        x: 282; anchors.bottom: parent.bottom; width: 252; size: 46; kind: "q"; text: "Reply"; why: !pg.near ? "the phone isn't connected" : pg.note && pg.note.replyId ? "" : "this one can't be answered from here"
        onClicked: { pg.answering = true; words.forceActiveFocus(); }
    }
    Item {
        visible: glass.visible && pg.answering && !!pg.note
        x: 282; anchors.bottom: parent.bottom; width: 252; height: 46
        RiseFill { anchors.fill: parent; radius: Rise.pill(46); kind: "k" }
        TextInput { id: words; anchors { left: parent.left; leftMargin: 18; right: go.left; rightMargin: 6; verticalCenter: parent.verticalCenter } clip: true; color: Rise.tx; font.family: Rise.sans; font.pixelSize: 16; activeFocusOnTab: true; Accessible.name: "Your answer"
            onAccepted: { pg.answer(text); text = ""; }
            RiseText { visible: words.text === ""; quiet: true; font.pixelSize: 16; text: "Your answer" } }
        SideButton { id: go; anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter } size: 38; kind: "on"; icon: "send"; tip: "Send it"; why: words.text.trim() === "" ? "nothing is written yet" : ""; onClicked: { pg.answer(words.text); words.text = ""; } }
    }

    // ============================================================ what the four buttons open
    component Sheet: Item {
        id: sh
        property string which: ""
        property string title: ""
        default property alias kids: inner.data
        visible: pg.sheet === which
        y: pg.y0; width: pg.width; height: pg.below
        RiseFill { anchors.fill: parent; radius: Rise.r(34); kind: "k" }
        RiseText { x: 24; y: 22; width: parent.width - 100; text: sh.title; face: "wide"; font.pixelSize: 22 }
        SideButton { anchors { right: parent.right; rightMargin: 16 } y: 14; size: 44; icon: "back"; tip: "Back"; onClicked: pg.back() }
        Item { id: inner; x: 20; y: 72; width: parent.width - 40; height: parent.height - 92 }
    }
    Sheet {
        which: "notes"; title: "On your phone"
        ListView {
            id: nl
            anchors.fill: parent; clip: true; spacing: 8; boundsBehavior: Flickable.StopAtBounds
            model: pg.sheet === "notes" && pg.phone ? pg.phone.notifications || [] : []
            delegate: Item {
                id: nd
                required property var modelData
                width: nl.width; height: nc.height + 28
                Rectangle { anchors.fill: parent; radius: Rise.r(22); color: Rise.a(Rise.tx, 0.07) }
                Column { id: nc; x: 16; y: 14; width: parent.width - 32 - (cl.visible ? 46 : 0); spacing: 2
                    RiseText { width: parent.width; font.pixelSize: 15; quiet: true; text: nd.modelData.appName }
                    RiseText { width: parent.width; font.weight: Font.Bold; text: nd.modelData.title }
                    RiseText { visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 6; text: nd.modelData.text } }
                SideButton { id: cl; visible: nd.modelData.dismissable; anchors { right: parent.right; rightMargin: 10 } y: 10; size: 40; kind: "k"; icon: "check"; tip: "Clear it on the phone too"; onClicked: pg.act("dismiss", { notification: nd.modelData.id }, "") }
            }
        }
        RiseText { visible: nl.count === 0; anchors.centerIn: parent; quiet: true; text: "Nothing is waiting on it" }
    }
    Sheet {
        which: "files"; title: "From your phone"
        Column {
            width: parent.width; spacing: 8
            Repeater {
                model: pg.sheet === "files" ? pg.files.filter(f => f.done === null) : []
                delegate: Item {
                    id: fd
                    required property var modelData
                    width: parent.width; height: 74
                    Rectangle { anchors.fill: parent; radius: Rise.r(22); color: Rise.a(Rise.tx, 0.07) }
                    Column { x: 16; width: parent.width - 32 - (yesno.visible ? yesno.width + 10 : 0); anchors.verticalCenter: parent.verticalCenter
                        RiseText { width: parent.width; font.weight: Font.Bold; text: fd.modelData.name }
                        RiseText { width: parent.width; quiet: true; font.pixelSize: 15; text: S.size(fd.modelData.size) + (fd.modelData.size > 0 ? ", " + Math.round(fd.modelData.received / fd.modelData.size * 100) + "% here" : "") } }
                    Row { id: yesno; visible: fd.modelData.decided === null; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } spacing: 8
                        SideButton { size: 42; kind: "on"; text: "Keep it"; pixels: 16; onClicked: pg.call("file", { token: fd.modelData.token, accept: true }) }
                        SideButton { size: 42; kind: "k"; text: "No"; pixels: 16; onClicked: pg.call("file", { token: fd.modelData.token, accept: false }) } }
                }
            }
            Repeater {
                model: pg.sheet === "files" ? pg.got.slice(0, 6) : []
                delegate: Item {
                    id: gd
                    required property var modelData
                    readonly property string path: modelData.data.path || modelData.data.saved || ""
                    width: parent.width; height: 64
                    Rectangle { anchors.fill: parent; radius: Rise.r(22); color: Rise.a(Rise.tx, 0.07) }
                    RiseText { x: 16; width: parent.width - 150; anchors.verticalCenter: parent.verticalCenter; font.weight: Font.DemiBold; text: gd.modelData.data.name || gd.path.split("/").pop() }
                    SideButton { visible: gd.path !== ""; anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } size: 42; kind: "q"; pixels: 16; text: "Show me"; onClicked: { pg.sp.close(); Quickshell.execDetached(["sh", pg.sp.dir + "/../open.sh", "files-at", gd.path]); } }
                }
            }
            RiseText { visible: pg.sheet === "files" && !pg.got.length && !pg.files.some(f => f.done === null); width: parent.width; quiet: true; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.2; text: "Nothing has come lately. On the phone, share a picture or a file and pick KDE Connect, then this PC." }
            SideButton { visible: !!pg.st && !!pg.st.folder; kind: "k"; icon: "folder"; text: "Everything it sent"; onClicked: { pg.sp.close(); Quickshell.execDetached(["sh", "-c", "mkdir -p \"$1\" && exec xdg-open \"$1\"", "sh", pg.st.folder]); } }
        }
    }
    Sheet {
        id: setup
        which: "setup"; title: "Its live screen"
        property string step: ""
        property bool getting: false
        property bool pairing: false
        property bool needPort: false
        readonly property bool here: !!pg.tools && pg.tools.here
        function get() { getting = true; pg.said = ""; pg.sp.run(["phone-get"], null, r => { setup.getting = false; if (r.ok) { pg.lookTools(true); addr.take(); } else pg.said = r.error; }, v => { if (v.step) setup.step = v.step; }, true); }
        function pair() {
            pairing = true; pg.said = "";
            pg.sp.run([needPort ? "phone-connect" : "phone-pair"], { address: addr.text, code: code.text }, r => {
                setup.pairing = false; if (!r.ok) { pg.said = r.error; return; }
                if (r.connected) { setup.needPort = false; pg.sheet = ""; pg.lookTools(true); }
                else { setup.needPort = true; addr.text = ""; pg.said = "Paired. Now write the address at the top of the Wireless debugging page (its last numbers are different)."; addr.take(); }
            });
        }
        // a cable plugged in, or Allow pressed on the phone, is noticed by itself while this is open
        Timer { interval: 3000; repeat: true; running: setup.visible && setup.here && !setup.pairing; onTriggered: pg.lookTools(true) }
        Column {
            visible: !setup.here
            width: parent.width; spacing: 18
            RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; lineHeight: 1.25; text: "This uses scrcpy, a free program that shows an Android phone's screen on a PC, over your own Wi-Fi or a cable. It isn't on this PC yet. It goes in your own folder, checked first; nothing goes on the phone to keep." }
            SideButton { kind: "on"; size: 52; text: setup.getting ? setup.step || "Getting it" : "Get it (13 MB)"; why: setup.getting ? "on its way" : ""; onClicked: setup.get() }
        }
        Column {
            visible: setup.here
            width: parent.width; spacing: 14
            Repeater {
                model: S.STEPS
                delegate: Row { required property var modelData; required property int index; width: parent.width; spacing: 14
                    Item { width: 36; height: 36; RiseIcon { size: 36; tile: "on"; petals: 7 } RiseText { anchors.centerIn: parent; text: index + 1; color: Rise.op; font.weight: Font.Bold } }
                    Column { width: parent.width - 50; spacing: 1
                        RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; font.weight: Font.DemiBold; text: modelData[0] }
                        RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; quiet: true; font.pixelSize: 15; text: modelData[1] } } }
            }
            component Field: Item {
                id: fl
                property alias text: ti.text
                property string hint: ""
                function take() { ti.forceActiveFocus(); }
                height: 50
                RiseFill { anchors.fill: parent; radius: Rise.r(22); kind: "k" }
                Rectangle { visible: ti.activeFocus; anchors.fill: parent; radius: Rise.r(22); color: "transparent"; border.width: 2; border.color: Rise.p }
                TextInput { id: ti; anchors { fill: parent; leftMargin: 18; rightMargin: 14 } verticalAlignment: Text.AlignVCenter; clip: true; color: Rise.tx; font.family: Rise.sans; font.pixelSize: 17; activeFocusOnTab: true; Accessible.name: fl.hint; onAccepted: if (pairB.why === "") setup.pair()
                    RiseText { visible: ti.text === ""; anchors.verticalCenter: parent.verticalCenter; quiet: true; text: fl.hint } }
            }
            Row { spacing: 8
                Field { id: addr; width: setup.needPort ? 390 : 250; hint: "192.168.1.20:37123" }
                Field { id: code; visible: !setup.needPort; width: 132; hint: "6 numbers" }
                SideButton { id: pairB; size: 50; kind: "on"; text: setup.pairing ? "Asking" : setup.needPort ? "Connect" : "Pair"; why: setup.pairing ? "asking the phone" : addr.text.trim() === "" || !setup.needPort && code.text.trim() === "" ? "write what the phone shows" : ""; onClicked: setup.pair() } }
            RiseText { width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; quiet: true; font.pixelSize: 15; lineHeight: 1.2; text: pg.tools && S.waiting(pg.tools.phones) ? "The phone asks whether to let this PC in: press Allow on it." : "Or with a cable: turn on USB debugging on the same page, plug the phone in, and press Allow on it. It shows here by itself." }
        }
        RiseText { visible: pg.said !== ""; anchors.bottom: parent.bottom; width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; color: Rise.android ? Rise.p : Rise.f1; text: pg.said }
    }
}
