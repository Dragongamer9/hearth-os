# Rooms

Mantel with rooms (the owner, Dec 9 and 10, 2026; mockups `docs/mockups/rooms/`, checklist
`docs/mockups/checklists/rooms.md`). A room is where you are: Desk (mouse and keyboard), Couch (TV and controller),
Away, Game, Night, or your own. Each keeps its own open windows and pinned apps (rooms are Mantel's activities, 1.14,
grown), and has a colour, a line under its name, and what Hearth sets when you walk in.

## Where things are

- Rules and the file format: `hosts/linux/desktop/shell/activities.js` (`~/.config/nimbus/activities.json`, one key
  per room, merged in alone; only something you did writes it).
- The rooms and walking in: `Activities.qml` (its sound output and the volume you left it at, its apps; walking in
  by itself on a controller, a screen coming on or a time).
- The room in the bar: `ActivityChip.qml`, always shown; `Islands.qml` puts it after the Hearth button in any layout
  that doesn't place it itself (`"activity"` in a layout file).
- "Where are you?": `ActivitySwitcher.qml` (the room in the bar, Super + Tab, a tap of the controller's View button,
  Quick Access' Room tile, `hearth-mantel-ipc call activities switcher`).
- Settings › Hearth › Rooms: `SetRooms.qml` (`settings-pages.js` "rooms"; the old "Couch, Desk and Away" page id opens it).
- What follows the room while you're in it, without changing your own settings: the accent (`Theme.roomColor`,
  unless Settings › Hearth › Rooms › Accent is "My own accent": `Settings.roomAccent = "own"`), the main screen
  (`MainScreen.qml`), night light (`shell.qml`'s night), who can reach you (`NotifyHub.autoReason = "room"`).
  They read it from `SettingsNav` / `Theme`, set by `Widgets.qml`, so nothing else depends on Activities loading.

## The rules

- Nothing changes by itself (red flag 9): Desk, the first room, has no colour of its own, so the accent stays yours until
  you pick one; new rooms come from "New room" (Couch, Away, Game, Night suggested in turn).
- Rooms are not a look: every look (palettes.json) and every desktop layout keeps its shapes, surfaces and bar; the room
  only gives the colour the look uses for its accent.
- "Family only" lets through what you set to High in Settings › Notifications; "Nobody" only critical ones.
- A room's sound output that isn't connected: sound stays where it was, and Hearth says so. Its screen not connected:
  the main screen as usual.

## IPC (scripts, CI pictures)

`activities switcher | close | switchTo <id or name> | create <name> | set <id or name> <json> | current | list`;
`settings set <key> <json or text>` (one of Settings.keys).

## Boards 6 to 9: the menu, quick settings, Game Mode, an app

(Checklist `docs/mockups/checklists/rooms-more.md`, the owner's "start working on everything", Dec 12.) The boards were
drawn in the plain Mantel look; as on board 5, every look keeps its own shapes and surfaces (the glass in the boards is
the Glass look's, feature/mantel-glass) and the room only gives the colour. What the boards add, in every look:

- The Centred app menu: "In this room" first (`MenuRoomRow.qml`, loaded by file name): the room as a chip in its
  colour, Change › ("Where are you?"), and up to six apps: the ones open in the room (pressing one brings its window
  back), then the ones it opens when you walk in, then its own pins. Then Pinned (two rows of six), Jump back in (three
  across), and you with Lock and Power. Smaller rows on a short screen (a handheld at 150 %).
- Quick settings: "Quick settings" and the PC's name, Edit (press tiles to show or hide them: `Settings.quickHidden`,
  written only there), On/Off on the tiles (on = the room's colour), Wi-Fi's network, Do not disturb saying the room's
  "who can reach you", the Rooms row (`QuickRooms.qml`: a tap or A walks in), what's playing (`QuickMedia.qml`), the
  battery and All settings. QuickAccess.qml itself never reads Activities.
- Game Mode (Steam's pages stay Valve's): Hearth Link's Quick Access panel (`hosts/decky-hearth-link/src/rooms.tsx`,
  backend `main.py` rooms*): the room you're in, the rooms row (walking in writes only "current" to activities.json,
  merged in alone, then its sound output and its fan and power), Remote Play (one of your devices is on; opens PC
  Remote Play as a Steam shortcut), Saves (Saves follow you, Hearth Link's switch), Helper (Hearth Game Fixer, "Fix
  this game"), Desktop (Mantel, after a second press), volume, brightness, and Fan and power for this room.
- A room's fan and power (`power`: power-saver "Quiet" / balanced / performance, "" = as it is): set from Game Mode or
  Settings › Hearth › Rooms in both Settings apps; used when you walk in (`hearth-power mode`).
- The Hearth Store: what's selected and the main buttons take the room's colour (`look::accent()`, from
  `theme::Pal::room`); its own orange whenever the room gives none. Words on them stay readable (`look::ink_on`).

## Every look with rooms (CI pictures)

Mantel pictures (mantel-shots, branch ci/mantel-shots-<branch>) of the room in the bar, "Where are you?" and Settings ›
Hearth › Rooms in every look (Hearth, Steam-style, Gaming, Zen light, Glass, Synthwave, Cabin, Console, Hearth light) and
in the Windows 11 and left-bar layouts, at 100 % and 150 % (hh-* pictures, as on a 1920x1080 handheld): runs
48701157592, 48703651834 (100 %), 48704561431, 48707184762 (150 %), and again after bughunt was merged in: 48906659477
(100 % and hh-* 150 %); the Rust Settings app's Rooms: hearth-apps-rust
48710594752.

## Fully customizable (Dec 18, 2026)

Mockups `docs/mockups/rooms-fully-custom/`, checklist `docs/mockups/checklists/rooms-fully-custom.md`.

- The model is still `activities.js`: `SETTINGS` (44 rows, ten sections), `LOOK_GROUPS` (22 groups of Mantel's own
  Settings keys; rooms made before Dec 18 with keys under the older Bar / Dock / Font and text groups read the same),
  `PC_FIELDS` (a room's own PC settings), `rowOwn` / `setOwn` / `resetRoom`, the one-time ask (`askFor`, `justHere`),
  the editor's parts (`ROOM_ICONS`, `ROOM_SWATCHES`, `duplicate`, `exportRoom` / `importRoom`, `shareCode`) and the one
  ordered rule list (`gRule`, `globalRules`, `decide`, `holdReason`, `tryWords`, `timeline`). activities.json keeps
  `"rules"` (the list) and `"switching"` ({ on, pausedUntil, superKeys, places, never }) next to the rooms.
- Mantel's pages: `SetRooms.qml` hosts `RoomsOverview.qml`, `RoomSettings.qml` (+ `RoomSettingRow.qml`,
  `RoomRowEditor.qml`), `RoomEditor.qml`, `RoomRules.qml` (+ `RoomCond.qml`); the older room page stays as its details.
  The Rust Settings app: `couch_custom.rs` (the same pages; `HEARTH_ROOMS_VIEW` for CI's pictures).
- Taking effect: Mantel's own settings through `Settings.applyRoom` as before; the PC's through `RoomPc.qml` and
  `hearth-room-pc` for the session only (`$XDG_RUNTIME_DIR/hearth-room-pc.json`, read by `hearth-system labwc-config`:
  keyboard layout, shortcuts, window buttons, frame colour, pointer; `hearth-lookset room`; pactl; Hearth's own
  `~/.config/nimbus-mimeapps.list` while it carries Hearth's mark; nmcli). Display: `hearth-screens apply`, then Keep or
  go back in 15 s (`RoomQuestion.qml`); not kept, `hearth-screens restore`, and not tried again that session.
- Switching: `RoomSwitch.qml`, event-driven (screens, UPower, `nmcli monitor`, `udevadm monitor`, the window list, the
  controller, one check a minute for time rules); never while a game runs, in a call or sharing the screen, or typing.
- Super+1–9 walk into the rooms in order when there's more than one (Super+Ctrl+Alt+1–9: the bar's apps).
