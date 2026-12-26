// A room's own desktop of blocks (the Mantel overhaul, desk-02; the one block system: blocks.js, BlockStore.qml).
// Each screen shows the blocks of the room you're in (and those on every room), on the page you're on, on a grid that
// fits that screen at any scale (blocks.js fit). Windows open over them. A screen a block was put on that isn't plugged
// in: shown on the main screen until it's back, never moved. The editor (BlockEditor.qml, desk-03/04) opens from a long
// press on the desktop or a block, Super+E, or holding the controller's ☰.
// Loaded by shell.qml by file name: a problem here only loses the blocks (the 1.14 widgets draw the desktop then).
//   quickshell ipc -p <shell> call blocks list | edit | done | page <n> | ready <room> <desk|couch> | add <kind> | state
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "blocks.js" as B

Scope {
    id: root
    readonly property string room: Activities.blocksRoom   // its own blocks, or Desk's (Rooms, fully customizable: Desktop blocks)
    readonly property var screenNames: Quickshell.screens.map(s => s.name)
    property string editOn: ""                       // the screen the editor is open on
    property string editPick: ""
    readonly property bool owns: BlockStore.ownsDesktop     // (Widgets.qml reads this, never BlockStore itself)
    readonly property bool hasBlocks: { void BlockStore.rev; return BlockStore.shown(room, "desktop", BlockStore.page(room)).length > 0; }

    function gridFor(scr) {
        const s = BlockStore.surface(room, "desktop");
        return B.fit(scr ? scr.width : 1920, scr ? scr.height : 1080, s.density,
                     { top: DeskState.topInset + B.handInset(scr ? scr.width : 1920, scr ? scr.height : 1080, Theme.handheld), bottom: DeskState.bottomInset, left: DeskState.leftInset, right: DeskState.rightInset },
                     B.extent(s.blocks));   // hand-2: a layout a bit bigger than a handheld's grid takes smaller squares, not a 2nd page
    }
    function onScreen(b, name) {
        const want = b.cfg && b.cfg.screen ? b.cfg.screen : "";
        const home = want && screenNames.indexOf(want) >= 0 ? want : MainScreen.name;
        return home === name;
    }
    property string editRoom: ""                     // a room other than the one you're in (Settings › Rooms › Edit this desktop)
    property string editSurf: ""                     // another surface than the desktop (Today's ✎ Edit: "today")
    // A block on the desktop of the room you're in (something dragged out of an app onto it, desk-10)
    function addHere(kind, cfg) { return BlockStore.addBlock(Activities.blocksRoom, "desktop", kind, cfg); }
    // what a whole-screen layout can start while it's tried (shell.qml gives them)
    property var launcher: null
    property var quick: null
    property var filesApp: null
    property var powerMenu: null
    property var editGiven: null                     // {screen, title}: a whole-screen layout to start from (nothing kept until Keep this)
    // The desktop you're on is what opens: the room's blocks, or a whole-screen one (Build anything) while that's in use
    // The KDE Plasma theme edits the desktop its own way (PlasmaEdit.qml): on the desktop itself, never a copy of it.
    property string plasmaOn: ""             // …and so does the Mac theme, with its widget gallery (MacEdit.qml)
    readonly property string themeEditor: Settings.theme === "plasma" ? "PlasmaEdit.qml" : Settings.theme === "macos" ? "MacEdit.qml" : ""
    property string plasmaPanel: ""
    property bool plasmaFailed: false
    function plasmaEdit(scrName, pick, panel) {
        if (themeEditor === "" || (panel && Settings.theme !== "plasma") || plasmaFailed || !BlockStore.ownsDesktop) return false;
        editPick = pick || ""; plasmaPanel = panel || "";
        plasmaOn = scrName || MainScreen.name;
        return true;
    }
    function startEdit(scrName, pick, room, surf) {
        if (!editSay && !room && (!surf || surf === "desktop") && !(ScreenLayout.on && !ScreenLayout.failed) && plasmaEdit(scrName, pick, "")) return;
        editPick = pick || "";
        editRoom = room || "";
        editSurf = surf || (!room && ScreenLayout.on && !ScreenLayout.failed ? "screen" : "");
        editOn = scrName || MainScreen.name;
    }
    // Describe it (the owner, Dec 22: part of Blocks): the editor, its box ready to type in; TEXT asked straight away
    property bool editSay: false
    property string editAsk: ""
    function say(text, surf) { editSay = true; editAsk = text || ""; const e = SettingsNav.blockEditor; if (e) { e.saying = false; e.saying = true; if (editAsk) e.sayText(editAsk); editSay = false; return; } startEdit("", "", "", surf); }
    function stopEdit() { editOn = ""; plasmaOn = ""; editSay = false; editAsk = ""; editGiven = null; }
    // A whole-screen desktop: yours as it is (no layout), or LAYOUT to start from, called TITLE; say: Describe it ready to type in
    function editScreen(layout, title, say) {
        const e = SettingsNav.blockEditor;
        if (e) { e.openWith("screen", layout, title); if (say) e.askScreen(""); return; }
        editGiven = layout ? { screen: layout, title: title || "" } : null;
        editSay = say === true; editAsk = "";
        startEdit("", "", "", "screen");
    }
    function editReadyScreen(id) {
        const r = ScreenLayout.readyMade.find(x => x.id === id);
        if (!r) return;
        readyFile.path = ""; readyFile.title = r.name; readyFile.path = ScreenLayout.readyFile(id);
    }
    FileView { id: readyFile; property string title: ""; path: ""; onLoaded: { let o = null; try { o = JSON.parse(text()); } catch (e) {} if (o) root.editScreen(o, title, false); } }
    readonly property var noScreen: ({ grid: { cols: 24, rows: 14 }, background: { kind: "gradient", from: "#1a1410", to: "#0c0907" }, look: {}, blocks: [] })
    // A room's desktop, small (the room cards in "Where are you?", the room chip's peek, Settings › Rooms): its blocks on
    // page 0 of the main screen, as fractions of the screen ({x, y, w, h, kind, name}).
    function mini(r) {
        void BlockStore.rev;
        const scr = MainScreen.screen, g = gridFor(scr), W = scr ? scr.width : 1920, H = scr ? scr.height : 1080;
        return BlockStore.shown(r, "desktop", 0).map(b => { const q = B.rect(b, g); const t = B.info(b.kind); return { x: q.x / W, y: q.y / H, w: q.w / W, h: q.h / H, kind: b.kind, name: t ? t.name : "" }; });
    }
    function count(r) { void BlockStore.rev; return { blocks: BlockStore.surface(r, "desktop").blocks.length, pages: BlockStore.pages(r, "desktop") }; }
    function copyDesktop(from, to) { BlockStore.copyRoom(from, to, "desktop"); }
    function useReady(r, name) { BlockStore.useReady(r, name); }
    Binding { target: BlockStore; property: "editing"; value: root.editOn }
    Component.onCompleted: SettingsNav.blocks = root
    Component.onDestruction: if (SettingsNav.blocks === root) SettingsNav.blocks = null

    Variants {
        model: BlockStore.ownsDesktop ? MainScreen.desktops : []
        delegate: Component {
            Scope {
                id: per
                required property ShellScreen modelData
                readonly property var grid: root.gridFor(per.modelData)
                readonly property int page: BlockStore.page(root.room)
                // drawn to fit this screen (a smaller one reflows; the file isn't changed): blocks.js fitLayout
                readonly property var layout: { void BlockStore.rev; const all = BlockStore.surface(root.room, "desktop").blocks.concat(root.room === "*" ? [] : BlockStore.surface("*", "desktop").blocks);
                                                 return B.fitLayout(all.filter(b => root.onScreen(b, per.modelData.name)), per.grid.cols, per.grid.rows); }
                readonly property var ids: layout.filter(b => b.page === page).map(b => b.id)
                readonly property int pageCount: Math.max(BlockStore.pages(root.room, "desktop"), layout.reduce((m, b) => Math.max(m, b.page + 1), 1))
                Variants {
                    model: per.ids
                    delegate: Component { BlockWindow { screen: per.modelData; room: root.room; grid: per.grid; editor: root; placed: per.layout } }
                }
                // hand-2: on a handheld, what the controller does on the desktop (Pad.qml: A opens, Y the search, a View tap
                // "Where are you?", ☰ quick settings), top right, as a slim glass pill; only while the controller is used (a handheld
                // by name, or a handheld-sized screen as quick settings and the notification sheet decide)
                PanelWindow {
                    screen: per.modelData
                    visible: (Theme.handheld || per.modelData.height <= 820 && per.modelData.width <= 1300) && SettingsNav.input === "pad" && per.modelData.name === MainScreen.name && root.editOn === "" && !DeskState.overlayShown
                    WlrLayershell.layer: WlrLayer.Bottom
                    WlrLayershell.namespace: "hearth-block-hints"
                    exclusionMode: ExclusionMode.Ignore
                    anchors { top: true; right: true }
                    margins { top: DeskState.topInset + 12; right: 16 }
                    implicitWidth: deskHints.implicitWidth + 28
                    implicitHeight: 44
                    color: "transparent"
                    Frame { anchors.fill: parent; rad: 22 }   // Glass when Glass is on (Theme.glassOn), the look's own otherwise
                    Row {
                        id: deskHints
                        anchors.centerIn: parent
                        spacing: 14
                        Repeater {
                            model: [["A", "open", "#3fae5a"], ["Y", "search", "#d9a521"], ["View", "rooms", "#ffffff"], ["☰", "quick settings", "#ffffff"]]
                            delegate: Row {
                                required property var modelData
                                spacing: 6
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.max(24, hbT.implicitWidth + 12); height: 24; radius: 12; color: modelData[2]
                                    Text { id: hbT; anchors.centerIn: parent; text: modelData[0]; color: modelData[2] === "#ffffff" ? "#1b1b1b" : "white"; font.family: Theme.font; font.pixelSize: 12; font.bold: true }
                                }
                                Text { anchors.verticalCenter: parent.verticalCenter; text: modelData[1]; color: Theme.text; font.family: Theme.font; font.pixelSize: 14 }
                            }
                        }
                    }
                }
                // the page dots above the bar when the room has more than one page (desk-02); press one to go there
                PanelWindow {
                    screen: per.modelData
                    visible: per.pageCount > 1 && per.modelData.name === MainScreen.name && root.editOn === ""
                    WlrLayershell.layer: WlrLayer.Bottom
                    WlrLayershell.namespace: "hearth-block-pages"
                    exclusionMode: ExclusionMode.Ignore
                    anchors { bottom: true }
                    margins { bottom: DeskState.bottomInset + 14 }
                    implicitWidth: dots.implicitWidth + 24
                    implicitHeight: 26
                    color: "transparent"
                    Frame { anchors.fill: parent; rad: 13; windowAt: Qt.point((per.modelData.width - parent.width) / 2, per.modelData.height - DeskState.bottomInset - 14 - parent.height); screenSize: Qt.size(per.modelData.width, per.modelData.height) }
                    Row {
                        id: dots
                        anchors.centerIn: parent
                        spacing: 7
                        Repeater {
                            model: per.pageCount
                            delegate: Rectangle {
                                required property int index
                                width: index === per.page ? 22 : 8; height: 8; radius: 4
                                color: Theme.text; opacity: index === per.page ? 0.95 : 0.45
                                Behavior on width { NumberAnimation { duration: Theme.still ? 0 : Theme.calm; easing.type: Easing.OutCubic } }
                                MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: { const o = Object.assign({}, BlockStore.pageOf); o[root.room] = index; BlockStore.pageOf = o; } }
                            }
                        }
                    }
                }
            }
        }
    }

    Loader {
        active: root.plasmaOn !== ""
        source: active ? root.themeEditor : ""
        onLoaded: { item.blocks = root; item.screenName = root.plasmaOn; item.start(root.editPick, root.plasmaPanel); }
        onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: the theme's own editor (" + root.themeEditor + ") couldn't load"); root.plasmaFailed = true; root.plasmaOn = ""; root.startEdit("", ""); }
    }
    // the editor (desk-03, desk-04, hand-3), on the screen it was opened on
    Loader {
        active: root.editOn !== ""
        source: "BlockEditor.qml"
        onLoaded: { item.blocks = root; item.screenName = Qt.binding(() => root.editOn); item.pick = root.editPick; if (root.editRoom) item.room = root.editRoom; if (root.editGiven) { item.given = root.editGiven; root.editGiven = null; } if (root.editSurf) item.surf = root.editSurf; if (root.editSay) { item.saying = true; if (root.editAsk) item.sayText(root.editAsk); root.editSay = false; } }
        onStatusChanged: if (status === Loader.Error) { console.warn("Mantel: the block editor (BlockEditor.qml) couldn't load"); root.editOn = ""; SettingsNav.toast("The editor couldn't open; nothing was changed"); }
    }

    IpcHandler {
        target: "blocks"
        function list(): string { return JSON.stringify(BlockStore.shown(root.room, "desktop", BlockStore.page(root.room)).map(b => ({ id: b.id, kind: b.kind, x: b.x, y: b.y, w: b.w, h: b.h, page: b.page }))); }
        function edit(): string { root.startEdit("", ""); return "editing"; }
        function say(text: string): string { root.say(text, ""); return "asked"; }   // Describe it, with these words ("": only ready to type in)
        function done(): void { if (SettingsNav.blockEditor) SettingsNav.blockEditor.finish(); else root.stopEdit(); }
        function page(n: int): void { BlockStore.setPage(root.room, n); }
        function nextPage(): void { BlockStore.setPage(root.room, BlockStore.page(root.room) + 1); }
        function previousPage(): void { BlockStore.setPage(root.room, BlockStore.page(root.room) - 1); }
        function ready(room: string, name: string): void { BlockStore.useReady(room, name); }
        // the Rust Settings app's Rooms page (couch.rs, desk-05's Its own desktop): edit ROOM's desktop, start it from Desk's
        function editRoom(room: string): string { root.startEdit("", "", room); return "editing " + room; }
        // Settings › Desktop layout: the editor on one of its places (desktop, today, lock)
        function editSurf(surf: string): string { const e = SettingsNav.blockEditor; if (e) e.openTab(surf); else root.startEdit("", "", "", surf === "desktop" ? "" : surf); return "editing " + surf; }
        // a whole-screen layout: what's picked, its changes, kept (pictures and checks)
        function pick(id: string): void { const e = SettingsNav.blockEditor; if (e && e.draft.some(b => b.id === id)) { e.picked = id; e.inspect = e.scr; } }
        function move(dx: int, dy: int): void { const e = SettingsNav.blockEditor; if (e) e.moveBy(dx, dy); }
        function size(dir: int): void { const e = SettingsNav.blockEditor; if (e) e.sizeBy(dir); }
        function put(kind: string): void { const e = SettingsNav.blockEditor; if (e) e.place(kind); }
        function undo(): void { const e = SettingsNav.blockEditor; if (e) e.undo(); }
        function cancel(): void { const e = SettingsNav.blockEditor; if (e) e.putBack(); }
        function copy(from: string, to: string): string { if (!from || !to || from === to) return "nothing to copy"; BlockStore.copyRoom(from, to, "desktop"); return "copied"; }
        // pictures and checks: a controller button pressed and let go in the editor (hand-3: Y slides up the sheet)
        function pad(b: string): void { const e = SettingsNav.blockEditor; if (e) { e.pad(b, true); e.pad(b, false); } }
        function state(): string {
            const e = SettingsNav.blockEditor;
            return JSON.stringify({ owns: BlockStore.ownsDesktop, room: root.room, moved: BlockStore.moveResult, editing: root.editOn, pages: BlockStore.pages(root.room, "desktop"),
                                    editor: e ? { room: e.room, surf: e.surf, draft: e.draft.length, here: e.here.length, page: e.page, picked: e.picked, scr: e.scr, inspect: e.inspect, note: e.slidNote, screen: e.screenState(), said: e.saidNow, k: e.k, cols: e.grid.cols, stage: e.probe() } : null });
        }
    }
}
