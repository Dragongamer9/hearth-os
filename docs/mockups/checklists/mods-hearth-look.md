# Mod Manager in Hearth Mods' look (approved Nov 30, 2026; sources: hearth-workspace hearth/mockups/2026-11-30-mods-hearth-look)

Mockups: mods-hearth-look/01-game.png, mods-hearth-look/02-every-game.png, mods-hearth-look/03-accounts.png
Release: next

The owner, Nov 30: "I want the mod manager to look like Hearth mods"; "Restyle, keep features"; then "Looks good".
Every page and part of the Mod Manager's approved boards (checklists mod-manager.md, mods-conversions.md) stays; this
is how they look. Ships in the Mod Manager's Store update (hearth-mods).

## Everywhere
- [x] The rail: the mark, LB RB, the eleven sections (Every game, Find mods, Conversions, Downloads, Updates, Crashes, Describe it, Modlists, Organizer, Accounts, Settings) each an icon over its name, counts as ember dots, the picked one lit with its ember bar — hosts/hearth-ui/apps/mods/src/look.rs: "The rail: the mark, LB RB, every section"
- [x] The game covers under the sections (on a game's page), the picked one ringed — hosts/hearth-ui/apps/mods/src/look.rs: "on a game's page the games' covers under them"
- [x] The controller hints along the bottom (A, B, X, Y, ☰, LB RB with what each does there) and the page's own words on the right — hosts/hearth-ui/apps/mods/src/look.rs: "The controller hints along the bottom"
- [x] Page headings as Hearth Mods' (a big title, the line under it, the page's buttons on the right) — hosts/hearth-ui/apps/mods/src/look.rs: "A page's heading in Hearth Mods' way"

## Board 1 (01-game): a game
- [x] The hero: the game's art behind, its cover, ‹ Every game, the Hearth Mod Organizer and "2 things to fix" pills, the title — hosts/hearth-ui/apps/mods/src/look.rs: "A game's hero: its art behind, its cover, ‹ Every game"
- [x] The readout: mods and on, plugins, the script extender, Proton, Profile ▾, when mods went in — hosts/hearth-ui/apps/mods/src/pages.rs: "mods went in"
- [x] Play modded (ember), Add mods, Browse Nexus, Add to Steam, ⋯ — hosts/hearth-ui/apps/mods/src/pages.rs: "Browse Nexus"
- [x] Starts: SKSE, Skyrim, Launcher, xEdit, BodySlide, Pandora as chips — hosts/hearth-ui/apps/mods/src/pages.rs: "starts = starts.push(t(\"Starts\""
- [x] Mods / Plugins / Archives / Overwrite, the filter box, All / On / Off / Conflicts / Updates chips — hosts/hearth-ui/apps/mods/src/pages.rs: "Updates {ups}"
- [x] The line about lower wins and moving with a controller, with + beats / − beats — hosts/hearth-ui/apps/mods/src/pages.rs: "Lower in the list wins when two mods have the same file"
- [x] The ladder in Hearth Mods' rows: handle, place, switch, name over version, NEXUS MODS / YOURS, the conflict, update and fix flags, the separators with counts, the picked mod ringed — hosts/hearth-ui/apps/mods/src/pages.rs: "Hearth Mods' rows: a handle, the place in a ring"
- [x] Health as a card: each fix coloured (red, ember, blue) with its button — hosts/hearth-ui/apps/mods/src/pages.rs: "fn health_card"
- [x] Conflict lens as a card: Files / Mods, wins / loses / alone pills, beats and loses lines, file by file, All files ›, Change who wins buttons and the line under — hosts/hearth-ui/apps/mods/src/pages.rs: "fn lens_card"
- [x] Plugins · load order as a card with Sort, the table (Idx, Plugin, Kind, Masters), the line under — hosts/hearth-ui/apps/mods/src/pages.rs: "fn plugins_card"
- [x] Sort · what it would change as a card: the moves, Apply N moves, Not now, a snapshot is made first — hosts/hearth-ui/apps/mods/src/pages.rs: "fn sort_card"
- [x] Profiles as a card: each profile with its counts, + New from this one — hosts/hearth-ui/apps/mods/src/pages.rs: "fn profiles_card"
- [x] The game folder as a card: Never touched, its words, game files changed, written by the game last time — hosts/hearth-ui/apps/mods/src/pages.rs: "fn folder_card"

## Board 2 (02-every-game): Every game
- [x] Every game, one place, its line, Check every game and + Add a game — hosts/hearth-ui/apps/mods/src/pages.rs: "Every game, one place"
- [x] The games as Hearth Mods' wide art cards in groups (Modded, Ready for mods, In Beacon, the rest) with counts — hosts/hearth-ui/apps/mods/src/look.rs: "A shelf of game cards with its heading"
- [x] Each card: the title, N of M on, where it's from, and its framework line (SKSE, SMAPI, BepInEx, REDmod, Fabric through Prism, Beacon…) — hosts/hearth-ui/apps/mods/src/look.rs: "A game's wide art card (Every game)"

## Board 3 (03-accounts): Accounts
- [x] Accounts heading and its line — hosts/hearth-ui/apps/mods/src/pages.rs: "Where your mods come from"
- [x] Nexus Mods, mod.io, CurseForge, Thunderstore as cards (two a row) with Ready / Not yet and their buttons — hosts/hearth-ui/apps/mods/src/pages.rs: "Sign in with Nexus"
- [x] For modlists (Wabbajack): LoversLab (Sign in to LoversLab), Google (signed in: who, Sign out), MEGA (email, password, Sign in; Use MEGA anonymously / Stop using it anonymously; Anonymous tag) — hosts/hearth-ui/apps/mods/src/pages.rs: "Use MEGA anonymously"
