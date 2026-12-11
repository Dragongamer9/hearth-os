# Mantel with rooms (approved Dec 10, 2026)

The owner, Dec 9: "i like the idea of rooms", "thoes right here, have all our themes ect work with them" (boards 1 and
3 in their plain rounded form), "looks good" (board 5). Dec 10, 8:25 pm: build it now; "Let me pick in Settings" (my
accent or each room's colour); rooms work with every look and every window/desktop layout, the other desktops' looks
included. Sources: hearth-workspace `hearth/mockups/2026-12-09-mantel-rooms` (rooms.html). Design: docs/ROOMS.md.

Mockups: rooms/1-desk.png, rooms/2-couch.png, rooms/3-pick.png, rooms/4-change.png, rooms/5-looks.png
(rooms/6-menu.png to rooms/9-app.png: drawn after "looks good", waiting on the owner's word; not in this checklist yet)
Release: next

## 1 and 2: the desktop in a room
- [x] The room you're in at the start of the bar, after the Hearth button: its icon, its name and a ^, filled with the room's colour — ActivityChip.qml: "name: \"chevu\"", Islands.qml: "out.push(\"activity\")"
- [x] Always shown (not only with two or more rooms) — ActivityChip.qml: "readonly property bool wanted: true"
- [x] Pressing it opens "Where are you?"; scrolling on it steps through the rooms — ActivityChip.qml: "onClicked: Activities.openSwitcher()"
- [x] The room's colour is the accent: selected items, buttons, the open-app marks under the taskbar icons, window edges (when "Accent" is "each room's colour") — Theme.accent (every part that uses it; window frames through theme/apply.sh on Theme.key); picture rooms-settings (48701157592)
- [x] Each room keeps its own open windows (Couch's stay open, hidden, while you're at Desk) and its own pinned apps — Activities.qml: "A.planSwitch(ws, current, id, hidden)"
- [x] Same bar, windows and ember as Mantel today; nothing else moves — Islands.qml: the room is the only block added; pictures desk-bar, couch-bar

## 3: "Where are you?"
- [x] Opens from the room in the bar, Super + Tab and the controller's View button — labwc/rc.xml: "hearth-mantel-ipc call activities switcher"; hearth-pad: "self.out.send({'t': 'rooms'})"
- [x] Title "Where are you?", line "Pick a room. Hearth sets the rest." — ActivitySwitcher.qml: "Pick a room. Hearth sets the rest."
- [x] One tall card per room in the room's colour: icon, name, its line (e.g. "Mouse and keyboard", "TV · controller") — ActivitySwitcher.qml: "card.r ? card.r.line"
- [x] Each card shows what's open in that room as tiles (icon and name); an empty room says so — ActivitySwitcher.qml: "Nothing open here yet"
- [x] The room you're in is larger, outlined, with "You are here" — ActivitySwitcher.qml: "You are here"
- [x] A "New room" card at the end — ActivitySwitcher.qml: "New room"
- [x] Controller hints along the bottom: ◀ ▶ Turn · A Walk in · Y Change this room · B Back (keys: ← → Enter F2 Esc) — ActivitySwitcher.qml: "Change this room"
- [x] Mouse, touch, keyboard and controller all work (red flag 21) — ActivitySwitcher.qml: "Keys.onPressed", "acceptedButtons: Qt.LeftButton | Qt.RightButton"; Pad.qml: "case \"rooms\""

## 4: Settings › Hearth › Rooms
- [x] Its own section under Hearth in Settings, findable by search (red flag 24), in both Settings apps — Mantel: SetRooms.qml, settings-pages.js "rooms" (group hearth); Rust Settings: cats/couch.rs "Rooms" (pages_list.rs, registry.rs "rooms"); CI pictures settings-rooms-1, settings-rooms-2-walks-in (hearth-apps-rust 48710594752)
- [x] The rooms listed on the left, each with its colour dot and icon; "+ New room" — SetRooms.qml: "HEARTH › ROOMS"
- [x] The room's name (big) and its line; the colour choices (7) top right, the picked one ringed — SetRooms.qml: "[\"\"].concat(A.ROOM_COLORS)"
- [x] Opens when you walk in: the apps, as a row that opens the picker — SetRooms.qml: "Add the apps open in "
- [x] Picture goes to: a screen, its resolution and text size — SetRooms.qml: "function screenWords(n)"; MainScreen.qml: "SettingsNav.roomScreen"
- [x] Sound goes to: an output; volume as you left it in that room — Activities.qml: "function keepVolume(id)"
- [x] Who can reach you: everyone / family only / nobody (Do Not Disturb with exceptions) — SetRooms.qml: "Who can reach you"; NotifyHub.qml: "? \"room\""
- [x] Night light in this room: a switch (and its time) — SetRooms.qml: "Night light in this room"; shell.qml: "SettingsNav.roomNight"
- [x] "Hearth walks in for you when": a controller wakes up · the TV turns on · after a time of day (switches) — Activities.qml: "function autoWalk(why, detail)"
- [x] Walk in now · Copy this room · Remove — SetRooms.qml: "Copy this room"
- [x] "Accent: my own / each room's colour" (the owner's pick: a choice in Settings) — Theme.qml: "Settings.roomAccent !== \"own\""

## 5: every look and layout
- [x] Rooms work in every look: Hearth, Steam-style, Gaming, Zen, Glass, Synthwave, Cabin, Console; light and dark; sub themes — CI pictures mantel-shots 48701157592 and 48703651834 (look-*, zen-light, hearth-light)
- [x] The look keeps its own shapes, surfaces, bar and sub theme; the room only gives the colour the look uses as its accent — Theme.qml: "readonly property color accent: roomColor !== \"\" ? roomColor : ownAccent"
- [x] Rooms work in every desktop layout: Hearth, Steam-, Plasma-, GNOME-, Windows 11-, macOS-style, your own (the room sits where that layout's bar puts it) — Islands.qml: "function roomPlaced()"; pictures win11-bottom-bar, left-bar (48703651834)
- [x] With "my own accent" picked, one accent everywhere whatever the room — theme.rs: "pub fn room_color"
- [x] A CI picture of each look with rooms, at 100 % and 150 % — mantel-shots 48701157592, 48703651834 (100 %), 48704561431 and 48707184762 (hh-*: 150 %)
