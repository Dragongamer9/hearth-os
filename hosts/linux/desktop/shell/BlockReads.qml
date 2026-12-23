pragma Singleton

// What blocks know, read once for all of them (docs/BLOCKS.md "What a block knows, and its shape"). Each reading runs
// only while a block that needs it is on screen (watch), so ten clocks and a departure board are one reading, and a
// shape that isn't shown reads nothing at all (red flag 19). BlockKnows.qml turns these into one block's fields.
//   BlockReads.watch("weather", true)    a block that shows it came on screen (false: it went)
//   BlockReads.weather                   the last answer; it stays while nothing watches, and is read again when shown
import QtQuick
import Quickshell
import Quickshell.Io

Singleton {
    id: rd
    readonly property string dir: Quickshell.shellDir
    property var watching: ({})                       // reading → how many blocks on screen need it
    function watch(name, on) {
        const w = Object.assign({}, watching);
        w[name] = Math.max(0, (w[name] || 0) + (on ? 1 : -1));
        watching = w;
        if (name === "files") FilesHomeData.watch(on);   // (Hearth Files' own blocks: read once already)
    }
    function on(name) { return (watching[name] || 0) > 0; }
    function last(text) { return text.trim().split("\n").pop() || "{}"; }

    // ---- the time, to the minute
    property date now: new Date()
    Timer { interval: 1000 * (60 - new Date().getSeconds()); repeat: true; running: rd.on("time"); onRunningChanged: if (running) { rd.now = new Date(); interval = 1000 * (60 - rd.now.getSeconds()); } onTriggered: { rd.now = new Date(); interval = 60000; } }

    // ---- the weather (Hearth Weather's place), every 10 minutes
    property var weather: ({})
    property bool weatherRead: false
    Process {
        id: weatherP
        command: ["hearth-time", "--weather-summary"]
        stdout: StdioCollector { onStreamFinished: { try { rd.weather = JSON.parse(rd.last(text)); } catch (e) { rd.weather = {}; } rd.weatherRead = true; } }
    }
    Timer { interval: 600000; repeat: true; triggeredOnStart: true; running: rd.on("weather"); onTriggered: weatherP.running = true }

    // ---- your calendar (Hearth Time and the accounts), every 5 minutes
    property var events: []
    property bool eventsRead: false
    Process {
        id: eventsP
        command: ["python3", rd.dir + "/hearth-widgets", "events"]
        stdout: StdioCollector { onStreamFinished: { try { rd.events = JSON.parse(text.trim().split("\n").pop()).events || []; } catch (e) { rd.events = []; } rd.eventsRead = true; } }
    }
    Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: rd.on("events"); onTriggered: eventsP.running = true }

    // ---- your PCs (Hearth Link), every minute
    property var link: null
    property bool linkDown: false
    property double linkAt: 0
    Process {
        id: linkP
        command: ["python3", rd.dir + "/hearth-link-settings", "status"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(rd.last(text)); rd.link = r.error ? null : r; rd.linkDown = !!r.error; } catch (e) { rd.link = null; rd.linkDown = true; } rd.linkAt = Date.now(); } }
    }
    Timer { interval: 60000; repeat: true; triggeredOnStart: true; running: rd.on("link"); onTriggered: if (!linkP.running) linkP.running = true }

    // ---- this PC (Task Manager's numbers), every 4 seconds
    property var sample: null
    Process {
        id: sampleP
        command: ["python3", rd.dir + "/hearth-tasks", "sample"]
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const o = JSON.parse(text.trim().split("\n").pop()), t = o.totals || {}, g = (o.gpus || [])[0];
                    rd.sample = { cpu: t.cpu || 0, gpu: g ? (t.gpu || g.busy || 0) : -1, memUsed: o.mem ? o.mem.used : 0, memPct: o.mem && o.mem.total ? o.mem.used / o.mem.total * 100 : 0 };
                } catch (e) {}
            }
        }
    }
    Timer { interval: 4000; repeat: true; triggeredOnStart: true; running: rd.on("sample"); onTriggered: sampleP.running = true }

    // ---- the games you played last, and friends (Steam's list on this PC), every 5 minutes
    property var games: []
    property bool gamesRead: false
    property var friends: null                        // null: not read yet; { online: [...] }
    Process {
        id: gamesP
        command: ["python3", rd.dir + "/hearth-games", "recent"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "[]"); rd.games = Array.isArray(r) ? r : []; } catch (e) { rd.games = []; } rd.gamesRead = true; } }
    }
    Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: rd.on("games"); onTriggered: if (!gamesP.running) gamesP.running = true }
    Process {
        id: friendsP
        command: ["python3", rd.dir + "/hearth-lockscreen", "friends"]
        stdout: StdioCollector { onStreamFinished: { try { const v = JSON.parse(rd.last(text)); rd.friends = v && Array.isArray(v.online) ? v : { online: [] }; } catch (e) { rd.friends = { online: [] }; } } }
    }
    Timer { interval: 300000; repeat: true; triggeredOnStart: true; running: rd.on("friends"); onTriggered: if (!friendsP.running) friendsP.running = true }

    // ---- your 3D printers (hearth_printers.py, what Settings › 3D printers shows): the list, then each one that can say
    // how it's doing. Every 15 seconds while one prints, else every 2 minutes.
    property var printers: null                       // null: not read yet; [{ id, name, kind }]
    property var printerState: ({})                   // id → its live state
    property string printerFirst: ""
    readonly property bool printing: Object.keys(printerState).some(k => ["printing", "paused", "heating"].indexOf(printerState[k].state) >= 0)
    property var printerAsk: []
    function printerRead() { if (!printersP.running && !printerP.running) printersP.running = true; }
    function printerNext() { if (!printerAsk.length) return; const id = printerAsk[0]; printerAsk = printerAsk.slice(1); printerP.command = ["python3", dir + "/hearth_printers.py", "state", id]; printerP.running = true; }
    function printerDo(id, what) {                    // pause | resume | cancel: what it does after is read back (red flag 18)
        if (printerC.running) return;
        printerC.command = ["python3", dir + "/hearth_printers.py", "control", id, what]; printerC.running = true;
    }
    Process {
        id: printersP
        command: ["python3", rd.dir + "/hearth_printers.py", "list"]
        stdout: StdioCollector {
            onStreamFinished: {
                let r = null;
                try { r = JSON.parse(rd.last(text)); } catch (e) {}
                rd.printers = r && Array.isArray(r.printers) ? r.printers : [];
                rd.printerFirst = r ? r.default || "" : "";
                rd.printerAsk = rd.printers.filter(p => p.kind !== "chiron").map(p => p.id);
                const keep = {}; for (const id of rd.printerAsk) if (rd.printerState[id]) keep[id] = rd.printerState[id];
                rd.printerState = keep;
            }
        }
        onExited: rd.printerNext()
    }
    function printerTake(text) { try { const s = JSON.parse(last(text)); if (s && s.id) { const o = Object.assign({}, printerState); o[s.id] = s; printerState = o; } return s; } catch (e) { return null; } }
    Process { id: printerP; stdout: StdioCollector { onStreamFinished: rd.printerTake(text) } onExited: rd.printerNext() }
    Process {
        id: printerC
        stdout: StdioCollector {
            onStreamFinished: {
                let r = null;
                try { r = JSON.parse(rd.last(text)); } catch (e) {}
                if (!r || r.ok !== true) SettingsNav.toast((r && r.error) || "The printer didn't answer");
                else { if (r.state && r.state.id) { const o = Object.assign({}, rd.printerState); o[r.state.id] = r.state; rd.printerState = o; } if (r.took === false) SettingsNav.toast("The printer didn't do that. Look at its screen"); }
            }
        }
    }
    Timer { interval: rd.printing ? 15000 : 120000; repeat: true; triggeredOnStart: true; running: rd.on("printers"); onTriggered: rd.printerRead() }

    // ---- what's going on right now: copies and downloads (NotifyHub, and Hearth Files' own copy), the home server's
    // backup, a print. Nothing is asked here but whether a backup that says it's running really is (red flag 18).
    property var filesJob: null                       // FileManager.qml's job: { verb, count, name, destName, done, total, speed }
    property bool backupSays: false
    property bool backupOn: false
    readonly property bool wantsJobs: on("jobs")
    onWantsJobsChanged: if (wantsJobs) backupFile.reload()
    FileView {
        id: backupFile
        path: "/var/lib/hearth/home-server-backups.json"
        printErrors: false                            // (no home server here: no backup to show)
        watchChanges: true
        onFileChanged: if (rd.wantsJobs) reload()
        onLoaded: { let j = {}; try { j = JSON.parse(text()).jobs || {}; } catch (e) {} rd.backupSays = Object.keys(j).some(k => j[k] && j[k].running === true); if (!rd.backupSays) rd.backupOn = false; else backupCheck.running = true; }
        onLoadFailed: { rd.backupSays = false; rd.backupOn = false; }
    }
    Process {
        id: backupCheck
        command: ["sh", "-c", "systemctl list-units --no-legend --plain --state=active,activating 'hearth-home-server-backup*.service' 2>/dev/null | grep -c ."]
        stdout: StdioCollector { onStreamFinished: rd.backupOn = rd.backupSays && parseInt(text.trim() || "0") > 0 }
    }
    Timer { interval: 20000; repeat: true; running: rd.wantsJobs && rd.backupSays; onTriggered: { backupFile.reload(); } }
    // [{ id, what: "backup" | "copy" | "print", title, percent (-1: not known), left (seconds, -1: not known), to, pause, cancel }]
    readonly property var jobs: {
        const out = [];
        if (backupOn) out.push({ id: "backup", what: "backup", title: "Backup", percent: -1, left: -1, to: "backup", held: false });
        const f = filesJob;
        if (f) out.push({ id: "files", what: "copy", title: ({ copy: "Copying", move: "Moving", compress: "Compressing", extract: "Unpacking" })[f.verb] || "Files", percent: f.total > 0 ? Math.min(100, Math.floor(f.done / f.total * 100)) : -1,
                          left: f.speed > 0 && f.total > 0 ? Math.round((f.total - f.done) / f.speed) : -1, to: f.destName || f.name || "files", held: false });
        for (const j of NotifyHub.runningJobs)
            out.push({ id: "job:" + j.id, job: j.id, what: /back ?up/i.test(j.title + " " + j.app) ? "backup" : "copy", title: j.title || "Copying", percent: j.percent >= 0 ? j.percent : -1,
                       left: j.unit === "bytes" && j.speed > 0 && j.total > 0 ? Math.round((j.total - j.processed) / j.speed) : -1, to: String(j.dest || "").replace(/\/$/, "").split("/").pop() || j.app || "files",
                       held: j.suspended === true, pause: j.suspendable === true, cancel: j.killable === true });
        for (const id in printerState) {
            const s = printerState[id];
            if (["printing", "paused", "heating"].indexOf(s.state) < 0) continue;
            out.push({ id: "print:" + id, printer: id, what: "print", title: "Print", file: printName(s.file), percent: typeof s.progress === "number" ? Math.floor(s.progress) : -1, left: typeof s.left === "number" ? s.left : -1, to: "bench",
                       held: s.state === "paused", pause: true, cancel: true });
        }
        return out;
    }
    function printName(f) { return String(f || "").split("/").pop().replace(/\.(gcode|gx|3mf|g)$/i, "").replace(/[_-]+/g, " ").trim(); }
    function jobDo(j, what) {                         // pause | resume | cancel
        if (j.printer) printerDo(j.printer, what);
        else if (j.job !== undefined) NotifyHub.jobAction(j.job, what === "pause" ? "suspend" : what);
    }
}
