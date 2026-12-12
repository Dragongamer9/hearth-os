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
- [ ] Every surface of every board is see-through Liquid Glass (GlassPane.qml): the apps behind it show through when Firebox runs, the wallpaper otherwise
- [ ] Liquid Glass animations: the room chip and menus morph out of what opened them; controls press like gel; blocks and chips merge like liquid; springs from the shared motion
- [ ] Reduce motion: every one of these animations becomes a plain fade; nothing moves at rest (red flag 19)

## The one block system (under every board)
- [ ] One block format for the desktop, bar and dock, lock screen, Game Mode, Today, quick settings and apps, per room, per page
- [ ] The one-time move of widgets.json, screen.json, bar.json's blocks, lock-screen.json, the apps' layouts and Game Mode's blocks into it: the old files kept (a .bak copy, never deleted), no widget lost, a file that can't be read is left alone and never written over
- [ ] One catalog: every block with its own sizes (Small 2x2, Medium 3x2, Wide 4x2, Large 4x3, Tall 2x3 …) and the smallest it can be read at
- [ ] One grid that fits each screen (snug or roomy) at 100, 125, 150 and 200 %, never cut off
- [ ] One set of keys (controller, keyboard), one undo/redo kept until Done

## desk-01: Where are you?
- [ ] Opens from Super+Tab, the room in the bar and the controller's View button
- [ ] Title "Where are you?" and "Each room is its own desktop: its blocks, its apps, its sound and picture, who can reach you"
- [ ] A search pill: "Find a room, or a window in any room", with Tab
- [ ] One card per room showing the room live: its own blocks and its windows, its bar strip in the room's colour
- [ ] Each card: the room's colour dot, icon and name; what's open in it (or "Nothing open"); its walk-in rule with "asks first" or "walks out after"
- [ ] The room you're in larger, outlined in its colour, with "You are here"
- [ ] A room whose rule is true now says so on its card ("TV is on now")
- [ ] Drag a window onto a room to move it there ("Drag a window onto a room to move it there: Music → Couch")
- [ ] A "New room" card: "Start from: Work · Study · Stream · Kids · Away · a copy of Desk", "or empty, with the blocks you pick"
- [ ] The question when a rule matches (only when that rule is on): "The TV just turned on", what walking in does, Walk in, Not now, "Always ask ▾"
- [ ] Hints: Super Tab next room · Super 1-5 go to a room · A walk in · Y change this room · X move the window here · B back
- [ ] Rooms replace the 1 2 3 4 desktops: the bar shows one thing, the room; a room can have more than one page of blocks (swipe or Super+PgDn)
- [ ] Every walk-in can be undone from the bar

## desk-02: a room's own desktop
- [ ] The room's own blocks in glass on a calm grid, under every window
- [ ] Clock and weather block: the time big, the date, °F and the sky now, "Clear tonight", the next five hours
- [ ] Up next block: the next event (title, time, "in 1 h 54 min"), the one after it, Calendar, a page dot rail
- [ ] Now playing block: cover, title, where from, back / pause / next
- [ ] Downloads block: the newest files with their icons, "4 new"
- [ ] Your PCs block: each PC with its live state (This PC, On · 4 ms, Asleep, On · away), "checked just now"
- [ ] This PC block: CPU, graphics, memory bars with Task Manager's numbers
- [ ] Fix list block: a list you tick off, ticked ones struck through
- [ ] The room chip's peek: "Rooms", each room with its live picture, what it would do ("TV is on · would open Games, Music"), Here on yours
- [ ] The peek's buttons: + New room, Change Desk…, Edit this desktop; "Super+Tab for all of them"
- [ ] A page dot pill above the bar when the room has more than one page
- [ ] The bar: the Hearth orb, the room chip (icon, name, ▾) in the room's colour, the apps with dots, the tray with a count on the bell, the clock and date, Game Mode

