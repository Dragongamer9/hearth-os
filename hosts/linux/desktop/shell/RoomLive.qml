pragma Singleton

// What the PC has now, read live when Settings › Hearth › Rooms opens (red flag 18: never a saved guess), for the
// rooms pages (Rooms, fully customizable): the words under every room's rows, what "<room>'s own" starts as (a copy of
// this, so nothing changes until you change it), and the choices in each row's editor. Read once per opening, never
// polled; a helper that isn't there leaves its list empty and the row says so (red flag 22).
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire

Singleton {
    id: live
    readonly property string shell: Quickshell.shellDir
    property var outputs: []           // hearth-screens get
    property var cursors: []           // [{id, name}]
    property var iconThemes: []
    property var lookNow: ({})         // hearth-lookset's effective {cursor, cursorSize, icons}
    property var layouts: []           // your keyboard layouts [{layout, variant, name}]
    property var kinds: []             // hearth-system defaults' kinds [{kind, label, current, currentName, options}]
    property var vpnNames: []
    property bool read: false
    PwObjectTracker { objects: Pipewire.nodes ? Pipewire.nodes.values : [] }
    readonly property var sinks: Pipewire.nodes ? Pipewire.nodes.values.filter(n => n.audio && n.isSink && !n.isStream) : []
    readonly property var sources: Pipewire.nodes ? Pipewire.nodes.values.filter(n => n.audio && !n.isSink && !n.isStream && !/\.monitor$/.test(n.name)) : []
    function nodeName(n) { return n ? (n.description || n.nickname || n.name) : ""; }
    function names(l) { const o = {}; for (const n of l) o[n.name] = nodeName(n); return o; }
    readonly property var sinkNames: names(sinks)
    readonly property var sourceNames: names(sources)
    readonly property var screenNames: { const o = {}; for (const s of Quickshell.screens) o[s.name] = (s.model || s.name) + " (" + s.name + ")"; return o; }

    function refresh() {
        run(["python3", shell + "/hearth-screens", "get"], o => { live.outputs = Array.isArray(o) ? o : []; });
        run(["python3", shell + "/hearth-lookset", "status"], o => { if (o) { live.cursors = o.cursors || []; live.iconThemes = o.icons || []; live.lookNow = o.effective || {}; } });
        run(["python3", shell + "/hearth-system", "keyboard"], o => { live.layouts = o && Array.isArray(o.layouts) ? o.layouts : []; });
        run(["python3", shell + "/hearth-system", "defaults"], o => { live.kinds = o && Array.isArray(o.kinds) ? o.kinds : []; });
        run(["sh", "-c", "nmcli -t -f NAME,TYPE connection show 2>/dev/null | awk -F: '$2==\"vpn\"||$2==\"wireguard\"{print $1}' | python3 -c 'import json,sys; print(json.dumps([l.strip() for l in sys.stdin if l.strip()]))'"],
            o => { live.vpnNames = Array.isArray(o) ? o : []; });
        read = true;
    }
    // one small job per helper (each a Process of its own, so they run side by side)
    function run(cmd, done) { const p = jobC.createObject(live, { command: cmd, done: done }); p.running = true; }
    Component {
        id: jobC
        Process {
            id: jp
            property var done: null
            stdout: StdioCollector { onStreamFinished: { let o = null; try { o = JSON.parse(text); } catch (e) { o = null; } if (jp.done) jp.done(o); jp.destroy(); } }
        }
    }
    // the screen a room's display row is about (its Picture goes to, else the main screen) and its modes, largest first
    function screenFor(r) { return r && r.screen && Quickshell.screens.some(s => s.name === r.screen) ? r.screen : (Quickshell.screens.length ? Quickshell.screens[0].name : ""); }
    function outputOf(name) { return outputs.find(o => o.name === name) || null; }
    function modes(name) {
        const o = outputOf(name), seen = {}, out = [];
        for (const m of (o && o.modes) || []) {
            const k = m.width + "x" + m.height + "@" + Math.round(m.refresh);
            if (seen[k]) continue; seen[k] = true;
            out.push({ w: m.width, h: m.height, r: Math.round(m.refresh * 100) / 100 });
        }
        return out.sort((a, b) => b.w * b.h - a.w * a.h || b.r - a.r);
    }
    // What "<room>'s own" starts as for a PC row: the PC's own now (activities.js setOwn's pcNow)
    function pcNow(r) {
        const scr = screenFor(r), o = outputOf(scr);
        const cm = o ? (o.modes || []).find(m => m.current) : null;
        const pd = SettingsNav.pad;
        const df = {};
        for (const k of kinds) if (k.current && ["browser", "video", "music", "image"].indexOf(k.kind) >= 0) df[k.kind] = k.current;
        return {
            display: cm ? { w: cm.width, h: cm.height, r: Math.round(cm.refresh * 100) / 100 } : null,
            scale: o ? Math.round((o.scale || 1) * 100) : 100,
            mic: Pipewire.defaultAudioSource ? Pipewire.defaultAudioSource.name : "",
            cursor: { theme: lookNow.cursor || "", size: lookNow.cursorSize || 24 },
            icons: lookNow.icons || (iconThemes.length ? iconThemes[0].id : ""),
            kbd: layouts.length ? { layouts: layouts.map(l => ({ layout: l.layout, variant: l.variant || "" })) } : null,
            controller: { mode: pd && pd.mouseOn === false ? "off" : "mouse" },
            defaults: df, vpn: { on: false, name: "" }, startup: [], shortcuts: [], notify: { sound: "on", gamesQuiet: false },
            gameMode: "ask", waited: "leave",
            pins: (DeskState.pins || []).slice(), opens: [], sink: Pipewire.defaultAudioSink ? Pipewire.defaultAudioSink.name : "",
            screen: scr, power: "balanced", windows: "", recent: "own"
        };
    }
}
