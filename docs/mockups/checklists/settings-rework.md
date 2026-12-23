# Settings: 28 sections to 18 (approved Dec 22, 2026)

The owner, Dec 22, 2026: "The Setting app needs to be reworked as well, lots of stuff in it that should not", then "Yes" to
these two boards. This replaces the rule that every Hearth feature has a section of its own in Settings (red flag 24): an
app's settings are behind that app's gear, and only what's about the PC as a whole has a section.

Mockups: settings-rework/settings-rework-1-new.png, settings-rework/settings-rework-2-where-it-goes.png
Release: next

## 1 The new list, and System
- [x] The side list: Home to Updates, then Hearth: Your devices, Remote play, AI, Rooms, Home server, Help (18) — hosts/hearth-ui/apps/settings/src/registry.rs: "fn every_category_and_page_is_there()"
- [x] System has nine rows, each with its value — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "r(\"clipboard\", \"Clipboard & search\", \"History (Super+V), what search finds\""
- [x] On this PC only when you have it: Handheld, Thunderbolt, fingerprint, drawing tablet; not listed on a PC without one — hosts/hearth-ui/apps/settings/src/registry.rs: "pub fn here(id: &str) -> bool"
- [x] The drawing tablet page works on Hearth (it only worked on KWin) — hosts/linux/desktop/shell/hearth-system: "def rc_with_tablet(text, t):"

## 2 Comes out
- [x] Application style, Colors, Font management, Web search keywords, Connection preferences, Device actions, Music CDs, More system information, and the 31 hidden KDE and KWin pages: deleted — hosts/hearth-ui/apps/settings/src/registry.rs: "fn nothing_of_kde_or_kwin_is_left_but_what_works_here()"
- [x] Couch, Desk and Away, and Your desktop; an old link opens what replaced it — hosts/linux/desktop/shell/settings-pages.js: "\"couch-desk-away\": \"rooms\", \"your-desktop\": \"desktop-layout\""
- [x] Player count is one switch in Privacy — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "r(\"privacy\", \"Player count\""

## 3 Moves into its own app
- [x] Settings › Apps has one row for each app you have — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "fn app_rows"
- [x] Trivet, Logitech G15 and Hearth Store open their app — hosts/hearth-ui/apps/settings/src/pages_list.rs: "pub const OWN_APPS"
- [x] Cooler screen, Hearth Helper and 3D printers: their settings in a window of their own — hosts/hearth-ui/apps/settings/src/frame.rs: "fn frame_own"
- [x] Home server's pages in its own window; Settings keeps one page: on or off, and Open — hosts/hearth-ui/apps/settings/src/cats/sections.rs: "b(0, \"Open Home server\", true)"
- [x] Discord and Saved games: one row each in Gaming — hosts/linux/desktop/shell/settings-pages.js: "parent: \"game-mode\", label: \"Discord\""

## 4 Merged into one page
- [x] A row for each part, the open one's settings under it — hosts/hearth-ui/apps/settings/src/frame.rs: "fn together<'a>"
- [x] Your devices, AI, Gaming & Game Mode, Personalization, Blocks, Windows & desktops (with Firebox), Bluetooth, Printers, Region & language — hosts/hearth-ui/apps/settings/src/registry.rs: "fn pages_put_together_are_one_page()"
- [x] No Hearth setting is lost, and search finds every one, wherever it lives now — hosts/hearth-ui/apps/settings/src/frame.rs: "for (id, name, cmd, line, words) in registry::OWN_APPS"
