# The Mantel overhaul: rooms, Build anything, quick settings, notifications, the menu, bar and dock (approved Dec 12, 2026)

The owner, Dec 12, 2026, 6:35 am: "Rooms and Build Anything, Notification and dashboard, Quick settings, App menus, bar
and dock stuff, all need to be overhauled and need to work a lot better and be better, big focus on ROOMS and the Build
Anything, because currently the blocks system sucks for the desktop and apps". On the 15 boards, 6:55 am: "looks good,
but needs the see-through option like real liquid glass and animations as well, other than that approved". Sources:
hearth-workspace `hearth/mockups/2026-12-12-mantel-overhaul` (overhaul.html, make.py, the audit in its README).
Decisions that came with the boards: rooms replace labwc's desktops 1-4 (the bar shows only your room); the six block
systems become ONE block format, gallery, grid, keys and undo/redo, per room; a one-time move of the old files into it
that keeps them (.bak, never deleted) and loses no widget; walk-in rules act only when turned on (ask first, or walk in
and tell me with Undo). Built on Liquid Glass (GlassPane.qml, Firebox's see-through, the shared springs).

Mockups: mantel-overhaul/desk-01-rooms.jpg, mantel-overhaul/desk-02-desk.jpg, mantel-overhaul/desk-03-edit.jpg, mantel-overhaul/desk-04-resize.jpg, mantel-overhaul/desk-05-roomset.jpg, mantel-overhaul/desk-06-quick.jpg, mantel-overhaul/desk-07-notify.jpg, mantel-overhaul/desk-08-menu.jpg, mantel-overhaul/desk-09-bardock.jpg, mantel-overhaul/desk-10-inapp.jpg, mantel-overhaul/hand-1-rooms.jpg, mantel-overhaul/hand-2-desk.jpg, mantel-overhaul/hand-3-edit.jpg, mantel-overhaul/hand-4-quick.jpg, mantel-overhaul/hand-5-notify.jpg
Release: later

## Every board: Liquid Glass (the owner's condition)
- [x] Every surface of every board is see-through Liquid Glass (GlassPane.qml): the apps behind it show through when Firebox runs, the wallpaper otherwise (after the glass/layout split: whenever Glass is on, on any layout, every overhaul surface through Frame/GlassMorph; the look's own panel with Glass off; pictures run 28 in both layouts and with Glass off) — hosts/linux/desktop/shell/Theme.qml: "readonly property string frame: glassOn ? \"frost\" : lookFrame === \"frost\" ? \"plain\" : lookFrame"
- [x] Liquid Glass animations: the room chip and menus morph out of what opened them; controls press like gel; blocks and chips merge like liquid; springs from the shared motion (GlassMorph for quick settings, notifications, the menu sheet and the room peek; GlassGrow for right-click menus and Where are you?; a new stack swells and settles; GelPress on controls) — hosts/linux/desktop/shell/GlassGrow.qml: "readonly property real k: Theme.still ? 1 : from + (1 - from) * Theme.springAt(p)"
- [x] Reduce motion: every one of these animations becomes a plain fade; nothing moves at rest (red flag 19) — hosts/linux/desktop/shell/GlassGrow.qml: "Behavior on p { enabled: !Theme.still; NumberAnimation { duration: Theme.spring } }"

## The one block system (under every board)
- [x] One block format for the desktop, bar and dock, lock screen, Game Mode, Today, quick settings and apps, per room, per page (the lock screen, Game Mode and the apps read blocks.json once their file moved; their own writers write both: hearth-core gm_blocks_file.rs, hearth-layout app.rs sync_blocks, hearth-lockscreen to_blocks) — hosts/linux/desktop/shell/blocks.js: "function screenOf(raw, parsed, room, surf)"
- [x] The one-time move of widgets.json, screen.json, bar.json's blocks, lock-screen.json, the apps' layouts and Game Mode's blocks into it: the old files kept (a .bak copy, never deleted), no widget lost, a file that can't be read is left alone and never written over — hosts/linux/desktop/shell/hearth_blocks_move.py: "def keep_copy(path):"
- [x] One catalog: every block with its own sizes (Small 2x2, Medium 3x2, Wide 4x2, Large 4x3, Tall 2x3 …) and the smallest it can be read at — hosts/linux/desktop/shell/blocks.js: "var CATALOG = ["
- [x] One grid that fits each screen (snug or roomy) at 100, 125, 150 and 200 %, never cut off — hosts/linux/desktop/shell/blocks.js: "function fitLayout(blocks, cols, rows)"
- [x] One set of keys (controller, keyboard), one undo/redo kept until Done — hosts/linux/desktop/shell/blocks.js: "function keyAction(k, holding, mods)"

## desk-01: Where are you?
- [x] Opens from Super+Tab, the room in the bar and the controller's View button — hosts/linux/desktop/shell/ActivitySwitcher.qml: "Opens from the room in the"
- [x] Title "Where are you?" and "Each room is its own desktop: its blocks, its apps, its sound and picture, who can reach you" — hosts/linux/desktop/shell/ActivitySwitcher.qml: "Each room is its own desktop: its blocks, its apps, its sound and picture, who can reach you"
- [x] A search pill: "Find a room, or a window in any room", with Tab — hosts/linux/desktop/shell/ActivitySwitcher.qml: "Find a room, or a window in any room"
- [x] One card per room showing the room live: its own blocks and its windows, its bar strip in the room's colour — hosts/linux/desktop/shell/RoomMini.qml: "the room's own blocks as glass where they"
- [x] Each card: the room's colour dot, icon and name; what's open in it (or "Nothing open"); its walk-in rule with "asks first" or "walks out after" — hosts/linux/desktop/shell/ActivitySwitcher.qml: "A.ruleLine(card.modelData)"
- [x] The room you're in larger, outlined in its colour, with "You are here" — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"You are here\""
- [x] A room whose rule is true now says so on its card ("TV is on now") — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"TV is on now\""
- [x] Drag a window onto a room to move it there ("Drag a window onto a room to move it there: Music → Couch") — hosts/linux/desktop/shell/ActivitySwitcher.qml: "keys: [\"hearth-window\"]"
- [x] A "New room" card: "Start from: Work · Study · Stream · Kids · Away · a copy of Desk", "or empty, with the blocks you pick" — hosts/linux/desktop/shell/activities.js: "var STARTS = ["
- [x] The question when a rule matches (only when that rule is on): "The TV just turned on", what walking in does, Walk in, Not now, "Always ask ▾" — hosts/linux/desktop/shell/RoomAsk.qml: "Walk in and tell me (Undo in the bar)"
- [x] Hints: Super Tab next room · Super 1-5 go to a room (1-5 only while "Where are you?" is open: the owner, Dec 12, 8:18; Super+1-9 stay the taskbar's apps) · A walk in · Y change this room · X move the window here · B back — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"move the window here\""
- [x] Rooms replace the 1 2 3 4 desktops: the bar shows one thing, the room; a room can have more than one page of blocks (swipe or Super+PgDn) — hosts/linux/desktop/labwc/rc.xml: "call blocks nextPage"
- [x] Every walk-in can be undone from the bar — hosts/linux/desktop/shell/ActivityChip.qml: "\"↶ Undo\""

## desk-02: a room's own desktop
- [x] The room's own blocks in glass on a calm grid, under every window — hosts/linux/desktop/shell/BlockWindow.qml: "WlrLayershell.layer: WlrLayer.Bottom"
- [x] Clock and weather block: the time big, the date, °F and the sky now, "Clear tonight", the next five hours — hosts/linux/desktop/shell/BlockFace.qml: "// ---- Clock and weather (desk-02)"
- [x] Up next block: the next event (title, time, "in 1 h 54 min"), the one after it, Calendar, a page dot rail — hosts/linux/desktop/shell/BlockFace.qml: "\"UP NEXT\""
- [x] Now playing block: cover, title, where from, back / pause / next — hosts/linux/desktop/shell/BlockFace.qml: "// ---- Now playing: cover, title, where from"
- [x] Downloads block: the newest files with their icons, "4 new" — hosts/linux/desktop/shell/BlockFace.qml: "\" new\""
- [x] Your PCs block: each PC with its live state (This PC, On · 4 ms, Asleep, On · away), "checked just now" — hosts/linux/desktop/shell/BlockFace.qml: "\"checked just now\""
- [x] This PC block: CPU, graphics, memory bars with Task Manager's numbers — hosts/linux/desktop/shell/BlockFace.qml: "\"Task Manager's numbers\""
- [x] Fix list block: a list you tick off, ticked ones struck through — hosts/linux/desktop/shell/BlockFace.qml: "font.strikeout: !!fixRow.modelData.done"
- [x] The room chip's peek: "Rooms", each room with its live picture, what it would do ("TV is on · would open Games, Music"), Here on yours — hosts/linux/desktop/shell/RoomPeek.qml: "would open \""
- [x] The peek's buttons: + New room, Change Desk…, Edit this desktop; "Super+Tab for all of them" — hosts/linux/desktop/shell/RoomPeek.qml: "\"Super+Tab for all of them\""
- [x] A page dot pill above the bar when the room has more than one page — hosts/linux/desktop/shell/Blocks.qml: "namespace: \"hearth-block-pages\""
- [x] The bar: the Hearth orb, the room chip (icon, name, ▾) in the room's colour, the apps with dots, the tray with a count on the bell, the clock and date, Game Mode — hosts/linux/desktop/shell/Islands.qml: "readonly property bool white: Theme.liquid"

## desk-03: Build anything, edit mode
- [x] Opens with a long press on the desktop, Super+Shift+E (the owner, Dec 12, 8:18: Super+E stays Hearth Files) or holding the controller's ☰ — hosts/linux/desktop/shell/Pad.qml: "case \"menuhold\": if (launcher.shown || quick.shown)"
- [x] The desktop steps back (smaller, rounded) and every block lifts with a − to take it away and a size grip — hosts/linux/desktop/shell/BlockEditor.qml: "// how far the desktop steps back"
- [x] What you're editing: Desktop, Bar & dock, Lock screen, Game Mode, An app ▾ (one editor for all of them) — hosts/linux/desktop/shell/BlockEditor.qml: "t: ed.narrow ? \"Lock\" : \"Lock screen\""
- [x] Room: Desk ▾ (which room's desktop), Page 1 of 2 · + — hosts/linux/desktop/shell/BlockEditor.qml: "\"Page \" + (ed.page + 1) + \" of \" + ed.pages + \" · +\""
- [x] Undo, Redo, Grid: snug ▾, Done — hosts/linux/desktop/shell/BlockEditor.qml: "\"▦ Grid: \" + ed.density + \" ▾\""
- [x] The picked block's label above it: "Jump back in · Wide 8x2 · right-click: options" — hosts/linux/desktop/shell/BlockEditor.qml: "\" · right-click: options\""
- [x] A block being dragged in shows where it lands (dashed) and "Others make room: nothing lands on top of another block" — hosts/linux/desktop/shell/BlockEditor.qml: "<b>Others make room</b>: nothing lands on top of another block"
- [x] An empty space says "+ empty: drop a block or press here" — hosts/linux/desktop/shell/BlockEditor.qml: "\"+ empty: drop a block or press here\""
- [x] The Blocks gallery: "drag one in, or press it", a search "Find a block: weather, a folder, a PC…" — hosts/linux/desktop/shell/BlockEditor.qml: "\"Find a block: weather, a folder, a PC…\""
- [x] Its kinds: Suggested, Info, Media, Games, Apps, Hearth, People, Your AI — hosts/linux/desktop/shell/blocks.js: "{ id: \"ai\", name: \"Your AI\" }"
- [x] Pick a size: the block drawn live in each of its sizes (Small 2x2, Medium 3x2, Tall 2x3), the picked one ringed — hosts/linux/desktop/shell/BlockEditor.qml: "\" · PICK A SIZE\""
- [x] More for you: Calendar, Your PCs, Smart stack, A folder, Now playing, Photo frame, Timer, Continue (each with its line) — hosts/linux/desktop/shell/blocks.js: "var SUGGESTED = ["
- [x] "Describe a block that isn't here": your AI makes it, boxed in — hosts/linux/desktop/shell/BlockEditor.qml: "\"✨ Describe a block that isn't here\""
- [x] Made by people ›, From your apps › (Made by people is dimmed with "Blocks made by other people are coming later" until the owner decides where they come from) — hosts/linux/desktop/shell/BlockEditor.qml: "Blocks made by other people are coming later"
- [x] The controller hints: A pick up / put down · D-pad move a square · LB RB smaller / bigger · X its options · Y blocks · View undo · B done — hosts/linux/desktop/shell/BlockEditor.qml: "\"pick up / put down\""
- [x] Jump back in block: games, files and pictures you had last, with when — hosts/linux/desktop/shell/BlockFace.qml: "\"games, files, pictures\""

## desk-04: size it, move it, stack them, with a controller
- [x] Grips on every corner and side, 40 px for a finger — hosts/linux/desktop/shell/BlockEditor.qml: "// grips on every side and corner, 40 px for a finger"
- [x] The size snaps to the block's own sizes and the content redraws as you drag (38° → the next hours → five days) — hosts/linux/desktop/shell/blocks.js: "function snapSize(kind, w, h, anyAlt, g)"
- [x] Too small to read: it says so and won't go smaller — hosts/linux/desktop/shell/BlockEditor.qml: "\"That's the smallest it can be read at\""
- [x] Its sizes as chips (Small 2x2, Medium 3x2, Wide 4x2, Large 4x3), "Any size: drag an edge" (Alt was needed until Dec 22; now every edge gives any size) (pictures run 27: smallest first under the block, never off the screen) — hosts/linux/desktop/shell/BlockEditor.qml: "model: B.sizesInOrder(bv.blk.kind)"
- [x] Move it: dots show only while you drag; a line lines it up with its neighbour; it snaps — hosts/linux/desktop/shell/BlockEditor.qml: "// the line it lines up with (pink)"
- [x] Others make room ("Calendar slid over ▶"); nothing overlaps unless a block is set to Float — hosts/linux/desktop/shell/BlockEditor.qml: "\" slid over\""
- [x] Stack them: drop one block on another: Make a stack — hosts/linux/desktop/shell/BlockEditor.qml: "\"Made a stack: they take turns\""
- [x] A smart stack takes turns by itself (weather in the morning, the next event near it, music while it plays); swipe or scroll it; Stop taking turns in its options — hosts/linux/desktop/shell/blocks.js: "function turn(items, ctx, cfg)"
- [x] With a controller: A pick it up, put it down; D-pad one square (dashed: where it'll go); LB/RB smaller / bigger; X its options (shows, look, stack, float, remove); Y the blocks sheet; View undo, hold: redo; B done, twice: put back — hosts/linux/desktop/shell/BlockEditor.qml: "function pad(b, down)"
- [x] Keyboard: arrows move, Shift+arrows size, Enter, Delete, Ctrl+Z. Touch: hold, drag, pinch to size — hosts/linux/desktop/shell/BlockEditor.qml: "PinchHandler {"

## desk-05: Settings › Hearth › Rooms › a room
- [x] The rooms listed with their colour dot and icon (here on yours), + New room, "Turn rooms off: one desktop for everything, as before" — hosts/linux/desktop/shell/SetRooms.qml: "title: \"Turn rooms off\""
- [x] The room's icon, name and line; its seven colours, the picked one ringed — hosts/linux/desktop/shell/SetRooms.qml: "model: A.ROOM_COLORS"
- [x] Its own desktop: its live picture, Edit this desktop, Start from Desk's, Ready-made ›, "5 blocks · 1 page" — hosts/linux/desktop/shell/SetRooms.qml: "text: \"Start from Desk's\""
- [x] Bar and dock: its apps as chips with +, Its own apps / Same as Desk, "Bigger icons on the TV: on" — hosts/linux/desktop/shell/SetRooms.qml: "\"Bigger icons on the TV: \""
- [x] Who can reach you: Family only, "everything else waits ›", people and apps as chips (Mom, Dad, Discord: only mentions, Hearth Helper), + Person or app, "Hearth's own warnings always come through", "When you leave Couch: '6 waited for you' in the notification center" — hosts/linux/desktop/shell/activities.js: "function lets(through, appName, summary, body, me)"
- [x] Picture and sound: the screen (connected now, read live), its resolution, text size and picture mode; Sound to it; "volume as you left it"; Night light here with its time — hosts/linux/desktop/shell/SetRooms.qml: "chip: page.scr ? \"connected now\" : \"not connected\""
- [x] Walks you in when: a controller wakes up (which), the TV turns on (TV is on, live), you start a game in Game Mode (walks out when you're done), after a time on days, on a Wi-Fi network (no GPS); each a switch — hosts/linux/desktop/shell/SetRooms.qml: "title: \"Walks you in when\""
- [x] + Add a rule; When one matches: Ask first ▾ / Walk in and tell me (with Undo in the bar); walks you back out to the room you came from when the rule stops (since Dec 18 in one ordered list for every room, rooms-fully-custom board 3) — hosts/linux/desktop/shell/RoomRules.qml: "text: \"Walk back to where I was\""
- [x] Walk in now, Copy this room, Show in Quick settings, Remove Couch… — hosts/linux/desktop/shell/SetRooms.qml: "\"Show in Quick settings\""
- [x] Its own look (the owner, Dec 12, 7:04: "each room can have its own settings, as in looks, bar, wallpaper, etc."): Look (any look, Glass too), Mode (dark, light, sunset), Accent, Wallpaper (still or moving), Bar (layout and edge), Dock (on or off, hiding, its apps), App menu style, Right-click menu style, Glass (blur and clarity), Font and text size (a room's own text size for the apps you open in it: activities.js setRoomText, hearth_ui::ui::room_text_size), Sounds, All of Personalization › — hosts/linux/desktop/shell/activities.js: "{ id: \"text\", name: \"Text size\", keys: [\"textScale\"] }"
- [x] Each look setting with a live preview and "Every room / Just this room", Every room by default so nothing changes until you pick (red flag 9) — hosts/linux/desktop/shell/SetRooms.qml: "options: [{ value: \"all\", label: \"Every room\" }, { value: \"own\", label: \"Just this room\" }]"
- [x] Walking in changes the look with a ripple of Liquid Glass (Reduce motion: a fade; light on the processor) — hosts/linux/desktop/shell/RoomRipple.qml: "a ring of Liquid Glass spreads from the room chip"
- [x] Rooms › a room › Look lists these with live previews in both Settings apps — hosts/linux/desktop/shell/SetRooms.qml: "LookSwatch { Layout.leftMargin: 12; group: lookRow.modelData.id; v: lookRow.vals }"
- [x] The same page in the Rust Settings app (red flag 24) — hosts/hearth-ui/apps/settings/src/cats/couch.rs: "lk = lk.push(row![swatch(&p, g, &vals), srow(&p, G::Palette, gname, look_words(&a.sh, &r, g)"

## desk-06: quick settings
- [x] The room first: Desk ▾ walks into another room from here; the battery with time left; edit, settings, lock, power as round buttons — hosts/linux/desktop/shell/QuickAccess.qml: "case \"roomchip\": menu = menu === \"rooms\" ? \"\" : \"rooms\"; break;"
- [x] Controls in sizes: a wide pill with its state and › to its list (Wi-Fi Home 5G, Bluetooth Controller, buds), round ones with a name and state (Hearth Link 3 PCs on, Quiet Desk: everyone, Night light from 9 PM, Game Mode one press, Stick mouse on, Keyboard on-screen, Capture Super+Shift+S, Dark Auto), a big square (what's playing) — hosts/linux/desktop/shell/quick.js: "var SHAPES = { round: [1, 1], pill: [2, 1], slider: [4, 1], big: [4, 2] };"
- [x] Sliders with their device: volume with Speakers ▾, brightness — hosts/linux/desktop/shell/QuickAccess.qml: "Pipewire.preferredDefaultAudioSink = it.node"
- [x] Performance ▾ (Balanced) and All settings — hosts/linux/desktop/shell/QuickAccess.qml: "TextBtn { navId: \"perf\"; visible: root.profile !== \"\""
- [x] States read live (Wi-Fi, PCs on, Bluetooth), never remembered; one that can't work is dimmed and says why — hosts/linux/desktop/shell/QuickAccess.qml: "if (s.why) { SettingsNav.toast(s.why); return; }"
- [x] Editing: − on each control, a size grip, undo, Done — hosts/linux/desktop/shell/QuickAccess.qml: "component EditMarks: Item {"
- [x] Add a control: Find a control; Connect (Wi-Fi, Bluetooth, Hearth Link, Hotspot, VPN, Flight mode), Sound and picture (Volume, Microphone, Brightness, Night light, Screens, Dark), Hearth (Rooms, Game Mode, Remote Play, Helper, Edit desktop, Performance), From your apps (Music: play list, Home server, Printer camera, Timer) — hosts/linux/desktop/shell/quick.js: "{ id: \"apps\", name: \"From your apps\" }"
- [x] This room only / Every room, Put back Hearth's set — hosts/linux/desktop/shell/QuickAccess.qml: "function putBackHearth()"

## desk-07: notification center and Today
- [x] The clock opens one glass sheet: Notifications and Today side by side — hosts/linux/desktop/shell/shell.qml: "NotifySheet { id: calendar }"
- [x] Quiet ▾ and Clear all — hosts/linux/desktop/shell/NotifySheet.qml: "Pill { t: \"Clear all\""
- [x] "While you were in Couch, 6 waited" with what (Discord 4 · Mail 2 · nothing urgent) and Show them — hosts/linux/desktop/shell/NotifySheet.qml: "\"While you were in \" + root.waitedRoom"
- [x] Grouped by app, newest first (NOW), with "1 more"/"3 more" and their own buttons (Update, Tonight; Reply, Mark read; Pause, Cancel; Undo) — hosts/linux/desktop/shell/NotifySheet.qml: "function groupsOf(list)"
- [x] Earlier today: the rest folded by app (Capture · 3, Printer · 1, Mail · 2), Notification settings › — hosts/linux/desktop/shell/NotifySheet.qml: "Label2 { visible: root.earlierGroups.length > 0; text: \"EARLIER TODAY\" }"
- [x] Today with the date and ✎ Edit: the month calendar with today ringed and dots on days with events, the next event under it — hosts/linux/desktop/shell/NotifySheet.qml: "readonly property var eventDays:"
- [x] Today's blocks: weather, a timer (Pause, +1 min), now playing, Your PCs — hosts/linux/desktop/shell/blocks.js: "today: [[\"calendar\", 0, 0, 2, 4]"
- [x] "The dashboard is blocks too: Edit adds, sizes and stacks them like the desktop" — hosts/linux/desktop/shell/NotifySheet.qml: "SettingsNav.blocks.startEdit(\"\", \"\", \"*\", \"today\")"
- [x] Controller: A open · X its buttons · LB/RB tabs · B close — hosts/linux/desktop/shell/NotifySheet.qml: "[\"X\", \"its buttons\", \"#3b82f6\"]"

## desk-08: the app menu
- [x] One sheet: the search first, "Search apps, games, files, settings and the web", Y on the controller — hosts/linux/desktop/shell/MenuSheet.qml: "Search apps, games, files, settings and the web"
- [x] Pinned in [room chip]: this room's own pinned apps, Edit — hosts/linux/desktop/shell/MenuSheet.qml: "Activities.menuPins().map(id => menu.apps.find(a => a.id === id))"
- [x] Jump back in: what you had last with when — hosts/linux/desktop/shell/MenuSheet.qml: "text: \"Jump back in\""
- [x] All apps A-Z grouped by letter, A-Z ▾, and a letter rail to jump — hosts/linux/desktop/shell/MenuSheet.qml: "function jumpTo(l)"
- [x] Right-click or X: the app's name and where it's from; Open, New window, the app's own actions ("Pictures: 14 new", app's own) — hosts/linux/desktop/shell/shell.qml: "hint: \"app's own\""
- [x] Pinned in Desk ✓, Pin in every room, In the dock, Add it as a block (which block), Show it in another room ›, App settings, Uninstall… — hosts/linux/desktop/shell/shell.qml: "label: \"Add it as a block\", icon: \"plus\", hint: blk.name"
- [x] A room with nothing pinned: "Couch has nothing pinned yet", its most used apps, Pin those three, Copy Desk's (never an empty page) — hosts/linux/desktop/shell/MenuSheet.qml: "\" has nothing pinned yet\""
- [x] The person (picture, name, PC name), Lock, Sleep, Power ▾ — hosts/linux/desktop/shell/MenuSheet.qml: "label: \"Power ▾\""
- [x] All five menu styles (Hearth, Centered, Tiles, Start, Classic) get these parts — hosts/linux/desktop/shell/MenuRoomPins.qml: "with Edit, for every app menu style (the Mantel overhaul, desk-08"

## desk-09: the bar and the dock
- [x] One place: "Bar and dock — drag items into the bar below, or out of it", Undo, Done — hosts/linux/desktop/shell/BarDockEdit.qml: "drag items into the bar below, or out of it"
- [x] Four layouts drawn as pictures: One bar, Bar on top dock below, Dock only, Down the side — hosts/linux/desktop/shell/BarDockEdit.qml: "onClicked: root.setMany(lc.modelData.set)"
- [x] Things for the bar: Hearth, Room, Search, Your apps, Windows, Tray, Wi-Fi, Sound, Battery, Notifications, Clock, Weather, Playing, CPU GPU, Game Mode, Show desktop, Space, Your own…; ones already in it dimmed — hosts/linux/desktop/shell/BarDockEdit.qml: "opacity: there ? 0.45 : 1"
- [x] The real bar in edit state: a − on each item, an item dragged in shows where it drops ("Drop it between the apps and the tray") — hosts/linux/desktop/shell/BarDockEdit.qml: "Drop it between the apps and the tray"
- [x] Screens: Every screen / Main only; the TV: Its own bar ▾ — hosts/linux/desktop/shell/BarDockEdit.qml: "{ v: \"big\", t: \"Bigger, for the couch\" }"
- [x] Apps in this room: Desk's own / Same in every room; Open windows from: This room ▾ — hosts/linux/desktop/shell/Activities.qml: "function barShows(t) { return !!cur && cur.windows === \"every\" || shows(t); }"
- [x] Size and feel: Icon size, Grow under the pointer — hosts/linux/desktop/shell/Dock.qml: "scale: Settings.dockGrow && !Theme.still && grows ? 1.22 : 1"
- [x] Hide it: Never, When a window touches it, Always; games and full screen always hide it, a push to the edge brings it back — hosts/linux/desktop/shell/Dock.qml: "readonly property bool dodging: Theme.dockDodge"
- [x] The Hearth button and Game Mode can't be removed — hosts/linux/desktop/shell/Islands.qml: "!(T.barItem(slot.modelData) || {}).keep"

## desk-10: blocks inside apps
- [x] Hearth Files' Home made of blocks: Quick access, the drive (free of total, what uses it), Recent, Downloads, Pictures: 14 new — hosts/linux/desktop/shell/FilesHome.qml: "readonly property real faceK: Math.max(0.72, Math.min(1.0, cw / 112))"
- [x] Editing Home in the app: "Editing Home", − on each block, Undo, Done, "+ add a block here (Y on the controller)" — hosts/linux/desktop/shell/FilesHome.qml: "+ add a block here (Y on the controller)"
- [x] Blocks for Files' Home: Files' own, From other apps, Your AI; Quick access, Recent, A drive, A folder, New pictures, Tagged, Network places, Bin — hosts/linux/desktop/shell/FilesHome.qml: "Blocks for Files' Home"
- [x] "The same sizes, grips, stacks, undo and controller keys as the desktop. Apps put back their own Home with one press" — hosts/linux/desktop/shell/FilesHome.qml: "The same sizes, grips, stacks, undo and controller keys as the desktop. Apps put back their own Home with one press."
- [x] Where Files' blocks can go: Desktop, Today, Game Mode, Other apps; Lock screen: counts only — hosts/linux/desktop/shell/FilesHome.qml: "Lock screen: counts only"
- [x] Drag a folder, a playlist, a PC or a game out of an app onto the desktop: it becomes a live block; apps list theirs under From your apps — hosts/linux/desktop/shell/Blocks.qml: "function addHere(kind, cfg) { return BlockStore.addBlock(Activities.blocksRoom, \"desktop\", kind, cfg); }"

## hand-1: rooms on the handheld
- [x] "Where are you?" as a row of live room cards; LB/RB through the rooms, A walk in, Y change, X move window here, B back — hosts/linux/desktop/shell/ActivitySwitcher.qml: "[\"LB RB\", \"#ffffff\", \"rooms\"]"
- [x] The room you're in big with You are here; the TV rule's state ("TV off: stays on this screen") — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"TV off: stays on this screen\""
- [x] "On this handheld Couch keeps the picture here until a TV is plugged in, then asks to move it" — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"<b>On this handheld</b> \""

## hand-2: a room's desktop on the handheld
- [x] The room's own blocks, bigger and fewer: Continue (your games' pictures), clock and weather, weather, Friends, Now playing with its progress, Remote Play — hosts/linux/desktop/shell/blocks.js: "couch: [[\"continue\", 0, 0, 5, 4]"
- [x] The bar as a slim glass strip with big targets: orb, room chip, apps, tray, clock, Game Mode — hosts/linux/desktop/shell/Islands.qml: "readonly property bool white: Theme.liquid"
- [x] Hints: A open · Y search · View rooms · ☰ quick settings — hosts/linux/desktop/shell/Blocks.qml: "[[\"A\", \"open\", \"#3fae5a\"], [\"Y\", \"search\", \"#d9a521\"]"

## hand-3: editing with the controller
- [x] The same editor: Desktop, Bar, Lock, Game Mode, the room ▾, ↶ View, Done · B — hosts/linux/desktop/shell/BlockEditor.qml: "text: ed.scr ? \"Keep this\" : ed.narrow ? \"Done · B\" : \"Done\""
- [x] The picked block's label "Continue · 3x2 · LB/RB size", − on each block, a size grip — hosts/linux/desktop/shell/BlockEditor.qml: "\" · LB/RB size\""
- [x] Y slides up the blocks sheet (Suggested, Games, Media, Info, Your AI; LB/RB kinds · stick scroll · A add) and the focus moves into it — hosts/linux/desktop/shell/BlockEditor.qml: "property real sheetK: galleryFocus ? 1 : 0"
- [x] Its blocks: Now playing (2 sizes), Friends, Remote Play, Smart stack, Battery and controllers, Timer — hosts/linux/desktop/shell/blocks.js: "var HAND_SUGGESTED = [\"media\", \"friends\", \"remote\", \"stack\", \"battery\", \"timer\"];"
- [x] Hints: A add / put down · move · LB RB size · X options · Y blocks · B done — hosts/linux/desktop/shell/BlockEditor.qml: "[\"A\", \"#3fbf6a\", \"add / put down\"]"

## hand-4: quick settings on the handheld
- [x] ☰ (or the … button) opens a tall sheet: the room at the top, battery and time left, ✎ Edit — hosts/linux/desktop/shell/QuickAccess.qml: "readonly property bool compact: Theme.handheld"
- [x] Big round controls: Wi-Fi, Bluetooth, Hearth Link, Quiet, Night, Stick mouse, Keyboard, Capture with their states — hosts/linux/desktop/shell/quick.js: "var DEFAULT_HAND = ["
- [x] Volume (with its device) and brightness sliders — hosts/linux/desktop/shell/QuickAccess.qml: "root.sinkName(Pipewire.defaultAudioSink).toLowerCase()"
- [x] Power (TDP, 15 W ◀ ▶) and Fan (Auto), only where the device has them — hosts/linux/desktop/shell/QuickAccess.qml: "!Q.info(it.id).device || has(it.id)"
- [x] Now playing, Game Mode, settings and power — hosts/linux/desktop/shell/QuickAccess.qml: "id: handFoot"
- [x] Hints: move · A switch · ◀▶ change · X its list · B close — hosts/linux/desktop/shell/QuickAccess.qml: "[\"X\", \"its list\", \"#3b82f6\"]"

## hand-5: notifications and Today on the handheld
- [x] One full sheet with tabs Notifications · 4 and Today (LB/RB), Family only — hosts/linux/desktop/shell/NotifySheet.qml: "TabPill { t: \"Today\""
- [x] Notifications as cards with their buttons, the picked one ringed — hosts/linux/desktop/shell/NotifySheet.qml: "readonly property bool picked: root.at === idx"
- [x] "While you were in Desk, 2 waited", Show them; Earlier today; Notification settings › — hosts/linux/desktop/shell/NotifySheet.qml: "component WaitedBanner: Rectangle {"
- [x] Today in a strip: the next event, the weather, what's playing, PCs on — hosts/linux/desktop/shell/NotifySheet.qml: "Label2 { anchors.verticalCenter: parent.verticalCenter; text: \"TODAY · RB\" }"
- [x] Hints: A open · X buttons · Y reply · LB RB tabs · B close — hosts/linux/desktop/shell/NotifySheet.qml: "[\"Y\", \"reply\", \"#d9a521\"]"
