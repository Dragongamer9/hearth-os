// The Hearth menu ring (approved Dec 1, 2026: docs/mockups/hearth-menu-ring, checklist hearth-menu-ring.md). Guide on
// the controller opens it, in place of the old Guide menu; it's for controller users only (the owner, Dec 1: "Ring is
// only for Controller users not keyboard and mouse users"), so Super keeps the app menu. Rings of its own (›): Windows (every open
// window as a picture: switch, close, minimise, full screen, snap, show desktop), Apps (pinned apps, All apps A to Z,
// typing searches apps, files and Settings), Quick Access (sound and brightness turned on the ring, Wi-Fi, Bluetooth,
// Do not disturb, Performance ›, Controller mouse, Controls), Screenshot and Power. Every colour is the person's theme
// (Theme: Settings › Personalise), the Hearth mark in the accent.
//
// The controller: hearth-pad does the stick maths for as many places as the ring has (cmd radial {count, levels}) and
// says what was pressed ({choose, hold}, {back}, {button}, {turn}); this file decides what it does. Keyboard (when
// Super opened it): the arrows, Enter, Esc, typing searches. Mouse and touch: point, click, right-click, the wheel.
import QtQuick
import Quickshell
import Quickshell.Wayland
import Quickshell.Io

PanelWindow {
    id: root
    property bool open: false
    property int sel: -1
    property bool mouseOn: true
    // set by shell.qml
    property var quick: null
    property var launcher: null
    property var power: null
    property var pad: null
    // the old one-level actions Pad.run() does (keyboard, game, mouse, help)
    signal picked(string action)
    signal dismissed()
    signal pageRequested(string page)   // a Settings page (hold A on Wi-Fi, Bluetooth, …)

    // ---- where we are
    property string ring: "main"
    property var trail: []            // [{ring, sel}] to go back to
    property string query: ""
    property int page: 0              // All apps' page
    property bool byKeys: false       // Super opened it: it takes the keyboard for the search
    property var target: null         // the window that was in front when the ring opened (Windows' actions)
    property var snapped: ({})        // the window Y last snapped left (the next Y snaps it right)

    readonly property var wins: (WinList.toplevels ? WinList.toplevels.values : [])
        .filter(t => t && !/quickshell|hearth-(launcher|overview|radial)/i.test(t.appId || "") && (t.title || t.appId))
    readonly property var appList: launcher ? launcher.allApps.slice().sort((a, b) => String(a.name || "").localeCompare(String(b.name || ""))) : []
    readonly property int perPage: 12
    readonly property int pages: Math.max(1, Math.ceil(appList.length / perPage))

    property var items: []
    function rebuild() { items = build(); if (sel >= items.length) sel = items.length - 1; tellPad(); }
    onRingChanged: rebuild()
    onQueryChanged: rebuild()
    onPageChanged: rebuild()
    onWinsChanged: if (open && ring === "windows") rebuild()
    Connections { target: root.quick; ignoreUnknownSignals: true; function onBrightnessChanged() { if (root.open && root.ring === "quick") root.rebuild(); } function onWifiOnChanged() { if (root.open && root.ring === "quick") root.rebuild(); } }
    Connections { target: DeskState; function onDndChanged() { if (root.open && root.ring === "quick") root.rebuild(); } function onPinsChanged() { if (root.open && root.ring === "apps") root.rebuild(); } }

    function pct(v) { return Math.round(Math.max(0, Math.min(1, v)) * 100); }
    function audio() { return root.quick ? root.quick.audio : null; }
    function letters(name) { const w = String(name || "?").split(/\s+/).filter(x => x); return (w.length > 1 ? w[0][0] + w[1][0] : String(name || "?").slice(0, 2)).toUpperCase(); }

    function build() {
        switch (ring) {
        case "main": return [
            { label: "Windows", icon: "windows", more: "windows", badge: wins.length || 0 },
            { label: "Apps", icon: "apps", more: "apps" },
            { label: "Quick Access", icon: "quick", more: "quick" },
            { label: "Keyboard", icon: "keyboard", act: "keyboard" },
            { label: "Screenshot", icon: "shot", more: "shot" },
            { label: "Game Mode", icon: "game", act: "game" },
            { label: mouseOn ? "Controller mouse: on" : "Controller mouse: off", icon: "mouse", act: "mouse" },
            { label: "Power", icon: "power", more: "power" }];
        case "windows": {
            const w = wins.slice(0, 10).map(t => ({ label: t.title || t.appId || "Window", win: t, appId: t.appId || "", letters: letters(t.title || t.appId) }));
            return w.concat([
                { label: "Close window", icon: "close", danger: true, wact: "close" },
                { label: "Minimise", icon: "min", wact: "min" },
                { label: "Full screen", icon: "full", wact: "full" },
                { label: "Snap left", icon: "snapl", wact: "left" },
                { label: "Snap right", icon: "snapr", wact: "right" },
                { label: "Show desktop", icon: "desktop", wact: "desktop" }]);
        }
        case "apps": {
            if (query === "") {
                const pinned = (DeskState.pins || []).map(id => appList.find(a => a.id === id)).filter(e => !!e).slice(0, 7);
                const fill = launcher ? launcher.pinnedFirst.filter(e => pinned.indexOf(e) < 0).slice(0, 7 - pinned.length) : [];
                return pinned.concat(fill).map(e => ({ label: e.name, entry: e, appId: e.id, letters: letters(e.name), pinned: DeskState.isPinned(e.id) }))
                    .concat([{ label: "All apps", icon: "apps", more: "all" }]);
            }
            const q = query.toLowerCase();
            const starts = appList.filter(a => String(a.name || "").toLowerCase().split(/\s+/).some(w => w.indexOf(q) === 0));
            const has = appList.filter(a => starts.indexOf(a) < 0 && String((a.name || "") + " " + (a.keywords || "") + " " + (a.genericName || "")).toLowerCase().indexOf(q) >= 0);
            const apps = starts.concat(has).slice(0, 5).map(e => ({ label: e.name, entry: e, appId: e.id, letters: letters(e.name), pinned: DeskState.isPinned(e.id) }));
            let ans = [];
            try { ans = launcher ? launcher.answersFor(query) : []; } catch (e) { ans = []; }
            const other = ans.filter(a => a && a.plugin !== "apps" && a.action).slice(0, 7 - apps.length)
                .map(a => ({ label: (a.group === "Settings" ? "Settings › " : "") + (a.title || ""), answer: a, icon: /file|folder|recent/i.test(a.plugin + " " + a.group) ? "folder" : "search" }));
            return apps.concat(other).concat([{ label: "All apps", icon: "apps", more: "all" }]);
        }
        case "all": return appList.slice(page * perPage, (page + 1) * perPage).map(e => ({ label: e.name, entry: e, appId: e.id, letters: letters(e.name), pinned: DeskState.isPinned(e.id) }));
        case "quick": {
            const a = audio(), out = [];
            out.push({ label: a ? (a.muted ? "Sound muted" : "Sound " + pct(a.volume) + "%") : "Sound", icon: "volume", value: a && !a.muted ? pct(a.volume) : 0, qact: "volume", page: "sound" });
            if (quick && quick.brightness >= 0) out.push({ label: "Brightness " + quick.brightness + "%", icon: "bright", value: quick.brightness, qact: "bright", page: "display" });
            out.push({ label: quick && quick.wifiOn ? "Wi-Fi · " + (quick.wifiName || "on") : "Wi-Fi · off", icon: "wifi", qact: "wifi", on: !!(quick && quick.wifiOn), page: "network" });
            out.push({ label: quick && quick.btPowered ? "Bluetooth · " + (quick.btConnected !== undefined ? quick.btConnected : "on") : "Bluetooth · off", icon: "bt", qact: "bt", on: !!(quick && quick.btPowered), page: "bluetooth" });
            out.push({ label: "Do not disturb", icon: "moon", qact: "dnd", on: DeskState.dnd, page: "notifications" });
            if (quick && quick.profile !== "") out.push({ label: "Performance", icon: "bolt", more: "perf" });
            out.push({ label: mouseOn ? "Controller mouse: on" : "Controller mouse: off", icon: "mouse", act: "mouse" });
            out.push({ label: "Controls", icon: "help", act: "help" });
            return out;
        }
        case "perf": return [["power-saver", "Power saver", "sleep"], ["balanced", "Balanced", "quick"], ["performance", "Performance", "bolt"]]
            .map(x => ({ label: x[1], icon: x[2], perf: x[0], on: quick && quick.profile === x[0] }));
        case "shot": return [
            { label: "The whole screen", icon: "desktop", shot: "screenshot" },
            { label: "This window", icon: "windows", shot: "capture window" },
            { label: "An area", icon: "region", shot: "capture-region" },
            { label: "Record the screen", icon: "record", shot: "record" },
            { label: "Record an area", icon: "record", shot: "record-area" },
            { label: "Screenshots folder", icon: "folder", shot: "folder" }];
        case "power": {
            const ic = { lock: "lock", sleep: "sleep", moon: "moon", restart: "restart", power: "power", logout: "out", "switch-user": "out", pad: "game", cpu: "restart" };
            return power ? power.items.map((x, i) => ({ label: x.label, icon: ic[x.icon] || "power", pidx: i, danger: x.label === "Shut down" })).filter(x => x.label !== "Cancel") : [];
        }
        }
        return [];
    }

    readonly property var titles: ({ main: "Hearth", windows: "Windows", apps: "Apps", all: "All apps", quick: "Quick Access", perf: "Performance", shot: "Screenshot", power: "Power" })
    readonly property var hintsFor: ({
        main: [["A", "Open"], ["B", "Close"], ["LS", "Point"]],
        windows: [["A", "Switch to it"], ["X", "Close it"], ["Y", "Snap"], ["B", "Back"], ["LS", "Point"]],
        apps: [["A", "Open"], ["Y", "Pin"], ["B", "Back"], ["LB RB", "More apps"]],
        all: [["A", "Open"], ["Y", "Pin"], ["LB RB", "More apps"], ["B", "Back"]],
        quick: [["◀ ▶", "Change"], ["A", lit && lit.qact === "volume" ? "Mute" : "Switch"], ["B", "Back"], ["LS", "Point"], ["RS", "Change"]],
        perf: [["A", "Use"], ["B", "Back"]],
        shot: [["A", "Take it"], ["B", "Back"]],
        power: [["A", "Do it"], ["B", "Back"]] })
    readonly property var lit: sel >= 0 && sel < items.length ? items[sel] : null
    readonly property string subText: {
        if (ring === "main") return lit ? ({ Windows: wins.length + " open · switch, close, snap", Apps: "Pinned apps and All apps", "Quick Access": "Sound, Wi-Fi, more", Keyboard: "Hearth's on-screen keyboard", Screenshot: "Screen, window, an area, record", "Game Mode": "Steam's Game Mode", Power: "Sleep, lock, restart, turn off" }[lit.label] || "") : "Point at one";
        if (ring === "windows") return lit && lit.win ? "A switches to it<br>X closes it · Y snaps it" : (lit ? "On " + (target && target.title ? target.title : "the window you were in") : "");
        if (ring === "apps") return query !== "" ? (items.length - 1) + " found for “" + query + "”" : (lit && lit.entry ? (lit.pinned ? "Pinned · Y unpins it" : "Y pins it") : "Type to search");
        if (ring === "all") { const s = appList.slice(page * perPage, (page + 1) * perPage); return s.length ? root.launcher.letterOf(s[0]) + " – " + root.launcher.letterOf(s[s.length - 1]) + " · page " + (page + 1) + " of " + pages : ""; }
        if (ring === "quick") return lit && lit.value !== undefined ? "◀ ▶ or the right stick to change<br>A mutes" : (lit && lit.page ? "A switches it · hold A for Settings" : "");
        return "";
    }

    // ---- opening, going in and back
    function show(keys) {
        target = WinList.activeToplevel || null;
        byKeys = !!keys;
        trail = []; query = ""; page = 0; sel = -1;
        if (ring !== "main") ring = "main"; else rebuild();
        open = true;
        if (byKeys) keyCatch.forceActiveFocus();
    }
    function close() { open = false; }
    function go(next) {
        trail = trail.concat([{ ring: ring, sel: sel }]);
        sel = -1; page = 0; if (next !== "all") query = "";
        ring = next;
        sel = items.length ? 0 : -1; tellPad();
    }
    function back() {
        if (ring === "apps" && query !== "") { query = ""; return; }
        if (!trail.length) { close(); return; }
        const t = trail[trail.length - 1];
        trail = trail.slice(0, -1);
        ring = t.ring; sel = t.sel; tellPad();
    }
    function tellPad() { if (open && pad) pad.send({ cmd: "radial", open: true, levels: true, values: ring === "quick", count: Math.max(1, items.length), sel: sel }); }
    onOpenChanged: if (open) tellPad()

    // what A (or Enter, a click) does on the item at i; hold: A held (or right-click on Quick Access)
    function choose(i, hold) {
        const it = items[i];
        if (!it) return;
        sel = i;
        if (it.more) { go(it.more); return; }
        if (it.act) { close(); picked(it.act); return; }
        if (it.win) { try { it.win.activate(); } catch (e) {} close(); return; }
        if (it.wact) { winAct(it.wact, target); return; }
        if (it.entry) { close(); launcher.launch(it.entry); return; }
        if (it.answer) { close(); launcher.runAnswer(it.answer); return; }
        if (it.qact) {
            if (hold && it.page) { close(); pageRequested(it.page); return; }
            const a = audio();
            if (it.qact === "volume" && a) a.muted = !a.muted;
            else if (it.qact === "wifi") quick.setWifi(!quick.wifiOn);
            else if (it.qact === "bt") quick.setBt(!quick.btPowered);
            else if (it.qact === "dnd") DeskState.setDnd(!DeskState.dnd);
            rebuild(); return;
        }
        if (it.perf) { quick.setProfile(it.perf); rebuild(); return; }
        if (it.shot) {
            close();
            const share = Quickshell.env("NIMBUS_SHARE") || "/usr/local/share/nimbus";
            if (it.shot === "folder") Quickshell.execDetached(["sh", "-c", "d=\"$(xdg-user-dir PICTURES 2>/dev/null || echo \"$HOME/Pictures\")/Screenshots\"; mkdir -p \"$d\"; exec xdg-open \"$d\""]);
            else Quickshell.execDetached(["sh", "-c", "sleep 0.4; exec sh \"$0\" " + it.shot, share + "/desktop/open.sh"]);
            return;
        }
        if (it.pidx !== undefined) { close(); power.pick(it.pidx); return; }
    }
    // the window actions: on the window pointed at (X, Y) or the one that was in front
    function winAct(what, w) {
        if (what === "desktop") { for (const t of wins) { try { t.minimized = true; } catch (e) {} } close(); return; }
        if (!w) { return; }
        try {
            if (what === "close") { w.close(); if (w === target) target = null; rebuild(); return; }
            if (what === "min") { w.minimized = true; close(); return; }
            if (what === "full") { w.activate(); w.fullscreen = !w.fullscreen; close(); return; }
            if (what === "left" || what === "right") {
                w.activate(); close();
                // labwc's own snapping (rc.xml: Super+Left / Super+Right, SnapToEdge), on the window just brought forward
                Quickshell.execDetached(["sh", "-c", "sleep 0.25; exec wtype -M logo -k " + (what === "left" ? "Left" : "Right") + " -m logo"]);
            }
        } catch (e) { console.warn("Hearth menu:", e); }
    }
    // X and Y
    function button(b) {
        const it = items[sel];
        if (!it) return;
        if (ring === "windows" && it.win) {
            if (b === "x") winAct("close", it.win);
            else if (b === "y") { const right = snapped === it.win; snapped = right ? null : it.win; winAct(right ? "right" : "left", it.win); }
        } else if (b === "y" && it.entry) { DeskState.togglePin(it.entry.id); rebuild(); }
    }
    // ◀ ▶, the right stick, the mouse wheel on Sound and Brightness
    function turn(d) {
        const it = items[sel];
        if (!it || it.value === undefined) return;
        if (it.qact === "volume") { const a = audio(); if (a) quick.setVolume(a.volume + d * 0.05); }
        else if (it.qact === "bright") quick.setBrightness(Math.max(1, Math.min(100, quick.brightness + d * 5)));
        Qt.callLater(rebuild);
    }
    function lbrb(d) {
        if (ring === "apps" && query === "") { go("all"); page = d > 0 ? 0 : pages - 1; return; }
        if (ring === "all") { page = (page + d + pages) % pages; sel = 0; tellPad(); return; }
        if (items.length) sel = ((sel < 0 ? 0 : sel) + d + items.length) % items.length;
    }

    // from hearth-pad (Pad.qml): {open, sel} | {choose, hold} | {back} | {button} | {turn} | {lbrb}; {open:false, pick} from an old one
    function update(m) {
        if (m.open === false) { if (m.pick !== undefined && m.pick >= 0) choose(m.pick, false); open = false; return; }
        if (!open) show(false);
        if (m.sel !== undefined && m.sel !== null) sel = m.sel;
        if (m.choose !== undefined) choose(m.choose, !!m.hold);
        else if (m.back) back();
        else if (m.button) { if (m.button === "lb" || m.button === "rb") lbrb(m.button === "rb" ? 1 : -1); else button(m.button); }
        else if (m.turn) turn(m.turn);
    }

    visible: ScreenBack.here && (open || closing.running)
    Timer { id: closing; interval: Theme.calm + 60 }
    onVisibleChanged: if (!visible) { ring = "main"; trail = []; query = ""; }
    Connections { target: root; function onOpenChanged() { if (!root.open) closing.restart(); } }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-radial"
    // Opened with the controller it never takes the keyboard (or a WebKit app's controller) from the window in front:
    // docs/CONTROLLER-FOCUS.md. Opened with Super it does, for the search.
    WlrLayershell.keyboardFocus: open && byKeys ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    MouseArea { anchors.fill: parent; onClicked: root.dismissed() }
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: root.open ? 0.55 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
    }

    // The keyboard (Super opened it): arrows move, Enter chooses, Esc goes back, typing searches.
    Item {
        id: keyCatch
        focus: root.byKeys
        Keys.onPressed: e => {
            const n = root.items.length;
            if (e.key === Qt.Key_Escape) root.back();
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) root.choose(root.sel < 0 ? 0 : root.sel, false);
            else if (e.key === Qt.Key_Right || e.key === Qt.Key_Down || e.key === Qt.Key_Tab) {
                if (root.lit && root.lit.value !== undefined && e.key === Qt.Key_Right) root.turn(1); else root.sel = ((root.sel < 0 ? -1 : root.sel) + 1) % Math.max(1, n);
            } else if (e.key === Qt.Key_Left || e.key === Qt.Key_Up || e.key === Qt.Key_Backtab) {
                if (root.lit && root.lit.value !== undefined && e.key === Qt.Key_Left) root.turn(-1); else root.sel = ((root.sel < 0 ? 0 : root.sel) - 1 + n) % Math.max(1, n);
            } else if (e.key === Qt.Key_PageDown) root.lbrb(1);
            else if (e.key === Qt.Key_PageUp) root.lbrb(-1);
            else if (e.key === Qt.Key_Delete && root.ring === "windows") root.button("x");
            else if (e.key === Qt.Key_Backspace) { if (root.query !== "") root.query = root.query.slice(0, -1); else root.back(); }
            else if (root.ring === "main" && root.query === "" && (e.key === Qt.Key_W) && !(e.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))) root.go("windows");   // Super, then W, then the arrows
            else if (e.text && e.text.length === 1 && e.text.charCodeAt(0) >= 32 && !(e.modifiers & Qt.ControlModifier)) {
                if (root.ring !== "apps") { root.trail = [{ ring: "main", sel: 1 }]; root.ring = "apps"; }
                root.query += e.text; root.sel = 0; root.tellPad();
            } else return;
            e.accepted = true;
        }
    }

    // For checks and pictures (mantel-shots.yml): the ring opened at one of its rings, the place given pointed at.
    IpcHandler {
        target: "ring"
        function at(which: string, place: string): void {
            root.show(false);
            const path = { main: [], windows: ["windows"], apps: ["apps"], all: ["apps", "all"], quick: ["quick"], perf: ["quick", "perf"], shot: ["shot"], power: ["power"] }[which] || [];
            for (const r of path) root.go(r);
            root.sel = Math.min(parseInt(place) || 0, root.items.length - 1);
        }
        function search(text: string): void { root.show(true); root.trail = [{ ring: "main", sel: 1 }]; root.ring = "apps"; root.query = text; root.sel = 0; }
        function close(): void { root.close(); }
        function state(): string { return JSON.stringify({ open: root.open, ring: root.ring, sel: root.sel, items: root.items.map(i => i.label), query: root.query }); }
    }

    // ---- drawing
    readonly property bool big: ring === "windows" || items.length > 9
    // the ring, its names and the hints under it fit above the dock on a 1280x720 handheld (1920x1080 at 150%) too
    readonly property real size: Math.min(Math.min(width, height) * (big ? 0.76 : 0.66), height - 200)

    // the icons, drawn as the mockup's: stroked lines in the text colour, the accent's ink when lit
    readonly property var paths: ({
        windows: '<rect x="3" y="6" width="13" height="10" rx="2"/><path d="M8 3h11a2 2 0 0 1 2 2v8"/>',
        apps: '<circle cx="6" cy="6" r="1.8"/><circle cx="12" cy="6" r="1.8"/><circle cx="18" cy="6" r="1.8"/><circle cx="6" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="18" cy="12" r="1.8"/><circle cx="6" cy="18" r="1.8"/><circle cx="12" cy="18" r="1.8"/><circle cx="18" cy="18" r="1.8"/>',
        quick: '<path d="M4 7h10M18 7h2M4 17h4M12 17h8"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="17" r="2"/>',
        keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 10h.01M9 10h.01M12 10h.01M15 10h.01M18 10h.01M7 14h10"/>',
        shot: '<path d="M4 8h3l2-3h6l2 3h3v11H4z"/><circle cx="12" cy="13" r="3.5"/>',
        game: '<path d="M6 9h12a4 4 0 0 1 4 4v1a3 3 0 0 1-5.4 1.8L15 14H9l-1.6 1.8A3 3 0 0 1 2 14v-1a4 4 0 0 1 4-4z"/><path d="M7 11v3M5.5 12.5h3"/>',
        mouse: '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v3"/>',
        power: '<path d="M12 3v8"/><path d="M6.3 7.5a8 8 0 1 0 11.4 0"/>',
        close: '<path d="M6 6l12 12M18 6L6 18"/>',
        min: '<path d="M5 17h14"/>',
        full: '<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>',
        snapl: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M12 5v14"/><rect x="4" y="6" width="7" height="12" fill="COLOR" stroke="none" opacity=".45"/>',
        snapr: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M12 5v14"/><rect x="13" y="6" width="7" height="12" fill="COLOR" stroke="none" opacity=".45"/>',
        desktop: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
        volume: '<path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>',
        bright: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
        wifi: '<path d="M2.5 9a14 14 0 0 1 19 0M6 12.5a9 9 0 0 1 12 0M9.5 16a4 4 0 0 1 5 0"/><circle cx="12" cy="19" r=".9"/>',
        bt: '<path d="M7 7l10 10-5 4V3l5 4L7 17"/>',
        moon: '<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/>',
        bolt: '<path d="M13 2L4 14h7l-1 8 9-12h-7z"/>',
        sleep: '<path d="M4 12h6l-6 7h6M14 5h6l-6 7h6"/>',
        restart: '<path d="M20 12a8 8 0 1 1-2.3-5.6"/><path d="M20 4v5h-5"/>',
        out: '<path d="M14 4h5v16h-5M10 8l-4 4 4 4M6 12h9"/>',
        record: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3.5" fill="COLOR"/>',
        region: '<path d="M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4"/><rect x="8" y="8" width="8" height="8" rx="1" stroke-dasharray="2 2"/>',
        folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
        back: '<path d="M15 5l-7 7 7 7"/>',
        help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14M12 17.5h.01"/>',
        lock: '<rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
        search: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.5-4.5"/>' })
    function svg(name, color) {
        const c = String(color);
        return "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="96" height="96" fill="none" stroke="' + c + '" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">' + String(paths[name] || "").split("COLOR").join(c) + '</svg>');
    }
    // the Hearth flame in the accent
    readonly property string mark: "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="256" height="256"><defs><linearGradient id="f" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="' + Theme.accent + '"/><stop offset="1" stop-color="' + Theme.flame + '"/></linearGradient></defs><path d="M32 6c3 10 14 15 14 29a14 14 0 0 1-28 0c0-7 4-11 7-14 0 5 2 8 5 9-1-9 2-17 2-24z" fill="url(#f)"/><path d="M32 34c2 4 6 6 6 11a6 6 0 0 1-12 0c0-3 2-5 3-6 0 2 1 3 2 3 0-3 1-5 1-8z" fill="' + Theme.accentInk + '" opacity=".55"/></svg>')

    Item {
        id: ringBox
        width: root.size; height: root.size
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -root.height * 0.02
        scale: root.open ? 1 : 0.85
        opacity: root.open ? 1 : 0
        Behavior on scale { NumberAnimation { duration: Theme.calm; easing.type: Easing.OutBack } }
        Behavior on opacity { NumberAnimation { duration: Theme.quick } }
        readonly property int n: Math.max(1, root.items.length)
        readonly property real r: root.size * (root.big ? 0.37 : 0.355)
        readonly property real slot: root.size * (root.big ? 0.148 : 0.17)

        // the disc, warmed by the accent in the middle
        Rectangle { anchors.fill: parent; radius: width / 2; color: Theme.glass; border.color: Theme.line; border.width: 1 }
        Rectangle {
            anchors.centerIn: parent; width: parent.width * 0.6; height: width; radius: width / 2
            gradient: Gradient { GradientStop { position: 0; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16) } GradientStop { position: 1; color: "transparent" } }
        }
        // the wedge the stick points at
        Canvas {
            id: wedge
            anchors.fill: parent
            property int at: root.sel
            property int n: ringBox.n
            property color c: Theme.accent
            onAtChanged: requestPaint(); onNChanged: requestPaint(); onCChanged: requestPaint()
            onPaint: {
                const g = getContext("2d"); g.reset();
                if (at < 0 || width < 10) return;
                const cx = width / 2, half = Math.PI / n, a = at / n * 2 * Math.PI - Math.PI / 2;
                g.beginPath(); g.moveTo(cx, cx); g.arc(cx, cx, cx - 2, a - half, a + half); g.closePath();
                g.fillStyle = Qt.rgba(c.r, c.g, c.b, 0.14); g.fill();
                g.beginPath(); g.arc(cx, cx, root.size * 0.245, a - 0.09, a + 0.09); g.lineWidth = 5; g.strokeStyle = c; g.stroke();
            }
        }

        Repeater {
            model: root.items
            delegate: Item {
                id: slot
                required property var modelData
                required property int index
                readonly property real ang: index / ringBox.n * 2 * Math.PI
                readonly property bool lit: root.sel === index
                readonly property bool isWin: !!modelData.win
                width: ringBox.slot; height: width
                x: root.size / 2 + Math.sin(ang) * ringBox.r - width / 2
                y: root.size / 2 - Math.cos(ang) * ringBox.r - height / 2
                scale: lit ? 1.12 : 1
                Behavior on scale { NumberAnimation { duration: Theme.quick; easing.type: Easing.OutCubic } }

                Rectangle {
                    id: face
                    anchors.fill: parent
                    radius: slot.isWin ? Theme.r(14) : width / 2
                    // a window keeps its picture when pointed at: the accent goes round it instead
                    color: slot.isWin ? Theme.bg2 : slot.lit ? (slot.modelData.danger ? Theme.danger : Theme.accent) : (hover.containsMouse ? Theme.panel3 : Theme.panel2)
                    border.color: slot.lit ? (slot.isWin ? Theme.accent : Qt.lighter(Theme.accent, 1.2)) : (slot.modelData.on ? Theme.accent : Theme.line)
                    border.width: slot.isWin && slot.lit ? 4 : slot.lit || slot.modelData.on ? 2 : 1
                    clip: true
                    Behavior on color { ColorAnimation { duration: Theme.quick } }
                    // a window: its picture (where the compositor can give one), else its app's icon
                    Loader {
                        id: pic
                        anchors.fill: parent; anchors.margins: 4
                        active: slot.isWin && !WinList.bridged
                        sourceComponent: ScreencopyView { captureSource: slot.modelData.win; live: false }
                        readonly property bool shows: !!item && item.hasContent === true
                    }
                    // an app: its icon on a tile; a window: its app's mark in the corner
                    AppIcon {
                        visible: !!slot.modelData.appId
                        anchors.centerIn: slot.isWin && pic.shows ? undefined : parent
                        anchors.right: slot.isWin && pic.shows ? parent.right : undefined
                        anchors.bottom: slot.isWin && pic.shows ? parent.bottom : undefined
                        anchors.margins: 6
                        // no picture of the window (the compositor can't give one): its app's icon, big, in the middle
                        size: slot.isWin && pic.shows ? parent.width * 0.3 : parent.width * 0.52
                        appId: slot.modelData.appId || ""
                        icon: slot.modelData.entry ? (slot.modelData.entry.icon || "") : ""
                    }
                    Image {
                        visible: !slot.modelData.appId
                        anchors.centerIn: parent
                        width: parent.width * 0.38; height: width
                        sourceSize: Qt.size(96, 96)
                        source: slot.modelData.icon ? root.svg(slot.modelData.icon, slot.lit ? Theme.accentInk : (slot.modelData.danger ? Theme.danger : Theme.text)) : ""
                    }
                }
                // Sound and Brightness: how high, as a line around the circle
                Canvas {
                    anchors.fill: parent; anchors.margins: -5
                    visible: slot.modelData.value !== undefined
                    property real v: slot.modelData.value || 0
                    property color c: slot.lit ? Theme.flame : Theme.accent
                    onVChanged: requestPaint(); onCChanged: requestPaint()
                    onPaint: { const g = getContext("2d"); g.reset(); if (width < 10) return; const cx = width / 2; g.beginPath(); g.arc(cx, cx, cx - 2, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * v / 100); g.lineWidth = 4; g.lineCap = "round"; g.strokeStyle = c; g.stroke(); }
                }
                // › opens a ring of its own; a count (open windows); pinned
                Text { visible: !!slot.modelData.more; text: "›"; anchors.right: parent.right; anchors.top: parent.top; anchors.rightMargin: -2; color: slot.lit ? Theme.accentInk : Theme.accent; font.pixelSize: parent.width * 0.26; font.weight: Font.Bold }
                Rectangle {
                    visible: (slot.modelData.badge || 0) > 0
                    width: Math.max(24, bt.implicitWidth + 12); height: 24; radius: 12
                    anchors.right: parent.right; anchors.bottom: parent.bottom
                    color: Theme.flame
                    Text { id: bt; anchors.centerIn: parent; text: String(slot.modelData.badge || ""); color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Bold }
                }
                Rectangle { visible: !!slot.modelData.pinned; width: 10; height: 10; radius: 5; color: Theme.accent; anchors.left: parent.left; anchors.top: parent.top; anchors.margins: 6 }

                // the name, outside the circle: beside it on the sides, above or below it at the top and bottom
                Text {
                    readonly property real sx: Math.sin(slot.ang)
                    readonly property real cy: Math.cos(slot.ang)
                    readonly property bool side: Math.abs(sx) > 0.35
                    text: slot.modelData.label
                    width: Math.min(implicitWidth, root.size * 0.24)
                    elide: Text.ElideRight
                    color: slot.lit ? Theme.text : Theme.muted
                    font.family: Theme.font; font.pixelSize: Math.max(13, root.size * 0.022); font.weight: slot.lit ? Font.DemiBold : Font.Normal
                    x: side ? (sx > 0 ? parent.width + 12 : -width - 12) : (parent.width - width) / 2
                    y: side ? (parent.height - height) / 2 : (cy > 0 ? -height - 8 : parent.height + 8)
                    style: Text.Outline; styleColor: Qt.rgba(0, 0, 0, 0.35)
                }
                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onEntered: { root.sel = slot.index; root.tellPad(); }
                    onClicked: m => { if (m.button === Qt.RightButton) { if (slot.modelData.qact) root.choose(slot.index, true); else root.button("y"); } else root.choose(slot.index, false); }
                    onWheel: w => { if (slot.modelData.value !== undefined) root.turn(w.angleDelta.y > 0 ? 1 : -1); }
                }
            }
        }

        // the middle: the Hearth mark (or where you are, with Back), the pointed item's name, and the search
        Column {
            anchors.centerIn: parent
            width: root.size * 0.42
            spacing: root.size * 0.012
            Rectangle {
                visible: root.ring !== "main"
                anchors.horizontalCenter: parent.horizontalCenter
                width: crumb.implicitWidth + 28; height: 30; radius: 15
                color: backArea.containsMouse ? Theme.panel3 : Theme.panel2
                border.color: Theme.line
                Row {
                    id: crumb
                    anchors.centerIn: parent; spacing: 6
                    Image { width: 14; height: 14; sourceSize: Qt.size(28, 28); source: root.svg("back", Theme.muted); anchors.verticalCenter: parent.verticalCenter }
                    Text { text: ["Hearth"].concat(root.trail.slice(1).map(t => root.titles[t.ring])).concat([root.titles[root.ring]]).join(" › "); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                }
                MouseArea { id: backArea; anchors.fill: parent; hoverEnabled: true; onClicked: root.back() }
            }
            Image {
                visible: root.ring === "main"
                anchors.horizontalCenter: parent.horizontalCenter
                width: root.size * 0.13; height: width
                sourceSize: Qt.size(256, 256)
                source: root.mark
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                text: root.lit ? root.lit.label : root.titles[root.ring]
                color: Theme.text; font.family: Theme.font; font.pixelSize: Math.max(18, root.size * 0.045); font.weight: Font.Bold
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                textFormat: Text.StyledText
                text: root.subText
                color: Theme.muted; font.family: Theme.font; font.pixelSize: Math.max(12, root.size * 0.022)
            }
            // the search (Main and Apps): typing goes straight in
            Rectangle {
                visible: root.ring === "main" || root.ring === "apps"
                anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width * 0.86; height: 38; radius: 19
                color: Theme.panel2
                border.color: root.query !== "" ? Theme.accent : Theme.line
                Row {
                    anchors.left: parent.left; anchors.leftMargin: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                    Image { width: 18; height: 18; sourceSize: Qt.size(36, 36); source: root.svg("search", Theme.muted); anchors.verticalCenter: parent.verticalCenter }
                    Text { text: root.query !== "" ? root.query : "Type to search"; color: root.query !== "" ? Theme.text : Theme.muted; font.family: Theme.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
                    Rectangle { visible: root.query !== ""; width: 2; height: 18; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                }
                MouseArea { anchors.fill: parent; onClicked: { root.byKeys = true; keyCatch.forceActiveFocus(); if (root.ring !== "apps") root.go("apps"); } }
            }
        }
    }

    // what the buttons do here, under the ring
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: ringBox.bottom; anchors.topMargin: root.height * 0.03
        spacing: 22
        opacity: ringBox.opacity
        Repeater {
            model: (root.hintsFor[root.ring] || []).concat(root.ring === "main" || root.ring === "apps" ? [["Type", "Search"]] : [])
            delegate: Row {
                required property var modelData
                required property int index
                spacing: 8
                Rectangle {
                    width: Math.max(30, k.implicitWidth + 14); height: 30; radius: 15
                    color: index === 0 ? Theme.accent : Theme.text
                    Text { id: k; anchors.centerIn: parent; text: modelData[0]; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.Bold }
                }
                Text { text: modelData[1]; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter }
            }
        }
    }
}
