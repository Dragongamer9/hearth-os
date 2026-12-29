// Things plugged in (1.14, KDE's removable-storage actions and USB device notices, in Hearth's way). Listens to udev
// (udevadm monitor, read only) for:
//  - a USB drive or memory card with files on it: what Settings › Bluetooth & devices › Removable drives says
//    (Settings.removable.storage: "ask" (the default) shows Open / Not now, "open" mounts it and opens it in Files,
//    "nothing" leaves it in Files' sidebar). Mounting is udisks' (hearth-files mount), as Files does it.
//  - a USB device this account hasn't seen before: one notice with its name and kind (Settings.usbNotify), each device
//    once (~/.local/state/nimbus/usb-seen.json, state). Where USBGuard runs and has blocked it, the notice asks Allow
//    once / Allow always / Keep blocked (hearth-usbdev; Hearth itself never blocks anything).
// Nothing here runs at start-up for what's already plugged in. Loaded by shell.qml by file name: a problem here only
// loses these notices.
import QtQuick
import Quickshell
import Quickshell.Io

Scope {
    id: dw
    property var dialog: null
    property var openFiles: null             // (path) => Files opened there
    property var settings: null
    readonly property string files: decodeURIComponent(Qt.resolvedUrl("hearth-files").toString().replace(/^file:\/\//, ""))
    readonly property string usbdev: decodeURIComponent(Qt.resolvedUrl("hearth-usbdev").toString().replace(/^file:\/\//, ""))
    readonly property string seenPath: Quickshell.env("HOME") + "/.local/state/nimbus/usb-seen.json"
    property var seen: ({})
    property bool started: false
    Timer { interval: 15000; running: true; onTriggered: dw.started = true }   // what's there at sign-in isn't news
    SettingsWriter { id: writer; path: dw.seenPath }
    FileView {
        path: dw.seenPath
        onLoaded: { try { const o = JSON.parse(text()); dw.seen = o && typeof o === "object" ? o : {}; } catch (e) { dw.seen = {}; } }
    }
    property var ev: ({})
    Process {
        id: mon
        running: true
        command: ["udevadm", "monitor", "--udev", "--property", "--subsystem-match=block", "--subsystem-match=usb"]
        stdout: SplitParser {
            // An event ends with an empty line, but SplitParser gives none when two line ends come at once (it steps over the
            // second, or puts it before the next line): the next event's first line, or a moment without a word, ends it too.
            onRead: l => {
                const t = l.trim();
                if (t === "" || l.startsWith("\n") || t.startsWith("UDEV ")) dw.eventEnds();
                if (t === "") return;
                const i = t.indexOf("=");
                if (i > 0 && !t.startsWith("UDEV ")) { const e = dw.ev; e[t.slice(0, i)] = t.slice(i + 1); dw.ev = e; quiet.restart(); }
            }
        }
        onExited: code => { if (code !== 0 && code !== 15) restart.start(); }
    }
    Timer { id: quiet; interval: 120; onTriggered: dw.eventEnds() }
    function eventEnds() { const e = dw.ev; dw.ev = {}; quiet.stop(); if (e.ACTION) dw.handle(e); }
    Timer { id: restart; interval: 30000; onTriggered: mon.running = true }

    function handle(e) {
        // (the question about a blocked device goes away by itself when the device is allowed somewhere else, or pulled out)
        if (dw.asking && e.SUBSYSTEM === "usb" && ((e.ACTION === "remove" && e.DEVPATH === dw.asking) || (e.ACTION === "add" && (e.DEVPATH || "").startsWith(dw.asking + "/")))) stillBlocked.look(false);
        if (dw.askingDrive && e.SUBSYSTEM === "block" && e.ACTION === "remove" && e.DEVPATH === dw.askingDrive) {
            dw.askingDrive = "";            // pulled out before you answered: nothing left to open
            if (dw.dialog && dw.dialog.shown && dw.dialog.done === dw.openIt) dw.dialog.cancel();
        }
        if (!started || e.ACTION !== "add") return;
        if (e.SUBSYSTEM === "block") drive(e);
        else if (e.SUBSYSTEM === "usb" && e.DEVTYPE === "usb_device") usb(e);
    }
    // ---- drives
    function drive(e) {
        if (e.ID_FS_USAGE !== "filesystem" || !e.DEVNAME) return;
        const removable = e.ID_BUS === "usb" || e.ID_DRIVE_FLASH_SD === "1" || e.ID_DRIVE_MEDIA_FLASH_SD === "1" || e.ID_DRIVE_FLASH === "1";
        if (!removable || e.UDISKS_IGNORE === "1") return;
        const what = (Settings.removable && Settings.removable.storage) || "ask";
        if (what === "nothing") return;
        const name = e.ID_FS_LABEL || e.ID_MODEL || "USB drive";
        if (what === "open") { mount(e.DEVNAME, true); return; }
        if (!dialog) return;
        askingDrive = e.DEVPATH || ""; askingDev = e.DEVNAME;
        dialog.confirm(null, name + " is plugged in", "Open it in Files? (Settings › Removable drives says what happens next time.)", "Open", dw.openIt);
    }
    property string askingDrive: ""       // the drive the question on the screen is about: its place under /sys, and its name in /dev
    property string askingDev: ""
    readonly property var openIt: () => dw.mount(dw.askingDev, true)
    function mount(dev, open) {
        mounter.command = ["python3", dw.files, "mount", dev];
        mounter.open = open;
        if (!mounter.running) mounter.running = true;
    }
    Process {
        id: mounter
        property bool open: false
        stdout: StdioCollector {
            onStreamFinished: {
                try { const r = JSON.parse(text.trim().split("\n").pop()); if (r.path && mounter.open && dw.openFiles) dw.openFiles(r.path); }
                catch (e) { SettingsNav.toast("Couldn't open the drive"); }
            }
        }
    }
    // ---- USB devices
    function usb(e) {
        const vp = (e.ID_VENDOR_ID || "") + ":" + (e.ID_MODEL_ID || "");
        if (vp === ":" || /:09/.test(e.ID_USB_INTERFACES || "")) return;   // hubs
        const name = (e.ID_MODEL_FROM_DATABASE || e.ID_MODEL || "USB device").replace(/_/g, " ");
        const kind = /:0301/.test(e.ID_USB_INTERFACES || "") ? "keyboard" : /:0302/.test(e.ID_USB_INTERFACES || "") ? "mouse" : /:03/.test(e.ID_USB_INTERFACES || "") ? "input device"
            : /:08/.test(e.ID_USB_INTERFACES || "") ? "drive" : /:0e/.test(e.ID_USB_INTERFACES || "") ? "webcam" : /:01/.test(e.ID_USB_INTERFACES || "") ? "sound device" : /:06/.test(e.ID_USB_INTERFACES || "") ? "camera or phone" : "device";
        // It's blocked (the kernel's authorized flag is 0): ask, whatever the notice switch says. Whoever blocks it (USBGuard, hearth-sys) does
        // so a moment after udev has told of it, so this looks a moment later still: looked at straight away, it hardly ever asked.
        if (e.DEVPATH) { guardCheck.fresh = guardCheck.fresh.concat([{ dev: e.DEVPATH, name: name, vp: vp }]); guardLater.restart(); }
        if (!Settings.usbNotify || dw.seen[vp]) return;
        const ch = {}; ch[vp] = name; writer.merge(ch); dw.seen = Object.assign({}, dw.seen, ch);
        tell.command = ["notify-send", "-a", "Hearth", "-i", "drive-removable-media", "-A", "open=USB devices", "New USB " + kind + ": " + name, "Plugged in for the first time on this PC."];
        if (!tell.running) tell.running = true;
    }
    Process { id: tell; stdout: SplitParser { onRead: l => { if (l.trim() === "open" && dw.settings) dw.settings.open("usb-devices"); } } }
    Timer { id: guardLater; interval: 1500; onTriggered: guardCheck.look() }
    Process {
        id: guardCheck
        property var fresh: []        // plugged in just now, not looked at yet
        property var looking: []
        function look() {
            if (running) { guardLater.restart(); return; }
            looking = fresh; fresh = [];
            command = ["sh", "-c", 'for d; do cat "/sys$d/authorized" 2>/dev/null || echo gone; done', "sh"].concat(looking.map(x => x.dev));
            running = true;
        }
        stdout: StdioCollector {
            onStreamFinished: {
                const says = text.split("\n"), d = guardCheck.looking.find((x, i) => says[i] === "0");
                if (!d || !dw.dialog) return;
                allow.vp = d.vp; dw.asking = d.dev;
                dw.dialog.confirm(null, "Allow " + d.name + "?", "This USB device is blocked. Allow it if you plugged it in yourself; it can be allowed for good in Settings › USB devices.",
                    "Allow", dw.allowIt);
            }
        }
    }
    // The device the question on the screen is about (its place under /sys), and its Allow. A password is asked for only
    // when the device is still there and still blocked at that moment.
    property string asking: ""
    readonly property var allowIt: () => stillBlocked.look(true)
    Process {
        id: stillBlocked
        property bool pressed: false
        function look(p) { pressed = p || (running && pressed); command = ["sh", "-c", 'cat "/sys$1/authorized" 2>/dev/null', "sh", dw.asking]; running = true; }
        stdout: StdioCollector {
            onStreamFinished: {
                const blocked = text.trim() === "0", pressed = stillBlocked.pressed;
                stillBlocked.pressed = false;
                if (blocked) { if (pressed && !allow.running) allow.running = true; return; }
                dw.asking = "";
                if (pressed) SettingsNav.toast("That USB device is already allowed, or it was unplugged");
                else if (dw.dialog && dw.dialog.shown && dw.dialog.done === dw.allowIt) dw.dialog.cancel();
            }
        }
    }
    // Allow once: usbguard's id for the device, then allow-device.
    Process {
        id: allow
        property string vp: ""
        command: ["sh", "-c", 'id=$(usbguard list-devices 2>/dev/null | awk -v vp="$1" \'$2=="block" && $4==vp {sub(":","",$1); print $1; exit}\'); [ -n "$id" ] && exec python3 "$2" allow "$id"', "sh", allow.vp, dw.usbdev]
    }
    IpcHandler {
        target: "devicewatch"
        function drive(dev: string, label: string): void { dw.started = true; dw.drive({ ACTION: "add", SUBSYSTEM: "block", ID_FS_USAGE: "filesystem", ID_BUS: "usb", DEVNAME: dev, ID_FS_LABEL: label }); }
    }
}
