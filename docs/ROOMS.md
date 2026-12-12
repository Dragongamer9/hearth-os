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

## Every look with rooms (CI pictures)

Mantel pictures (mantel-shots, branch ci/mantel-shots-<branch>) of the room in the bar, "Where are you?" and Settings ›
Hearth › Rooms in every look (Hearth, Steam-style, Gaming, Zen light, Glass, Synthwave, Cabin, Console, Hearth light) and
in the Windows 11 and left-bar layouts, at 100 % and 150 % (hh-* pictures, as on a 1920x1080 handheld): runs
48701157592, 48703651834 (100 %), 48704561431, 48707184762 (150 %), and again after bughunt was merged in: 48906659477
(100 % and hh-* 150 %); the Rust Settings app's Rooms: hearth-apps-rust
48710594752.
