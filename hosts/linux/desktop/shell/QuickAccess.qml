// Quick settings for Desktop Mode (Mantel 2026; was Quick Access): a header with your battery and time left and
// Settings / Lock / Power, a big Return to Game Mode button, tiles (Wi-Fi, Bluetooth, Night light, Controller mouse,
// Do not disturb, Keyboard; Wi-Fi and Bluetooth with a chevron to their lists), pill sliders for volume (its chevron
// picks the output) and brightness, the performance profile, Handheld settings and the weather. Sleep is in Power.
// Opens from the status island, the Hearth menu, ☰, or a swipe in from the right edge.
// Controller: D-pad to move, left/right to change, A to choose, B to close.
// Rooms (board 7, docs/mockups/rooms/rooms-7-quick.png): "Quick settings" and this PC's name at the top with Edit (pick
// which tiles show: Settings.quickHidden), tiles say On or Off and take the room's colour when on (Theme.accent), the
// Rooms row (QuickRooms.qml: walk into another room from here), what's playing (QuickMedia.qml), and the battery and
// All settings along the bottom. The look keeps its own shapes (docs/ROOMS.md).
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower

PanelWindow {
    id: root
    property bool shown: false
    property bool mouseOn: true          // controller mouse (from hearth-pad)
    property bool nightAvailable: false  // wlsunset installed (labwc), or KWin's own Night Light
    signal mouseToggled(bool enable)
    signal keyboardRequested()
    signal settingsRequested()
    signal pageRequested(string page)    // a page of Hearth Settings (Handheld: Handheld Daemon's settings)
    signal lockRequested()
    signal powerRequested()
    function toggle() { shown = !shown; }

    visible: shown || closing.running
    Timer { id: closing; interval: Theme.calm + 60 }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-quick"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    onShownChanged: if (shown) { refresh(); r = 1; c = 0; keys.forceActiveFocus(); } else { editing = false; closing.restart(); }   // (row 1: Return to Game Mode)

    // ------------------------------------------------------------------ state read from the system
    PwObjectTracker { objects: [Pipewire.defaultAudioSink] }
    readonly property var audio: Pipewire.defaultAudioSink ? Pipewire.defaultAudioSink.audio : null
    property int brightness: -1          // percent; -1 = no backlight
    property bool wifiOn: false
    property bool wifiKnown: false
    property string profile: ""          // power-saver | balanced | performance; "" = not available
    property string wifiName: ""         // the Wi-Fi network you're on ("" = none)
    property string pcName: ""           // this PC's name (the header, under "Quick settings")
    property bool editing: false         // Edit: pick which tiles show (Settings.quickHidden, only changed here)
    readonly property var hiddenTiles: Array.isArray(Settings.quickHidden) ? Settings.quickHidden : []
    function shows(id) { return editing || hiddenTiles.indexOf(id) < 0; }
    function toggleHidden(id) {
        const l = hiddenTiles.slice(), i = l.indexOf(id);
        if (i >= 0) l.splice(i, 1); else l.push(id);
        Settings.quickHidden = l;
    }
    Process {
        id: hostRead
        command: ["sh", "-c", "cat /etc/hostname 2>/dev/null || hostname"]
        stdout: StdioCollector { onStreamFinished: root.pcName = text.trim() }
    }

    function refresh() { hostRead.running = true; brightRead.running = true; wifiRead.running = true; ppdRead.running = true; weatherRead.running = true; hhdRead.running = true; btRead.running = true; }
    // Bluetooth (BlueZ through bluetoothctl, as the bar and Settings › Bluetooth): on/off and what's connected.
    property bool btPresent: false
    property bool btPowered: false
    property var btConnected: []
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
    // Battery and time left (UPower).
    readonly property var battDev: UPower.displayDevice
    readonly property bool hasBatt: battDev && battDev.isLaptopBattery
    readonly property var devBatts: (UPower.devices ? UPower.devices.values : []).filter(d => d && !d.isLaptopBattery && d.isPresent !== false && d.percentage > 0
        && d.type !== UPowerDeviceType.LinePower && d.type !== UPowerDeviceType.Ups && d.type !== UPowerDeviceType.Battery).slice(0, 6)
    function hm(sec) { const m = Math.round(sec / 60); return m >= 60 ? Math.floor(m / 60) + " h " + (m % 60) + " min" : m + " min"; }
    readonly property string battLine: {
        if (!hasBatt) return "";
        const pct = Math.round(battDev.percentage * 100) + "%";
        if (battDev.state === UPowerDeviceState.Charging) return pct + " · charging" + (battDev.timeToFull > 0 ? ", full in " + hm(battDev.timeToFull) : "");
        return pct + (battDev.timeToEmpty > 0 ? " · about " + hm(battDev.timeToEmpty) + " left" : "");
    }
    // Handheld Daemon running (its API socket, or its token for the local port): a way to its settings (Settings › Handheld).
    property bool hhdOn: false
    Process { id: hhdRead; command: ["sh", "-c", "test -S /run/hhd/api || test -s /tmp/hhd/token"]; onExited: code => root.hhdOn = code === 0 }
    function run(cmd) { Quickshell.execDetached(cmd); }
    PhoneStatus { id: phoneStatus; active: root.shown }   // Phone link's tile (docs/PHONE-LINK.md)

    Process {
        id: brightRead
        command: ["brightnessctl", "-m", "-c", "backlight"]
        stdout: StdioCollector { onStreamFinished: { const f = text.trim().split(","); root.brightness = f.length >= 4 ? parseInt(f[3]) : -1; } }
        onExited: code => { if (code !== 0) root.brightness = -1; }
    }
    Process {
        id: wifiRead
        command: ["sh", "-c", "nmcli radio wifi; echo ---; nmcli -t -f NAME,TYPE connection show --active 2>/dev/null"]
        stdout: StdioCollector {
            onStreamFinished: {
                const parts = text.split("---"), radio = (parts[0] || "").trim();
                root.wifiOn = radio === "enabled"; root.wifiKnown = radio !== "";
                const w = (parts[1] || "").split("\n").map(l => l.match(/^(.*):802-11-wireless$/)).find(Boolean);
                root.wifiName = w ? w[1].replace(/\\:/g, ":") : "";
            }
        }
    }
    readonly property string powerHelper: decodeURIComponent(Qt.resolvedUrl("hearth-power").toString().replace(/^file:\/\//, ""))
    Process {
        id: ppdRead
        command: ["python3", root.powerHelper, "status"]
        stdout: StdioCollector {
            onStreamFinished: {
                try { const r = JSON.parse(text.trim().split("\n").pop()); root.profile = r.mode && r.mode.supported ? r.mode.active : ""; }
                catch (e) { root.profile = ""; }
            }
        }
    }
    // ---- Hearth Weather (hosts/hearth-time): the weather in a few words for the place chosen in the Weather app
    // (`hearth-time --weather-summary`: {} when no place is chosen or the app isn't installed). Opens Weather.
    property var weather: ({})
    Process {
        id: weatherRead
        running: true
        command: ["hearth-time", "--weather-summary"]
        stdout: StdioCollector { onStreamFinished: { try { root.weather = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { root.weather = {}; } } }
    }
    // ---- end of Hearth Weather
    function setBrightness(p) {
        brightness = Math.max(1, Math.min(100, p));
        run(["brightnessctl", "-q", "-c", "backlight", "set", brightness + "%"]);
    }
    function setVolume(v) { if (audio) { audio.muted = false; audio.volume = Math.max(0, Math.min(Buttons.maxVolume, v)); } }
    function setProfile(p) { profile = p; run(["python3", powerHelper, "mode", p]); }
    function setWifi(on) { wifiOn = on; run(["nmcli", "radio", "wifi", on ? "on" : "off"]); }

    // ------------------------------------------------------------------ controller / keyboard navigation
    readonly property var navRows: {
        const rows = [["settings", "lock", "power"], ["game"], ["wifi", "bluetooth"], ["night", "mouse"], ["dnd", "keyboard"], ["activity", "widgets"], ["phone", "theme"], ["volume"]];
        if (brightness >= 0) rows.push(["brightness"]);
        if (profile !== "") rows.push(["power-saver", "balanced", "performance"]);
        const last = [];
        if (hhdOn) last.push("handheld");
        if (weather.line) last.push("weather");   // Hearth Weather
        if (last.length) rows.push(last);
        rows[0].unshift("edit");                                  // board 7: Edit, first in the header
        // The tiles as the grid shows them (two across), without the ones you hid (Edit); then the rooms row, what's
        // playing and All settings.
        const shown = tileIds.filter(id => root.shows(id)), pairs = [];
        for (let i = 0; i < shown.length; i += 2) pairs.push(shown.slice(i, i + 2));
        rows.splice(2, 5, ...pairs);
        const at = rows.findIndex(x => x.indexOf("volume") >= 0);
        if (roomsRow.item) rows.splice(at, 0, ["rooms"]);
        if (mediaCard.item && mediaCard.item.has) {
            let after = rows.findIndex(x => x.indexOf("brightness") >= 0);
            if (after < 0) after = rows.findIndex(x => x.indexOf("volume") >= 0);
            rows.splice(after + 1, 0, ["media"]);
        }
        rows.push(["allsettings"]);
        return rows.filter(x => x.length > 0);
    }
    readonly property var tileIds: ["wifi", "bluetooth", "night", "mouse", "dnd", "keyboard", "activity", "widgets", "phone", "theme"]
    property int r: 0
    property int c: 0
    readonly property string current: navRows[Math.min(r, navRows.length - 1)][c] || ""

    function move(dr, dc) {
        if (dr) {
            r = Math.max(0, Math.min(navRows.length - 1, r + dr));
            c = Math.min(c, navRows[r].length - 1);
        } else if (current === "rooms") {
            if (roomsRow.item) roomsRow.item.step(dc);
        } else if (current === "media") {
            if (mediaCard.item) mediaCard.item.step(dc);
        } else if (current === "volume") {
            setVolume((audio ? audio.volume : 0) + dc * 0.05);
        } else if (current === "brightness") {
            setBrightness(brightness + dc * 5);
        } else {
            c = Math.max(0, Math.min(navRows[r].length - 1, c + dc));
        }
    }
    function activate(id) {
        if (editing && tileIds.indexOf(id) >= 0) { toggleHidden(id); return; }   // Edit: a tile press shows or hides it
        switch (id) {
        case "edit": editing = !editing; break;
        case "rooms": if (roomsRow.item) roomsRow.item.walk(); break;
        case "media": if (mediaCard.item) mediaCard.item.toggle(); break;
        case "volume": if (audio) audio.muted = !audio.muted; break;
        case "night": Settings.nightLight = !Settings.nightLight; break;
        case "mouse": root.mouseToggled(!root.mouseOn); break;
        case "wifi": setWifi(!wifiOn); break;
        case "bluetooth": if (btPresent) setBt(!btPowered); else { shown = false; root.pageRequested("bluetooth"); } break;
        case "dnd": DeskState.setDnd(!DeskState.dnd); break;
        case "lock": shown = false; root.lockRequested(); break;
        case "power": shown = false; root.powerRequested(); break;
        case "friends": shown = false; if (SettingsNav.discord) SettingsNav.discord.toggle(-1); break;
        case "power-saver": case "balanced": case "performance": setProfile(id); break;
        case "settings": case "allsettings": shown = false; root.settingsRequested(); break;
        case "handheld": shown = false; root.pageRequested("handheld"); break;
        case "keyboard": shown = false; root.keyboardRequested(); break;
        case "activity": shown = false; if (SettingsNav.widgets) SettingsNav.widgets.openActivities(); break;   // 1.14: Activities.qml
        case "widgets": shown = false; if (SettingsNav.widgets) SettingsNav.widgets.openGallery(""); break;  // 1.14: desktop widgets (Widgets.qml)
        case "phone": phoneStatus.toggle(); break;   // Phone link on / off (PhoneStatus.qml)
        case "theme": {   // 1.14: light or dark in one press (Settings › Appearance › Mode)
            const wasAuto = Settings.sunset;
            const to = Theme.dark ? "light" : "dark";
            Settings.sunset = false;
            Settings.mode = to;
            if (wasAuto) SettingsNav.toast("Auto light and dark is off now: Settings › Appearance › Mode turns it back on");
            break;
        }
        case "screenshot": shown = false; run(["sh", "-c", "sleep 0.4; sh \"${NIMBUS_SHARE:-/usr/local/share/nimbus}/desktop/open.sh\" screenshot"]); break;
        case "game": run(["nimbus-mode", "game"]); break;
        case "sleep": shown = false; Buttons.sleep("Quick Access"); break;
        case "weather": shown = false; run(["hearth-weather"]); break;   // Hearth Weather
        }
    }

    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => {
            switch (event.key) {
            case Qt.Key_Up: root.move(-1, 0); break;
            case Qt.Key_Down: root.move(1, 0); break;
            case Qt.Key_Left: root.move(0, -1); break;
            case Qt.Key_Right: root.move(0, 1); break;
            case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: root.activate(root.current); break;
            case Qt.Key_Escape: root.shown = false; break;
            case Qt.Key_Menu: if (root.current === "wifi" || root.current === "bluetooth") { root.shown = false; root.pageRequested(root.current); } else if (root.current === "volume") { root.shown = false; root.pageRequested("sound"); } break;
            default: return;
            }
            event.accepted = true;
        }
    }

    // ------------------------------------------------------------------ look
    MouseArea { anchors.fill: parent; onClicked: root.shown = false }
    Rectangle {
        anchors.fill: parent
        color: "#000000"
        opacity: root.shown ? 0.3 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.calm } }
    }

    Item {
        id: panel
        width: Math.min(460, root.width - 32)
        // Next to the main bar, wherever it is (Settings › Appearance › Bar layout): from the top right under a top
        // bar, from the bottom right over a bottom bar, beside a left or right bar.
        readonly property bool fromLeft: DeskState.barEdge === "left" && !DeskState.classicBar
        readonly property bool fromBottom: DeskState.barEdge === "bottom" && !DeskState.classicBar
        readonly property int topY: DeskState.topInset > 0 ? DeskState.topInset + 2 : 12
        readonly property int room: root.height - topY - DeskState.bottomInset - 12
        height: Math.min(room, body.implicitHeight + 40)
        y: fromBottom ? root.height - DeskState.bottomInset - height - 2 : topY
        x: fromLeft ? (root.shown ? DeskState.leftInset + 12 : -width - 8)
            : (root.shown ? root.width - width - 12 - DeskState.rightInset : root.width + 8)
        Behavior on x { NumberAnimation { duration: Theme.calm; easing.type: Easing.OutCubic } }
        MouseArea { anchors.fill: parent }   // clicks inside don't close
        // The look's panel (Frame.qml, loaded on its own); a plain one underneath in case it can't load.
        Rectangle { anchors.fill: parent; radius: Theme.radius + 8; color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, Math.max(0.94, Theme.glassAlpha)); border.color: Theme.line; visible: frame.status !== Loader.Ready }
        Loader { id: frame; anchors.fill: parent; source: "Frame.qml"; onLoaded: { item.solid = true; item.rad = Qt.binding(() => Theme.radius + 8); } }

        Flickable {
            anchors { fill: parent; margins: 20 }
            contentHeight: body.implicitHeight
            clip: true
            ColumnLayout {
                id: body
                width: parent.width
                spacing: 12

                // ---- header: "Quick settings" and this PC's name, Edit, Settings / Lock / Power (board 7)
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 96
                        spacing: 1
                        Text { Layout.fillWidth: true; text: root.editing ? "Pick your tiles" : "Quick settings"; color: Theme.text; font.family: Theme.font; font.pixelSize: 20; font.weight: Font.DemiBold
                            fontSizeMode: Text.HorizontalFit; minimumPixelSize: 13 }   // the whole title, even beside five buttons (a handheld at 150 %)
                        Text { Layout.fillWidth: true; text: root.editing ? "Press a tile to show or hide it" : (root.pcName || Quickshell.env("USER") || ""); elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    }
                    Focusable {
                        navId: "edit"
                        implicitWidth: editRow.implicitWidth + 26; implicitHeight: 40
                        radius: 20
                        color: root.editing ? Theme.accent : eda.containsMouse ? Theme.panel3 : Theme.panel2
                        Accessible.role: Accessible.Button
                        Accessible.name: root.editing ? "Done picking tiles" : "Edit: pick which tiles show"
                        Row {
                            id: editRow
                            anchors.centerIn: parent
                            spacing: 6
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: root.editing ? "check" : "edit"; size: 16; color: root.editing ? Theme.accentInk : Theme.text }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: root.editing ? "Done" : "Edit"; color: root.editing ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        MouseArea { id: eda; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.activate("edit") }
                    }
                    RoundBtn { navId: "friends"; icon: "chat"; visible: root.screen ? root.screen.width <= 1440 : false; tip: "Discord" }
                    RoundBtn { navId: "settings"; icon: "gear"; tip: "Settings" }
                    RoundBtn { navId: "lock"; icon: "lock"; tip: "Lock" }
                    RoundBtn { navId: "power"; icon: "power"; tip: "Power (sleep, restart, shut down)" }
                }

                // ---- 1.14: your devices' batteries (UPower: Bluetooth mice, keyboards, controllers, headphones), one chip each
                Flow {
                    Layout.fillWidth: true
                    spacing: 6
                    visible: root.devBatts.length > 0
                    Repeater {
                        model: root.devBatts
                        delegate: Rectangle {
                            required property var modelData
                            implicitWidth: chipRow.implicitWidth + 18; implicitHeight: 28; radius: 14
                            color: Qt.rgba(Theme.text.r, Theme.text.g, Theme.text.b, 0.07)
                            Row {
                                id: chipRow
                                anchors.centerIn: parent
                                spacing: 6
                                Icon { anchors.verticalCenter: parent.verticalCenter; size: 14; color: modelData.percentage < 0.15 ? Theme.danger : Theme.muted
                                    name: modelData.type === UPowerDeviceType.Mouse ? "mouse" : modelData.type === UPowerDeviceType.Keyboard ? "kbd" : modelData.type === UPowerDeviceType.GamingInput ? "pad" : modelData.type === UPowerDeviceType.Headset || modelData.type === UPowerDeviceType.Headphones ? "headphones" : "bt" }
                                Text { anchors.verticalCenter: parent.verticalCenter; text: (modelData.model || "Device").slice(0, 22) + " · " + Math.round(modelData.percentage * 100) + "%"; color: Theme.text; font.family: Theme.font; font.pixelSize: 12 }
                            }
                        }
                    }
                }

                // ---- Return to Game Mode: first and biggest
                Focusable {
                    navId: "game"
                    Layout.fillWidth: true
                    implicitHeight: 72
                    color: gma.containsMouse ? Qt.lighter(Theme.accent, 1.08) : Theme.accent
                    border.color: focused ? Theme.text : "transparent"
                    RowLayout {
                        anchors { fill: parent; leftMargin: 18; rightMargin: 18 }
                        spacing: 14
                        Icon { name: "pad"; size: 28; color: Theme.accentInk }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text { text: "Return to Game Mode"; color: Theme.accentInk; font.family: Theme.font; font.pixelSize: 17; font.weight: Font.Bold }
                            Text { text: "Your apps stay open in Desktop Mode"; color: Theme.accentInk; opacity: 0.8; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        Icon { name: "forward"; size: 20; color: Theme.accentInk }
                    }
                    MouseArea { id: gma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.activate("game") }
                }

                // ---- tiles
                GridLayout {
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: 10
                    rowSpacing: 10
                    Tile { navId: "wifi"; icon: "wifi"; label: "Wi-Fi"; detail: !root.wifiKnown ? "Not available" : root.wifiOn ? (root.wifiName || "Not connected") : ""; lit: root.wifiOn; onOff: root.wifiKnown; can: root.wifiKnown; page: "wifi" }
                    Tile { navId: "bluetooth"; icon: "bt"; label: "Bluetooth"; detail: !root.btPresent ? "No adapter" : !root.btPowered ? "" : root.btConnected.length ? root.btConnected.join(", ") : "Nothing connected"; lit: root.btPresent && root.btPowered; onOff: root.btPresent; page: "bluetooth" }
                    Tile { navId: "night"; icon: "moon"; label: "Night light"; detail: root.nightAvailable ? (Settings.nightMode === "always" ? "All the time" : Settings.nightFrom + " to " + Settings.nightTo) : "Not installed"; lit: Settings.nightLight; onOff: root.nightAvailable; can: root.nightAvailable }
                    Tile { navId: "mouse"; icon: "mouse"; label: "Controller mouse"; detail: "The stick moves the pointer"; lit: root.mouseOn; onOff: true }
                    Tile { navId: "dnd"; icon: "bell-off"; label: "Do not disturb"; detail: DeskState.dnd ? "Everything waits" : SettingsNav.roomReach === "family" ? "Family only in " + SettingsNav.activityName : SettingsNav.roomReach === "none" ? "Nobody in " + SettingsNav.activityName : "Everyone gets through"; lit: DeskState.dnd; onOff: true }
                    Tile { navId: "keyboard"; icon: "kbd"; label: "Keyboard"; detail: "On-screen" }
                    Tile { navId: "activity"; icon: SettingsNav.activityIcon || "desktops"; label: "Room"; detail: SettingsNav.activityName || "Desk"; lit: true; can: SettingsNav.widgets !== null }
                    Tile { navId: "widgets"; icon: "grid"; label: "Widgets"; detail: "Add or arrange"; can: SettingsNav.widgets !== null }
                    Tile { navId: "phone"; icon: "phone"; label: "Phone"; detail: phoneStatus.line; lit: phoneStatus.on; onOff: phoneStatus.installed; can: phoneStatus.installed; page: "phone" }   // Phone link (PhoneStatus.qml)
                    Tile { navId: "theme"; icon: Theme.dark ? "moon" : "sun"; label: Theme.dark ? "Dark mode" : "Light mode"; detail: Settings.sunset ? "Auto · press for " + (Theme.dark ? "light" : "dark") : "Press for " + (Theme.dark ? "light" : "dark"); lit: Theme.dark; page: "appearance" }   // 1.14
                }

                // ---- Rooms (board 7): walk into another room from here
                Loader {
                    id: roomsRow
                    Layout.fillWidth: true
                    visible: status === Loader.Ready
                    source: "QuickRooms.qml"
                    onLoaded: { item.focused = Qt.binding(() => root.current === "rooms"); item.walked.connect(() => { root.shown = false; }); }
                }

                // ---- sliders
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Pill {
                        navId: "volume"
                        icon: !root.audio || root.audio.muted ? "vol-mute" : "vol"
                        value: root.audio ? (root.audio.muted ? 0 : root.audio.volume) : 0
                        maxValue: Buttons.maxVolume
                        onMoved: v => root.setVolume(v)
                        onIconClicked: root.activate("volume")
                    }
                    RoundBtn { navId: "volume-out"; icon: "forward"; tip: "Sound output (Settings › Sound)"; onPicked: { root.shown = false; root.pageRequested("sound"); } }
                }
                Pill {
                    navId: "brightness"
                    visible: root.brightness >= 0
                    icon: "sun"
                    value: root.brightness / 100
                    onMoved: v => root.setBrightness(Math.round(v * 100))
                }

                // ---- what's playing (board 7), only while something has a track
                Loader {
                    id: mediaCard
                    Layout.fillWidth: true
                    visible: status === Loader.Ready && !!item && item.has
                    source: "QuickMedia.qml"
                    onLoaded: item.focused = Qt.binding(() => root.current === "media")
                }

                // ---- performance profile
                Text { visible: root.profile !== ""; text: "POWER PROFILE"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11; font.weight: Font.DemiBold; font.letterSpacing: 1.2 }
                Rectangle {
                    Layout.fillWidth: true
                    visible: root.profile !== ""
                    implicitHeight: 50
                    radius: Theme.r(14)
                    color: Theme.panel2
                    RowLayout {
                        anchors { fill: parent; margins: 4 }
                        spacing: 4
                        Choice { navId: "power-saver"; label: "Battery saver" }
                        Choice { navId: "balanced"; label: "Balanced" }
                        Choice { navId: "performance"; label: "Performance" }
                    }
                }

                // ---- Handheld settings and the weather
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    visible: root.hhdOn || !!root.weather.line
                    Focusable {
                        navId: "handheld"
                        visible: root.hhdOn
                        Layout.fillWidth: true
                        implicitHeight: 52
                        color: hha.containsMouse ? Theme.panel3 : Theme.panel2
                        RowLayout {
                            anchors { fill: parent; leftMargin: 16; rightMargin: 14 }
                            Icon { name: "pad"; size: 20 }
                            Text { Layout.fillWidth: true; text: "Handheld settings"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                            Icon { name: "forward"; size: 16; color: Theme.muted }
                        }
                        MouseArea { id: hha; anchors.fill: parent; hoverEnabled: true; onClicked: root.activate("handheld") }
                    }
                    // ---- Hearth Weather: "18° Partly cloudy" for the chosen place; opens Weather.
                    Focusable {
                        navId: "weather"
                        visible: !!root.weather.line
                        Layout.fillWidth: !root.hhdOn
                        implicitWidth: wrow.implicitWidth + 28
                        implicitHeight: 52
                        color: wma.containsMouse ? Theme.panel3 : Theme.panel2
                        Row {
                            id: wrow
                            anchors.centerIn: parent
                            spacing: 8
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: root.weather.day === false ? "moon" : "sun"; size: 18 }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: root.weather.line || ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                            Text { anchors.verticalCenter: parent.verticalCenter; visible: !root.hhdOn; text: root.weather.place || ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                        MouseArea { id: wma; anchors.fill: parent; hoverEnabled: true; onClicked: root.activate("weather") }
                    }
                    // ---- end of Hearth Weather
                }

                // ---- the battery (only on a device with one, read live) and All settings (board 7)
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Icon { visible: root.hasBatt; name: root.hasBatt && root.battDev.state === UPowerDeviceState.Charging ? "batt-charging" : root.hasBatt && root.battDev.percentage < 0.15 ? "batt-low" : "batt"; size: 18; color: Theme.muted }
                    Text { visible: root.hasBatt; Layout.fillWidth: true; text: root.battLine; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                    Item { visible: !root.hasBatt; Layout.fillWidth: true }
                    Focusable {
                        navId: "allsettings"
                        implicitWidth: asRow.implicitWidth + 28; implicitHeight: 40
                        radius: 20
                        color: asa.containsMouse ? Theme.panel3 : Theme.panel2
                        Accessible.role: Accessible.Button
                        Accessible.name: "All settings"
                        Row {
                            id: asRow
                            anchors.centerIn: parent
                            spacing: 7
                            Icon { anchors.verticalCenter: parent.verticalCenter; name: "gear"; size: 16 }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: "All settings"; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                        }
                        MouseArea { id: asa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.activate("allsettings") }
                    }
                }

                // ---- controller hints
                Row {
                    Layout.alignment: Qt.AlignHCenter
                    spacing: 18
                    Repeater {
                        model: [{ b: "A", c: "#3fae5a", t: "Choose" }, { b: "B", c: "#d9483b", t: "Close" }, { b: "◂▸", c: "#6c7480", t: "Adjust" }]
                        delegate: Row {
                            required property var modelData
                            spacing: 6
                            Rectangle { width: 22; height: 22; radius: 11; color: modelData.c; Text { anchors.centerIn: parent; text: modelData.b; color: "white"; font.pixelSize: modelData.b.length > 1 ? 9 : 11; font.bold: true } }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.t; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ building blocks
    component Focusable: Rectangle {
        property string navId
        readonly property bool focused: root.current === navId
        radius: Theme.r(14)
        border.width: 2
        border.color: focused ? Theme.accent : "transparent"
        Behavior on border.color { ColorAnimation { duration: Theme.quick } }
    }

    // A 52 px pill slider: grab it anywhere; the icon inside mutes (volume).
    component Pill: Focusable {
        id: s
        property string icon
        property real value
        property real maxValue: 1          // volume can go to 1.5 with over-amplification on
        signal moved(real v)
        signal iconClicked()
        Layout.fillWidth: true
        implicitHeight: 52
        radius: Theme.r(26)
        color: Theme.panel2
        clip: true
        readonly property real frac: Math.max(0, Math.min(1, value / maxValue))
        Rectangle {
            x: 0; y: 0; height: parent.height
            width: Math.max(parent.height, parent.width * s.frac)
            radius: parent.radius
            color: Theme.accent
        }
        Icon { x: 18; anchors.verticalCenter: parent.verticalCenter; name: s.icon; size: 20; color: s.frac * s.width > 50 ? Theme.accentInk : Theme.text }
        Text { anchors { right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter } text: Math.round(s.value * 100) + "%"; color: s.frac > 0.86 ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        MouseArea {
            anchors.fill: parent
            onPressed: m => { if (m.x < 50 && s.navId === "volume") { s.iconClicked(); return; } s.moved(s.maxValue * Math.max(0, Math.min(1, m.x / s.width))); }
            onPositionChanged: m => { if (pressed && m.x >= 0) s.moved(s.maxValue * Math.max(0, Math.min(1, m.x / s.width))); }
        }
    }

    // A 76 px tile: icon, name and state; lit when on. Wi-Fi and Bluetooth have a chevron to their lists.
    component Tile: Focusable {
        id: t
        property string icon
        property string label
        property string detail
        property bool lit
        property string page: ""
        property bool onOff: false            // board 7: says On or Off (only where that's the real, live state)
        property bool can: true               // it works here (else dimmed; Edit can still hide it)
        enabled: can || root.editing
        readonly property bool hiddenByYou: root.hiddenTiles.indexOf(navId) >= 0
        visible: root.shows(navId)
        Layout.fillWidth: true
        Layout.preferredWidth: 200
        implicitHeight: 76
        opacity: !can && !root.editing ? 0.5 : root.editing && hiddenByYou ? 0.45 : 1
        color: lit ? Theme.accent : ta.containsMouse ? Theme.panel3 : Theme.panel2
        Behavior on color { ColorAnimation { duration: Theme.quick } }
        RowLayout {
            anchors { fill: parent; leftMargin: 14; rightMargin: t.page ? 6 : 14 }
            spacing: 12
            Rectangle {
                implicitWidth: 40; implicitHeight: 40; radius: Theme.r(12)
                color: t.lit ? Qt.rgba(1, 1, 1, 0.22) : Theme.panel3
                Icon { anchors.centerIn: parent; name: t.icon; size: 20; color: t.lit ? Theme.accentInk : Theme.text }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { Layout.fillWidth: true; text: t.label; color: t.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 5
                    // board 7: On or Off, first on the line under the name (the name keeps its whole width)
                    Text { visible: t.onOff && !root.editing; text: t.lit ? "On" : "Off"; color: t.lit ? Theme.accentInk : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.Bold }
                    Text { visible: t.onOff && !root.editing && t.detail !== ""; text: "·"; color: t.lit ? Theme.accentInk : Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                    Text { Layout.fillWidth: true; text: t.detail; color: t.lit ? Theme.accentInk : Theme.muted; opacity: t.lit ? 0.8 : 1; font.family: Theme.font; font.pixelSize: 12; elide: Text.ElideRight }
                }
            }
        }
        MouseArea { id: ta; anchors.fill: parent; hoverEnabled: true; enabled: t.enabled; onClicked: root.activate(t.navId) }
        Rectangle {   // Edit: shown or hidden
            visible: root.editing
            anchors { right: parent.right; top: parent.top; margins: 8 }
            width: 26; height: 26; radius: 13
            color: t.hiddenByYou ? Theme.panel3 : Theme.accent
            Accessible.name: t.hiddenByYou ? t.label + " is hidden" : t.label + " shows"
            Icon { anchors.centerIn: parent; name: t.hiddenByYou ? "eye" : "check"; size: 15; color: t.hiddenByYou ? Theme.muted : Theme.accentInk }
        }
        Rectangle {   // the chevron to the list (Settings › Wi-Fi / Bluetooth)
            visible: t.page !== "" && !root.editing
            anchors { right: parent.right; verticalCenter: parent.verticalCenter; rightMargin: 6 }
            width: 32; height: 52; radius: Theme.r(10)
            color: cha.containsMouse ? Qt.rgba(0, 0, 0, 0.15) : "transparent"
            Icon { anchors.centerIn: parent; name: "forward"; size: 16; color: t.lit ? Theme.accentInk : Theme.muted }
            MouseArea { id: cha; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.shown = false; root.pageRequested(t.page); } }
        }
    }

    component Choice: Focusable {
        id: ch
        property string label
        readonly property bool lit: root.profile === navId
        Layout.fillWidth: true
        implicitHeight: 42
        radius: Theme.r(11)
        color: lit ? Theme.panel3 : "transparent"
        Text { anchors.centerIn: parent; text: ch.label; color: ch.lit ? Theme.text : Theme.muted; font.family: Theme.font; font.pixelSize: 13; font.weight: ch.lit ? Font.DemiBold : Font.Normal }
        MouseArea { anchors.fill: parent; onClicked: root.activate(ch.navId) }
    }

    component RoundBtn: Focusable {
        id: rb
        property string icon
        property string tip: ""
        signal picked()
        implicitWidth: 44; implicitHeight: 44
        radius: 22
        color: rba.containsMouse ? Theme.panel3 : Theme.panel2
        Icon { anchors.centerIn: parent; name: rb.icon; size: 19 }
        MouseArea { id: rba; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { rb.picked(); if (rb.navId !== "volume-out") root.activate(rb.navId); } }
    }
}
