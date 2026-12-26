// The notification center and Today (the Mantel overhaul, desk-07 and hand-5; checklist
// docs/mockups/checklists/mantel-overhaul.md): the clock opens ONE sheet of Liquid Glass, grown out of the clock
// (GlassMorph; Firebox shows the windows behind it).
//   Notifications: Quiet ▾ and Clear all; "While you were in Couch, 6 waited" (what came in quietly in another room,
//   DeskState.markHeld) with Show them; NOW: grouped by app, newest first, "3 more", each with its own buttons (the
//   app's actions, a download's Pause and Cancel); EARLIER TODAY folded by app (Capture · 3), Notification settings ›.
//   Today: the date and ✎ Edit; the month with today ringed and dots on days with events, the next event under it;
//   then blocks (the one block system's "today" surface: weather, a timer, now playing, Your PCs). "The dashboard is
//   blocks too": Edit opens the same block editor as the desktop.
//   A handheld (hand-5): one full sheet with tabs Notifications · 4 and Today (LB / RB), Family only, notifications as
//   cards two across, the picked one ringed, and Today as a strip under them.
// Keys / controller: arrows move, A (Enter) opens, X (Menu) its buttons, LB / RB (Page Up / Down, Tab) tabs, Delete
// takes one away, B (Esc) closes. `quickshell ipc … call calendar toggle | open | close`, `notifysheet state`.
import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "blocks.js" as B
import "activities.js" as A
import "calendars.js" as Cal

