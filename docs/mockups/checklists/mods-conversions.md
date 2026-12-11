# Mod Manager: Whole-game conversions (approved Nov 30, 2026; source: hearth-workspace hearth/mockups/2026-11-30-mods-conversions/01-conversions.html)

Mockups: mods-conversions/01-conversions.png
Release: next

The owner, Nov 30, 2026, 00:04: "can we add a section for the Fallout 34 mod that converts fallout 3 and new Vegas to
the fallout 4 engine and can we add tale of 2 wastelands as well"; on the board (00:15): "Looks good". Fallout 34's
installer is hosted on hearth-os's `mods-fallout34` release with Cobalt's permission (the owner, 00:30); keeping it
up to date is ours (each new version from Cobalt's Discord goes on that release and moves conv.rs's pin). Ships as a
Hearth Store update of the Mod Manager (`hearth-mods`), with Hearth's TTW installer next to it. CI picture:
mods-12-conversions.

## The window
- [x] The side: "Whole-game conversions" between Find mods and Downloads, with how many are running (blue) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/main.rs: "(Page::Conversions, \"Whole-game conversions\"),"
- [x] Your games in the side (Fallout 3, New Vegas, Fallout 4 among them) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/main.rs: "k::cap(&p, \"Your games\")"
- [x] Title bar line "· Whole-game conversions" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/main.rs: "Page::Conversions => \"· Whole-game conversions\".into(),"
- [x] The credit: "Mod Manager · Tale of Two Wastelands · Fallout 34 (Fallout 3 and New Vegas in Fallout 4)" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/main.rs: "Page::Conversions => \"Tale of Two Wastelands · Fallout 34 (Fallout 3 and New Vegas in Fallout 4)\","

## The head
- [x] "Whole-game conversions" and "One Fallout played inside another · Hearth checks you own the games, gets what it can, runs the long part, and gives you one ▶ Play" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "One Fallout played inside another · Hearth checks you own the games, gets what it can, runs the long part, and gives you one ▶ Play"
- [x] The tag "FALLOUT 3 · NEW VEGAS · FALLOUT 4 FOUND" (from the games really found) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "format!(\"{} found\", v.join(\" · \"))"

