// Quick settings (the Mantel overhaul, desk-06 and hand-4; checklist docs/mockups/checklists/mantel-overhaul.md):
// one sheet of Liquid Glass that grows out of the bar (GlassMorph; Firebox shows the windows behind it).
//   The room first: the room chip (Desk ▾) walks into another room from here; the battery with time left; Edit,
//   Settings, Lock, Power as round buttons (a handheld: ✎ Edit, and Game Mode, Settings, Power along the bottom).
//   Controls in sizes on a 4-across grid (quick.js): a wide pill with its state and a › to its list, round ones with a
//   name and state, sliders with their device (Speakers ▾), a big square for what's playing. Every state is read live
//   (red flag 18); a control that can't work here is dimmed and says why (red flag 17); a handheld's power limit and
//   fan only where the device has them.
//   Performance ▾ and All settings along the bottom.
//   ✎ Edit: − on each control, a size grip, Undo, Done, and "Add a control" beside it (Find a control; Connect, Sound
//   and picture, Hearth, From your apps), This room only / Every room, Put back Hearth's set. Each room's set is
//   blocks on the "quick" surface (blocks.js, BlockStore): nothing is written until you change it (red flag 9).
// Opens from the bar's status, the Hearth menu, ☰, or a swipe in from the right edge.
// Controller: D-pad moves, A switches, ◀ ▶ change a slider or the power limit, X its list, B closes. Editing: A next
// size, X take it out, B done.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower
import "quick.js" as Q
import "quick-themes.js" as QT
import "activities.js" as A

