// What one block knows and what it can do, however it looks (docs/BLOCKS.md "What a block knows, and its shape"). Every
// shape draws from these fields and nothing else, so any shape can draw any block that has what it needs
// (block-shapes.js KNOWS and SHAPES). The readings are BlockReads.qml's: read once for all blocks, and only while this
// one is on screen (live). A field that isn't known is empty (progress: -1, state: "unknown"), never made up.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.UPower
import "blocks.js" as B
import "block-shapes.js" as S

Item {
    id: kn
    visible: false
    property var block: null                          // { id, kind, cfg, items }
    property bool live: false
    signal cfgSet(string key, var value)              // a setting of the block's own (a ticked line)

    // a smart stack is whatever is showing in it now
    readonly property var showing: {
        if (!block || block.kind !== "stack") return block;
        const l = block.items || [], at = B.turn(l, { hour: BlockReads.now.getHours(), playing: Mpris.players.values.some(p => p.isPlaying) }, block.cfg || {});
        return at >= 0 ? { id: block.id + ":" + at, kind: l[at].kind, cfg: l[at].cfg || {} } : null;
    }
    readonly property string kind: showing ? showing.kind : ""
    readonly property var cfg: showing && showing.cfg ? showing.cfg : ({})
    readonly property var meta: B.info(kind)

    // ---- its readings, while it's shown
    readonly property string want: live && kind !== "" ? S.readsOf(kind, cfg).concat(block && block.kind === "stack" ? ["time"] : []).join("|") : ""
    property string held: ""
    function hold(w) {
        if (w === held) return;
        const was = held;
        held = w;
        if (w !== "") for (const r of w.split("|")) BlockReads.watch(r, true);
        if (was !== "") for (const r of was.split("|")) BlockReads.watch(r, false);
    }
    onWantChanged: hold(want)
    Component.onCompleted: { if (!BlockReads.on("time")) BlockReads.now = new Date(); hold(want); }
    Component.onDestruction: hold("")

    // ---- the fields
    readonly property var f: facts() || ({})
    readonly property string name: meta ? meta.name : "Block"
    readonly property string title: cfg.title || f.title || name
    readonly property string value: f.value === undefined || f.value === null ? "" : String(f.value)
    readonly property string line: f.line || ""
    readonly property real progress: typeof f.progress === "number" ? Math.max(0, Math.min(1, f.progress)) : -1
    readonly property string state: f.state || "unknown"
    readonly property var items: f.items || []
    readonly property var time: BlockReads.now
    readonly property var words: f.words || []
    readonly property string icon: f.icon || (meta ? meta.icon : "box")
    readonly property string place: f.place || ""         // what opening it opens (a file, a folder, a page)
    readonly property var can: f.can || []                // [{ id, label, danger }]
    readonly property var facets: f.facets || []          // everything it knows, one short sentence each ("It knows")
    // said: its line in a world's own words ("{value} on hand")
    readonly property string said: S.say(cfg.say || "", { title: title, value: value, line: line })

    function ipc(args) { Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call"].concat(args)); }
    function hm(d) { return Qt.formatTime(d, Settings.clock24 ? "HH:mm" : "h:mm AP"); }
    function gb(n) { let v = n, i = 0; const u = ["B", "KB", "MB", "GB", "TB"]; while (v >= 1000 && i < 4) { v /= 1000; i++; } return (v >= 100 || i === 0 ? Math.round(v) : Math.round(v * 10) / 10) + " " + u[i]; }
    function base(p) { return String(p || "").replace(/\/$/, "").split("/").pop(); }

    readonly property var player: kind === "media" ? Mpris.players.values.find(p => p.isPlaying) || Mpris.players.values.find(p => p.canControl) || null : null
    property real playedFor: player && player.positionSupported ? player.position : 0
    Timer { interval: 1000; repeat: true; running: kn.live && !!kn.player && kn.player.isPlaying; onTriggered: kn.playedFor = kn.player.position }   // (only while it plays)

    // ---- the app a block stands for: open windows, what's waiting from it, when you last opened it
    readonly property var entry: { if (kind !== "app") return null; void AppEntries.rev; const id = String(cfg.app || (cfg.role ? AppEntries.role(cfg.role) : "")); return id ? AppEntries.byId(id) || AppEntries.byId(id.replace(/\.desktop$/, "")) : null; }
    readonly property var wins: entry ? (WinList.toplevels ? WinList.toplevels.values : []).filter(t => { const e = AppIcons.entryFor(t.appId); return e && e.id === entry.id || AppIcons.ownName(t.title) === entry.id; }) : []
    readonly property int waiting: {
        if (!entry) return 0;
        const b = NotifyHub.badgeFor(entry.id);
        if (b && b.count > 0) return b.count;
        const id = String(entry.id).replace(/\.desktop$/, "");
        return DeskState.history.filter(h => String(h.entry || "").replace(/\.desktop$/, "") === id || !h.entry && h.app === entry.name).length;
    }

    // ---- a folder's newest files
    readonly property string folderDir: kind === "downloads" ? (Quickshell.env("HOME") + "/Downloads") : kind === "folder" ? (cfg.folder || cfg.path || (Quickshell.env("HOME") + "/Downloads")) : ""
    property var files: []
    property bool missing: false
    property int fresh: 0
    Process {
        id: ls
        command: ["sh", "-c", 'cd "$1" 2>/dev/null || exit 3; ls -t -p | grep -v /$ | head -8; echo "--"; find . -maxdepth 1 -type f -newermt "-1 day" | wc -l', "sh", kn.folderDir]
        stdout: StdioCollector { onStreamFinished: { const p = text.split("--"); kn.files = (p[0] || "").split("\n").filter(x => !!x); kn.fresh = parseInt((p[1] || "0").trim()) || 0; } }
        onExited: code => kn.missing = code === 3
    }
    Timer { interval: 30000; repeat: true; triggeredOnStart: true; running: kn.live && kn.folderDir !== ""; onTriggered: ls.running = true }

    // ---- a timer's own clock (not kept over a restart, as the 1.14 widget)
    readonly property int minutes: Math.max(1, Number(cfg.minutes) || 5)
    property double endsAt: 0
    property double leftMs: minutes * 60000
    property double tick: Date.now()
    readonly property double remaining: endsAt > 0 ? Math.max(0, endsAt - tick) : leftMs
    readonly property bool timerDone: endsAt === 0 && leftMs === 0
    function mmss(ms) { const s = Math.ceil(ms / 1000); return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0"); }
    function timerPress(what) {
        tick = Date.now();
        if (what === "Reset") leftMs = minutes * 60000;
        else if (what === "+1 min") { if (endsAt > 0) endsAt += 60000; else leftMs += 60000; }
        else if (endsAt > 0) { leftMs = remaining; endsAt = 0; }
        else endsAt = Date.now() + leftMs;
    }
    Timer {
        interval: 500; repeat: true; running: kn.endsAt > 0
        onTriggered: {
            kn.tick = Date.now();
            if (kn.remaining <= 0) { kn.endsAt = 0; kn.leftMs = 0; Quickshell.execDetached(["notify-send", "-a", "Timer", (kn.cfg.label || "Timer") + ": time's up"]); }
        }
    }

    // ---- the printer a print block follows: the one it's set to, one that's printing, your default, else the first
    readonly property var printer: {
        const l = BlockReads.printers || [], st = BlockReads.printerState, busy = p => st[p.id] && ["printing", "paused", "heating"].indexOf(st[p.id].state) >= 0;
        return l.find(p => p.id === cfg.printer) || l.find(busy) || l.find(p => p.id === BlockReads.printerFirst && p.kind !== "chiron") || l.find(p => p.kind !== "chiron") || l[0] || null;
    }

    function jobItem(j) { return { title: j.title, line: S.jobLine(j), state: "busy", when: j.left >= 0 ? hm(new Date(Date.now() + j.left * 1000)) : "", job: j }; }

    function facts() {
        if (kind === "") return null;
        const now = BlockReads.now;
        switch (kind) {
        case "clock":
            return { title: Qt.formatDate(now, "dddd"), value: Qt.formatTime(now, Settings.clock24 ? "HH:mm" : "h:mm AP"), line: Qt.formatDate(now, "dddd, MMMM d"), state: "ok",
                     facets: [Qt.formatTime(now, Settings.clock24 ? "HH:mm" : "h:mm AP"), Qt.formatDate(now, "dddd, MMMM d")].concat(BlockReads.weather.temp ? [BlockReads.weather.temp + " " + (BlockReads.weather.text || "")] : []), can: [{ id: "today", label: "Open Today" }] };
        case "weather": {
            const w = BlockReads.weather, d = (w.days || [])[0];
            return { title: w.place || "Weather", value: w.temp || "", line: w.temp ? w.text || "" : BlockReads.weatherRead ? "Pick a place in Hearth Weather" : "Looking…", low: d && d.lo ? "Low " + d.lo : "", night: w.day === false, state: w.temp ? "ok" : "off",
                     items: (w.days || []).map(x => ({ when: x.day, title: (x.hi || "") + " / " + (x.lo || ""), line: "" })),
                     facets: w.temp ? [w.temp + ", " + (w.text || "")].concat(d ? [d.day + ": " + (d.hi || "") + " / " + (d.lo || "")] : []).concat(w.place ? ["In " + w.place] : []) : [], can: [{ id: "weather", label: "Open Hearth Weather" }] };
        }
        case "calendar": {
            const l = S.departures(BlockReads.events, cfg.jobs === true ? BlockReads.jobs : [], now.getTime());
            const it = l.map(e => ({ when: e.when ? Qt.formatTime(new Date(e.when), Settings.clock24 ? "HH:mm" : "h:mm") : "", title: e.title, line: e.line, good: e.good === true, state: e.state, day: e.when ? Qt.formatDate(new Date(e.when), "ddd") : "" }));
            return { title: cfg.title || "Today", value: it.length ? it[0].when : "", line: it.length ? it[0].title + (it[0].line ? " · " + it[0].line : "") : BlockReads.eventsRead ? "Nothing coming up" : "Looking…", items: it, state: "ok",
                     facets: it.slice(0, 4).map(e => (e.when ? e.when + " " : "") + e.title), can: [{ id: "today", label: "Open Today" }] };
        }
        case "pcs": case "remote": {
            const p = (BlockReads.link ? BlockReads.link.peers || [] : []).filter(x => x.paired !== false), on = p.filter(x => x.online);
            return { title: kind === "remote" ? "Remote Play" : "Your PCs", value: on.length, line: BlockReads.linkDown ? "Hearth Link isn't running" : !BlockReads.link ? "Looking…" : !p.length ? "No other PC yet" : on.length ? on.map(x => x.name || x.host || "PC").join(", ") + (on.length === 1 ? " is on" : " are on") : "None is on right now",
                     state: BlockReads.linkDown ? "off" : !BlockReads.link ? "unknown" : on.length ? "ok" : "off", items: p.map(x => ({ title: x.name || x.host || "PC", line: x.online ? "On" : "Asleep or off", state: x.online ? "ok" : "off", when: "" })),
                     facets: p.map(x => (x.name || x.host || "PC") + (x.online ? " is on" : " is asleep or off")), can: [{ id: "page:" + (kind === "remote" ? "remote" : "devices"), label: kind === "remote" ? "Open Remote play" : "Your devices" }] };
        }
        case "thispc": {
            const s = BlockReads.sample;
            return { title: "This PC", value: s ? Math.round(s.cpu) + "%" : "", line: s ? "Memory " + (s.memUsed / 1073741824).toFixed(1) + " GB" : "Looking…", progress: s ? s.cpu / 100 : -1, state: s ? s.cpu > 90 ? "busy" : "ok" : "unknown",
                     items: s ? [{ title: "CPU", line: Math.round(s.cpu) + "%", when: "" }].concat(s.gpu >= 0 ? [{ title: "Graphics", line: Math.round(s.gpu) + "%", when: "" }] : []).concat([{ title: "Memory", line: (s.memUsed / 1073741824).toFixed(1) + " GB", when: "" }]) : [],
                     facets: s ? ["CPU " + Math.round(s.cpu) + "%"].concat(s.gpu >= 0 ? ["Graphics " + Math.round(s.gpu) + "%"] : []).concat(["Memory " + (s.memUsed / 1073741824).toFixed(1) + " GB"]) : [], can: [{ id: "tasks", label: "Open Task Manager" }] };
        }
        case "media": {
            const p = player;
            return { title: p ? p.trackTitle || p.identity : "Nothing playing", value: p && p.isPlaying ? "Playing" : p ? "Paused" : "", line: p ? [p.trackArtist, p.identity].filter(x => !!x).join(" · ") : "Play something and it shows here",
                     progress: p && p.lengthSupported && p.length > 0 ? playedFor / p.length : -1, state: p && p.isPlaying ? "busy" : p ? "ok" : "off", facets: p ? [p.trackTitle || p.identity].concat(p.trackArtist ? ["By " + p.trackArtist] : []) : [],
                     can: p ? [{ id: "play", label: p.isPlaying ? "Pause" : "Play" }, { id: "next", label: "Next" }, { id: "previous", label: "Previous" }] : [] };
        }
        case "folder": case "downloads":
            return { title: kind === "downloads" ? "Downloads" : base(folderDir) || "Folder", value: files.length ? fresh : 0, line: missing ? "This folder isn't there any more" : fresh > 0 ? fresh + " new" : files.length ? "Nothing new" : "Nothing here yet", place: folderDir, state: missing ? "off" : "ok",
                     items: files.map(n => ({ title: n, line: "", when: "", path: folderDir + "/" + n })), facets: [fresh + " new since yesterday"].concat(files.slice(0, 3)), can: missing ? [] : [{ id: "open", label: "Open the folder" }] };
        case "fixlist": {
            const l = B.asList(cfg.items) || [], left = l.filter(x => !x.done);
            return { title: "Fix list", value: left.length, line: !l.length ? "Nothing on the list" : left.length ? left.length + " to do" : "All done", progress: l.length ? 1 - left.length / l.length : -1, state: "ok", items: l.map(x => ({ title: x.text || "", line: "", when: "", done: x.done === true })), words: l.map(x => x.text || ""),
                     facets: l.map(x => (x.text || "") + (x.done ? " (done)" : "")), can: l.length ? [{ id: "tick", label: "Tick the next one" }] : [] };
        }
        case "note": {
            const w = String(cfg.text || "").split("\n").filter(x => x.trim() !== "");
            return { title: "Notes", line: w[0] || "Nothing written yet", words: w, state: "ok", facets: w.slice(0, 4), can: [] };
        }
        case "jump": {
            const l = DeskState.recent || [];
            return { title: "Jump back in", line: l.length ? "" : "What you open shows here", state: "ok", items: l.map(id => { const e = AppEntries.byId(id); return { title: e ? e.name : id, line: "", when: "", app: id }; }), facets: [], can: [] };
        }
        case "continue": {
            const l = BlockReads.games, g = l[0];
            return { title: g ? g.title : "Games", line: g ? "Played " + S.ago(g.lastPlayed, now.getTime()) : BlockReads.gamesRead ? "Nothing played yet" : "Looking…", state: g ? "ok" : "off", items: l.map(x => ({ title: x.title, line: "Played " + S.ago(x.lastPlayed, now.getTime()), when: "", game: x.id })),
                     facets: l.map(x => x.title + ": played " + S.ago(x.lastPlayed, now.getTime())), can: g ? [{ id: "play-game", label: "Play " + g.title }] : [{ id: "game-mode", label: "Open Game Mode" }] };
        }
        case "friends": {
            const l = BlockReads.friends ? BlockReads.friends.online : [];
            return { title: "Friends", value: l.length, line: BlockReads.friends === null ? "Looking…" : l.length ? l.length + " online" : "Nobody's online right now", state: l.length ? "ok" : "off", items: l.map(x => ({ title: x.name, line: x.game ? "in " + x.game : "online", when: "" })), facets: l.map(x => x.name + (x.game ? " is in " + x.game : " is online")), can: [] };
        }
        case "timer":
            return { title: cfg.label || "Timer", value: timerDone ? "Done" : mmss(remaining), line: endsAt > 0 ? "Counting down" : timerDone ? "Time's up" : "Not started", progress: endsAt > 0 ? 1 - remaining / Math.max(1, minutes * 60000) : timerDone ? 1 : 0, state: endsAt > 0 ? "busy" : timerDone ? "wait" : "off",
                     facets: [timerDone ? "Done" : mmss(remaining) + " left"], can: timerDone ? [{ id: "Reset", label: "Reset" }] : [{ id: "Start", label: endsAt > 0 ? "Pause" : "Start" }, { id: "+1 min", label: "+1 min" }] };
        case "app": {
            const id = String(cfg.app || (entry ? entry.id : "")), at = Number((DeskState.recentAt || {})[id] || (DeskState.recentAt || {})[id + ".desktop"] || 0) * 1000;
            if (!entry) return { title: cfg.title || "An app", line: id ? "Not installed" : cfg.role ? "No app for it yet" : "Pick an app in its options", state: "off", can: id || cfg.role ? [{ id: "store", label: "Get it in the Hearth Store" }] : [], facets: [] };
            return { title: cfg.title || entry.name, icon: entry.icon || "", value: waiting, line: waiting > 0 ? waiting + " waiting" : wins.length ? "Open now" : at > 0 ? "Opened " + S.ago(at, now.getTime()) : "Ready", state: waiting > 0 ? "wait" : wins.length ? "busy" : "ok",
                     facets: [wins.length ? wins.length + (wins.length === 1 ? " window open" : " windows open") : "Not open"].concat(waiting > 0 ? [waiting + " waiting"] : []).concat(at > 0 ? ["Opened " + S.ago(at, now.getTime())] : []), can: [{ id: "open-app", label: wins.length ? "Go to it" : "Open it" }] };
        }
        case "print": {
            const p = printer, s = p ? BlockReads.printerState[p.id] : null;
            if (BlockReads.printers === null) return { title: "Printer", line: "Looking…", state: "unknown", icon: "box" };
            if (!p) return { title: "Printer", line: "No 3D printer yet", state: "off", icon: "box", facets: [], can: [{ id: "page:printers3d", label: "Add a 3D printer" }] };
            const busy = s && ["printing", "paused", "heating"].indexOf(s.state) >= 0, file = s ? BlockReads.printName(s.file) : "";
            const pct = s && typeof s.progress === "number" ? Math.floor(s.progress) : -1, layers = s && s.layers ? "Layer " + (s.layer || 0) + " of " + s.layers : "";
            const left = s && typeof s.left === "number" ? S.mins(s.left) + " left" : "";
            return { title: cfg.title || "Printer", icon: "box", value: busy && pct >= 0 ? pct + "%" : "", progress: busy && pct >= 0 ? pct / 100 : -1,
                     line: !s ? (p.kind === "chiron" ? "Hearth can't see this one" : "Looking…") : s.ok !== true ? s.error || "It doesn't answer" : busy ? [file || s.stateText, s.state === "paused" ? "paused" : left].filter(x => !!x).join(", ") : s.state === "error" ? "Needs you" : s.state === "done" ? (file ? file + " is done" : "Finished") : s.stateText || "Ready",
                     state: !s ? "unknown" : s.ok !== true ? "off" : s.state === "printing" || s.state === "heating" ? "busy" : s.state === "paused" || s.state === "error" || s.state === "done" ? "wait" : "ok",
                     facets: (busy && pct >= 0 ? [pct + "% done" + (left ? ", " + left : "")] : s && s.ok ? [s.stateText || "Ready"] : []).concat(layers && busy ? [layers] : []).concat(file ? ["Printing " + file] : []).concat(s && s.camera ? ["What the camera sees"] : []),
                     items: busy ? BlockReads.jobs.filter(j => j.printer === p.id).map(jobItem) : [],
                     can: busy ? [{ id: s.state === "paused" ? "print-resume" : "print-pause", label: s.state === "paused" ? "Go on printing" : "Pause" }, { id: "print-cancel", label: "Stop the print", danger: true }, { id: "page:printers3d", label: "Your 3D printers" }] : [{ id: "page:printers3d", label: "Your 3D printers" }] };
        }
        case "jobs": {
            const l = BlockReads.jobs, j = l[0], known = l.filter(x => x.percent >= 0);
            return { title: j ? j.title : "Nothing moving", icon: "arrow-right", value: j && j.percent >= 0 ? j.percent + "%" : "", line: j ? S.jobLine(j) + (l.length > 1 ? " · " + (l.length - 1) + " more" : "") : "Copies, backups and prints show here", progress: known.length ? known[0].percent / 100 : -1, state: j ? "busy" : "off",
                     items: l.map(jobItem), facets: l.map(x => x.title + ": " + S.jobLine(x)), can: j ? jobCan(j) : [] };
        }
        case "battery": {
            const d = UPower.displayDevice, has = d !== null && d.isLaptopBattery === true, pct = has ? Math.round(d.percentage * 100) : 0, ch = has && d.state === UPowerDeviceState.Charging;
            return { title: "Battery", value: has ? pct + "%" : "", line: !has ? "This PC runs on mains power" : ch ? "Charging" : pct <= 15 ? "Plug it in soon" : "On battery", progress: has ? pct / 100 : -1, state: !has ? "off" : pct <= 15 && !ch ? "wait" : "ok", facets: has ? [pct + "%", ch ? "Charging" : "On battery"] : [], can: [{ id: "page:power", label: "Battery settings" }] };
        }
        }
        // Hearth Files' own (FilesHomeData)
        const x = FilesHomeData.data || {};
        switch (kind) {
        case "drive": {
            const d = x.drive;
            return { title: d ? d.label : "This drive", value: d ? gb(d.free) : "", line: d ? gb(d.free) + " free" : FilesHomeData.failed ? "Couldn't read the drive" : "Looking…", progress: d && d.total ? 1 - d.free / d.total : -1, state: !d ? "unknown" : d.total && d.free / d.total < 0.08 ? "wait" : "ok",
                     place: Quickshell.env("HOME"), facets: d ? [gb(d.free) + " free of " + gb(d.total)].concat((d.uses || []).map(u => u.name + " " + gb(u.size))) : [], can: [{ id: "open", label: "Open Files" }] };
        }
        case "newpics": {
            const p = x.newPictures || { count: 0, files: [], folder: "" };
            return { title: "Photos", value: p.count, line: p.count > 0 ? p.count + " new" : "Nothing new", state: p.count > 0 ? "ok" : "ok", place: p.folder || Quickshell.env("HOME") + "/Pictures", facets: [p.count + " new since you last looked"], can: [{ id: "pictures", label: "Look at them" }] };
        }
        case "bin": {
            const n = x.bin ? x.bin.count : 0;
            return { title: "Bin", value: n, line: !x.bin ? "Looking…" : n === 0 ? "Empty" : n + (n === 1 ? " thing in it" : " things in it"), state: n > 0 ? "ok" : "off", place: x.bin ? x.bin.path : "", facets: [n === 0 ? "It's empty" : n + " things in it"], can: [{ id: "open", label: "Open the Bin" }] };
        }
        case "quick": case "recent": case "tagged": case "network": {
            const l = kind === "quick" ? x.quick || [] : kind === "recent" ? x.recent || [] : kind === "tagged" ? x.tags || [] : x.network || [];
            return { title: name, value: l.length, line: l.length ? l.length + (kind === "recent" ? " files" : kind === "tagged" ? " tags" : " places") : "Nothing yet", state: "ok", items: l.map(q => ({ title: q.label || q.name || base(q.path), line: q.count !== undefined ? String(q.count) : "", when: "", path: kind === "tagged" ? "hearth:tag:" + q.name : q.path })), facets: l.slice(0, 4).map(q => q.label || q.name || base(q.path)), can: [] };
        }
        }
        return { title: name, line: meta ? meta.line : "", state: "unknown" };
    }
    function jobCan(j) {
        return (j.pause ? [{ id: j.held ? "job-resume" : "job-pause", label: j.held ? "Go on" : "Pause" }] : []).concat(j.cancel ? [{ id: "job-cancel", label: "Stop it", danger: true }] : []).concat([{ id: "jobs", label: "See what's running" }]);
    }

    // What a plain press does: the first thing it can do (a list's row: open that row).
    function open() { if (can.length) act(can[0].id); }
    function openItem(it) {
        if (!it) return;
        if (it.path) { if (kind === "folder" || kind === "downloads" || kind === "recent") Quickshell.execDetached(["xdg-open", it.path]); else FilesHomeData.open(it.path); }
        else if (it.app) { const e = AppEntries.byId(it.app); if (e) e.execute(); }
        else if (it.game) act("play-game", it.game);
        else open();
    }
    function act(id, arg) {
        const d = BlockReads.dir;
        if (id.indexOf("page:") === 0) { ipc(["settings", "page", id.slice(5)]); return; }
        switch (id) {
        case "today": ipc(["calendar", "toggle"]); break;
        case "weather": Quickshell.execDetached(["sh", "-c", "command -v hearth-weather >/dev/null && exec hearth-weather; exec hearth-store-app"]); break;
        case "tasks": ipc(["tasks", "open"]); break;
        case "jobs": ipc(["calendar", "open"]); break;
        case "open": FilesHomeData.open(place); break;
        case "pictures": FilesHomeData.picturesSeen(); FilesHomeData.open(place); break;
        case "play": if (player) player.togglePlaying(); break;
        case "next": if (player) player.next(); break;
        case "previous": if (player) player.previous(); break;
        case "tick": { const l = (B.asList(cfg.items) || []).map(x => Object.assign({}, x)); const i = arg !== undefined ? arg : l.findIndex(x => !x.done); if (l[i]) { l[i].done = !l[i].done; cfgSet("items", l); } break; }
        case "play-game": { const g = arg || (BlockReads.games[0] || {}).id; if (g) { DeskState.noteLaunch("game:" + g); Quickshell.execDetached(["python3", d + "/hearth-games", "play", g]); } break; }
        case "game-mode": Quickshell.execDetached(["nimbus-mode", "game"]); break;
        case "open-app":
            if (wins.length) { const at = wins.findIndex(w => w.activated); wins[(at + 1) % wins.length].activate(); }
            else if (entry) { DeskState.noteLaunch(entry.id); entry.execute(); }
            break;
        case "store": Quickshell.execDetached(["hearth-store-app"]); break;
        case "print-pause": if (printer) BlockReads.printerDo(printer.id, "pause"); break;
        case "print-resume": if (printer) BlockReads.printerDo(printer.id, "resume"); break;
        case "print-cancel": if (printer) BlockReads.printerDo(printer.id, "cancel"); break;
        case "job-pause": case "job-resume": case "job-cancel": { const j = arg || BlockReads.jobs[0]; if (j) BlockReads.jobDo(j, id.slice(4)); break; }
        case "Start": case "+1 min": case "Reset": timerPress(id); break;
        }
    }
}