## Tale of Two Wastelands
- [x] Its picture with its state ("READY TO INSTALL"; converting, paused, installed, stopped, needs N things) and its name (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "_ if ready => (\"READY TO INSTALL\".into(), Tag::Ok),"
- [x] "Fallout 3 and New Vegas as one game in New Vegas: walk from the Capital Wasteland to the Mojave, one character, every DLC. TTW team · free" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "(\": walk from the Capital Wasteland to the Mojave, one character, every DLC. \", 0), (\"TTW team · free\", 1)"
- [x] WHAT IT NEEDS: Fallout 3 Game of the Year Edition · Steam · all 5 DLC, with where it is (its DLC really checked) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "const FO3_DLC: &[&str] = &[\"Anchorage.esm\", \"ThePitt.esm\", \"BrokenSteel.esm\", \"PointLookout.esm\", \"Zeta.esm\"];"
- [x] Fallout: New Vegas · Steam · all 6 DLC, with where it is (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\" · all 6 DLC\".to_string()"
- [x] Both started once (their first-run settings made: Proton's My Games inis) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "text: \"Both started once\".into()"
- [x] ! The TTW file (.mpi) · from mod.pub with a free account, with "Get it" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\" · from mod.pub with a free account\".into()"
- [x] 22 GB free on the drive · makes about 18 GB (really measured) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\" · makes about 18 GB\".into()"
- [x] HOW HEARTH DOES IT 1: "Get it" opens mod.pub in Hearth Browser; you press Download and Hearth catches the file (Hearth Browser's download folders watched) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "hearth_gaming::guided::browser_download_dirs()"
- [x] 2: Hearth's own Linux installer builds TTW from your two games (no Proton, about 1 hour) (SulfurNitride's ttw_linux_installer, GPL-3, built from its pinned commit with the Mod Manager's Store part) (needs testing on a device) — .github/scripts/ttw-installer-build.sh: "COMMIT=5271bfe7bff952404f1a106c0ac83419b56d7d9b"
- [x] 3: A new New Vegas setup "Tale of Two Wastelands" with its own mods and saves; your plain New Vegas stays as it is (an instance of its own, not tied to New Vegas's) (needs testing on a device) — hosts/hearth-gaming/src/organizer/mod.rs: "pub fn create_separate(ctx: &Ctx, game: &GameEntry, kind: Option<&str>, title: &str)"
- [x] "Install Tale of Two Wastelands" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"Install Tale of Two Wastelands\""
- [x] "+ Viva New Vegas on top" (its Wabbajack list from Modlists & collections) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"+ Viva New Vegas on top\""

## Fallout 34
- [x] Its picture with "CONVERTING · 58%" (the real progress) and its name, outlined while it runs (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"running\" => (format!(\"CONVERTING · {}%\""
- [x] "Fallout 3 and New Vegas rebuilt in Fallout 4: the Capital Wasteland and the Mojave reached from the Red Rocket near Sanctuary. by Cobalt · free · co-op with Fallout 34 Online" (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "(\"by Cobalt · free · co-op with Fallout 34 Online\", 1)"
- [x] WHAT IT NEEDS: Fallout 3 GOTY, New Vegas and Fallout 4, all DLC, each in its own folder · Steam (with Fallout 4's version checked against 1.10.984, and TTW in New Vegas's own Data caught) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"Fallout 3 GOTY, New Vegas and Fallout 4, all DLC, each in its own folder\""
- [x] Fallout 4 Script Extender (F4SE) and its Address Library · put in by Hearth (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"put in by Hearth\".into()"
- [x] 15 required mods across the three games · from Nexus Mods · 15 of 15 (each really looked for, in the game or its mods that are on) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "format!(\"{} required mods across the three games\", nexus.len())"
- [x] The Fallout 34 installer (hosted by Hearth with Cobalt's permission, fetched by itself and checked by SHA-256; the board's "dropped in" from Discord is no longer needed) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "pub const F34_SHA256: &str = \"2c0965115beb1e5e48d6f2a0c60cbc8bf49eac825e70cb422886071654e9404b\";"
- [x] The chips: Buffout 4, F4SE, Address Library, FallUI Inventory, MCM, Extended Dialogue, High FPS Physics Fix, LevelUpMenuEx, Backpacks, SSR Fixes, ILO (NV), MIM (NV), ATMOS (FO3), DC Interiors, Street Lights, ReShade (green when there; a missing one opens its page) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "chip: \"Street Lights\""
- [x] CONVERTING 1: Required mods into each game (the three games' mods laid over them) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "j.step(1, \"Required mods into each game\");"
- [x] 2: Fallout 34's installer started in Fallout 4's Proton folder (its silent mode, under Proton in Fallout 4's own prefix) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "arg(\"--silent\")"
- [x] 3: Converting the Mojave's worldspace · step 3 of 5, its bar, about 1 h 05 min left · the PC won't sleep · close your games: it needs the memory (systemd-inhibit) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "the PC won't sleep · close your games: it needs the memory"
- [x] 4: Bug-fix patch and Community Patches (Nexus 111001) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "(\"(Nexus 111001)\", 1)"
- [x] 5: In-game: Pip-Boy colour Green (FallUI), map opacity in MCM · Hearth shows how (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "In-game: Pip-Boy colour Green (FallUI), map opacity in MCM"
- [x] Pause, Stop and undo (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "pub fn stop_and_undo(id: &str) -> Result<String, String> {"
- [x] + Fallout 34 Online (co-op) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"+ Fallout 34 Online (co-op)\""

## The right side
- [x] Your conversions: Tale of Two Wastelands (not installed yet, Install), Fallout 34 (converting · 58%, 58%) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"not installed yet\".into()"
- [x] When it's done: ▶ Play starts it with its script extender, from here, Hearth Games and Steam's Game Mode (Fallout 34 plays its own profile and puts yours back) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "pub fn play_cli(args: &[String]) -> Option<i32> {"
- [x] + Add to Steam as its own game, with its art (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "pub fn add_to_steam(id: &'static str) -> Result<String, String> {"
- [x] ⟲ Your plain Fallout 3, New Vegas and Fallout 4 still play as before; their saves are kept apart (local saves in their own profile and instance) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "\"--local-saves\", \"on\""
- [x] ⇩ Updates to TTW or Fallout 34 show in Updates & going back; nothing updates by itself (needs testing on a device) — hosts/hearth-ui/apps/mods/src/pages.rs: "for u in crate::conv::updates()"
- [x] On a handheld: converting takes 2–4 hours on Fallout 34. Hearth can do it on your Nvidia PC and send the result to the Legion (Send it to a device, once converted) (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "converting takes 2–4 hours on Fallout 34. Hearth can do it on your {big} and send the result to {small}."
- [x] The games' files are never shared or downloaded: both conversions are built from your own copies (needs testing on a device) — hosts/hearth-ui/apps/mods/src/conv.rs: "The games' files are never shared or downloaded: both conversions are built from your own copies."
