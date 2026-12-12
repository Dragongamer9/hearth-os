# Mantel with rooms (approved Dec 10, 2026)

The owner, Dec 9: "i like the idea of rooms", "thoes right here, have all our themes ect work with them" (boards 1 and
3 in their plain rounded form), "looks good" (board 5). Dec 10, 8:25 pm: build it now; "Let me pick in Settings" (my
accent or each room's colour); rooms work with every look and every window/desktop layout, the other desktops' looks
included. Sources: hearth-workspace `hearth/mockups/2026-12-09-mantel-rooms` (rooms.html). Design: docs/ROOMS.md.

Mockups: rooms/rooms-1-desk.png, rooms/rooms-2-couch.png, rooms/rooms-3-pick.png, rooms/rooms-4-change.png, rooms/rooms-5-looks.png
(rooms/rooms-6-menu.png to rooms/rooms-9-app.png: built, checklist rooms-more.md)
Release: next

## 1 and 2: the desktop in a room
- [x] The room you're in at the start of the bar, after the Hearth button: its icon, its name and a ▾ (the overhaul's desk-02 drew ▾), filled with the room's colour — hosts/linux/desktop/shell/ActivityChip.qml: "name: \"chevd\""
- [x] Always shown (not only with two or more rooms) — hosts/linux/desktop/shell/ActivityChip.qml: "readonly property bool wanted: true"
- [x] Pressing it peeks at every room (the overhaul, desk-02: "Super+Tab for all of them" opens "Where are you?"); scrolling on it steps through the rooms — hosts/linux/desktop/shell/ActivityChip.qml: "else chip.peek();"
- [x] The room's colour is the accent: selected items, buttons, the open-app marks under the taskbar icons, window edges (when "Accent" is "each room's colour") — hosts/linux/desktop/shell/Theme.qml: "readonly property color accent: roomColor !== \"\" ? roomColor : ownAccent"
- [x] Each room keeps its own open windows (Couch's stay open, hidden, while you're at Desk) and its own pinned apps — hosts/linux/desktop/shell/Activities.qml: "A.planSwitch(ws, current, id, hidden)"
- [x] Same bar, windows and ember as Mantel today; nothing else moves — hosts/linux/desktop/shell/Islands.qml: "out.push(\"activity\"); roomDone = true;"

## 3: "Where are you?"
- [x] Opens from the room in the bar, Super + Tab and the controller's View button — hosts/linux/desktop/labwc/rc.xml: "hearth-mantel-ipc call activities switcher"
- [x] Title "Where are you?", and its line (the overhaul, desk-01: "Each room is its own desktop…") — hosts/linux/desktop/shell/ActivitySwitcher.qml: "Each room is its own desktop: its blocks, its apps"
- [x] One card per room in the room's colour: icon, name, its line and what walks you in (the overhaul draws the room live) — hosts/linux/desktop/shell/ActivitySwitcher.qml: "border.color: sw.colorOf(card.modelData)"
- [x] Each card shows what's open in that room; an empty room says so — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"Nothing open\""
- [x] The room you're in is larger, outlined, with "You are here" — hosts/linux/desktop/shell/ActivitySwitcher.qml: "You are here"
- [x] A "New room" card at the end — hosts/linux/desktop/shell/ActivitySwitcher.qml: "New room"
- [x] Controller hints along the bottom (the overhaul's: next room · go to a room · A walk in · Y change this room · X move the window here · B back) — hosts/linux/desktop/shell/ActivitySwitcher.qml: "\"change this room\""
- [x] Mouse, touch, keyboard and controller all work (red flag 21) — hosts/linux/desktop/shell/ActivitySwitcher.qml: "Keys.onPressed"

## 4: Settings › Hearth › Rooms
- [x] Its own section under Hearth in Settings, findable by search (red flag 24), in both Settings apps — hosts/linux/desktop/shell/settings-pages.js: "cats: [\"gamemode\", \"remote\", \"link\", \"hnet\", \"ai\", \"rooms\", \"memory\""
- [x] The rooms listed on the left, each with its colour dot and icon; "+ New room" — hosts/linux/desktop/shell/SetRooms.qml: "HEARTH › ROOMS"
- [x] The room's name (big) and its line; the colour choices (7) top right, the picked one ringed — hosts/linux/desktop/shell/SetRooms.qml: "[\"\"].concat(A.ROOM_COLORS)"
- [x] Opens when you walk in: the apps, as a row that opens the picker — hosts/linux/desktop/shell/SetRooms.qml: "Add the apps open in "
- [x] Picture goes to: a screen, its resolution and text size — hosts/linux/desktop/shell/SetRooms.qml: "function screenWords(n)"
- [x] Sound goes to: an output; volume as you left it in that room — hosts/linux/desktop/shell/Activities.qml: "function keepVolume(id)"
- [x] Who can reach you: everyone / family only / nobody (Do Not Disturb with exceptions) — hosts/linux/desktop/shell/SetRooms.qml: "Who can reach you"
- [x] Night light in this room: a switch (and its time) — hosts/linux/desktop/shell/SetRooms.qml: "Night light in this room"
- [x] "Hearth walks in for you when": a controller wakes up · the TV turns on · after a time of day (switches) — hosts/linux/desktop/shell/Activities.qml: "function autoWalk(why, detail)"
- [x] Walk in now · Copy this room · Remove — hosts/linux/desktop/shell/SetRooms.qml: "Copy this room"
- [x] "Accent: my own / each room's colour" (the owner's pick: a choice in Settings) — hosts/linux/desktop/shell/Theme.qml: "Settings.roomAccent !== \"own\""

## 5: every look and layout
- [x] Rooms work in every look: Hearth, Steam-style, Gaming, Zen, Glass, Synthwave, Cabin, Console; light and dark; sub themes — docs/ROOMS.md: "Every look with rooms (CI pictures)"
- [x] The look keeps its own shapes, surfaces, bar and sub theme; the room only gives the colour the look uses as its accent — hosts/linux/desktop/shell/Theme.qml: "readonly property color accent: roomColor !== \"\" ? roomColor : ownAccent"
- [x] Rooms work in every desktop layout: Hearth, Steam-, Plasma-, GNOME-, Windows 11-, macOS-style, your own (the room sits where that layout's bar puts it) — hosts/linux/desktop/shell/Islands.qml: "function roomPlaced()"
- [x] With "my own accent" picked, one accent everywhere whatever the room — hosts/hearth-ui/src/theme.rs: "pub fn room_color"
- [x] A CI picture of each look with rooms, at 100 % and 150 % — docs/ROOMS.md: "at 100 % and 150 %"
