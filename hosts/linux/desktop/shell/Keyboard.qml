// Desktop Mode's on-screen keyboard: Hearth's shared keyboard (osk/hearth-osk.js, a copy of ui/osk; docs/OSK.md),
// typing into whichever app has the keyboard focus. Y on the controller (or the keyboard button on the taskbar, or a
// swipe in from the left edge) opens it. It takes its own space at the bottom (or top) of the screen, so windows shrink
// and the field you're typing in stays visible.
//   Controller (hearth-pad hands it the buttons and the left stick): D-pad / left stick pick keys, A types (hold for
//   accents), X ⌫, Y space, LT shift (twice: caps), LB / RB move the caret, L3 emoji, View accents, ☰ Enter, B hides
//   it; the right stick still moves the pointer and RT clicks (into another field). Fast typing (Settings › Keyboard):
//   the Ember Wheel on the left stick, or split sticks.
//   Touch and the mouse: tap the keys; a long touch on a letter shows its accents.
// Typing goes through wtype (Wayland's virtual keyboard: any character, whatever the system layout is); on KWin, which
// has no virtual keyboard for wtype, through hearth-type (Hearth's input method for text fields, any character, and a
// uinput keyboard in the active layout for keys and the rest; docs/KWIN-INPUT.md); without either through hearth-pad's
// uinput keyboard (US layout, plain characters). Settings and learned words: ~/.config/nimbus/osk.json
// and ~/.local/share/nimbus/osk-words.json, shared with Game Mode's keyboard.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "osk/hearth-osk.js" as Osk

