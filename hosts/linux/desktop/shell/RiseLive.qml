// What the bar, the dashboard and the swells of the new Hearth look and the Android style say, read live (red flag 18): the
// weather and today's plans, your phone, headphones, the 3D printer, brightness, a drive, CPU and memory. `open`: the
// dashboard shows (the fast readings run only then, red flag 19); a value that can't be read stays unknown and says so.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower

Item {
    id: live
    visible: false
    property bool open: false
    readonly property string dir: decodeURIComponent(Qt.resolvedUrl(".").toString().replace(/^file:\/\//, "")).replace(/\/$/, "")
    function parse(t) { try { return JSON.parse(t.trim().split("\n").pop() || "{}") || {}; } catch (e) { return {}; } }

    // ---- the weather (Hearth Weather's own summary) and your plans (Hearth Calendar)
    property var weather: ({})
    Process { id: wx; command: ["hearth-time", "--weather-summary"]; stdout: StdioCollector { onStreamFinished: live.weather = live.parse(text) } }
    Timer { interval: 600000; repeat: true; running: true; triggeredOnStart: true; onTriggered: { wx.running = true; ev.running = true; } }
    property var events: []
    property bool calendarHere: false
    Process { id: ev; command: ["python3", live.dir + "/hearth-widgets", "events"]; stdout: StdioCollector { onStreamFinished: { const r = live.parse(text); live.events = Array.isArray(r.events) ? r.events : []; } } }
    readonly property string sky: weather.day === false ? "moon" : /rain|drizzle|shower/i.test(weather.text || "") ? "rain" : /snow|sleet/i.test(weather.text || "") ? "snow" : /partly|mostly/i.test(weather.text || "") ? "partly" : /cloud|overcast|fog/i.test(weather.text || "") ? "cloud" : "sun"
    function dayOf(e) { return e.date || (e.start ? Qt.formatDate(new Date(e.start), "yyyy-MM-dd") : ""); }
    function plans(offset) { const d = new Date(); d.setDate(d.getDate() + offset); const k = Qt.formatDate(d, "yyyy-MM-dd"); return events.filter(e => dayOf(e) === k && (offset > 0 || !e.start || new Date(e.start).getTime() > Date.now() - 1800000)); }
    function when(e) { return e.start ? Qt.formatTime(new Date(e.start), Settings.clock24 ? "HH:mm" : "h:mm AP") : "All day"; }

    // ---- your phone (Phone link)
    property var phone: null
    property bool phoneAsked: false
    Process { id: ph; command: ["python3", live.dir + "/hearth-phone", "tile"]; stdout: StdioCollector { onStreamFinished: { const r = live.parse(text), l = r.phones || []; live.phone = l.find(p => p.reachable) || null; live.phoneAsked = true; } } }
    function pct(b) { return typeof b === "number" ? b : b && typeof b.percent === "number" ? b.percent : b && typeof b.charge === "number" ? b.charge : -1; }

    // ---- headphones (UPower has the battery of what's connected over Bluetooth)
    readonly property var headphones: {
        const l = UPower.devices ? UPower.devices.values : [];
        const h = l.find(x => x && !x.isLaptopBattery && (x.type === UPowerDeviceType.Headphones || x.type === UPowerDeviceType.Headset) && x.percentage > 0);
        return h ? { name: h.model || "Headphones", pct: Math.round(h.percentage * 100) } : null;
    }

    // ---- the PC
    property int brightness: -1
    Process { id: br; command: ["brightnessctl", "-m", "-c", "backlight"]; stdout: StdioCollector { onStreamFinished: { const f = text.trim().split("\n")[0].split(","); live.brightness = f.length >= 4 ? parseInt(f[3]) : -1; } } }
    function setBrightness(v) { brightness = Math.max(1, Math.min(100, Math.round(v * 100))); Quickshell.execDetached(["brightnessctl", "-q", "-c", "backlight", "set", brightness + "%"]); }
    property int drive: -1
    Process { id: df; command: ["df", "--output=pcent", Quickshell.env("HOME") || "/"]; stdout: StdioCollector { onStreamFinished: { const n = parseInt((text.trim().split("\n").pop() || "").replace("%", "")); live.drive = isNaN(n) ? -1 : n; } } }
    Stats { id: st; running: live.open }
    readonly property int cpu: st.cpu
    readonly property int gpu: st.gpu
    readonly property int memory: st.ram >= 0 && st.ramTotal > 0 ? Math.round(st.ram / st.ramTotal * 100) : -1
    onOpenChanged: if (open) { br.running = true; df.running = true; ph.running = true; ev.running = true; }

    // ---- sound
    PwObjectTracker { objects: [Pipewire.defaultAudioSink] }
    readonly property var audio: Pipewire.defaultAudioSink ? Pipewire.defaultAudioSink.audio : null
    function setVolume(v) { if (audio) { audio.muted = false; audio.volume = v * Buttons.maxVolume; } }

    // ---- what's playing
    readonly property var player: Mpris.players.values.find(p => p.isPlaying) || Mpris.players.values.find(p => p.canControl && p.trackTitle) || null
    property real pos: 0
    Timer { interval: 1000; repeat: true; triggeredOnStart: true; running: live.open && !!live.player; onTriggered: live.pos = live.player && live.player.positionSupported ? live.player.position : 0 }
    readonly property real played: player && player.lengthSupported && player.length > 0 ? Math.min(1, pos / player.length) : -1
    readonly property string song: player ? player.trackTitle || player.identity || "" : ""
    readonly property string who: player ? [player.trackArtist, player.identity].filter(x => !!x).join(" · ") : ""

    // ---- the 3D printer, asked only when you have one Hearth can ask: every 2 minutes, every 20 seconds while it prints
    property string printerId: ""
    property string printerName: ""
    property var printing: null             // { file, pct, left (seconds, -1) } while it prints
    Process { id: prl; command: ["python3", live.dir + "/hearth_printers.py", "list"]; stdout: StdioCollector { onStreamFinished: {
        const r = live.parse(text), l = (r.printers || []).filter(p => p.kind === "flashforge-5m"), one = l.find(p => p.id === r.default) || l[0];
        live.printerId = one ? one.id : ""; live.printerName = one ? one.name || "3D printer" : "";
        if (one) prs.running = true; else live.printing = null;
    } } }
    Process { id: prs; command: ["python3", live.dir + "/hearth_printers.py", "state", live.printerId]; stdout: StdioCollector { onStreamFinished: {
        const s = live.parse(text);
        live.printing = ["printing", "paused", "heating"].indexOf(s.state) >= 0 && typeof s.progress === "number" ? { file: String(s.file || live.printerName).replace(/\.(gcode|3mf|gx)$/i, ""), pct: Math.round(s.progress), left: typeof s.left === "number" ? s.left : -1 } : null;
    } } }
    Timer { interval: live.printing ? 20000 : 120000; repeat: true; running: live.printerId !== ""; onTriggered: if (!prs.running) prs.running = true }
    Timer { interval: 900000; repeat: true; running: true; triggeredOnStart: true; onTriggered: if (!prl.running) prl.running = true }
}
