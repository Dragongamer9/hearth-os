# Settings: one Game Mode page (approved Dec 9, 2026)

The owner, Dec 9 (Settings 1.18.14 on chris-hearth): "why do we have a 2nd gaming option at the bottom of the settings
that doesn't work"; wanted "one Game Mode page, with the chooser on it, showing what is saved"; shown the board:
"Lets use this one". Hearth › Game Mode is the one page, in both Settings apps (red flag 24); Gaming keeps your games
and one row that opens it. Ships as Settings and Mantel updates through the Hearth Store.

Mockups: settings-one-game-mode/one-game-mode-page.png
Release: next

Mantel's Settings (SetCategory.qml, the "gamemode" section) and the Rust Settings app (cats/gaming/landing.rs, page
"game-mode"):

- [x] Hearth › Game Mode is the page (the section's old list of pages opens it) (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] Steam Game Mode didn't start: said inside the page, with why, "Your choice is still Steam Game Mode" — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "Your choice is still Steam Game Mode."
- [x] The same in Mantel's Settings — hosts/linux/desktop/shell/SetCategory.qml: "Your choice is still Steam Game Mode."
- [x] Try again (starts Steam Game Mode) — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"Try again\", false, Some(M::Switch(\"steam\"))"
- [x] Use Hearth Game Mode instead (starts it this time; the saved choice stays) — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"Use Hearth Game Mode instead\", true, Some(M::Switch(\"hearth\"))"
- [x] Both buttons in Mantel's Settings — hosts/linux/desktop/shell/SetCategory.qml: "text: \"Use Hearth Game Mode instead\"; primary: true"
- [x] Which Game Mode: the two picture cards (Steam Game Mode, Hearth Game Mode), In use on the one in use — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"Which Game Mode\""
- [x] The same chooser in Mantel's Settings — hosts/linux/desktop/shell/SetCategory.qml: "sourceComponent: Component { GameModeChoice {} }"
- [x] Switch to Game Mode beside the cards, "opens the one in use" — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"opens the one in use\""
- [x] The same in Mantel's Settings — hosts/linux/desktop/shell/SetCategory.qml: "text: \"opens the one in use\""
- [x] Start this PC in, as a drop-down showing what's saved ("· saved: Desktop Mode"), read from session.conf — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "What opens when it turns on or you sign in · saved: {}"
- [x] The same in Mantel's Settings, nothing marked until the saved value is read — hosts/linux/desktop/shell/SetCategory.qml: "\" · saved: \" + page.vals.startup"
- [x] Startup animation — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"What plays when Game Mode opens\""
- [x] Steam Game Mode and Decky (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] Add non-Steam games by themselves (the board draws its state as "On"; it is the switch it was, so it can be changed here) — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"Add non-Steam games by themselves\""
- [x] Performance, Graphics memory, Controller and handheld — hosts/hearth-ui/apps/settings/src/cats/gaming/landing.rs: "\"Shared memory for games (Hearth Memory)\""
- [x] Gaming no longer has the Game Mode banner, the chooser, Start in, Decky or the startup animation; one row opens Game Mode (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] The same in Mantel's Settings (changed Dec 22, 2026 by the approved settings-rework) — docs/mockups/checklists/settings-rework.md: "28 sections to 18"
- [x] Search finds "Start this PC in" and the chooser on the Game Mode page — tools/build-settings-index.py: "'t': 'Start this PC in'"
- [ ] CI pictures of the page in both apps, at 100 % and 150 %, beside the board
- [ ] Tried on a device by the owner