PanelWindow {
    id: root
    property bool shown: false
    property bool mouseOn: true          // controller mouse (from hearth-pad)
    property bool nightAvailable: false  // wlsunset installed (labwc), or KWin's own Night Light
    signal mouseToggled(bool enable)
    signal keyboardRequested()
    signal settingsRequested()
    signal pageRequested(string page)    // a page of Hearth Settings
    signal lockRequested()
    signal powerRequested()
    function toggle() { if (shown && !closingNow) close(); else if (!shown) openIt(); }
    // open at Edit, in place in a whole theme (the window has no size until it's shown, so which one it is comes a moment later)
    function editIt() { openIt(); editSoon.restart(); }
    Timer { id: editSoon; interval: 120; onTriggered: if (root.shown) { if (root.themed) root.arranging = true; else if (!root.editing) root.startEdit(); } }
    function openIt() { closingNow = false; shown = true; }
    property bool closingNow: false
    function close() {
        if (!shown || closingNow) return;
        if (editing) finishEdit();
        closingNow = true; menu = ""; morph.close();
    }

    visible: ScreenBack.here && shown
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-quick"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    onShownChanged: if (shown) { closingNow = false; arranging = false; lifted = ""; morph.open(); refresh(); r = 1; c = 0; menu = ""; keysUsed = false; keys.forceActiveFocus(); }   // (also when Pad.qml or the edge swipe set shown)

    // A handheld (hand-4): a tall sheet, ✎ Edit in the header and Game Mode, Settings, Power along the bottom.
    readonly property bool compact: Theme.handheld || (height <= 820 && width <= 1300)

    // ------------------------------------------------------------------ the room's set of controls (quick.js)
    readonly property string room: Activities.current || "default"
    readonly property var roomRec: { void BlockStore.rev; return BlockStore.surface(room, "quick"); }
    readonly property var everyRec: { void BlockStore.rev; return BlockStore.surface("*", "quick"); }
    readonly property var picked: Q.pick(roomRec.blocks, roomRec.own === true, everyRec.blocks, everyRec.own === true, compact)
    property bool editing: false
    property var draft: []                // the set while editing (kept on Done)
    property var past: []                 // Undo, kept until Done
    property string scope: "room"         // where Done keeps it: "room" (This room only) or "every" (Every room)
    property string galleryQuery: ""
    property bool putBack: false          // Put back Hearth's set was pressed (Done removes the room's own set)
    readonly property var setList: editing ? (preview || draft) : picked.list
    // Shown: the device-only ones (power limit, fan) only where the device has them, unless you're editing.
    readonly property var visibleList: setList.filter(it => editing || !Q.info(it.id).device || has(it.id))
    readonly property var placed: Q.place(visibleList)
    // ---- in a whole theme (docs/mockups/whole-themes) it's drawn as that desktop's (QuickThemed.qml); Edit, and a
    // handheld's tall sheet, are Hearth's own in every theme
    readonly property bool themed: Theme.whole && !Rise.on && !editing && !compact && themedLoader.status !== Loader.Error
    readonly property var ownIds: picked.from === "hearth" ? null : visibleList.map(x => x.id)
    // Edit in a whole theme: in place, in that theme's own shapes; what you change there stays in that theme
    property bool arranging: false
    property string lifted: ""             // the button picked up with the keys
    readonly property var themeIds: { const l = (Settings.themeQuick || {})[Settings.theme]; return Array.isArray(l) && l.length ? l.filter(x => typeof x === "string" && (Q.info(x) || QT.EXTRA[x])) : ownIds; }
    readonly property var themeTiles: QT.tiles(Settings.theme, themeIds)
    onThemedChanged: if (!themed) { arranging = false; lifted = ""; }
    function keepTiles(l) { const o = Object.assign({}, Settings.themeQuick || {}); if (l) o[Settings.theme] = l; else delete o[Settings.theme]; Settings.themeQuick = o; }
    function tileOut(id) { if (themeTiles.length < 2) { SettingsNav.toast("One button always stays"); return; } keepTiles(QT.without(themeTiles, id)); if (lifted === id) lifted = ""; }
    function tileTo(id, i) { const l = QT.moved(themeTiles, id, i); if (JSON.stringify(l) !== JSON.stringify(themeTiles)) keepTiles(l); }
    function addTile(item) {
        const p = item ? item.mapToItem(null, 0, 0) : Qt.point(width - 330, height / 2), now = themeTiles;
        const l = Q.CONTROLS.concat(Object.keys(QT.EXTRA).map(k => ({ id: k, name: QT.EXTRA[k].name, icon: QT.EXTRA[k].icon })))
            .filter(g => now.indexOf(g.id) < 0 && ["volume", "brightness", "media"].indexOf(g.id) < 0 && (!Q.info(g.id) || !Q.info(g.id).device || has(g.id)))
            .map(g => ({ label: g.name, icon: g.icon, run: () => keepTiles(QT.withOne(themeTiles, g.id)) }));
        if (!DeskState.popMenu) return;
        const own = Array.isArray((Settings.themeQuick || {})[Settings.theme]);
        DeskState.popMenu.popup(screen, p.x, p.y, { title: "Add a control", above: p.y > height / 2 }, l.concat(own ? [{ separator: true }, { label: "Put back this theme's own", icon: "undo", run: () => keepTiles(null) }] : []));
    }
    function has(id) { return id === "tdp" ? tdp.supported : id === "fan" ? fanKey !== "" : true; }

    function startEdit() {
        draft = picked.list.slice(); past = []; ahead = []; putBack = false; menu = ""; galFocus = false;
        scope = picked.from === "every" ? "every" : "room";
        editing = true; r = 0; c = 0;
        sayBox.reset();
    }
    onEditingChanged: SettingsNav.quickEditor = editing ? root : null
    function change(next) { if (JSON.stringify(next) === JSON.stringify(draft)) return; past = past.concat([draft]); ahead = []; draft = next; putBack = false; }
    property var ahead: []                // Redo
    function undo() { if (!past.length) return; ahead = ahead.concat([draft]); draft = past[past.length - 1]; past = past.slice(0, -1); }
    function redo() { if (!ahead.length) return; past = past.concat([draft]); draft = ahead[ahead.length - 1]; ahead = ahead.slice(0, -1); }

    // ---- Edited as Blocks everywhere (the owner, Dec 22: one edit system): drag a control and the others make room, out
    // of the sheet takes it out, one from the gallery drops where it lands; the grip sizes it as it's dragged; Describe it
    // beside it; the block editor's controller buttons.
    property var ctls: ({})               // control id → its item, while the sheet is up
    property var preview: null            // how it would be, while something's dragged or sized
    property string dragId: ""
    property bool dragNew: false          // from the gallery
    property bool dragOut: false          // let go here: taken out
    property point dragAt: Qt.point(0, 0)
    property string sizeId: ""
    property point sizeFrom: Qt.point(0, 0)
    property string sizeWas: ""
    property string picked2: ""           // the control with the ring
    property bool holding: false          // picked up (A): the D-pad moves it
    property bool galFocus: false         // Y: the gallery has the controller
    property int galAt: 0
    readonly property var galList: { const l = []; for (const g of Q.gallery(galleryQuery)) for (const c of g.items) l.push(c.id); return l; }
    function ctlRect(id) { const it = ctls[id]; if (!it || !it.visible) return null; const p = it.mapToItem(null, 0, 0); return { x: p.x, y: p.y, w: it.width, h: it.height }; }
    function ctlAt(p) {
        for (const c of placed) { const r = ctlRect(c.id); if (r && p.x >= r.x - 5 && p.x < r.x + r.w + 5 && p.y >= r.y - 7 && p.y < r.y + r.h + 7) return { id: c.id, r: r }; }
        return null;
    }
    function dragStart(id, isNew, p) { dragId = id; dragNew = isNew; picked2 = isNew ? "" : id; menu = ""; dragTo(p); }
    function dragTo(p) {
        dragAt = p;
        const q = panel.mapFromItem(null, p.x, p.y), inside = q.x > -30 && q.y > -30 && q.x < panel.width + 30 && q.y < panel.height + 30;
        dragOut = !inside && !dragNew;
        if (!inside) { preview = null; return; }
        const base = preview || draft, over = ctlAt(p);
        if (!over) { if (!base.some(x => x.id === dragId)) preview = Q.add(base, dragId); return; }
        if (over.id === dragId) { if (!preview) preview = base.slice(); return; }
        // one across the whole sheet: above or below it; the rest: before or after
        const wide = over.r.w > panel.width * 0.7, after = wide ? p.y > over.r.y + over.r.h / 2 : p.x > over.r.x + over.r.w / 2;
        preview = Q.moveBeside(base, dragId, over.id, after);
    }
    function dragEnd() {
        const id = dragId, next = preview, out = dragOut;
        dragCancel();
        if (!id) return;
        if (out) { change(Q.remove(draft, id)); SettingsNav.toast(Q.info(id).name + " taken out · Undo brings it back"); }
        else if (next) { change(next); picked2 = id; }
    }
    function dragCancel() { dragId = ""; dragNew = false; dragOut = false; preview = null; sizeId = ""; }
    function sizeStart(id, p) { sizeId = id; sizeFrom = p; picked2 = id; sizeWas = Q.shapeOf(id, (draft.find(x => x.id === id) || {}).shape); }
    function sizeTo(p) {
        const s = Q.SHAPES[sizeWas], cell = (body.width - 30) / 4 + 10;
        preview = Q.setShape(draft, sizeId, Q.nearestShape(sizeId, s[0] + (p.x - sizeFrom.x) / cell, s[1] + (p.y - sizeFrom.y) / 74));
    }
    function sizeEnd() { const next = preview; dragCancel(); if (next) change(next); }
    function sizeBy(id, dir) {
        const it = draft.find(x => x.id === id); if (!it) return;
        const z = Q.stepShape(id, it.shape, dir);
        if (z === it.shape) SettingsNav.toast(Q.info(id).name + (dir < 0 ? " is as small as it goes" : " is as big as it goes")); else change(Q.setShape(draft, id, z));
    }
    // one place earlier or later, or a row up or down, in the order they're in
    function stepBy(id, dx, dy) {
        const i = draft.findIndex(x => x.id === id); if (i < 0) return;
        let j = i + dx;
        if (dy) {
            const me = placed.find(p => p.id === id), rows = placed.filter(p => dy < 0 ? p.y < me.y : p.y > me.y);
            if (!rows.length) return;
            const y = dy < 0 ? Math.max(...rows.map(p => p.y)) : Math.min(...rows.map(p => p.y)), l = rows.filter(p => p.y === y);
            const to = l.reduce((a, b) => Math.abs(b.x - me.x) < Math.abs(a.x - me.x) ? b : a);
            j = draft.findIndex(x => x.id === to.id);
        }
        if (j < 0 || j >= draft.length) return;
        change(Q.move(draft, id, j));
        Qt.callLater(() => focusOn(id));
    }
    function focusOn(id) { for (let i = 0; i < navRows.length; i++) { const j = navRows[i].indexOf(id); if (j >= 0) { r = i; c = j; return; } } }
    function takeOut(id) { if (Q.info(id)) { change(Q.remove(draft, id)); holding = false; } }
    function applySay(list) { const s = Q.applySay(draft, list); change(s.list); sayBox.did = s.did.length ? s.did.join(" · ") + "." : "Nothing needed changing."; }
    function describe() { if (!shown) openIt(); if (!editing) startEdit(); Qt.callLater(sayBox.focusIt); }
    // the controller while editing (Pad.qml), as the block editor has it: A picks up and puts down (on a button: presses
    // it), the D-pad moves, LB and RB size, X takes out, Y the gallery, View undo (held: redo), B done
    property double viewDown: 0
    Timer { id: viewHold; interval: 600; onTriggered: { root.viewDown = 0; root.redo(); } }
    function pad(b, down) {
        if (b === "view" || b === "select" || b === "back") {
            if (down) { viewDown = Date.now(); viewHold.restart(); } else if (viewDown) { viewHold.stop(); viewDown = 0; undo(); }
            return;
        }
        if (!down) return;
        keysUsed = true;
        const d = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] }[b];
        if (menu !== "") { if (b === "b") menu = ""; else menuList.handle({ up: Qt.Key_Up, down: Qt.Key_Down, a: Qt.Key_Return }[b] || 0); return; }
        if (galFocus) {
            if (d) galAt = Math.max(0, Math.min(galList.length - 1, galAt + d[0] + d[1] * 6));
            else if (b === "a" && galList[galAt]) { const id = galList[galAt]; change(Q.has(draft, id) ? Q.remove(draft, id) : Q.add(draft, id)); }
            else if (b === "b" || b === "y") galFocus = false;
            return;
        }
        const on = Q.info(at_) ? at_ : "";
        if (d) { if (holding && on) stepBy(on, d[0], d[1]); else move(d[1], d[0]); }
        else if (b === "a") { if (on) { holding = !holding; picked2 = on; } else activate(at_); }
        else if (b === "lb" || b === "rb") { if (on) sizeBy(on, b === "rb" ? 1 : -1); }
        else if (b === "x") takeOut(on);
        else if (b === "y") { galFocus = true; holding = false; }
        else if (b === "b") { if (holding) holding = false; else finishEdit(); }
    }
    function finishEdit() {
        if (!editing) return;
        editing = false; holding = false; galFocus = false; picked2 = ""; dragCancel();
        if (!past.length && !putBack) return;           // nothing changed: nothing is written
        const where = scope === "every" ? "*" : room;
        if (putBack) BlockStore.keep(where, "quick", [], { own: false });
        else BlockStore.keep(where, "quick", Q.toBlocks(draft), { own: true });
        if (scope === "every" && roomRec.own === true && !putBack) BlockStore.keep(room, "quick", [], { own: false });   // Every room: this room follows it again
        SettingsNav.toast(putBack ? "Quick settings: Hearth's set is back" : scope === "every" ? "Quick settings kept for every room" : "Quick settings kept for " + Activities.name);
    }
    function putBackHearth() { past = past.concat([draft]); ahead = []; draft = Q.defaults(compact); putBack = true; }

    // ------------------------------------------------------------------ state read from the system (live)
    PwObjectTracker { objects: [Pipewire.defaultAudioSink, Pipewire.defaultAudioSource].filter(n => !!n) }
    readonly property var audio: Pipewire.defaultAudioSink ? Pipewire.defaultAudioSink.audio : null
    readonly property var micAudio: Pipewire.defaultAudioSource ? Pipewire.defaultAudioSource.audio : null
    readonly property var sinks: (Pipewire.nodes ? Pipewire.nodes.values : []).filter(n => n && n.isSink && !n.isStream && n.audio)
    function sinkName(n) { return !n ? "No speakers" : (n.nickname || n.description || n.name || "Speakers"); }
    property int brightness: -1          // percent; -1 = no backlight
    property bool wifiOn: false
    property bool wifiKnown: false
    property string wifiSsid: ""
    property string profile: ""          // power-saver | balanced | performance; "" = not available
    property var tdp: ({ supported: false })
    property string fanKey: ""           // Handheld Daemon's fan switch (tdp.<plugin>.fan_full_speed), "" without one
    property bool fanFull: false
    property bool flight: false
    property string vpnName: ""
    property bool hotspotOn: false
    property int printers: -1
    property int linkOnline: -1           // -1: Hearth Link isn't answering
    property bool btPresent: false
    property bool btPowered: false
    property var btConnected: []
    function refresh() { for (const p of [brightRead, netRead, ppdRead, btRead, linkRead, hhdRead, prRead]) p.running = true; }
    function helper(name) { return decodeURIComponent(Qt.resolvedUrl(name).toString().replace(/^file:\/\//, "")); }
    function run(cmd) { Quickshell.execDetached(cmd); }
    Process {
        id: netRead   // Wi-Fi on, its network, flight mode, a VPN, the hotspot (NetworkManager)
        command: ["sh", "-c", "command -v nmcli >/dev/null || exit 3; nmcli -t radio all; echo ---; nmcli -t -f NAME,TYPE connection show --active"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("---"), radio = (parts[0] || "").trim().split(":");
                root.wifiKnown = radio.length >= 2;
                root.wifiOn = radio[1] === "enabled";
                root.flight = root.wifiKnown && radio[1] !== "enabled" && radio[3] !== "enabled";
                const act = (parts[1] || "").split("\n").map(l => l.trim()).filter(l => !!l).map(l => { const i = l.lastIndexOf(":"); return { name: l.slice(0, i), type: l.slice(i + 1) }; });
                const w = act.find(a => a.type === "802-11-wireless" && !/hotspot/i.test(a.name));
                root.wifiSsid = w ? w.name : "";
                const v = act.find(a => a.type === "vpn" || a.type === "wireguard");
                root.vpnName = v ? v.name : "";
                root.hotspotOn = act.some(a => a.type === "802-11-wireless" && /hotspot/i.test(a.name));
            }
        }
        onExited: code => { if (code !== 0) root.wifiKnown = false; }
    }
    Process {
        id: linkRead
        command: ["python3", root.helper("hearth-link-settings"), "status"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); root.linkOnline = r.error ? -1 : (r.peers || []).filter(p => p && p.online).length; }
                catch (e) { root.linkOnline = -1; }
            }
        }
    }
    Process {
        id: btRead
        command: ["sh", "-c", "command -v bluetoothctl >/dev/null || exit 3; bluetoothctl --timeout 3 show 2>/dev/null | grep -E '^Controller|Powered:'; echo ---; bluetoothctl --timeout 3 devices Connected 2>/dev/null"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("---");
                root.btPresent = /Controller/.test(parts[0] || "");
                root.btPowered = /Powered:\s*yes/.test(parts[0] || "");
                root.btConnected = (parts[1] || "").split("\n").map(l => l.match(/^Device\s+\S+\s+(.+)$/)).filter(Boolean).map(m => m[1].trim());
            }
        }
    }
    function setBt(on) { btPowered = on; btSet.command = ["bluetoothctl", "power", on ? "on" : "off"]; btSet.running = true; }
    Process { id: btSet; onExited: btRead.running = true }
    Process {
        id: brightRead
        command: ["brightnessctl", "-m", "-c", "backlight"]
        stdout: StdioCollector { onStreamFinished: { const f = text.trim().split(","); root.brightness = f.length >= 4 ? parseInt(f[3]) : -1; } }
        onExited: code => { if (code !== 0) root.brightness = -1; }
    }
    Process {
        id: ppdRead   // the power mode and the power limit (hearth-power: SteamOS Manager, Handheld Daemon, …)
        command: ["python3", root.helper("hearth-power"), "status"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const r = JSON.parse(text.trim().split("\n").pop());
                    root.profile = r.mode && r.mode.supported ? r.mode.active : "";
                    root.tdp = r.tdp && r.tdp.supported ? r.tdp : { supported: false };
                } catch (e) { root.profile = ""; root.tdp = { supported: false }; }
            }
        }
    }
    Process {
        id: hhdRead   // the fan (Handheld Daemon's "Fan at full speed"), only where the device has one
        command: ["python3", root.helper("hearth-hhd"), "status"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const r = JSON.parse(text.trim().split("\n").pop() || "{}");
                    const f = (r.controls || []).find(x => x.group === "fan" && x.kind === "bool");
                    root.fanKey = f ? f.key : ""; root.fanFull = !!f && f.value === true;
                } catch (e) { root.fanKey = ""; }
            }
        }
        onExited: code => { if (code !== 0) root.fanKey = ""; }
    }
    Process {
        id: prRead   // printers (CUPS), for Printer camera
        command: ["sh", "-c", "command -v lpstat >/dev/null || exit 3; lpstat -e 2>/dev/null | wc -l"]
        stdout: StdioCollector { onStreamFinished: root.printers = parseInt(text.trim()) || 0 }
        onExited: code => { if (code !== 0) root.printers = -1; }
    }
    readonly property var battDev: UPower.displayDevice
    readonly property bool hasBatt: !!battDev && battDev.isLaptopBattery
    readonly property string battLine: {
        if (!hasBatt) return "";
        const pct = Math.round(battDev.percentage * 100) + " %";
        if (battDev.state === UPowerDeviceState.Charging) return pct + " · charging";
        return pct + (battDev.timeToEmpty > 0 ? " · " + Q.hm(battDev.timeToEmpty) : "");
    }
    function setBrightness(p) { brightness = Math.max(1, Math.min(100, p)); run(["brightnessctl", "-q", "-c", "backlight", "set", brightness + "%"]); }
    function setVolume(v) { if (audio) { audio.muted = false; audio.volume = Math.max(0, Math.min(Buttons.maxVolume, v)); } }
    function setProfile(p) { profile = p; run(["python3", helper("hearth-power"), "mode", p]); }
    function setTdp(w) {
        if (!tdp.supported) return;
        const v = Math.max(tdp.min, Math.min(tdp.max, w));
        tdp = Object.assign({}, tdp, { watts: v });
        tdpSet.command = ["python3", helper("hearth-power"), "tdp", String(v)]; tdpSet.restart();
    }
    Timer { id: tdpSet; interval: 350; property var command: []; onTriggered: root.run(command) }   // one change after the presses stop
    function setFan(full) { fanFull = full; run(["python3", helper("hearth-hhd"), "set", fanKey, full ? "true" : "false"]); }
    function setWifi(on) { wifiOn = on; run(["nmcli", "radio", "wifi", on ? "on" : "off"]); }
    function setFlight(on) {
        flight = on;
        run(["sh", "-c", on ? "nmcli radio all off; bluetoothctl power off" : "nmcli radio all on"]);
        flightRead.restart();
    }
    Timer { id: flightRead; interval: 1200; onTriggered: { netRead.running = true; btRead.running = true; } }
    // Media: what's playing (QuickMedia.qml: MPRIS; nothing when nothing plays)
    readonly property bool mediaOn: !!mediaCard && mediaCard.has
    property var mediaCard: null
    // Timer (a control of its own: counts down five minutes, a notification at the end)
    property double timerEnd: 0
    property int timerLeft: 0
    readonly property var sharedTimer: QtObject {     // (the bar of the new Hearth look and the Android style shows it, RiseBar.qml)
        property double held: 0
        readonly property bool running: root.timerEnd > 0
        readonly property double endsAt: root.timerEnd
        readonly property double left: held
        function add(ms) { if (running) root.timerEnd += ms; else held += ms; }
        function toggle() { if (running) { held = Math.max(0, root.timerEnd - Date.now()); root.timerEnd = 0; Rise.timer = root.sharedTimer; } else if (held > 0) root.timerEnd = Date.now() + held; }
        function stop() { held = 0; root.timerEnd = 0; Rise.timer = null; }
    }
    onTimerEndChanged: if (timerEnd > 0) Rise.timer = sharedTimer; else if (Rise.timer === sharedTimer) Rise.timer = null
    Timer {
        interval: 1000; repeat: true; running: root.timerEnd > 0
        onTriggered: {
            root.timerLeft = Math.max(0, Math.round((root.timerEnd - Date.now()) / 1000));
            if (root.timerLeft === 0) { root.timerEnd = 0; root.run(["notify-send", "-a", "Timer", "Time's up", "Your timer is done"]); }
        }
    }
    function app(id) { return AppEntries.byId(id) || AppEntries.byId(id + ".desktop"); }

    // What each control says (name, state, lit, can it work here and why not).
    function stateOf(id) {
        const room = Activities.name || "Desk";
        switch (id) {
        case "wifi": return !wifiKnown ? { d: "Not available", why: "No Wi-Fi here" } : { d: wifiOn ? (wifiSsid || "On") : "Off", lit: wifiOn };
        case "bluetooth": return !btPresent ? { d: "No adapter", why: "This PC has no Bluetooth" } : { d: !btPowered ? "Off" : btConnected.length ? btConnected.join(", ") : "On", lit: btPowered };
        case "link": return { d: linkOnline < 0 ? "Not running" : linkOnline === 1 ? "1 PC on" : linkOnline + " PCs on", lit: linkOnline > 0 };
        case "hotspot": return !wifiKnown ? { d: "Not available", why: "No Wi-Fi here" } : { d: hotspotOn ? "On" : "Off", lit: hotspotOn };
        case "vpn": return !wifiKnown ? { d: "Not available", why: "NetworkManager isn't running" } : { d: vpnName || "Off", lit: vpnName !== "" };
        case "flight": return !wifiKnown ? { d: "Not available", why: "No radios to turn off" } : { d: flight ? "On" : "Off", lit: flight };
        case "volume": return !audio ? { d: "No sound", why: "No speakers found" } : { d: audio.muted ? "Muted" : Math.round(audio.volume * 100) + " %", lit: !audio.muted };
        case "mic": return !micAudio ? { d: "No microphone", why: "No microphone found" } : { d: micAudio.muted ? "Muted" : "On", lit: !micAudio.muted };
        case "brightness": return brightness < 0 ? { d: "Not here", why: "This screen's brightness is set on the screen itself" } : { d: brightness + " %", lit: true };
        case "night": return !nightAvailable ? { d: "Not installed", why: "Night light isn't installed" } : { d: Settings.nightLight ? (Settings.nightMode === "always" ? "On" : Q.fromTime(Settings.nightFrom) || "On") : "Off", lit: Settings.nightLight };
        case "screens": return { d: Quickshell.screens.length === 1 ? "1 screen" : Quickshell.screens.length + " screens" };
        case "dark": return { d: Settings.sunset ? "Auto" : Theme.dark ? "On" : "Off", lit: Theme.dark };
        case "capture": return { d: "Super+Shift+S" };
        case "media": return { d: mediaOn ? "Playing" : "Nothing playing", lit: mediaOn };
        case "rooms": return { d: room, lit: true };
        case "gamemode": return Settings.gameModeOff ? { d: "Off on this PC", why: "Game Mode is off on this PC (Settings › Gaming)" } : { d: "one press" };
        case "remote": return { d: linkOnline > 0 ? linkOnline + " to play on" : "Your PCs" };
        case "helper": return app("hearth-helper") ? { d: "Ask it" } : { d: "Not installed", why: "Get Hearth Helper in the Hearth Store" };
        case "editdesk": return SettingsNav.blocks ? { d: room + "'s blocks" } : { d: "Not ready", why: "The desktop's blocks didn't load" };
        case "performance": return profile === "" ? { d: "Not here", why: "This PC has no power modes" } : { d: A.POWER_WORDS[profile] || profile, lit: profile === "performance" };
        case "quiet": return { d: room + ": " + (DeskState.dnd ? "nobody" : SettingsNav.roomReach === "family" ? "family" : SettingsNav.roomReach === "none" ? "nobody" : "everyone"), lit: DeskState.dnd };
        case "mouse": return { d: mouseOn ? "on" : "off", lit: mouseOn };
        case "keyboard": return { d: "on-screen" };
        case "tdp": return !tdp.supported ? { d: "Not on this PC", why: "This PC's power limit can't be set" } : { d: tdp.watts + " W" };
        case "fan": return fanKey === "" ? { d: "Not on this PC", why: "This PC's fan can't be set" } : { d: fanFull ? "Full" : "Auto", lit: fanFull };
        case "music": return !app("hearth-player") ? { d: "Not installed", why: "Get Hearth Music in the Hearth Store" } : { d: mediaOn ? "Playing" : "Play your list" };
        case "homeserver": return { d: "Your server" };
        case "printercam": return printers < 0 ? { d: "No printing", why: "Printing (CUPS) isn't installed" } : { d: printers === 1 ? "1 printer" : printers + " printers" };
        case "clipboard": return Settings.clipboardHistory ? { d: "" } : { d: "Off", why: "Clipboard history is off (Settings › System › Clipboard)" };
        case "timer": return { d: timerEnd > 0 ? Math.floor(timerLeft / 60) + ":" + String(timerLeft % 60).padStart(2, "0") : "5 min", lit: timerEnd > 0 };
        }
        return { d: "" };
    }

    function list(id) {   // its list: the Settings page (› on a pill, X on the controller)
        const c = Q.info(id);
        if (!c || !c.list) return;
        if (id === "rooms") SettingsNav.roomsAt = Activities.current;
        close(); root.pageRequested(c.list);
    }
    function activate(id) {
        if (editing) { if (Q.info(id)) picked2 = id; else header(id); return; }
        if (arranging && id !== "edit" && id !== "addone") { if (themeTiles.indexOf(id) >= 0) lifted = lifted === id ? "" : id; return; }
        if (id === "addone") { addTile(null); return; }
        const s = stateOf(id);
        if (s.why) { SettingsNav.toast(s.why); return; }
        switch (id) {
        case "wifi": setWifi(!wifiOn); break;
        case "bluetooth": setBt(!btPowered); break;
        case "link": case "hotspot": case "vpn": case "screens": case "homeserver": case "printercam": list(id); break;
        case "flight": setFlight(!flight); break;
        case "volume": if (audio) audio.muted = !audio.muted; break;
        case "mic": if (micAudio) micAudio.muted = !micAudio.muted; break;
        case "brightness": break;
        case "night": Settings.nightLight = !Settings.nightLight; break;
        case "dark": {
            const wasAuto = Settings.sunset;
            Settings.sunset = false;
            Settings.mode = Theme.dark ? "light" : "dark";
            if (wasAuto) SettingsNav.toast("Auto light and dark is off now: Settings › Appearance › Mode turns it back on");
            break;
        }
        case "capture": close(); run(["sh", "-c", "sleep 0.4; sh \"${NIMBUS_SHARE:-/usr/local/share/nimbus}/desktop/open.sh\" capture"]); break;
        case "media": if (mediaCard) mediaCard.toggle(); break;
        case "rooms": close(); Activities.openSwitcher(); break;
        case "gamemode": run(["nimbus-mode", "game"]); break;
        case "remote": list("remote"); break;
        case "helper": { const e = app("hearth-helper"); close(); if (e) e.execute(); break; }
        case "editdesk": close(); SettingsNav.blocks.startEdit("", ""); break;
        case "performance": setProfile(A.POWER[(A.POWER.indexOf(profile) + 1) % A.POWER.length]); break;
        case "quiet": DeskState.setDnd(!DeskState.dnd); break;
        case "mouse": root.mouseToggled(!root.mouseOn); break;
        case "keyboard": close(); root.keyboardRequested(); break;
        case "tdp": list("tdp"); break;
        case "fan": setFan(!fanFull); break;
        case "music": { if (mediaCard && mediaCard.has) mediaCard.toggle(); else { const e = app("hearth-player"); close(); if (e) e.execute(); } break; }
        case "timer": if (timerEnd > 0) timerEnd = 0; else { timerEnd = Date.now() + 300000; timerLeft = 300; } break;
        default: header(id);
        }
    }
    function header(id) {
        switch (id) {
        case "roomchip": menu = menu === "rooms" ? "" : "rooms"; break;
        case "edit": if (themed) { arranging = !arranging; lifted = ""; } else if (editing) finishEdit(); else startEdit(); break;
        case "undo": undo(); break;
        case "redo": redo(); break;
        case "settings": case "allsettings": close(); root.settingsRequested(); break;
        case "lock": close(); root.lockRequested(); break;
        case "power": close(); root.powerRequested(); break;
        case "access": close(); root.pageRequested("accessibility"); break;
        case "printers": close(); root.pageRequested("printers"); break;
        case "clipboard": close(); SettingsNav.clipShown = true; break;
        case "gmbig": if (!Settings.gameModeOff) run(["nimbus-mode", "game"]); else SettingsNav.toast("Game Mode is off on this PC (Settings › Gaming)"); break;
        case "perf": if (profile === "") SettingsNav.toast("This PC has no power modes"); else menu = menu === "perf" ? "" : "perf"; break;
        case "speakers": menu = menu === "speakers" ? "" : "speakers"; break;
        }
    }
    function adjust(id, d) {
        switch (id) {
        case "volume": setVolume((audio ? audio.volume : 0) + d * 0.05); return true;
        case "brightness": if (brightness >= 0) setBrightness(brightness + d * 5); return true;
        case "tdp": if (tdp.supported) setTdp(tdp.watts + d); return true;
        case "fan": if (fanKey) setFan(d > 0); return true;
        }
        return false;
    }

    // ------------------------------------------------------------------ controller / keyboard
    property string menu: ""              // an open drop-down: "rooms" | "perf" | "speakers"
    readonly property var headRow: editing ? ["roomchip", "undo", "redo", "edit"] : compact ? ["roomchip", "edit"] : ["roomchip", "edit", "settings", "lock", "power"]
    readonly property var footRow: editing ? [] : compact ? ["gmbig", "settings", "power"] : (profile !== "" ? ["perf", "allsettings"] : ["allsettings"])
    readonly property var navRows: {
        if (themed) return QT.rows(Settings.theme, themeIds, mediaOn, arranging);
        const g = [headRow].concat(Q.rows(placed));
        if (!compact && !editing && setList.some(x => x.id === "volume") && sinks.length > 1) {
            for (const row of g) if (row.length === 1 && row[0] === "volume") row.push("speakers");
        }
        if (footRow.length) g.push(footRow);
        return g;
    }
    property int r: 1
    property int c: 0
    property bool keysUsed: false          // the focus ring shows once the keys or the controller move it
    readonly property bool ringOn: keysUsed || SettingsNav.input === "pad"
    readonly property string current: !ringOn ? "" : (navRows[Math.min(r, navRows.length - 1)] || [])[c] || ""
    readonly property string at_: (navRows[Math.min(r, navRows.length - 1)] || [])[c] || ""
    function move(dr, dc) {
        keysUsed = true;
        if (dr) { r = Math.max(0, Math.min(navRows.length - 1, r + dr)); c = Math.min(c, navRows[r].length - 1); }
        else if (!editing && adjust(at_, dc)) return;
        else c = Math.max(0, Math.min(navRows[r].length - 1, c + dc));
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => {
            if (!root.keysUsed && [Qt.Key_Up, Qt.Key_Down, Qt.Key_Left, Qt.Key_Right, Qt.Key_Tab].indexOf(event.key) >= 0) { root.keysUsed = true; event.accepted = true; return; }   // the first press shows where you are
            if (root.menu !== "") {
                if (event.key === Qt.Key_Escape) root.menu = "";
                else if (menuList.handle(event.key)) {}
                else return;
                event.accepted = true;
                return;
            }
            if (root.editing) {   // as the block editor: Enter picks up and puts down, Shift and an arrow sizes
                const id = Q.info(root.at_) ? root.at_ : "", k = event.key, shift = (event.modifiers & Qt.ShiftModifier) !== 0;
                const d = { [Qt.Key_Up]: [0, -1], [Qt.Key_Down]: [0, 1], [Qt.Key_Left]: [-1, 0], [Qt.Key_Right]: [1, 0] }[k];
                event.accepted = true;
                if (d && id && shift) { root.sizeBy(id, d[0] + d[1]); return; }
                if (d && id && root.holding) { root.stepBy(id, d[0], d[1]); return; }
                if (id && (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space)) { root.holding = !root.holding; root.picked2 = id; return; }
                if (k === Qt.Key_Escape && root.holding) { root.holding = false; return; }
                if (k === Qt.Key_Z && shift && (event.modifiers & Qt.ControlModifier) || k === Qt.Key_Y && (event.modifiers & Qt.ControlModifier)) { root.redo(); return; }
            }
            if (root.arranging && root.lifted !== "") {   // picked up: the arrows move it, and the ring goes with it
                const s = { [Qt.Key_Up]: -QT.setOf(Settings.theme).cols, [Qt.Key_Down]: QT.setOf(Settings.theme).cols, [Qt.Key_Left]: -1, [Qt.Key_Right]: 1 }[event.key];
                if (s) {
                    const id = root.lifted, l = root.themeTiles;
                    root.tileTo(id, Math.max(0, Math.min(l.length - 1, l.indexOf(id) + s)));
                    const nr = root.navRows.findIndex(x => x.indexOf(id) >= 0);
                    if (nr >= 0) { root.r = nr; root.c = root.navRows[nr].indexOf(id); }
                    event.accepted = true; return;
                }
            }
            switch (event.key) {
            case Qt.Key_Up: root.move(-1, 0); break;
            case Qt.Key_Down: root.move(1, 0); break;
            case Qt.Key_Left: root.move(0, -1); break;
            case Qt.Key_Right: root.move(0, 1); break;
            case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: root.activate(root.at_); break;
            case Qt.Key_Escape: if (root.lifted !== "") root.lifted = ""; else if (root.arranging) root.arranging = false; else if (root.editing) root.finishEdit(); else root.close(); break;
            case Qt.Key_Menu: case Qt.Key_Delete:
                if (root.arranging) { if (root.themeTiles.indexOf(root.at_) >= 0) root.tileOut(root.at_); }
                else if (root.editing) root.takeOut(root.at_);
                else if (root.at_ === "volume") root.header("speakers");
                else root.list(root.at_);
                break;
            case Qt.Key_Z: if (event.modifiers & Qt.ControlModifier) root.undo(); else return; break;
            default: return;
            }
            event.accepted = true;
        }
    }

    // ------------------------------------------------------------------ look
    MouseArea { anchors.fill: parent; onClicked: root.close() }

    // Glass (board 3, kept in the overhaul): your newest notifications as glass cards stacked above the panel: the app,
    // when, the words. Only when there's room above it (not on a handheld's tall sheet); they're the notification
    // history (DeskState), shown, not changed.
    Column {
        id: notes
        visible: !root.editing && !root.compact && Theme.liquid && panel.fromBottom && cardsRep.count > 0 && panel.y - implicitHeight - 12 > panel.topY
        x: panel.x; width: panel.width
        y: panel.y - implicitHeight - 12
        spacing: 12
        Repeater {
            id: cardsRep
            model: DeskState.history.slice(0, 2).reverse()   // the newest next to the panel
            delegate: Item {
                required property var modelData
                width: notes.width
                height: cardRow.implicitHeight + 32
                Loader { anchors.fill: parent; source: "Frame.qml"; onLoaded: { item.solid = true; item.firebox = Qt.binding(() => DeskState.firebox); item.rad = 28; } }   // by file name: a broken Frame can't stop quick settings
                RowLayout {
                    id: cardRow
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 20; rightMargin: 20 }
                    spacing: 14
                    AppIcon { size: 34; icon: modelData.icon || ""; appId: modelData.entry || "" }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            spacing: 8
                            Text { text: modelData.app || "Notification"; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.maximumWidth: notes.width - 160 }
                            Text { text: root.ago(modelData.time); color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                        }
                        Text { Layout.fillWidth: true; text: [modelData.summary, modelData.body].filter(x => !!x).join(". "); color: Theme.text; opacity: 0.9; font.family: Theme.font; font.pixelSize: 13; elide: Text.ElideRight; maximumLineCount: 2; wrapMode: Text.Wrap; textFormat: Text.PlainText }
                    }
                }
            }
        }
    }
    function ago(t) {
        const ms = t ? new Date(t).getTime() : 0;
        if (!ms) return "";
        const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
        return m < 1 ? "now" : m < 60 ? m + " min" : m < 1440 ? Math.round(m / 60) + " h" : Math.round(m / 1440) + " d";
    }

    // "Add a control" (editing), Describe it on top: beside the sheet; over its lower part only where there's no room beside it.
    Item {
        id: gallery
        visible: root.editing && root.shown
        readonly property bool beside: root.width - panel.width - 64 >= 420
        readonly property int most: root.height - (hints.visible ? 104 : 32) - (DeskState.barEdge === "bottom" && !root.compact ? DeskState.bottomInset : 0)
        width: beside ? Math.min(600, root.width - panel.width - 64) : panel.width
        height: beside ? Math.min(most, gcol.implicitHeight + 44) : Math.min(panel.height * 0.5, gcol.implicitHeight + 44)
        x: beside ? (panel.fromLeft ? panel.x + panel.width + 32 : panel.x - width - 32) : panel.x
        y: beside ? Math.max(16, Math.min(panel.y, 16 + most - height)) : panel.y + panel.height - height
        z: 2
        MouseArea { anchors.fill: parent }
        Loader { anchors.fill: parent; source: "Frame.qml"; onLoaded: { item.solid = true; item.firebox = Qt.binding(() => DeskState.firebox); item.rad = 32; } }   // Glass when Glass is on, the look's panel otherwise
        Flickable {
            anchors { fill: parent; margins: 22 }
            contentHeight: gcol.implicitHeight
            clip: true
            ColumnLayout {
                id: gcol
                width: parent.width
                spacing: 12
                RowLayout {
                    Layout.fillWidth: true
                    Text { text: "Add a control"; color: Theme.text; font.family: Theme.font; font.pixelSize: 22; font.weight: Font.Bold }
                    Item { Layout.fillWidth: true }
                    Text { text: "press one, or drag it over"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                }
                SayBox {
                    id: sayBox
                    onEscaped: keys.forceActiveFocus()
                    Layout.fillWidth: true
                    hint: "“add the VPN and take out night light” · “volume at the top”"
                    context: () => Q.sayContext(root.draft)
                    onChanges: list => root.applySay(list)
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 44; radius: 22
                    color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
                    Icon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "search"; size: 16; color: Theme.muted }
                    TextInput {
                        id: find
                        anchors { left: parent.left; right: parent.right; leftMargin: 42; rightMargin: 16; verticalCenter: parent.verticalCenter }
                        color: Theme.text; font.family: Theme.font; font.pixelSize: 15
                        onTextChanged: root.galleryQuery = text
                    }
                    Text { visible: !find.text; anchors { left: parent.left; leftMargin: 42; verticalCenter: parent.verticalCenter } text: "Find a control"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
                }
                Repeater {
                    model: Q.gallery(root.galleryQuery)
                    delegate: ColumnLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 8
                        Text { text: modelData.name.toUpperCase(); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.3 }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: 6
                            rowSpacing: 10; columnSpacing: 6
                            Repeater {
                                model: modelData.items
                                delegate: Item {
                                    id: gi
                                    required property var modelData
                                    readonly property bool inSet: root.draft.some(x => x.id === modelData.id)
                                    Layout.fillWidth: true
                                    implicitHeight: 92
                                    opacity: gi.inSet ? 0.45 : 1
                                    Accessible.role: Accessible.Button
                                    Accessible.name: modelData.name + (gi.inSet ? ", already in quick settings" : ", add it")
                                    Rectangle {
                                        id: gb
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        width: 56; height: 56; radius: 28
                                        readonly property bool foc: root.galFocus && root.galList[root.galAt] === gi.modelData.id
                                        color: gma.containsMouse || foc ? Theme.tileOver : Theme.tile
                                        border.width: foc ? 3 : 1; border.color: foc ? Theme.text : Theme.tileEdge
                                        transform: GelPress { pressed: gma.pressed; item: gb }
                                        Icon { anchors.centerIn: parent; name: gi.modelData.icon; size: 24; color: Theme.text }
                                        Rectangle {   // already in: a tick
                                            visible: gi.inSet
                                            anchors { right: parent.right; top: parent.top; margins: -4 }
                                            width: 20; height: 20; radius: 10; color: Theme.accent
                                            Icon { anchors.centerIn: parent; name: "check"; size: 12; color: Theme.accentInk }
                                        }
                                    }
                                    Text { anchors { top: gb.bottom; topMargin: 6; horizontalCenter: parent.horizontalCenter } width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: gi.modelData.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                                    MouseArea {
                                        id: gma
                                        anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                        property bool hand: false      // (a finger scrolls the list; a mouse drags one over)
                                        preventStealing: !hand
                                        property point at: Qt.point(0, 0)
                                        property bool moved: false
                                        onPressed: m => { hand = m.source !== Qt.MouseEventNotSynthesized; at = Qt.point(m.x, m.y); moved = false; }
                                        onPositionChanged: m => {
                                            if (!pressed || gi.inSet && !moved) return;
                                            const p = mapToItem(null, m.x, m.y);
                                            if (!moved && Math.hypot(m.x - at.x, m.y - at.y) > 8) { moved = true; root.dragStart(gi.modelData.id, true, p); }
                                            else if (moved) root.dragTo(p);
                                        }
                                        onReleased: if (moved) root.dragEnd()
                                        onCanceled: root.dragCancel()
                                        onClicked: if (!moved) root.change(gi.inSet ? Q.remove(root.draft, gi.modelData.id) : Q.add(root.draft, gi.modelData.id))
                                    }
                                }
                            }
                        }
                    }
                }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.tileEdge }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Repeater {
                        model: [{ id: "room", t: "This room only" }, { id: "every", t: "Every room" }]
                        delegate: Rectangle {
                            required property var modelData
                            readonly property bool picked: root.scope === modelData.id
                            implicitWidth: stx.implicitWidth + 28; implicitHeight: 36; radius: 18
                            color: picked ? "#ffffff" : Theme.tile
                            border.width: 1; border.color: Theme.tileEdge
                            Text { id: stx; anchors.centerIn: parent; text: modelData.t; color: parent.picked ? "#1b1530" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: parent.picked ? Font.DemiBold : Font.Normal }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { root.scope = modelData.id; if (root.past.length === 0) root.past = [root.draft]; } }
                        }
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        text: "Put back Hearth's set"; color: Theme.text; opacity: pbm.containsMouse ? 1 : 0.8; font.family: Theme.font; font.pixelSize: 13; font.underline: pbm.containsMouse
                        MouseArea { id: pbm; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.putBackHearth() }
                    }
                }
            }
        }
    }

    Loader {
        id: themedLoader
        anchors.fill: parent
        active: Theme.whole && root.shown
        visible: root.themed && !root.closingNow
        source: "QuickThemed.qml"
        onLoaded: item.q = root
    }

    Item {
        id: panel
        visible: !root.themed
        // Next to the main bar, wherever it is: from the bottom right over a bottom bar, the top right under a top bar,
        // beside a left or right one. A handheld: a tall sheet down the right side.
        readonly property bool fromLeft: DeskState.barEdge === "left" && !DeskState.classicBar
        readonly property bool fromBottom: DeskState.barEdge === "bottom" && !DeskState.classicBar
        readonly property int topY: DeskState.topInset > 0 ? DeskState.topInset + 12 : 16
        readonly property int room: root.height - topY - DeskState.bottomInset - 16
        width: root.compact ? Math.min(520, root.width - 32) : Math.min(476, root.width - 32)
        height: root.compact ? root.height - 32 : Math.min(room, body.implicitHeight + 48)
        y: root.compact ? 16 : fromBottom ? root.height - DeskState.bottomInset - height - 12 : topY
        x: fromLeft ? DeskState.leftInset + 16 : root.width - width - 20 - DeskState.rightInset
        MouseArea { anchors.fill: parent; onClicked: root.menu = "" }   // clicks inside don't close
        // Liquid Glass on Firebox: the sheet, the notification cards above it and the gallery beside it, one blur list
        // for the window (a second FireboxBlur on the same window would replace the first). Glass on any layout.
        readonly property var glassShapes: {
            if (root.themed) return themedLoader.item ? themedLoader.item.glassShapes : [];
            void cardsRep.count; void notes.visible; void gallery.visible; void gallery.width; void gallery.height;
            const a = [];
            if (panel.width > 0 && panel.height > 0) a.push({ item: panel, radius: 36 });
            if (notes.visible)
                for (let i = 0; i < cardsRep.count; i++) {
                    const c = cardsRep.itemAt(i);
                    if (c && c.visible && c.width > 0) a.push({ item: c, radius: 28 });
                }
            if (gallery.visible && gallery.width > 0) a.push({ item: gallery, radius: 32 });
            return a;
        }
        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = root; item.items = Qt.binding(() => panel.glassShapes); item.on = Qt.binding(() => Theme.seeThrough && root.visible); } }

        GlassMorph {
            id: morph
            anchors.fill: parent
            // it grows out of the bar's status corner and shrinks back into it
            from: panel.fromBottom ? Qt.rect(panel.width - 120, panel.height + 8, 100, 44) : Qt.rect(panel.width - 120, -52, 100, 44)
            fromRad: 22; rad: 36; solid: true
            glass.firebox: DeskState.firebox
            onClosed: { root.shown = false; root.closingNow = false; }
            Rectangle {   // editing: the sheet is outlined, like a block being edited
                anchors.fill: parent; radius: 36; color: "transparent"
                visible: root.editing; border.width: 2; border.color: Qt.rgba(1, 1, 1, 0.7)
            }

            Flickable {
                id: flick
                anchors { fill: parent; margins: 14; bottomMargin: handFoot.visible ? 22 + 52 + 6 : 14 }
                topMargin: 8; bottomMargin: 8   // (room for the editing marks, which stand out over the edges)
                contentHeight: body.implicitHeight
                clip: true
                interactive: contentHeight + 16 > height + 1
                // editing: one place takes every press on the controls (they're drawn again as they make room, so the press can't be theirs)
                MouseArea {
                    id: hand
                    z: 5
                    visible: root.editing
                    x: 0; y: body.y + gridTop.y - 8; width: flick.width; height: Math.max(0, body.implicitHeight - gridTop.y + 16)
                    preventStealing: true
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton
                    property string how: ""      // move | size | out
                    property string id_: ""
                    property point at: Qt.point(0, 0)
                    property bool moved: false
                    property string over: ""
                    // which part of which control is under the pointer
                    function part(p) {
                        const c = root.ctlAt(p); if (!c) return null;
                        const it = root.ctls[c.id].item, m = it && it.marks ? it.marks : null;
                        const r = m ? Object.assign({ w: m.width, h: m.height }, (q => ({ x: q.x, y: q.y }))(m.mapToItem(null, 0, 0))) : c.r;
                        const minus = Math.hypot(p.x - (r.x + 6), p.y - (r.y + 6)) < 22, grip = Math.hypot(p.x - (r.x + r.w - 7), p.y - (r.y + r.h - 7)) < 24;
                        return { id: c.id, how: minus ? "out" : grip && Q.info(c.id).shapes.length > 1 ? "size" : "move" };
                    }
                    cursorShape: how === "size" || !pressed && over === "size" ? Qt.SizeFDiagCursor : over === "out" ? Qt.PointingHandCursor : pressed && moved ? Qt.ClosedHandCursor : over ? Qt.OpenHandCursor : Qt.ArrowCursor
                    onPressed: m => { const p = mapToItem(null, m.x, m.y), h = part(p); at = p; moved = false; how = h ? h.how : ""; id_ = h ? h.id : ""; if (h) root.picked2 = h.id; }
                    onPositionChanged: m => {
                        const p = mapToItem(null, m.x, m.y);
                        if (!pressed) { const h = part(p); over = h ? h.how : ""; return; }
                        if (!id_ || how === "out") return;
                        if (!moved && Math.hypot(p.x - at.x, p.y - at.y) > 8) { moved = true; if (how === "size") root.sizeStart(id_, at); else root.dragStart(id_, false, p); }
                        if (moved) { if (how === "size") root.sizeTo(p); else root.dragTo(p); }
                    }
                    onReleased: {
                        if (moved) { if (how === "size") root.sizeEnd(); else root.dragEnd(); }
                        else if (how === "out") root.takeOut(id_);
                        else if (how === "size") root.change(Q.resize(root.draft, id_));
                        how = ""; id_ = "";
                    }
                    onCanceled: { root.dragCancel(); how = ""; id_ = ""; }
                }
                ColumnLayout {
                    id: body
                    x: 8; width: flick.width - 16
                                        spacing: 14

                    // ---- the room first; the battery and time left; Edit, Settings, Lock, Power (or Undo, Done)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Item {
                            id: chipBox
                            implicitWidth: chip.implicitWidth; implicitHeight: 48
                            Rectangle {
                                id: chip
                                readonly property color rc: Activities.cur && A.color(Activities.cur.color) ? Activities.cur.color : Theme.accent
                                readonly property bool focused: root.current === "roomchip"
                                implicitWidth: chipRow.implicitWidth + 30; height: 48; radius: 24
                                color: chipMa.containsMouse ? Qt.lighter(rc, 1.08) : rc
                                border.width: focused ? 3 : 1; border.color: focused ? Theme.text : Qt.rgba(1, 1, 1, 0.55)
                                transform: GelPress { pressed: chipMa.pressed; item: chip }
                                readonly property color ink: (rc.r * 0.2126 + rc.g * 0.7152 + rc.b * 0.0722) > 0.5 ? "#1b1006" : "#ffffff"
                                Accessible.role: Accessible.Button
                                Accessible.name: Activities.name + ": walk into another room"
                                Row {
                                    id: chipRow
                                    anchors.centerIn: parent
                                    spacing: 7
                                    Icon { anchors.verticalCenter: parent.verticalCenter; name: Activities.cur ? Activities.cur.icon : "display"; size: 18; color: chip.ink }
                                    Text { anchors.verticalCenter: parent.verticalCenter; text: (Activities.name || "Desk") + " ▾"; color: chip.ink; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold }
                                }
                                MouseArea { id: chipMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.header("roomchip") }
                            }
                        }
                        Icon { visible: root.hasBatt; name: root.battDev && root.battDev.state === UPowerDeviceState.Charging ? "batt-charging" : "batt"; size: 16; color: "#5fd07a" }
                        Text { visible: root.hasBatt; text: root.battLine; color: Theme.text; opacity: 0.9; font.family: Theme.font; font.pixelSize: 14; elide: Text.ElideRight; Layout.fillWidth: true }
                        Item { visible: !root.hasBatt; Layout.fillWidth: true }
                        RoundBtn { navId: "undo"; icon: "undo"; visible: root.editing; enabled: root.past.length > 0; tip: "Undo" }
                        RoundBtn { navId: "redo"; icon: "redo"; visible: root.editing; enabled: root.ahead.length > 0; tip: "Redo" }
                        TextBtn { navId: "edit"; visible: root.editing || root.compact; label: root.editing ? "Done" : "Edit"; icon: root.editing ? "" : "edit"; strong: root.editing }
                        RoundBtn { navId: "edit"; icon: "edit"; visible: !root.editing && !root.compact; tip: "Edit quick settings" }
                        RoundBtn { navId: "settings"; icon: "gear"; visible: !root.editing && !root.compact; tip: "Settings" }
                        RoundBtn { navId: "lock"; icon: "lock"; visible: !root.editing && !root.compact; tip: "Lock" }
                        RoundBtn { navId: "power"; icon: "power"; visible: !root.editing && !root.compact; tip: "Power (sleep, restart, shut down)" }
                    }

                    // ---- the controls, on the 4-across grid, row by row
                    Item { id: gridTop; Layout.fillWidth: true; implicitHeight: 0; Layout.bottomMargin: -14 }
                    Repeater {
                        model: Q.rows(root.placed)
                        delegate: RowLayout {
                            id: rowItem
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: 10
                            Repeater {
                                model: rowItem.modelData
                                delegate: Loader {
                                    id: cl
                                    required property var modelData
                                    readonly property var p: root.placed.find(x => x.id === modelData) || { w: 1, shape: "round" }
                                    Layout.preferredWidth: (body.width - 30) / 4 * p.w + (p.w - 1) * 10
                                    Layout.alignment: Qt.AlignVCenter
                                    sourceComponent: p.shape === "slider" ? sliderC : p.shape === "big" ? bigC : p.shape === "pill" ? pillC : roundC
                                    onLoaded: item.cid = modelData
                                    opacity: root.dragId === modelData ? 0.35 : 1
                                    Component.onCompleted: root.ctls[modelData] = cl
                                    Component.onDestruction: if (root.ctls[modelData] === cl) delete root.ctls[modelData]
                                }
                            }
                        }
                    }
                    Text {   // editing an empty set
                        visible: root.editing && root.draft.length === 0
                        Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter
                        text: "Nothing here yet: add a control"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 14
                    }

                    // ---- desktop: Performance ▾ and All settings; handheld: Game Mode, Settings, Power
                    RowLayout {
                        visible: !root.editing && !root.compact
                        Layout.fillWidth: true
                        TextBtn { navId: "perf"; visible: root.profile !== ""; icon: "bolt"; label: (A.POWER_WORDS[root.profile] || "Balanced") + " ▾" }
                        Item { Layout.fillWidth: true }
                        TextBtn { navId: "allsettings"; icon: "gear"; label: "All settings"; flat: true }
                    }
                }
            }

            // a handheld: Game Mode, Settings and Power along the bottom, always in view (hand-4)
                    RowLayout {
                    id: handFoot
                    visible: !root.editing && root.compact
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 22 }
                    spacing: 10
                    Rectangle {
                        id: gmb
                        readonly property bool focused: root.current === "gmbig"
                        Layout.fillWidth: true
                        implicitHeight: 52; radius: 26
                        opacity: Settings.gameModeOff ? 0.5 : 1
                        gradient: Gradient { orientation: Gradient.Horizontal; GradientStop { position: 0; color: Qt.lighter(Theme.accent, 1.25) } GradientStop { position: 1; color: Theme.accent } }
                        border.width: focused ? 3 : 0; border.color: Theme.text
                        transform: GelPress { pressed: gmbMa.pressed; item: gmb }
                        Row {
                            anchors.centerIn: parent; spacing: 8
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: "pad"; size: 20; color: Theme.accentInk }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: "Game Mode"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold }
                        }
                        MouseArea { id: gmbMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.header("gmbig") }
                    }
                    RoundBtn { navId: "settings"; icon: "gear"; tip: "Settings"; wide: true }
                    RoundBtn { navId: "power"; icon: "power"; tip: "Power"; wide: true }
                }

            // a drop-down: the rooms, the power mode, the speakers
            Rectangle {
                id: menuList
                visible: root.menu !== ""
                z: 5
                readonly property var items: root.menu === "rooms" ? Activities.list.filter(a => a.quick !== false || a.id === Activities.current).map(a => ({ id: a.id, t: a.name, icon: a.icon, on: a.id === Activities.current }))
                    : root.menu === "perf" ? A.POWER.map(p => ({ id: p, t: A.POWER_WORDS[p], icon: "bolt", on: p === root.profile }))
                    : root.menu === "speakers" ? root.sinks.map(n => ({ id: String(n.id), t: root.sinkName(n), icon: "vol", on: n === Pipewire.defaultAudioSink, node: n }))
                    : []
                property int at: 0
                onVisibleChanged: if (visible) at = Math.max(0, items.findIndex(i => i.on))
                function choose(i) {
                    const it = items[i];
                    if (!it) return;
                    if (root.menu === "rooms") { if (it.id !== Activities.current) Activities.switchTo(it.id); }
                    else if (root.menu === "perf") root.setProfile(it.id);
                    else if (root.menu === "speakers") Pipewire.preferredDefaultAudioSink = it.node;
                    root.menu = "";
                }
                function handle(k) {
                    if (k === Qt.Key_Up) at = Math.max(0, at - 1);
                    else if (k === Qt.Key_Down) at = Math.min(items.length - 1, at + 1);
                    else if (k === Qt.Key_Return || k === Qt.Key_Enter || k === Qt.Key_Space) choose(at);
                    else return false;
                    return true;
                }
                width: 260
                height: mcol.implicitHeight + 16
                x: root.menu === "rooms" ? 22 : root.menu === "speakers" ? parent.width - width - 22 : 22
                y: root.menu === "rooms" ? 78 : Math.max(10, parent.height - height - 70)
                radius: 22
                color: Theme.dark ? Qt.rgba(0.14, 0.12, 0.2, 0.97) : Qt.rgba(1, 1, 1, 0.97)
                border.width: 1; border.color: Theme.tileEdge
                Column {
                    id: mcol
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 8 }
                    Repeater {
                        model: menuList.items
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            width: mcol.width; height: 42; radius: 16
                            color: menuList.at === index || mma.containsMouse ? Theme.tileOver : "transparent"
                            Row {
                                anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
                                spacing: 10
                                Icon { anchors.verticalCenter: parent.verticalCenter; name: modelData.icon || "dot"; size: 16; color: Theme.text }
                                Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.t; width: mcol.width - 70; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: modelData.on ? Font.Bold : Font.Normal }
                            }
                            Icon { visible: modelData.on; anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter } name: "check"; size: 14; color: Theme.text }
                            MouseArea { id: mma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: menuList.choose(index) }
                        }
                    }
                }
            }
        }
    }
    // the control being dragged: it follows the pointer, and says what letting go does
    Rectangle {
        visible: root.dragId !== ""
        z: 20
        x: root.dragAt.x - width / 2; y: root.dragAt.y - height / 2
        width: dgRow.implicitWidth + 30; height: 46; radius: 23
        rotation: Theme.still ? 0 : -3
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.9); border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.6)
        Row {
            id: dgRow
            anchors.centerIn: parent; spacing: 8
            Icon { anchors.verticalCenter: parent.verticalCenter; name: root.dragId ? Q.info(root.dragId).icon : "dot"; size: 18; color: Theme.accentInk }
            Text { anchors.verticalCenter: parent.verticalCenter; text: root.dragId ? Q.info(root.dragId).name + (root.dragOut ? " · let go to take it out" : "") : ""; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.DemiBold }
        }
    }
    // the controller's hints (hand-4), on a handheld or while the controller was used last
    Rectangle {
        id: hints
        visible: root.shown && !root.closingNow && (root.compact || SettingsNav.input === "pad")
        readonly property var list: root.editing ? [["A", root.galFocus ? "add" : root.holding ? "put down" : "pick up", "#3fae5a"], ["D-pad", "move", "#ffffff"], ["LB RB", "size", "#ffffff"], ["X", "take out", "#3b82f6"], ["Y", "add", "#d9a521"], ["View", "undo", "#ffffff"], ["B", "done", "#d9483b"]]
                                                 : [["D-pad", "move", "#ffffff"], ["A", "switch", "#3fae5a"], ["◀▶", "change", "#ffffff"], ["X", "its list", "#3b82f6"], ["B", "close", "#d9483b"]]
        width: hintRow.implicitWidth + 36; height: 48; radius: 24
        x: Math.max(16, Math.min(panel.x - width - 24, (panel.x - width) / 2))
        y: root.height - height - 40
        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85)
        border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.5)
        Row {
            id: hintRow
            anchors.centerIn: parent
            spacing: 18
            Repeater {
                model: hints.list
                delegate: Row {
                    required property var modelData
                    spacing: 7
                    Rectangle {
                        width: Math.max(24, hb.implicitWidth + 12); height: 24; radius: 12; color: modelData[2]
                        Text { id: hb; anchors.centerIn: parent; text: modelData[0]; color: modelData[2] === "#ffffff" ? "#1b1530" : "white"; font.pixelSize: 11; font.bold: true }
                    }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData[1]; color: "white"; font.family: Theme.font; font.pixelSize: 14 }
                }
            }
        }
    }
    // what's playing (MPRIS), loaded on its own so a Quickshell without Mpris only loses this card
    Loader { id: mediaSrc; source: "QuickMedia.qml"; visible: false; onLoaded: root.mediaCard = item }

    // ------------------------------------------------------------------ the controls' sizes
    // Editing marks on any control: − to take it out (top left), the size grip (bottom right: next size).
    component EditMarks: Item {
        property string cid
        anchors.fill: parent
        visible: root.editing
        Rectangle {   // the ring of the one picked
            anchors.fill: parent; anchors.margins: -3
            visible: root.picked2 === parent.cid || root.sizeId === parent.cid
            radius: Math.min(width, height) / 2; color: "transparent"; border.width: 3; border.color: Theme.accent
        }
        Rectangle {
            x: -6; y: -6; width: 24; height: 24; radius: 12
            color: "#f4f1fa"; border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.25)
            Text { anchors.centerIn: parent; text: "−"; color: "#1b1530"; font.pixelSize: 18; font.bold: true }
            Accessible.role: Accessible.Button
            Accessible.name: "Take it out"
        }
        Rectangle {
            visible: (Q.info(parent.cid) || { shapes: [] }).shapes.length > 1
            anchors { right: parent.right; bottom: parent.bottom; margins: -6 }
            width: 26; height: 26; radius: 13
            color: "#ffffff"; border.width: 1; border.color: Qt.rgba(0, 0, 0, 0.25)
            Text { anchors.centerIn: parent; text: "⤡"; color: "#1b1530"; font.pixelSize: 15; font.bold: true }
            Accessible.role: Accessible.Button
            Accessible.name: "Drag to size it, press for the next size"
        }
    }

    Component {
        id: roundC
        Item {
            id: rs
            property string cid
            readonly property Item marks: rsMarks
            readonly property var info: Q.info(cid) || { name: "", icon: "" }
            readonly property var st: root.stateOf(cid)
            readonly property bool focused: root.current === cid
            readonly property bool can: !st.why
            implicitHeight: col.implicitHeight + 4
            Column {
                id: col
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 5
                Rectangle {
                    id: disc
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: root.compact ? 70 : 64; height: width; radius: width / 2
                    opacity: rs.can || root.editing ? 1 : 0.5
                    color: rs.st.lit ? Theme.emberFill : rsMa.containsMouse ? Theme.tileOver : Theme.tile
                    border.width: rs.focused ? 3 : 1
                    border.color: rs.focused ? Theme.text : rs.st.lit ? Theme.emberEdge : Theme.tileEdge
                    Behavior on color { enabled: !Theme.still; ColorAnimation { duration: Theme.quick } }
                    transform: GelPress { pressed: rsMa.pressed; item: disc }
                    Icon { anchors.centerIn: parent; name: rs.cid === "dark" ? (Theme.dark ? "moon" : "sun") : rs.info.icon; size: 26; color: rs.st.lit ? Theme.accentInk : Theme.text }
                    EditMarks { id: rsMarks; cid: rs.cid }
                }
                Text { anchors.horizontalCenter: parent.horizontalCenter; width: rs.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: rs.info.name; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
                Text { anchors.horizontalCenter: parent.horizontalCenter; width: rs.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; text: rs.st.d; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
            Accessible.role: Accessible.Button
            Accessible.name: info.name + ", " + st.d + (st.why ? ". " + st.why : "")
            MouseArea { id: rsMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.activate(rs.cid) }
        }
    }
    Component {
        id: pillC
        Rectangle {
            id: pl
            property string cid
            readonly property Item marks: plMarks
            readonly property var info: Q.info(cid) || { name: "", icon: "", list: "" }
            readonly property var st: root.stateOf(cid)
            readonly property bool focused: root.current === cid
            readonly property bool can: !st.why
            readonly property bool stepper: cid === "tdp" && root.tdp.supported
            implicitHeight: 64
            radius: 32
            opacity: can || root.editing ? 1 : 0.5
            color: st.lit ? Theme.emberFill : plMa.containsMouse ? Theme.tileOver : Theme.tile
            border.width: focused ? 3 : 1
            border.color: focused ? Theme.text : st.lit ? Theme.emberEdge : Theme.tileEdge
            Behavior on color { enabled: !Theme.still; ColorAnimation { duration: Theme.quick } }
            transform: GelPress { pressed: plMa.pressed; item: pl }
            MouseArea { id: plMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.activate(pl.cid) }
            RowLayout {
                anchors { fill: parent; leftMargin: 10; rightMargin: 12 }
                spacing: 10
                Rectangle {
                    implicitWidth: 44; implicitHeight: 44; radius: 22
                    color: pl.st.lit ? Qt.rgba(1, 1, 1, 0.25) : Theme.tileOver
                    Icon { anchors.centerIn: parent; name: pl.info.icon; size: 21; color: pl.st.lit ? Theme.accentInk : Theme.text }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Text { Layout.fillWidth: true; text: pl.info.name; elide: Text.ElideRight; color: pl.st.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; visible: !pl.stepper; text: pl.st.d; elide: Text.ElideRight; color: pl.st.lit ? Theme.accentInk : Theme.muted; opacity: pl.st.lit ? 0.85 : 1; font.family: Theme.font; font.pixelSize: 12 }
                }
                // the power limit: 15 W ◀ ▶
                Text { visible: pl.stepper; text: pl.st.d; color: Theme.text; font.family: Theme.font; font.pixelSize: 15 }
                Repeater {
                    model: pl.stepper ? [-1, 1] : []
                    delegate: Text {
                        required property var modelData
                        text: modelData < 0 ? "◀" : "▶"; color: Theme.text; font.pixelSize: 16
                        MouseArea { anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.PointingHandCursor; onClicked: root.adjust("tdp", modelData) }
                    }
                }
                // › to its list
                Rectangle {
                    visible: !pl.stepper && pl.info.list !== "" && !root.editing
                    implicitWidth: 30; implicitHeight: 44; radius: 15
                    color: chevMa.containsMouse ? Qt.rgba(0, 0, 0, 0.12) : "transparent"
                    Text { anchors.centerIn: parent; text: "›"; color: pl.st.lit ? Theme.accentInk : Theme.text; font.pixelSize: 22 }
                    Accessible.role: Accessible.Button
                    Accessible.name: pl.info.name + ": its list"
                    MouseArea { id: chevMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.list(pl.cid) }
                }
            }
            EditMarks { id: plMarks; cid: pl.cid }
        }
    }
    Component {
        id: sliderC
        RowLayout {
            id: sl
            property string cid
            readonly property Item marks: slMarks
            readonly property bool vol: cid === "volume"
            readonly property var st: root.stateOf(cid)
            readonly property bool focused: root.current === cid
            readonly property real value: vol ? (root.audio ? (root.audio.muted ? 0 : root.audio.volume) : 0) : Math.max(0, root.brightness) / 100
            readonly property real maxValue: vol ? Buttons.maxVolume : 1
            readonly property real frac: Math.max(0, Math.min(1, value / maxValue))
            spacing: 10
            Rectangle {
                id: track
                Layout.fillWidth: true
                implicitHeight: root.compact ? 46 : 42
                radius: height / 2   // (no clip: its − and size grip stand out over its ends)
                opacity: !sl.st.why || root.editing ? 1 : 0.5
                color: Theme.tile
                border.width: sl.focused ? 3 : 1
                border.color: sl.focused ? Theme.text : Theme.tileEdge
                Rectangle {
                    x: 0; y: 0; height: parent.height
                    width: Math.max(parent.height, parent.width * sl.frac)
                    radius: parent.radius
                    gradient: Gradient { GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.94) } GradientStop { position: 1; color: Qt.rgba(0.88, 0.88, 0.96, 0.8) } }
                }
                Icon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: sl.vol ? (!root.audio || root.audio.muted ? "vol-mute" : "vol") : "sun"; size: 19; color: "#3a3550" }
                Text {
                    anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                    text: sl.st.why ? sl.st.d : Math.round(sl.value * 100) + " %" + (sl.vol && root.compact ? " · " + root.sinkName(Pipewire.defaultAudioSink).toLowerCase() : "")
                    color: sl.frac > 0.8 ? "#3a3550" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.Bold
                }
                MouseArea {
                    anchors.fill: parent
                    enabled: !sl.st.why && !root.editing
                    onPressed: m => { if (m.x < 46 && sl.vol) { root.activate("volume"); return; } sl.set(m.x); }
                    onPositionChanged: m => { if (pressed) sl.set(m.x); }
                }
                EditMarks { id: slMarks; cid: sl.cid }
            }
            function set(px) {
                const f = Math.max(0, Math.min(1, px / track.width));
                if (vol) root.setVolume(f * maxValue); else root.setBrightness(Math.round(f * 100));
            }
            // Speakers ▾: where the sound goes (Pipewire's outputs), on a big screen
            TextBtn { navId: "speakers"; visible: sl.vol && !root.compact && !root.editing; label: (root.sinks.length > 1 ? root.sinkName(Pipewire.defaultAudioSink) : "Speakers") + " ▾"; maxW: 150 }
        }
    }
    Component {
        id: bigC
        Rectangle {
            id: bg
            property string cid
            readonly property Item marks: bgMarks
            readonly property bool focused: root.current === cid
            readonly property var pl: root.mediaCard ? root.mediaCard.player : null
            implicitHeight: 82
            radius: 28
            color: Theme.tile
            border.width: focused ? 3 : 1
            border.color: focused ? Theme.text : Theme.tileEdge
            RowLayout {
                anchors { fill: parent; leftMargin: 14; rightMargin: 16 }
                spacing: 14
                Rectangle {
                    implicitWidth: 56; implicitHeight: 56; radius: 14; clip: true
                    gradient: Gradient { GradientStop { position: 0; color: "#f7a35c" } GradientStop { position: 1; color: "#8b5cf6" } }
                    Image { anchors.fill: parent; visible: status === Image.Ready; source: bg.pl ? (bg.pl.trackArtUrl || "") : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text { Layout.fillWidth: true; text: root.mediaOn && bg.pl ? bg.pl.trackTitle : "Nothing playing"; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; text: root.mediaOn && bg.pl ? [bg.pl.trackArtist, bg.pl.identity].filter(x => !!x).join(" · ") : "Music, videos and games show here while they play"; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                }
                Repeater {
                    model: root.mediaOn ? [-1, 0, 1] : []
                    delegate: Text {
                        required property var modelData
                        text: modelData < 0 ? "⏮" : modelData > 0 ? "⏭" : (bg.pl && bg.pl.isPlaying ? "⏸" : "▶")
                        color: Theme.text; font.pixelSize: 17
                        MouseArea { anchors.fill: parent; anchors.margins: -8; cursorShape: Qt.PointingHandCursor; onClicked: if (modelData === 0) root.mediaCard.toggle(); else root.mediaCard.step(modelData) }
                    }
                }
            }
            MouseArea { anchors.fill: parent; z: -1; onClicked: root.activate(bg.cid) }
            EditMarks { id: bgMarks; cid: bg.cid }
        }
    }

    // ------------------------------------------------------------------ small parts
    component RoundBtn: Rectangle {
        id: rb
        property string navId
        property string icon
        property string tip: ""
        property bool wide: false
        readonly property bool focused: root.current === navId
        implicitWidth: wide ? 56 : 44; implicitHeight: wide ? 52 : 44
        radius: height / 2
        opacity: enabled ? 1 : 0.45
        color: rba.containsMouse ? Theme.tileOver : Theme.tile
        border.width: focused ? 3 : 1; border.color: focused ? Theme.text : Theme.tileEdge
        transform: GelPress { pressed: rba.pressed; item: rb }
        Icon { anchors.centerIn: parent; name: rb.icon; size: 19; color: Theme.text }
        Accessible.role: Accessible.Button
        Accessible.name: tip
        MouseArea { id: rba; anchors.fill: parent; hoverEnabled: true; enabled: rb.enabled; cursorShape: Qt.PointingHandCursor; onClicked: root.header(rb.navId) }
    }
    component TextBtn: Rectangle {
        id: tb
        property string navId
        property string label
        property string icon: ""
        property bool strong: false
        property bool flat: false
        property int maxW: 400
        readonly property bool focused: root.current === navId
        implicitWidth: Math.min(maxW, tbRow.implicitWidth + 28); implicitHeight: 40
        radius: 20
        color: strong ? "#ffffff" : flat && !tbMa.containsMouse ? "transparent" : tbMa.containsMouse ? Theme.tileOver : Theme.tile
        border.width: focused ? 3 : flat ? 0 : 1; border.color: focused ? Theme.text : Theme.tileEdge
        transform: GelPress { pressed: tbMa.pressed; item: tb }
        Row {
            id: tbRow
            anchors.centerIn: parent
            spacing: 6
            Icon { visible: tb.icon !== ""; anchors.verticalCenter: parent.verticalCenter; name: tb.icon; size: 15; color: tb.strong ? "#1b1530" : Theme.text }
            Text { anchors.verticalCenter: parent.verticalCenter; text: tb.label; width: Math.min(implicitWidth, tb.maxW - 40); elide: Text.ElideRight; color: tb.strong ? "#1b1530" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: tb.strong ? Font.Bold : Font.Normal }
        }
        Accessible.role: Accessible.Button
        Accessible.name: label
        MouseArea { id: tbMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.header(tb.navId) }
    }

    // For pictures and checks: what it shows, and editing without a pointer.
    IpcHandler {
        target: "quickset"
        function open(): void { if (!root.shown) root.openIt(); }
        function close(): void { root.close(); }
        function edit(): void { if (!root.shown) root.openIt(); if (!root.editing) root.startEdit(); }
        function done(): void { root.finishEdit(); }
        function describe(): void { root.describe(); }                       // Describe it, ready to type in
        function say(text: string): void { root.describe(); sayBox.say(text); }
        function undo(): void { root.undo(); }
        function redo(): void { root.redo(); }
        function pad(b: string): void { if (root.editing) { root.pad(b, true); root.pad(b, false); } }
        // a control held over another (pictures and checks), let go; one sized
        function hold(id: string, over: string): string {
            const r = root.ctlRect(over); if (!r || !Q.info(id)) return "";
            root.dragStart(id, !Q.has(root.draft, id), Qt.point(r.x + r.w * 0.3, r.y + r.h / 2)); return JSON.stringify((root.preview || root.draft).map(x => x.id));
        }
        function letGo(): void { root.dragEnd(); }
        function size(id: string, dir: int): void { root.sizeBy(id, dir); }
        function menu(which: string): void { root.menu = which === "none" ? "" : which; }
        function focus(id: string): void { root.keysUsed = true; for (let i = 0; i < root.navRows.length; i++) { const j = root.navRows[i].indexOf(id); if (j >= 0) { root.r = i; root.c = j; return; } } }
        function state(): string {
            return JSON.stringify({ shown: root.shown, compact: root.compact, room: root.room, from: root.picked.from, editing: root.editing, scope: root.scope, undo: root.past.length, redo: root.ahead.length, said: root.editing ? sayBox.did || sayBox.error : "",
                                    set: root.setList.map(x => x.id + ":" + x.shape), shown_: root.placed.map(p => p.id), rows: root.navRows, at: root.at_, ring: root.ringOn, menu: root.menu,
                                    states: root.placed.map(p => ({ id: p.id, d: root.stateOf(p.id).d, why: root.stateOf(p.id).why || "" })) });
        }
    }
}
