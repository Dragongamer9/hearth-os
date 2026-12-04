// A category's page in Hearth Settings (System, Network & internet, Bluetooth & devices, Apps, Accounts, Privacy &
// security): its pages as cards, with a live status where one is cheap to read (the Wi-Fi network, Bluetooth, Tailscale),
// then the cards that open a setting's one real home in another category. Only reads: opening it writes nothing.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import "settings-pages.js" as Reg

SetPage {
    id: page
    property string category: "system"
    readonly property var cat: Reg.category(category) || ({})
    title: cat.label || ""
    readonly property var subs: Reg.pagesIn(category, SettingsNav.settingsApp ? SettingsNav.settingsApp.live : false)
    readonly property var links: Reg.LINKS[category] || []
    readonly property var leads: ({
        system: "This PC's screen, sound, power, storage and the version it runs.",
        net: "Wi-Fi, and Tailscale: a private network for your own devices, at home and away.",
        bt: "Wireless devices, the keyboard (and the on-screen one), the mouse and printers.",
        apps: "Apps on this PC, which app opens what, the web browser and Claude.",
        accounts: "You and the other people on this PC, and how you sign in.",
        privacy: "What Hearth OS shares, what it keeps, and who can reach this PC."
    })

    // ---- live status, read once when the page opens (and Wi-Fi / Bluetooth every few seconds while it's shown)
    property string ssid: ""
    property bool wifiKnown: false
    property string btText: ""
    property string tsState: ""
    function has(s) { return subs.some(p => p.status === s); }
    Component.onCompleted: { if (has("wifi")) wifi.running = true; if (has("bt")) bt.running = true; if (has("tailscale")) ts.running = true; }
    Timer { interval: 8000; repeat: true; running: page.visible && (page.has("wifi") || page.has("bt")); onTriggered: { if (page.has("wifi") && !wifi.running) wifi.running = true; if (page.has("bt") && !bt.running) bt.running = true; } }
    Process {
        id: wifi
        command: ["sh", "-c", "nmcli -t -f ACTIVE,SSID dev wifi 2>/dev/null | sed -n 's/^yes://p' | head -1"]
        stdout: StdioCollector { onStreamFinished: { page.ssid = text.trim(); page.wifiKnown = true; } }
    }
    Process {
        id: bt
        command: ["sh", "-c", "bluetoothctl --timeout 3 show 2>/dev/null | grep -q 'Powered: yes' || { echo off; exit 0; }; echo on $(bluetoothctl --timeout 3 devices Connected 2>/dev/null | grep -c '^Device')"]
        stdout: StdioCollector { onStreamFinished: { const t = text.trim().split(" "); page.btText = t[0] === "on" ? "On" + (Number(t[1]) > 0 ? " · " + t[1] + " connected" : "") : t[0] === "off" ? "Off" : ""; } }
    }
    Process {
        id: ts
        command: ["sh", "-c", "command -v tailscale >/dev/null || { echo missing; exit 0; }; tailscale status --json 2>/dev/null | sed -n 's/.*\"BackendState\": *\"\\([A-Za-z]*\\)\".*/\\1/p' | head -1"]
        stdout: StdioCollector { onStreamFinished: page.tsState = text.trim() }
    }
    function statusOf(p) {
        switch (p.status) {
        case "wifi": return page.wifiKnown ? { value: page.ssid || "Not connected" } : {};
        case "bt": return { value: page.btText };
        case "tailscale": return page.tsState === "Running" ? { chip: "Connected" } : page.tsState === "missing" ? { value: "Not installed" } : page.tsState ? { value: page.tsState === "NeedsLogin" ? "Sign in" : "Off" } : {};
        case "dnd": return DeskState.dnd ? { chip: "Do not disturb", kind: "warn" } : {};
        case "countMe": return { chip: Settings.countMe ? "On" : "Off", kind: Settings.countMe ? "ok" : "off" };
        case "bar": return { value: Settings.barStyle === "" ? "Look's own" : Settings.barStyle === "bar" ? "Full-width bar" : "Floating islands" };
        default: return {};
        }
    }

    // Remote play & desktop and Help & logs (settings-sections-w11 boards 2 and 5): their card on top, read once when the
    // page opens from hearth-settings-values (live, never a saved guess); its button does what the board's does.
    property var vals: ({})
    readonly property bool hasCard: category === "remote" || category === "help"
    // Game Mode, Remote play & desktop and Help & logs as the boards draw them (settings-sections-w11 boards 2, 4, 5):
    // their rows with live values, switches and buttons; the same rows as the Rust Settings app (cats/sections.rs SECS)
    readonly property bool hasRows: category === "gamemode" || category === "remote" || category === "help"
    readonly property var boardRows: ({
        gamemode: [
            { head: "Starting", rows: [
                { icon: "play", title: "Start this PC in", sub: "Game Mode, Desktop Mode or Server mode", kind: "start" },
                { icon: "sparkle", title: "Startup animation", sub: "What plays when Game Mode opens", key: "anim", page: "startup-animation" }] },
            { head: "Steam and Decky", rows: [
                { icon: "store", title: "Steam Game Mode and Decky", sub: "Plugins, Hearth Sync, Hearth Link in Game Mode", key: "decky", page: "steam" },
                { icon: "plus", title: "Add non-Steam games by themselves", sub: "Epic, GOG and AppImages show in Steam", kind: "switch", key: "nonsteam_on", set: "nonsteam" }] },
            { head: "How games run", rows: [
                { icon: "bolt", title: "Performance", sub: "Frame limit, power, VRR, tearing", key: "perf", page: "gameperf" },
                { icon: "drive", title: "Graphics memory", sub: "Shared memory for games (Hearth Memory)", key: "memory", page: "memory" },
                { icon: "pad", title: "Controller and handheld", sub: "Layout, Steam Input, rumble, gyro, fan", key: "controller", page: "controller" }] }],
        remote: [
            { head: "Play this PC from elsewhere", rows: [
                { icon: "wifi", title: "Remote play", sub: "Your devices play this PC's games", kind: "switch", key: "remote_on", set: "remote_play" },
                { icon: "lock", title: "Who can connect", sub: "Your Tailscale devices only, or your home network too", key: "remote_reach", page: "remote" },
                { icon: "moon", title: "Turn the screen off while I play", sub: "The TV here goes dark while you play from another room", kind: "switch", key: "remote_screen", set: "remote_screen_off" }] },
            { head: "Use this PC's desktop", rows: [
                { icon: "display", title: "Remote desktop", sub: "See and use this desktop from another PC (VNC through Tailscale)", kind: "switch", key: "vnc_on", set: "vnc" },
                { icon: "users", title: "Who's connected", sub: "See and disconnect anyone using this PC", key: "vnc_who", page: "remote-desktop" }] },
            { head: "Play your other PCs from here", rows: [
                { icon: "pad", title: "PC Remote Play", sub: "Your PCs, their games, Wake, quality for home or away", key: "prp", exec: ["hearth-pc-remote-play"] }] }],
        help: [
            { head: "Logs", rows: [
                { icon: "update", title: "Send logs", sub: "To Dragongamer9, with a note of what happened", kind: "sendlogs" },
                { icon: "file", title: "Logs app", sub: "Read this PC's logs yourself", exec: ["hearth-tools", "--app", "logs"] },
                { icon: "info", title: "Problem history", sub: "What went wrong and when", exec: ["hearth-reliability"] }] },
            { head: "Getting Hearth back", rows: [
                { icon: "update", title: "Previous version", sub: "Start the version before this one", key: "os_prev", page: "updates" },
                { icon: "power", title: "Restart without your system changes", sub: "One start without what you installed: pick it in Hearth Recovery at the next start", exec: ["pkexec", "/usr/libexec/nimbus/hearth-admin", "recovery-next-start"], toast: "Hearth Recovery opens at the next start" },
                { icon: "drive", title: "Install Hearth or make a Recovery USB", sub: "Next to Windows, on its own, or on a USB stick", page: "install" }] },
            { head: "Counting players", rows: [
                { icon: "users", title: "Player count", sub: "Sends \"one more Hearth PC\", nothing else", kind: "switch", key: "player_count", set: "player_count" }] }]
    })
    Process {
        id: valsRead
        running: page.hasCard || page.hasRows
        command: ["python3", Quickshell.shellDir + "/hearth-settings-values", page.category]
        stdout: StdioCollector { onStreamFinished: { try { page.vals = JSON.parse(text) || {}; } catch (e) { page.vals = {}; } } }
    }
    Process {
        id: cardRun
        stdout: StdioCollector { onStreamFinished: { valsRead.running = true; } }
    }
    SetBanner {
        visible: page.hasCard
        kind: page.category === "remote" ? (page.vals.remote_ok === "on" ? "info" : "warn") : (page.vals.help_ok === "off" ? "warn" : "info")
        icon: page.category === "remote" ? "desktops" : "info"
        title: page.category === "remote" ? (page.vals.remote_ok === "on" ? "This PC can be played from your devices" : "Remote play is off")
             : (page.vals.help_title || "Checking…")
        sub: page.category === "remote" ? (page.vals.remote_line || "")
             : [page.vals.help_problems || "", page.vals.help_sent || ""].filter(x => x).join(" · ")
        action: page.category === "remote" ? "Open PC Remote Play" : "Send logs"
        onActivated: {
            if (page.category === "remote") Quickshell.execDetached(["hearth-pc-remote-play"]);
            else { cardRun.command = ["python3", valsRead.command[1], "send-logs", "Sent from Settings › Help & logs"]; cardRun.running = true; SettingsNav.toast("Sending logs…"); }
        }
    }
    Text {
        visible: (page.leads[page.category] || "") !== ""
        Layout.fillWidth: true
        Layout.bottomMargin: 12
        text: page.leads[page.category] || ""
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 14; wrapMode: Text.WordWrap
    }
    Repeater {
        model: page.hasRows ? (page.boardRows[page.category] || []) : []
        delegate: ColumnLayout {
            id: grp
            required property var modelData
            Layout.fillWidth: true
            spacing: 4
            SetHeader { text: grp.modelData.head }
            Repeater {
                model: grp.modelData.rows
                delegate: Loader {
                    id: rl
                    required property var modelData
                    Layout.fillWidth: true
                    sourceComponent: rl.modelData.kind === "switch" ? swC : rl.modelData.kind === "start" ? startC : rowC
                    Component {
                        id: swC
                        SetSwitch {
                            icon: rl.modelData.icon; title: rl.modelData.title; sub: rl.modelData.sub
                            checked: page.vals[rl.modelData.key] === "on"
                            onToggled: on => { cardRun.command = ["python3", Quickshell.shellDir + "/hearth-settings-values", "set", rl.modelData.set, on ? "on" : "off"]; cardRun.running = true; }
                        }
                    }
                    Component {
                        id: startC
                        SetDropdown {
                            icon: rl.modelData.icon; title: rl.modelData.title; sub: rl.modelData.sub
                            options: [{ value: "game", label: "Game Mode" }, { value: "desktop", label: "Desktop Mode" }, { value: "server", label: "Server mode" }]
                            current: ({ "Game Mode": "game", "Desktop Mode": "desktop", "Server mode": "server" })[page.vals.startup || "Game Mode"]
                            onChosen: v => { cardRun.command = ["python3", Quickshell.shellDir + "/hearth-server-mode", "start-in", v]; cardRun.running = true; }
                        }
                    }
                    Component {
                        id: rowC
                        SetRow {
                            icon: rl.modelData.icon; title: rl.modelData.title; sub: rl.modelData.sub
                            value: rl.modelData.key ? (page.vals[rl.modelData.key] || "") : ""
                            chevron: !!rl.modelData.page || !!rl.modelData.exec
                            onActivated: {
                                const d = rl.modelData;
                                if (d.kind === "sendlogs") { cardRun.command = ["python3", Quickshell.shellDir + "/hearth-settings-values", "send-logs", "Sent from Settings › Help & logs"]; cardRun.running = true; SettingsNav.toast("Sending logs…"); }
                                else if (d.exec) { Quickshell.execDetached(d.exec); if (d.toast) SettingsNav.toast(d.toast); }
                                else if (d.page) SettingsNav.openPage(d.page);
                            }
                        }
                    }
                }
            }
        }
    }
    // System's note (board 1): where the Hearth items moved, each a link to its section
    Text {
        visible: page.category === "system"
        Layout.fillWidth: true; Layout.topMargin: 8
        textFormat: Text.StyledText; wrapMode: Text.WordWrap
        color: Theme.muted; font.family: Theme.font; font.pixelSize: 13; linkColor: Theme.accent
        text: "Moved to their own sections under Hearth: Remote desktop › <a href='remote-play-desktop'>Remote play &amp; desktop</a> · Memory › <a href='memory'>Memory</a> · Couch, Desk and Away › <a href='couch-desk-away'>Couch, Desk and Away</a> · Install Hearth › <a href='help'>Help &amp; logs</a>"
        onLinkActivated: l => SettingsNav.openPage(l)
    }
    Repeater {
        model: page.hasRows ? [] : page.subs
        delegate: SetLinkCard {
            required property var modelData
            readonly property var st: page.statusOf(modelData)
            target: modelData.id
            value: st.value || ""
            chip: st.chip || ""
            chipKind: st.kind || "ok"
        }
    }
    SetHeader { visible: page.links.length > 0; text: page.category === "privacy" ? "Also about privacy" : "Also here" }
    Repeater {
        model: page.links
        delegate: SetLinkCard {
            required property var modelData
            target: modelData.page
            title: modelData.label || (Reg.page(modelData.page) || {}).label || modelData.page
            sub: (modelData.desc || "") + " · " + Reg.pathOf(modelData.page)
        }
    }
}
