# Mantel with rooms: boards 6 to 9 (menu, quick settings, the handheld, an app)

Drawn Dec 9, 2026 after the owner's "looks good" to board 5 (hearth-workspace `hearth/mockups/2026-12-09-mantel-rooms`,
rooms.html). Built after the owner's "start working on everything" (Dec 12, 5:26 am CT). Boards 1 to 5 are rooms.md.
As on board 5, every look keeps its own shapes and surfaces; the boards' glass is the Glass look's own
(feature/mantel-glass), and the room supplies the colour. Design: docs/ROOMS.md.

Mockups: rooms/rooms-6-menu.png, rooms/rooms-7-quick.png, rooms/rooms-8-handheld.png, rooms/rooms-9-app.png
Release: next

## 6: the menu
- [x] Search at the top, as today — hosts/linux/desktop/shell/MenuCentred.qml: "Search apps, games, files, settings and the web"
- [x] A new row "In this room" above Pinned, with the room you're in as a chip in its colour (icon and name) — hosts/linux/desktop/shell/MenuRoomRow.qml: "IN THIS ROOM"
- [x] "Change ›" on that row opens "Where are you?" — hosts/linux/desktop/shell/MenuRoomRow.qml: "onClicked: { Activities.openSwitcherFrom(changeMa); if (rr.menu) rr.menu.close(); }"
- [x] The room's apps, up to six, on a band in the room's colour, each icon outlined in it — hosts/linux/desktop/shell/MenuRoomRow.qml: "out.length >= 6"
- [x] "In this room": the apps open in the room first (a press brings the window back), then the ones it opens, then its pinned apps — hosts/linux/desktop/shell/MenuRoomRow.qml: "for (const id of (r && r.pins) || []) add(AppEntries.byId(id), null, id);"
- [x] An empty room says so — hosts/linux/desktop/shell/MenuRoomRow.qml: "Nothing open in "
- [ ] Pinned: two rows of six, the page dots, All apps › (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] Jump back in: three across (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] You, Lock and Power along the bottom (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] The controller, keyboard and mouse reach the room's apps too (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] Fits a short screen (a handheld at 150 %) (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [x] The bar under it: the room chip, apps and Game Mode, as boards 1 and 2 — hosts/linux/desktop/shell/ActivityChip.qml: "readonly property bool wanted: true"

## 7: quick settings
- [ ] "Quick settings" and this PC's name at the top (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] Edit: pick which tiles show (kept, written only when you press) (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [ ] Each tile says On or Off, read live (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [x] Tiles that are on take the room's colour (the overhaul's desk-06: ember glass in the accent, which is the room's colour) — hosts/linux/desktop/shell/QuickAccess.qml: "color: rs.st.lit ? Theme.emberFill"
- [x] Wi-Fi says the network, Bluetooth what's connected — hosts/linux/desktop/shell/QuickAccess.qml: "802-11-wireless"
- [ ] Quiet (Do not disturb) says who can reach you in this room (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [x] A new Rooms row: the rooms as chips outlined in their colours, the one you're in filled; a tap walks in — hosts/linux/desktop/shell/QuickRooms.qml: "Activities.switchTo(r.id)"
- [ ] The Rooms row with the controller (◀ ▶, A) (built on rooms-more over the pre-glass menu and quick settings; moves into the overhaul's menu and quick settings, mantel-overhaul.md desk-06 and desk-08)
- [x] Volume and brightness sliders (the overhaul's desk-06, which replaces this board: thick glass sliders) — hosts/linux/desktop/shell/QuickAccess.qml: "id: sliderC"
- [x] What's playing, with previous, play or pause, and next — hosts/linux/desktop/shell/QuickMedia.qml: "player.togglePlaying()"
- [x] The battery and All settings along the bottom — hosts/linux/desktop/shell/QuickAccess.qml: "label: \"All settings\""

## 8: the handheld in the Game room
- [x] Steam's Game Mode pages stay Valve's (only Hearth's own Quick Access panel is drawn) — hosts/decky-hearth-link/src/rooms.tsx: "Steam's own pages stay Valve's"
- [x] Hearth's side panel: "Hearth" with the room you're in as a chip in its colour — hosts/decky-hearth-link/src/rooms.tsx: "Hearth</span>"
- [x] The rooms row; walking in keeps the room (activities.json, merged in alone) and sets its sound output and fan and power — hosts/decky-hearth-link/main.py: "hio.merge_json(activities_path(), {'current': rid})"
- [x] All by controller: ◀ ▶ along the rooms, A picks — hosts/decky-hearth-link/src/rooms.tsx: "\"flow-children\": \"horizontal\""
- [x] Remote Play: on when one of your devices is on; opens PC Remote Play — hosts/decky-hearth-link/src/rooms.tsx: "title: \"Remote Play\""
- [x] Saves: Saves follow you, on or off — hosts/decky-hearth-link/src/rooms.tsx: "title: \"Saves\""
- [x] Helper: Fix this game (Hearth Game Fixer) — hosts/decky-hearth-link/src/rooms.tsx: "title: \"Helper\""
- [x] Desktop: Go to Mantel (asks a second press) — hosts/decky-hearth-link/src/rooms.tsx: "title: \"Desktop\""
- [x] Tiles that are on in the room's colour, with On or Off — hosts/decky-hearth-link/src/rooms.tsx: "background: on ? alpha(c, 0.28)"
- [x] Volume and brightness — hosts/decky-hearth-link/src/rooms.tsx: "SliderField label=\"🔊 Volume\""
- [x] "Quiet · 15 W": fan and power for this room — hosts/decky-hearth-link/src/rooms.tsx: "Fan and power for ${here.name}"
- [x] A room's fan and power in both Settings apps' Rooms, used when you walk in at the desk too — hosts/linux/desktop/shell/SetRooms.qml: "title: \"Fan and power\""
- [x] The hints: ◀ ▶ Rooms · A Pick · B Close — hosts/decky-hearth-link/src/rooms.tsx: "◀ ▶ Rooms"

## 9: an app in the look
- [x] The Hearth Store's Updates page as it is (nothing moved) — hosts/hearth-ui/apps/store/src/view.rs: "Page::Updates | Page::Yours => w11::library(a)"
- [x] The room's colour for what's selected and the main buttons; the Store's own orange when the room gives none — hosts/hearth-ui/apps/store/src/look.rs: "room().unwrap_or(STORE_ORANGE)"
- [x] Words on those buttons readable on every room colour — hosts/hearth-ui/apps/store/src/look.rs: "pub fn ink_on(c: Color) -> Color"
- [x] Every Hearth app can tell the room's colour apart from your accent — hosts/hearth-ui/src/theme.rs: "pub room: Option<Color>,"