PanelWindow {
    id: root
    property bool open: false
    property var pad: null               // Pad.qml (set by it): sends to hearth-pad
    property var engine: null
    property var vm: null
    property bool hasWtype: false        // something types for it: wtype, or hearth-type on KWin
    readonly property bool onKwin: Quickshell.env("HEARTH_WM") === "kwin"
    readonly property string hearthType: decodeURIComponent(Qt.resolvedUrl("hearth-type").toString().replace(/^file:\/\//, ""))
    // The typing program and its first arguments: wtype on labwc, hearth-type (wtype's arguments) on KWin.
    readonly property var typeCmd: onKwin ? ["python3", hearthType] : ["wtype"]
    property bool useWtype: true         // Hearth Plasma (osk-plasma.qml): KWin has no wtype, hearth-pad types
    property bool settingsLoaded: false
    property string typedLog: ""         // the last things typed (for the Desktop Mode test; never in password mode)
    // "text", or "password" (1.14, Hearth's password prompt, PolkitPrompt.qml): the engine's password mode learns no words
    // and suggests none, and nothing typed is kept here or shown over the "keyboard" IPC.
    property string mode: "text"
    readonly property bool secret: mode === "password"
    signal closeRequested()

    readonly property string home: Quickshell.env("HOME") || "/"
    readonly property string cfgDir: (Quickshell.env("XDG_CONFIG_HOME") || (home + "/.config"))
    readonly property string dataDir: (Quickshell.env("XDG_DATA_HOME") || (home + "/.local/share"))
    readonly property var cfg: vm && vm.settings ? vm.settings : ({})

    // ---- under the text (approved Dec 1, 2026: docs/mockups/keyboard-under-the-text). On labwc, Hearth's input method
    // (bin/hearth-labwc-im, built with Mantel) says where the text cursor is; the keyboard opens right under it, with a
    // point at the cursor, or above it when there's no room below. No input method, no text field, KWin, or Settings ›
    // Keyboard › Where it opens: Docked: it docks at the bottom (or top) as before and windows make room.
    property var at: null                // the text cursor on screen {x, y, w, h} (logical), or null: docked
    readonly property bool floating: at !== null
    // Room under and over the text; it never covers the line being typed on: on a short screen (a handheld at 150%)
    // it takes the side with more room and gets only as tall as that room (never under 220)
    readonly property real roomBelow: floating ? screen.height - (at.y + at.h + 10) - 8 : 0
    readonly property real roomAbove: floating ? at.y - 10 - 8 : 0
    readonly property bool above: floating && roomBelow < wantH && roomAbove > roomBelow
    // With a controller it's bigger (Settings › Keyboard › Bigger with a controller): the mockup's board 3
    readonly property bool bigPad: floating && cfg.padBig !== false && !!(vm && vm.hints)
    readonly property real floatW: Math.min(screen.width - 32, Math.max(760, Math.round(screen.width * (bigPad ? 0.66 : 0.52))))
    readonly property real leftAt: floating ? Math.max(0, Math.min(screen.width - floatW, Math.max(16, Math.min(screen.width - floatW - 16, at.x - floatW * 0.35)) + moveX)) : 0
    property bool dockedNow: false       // Dock pressed: docked until it's closed
    readonly property real notchX: floating ? Math.max(28, Math.min(floatW - 28, at.x - leftAt)) : 0
    readonly property bool notchShown: floating && Math.abs(moveX) < 1 && Math.abs(moveY) < 1
    readonly property string imBin: String(Quickshell.shellDir).replace(/\/$/, "") + "/../bin/hearth-labwc-im"
    Process {
        id: imHelper
        command: ["sh", "-c", "[ -x \"$0\" ] && exec \"$0\"; exit 2", root.imBin]
        running: !root.onKwin
        stderr: SplitParser { onRead: line => console.info(line) }
        // 2: not here (an older Hearth OS or a failed build), 3: another input method has the seat: don't retry
        // 3 once: maybe one an earlier Mantel left running, which hearth-buttons ends as Mantel starts; one more try
        // (2 is a known state, not a problem: the keyboard docks at the bottom as it always did; logged as info so the
        // shell's log only warns about real ones)
        onExited: code => { if (code === 2) console.info("hearth-labwc-im isn't here (" + root.imBin + ") or labwc has no input method: the keyboard docks at the bottom"); else console.warn("hearth-labwc-im ended (" + code + ")"); if (code !== 2 && (code !== 3 || !root.imSeatRetried)) { if (code === 3) root.imSeatRetried = true; imRestart.start(); } }
        onStarted: console.info("hearth-labwc-im: started " + root.imBin)
    }
    property bool imSeatRetried: false
    Timer { id: imRestart; interval: 3000; onTriggered: imHelper.running = !root.onKwin }
    // Open by itself on a text box (Settings › Keyboard), right after using the controller; closes again when the
    // text box lets go of the keyboard, if it opened by itself
    property bool openedByItself: false
    Process {
        id: imWatch
        running: imHelper.running && root.cfg.autoOpen !== false
        command: ["python3", "-u", "-c", "import os,socket,time\nwhile True:\n try:\n  s=socket.socket(socket.AF_UNIX);s.connect(os.environ['XDG_RUNTIME_DIR']+'/hearth/im.sock');s.sendall(b'W\\n')\n  for l in s.makefile():\n   print(l.strip(),flush=True)\n except Exception:\n  pass\n time.sleep(2)"]
        stdout: SplitParser {
            onRead: line => {
                const on = /^active 1/.test(line);
                if (on && !root.open && root.cfg.autoOpen !== false && root.pad && Date.now() - root.pad.usedAt < 15000) { root.openedByItself = true; root.openKb(/purpose 8\b/.test(line) ? "password" : "text"); }
                else if (!on && root.open && root.openedByItself) { root.openedByItself = false; root.closeRequested(); }
            }
        }
    }
    Process {
        id: imLocate
        command: ["python3", "-c", "import os,socket\ns=socket.socket(socket.AF_UNIX);s.settimeout(3)\ntry:\n s.connect(os.environ['XDG_RUNTIME_DIR']+'/hearth/im.sock');s.sendall(b'P\\n');print(s.makefile().readline().strip())\nexcept Exception:\n print('at none')"]
        stdout: StdioCollector { onStreamFinished: root.placeFrom(text.trim()) }
    }
    // "at MX MY RX RY RW RH SW SH": the popup's place in the screen picture's pixels, the cursor from it (logical)
    function placeFrom(line) {
        const v = String(line).split(/\s+/);
        cantSay = (v[0] !== "at" || v.length < 9) && root.cfg.opens !== "dock" && appKey() !== "";
        if (v[0] !== "at" || v.length < 9 || root.cfg.opens === "dock") { at = null; if (waitPlace.running) { waitPlace.stop(); open = true; } return; }
        const n = v.slice(1, 9).map(Number), scale = n[6] / Math.max(1, screen.width);
        if (!(scale > 0.4 && scale < 4)) { at = null; return; }
        at = { x: n[0] / scale + n[2], y: n[1] / scale + n[3], w: n[4], h: Math.max(16, n[5]) };
        if (waitPlace.running) { waitPlace.stop(); open = true; }
    }
    Timer { id: waitPlace; interval: 500; onTriggered: if (!root.open) root.open = true }
    function locate() { if (!dockedNow && !onKwin && imHelper.running && !imLocate.running && root.cfg.opens !== "dock") imLocate.running = true; }
    // It follows the text box: placed again a moment after typing stops
    Timer { id: relocate; interval: 700; onTriggered: if (root.open && root.floating) root.locate() }

    visible: ScreenBack.here && open
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-keyboard"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None       // typing goes to the window you're in
    anchors { bottom: !floating && cfg.position !== "top"; top: floating || cfg.position === "top"; left: true; right: !floating }
    implicitWidth: floating ? floatW : 0
    margins.left: floating ? leftAt : 0
    margins.top: floating ? Math.max(0, Math.min(screen.height - implicitHeight, (above ? Math.max(8, at.y - implicitHeight - 10) : at.y + at.h + 10) + moveY)) : 0
    readonly property real wantH: Math.round(Math.min(screen.height * (bigPad ? 0.56 : 0.46), (cfg.size === "s" ? 300 : cfg.size === "l" ? 400 : 350) * (bigPad ? 1.12 : 1)))
    implicitHeight: floating ? Math.round(Math.max(220, Math.min(wantH, above ? roomAbove : roomBelow)))
                             : Math.round(Math.min(screen.height * (cfg.size === "l" ? 0.5 : 0.44), Math.max(cfg.size === "s" ? 250 : 290, screen.width * (cfg.size === "s" ? 0.2 : cfg.size === "l" ? 0.29 : 0.24))))
    // under the text it's the mockup's look, in the person's theme (Settings › Personalise): glass, the theme's keys
    // and accent, a point at the text
    readonly property var themeLook: ({ mantel: { bg: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94), bg2: Theme.panel2, key: Theme.panel2,
        mod: Qt.darker(Theme.panel2, 1.35), text: Theme.text, muted: Theme.muted, sel: Theme.accent, selText: Theme.accentInk, accent: Theme.accent,
        ink: Theme.accentInk, kr: 11, br: 20, bbc: Theme.line } })
    onFloatingChanged: if (engine) engine.setCompact(floating)
    exclusiveZone: floating ? 0 : implicitHeight
    // under the text, its place counts from the screen's corner, not from below the bar (the bar's own space)
    exclusionMode: floating ? ExclusionMode.Ignore : ExclusionMode.Normal
    color: "transparent"

    // the point at the text cursor (above the keyboard, or below it when it opened above)
    Canvas {
        id: notch
        visible: root.notchShown && root.open
        x: root.notchX - 14; y: root.above ? parent.height - 14 : 0
        width: 28; height: 14; z: 2
        property color c: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.94)
        property bool up: !root.above
        onUpChanged: requestPaint(); onCChanged: requestPaint()
        onPaint: { const g = getContext("2d"); g.reset(); g.beginPath(); if (up) { g.moveTo(0, 14); g.lineTo(14, 0); g.lineTo(28, 14); } else { g.moveTo(0, 0); g.lineTo(14, 14); g.lineTo(28, 0); } g.closePath(); g.fillStyle = c; g.fill(); }
    }
    // Move (drag it somewhere else), Dock (back to the bottom this time), ✕ (close): the mockup's three, top right
    property real moveX: 0
    property real moveY: 0
    property bool moving: false          // ⤢ Move tapped, or R3: the right stick moves it (A or B stops)
    // Where you like it in each app (⤢ Move), kept in ~/.local/share/nimbus/osk-places.json (the safe writer)
    property var places: ({})
    readonly property string placesFile: dataDir + "/nimbus/osk-places.json"
    FileView { path: root.placesFile; watchChanges: true; onFileChanged: reload(); onLoaded: { try { root.places = JSON.parse(text()) || {}; } catch (e) { root.places = {}; } } onLoadFailed: root.places = ({}) }
    SettingsWriter { id: placesWriter; path: root.placesFile }
    function appKey() { return pad && pad.frontApp ? String(pad.frontApp) : ""; }
    function keepPlace() {
        const k = appKey();
        if (!k || !floating) return;
        const was = places[k] || { x: 0, y: 0 };
        if (Math.abs(was.x - moveX) < 1 && Math.abs(was.y - moveY) < 1) return;
        const c = {}; c[k] = { x: Math.round(moveX), y: Math.round(moveY) };
        placesWriter.merge(c);
    }
    Row {
        visible: root.floating && root.open
        z: 3
        anchors { right: parent.right; rightMargin: 64; top: parent.top; topMargin: root.above ? 10 : 23 }
        spacing: 6
        Repeater {
            model: [["⤢", "Move", "move"], ["▁", "Dock", "dock"], ["✕", "", "close"]]
            delegate: Rectangle {
                required property var modelData
                width: tl.implicitWidth + 20; height: 26; radius: 9
                color: ta.containsMouse ? Theme.panel3 : "transparent"
                border.color: Theme.line
                Text { id: tl; anchors.centerIn: parent; text: modelData[0] + (modelData[1] ? "  " + modelData[1] : ""); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                MouseArea {
                    id: ta
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: modelData[2] === "move" ? Qt.SizeAllCursor : Qt.PointingHandCursor
                    property point from
                    onPressed: m => from = Qt.point(m.x, m.y)
                    onPositionChanged: m => { if (modelData[2] === "move" && pressed) { root.moveX += m.x - from.x; root.moveY += m.y - from.y; } }
                    onReleased: if (modelData[2] === "move") root.keepPlace()
                    onClicked: { if (modelData[2] === "dock") { root.dockedNow = true; root.at = null; } else if (modelData[2] === "close") root.closeRequested(); }
                }
            }
        }
    }
    property bool cantSay: false         // docked because the app in front doesn't say where its text cursor is
    Rectangle {
        visible: root.open && !root.floating && root.cantSay
        z: 3
        anchors { right: parent.right; rightMargin: 64; top: parent.top; topMargin: 12 }
        width: noteRow.implicitWidth + 20; height: 26; radius: 9
        color: Theme.panel2; border.color: Theme.line
        Row {
            id: noteRow
            anchors.centerIn: parent; spacing: 10
            Text { text: "Docked: this app doesn’t say where its cursor is"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            Text { text: "✕"; color: Theme.muted; font.pixelSize: 12; MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: root.cantSay = false } }
        }
    }
    OskBoard {
        id: board
        // (1.16, the rest fixes: hidden with its window, so its glow animation doesn't keep running while it's closed;
        // it woke the shell 60 times a second all day)
        visible: root.open
        anchors { fill: parent; leftMargin: root.floating ? 0 : 8; rightMargin: root.floating ? 0 : 8; topMargin: root.floating ? (root.above ? 0 : 13) : (cfg.position === "top" ? 0 : 6); bottomMargin: root.floating ? (root.above ? 13 : 0) : (cfg.position === "top" ? 6 : 0) }
        vm: root.vm
        chips: root.floating
        reserveRight: root.floating ? 230 : 0
        looks: OskThemes.themes
        look: OskThemes.resolve(root.cfg.theme)
        lookOverride: root.floating && root.cfg.lookFrom !== "own" ? root.themeLook.mantel : null
        onTapped: (r, c) => { if (root.engine) { root.engine.setHints(false); root.engine.tap(r, c); } }
        onLongPressed: (r, c) => { if (root.engine) root.engine.longPress(r, c); }
        onAltPicked: i => { if (root.engine) root.engine.pickAlt(i); }
        onAltHovered: i => { if (root.engine && root.engine.hoverAlt) root.engine.hoverAlt(i); }
    }

    // ------------------------------------------------ the engine
    function makeEngine() {
        engine = Osk.HearthOSK.createEngine({
            host: "mantel",
            adapter: {
                insert: (text, mods) => root.typeText(text, mods),
                deleteBack: n => root.typeKey("bksp", n, null),
                key: (name, mods) => root.typeKey(name, 1, mods)
            },
            onChange: () => { root.vm = root.engine.view(); },
            onHide: () => root.closeRequested(),
            onHaptic: (strength, ms) => { if (root.pad) root.pad.send({ cmd: "rumble", strength: strength, ms: ms }); }
        });
        vm = engine.view();
    }
    Component.onCompleted: {
        Osk.HearthOSK.configure({ systemLayouts: systemLayouts(), save: d => { root.pendingLearned = d; saveLater.restart(); } });
        makeEngine();
        whichWtype.running = true;
    }

    // The clipboard panel: recent copies (clipboard history, hearth-clipboard).
    Process {
        id: clipList
        command: ["python3", decodeURIComponent(Qt.resolvedUrl("hearth-clipboard").toString().replace(/^file:\/\//, "")), "list"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const d = JSON.parse(text.trim().split("\n").pop());
                    const items = (Array.isArray(d) ? d : (d.items || [])).filter(x => x && typeof x.text === "string" && x.text).map(x => x.text);
                    Osk.HearthOSK.configure({ clipboard: items.slice(0, 12) });
                } catch (e) {}
            }
        }
    }
    function openKb(m) {
        mode = m === "password" ? "password" : "text";
        if (!clipList.running) clipList.running = true;
        if (!engine) makeEngine();
        engine.reset(mode, "");
        engine.setHints(true);
        at = null; dockedNow = false; moving = false;
        { const pl = places[appKey()]; moveX = pl ? Number(pl.x) || 0 : 0; moveY = pl ? Number(pl.y) || 0 : 0; }
        // on labwc it opens once it knows where the text is (or after half a second, docked), so it never jumps
        if (!onKwin && imHelper.running && cfg.opens !== "dock") { waitPlace.restart(); locate(); } else open = true;
        typedLog = "";
        if (pad) pad.send({ cmd: "osk", open: true, split: cfg.fast === "split" });
    }
    function closeKb() {
        open = false;
        if (pad) pad.send({ cmd: "osk", open: false });
    }
    // From hearth-pad: a button down / up, the sticks.
    function padButton(b, down) {
        if (!open || !engine) return;
        if (floating && b === "r3") { if (down) moving = !moving; if (!moving) keepPlace(); return; }
        if (moving && down && (b === "a" || b === "b")) { moving = false; keepPlace(); return; }
        engine.setHints(true); engine.handle(b, down, Date.now());
    }
    function padAxes(lx, ly, rx, ry) {
        if (!open || !engine) return;
        if (moving) { if (Math.abs(rx) > 0.2) moveX += rx * 14; if (Math.abs(ry) > 0.2) moveY += ry * 14; return; }
        engine.axes(lx, ly, rx, ry, Date.now());
    }
    Timer { interval: 16; repeat: true; running: root.open; onTriggered: if (root.engine) root.engine.tick(Date.now()) }
    // For checks (shell.qml's "keyboard" IPC).
    function holdButton(b, ms) { padButton(b, true); releaseLater.b = b; releaseLater.interval = Math.max(20, ms); releaseLater.restart(); }
    Timer { id: releaseLater; property string b: ""; onTriggered: root.padButton(b, false) }
    function tapKey(name, onlySelect) {
        if (!engine || !vm) return;
        for (let r = 0; r < vm.rows.length; r++) for (let c = 0; c < vm.rows[r].length; c++) {
            const k = vm.rows[r][c];
            if ((k.t === "ch" && k.v === name) || (k.t !== "ch" && k.t === name) || (k.t === "txt" && k.v === name)) {
                if (onlySelect) { engine.state.sel = { r: r, c: c }; engine.setActive(true); } else engine.tap(r, c);
                return;
            }
        }
    }
    // A long touch as a finger makes it (OskKey.qml's path): held on a key until its accents open, slid onto accent
    // `alt` by its place on the screen, then lifted there. Returns what was under the finger (-1: nothing).
    property int touchAt: -1
    function touchHold(name) {
        if (!engine || !vm) return;
        for (let r = 0; r < vm.rows.length; r++) for (let c = 0; c < vm.rows[r].length; c++) {
            const k = vm.rows[r][c];
            if (k.t === "ch" && k.v === name) { touchAt = -1; board.longPressed(r, c); return; }
        }
    }
    function touchSlide(alt) { const p = board.altCenter(alt); touchAt = p ? board.altAt(p.x, p.y) : -1; board.slideTo(touchAt); return touchAt; }
    function touchLift() { board.liftOn(touchAt); const i = touchAt; touchAt = -1; return i; }
    function setSetting(key, value) { Osk.HearthOSK.setSetting(key, value === "true" ? true : value === "false" ? false : key === "layouts" ? value.split(",") : value); }
    function stateJson() {
        return JSON.stringify({ open: open, mode: mode, wtype: hasWtype, typed: secret ? "" : typedLog, panel: vm ? vm.panel : "", sel: vm ? vm.sel : null, layout: vm ? vm.layout : "",
            suggestions: vm && !secret ? vm.suggestions : [], shift: vm ? vm.shift : false, popup: vm ? vm.popup : null, wheel: vm && vm.wheel ? vm.wheel.petal : -1,
            words: Object.keys(wordsLoaded), height: implicitHeight });
    }

    // ------------------------------------------------ typing (one wtype at a time, in order)
    property var queue: []
    readonly property var wkeys: ({ bksp: "BackSpace", enter: "Return", tab: "Tab", esc: "Escape", left: "Left", right: "Right", up: "Up", down: "Down", home: "Home", end: "End" })
    function modArgs(mods, down) {
        const out = [];
        if (mods && mods.ctrl) out.push(down ? "-M" : "-m", "ctrl");
        if (mods && mods.alt) out.push(down ? "-M" : "-m", "alt");
        return out;
    }
    function typeText(text, mods) {
        if (floating) relocate.restart();
        if (!secret) typedLog = (typedLog + text).slice(-200);
        if (!hasWtype) { if (pad) pad.send({ cmd: "emit", text: text, mods: mods ? Object.keys(mods).filter(k => mods[k]) : [] }); return; }
        const args = modArgs(mods, true);
        if (args.length && text.length === 1 && /[a-z0-9]/i.test(text)) push(typeCmd.concat(args, [text.toLowerCase()], modArgs(mods, false)));
        else push(typeCmd.concat(["--", text]));
    }
    function typeKey(name, n, mods) {
        if (name === "bksp" && !secret) typedLog = typedLog.slice(0, Math.max(0, typedLog.length - (n || 1)));
        if (!hasWtype) { if (pad) pad.send({ cmd: "key", key: name, n: n || 1, mods: mods ? Object.keys(mods).filter(k => mods[k]) : [] }); return; }
        if (name === "paste") return push(typeCmd.concat(["-M", "ctrl", "v", "-m", "ctrl"]));
        const k = wkeys[name]; if (!k) return;
        let args = typeCmd.concat(modArgs(mods, true));
        for (let i = 0; i < Math.max(1, Math.min(n || 1, 200)); i++) args.push("-k", k);
        push(args.concat(modArgs(mods, false)));
    }
    // wtype reads its text in the session's character set: UTF-8 even where the session has none (C locale).
    readonly property bool needUtf8: !/utf-?8/i.test(Quickshell.env("LC_ALL") || Quickshell.env("LC_CTYPE") || Quickshell.env("LANG") || "")
    function push(cmd) {
        if (needUtf8) cmd = ["env", "LC_ALL=C.UTF-8"].concat(cmd);
        queue = queue.concat([cmd]);
        if (!typer.running) next();
    }
    function next() {
        if (!queue.length) return;
        const q = queue.slice();
        typer.command = q.shift();
        queue = q;
        typer.running = true;
    }
    Process { id: typer; onExited: root.next() }
    Process {
        id: whichWtype
        // On KWin: hearth-type, when it can type here (python3-evdev and /dev/uinput, or Hearth's input method).
        command: root.onKwin ? ["sh", "-c", "python3 \"$0\" --status | grep -Eq '\"(uinput|inputMethod)\": true' && echo hearth-type", root.hearthType]
                             : ["sh", "-c", "command -v wtype"]
        stdout: SplitParser { onRead: line => { if (line.trim() && root.useWtype) root.hasWtype = true; } }
    }

    // ------------------------------------------------ settings, learned words, word lists, the system's layouts
    function systemLayouts() {
        const env = Quickshell.env("XKB_DEFAULT_LAYOUT") || "";
        return env.split(",").map(x => x.trim()).filter(x => x);
    }
    FileView {
        id: settingsFile
        path: root.cfgDir + "/nimbus/osk.json"
        watchChanges: true
        // Not there yet is normal (nothing saved yet): only real read errors are printed.
        printErrors: false
        onFileChanged: reload()
        onLoaded: { try { Osk.HearthOSK.configure({ settings: JSON.parse(text()) }); } catch (e) {} root.settingsLoaded = true; root.needWords(); }
        onLoadFailed: error => { if (typeof FileViewError === "undefined" || error !== FileViewError.FileNotFound) console.warn("Keyboard: couldn't read " + path + ": " + error); root.settingsLoaded = true; root.needWords(); }
    }
    FileView {
        id: labwcEnv
        path: root.cfgDir + "/labwc/environment"
        watchChanges: true
        // Not there yet is normal (nothing saved yet): only real read errors are printed.
        printErrors: false
        onFileChanged: reload()
        onLoadFailed: error => { if (typeof FileViewError === "undefined" || error !== FileViewError.FileNotFound) console.warn("Keyboard: couldn't read " + path + ": " + error); }
        onLoaded: {
            const m = /^\s*XKB_DEFAULT_LAYOUT=["']?([^"'\n]*)/m.exec(text());
            if (m && m[1].trim()) { Osk.HearthOSK.configure({ systemLayouts: m[1].split(",").map(x => x.trim()).filter(x => x) }); root.needWords(); }
        }
    }
    property var pendingLearned: null
    property bool learnedLoaded: false
    FileView {
        id: learnedFile
        path: root.dataDir + "/nimbus/osk-words.json"
        watchChanges: true
        // Not there yet is normal (nothing saved yet): only real read errors are printed.
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            if (saveLater.running) return;
            try { const d = JSON.parse(text()) || {}; Osk.HearthOSK.importLearned({ learned: d.learned || {}, next: d.next || {}, recentEmoji: d.recentEmoji || [] }); } catch (e) {}
            root.learnedLoaded = true;
        }
        // Gone (Game Mode's Clear learned words): forgotten here too.
        onLoadFailed: error => { if (typeof FileViewError === "undefined" || error !== FileViewError.FileNotFound) console.warn("Keyboard: couldn't read " + path + ": " + error); if (root.learnedLoaded) Osk.HearthOSK.importLearned({ learned: {}, next: {}, recentEmoji: [] }); root.learnedLoaded = true; }
    }
    Timer {
        id: saveLater
        interval: 1500
        onTriggered: if (root.pendingLearned) learnedFile.setText(JSON.stringify(root.pendingLearned))
    }
    // Word lists: osk/words/<lang>.js, read as text (the words are the quoted part).
    property var wordsLoaded: ({})
    property string wordsLang: ""
    function needWords() {
        const ids = Osk.HearthOSK.activeLayouts();
        for (const id of ids) {
            const lay = Osk.HearthOSK.LAYOUTS.find(l => l.id === id);
            if (lay && !wordsLoaded[lay.lang] && wordsLang !== lay.lang) { wordsLang = lay.lang; return; }
        }
    }
    FileView {
        id: wordsFile
        path: root.wordsLang ? decodeURIComponent(Qt.resolvedUrl("osk/words/" + root.wordsLang + ".js").toString().replace(/^file:\/\//, "")) : ""
        onLoaded: {
            const m = /HearthOSK\.words\("([a-z]+)",\s*"([^"]*)"\)/.exec(text());
            if (m) {
                Osk.HearthOSK.words(m[1], m[2]);
                const w = Object.assign({}, root.wordsLoaded); w[m[1]] = true; root.wordsLoaded = w;
            }
            Qt.callLater(root.needWords);
        }
    }
    Connections {
        target: root
        function onVmChanged() { if (root.vm && root.vm.layout) root.needWords(); }
    }
}