PanelWindow {
    id: root
    property bool shown: false
    property bool portraitBar: false
    property bool closingNow: false
    function toggle(scr, portrait) { if (shown && !closingNow) close(); else if (!shown) open(scr, portrait); }
    function open(scr, portrait) {
        if (scr) screen = scr;
        portraitBar = !!portrait;
        closingNow = false;
        tab = "notes"; at = 0; showWaited = false; expanded = ({}); buttonsFor = -1; menu = "";
        const t = new Date();
        month = new Date(t.getFullYear(), t.getMonth(), 1);
        shown = true;
        morph.open();
        readEvents(); weatherRead.running = true; linkRead.running = true;
        DeskState.unseen = 0;
        keys.forceActiveFocus();
    }
    // Y reply (hand-5): the picked card's notification, when it's still live and takes a reply (a phone's message, a
    // chat app's inline reply); anything else says why instead of doing nothing (red flag 17)
    property var replyTo: null
    function liveOf(c) { const h = c && c.items ? c.items[0] : null; return h ? DeskState.live[h.key] || null : null; }
    function canReply(c) { const n = liveOf(c); return !!n && n.hasInlineReply === true; }
    function reply() {
        const c = cards[at];
        if (!c || c.job) return;
        if (!canReply(c)) { SettingsNav.toast(liveOf(c) ? "That one can't be answered from here: open it (A)" : "That notification's app closed, so it can't be answered here"); return; }
        replyTo = liveOf(c);
        if (SettingsNav.input === "pad") Quickshell.execDetached(["quickshell", "ipc", "-p", Quickshell.shellDir, "call", "keyboard", "open"]);
    }
    function padY() { if (!shown || tab !== "notes") return false; reply(); return true; }
    Component.onCompleted: SettingsNav.notifyPadY = () => root.padY()
    function close() {
        replyTo = null;
        if (!shown || closingNow) return;
        if (showWaited) DeskState.waitSeen = Date.now();
        closingNow = true; menu = ""; morph.close();
    }
    visible: ScreenBack.here && shown
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "hearth-calendar"
    WlrLayershell.keyboardFocus: shown ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; bottom: true; left: true; right: true }
    color: "transparent"

    readonly property bool compact: Theme.handheld || (height <= 820 && width <= 1300) || portraitBar
    property string tab: "notes"          // a handheld: "notes" | "today"
    property string menu: ""              // "quiet" while Quiet ▾ is open

    // ------------------------------------------------------------------ notifications
    function ago(t) {
        const ms = t ? new Date(t).getTime() : 0;
        if (!ms) return "";
        const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
        return m < 1 ? "now" : m < 60 ? m + " min" : m < 1440 ? Math.round(m / 60) + " h" : Math.round(m / 1440) + " d";
    }
    readonly property var history: DeskState.history
    readonly property string here: SettingsNav.activityName || "Desk"
    // What came in quietly in another room since you last looked
    readonly property var waited: history.filter(h => h.held === true && h.room && h.room !== here && new Date(h.time).getTime() > DeskState.waitSeen)
    readonly property string waitedRoom: {
        const c = {};
        for (const h of waited) c[h.room] = (c[h.room] || 0) + 1;
        return Object.keys(c).sort((a, b) => c[b] - c[a])[0] || "";
    }
    readonly property string waitedLine: {
        const c = {}, order = [];
        for (const h of waited) { const a = h.app || "Notification"; if (!c[a]) order.push(a); c[a] = (c[a] || 0) + 1; }
        const parts = order.slice(0, 3).map(a => a + " " + c[a]);
        parts.push(waited.some(h => h.urgency === "critical") ? "one is urgent" : "nothing urgent");
        return parts.join(" · ");
    }
    property bool showWaited: false       // Show them: only what waited
    property var expanded: ({})           // app → true: its "N more" (or its Earlier today chip) opened
    readonly property double hourAgo: Date.now() - 3600000 * 2
    readonly property var pool: showWaited ? waited : history
    function groupsOf(list) {
        const g = [], at = {};
        for (const h of list) {
            const a = h.app || "Notification";
            if (at[a] === undefined) { at[a] = g.length; g.push({ app: a, items: [] }); }
            g[at[a]].items.push(h);
        }
        return g;
    }
    readonly property var nowGroups: groupsOf(pool.filter(h => showWaited || new Date(h.time).getTime() >= hourAgo))
    readonly property var earlierGroups: showWaited ? [] : groupsOf(pool.filter(h => new Date(h.time).getTime() < hourAgo))
    // the cards shown: NOW's groups, then any Earlier today group you opened; and the jobs (downloads, copies)
    readonly property var cards: {
        const out = [];
        for (const j of NotifyHub.runningJobs) out.push({ job: j, app: j.app || "Downloads" });
        for (const g of nowGroups) out.push(g);
        for (const g of earlierGroups) if (expanded["e:" + g.app]) out.push(g);
        return out;
    }
    property int at: 0                    // the picked card (controller), -1 the header
    property int buttonsFor: -1           // X: the picked card's buttons get the focus
    property int buttonAt: 0
    function buttonsOf(c) {
        if (!c) return [];
        if (c.job) {
            const j = c.job, b = [];
            if (j.suspendable) b.push({ t: j.suspended ? "Resume" : "Pause", job: j.id, op: j.suspended ? "resume" : "suspend" });
            if (j.killable) b.push({ t: "Cancel", job: j.id, op: "cancel" });
            return b;
        }
        const h = c.items[0];
        void DeskState.liveRev;
        const acts = (h.actions || []).filter(a => a.id !== "default").map(a => ({ t: a.text, key: h.key, id: a.id }));
        if (!acts.length && h.entry) acts.push({ t: "Open", key: h.key, id: "default" });
        return acts;
    }
    function press(b) {
        if (b.job !== undefined) NotifyHub.jobAction(b.job, b.op);
        else if (!DeskState.invoke(b.key, b.id)) SettingsNav.toast("That notification's app closed, so its buttons don't work any more");
    }
    function openCard(c) {
        if (!c) return;
        if (c.job) { if (c.job.dest) Quickshell.execDetached(["xdg-open", c.job.dest]); return; }
        const h = c.items[0];
        if (DeskState.invoke(h.key, "default")) close();
        else SettingsNav.toast("Nothing to open for it: Delete takes it away");
    }
    function dropCard(c) { if (c && !c.job) for (const h of c.items) DeskState.forget(h.key); }

    // ------------------------------------------------------------------ Today: the month, events, weather, PCs
    property date month: new Date()
    property var calEvents: []
    property bool hasCalendar: false
    function ymd(d) { return Qt.formatDate(d, "yyyy-MM-dd"); }
    function readEvents() {
        const first = new Date(month.getFullYear(), month.getMonth(), 1);
        const from = new Date(first.getFullYear(), first.getMonth(), 1 - first.getDay());
        const to = new Date(from.getFullYear(), from.getMonth(), from.getDate() + 42);
        calRead.running = false;
        calRead.command = ["hearth-time", "--events", ymd(from), ymd(to)];
        calRead.running = true;
    }
    Process {
        id: calRead
        stdout: StdioCollector {
            onStreamFinished: {
                try { const r = JSON.parse(text.trim().split("\n").pop()); root.calEvents = r.events || []; root.hasCalendar = true; }
                catch (e) { root.calEvents = []; root.hasCalendar = false; }
            }
        }
        onExited: code => { if (code !== 0) root.hasCalendar = false; }
    }
    readonly property var eventDays: { const m = {}; for (const e of calEvents) m[e.date] = true; return m; }
    readonly property var nextEvent: calEvents.filter(e => !e.allDay && e.start > Date.now()).sort((a, b) => a.start - b.start)[0] || null
    function soon(ms) { const m = Math.round((ms - Date.now()) / 60000); return m < 60 ? "in " + m + " min" : "in " + Math.floor(m / 60) + " h " + (m % 60) + " min"; }
    function clock(ms) { return Qt.formatTime(new Date(ms), Settings.clock24 ? "HH:mm" : "h:mm AP"); }
    property var weather: ({})
    Process {
        id: weatherRead
        command: ["hearth-time", "--weather-summary"]
        stdout: StdioCollector { onStreamFinished: { try { root.weather = JSON.parse(text.trim().split("\n").pop() || "{}"); } catch (e) { root.weather = {}; } } }
    }
    property int pcsOn: -1
    Process {
        id: linkRead
        command: ["python3", decodeURIComponent(Qt.resolvedUrl("hearth-link-settings").toString().replace(/^file:\/\//, "")), "status"]
        stdout: StdioCollector { onStreamFinished: { try { const r = JSON.parse(text.trim().split("\n").pop() || "{}"); root.pcsOn = r.error ? -1 : (r.peers || []).filter(p => p && p.online).length + 1; } catch (e) { root.pcsOn = -1; } } }
    }
    // Settings › Date & time's extras (1.14, kept from the clock's old panel): world clocks and the next holiday
    readonly property var holMap: Cal.holidayMap(BarLayout.clockHolidays, [month.getFullYear(), month.getFullYear() + 1])
    readonly property string holidayLine: {
        const k = ymd(new Date()), ks = Object.keys(holMap).filter(x => x >= k).sort();
        return ks.length ? holMap[ks[0]] + " · " + Qt.formatDate(new Date(ks[0] + "T00:00:00"), "ddd d MMM") : "";
    }
    property var zoneOffsets: ({})
    Process {
        id: zoneRead
        running: root.shown && BarLayout.clockZones.length > 0
        command: ["python3", decodeURIComponent(Qt.resolvedUrl("hearth-widgets").toString().replace(/^file:\/\//, "")), "zones"].concat(BarLayout.clockZones)
        stdout: StdioCollector { onStreamFinished: { try { const o = JSON.parse(text.trim().split("\n").pop()); const m = {}; for (const z of o.zones || []) if (z.offset !== null) m[z.tz] = z.offset; root.zoneOffsets = m; } catch (e) {} } }
    }
    readonly property string zonesLine: BarLayout.clockZones.filter(z => zoneOffsets[z] !== undefined).map(z => {
        const d = new Date(Date.now() + new Date().getTimezoneOffset() * 60000 + zoneOffsets[z] * 60000);
        return z.split("/").pop().replace(/_/g, " ") + " " + Qt.formatTime(d, Settings.clock24 ? "HH:mm" : "h:mm AP");
    }).join(" · ")
    // Today's blocks: Every room's "today" surface; until you edit it, Hearth's (weather, a timer, now playing, Your PCs).
    readonly property var todayRec: { void BlockStore.rev; return BlockStore.surface("*", "today"); }
    readonly property bool todayOwn: todayRec.blocks.length > 0 || todayRec.own === true
    readonly property var todayBlocks: B.fitLayout(todayOwn ? todayRec.blocks : B.ready("today"), 4, 40)
    function editToday() {
        close();
        if (SettingsNav.blocks) SettingsNav.blocks.startEdit("", "", "*", "today");
        else SettingsNav.toast("The blocks didn't load, so Today can't be edited right now");
    }

    // ------------------------------------------------------------------ keys
    function step(d) {
        if (cards.length === 0) return;
        at = Math.max(0, Math.min(cards.length - 1, at + d));
        buttonsFor = -1;
    }
    Item {
        id: keys
        anchors.fill: parent
        focus: true
        Keys.onPressed: event => {
            const cols = root.compact ? 2 : 1;
            const c = root.cards[root.at];
            if (root.menu !== "") { if (event.key === Qt.Key_Escape) root.menu = ""; else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { DeskState.setDnd(!DeskState.dnd); root.menu = ""; } else return; event.accepted = true; return; }
            if (root.buttonsFor >= 0) {   // X: moving across a card's buttons
                const bl = root.buttonsOf(c);
                if (event.key === Qt.Key_Left) root.buttonAt = Math.max(0, root.buttonAt - 1);
                else if (event.key === Qt.Key_Right) root.buttonAt = Math.min(bl.length - 1, root.buttonAt + 1);
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { if (bl[root.buttonAt]) root.press(bl[root.buttonAt]); root.buttonsFor = -1; }
                else if (event.key === Qt.Key_Escape || event.key === Qt.Key_Menu) root.buttonsFor = -1;
                else return;
                event.accepted = true; return;
            }
            switch (event.key) {
            case Qt.Key_Up: root.step(-cols); break;
            case Qt.Key_Down: root.step(cols); break;
            case Qt.Key_Left: if (cols > 1) root.step(-1); else root.month = new Date(root.month.getFullYear(), root.month.getMonth() - 1, 1); break;
            case Qt.Key_Right: if (cols > 1) root.step(1); else root.month = new Date(root.month.getFullYear(), root.month.getMonth() + 1, 1); break;
            case Qt.Key_PageUp: case Qt.Key_PageDown: case Qt.Key_Tab: case Qt.Key_Backtab: root.tab = root.tab === "notes" ? "today" : "notes"; break;
            case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: root.openCard(c); break;
            case Qt.Key_Menu: if (root.buttonsOf(c).length) { root.buttonsFor = root.at; root.buttonAt = 0; } break;
            case Qt.Key_Y: if (root.tab === "notes") root.reply(); break;
            case Qt.Key_Delete: case Qt.Key_Backspace: root.dropCard(c); break;
            case Qt.Key_Escape: root.close(); break;
            default: return;
            }
            event.accepted = true;
        }
    }
    onMonthChanged: if (shown) readEvents()

    // ------------------------------------------------------------------ the sheet
    MouseArea { anchors.fill: parent; onClicked: root.close() }
    Item {
        id: sheet
        readonly property bool fromBottom: DeskState.barEdge === "bottom" && !DeskState.classicBar
        readonly property int topY: DeskState.topInset + 16
        readonly property int room: root.height - DeskState.topInset - DeskState.bottomInset - 32
        width: root.compact ? root.width - 40 : Math.min(1260, root.width - 80 - DeskState.leftInset - DeskState.rightInset)
        height: root.compact ? root.height - DeskState.topInset - DeskState.bottomInset - 40 : Math.min(room, 850)
        x: root.compact ? 20 : root.width - width - 40 - DeskState.rightInset
        y: fromBottom ? root.height - DeskState.bottomInset - height - 20 : topY
        MouseArea { anchors.fill: parent; onClicked: root.menu = "" }
        Loader { active: DeskState.firebox; source: "FireboxBlur.qml"; onLoaded: { item.window = root; item.glass = sheet; item.radius = 40; item.on = Qt.binding(() => root.visible); } }
        GlassMorph {
            id: morph
            anchors.fill: parent
            // out of the clock (the bar's right end) and back into it
            from: sheet.fromBottom ? Qt.rect(sheet.width - 260, sheet.height + 20, 110, 56) : Qt.rect(sheet.width - 260, -70, 110, 56)
            fromRad: 28; rad: 40; solid: true
            glass.firebox: true
            onClosed: { root.shown = false; root.closingNow = false; }

            // ---- a big screen: Notifications | Today side by side
            RowLayout {
                visible: !root.compact
                anchors { fill: parent; margins: 22 }
                spacing: 22
                ColumnLayout {
                    Layout.preferredWidth: 600
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 12
                    NotesHead {}
                    WaitedBanner {}
                    Flickable {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentHeight: noteCol.implicitHeight
                        clip: true
                        ColumnLayout {
                            id: noteCol
                            width: parent.width
                            spacing: 12
                            Label2 { visible: root.cards.length > 0; text: root.showWaited ? "WHILE YOU WERE IN " + root.waitedRoom.toUpperCase() : "NOW" }
                            Repeater {
                                model: root.cards
                                delegate: NoteCard { required property var modelData; required property int index; card: modelData; idx: index; Layout.fillWidth: true }
                            }
                            Text { visible: root.cards.length === 0; Layout.fillWidth: true; Layout.topMargin: 30; horizontalAlignment: Text.AlignHCenter; text: root.showWaited ? "Nothing waited" : "You're all caught up"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
                            EarlierRow {}
                        }
                    }
                }
                Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: Theme.tileEdge }
                ColumnLayout {
                    Layout.preferredWidth: 560
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 12
                    TodayHead {}
                    Flickable {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentHeight: todayGrid.height + 40
                        clip: true
                        TodayGrid { id: todayGrid; width: parent.width }
                        Text {
                            y: todayGrid.height + 12; width: parent.width
                            text: "The dashboard is blocks too: Edit adds, sizes and stacks them like the desktop."
                                  + [root.zonesLine, root.holidayLine].filter(x => !!x).map(x => "\n" + x).join("")
                            color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; wrapMode: Text.Wrap; lineHeight: 1.3
                        }
                    }
                }
            }

            // ---- a handheld (hand-5): tabs, cards two across, Today as a strip
            ColumnLayout {
                visible: root.compact
                anchors { fill: parent; margins: 24 }
                spacing: 14
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    TabPill { t: "Notifications · " + root.history.length; sel: root.tab === "notes"; onPicked: root.tab = "notes" }
                    TabPill { t: "Today"; sel: root.tab === "today"; onPicked: root.tab = "today" }
                    Item { Layout.fillWidth: true }
                    Text { text: "LB / RB"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 13 }
                    QuietBtn {}
                }
                Flickable {
                    visible: root.tab === "notes"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentHeight: handCol.implicitHeight
                    clip: true
                    ColumnLayout {
                        id: handCol
                        width: parent.width
                        spacing: 14
                        GridLayout {
                            Layout.fillWidth: true
                            columns: 2
                            rowSpacing: 14; columnSpacing: 16
                            Repeater {
                                model: root.cards
                                delegate: NoteCard { required property var modelData; required property int index; card: modelData; idx: index; Layout.fillWidth: true; Layout.preferredWidth: 100; small: true }
                            }
                        }
                        Text { visible: root.cards.length === 0; Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: "You're all caught up"; color: Theme.muted; font.family: Theme.font; font.pixelSize: 15 }
                        WaitedBanner {}
                        EarlierRow {}
                        TodayStrip {}
                    }
                }
                Flickable {
                    visible: root.tab === "today"
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentHeight: handToday.height + 20
                    clip: true
                    ColumnLayout {
                        width: parent.width
                        TodayHead {}
                        TodayGrid { id: handToday; Layout.fillWidth: true; implicitHeight: height }
                    }
                }
                Item { implicitHeight: 52; Layout.fillWidth: true }
            }

            // Quiet ▾
            Rectangle {
                visible: root.menu === "quiet"
                z: 5
                x: root.compact ? parent.width - width - 24 : 330; y: 70
                width: 300; height: qcol.implicitHeight + 16; radius: 22
                color: Theme.dark ? Qt.rgba(0.14, 0.12, 0.2, 0.97) : Qt.rgba(1, 1, 1, 0.97)
                border.width: 1; border.color: Theme.tileEdge
                Column {
                    id: qcol
                    anchors { left: parent.left; right: parent.right; top: parent.top; margins: 8 }
                    Repeater {
                        model: [{ t: "Everyone can reach you", on: !DeskState.dnd, act: "off" }, { t: "Quiet: only urgent ones pop up", on: DeskState.dnd, act: "on" },
                                { t: "Who can reach you in " + root.here + " ›", on: false, act: "room" }, { t: "Notification settings ›", on: false, act: "settings" }]
                        delegate: Rectangle {
                            required property var modelData
                            width: qcol.width; height: 42; radius: 16
                            color: qma.containsMouse ? Theme.tileOver : "transparent"
                            Text { anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } text: modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: modelData.on ? Font.Bold : Font.Normal }
                            MouseArea {
                                id: qma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.menu = "";
                                    if (modelData.act === "off") DeskState.setDnd(false);
                                    else if (modelData.act === "on") DeskState.setDnd(true);
                                    else if (modelData.act === "room") { SettingsNav.roomsAt = Activities.current; root.close(); SettingsNav.openPage("rooms"); }
                                    else { root.close(); SettingsNav.openPage("notifications"); }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Y reply: the box for the picked card's answer (NotifReply.qml: Enter sends it back to the app; Esc closes)
    Rectangle {
        visible: !!root.replyTo && root.shown
        anchors { horizontalCenter: hints.horizontalCenter; bottom: hints.top; bottomMargin: 12 }
        width: Math.min(root.width - 40, 560); height: replyCol.implicitHeight + 28; radius: 22
        color: Qt.rgba(Theme.panel.r, Theme.panel.g, Theme.panel.b, 0.96); border.width: 1; border.color: Theme.tileEdge
        ColumnLayout {
            id: replyCol
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
            spacing: 8
            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.replyTo ? "Reply to " + (root.replyTo.appName || "it") + (root.replyTo.summary ? ": " + root.replyTo.summary : "") : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
            NotifReply { id: replyBox; notification: root.replyTo; onSent: { SettingsNav.toast("Sent"); root.replyTo = null; keys.forceActiveFocus(); } onCancelled: { root.replyTo = null; keys.forceActiveFocus(); } }
        }
        onVisibleChanged: if (visible) Qt.callLater(() => replyBox.focusInput())
    }
    // the controller's hints, under the sheet (a handheld) or beside it
    Rectangle {
        id: hints
        visible: root.shown && !root.closingNow && (root.compact || SettingsNav.input === "pad")
        readonly property var list: root.compact ? [["A", "open", "#3fae5a"], ["X", "buttons", "#3b82f6"], ["Y", "reply", "#d9a521"], ["LB RB", "tabs", "#ffffff"], ["B", "close", "#d9483b"]]
                                                 : [["A", "open", "#3fae5a"], ["X", "its buttons", "#3b82f6"], ["LB/RB", "tabs", "#ffffff"], ["B", "close", "#d9483b"]]
        width: hintRow.implicitWidth + 36; height: 48; radius: 24
        x: root.compact ? (root.width - width) / 2 : 40
        y: root.compact ? sheet.y + sheet.height - height - 22 : sheet.y + sheet.height - height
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

    // ------------------------------------------------------------------ parts
    component Label2: Text { color: Theme.muted; font.family: Theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; font.letterSpacing: 1.3 }
    component Pill: Rectangle {
        id: pl
        property string t
        property string icon: ""
        property bool strong: false
        property bool ring: false
        signal picked()
        implicitWidth: prow.implicitWidth + 28; implicitHeight: 34; radius: 17
        color: strong ? "#ffffff" : pma.containsMouse ? Theme.tileOver : Theme.tile
        border.width: ring ? 3 : 1; border.color: ring ? Theme.accent : Theme.tileEdge
        transform: GelPress { pressed: pma.pressed; item: pl }
        Row {
            id: prow
            anchors.centerIn: parent
            spacing: 6
            Icon { visible: pl.icon !== ""; anchors.verticalCenter: parent.verticalCenter; name: pl.icon; size: 15; color: pl.strong ? Theme.accentInk : Theme.text }
            Text { anchors.verticalCenter: parent.verticalCenter; text: pl.t; color: pl.strong ? "#1b1530" : Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold }
        }
        Accessible.role: Accessible.Button
        Accessible.name: t
        MouseArea { id: pma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pl.picked() }
    }
    component TabPill: Pill { property bool sel: false; strong: sel; implicitHeight: 44; radius: 22 }
    component QuietBtn: Pill {
        icon: DeskState.dnd || SettingsNav.roomReach !== "all" ? "bell-off" : "bell"
        t: DeskState.dnd ? "Quiet ▾" : SettingsNav.roomReach === "family" ? "Family only" : SettingsNav.roomReach === "none" ? "Nobody" : "Everyone ▾"
        onPicked: root.menu = root.menu === "quiet" ? "" : "quiet"
    }
    component NotesHead: RowLayout {
        Layout.fillWidth: true
        spacing: 8
        Text { text: "Notifications"; color: Theme.text; font.family: Theme.font; font.pixelSize: 24; font.weight: Font.Bold }
        Item { Layout.fillWidth: true }
        Pill { icon: "bell-off"; t: DeskState.dnd ? "Quiet: on ▾" : "Quiet ▾"; onPicked: root.menu = root.menu === "quiet" ? "" : "quiet" }
        Pill { t: "Clear all"; visible: root.history.length > 0; onPicked: { DeskState.clearHistory(); root.at = 0; } }
    }
    component WaitedBanner: Rectangle {
        id: wb
        visible: root.waited.length > 0
        Layout.fillWidth: true
        implicitHeight: 62; radius: 24
        color: Qt.rgba(1, 0.86, 0.6, Theme.dark ? 0.16 : 0.35)
        border.width: 1; border.color: Theme.tileEdge
        RowLayout {
            anchors { fill: parent; leftMargin: 18; rightMargin: 12 }
            spacing: 12
            Icon { name: "couch"; size: 22; color: Theme.text }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { Layout.fillWidth: true; text: "While you were in " + root.waitedRoom + ", " + root.waited.length + " waited"; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 15; font.weight: Font.Bold }
                Text { Layout.fillWidth: true; visible: !root.compact; text: root.waitedLine; elide: Text.ElideRight; color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
            }
            Pill { t: root.showWaited ? "Show all" : "Show them"; onPicked: { root.showWaited = !root.showWaited; root.at = 0; if (!root.showWaited) DeskState.waitSeen = Date.now(); } }
        }
    }
    component EarlierRow: RowLayout {
        visible: root.earlierGroups.length > 0 || !root.compact
        Layout.fillWidth: true
        Layout.topMargin: 6
        spacing: 12
        Label2 { visible: root.earlierGroups.length > 0; text: "EARLIER TODAY" }
        Repeater {
            model: root.earlierGroups.slice(0, root.compact ? 3 : 4)
            delegate: Text {
                required property var modelData
                readonly property bool open: !!root.expanded["e:" + modelData.app]
                text: modelData.app + " · " + modelData.items.length; color: Theme.text; opacity: open ? 1 : 0.8
                font.family: Theme.font; font.pixelSize: 13; font.underline: open || ema.containsMouse
                MouseArea { id: ema; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: { const o = Object.assign({}, root.expanded); o["e:" + modelData.app] = !o["e:" + modelData.app]; root.expanded = o; } }
            }
        }
        Item { Layout.fillWidth: true }
        Text {
            text: "Notification settings ›"; color: Theme.text; opacity: nsm.containsMouse ? 1 : 0.8; font.family: Theme.font; font.pixelSize: 13
            MouseArea { id: nsm; anchors.fill: parent; anchors.margins: -6; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.close(); SettingsNav.openPage("notifications"); } }
        }
    }
    component NoteCard: Item {
        id: nc
        property var card: null
        property int idx: 0
        property bool small: false
        readonly property bool picked: root.at === idx && (SettingsNav.input === "pad" || root.compact)
        readonly property bool isJob: !!card && !!card.job
        readonly property var h: card && !isJob ? card.items[0] : null
        readonly property int more: card && !isJob ? card.items.length - 1 : 0
        readonly property bool open: card && !isJob && !!root.expanded[card.app]
        readonly property var buttons: root.buttonsOf(card)
        implicitHeight: body.implicitHeight + 30 + (more > 0 && !open ? 8 : 0)
        // a group with more under it: the edge of the next card shows (stacked)
        Rectangle {
            visible: nc.more > 0 && !nc.open
            x: 16; width: parent.width - 32; y: parent.height - 18; height: 18; radius: 12
            color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
        }
        Rectangle {
            id: face
            width: parent.width
            height: parent.height - (nc.more > 0 && !nc.open ? 8 : 0)
            radius: 26
            color: Theme.tile
            border.width: nc.picked ? 3 : 1
            border.color: nc.picked ? Theme.accent : Theme.tileEdge
            Rectangle { x: 26; width: parent.width - 52; y: 2; height: 2; radius: 1; color: Qt.rgba(1, 1, 1, 0.55) }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { root.at = nc.idx; root.openCard(nc.card); } }
            ColumnLayout {
                id: body
                anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16; leftMargin: 18 }
                spacing: 4
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12
                    AppIcon { size: nc.small ? 30 : 32; icon: nc.isJob ? (nc.card.job.icon || "") : (nc.h.icon || ""); appId: nc.isJob ? (nc.card.job.entry || "") : (nc.h.entry || ""); Layout.alignment: Qt.AlignTop }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            spacing: 8
                            Text { text: nc.card ? nc.card.app : ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold; elide: Text.ElideRight; Layout.maximumWidth: nc.width * 0.5 }
                            Text { text: nc.isJob ? "now" : root.ago(nc.h.time); color: Theme.muted; font.family: Theme.font; font.pixelSize: 12 }
                            Pill { visible: nc.more > 0; t: nc.open ? "fewer" : nc.more + " more"; implicitHeight: 22; radius: 11
                                onPicked: { const o = Object.assign({}, root.expanded); o[nc.card.app] = !o[nc.card.app]; root.expanded = o; } }
                        }
                        Text { Layout.fillWidth: true; text: nc.isJob ? (nc.card.job.title || "") : (nc.h.summary || ""); visible: text !== ""; color: Theme.text; font.family: Theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; elide: Text.ElideRight; textFormat: Text.PlainText }
                        Text {
                            Layout.fillWidth: true
                            text: nc.isJob ? [nc.card.job.percent >= 0 ? nc.card.job.percent + " %" : "", nc.card.job.info, nc.card.job.detail, nc.card.job.suspended ? "Paused" : ""].filter(x => !!x).join(" · ") : (nc.h.body || "")
                            visible: text !== ""; color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 13
                            elide: Text.ElideRight; maximumLineCount: nc.small ? 1 : 2; wrapMode: Text.Wrap; textFormat: Text.PlainText
                        }
                        Rectangle {   // a job's progress
                            visible: nc.isJob && nc.card.job.percent >= 0
                            Layout.fillWidth: true; implicitHeight: 5; radius: 3; color: Qt.rgba(1, 1, 1, 0.2)
                            Rectangle { height: parent.height; radius: 3; width: parent.width * Math.max(0.02, nc.isJob ? Math.max(0, nc.card.job.percent) / 100 : 0); color: Theme.accent }
                        }
                        // the group's other ones, when opened
                        Repeater {
                            model: nc.open ? nc.card.items.slice(1, 6) : []
                            delegate: Text {
                                required property var modelData
                                Layout.fillWidth: true
                                text: "· " + [modelData.summary, modelData.body].filter(x => !!x).join(": ") + "  " + root.ago(modelData.time)
                                color: Theme.text; opacity: 0.85; font.family: Theme.font; font.pixelSize: 13; elide: Text.ElideRight; textFormat: Text.PlainText
                            }
                        }
                        Flow {
                            Layout.fillWidth: true
                            Layout.topMargin: 6
                            visible: nc.buttons.length > 0
                            spacing: 8
                            Repeater {
                                model: nc.buttons
                                delegate: Pill {
                                    required property var modelData
                                    required property int index
                                    t: modelData.t
                                    strong: index === 0 && !nc.isJob && nc.buttons.length > 1
                                    ring: root.buttonsFor === nc.idx && root.buttonAt === index
                                    onPicked: root.press(modelData)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    component TodayHead: RowLayout {
        Layout.fillWidth: true
        spacing: 12
        Text { text: "Today"; color: Theme.text; font.family: Theme.font; font.pixelSize: 24; font.weight: Font.Bold }
        Text { text: Qt.formatDate(new Date(), "dddd, MMMM d"); color: Theme.muted; font.family: Theme.font; font.pixelSize: 16; Layout.fillWidth: true; elide: Text.ElideRight }
        Pill { icon: "edit"; t: "Edit"; onPicked: root.editToday() }
    }
    // Today's grid: 4 across; the calendar block draws the month (desk-07), every other kind its own face (BlockFace).
    component TodayGrid: Item {
        id: tg
        readonly property real gap: 14
        readonly property real cw: (width - 3 * gap) / 4
        readonly property real ch: Math.max(96, cw * 0.62)   // a wide handheld sheet: taller squares, so faces keep their shape
        height: root.todayBlocks.reduce((m, b) => Math.max(m, (b.y + b.h) * (ch + gap)), 0)
        Repeater {
            model: root.todayBlocks
            delegate: Rectangle {
                id: tb
                required property var modelData
                x: modelData.x * (tg.cw + tg.gap); y: modelData.y * (tg.ch + tg.gap)
                width: modelData.w * tg.cw + (modelData.w - 1) * tg.gap
                height: modelData.h * tg.ch + (modelData.h - 1) * tg.gap
                radius: 26
                color: Theme.tile
                border.width: 1; border.color: Theme.tileEdge
                clip: true
                Rectangle { x: 26; width: parent.width - 52; y: 2; height: 2; radius: 1; color: Qt.rgba(1, 1, 1, 0.55) }
                Loader {
                    anchors { fill: parent; margins: tb.modelData.h === 1 ? 8 : 12 }
                    sourceComponent: tb.modelData.kind === "calendar" ? monthC : faceC
                    onLoaded: if (item.block !== undefined) { item.block = tb.modelData; item.live = Qt.binding(() => root.shown); }   // nothing runs while the sheet is closed (red flag 19)
                }
            }
        }
    }
    Component { id: faceC; BlockFace { } }
    Component {
        id: monthC
        ColumnLayout {
            spacing: 4
            RowLayout {
                Layout.fillWidth: true
                Text { text: Qt.formatDate(root.month, "MMMM"); color: Theme.text; font.family: Theme.font; font.pixelSize: 16; font.weight: Font.Bold; Layout.fillWidth: true }
                Text { text: "‹"; color: Theme.text; font.pixelSize: 18; MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: root.month = new Date(root.month.getFullYear(), root.month.getMonth() - 1, 1) } }
                Text { text: "›"; color: Theme.text; font.pixelSize: 18; MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: root.month = new Date(root.month.getFullYear(), root.month.getMonth() + 1, 1) } }
            }
            GridLayout {
                Layout.fillWidth: true
                columns: 7
                rowSpacing: 2; columnSpacing: 0
                Repeater {
                    model: ["S", "M", "T", "W", "T", "F", "S"]
                    delegate: Text { required property var modelData; Layout.fillWidth: true; horizontalAlignment: Text.AlignHCenter; text: modelData; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11 }
                }
                Repeater {
                    model: {
                        const first = new Date(root.month.getFullYear(), root.month.getMonth(), 1);
                        const n = new Date(root.month.getFullYear(), root.month.getMonth() + 1, 0).getDate();
                        const out = [];
                        for (let i = 0; i < first.getDay(); i++) out.push(0);
                        for (let d = 1; d <= n; d++) out.push(d);
                        return out;
                    }
                    delegate: Item {
                        required property var modelData
                        readonly property date day: new Date(root.month.getFullYear(), root.month.getMonth(), modelData || 1)
                        readonly property bool today: modelData > 0 && root.ymd(day) === root.ymd(new Date())
                        Layout.fillWidth: true
                        implicitHeight: 28
                        Rectangle { visible: parent.today; anchors.centerIn: parent; width: 26; height: 26; radius: 13; color: "#ffffff" }
                        Text { anchors.centerIn: parent; visible: modelData > 0; text: modelData; color: parent.today ? "#1b1530" : Theme.text; font.family: Theme.font; font.pixelSize: 12; font.weight: parent.today ? Font.Bold : Font.Normal }
                        Rectangle { visible: modelData > 0 && !!root.eventDays[root.ymd(parent.day)]; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom } width: 4; height: 4; radius: 2; color: "#6aa8ff" }
                    }
                }
            }
            Item { Layout.fillHeight: true }
            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Theme.tileEdge }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Rectangle { implicitWidth: 3; implicitHeight: 32; radius: 2; color: "#6aa8ff" }
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Text { Layout.fillWidth: true; text: root.nextEvent ? root.nextEvent.title : root.hasCalendar ? "Nothing coming up" : "Get Hearth Calendar for your events"; elide: Text.ElideRight; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.Bold }
                    Text { Layout.fillWidth: true; visible: !!root.nextEvent; text: root.nextEvent ? root.clock(root.nextEvent.start) + " · " + root.soon(root.nextEvent.start) : ""; color: Theme.muted; font.family: Theme.font; font.pixelSize: 11 }
                }
            }
        }
    }
    // hand-5: Today in a strip under the notifications (RB for all of it)
    component TodayStrip: Rectangle {
        Layout.fillWidth: true
        implicitHeight: 44; radius: 22
        color: Theme.tile; border.width: 1; border.color: Theme.tileEdge
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.tab = "today" }
        Row {
            anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
            spacing: 22
            Label2 { anchors.verticalCenter: parent.verticalCenter; text: "TODAY · RB" }
            Repeater {
                model: [{ i: "calendar", t: root.nextEvent ? root.nextEvent.title + "  " + root.clock(root.nextEvent.start) : "" },
                        { i: "cloud", t: root.weather.line || "" }, { i: "headphones", t: mediaNow.title },
                        { i: "display", t: root.pcsOn > 0 ? root.pcsOn + (root.pcsOn === 1 ? " PC on" : " PCs on") : "" }].filter(x => !!x.t)
                delegate: Row {
                    required property var modelData
                    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                    spacing: 6
                    Icon { anchors.verticalCenter: parent.verticalCenter; name: modelData.i; size: 15; color: Theme.text }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.t; color: Theme.text; font.family: Theme.font; font.pixelSize: 13; font.weight: Font.DemiBold }
                }
            }
        }
    }
    // what's playing, for the strip (QuickMedia.qml: MPRIS, loaded by file name)
    QtObject { id: mediaNow; property string title: mediaSrc.item && mediaSrc.item.has ? (mediaSrc.item.player.trackTitle || "") : "" }
    Loader { id: mediaSrc; source: "QuickMedia.qml"; visible: false }

    IpcHandler {
        target: "notifysheet"
        function open(): void { if (!root.shown) root.open(null, false); }
        function close(): void { root.close(); }
        function tab(t: string): void { root.tab = t; }
        function showWaited(): void { root.showWaited = true; }
        function quiet(): void { root.menu = "quiet"; }
        function reply(): void { root.reply(); }   // pictures and checks: Y on the picked card (hand-5)
        function state(): string {
            return JSON.stringify({ shown: root.shown, compact: root.compact, tab: root.tab, cards: root.cards.map(c => c.job ? "job:" + c.app : c.app + ":" + c.items.length),
                                    earlier: root.earlierGroups.map(g => g.app + ":" + g.items.length), waited: root.waited.length, waitedRoom: root.waitedRoom,
                                    today: root.todayBlocks.map(b => b.kind + " " + b.x + "," + b.y + " " + b.w + "x" + b.h), own: root.todayOwn, calendar: root.hasCalendar });
        }
        // pictures and checks: notifications as apps send them (Hearth's own history, kept like any other)
        function sample(): void {
            const now = Date.now();
            const add = (o, minAgo, held, room) => { const k = DeskState.rememberOwn(o); const h = DeskState.item(k); if (h) { h.time = new Date(now - minAgo * 60000); if (held) DeskState.markHeld(k, room); } };
            add({ app: "Mail", summary: "Your order shipped", body: "Arrives Monday" }, 300, false, "");
            add({ app: "Mail", summary: "Weekly backup report", body: "All 3 PCs backed up" }, 280, false, "");
            add({ app: "Capture", summary: "Screenshot saved", body: "Pictures/Screenshots" }, 200, false, "");
            add({ app: "Discord", summary: "Sam: gg", body: "#bfme-night" }, 50, true, "Couch");
            add({ app: "Discord", summary: "Ava: who's on?", body: "#general" }, 30, true, "Couch");
            add({ app: "Discord", summary: "Mike: you on tonight?", body: "#bfme-night" }, 3, true, "Couch");
            add({ app: "Hearth Store", summary: "Mantel 1.18.21 is ready", body: "Needs signing out once to finish" }, 12, false, "");
            add({ app: "Hearth Helper", summary: "Set Elden Ring to Proton 10", body: "It starts now. Undo is here or in the Helper." }, 60, false, "");
            DeskState.history = DeskState.history.slice();
        }
    }
}
