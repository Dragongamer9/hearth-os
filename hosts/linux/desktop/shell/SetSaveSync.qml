// Hearth Settings › Your devices › Saves (red flag 24: Hearth's own section; the Rust Settings' cats/savesync.rs is the
// same page). Game saves between your own devices (hosts/hearth-link savesync.rs): one PC keeps them, every other
// device of yours sends its saves there and gets the newest, after each game, at sign-in, after sleep and every 15
// minutes. Everything here is asked live from Hearth Link (red flag 18): this device's switch, the PC that keeps the
// saves (answering or not, asked now), every device's last sync, and every game: synced, waiting, not sent yet, or
// two different saves to pick from (Keep this device's, Keep the other one, Keep both). Every problem says what's
// wrong with Try again (red flag 20). Opening the page writes nothing; the switch is in Changed lately with Undo.
import QtQuick
import QtQuick.Layouts
import Quickshell

SetPage {
    id: page
    title: "Saves"
    property var st: null
    property string msg: ""
    property bool bad: false
    property string err: ""
    SetJob { id: job; helper: "hearth-link-settings" }
    function load() { job.run(["saves-status"], r => { page.st = r; page.err = ""; }, e => { page.err = e; }); }
    function did(args, said, label) {
        page.msg = ""; page.bad = false;
        job.run(args, r => { page.st = r; page.msg = said; page.bad = false; }, e => { page.msg = e + ". Try again."; page.bad = true; }, "", label);
    }
    function ago(ms) {
        if (!ms) return "never";
        const s = Math.max(0, (Date.now() - ms) / 1000);
        return s < 60 ? "just now" : s < 3600 ? Math.round(s / 60) + " min ago" : s < 86400 ? Math.round(s / 3600) + " h ago" : new Date(ms).toLocaleDateString();
    }
    function when(ms) { return ms ? new Date(ms).toLocaleString(Qt.locale(), Locale.ShortFormat) : "unknown"; }
    function size(b) { return !b ? "0 KB" : b >= 1048576 ? (b / 1048576).toFixed(1) + " MB" : Math.max(1, Math.round(b / 1024)) + " KB"; }
    Component.onCompleted: load()
    // live while it's open (the other devices change it too)
    Timer { interval: 10000; repeat: true; running: page.visible && !job.busy; onTriggered: page.load() }

    SetCardGroup {
        title: "This device"
        SetRow {   // couldn't ask Hearth Link (red flag 20)
            visible: !page.st && page.err !== ""
            icon: "restart"; title: "Couldn't check your saves"
            sub: page.err + " · Try again"
            onActivated: { page.err = ""; page.load(); }
        }
        SetRow { visible: !page.st && page.err === ""; icon: "sync"; interactive: false; title: "Checking…"; sub: "" }
        SetSwitch {
            visible: !!page.st
            icon: "sync"; title: "Sync my game saves"
            interactive: !!page.st && !job.busy
            checked: !!page.st && !!page.st.on
            sub: !page.st ? "" : !page.st.readable ? page.st.problem
                : page.st.on ? "Your saves go to the PC that keeps them after each game, at sign-in, after sleep and every 15 minutes, and the newest come back. Never while a game runs."
                : page.st.looking ? "Looking for the PC that keeps your saves… or pick it below."
                : "Off on this device: its saves stay here."
            onToggled: v => page.did(["saves-set", v ? "on" : "off"], v ? "Save sync is on ✓" : "Save sync is off on this device ✓", "Saving…")
        }
        SetChoice {
            visible: !!page.st && page.st.candidates && page.st.candidates.length > 0
            icon: "desktops"; title: "The PC that keeps your saves"
            sub: !page.st ? "" : page.st.holderId === "" ? "Not picked yet" : "One of your desktops keeps every device's saves; it's woken when there's a save to send"
            options: !page.st ? [] : page.st.candidates.map(c => ({ value: c.id, label: c.name }))
            current: page.st ? page.st.holderId : ""
            onChosen: v => page.did(["saves-holder", v], "Your saves sync with " + (page.st.candidates.find(c => c.id === v) || { name: v }).name + " ✓", "Saving…")
        }
        SetRow {
            visible: !!page.st && !!page.st.on && !!page.st.holder
            icon: page.st && page.st.holder && page.st.holder.online ? "check" : "warn"
            title: !page.st || !page.st.holder ? "" : page.st.holder.me ? "This PC keeps your saves" : (page.st.holder.online ? page.st.holder.name + " is answering" : page.st.holder.name + " isn't answering")
            sub: !page.st ? "" : (page.st.liveError || (page.st.last && page.st.last.error) || ("Last synced " + page.ago(page.st.last && page.st.last.at)))
            chip: page.st && page.st.holder && !page.st.holder.online ? "Try again" : ""
            onActivated: page.did(["saves-now"], "Synced ✓", "Syncing…")
        }
        SetRow {
            visible: !!page.st && !!page.st.on && !page.st.holder && !!page.st.problem
            icon: "warn"; title: page.st ? page.st.problem : ""; sub: "Pick it above, then Sync now"
        }
        SetRow {
            visible: !!page.st && !!page.st.on && !!page.st.holder
            icon: "sync"; title: job.busy && job.what === "Syncing…" ? "Syncing…" : "Sync now"
            sub: page.st && page.st.syncing ? "Hearth is syncing right now" : "Checks every game now (waits if a game is running)"
            onActivated: if (!job.busy) page.did(["saves-now"], "Synced ✓", "Syncing…")
        }
        Text {
            visible: page.msg !== ""
            Layout.fillWidth: true; Layout.leftMargin: 4
            text: page.msg
            color: page.bad ? Theme.danger : Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.WordWrap
        }
    }

    SetCardGroup {
        title: "Your devices"
        visible: !!page.st && !!page.st.on && !!page.st.holder
        Repeater {
            model: page.st && page.st.devices ? page.st.devices : []
            delegate: SetRow {
                required property var modelData
                interactive: false
                icon: modelData.me ? "desktops" : "cpu"
                title: (modelData.name || "A device") + (modelData.me ? " (keeps the saves)" : "")
                sub: (modelData.error ? modelData.error : "Last synced " + page.ago(modelData.at))
                     + (modelData.pending ? " · " + modelData.pending + " waiting to be sent" : "")
                     + (modelData.conflicts ? " · " + modelData.conflicts + " to pick" : "")
                chip: modelData.conflicts ? "Pick" : modelData.pending ? "Waiting" : modelData.error ? "Problem" : "OK"
                chipKind: modelData.conflicts || modelData.error ? "warn" : "ok"
            }
        }
        SetRow {
            visible: !!page.st && !page.st.devices
            icon: "warn"; interactive: false
            title: "Your other devices can't be shown right now"
            sub: "The PC that keeps your saves isn't answering: they show here once it does"
        }
    }

    SetCardGroup {
        title: "Games"
        visible: !!page.st && !!page.st.on
        SetRow {
            visible: !!page.st && page.st.games.length === 0
            icon: "info"; interactive: false; title: "No saves synced yet"
            sub: "Games with saves on this device show here after the first sync"
        }
        Repeater {
            model: page.st ? page.st.games : []
            delegate: ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 4
                SetRow {
                    Layout.fillWidth: true
                    interactive: false
                    icon: modelData.state === "conflict" ? "warn" : modelData.state === "error" ? "warn" : "pad"
                    title: modelData.title || modelData.id
                    sub: modelData.state === "conflict" ? "Two different saves: this device's (" + page.when(modelData.conflict.local.at) + ", " + page.size(modelData.conflict.local.size) + ") and "
                             + (modelData.conflict.server.fromName || "the other one") + "'s (" + page.when(modelData.conflict.server.at) + ", " + page.size(modelData.conflict.server.size) + "). Both are kept until you pick"
                        : modelData.state === "pending" ? (modelData.why || "Not sent yet: it goes when the PC that keeps your saves answers")
                        : modelData.state === "sending" ? "Sending…"
                        : modelData.state === "waiting" || modelData.state === "error" ? (modelData.why || "")
                        : "Synced " + page.ago(modelData.at) + (modelData.from ? " · from " + modelData.from : "")
                    chip: modelData.state === "conflict" ? "Pick one" : modelData.state === "pending" ? "Waiting" : modelData.state === "error" ? "Problem" : modelData.state === "waiting" ? "Later" : ""
                    chipKind: modelData.state === "conflict" || modelData.state === "error" ? "warn" : "ok"
                }
                RowLayout {
                    visible: modelData.state === "conflict" || modelData.state === "error"
                    Layout.leftMargin: 56
                    spacing: 8
                    SetButton { visible: modelData.state === "conflict"; primary: true; text: "Keep this device's"; onActivated: page.did(["saves-keep", modelData.id, "local"], "Kept this device's save ✓ (the other one is kept on the PC that keeps your saves)", "Saving…") }
                    SetButton { visible: modelData.state === "conflict"; text: "Keep the other one"; onActivated: page.did(["saves-keep", modelData.id, "server"], "Took the other save ✓ (this device's is backed up)", "Saving…") }
                    SetButton { visible: modelData.state === "conflict"; text: "Keep both"; onActivated: page.did(["saves-keep", modelData.id, "both"], "Kept both ✓ (the other one is in Saved Games › Hearth save copies)", "Saving…") }
                    SetButton { visible: modelData.state === "error"; icon: "restart"; text: "Try again"; onActivated: page.did(["saves-now"], "Synced ✓", "Syncing…") }
                }
            }
        }
        SetRow {
            visible: !!page.st && page.st.elsewhere > 0
            icon: "info"; interactive: false
            title: page.st ? page.st.elsewhere + " more on your other devices" : ""
            sub: "Their saves come here once they're installed and started on this device"
        }
    }

    SetCardGroup {
        title: "How it works"
        SetRow {
            icon: "info"; interactive: false; title: "What's synced"
            sub: "Every game Hearth finds saves for: Steam, Epic and GOG (with or without their own cloud saves), native Linux games and emulators. Only saves at rest: never while a game runs, while Steam syncs its cloud, or while a save is being written. When Steam asks which save to keep, Steam's answer wins."
        }
        SetRow {
            icon: "info"; interactive: false; title: "Nothing is overwritten"
            sub: "When a save changed on two devices, both are kept and you pick. What's replaced is kept too: the last 5 versions on the PC that keeps your saves, the last 3 here."
        }
    }
}