## desk-03: Build anything, edit mode
- [ ] Opens with a long press on the desktop, Super+E or holding the controller's ☰
- [ ] The desktop steps back (smaller, rounded) and every block lifts with a − to take it away and a size grip
- [ ] What you're editing: Desktop, Bar & dock, Lock screen, Game Mode, An app ▾ (one editor for all of them)
- [ ] Room: Desk ▾ (which room's desktop), Page 1 of 2 · +
- [ ] Undo, Redo, Grid: snug ▾, Done
- [ ] The picked block's label above it: "Jump back in · Wide 8x2 · ⓧ Options"
- [ ] A block being dragged in shows where it lands (dashed) and "Others make room: nothing lands on top of another block"
- [ ] An empty space says "+ empty: drop a block or press here"
- [ ] The Blocks gallery: "drag one in, or press it", a search "Find a block: weather, a folder, a PC…"
- [ ] Its kinds: Suggested, Info, Media, Games, Apps, Hearth, People, Your AI
- [ ] Pick a size: the block drawn live in each of its sizes (Small 2x2, Medium 3x2, Tall 2x3), the picked one ringed
- [ ] More for you: Calendar, Your PCs, Smart stack, A folder, Now playing, Photo frame, Timer, Continue (each with its line)
- [ ] "Describe a block that isn't here": your AI makes it, boxed in
- [ ] Made by people ›, From your apps ›
- [ ] The controller hints: A pick up / put down · D-pad move a square · LB RB smaller / bigger · X its options · Y blocks · View undo · B done
- [ ] Jump back in block: games, files and pictures you had last, with when

## desk-04: size it, move it, stack them, with a controller
- [ ] Grips on every corner and side, 40 px for a finger
- [ ] The size snaps to the block's own sizes and the content redraws as you drag (38° → the next hours → five days)
- [ ] Too small to read: it says so and won't go smaller
- [ ] Its sizes as chips (Small 2x2, Medium 3x2, Wide 4x2, Large 4x3), "Any size: hold Alt"
- [ ] Move it: dots show only while you drag; a line lines it up with its neighbour; it snaps
- [ ] Others make room ("Calendar slid over ▶"); nothing overlaps unless a block is set to Float
- [ ] Stack them: drop one block on another: Make a stack
- [ ] A smart stack takes turns by itself (weather in the morning, the next event near it, music while it plays); swipe or scroll it; Stop taking turns in its options
- [ ] With a controller: A pick it up, put it down; D-pad one square (dashed: where it'll go); LB/RB smaller / bigger; X its options (shows, look, stack, float, remove); Y the blocks sheet; View undo, hold: redo; B done, twice: put back
- [ ] Keyboard: arrows move, Shift+arrows size, Enter, Delete, Ctrl+Z. Touch: hold, drag, pinch to size

## desk-05: Settings › Hearth › Rooms › a room
- [ ] The rooms listed with their colour dot and icon (here on yours), + New room, "Turn rooms off: one desktop for everything, as before"
- [ ] The room's icon, name and line; its seven colours, the picked one ringed
- [ ] Its own desktop: its live picture, Edit this desktop, Start from Desk's, Ready-made ›, "5 blocks · 1 page"
- [ ] Bar and dock: its apps as chips with +, Its own apps / Same as Desk, "Bigger icons on the TV: on"
- [ ] Who can reach you: Family only, "everything else waits ›", people and apps as chips (Mom, Dad, Discord: only mentions, Hearth Helper), + Person or app, "Hearth's own warnings always come through", "When you leave Couch: '6 waited for you' in the notification center"
- [ ] Picture and sound: the screen (connected now, read live), its resolution, text size and picture mode; Sound to it; "volume as you left it"; Night light here with its time
- [ ] Walks you in when: a controller wakes up (which), the TV turns on (TV is on, live), you start a game in Game Mode (walks out when you're done), after a time on days, on a Wi-Fi network (no GPS); each a switch
- [ ] + Add a rule; When one matches: Ask first ▾ / Walk in and tell me (with Undo in the bar); walks you back out to the room you came from when the rule stops
- [ ] Walk in now, Copy this room, Show in Quick settings, Remove Couch…
- [ ] Its own look (the owner, Dec 12, 7:04: "each room can have its own settings, as in looks, bar, wallpaper, etc."): Look (any look, Glass too), Mode (dark, light, sunset), Accent, Wallpaper (still or moving), Bar (layout and edge), Dock (on or off, hiding, its apps), App menu style, Right-click menu style, Glass (blur and clarity), Font and text size, Sounds, All of Personalization ›
- [ ] Each look setting with a live preview and "Every room / Just this room", Every room by default so nothing changes until you pick (red flag 9)
- [ ] Walking in changes the look with a ripple of Liquid Glass (Reduce motion: a fade; light on the processor)
- [ ] Rooms › a room › Look lists these with live previews in both Settings apps
- [ ] The same page in the Rust Settings app (red flag 24)

## desk-06: quick settings
- [ ] The room first: Desk ▾ walks into another room from here; the battery with time left; edit, settings, lock, power as round buttons
- [ ] Controls in sizes: a wide pill with its state and › to its list (Wi-Fi Home 5G, Bluetooth Controller, buds), round ones with a name and state (Hearth Link 3 PCs on, Quiet Desk: everyone, Night light from 9 PM, Game Mode one press, Stick mouse on, Keyboard on-screen, Capture Super+Shift+S, Dark Auto), a big square (what's playing)
- [ ] Sliders with their device: volume with Speakers ▾, brightness
- [ ] Performance ▾ (Balanced) and All settings
- [ ] States read live (Wi-Fi, PCs on, Bluetooth), never remembered; one that can't work is dimmed and says why
- [ ] Editing: − on each control, a size grip, undo, Done
- [ ] Add a control: Find a control; Connect (Wi-Fi, Bluetooth, Hearth Link, Hotspot, VPN, Flight mode), Sound and picture (Volume, Microphone, Brightness, Night light, Screens, Dark), Hearth (Rooms, Game Mode, Remote Play, Helper, Edit desktop, Performance), From your apps (Music: play list, Home server, Printer camera, Timer)
- [ ] This room only / Every room, Put back Hearth's set

## desk-07: notification center and Today
- [ ] The clock opens one glass sheet: Notifications and Today side by side
- [ ] Quiet ▾ and Clear all
- [ ] "While you were in Couch, 6 waited" with what (Discord 4 · Mail 2 · nothing urgent) and Show them
- [ ] Grouped by app, newest first (NOW), with "1 more"/"3 more" and their own buttons (Update, Tonight; Reply, Mark read; Pause, Cancel; Undo)
- [ ] Earlier today: the rest folded by app (Capture · 3, Printer · 1, Mail · 2), Notification settings ›
- [ ] Today with the date and ✎ Edit: the month calendar with today ringed and dots on days with events, the next event under it
- [ ] Today's blocks: weather, a timer (Pause, +1 min), now playing, Your PCs
- [ ] "The dashboard is blocks too: Edit adds, sizes and stacks them like the desktop"
- [ ] Controller: A open · X its buttons · LB/RB tabs · B close

## desk-08: the app menu
- [ ] One sheet: the search first, "Search apps, games, files, settings and the web", Y on the controller
- [ ] Pinned in [room chip]: this room's own pinned apps, Edit
- [ ] Jump back in: what you had last with when
- [ ] All apps A-Z grouped by letter, A-Z ▾, and a letter rail to jump
- [ ] Right-click or X: the app's name and where it's from; Open, New window, the app's own actions ("Pictures: 14 new", app's own)
- [ ] Pinned in Desk ✓, Pin in every room, In the dock, Add it as a block (which block), Show it in another room ›, App settings, Uninstall…
- [ ] A room with nothing pinned: "Couch has nothing pinned yet", its most used apps, Pin those three, Copy Desk's (never an empty page)
- [ ] The person (picture, name, PC name), Lock, Sleep, Power ▾
- [ ] All five menu styles (Hearth, Centered, Tiles, Start, Classic) get these parts

## desk-09: the bar and the dock
- [ ] One place: "Bar and dock — drag items into the bar below, or out of it", Undo, Done
- [ ] Four layouts drawn as pictures: One bar, Bar on top dock below, Dock only, Down the side
- [ ] Things for the bar: Hearth, Room, Search, Your apps, Windows, Tray, Wi-Fi, Sound, Battery, Notifications, Clock, Weather, Playing, CPU GPU, Game Mode, Show desktop, Space, Your own…; ones already in it dimmed
- [ ] The real bar in edit state: a − on each item, an item dragged in shows where it drops ("Drop it between the apps and the tray")
- [ ] Screens: Every screen / Main only; the TV: Its own bar ▾
- [ ] Apps in this room: Desk's own / Same in every room; Open windows from: This room ▾
- [ ] Size and feel: Icon size, Grow under the pointer
- [ ] Hide it: Never, When a window touches it, Always; games and full screen always hide it, a push to the edge brings it back
- [ ] The Hearth button and Game Mode can't be removed

## desk-10: blocks inside apps
- [ ] Hearth Files' Home made of blocks: Quick access, the drive (free of total, what uses it), Recent, Downloads, Pictures: 14 new
- [ ] Editing Home in the app: "Editing Home", − on each block, Undo, Done, "+ add a block here (Y on the controller)"
- [ ] Blocks for Files' Home: Files' own, From other apps, Your AI; Quick access, Recent, A drive, A folder, New pictures, Tagged, Network places, Bin
- [ ] "The same sizes, grips, stacks, undo and controller keys as the desktop. Apps put back their own Home with one press"
- [ ] Where Files' blocks can go: Desktop, Today, Game Mode, Other apps; Lock screen: counts only
- [ ] Drag a folder, a playlist, a PC or a game out of an app onto the desktop: it becomes a live block; apps list theirs under From your apps

## hand-1: rooms on the handheld
- [ ] "Where are you?" as a row of live room cards; LB/RB through the rooms, A walk in, Y change, X move window here, B back
- [ ] The room you're in big with You are here; the TV rule's state ("TV off: stays on this screen")
- [ ] "On this handheld Couch keeps the picture here until a TV is plugged in, then asks to move it"

## hand-2: a room's desktop on the handheld
- [ ] The room's own blocks, bigger and fewer: Continue (your games' pictures), clock and weather, weather, Friends, Now playing with its progress, Remote Play
- [ ] The bar as a slim glass strip with big targets: orb, room chip, apps, tray, clock, Game Mode
- [ ] Hints: A open · Y search · View rooms · ☰ quick settings

## hand-3: editing with the controller
- [ ] The same editor: Desktop, Bar, Lock, Game Mode, the room ▾, ↶ View, Done · B
- [ ] The picked block's label "Continue · 3x2 · LB/RB size", − on each block, a size grip
- [ ] Y slides up the blocks sheet (Suggested, Games, Media, Info, Your AI; LB/RB kinds · stick scroll · A add) and the focus moves into it
- [ ] Its blocks: Now playing (2 sizes), Friends, Remote Play, Smart stack, Battery and controllers, Timer
- [ ] Hints: A add / put down · move · LB RB size · X options · Y blocks · B done

## hand-4: quick settings on the handheld
- [ ] ☰ (or the … button) opens a tall sheet: the room at the top, battery and time left, ✎ Edit
- [ ] Big round controls: Wi-Fi, Bluetooth, Hearth Link, Quiet, Night, Stick mouse, Keyboard, Capture with their states
- [ ] Volume (with its device) and brightness sliders
- [ ] Power (TDP, 15 W ◀ ▶) and Fan (Auto), only where the device has them
- [ ] Now playing, Game Mode, settings and power
- [ ] Hints: move · A switch · ◀▶ change · X its list · B close

## hand-5: notifications and Today on the handheld
- [ ] One full sheet with tabs Notifications · 4 and Today (LB/RB), Family only
- [ ] Notifications as cards with their buttons, the picked one ringed
- [ ] "While you were in Desk, 2 waited", Show them; Earlier today; Notification settings ›
- [ ] Today in a strip: the next event, the weather, what's playing, PCs on
- [ ] Hints: A open · X buttons · Y reply · LB RB tabs · B close
