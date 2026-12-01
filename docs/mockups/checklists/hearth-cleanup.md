# Hearth Cleanup (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-hearth-cleanup)

Mockups: hearth-cleanup/01-overview.png, hearth-cleanup/02-clean-up.png, hearth-cleanup/03-big-and-old.png, hearth-cleanup/04-controller.png
Release: next

The owner, Dec 1: "Need to make another app for hearth that helps clean up and free up space on the PC", then "Looks
good, Remember to make sure they have a handheld version as well it can switch to if it detects a controller" and
"thoes mockups look good do it". A new Hearth Store app people Get (never built in, red flag 15), main and test
channels from the Store (red flag 13). Settings › Storage keeps cleaning up games (docs/STORAGE.md); this is the whole
PC. Never touched: the Hearth OS version you can go back to, saves, settings and their .bak, Steam's own files, a
Store part's built-in copy, your own files unless you pick them. The boards' top bar and wallpaper are the desktop's.

## Every board

- [x] CL mark, Hearth Cleanup, the page's subtitle, Overview / Clean up / Big and old files / Settings tabs (the page's own picked), – ▢ ✕ (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "letters: \"CL\","
- [x] The credit at the bottom right of each board (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"see what's filling every drive and free space safely · a Hearth Store app\""

## Board 1 (01-overview): Overview

### Drives (left)
- [x] DRIVES: each drive with its name, kind, a fill bar (red when low), "free of" sizes; the picked one marked (This PC, Games, USB · BACKUP) (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "format!(\"{} free of {}\", gb(d.free), gb(d.total))"
- [x] LAST CLEANED: when, by itself or not, how much, "went to the Trash first; emptied N days later" (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::cap::<Msg>(&p, \"Drives\")"
- [x] NEVER TOUCHED: saves, settings and their backups, your own files unless you pick them, the Hearth OS version in the boot menu (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "cap(&p, \"Never touched\")"

### Middle
- [x] "This PC is 88% full" with a LOW tag; "Clean up 46.8 GB safely" (opens the Clean up list) (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "format!(\"{} is {}% full\", d.name, d.pct())"
- [x] "Only things that are made again by themselves or that you no longer use. You see the list first." (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"Only things that are made again by themselves or that you no longer use. You see the list first.\""
- [x] The blocks: what fills the drive, sized by space, each with its name, size and parts (Games by store, Your files by folder, AI models, Apps, Caches "can go", Hearth OS "this and the last version", Proton and Wine with what removed games left, Trash "can go", Other) (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "fn blocks_map(a: &App)"
- [x] Four totals: caches that rebuild themselves, left behind by removed apps and games, copies of the same file, big files not opened in a year (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"Big files not opened in a year\", s.big"

### Right
- [x] What filled up lately: the biggest changes in the last 7 days with their marks and sizes, "In the last 7 days · N GB more used" (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::h2::<Msg>(&p, \"What filled up lately\")"
- [x] AT THIS RATE: when the drive fills up; "Hearth tells you a week before, and again at 95%" (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "Hearth tells you a week before, and again at 95%."
- [x] IDEAS: Move N games to another drive (frees, its free space, Move them); old recordings to a backup drive or Hearth Storage (Choose) (CI picture cleanup-1-overview; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "if idea.what.starts_with(\"games:\") { \"Move them\" } else { \"Choose\" }"

## Board 2 (02-clean-up): Clean up

- [x] "N GB can go", "Picked: N GB of N GB", Clean up N GB (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "format!(\"Picked: {} of {}\", gb(picked), gb(a.all_size()))"
- [x] Caches that rebuild themselves (SAFE, ticked): shader caches of games not played in 60 days, Steam's download leftovers, app caches, Debian's downloaded packages, unused Flatpak runtimes, picture thumbnails, system logs older than 2 weeks (kept for Send logs till then), each with its size (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/scan.rs: "\"Shader caches of games you haven't played in 60 days\""
- [x] The Trash: its files, the oldest's date, Look inside (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::chip(&p, \"Look inside\", Ch::Plain, Sz::Sm, Some(Msg::LookInside))"
- [x] Left behind by removed apps and games (CHECK, partly ticked): a prefix with saves not ticked with Keep the saves; prefixes with no saves ticked; a removed Store app's data not ticked; old Store app versions kept as a fallback (each app keeps the last one) (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::chip(&p, \"Keep the saves\", Ch::Plain, Sz::Sm, Some(Msg::KeepSaves(it.id.clone())))"
- [x] Bigger things you decide on (never picked by itself): Docker images not used in 90 days, Ollama models not used in 60 days, Bottles snapshots older than 30 days; "these can't be made again without downloading them" (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"Never picked by itself: these can't be made again without downloading them.\""
- [x] Tick boxes on every row and group (a group's box shows part-ticked) (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "fn tickbox<'a>(p: &Pal, state: u8, m: Msg)"
- [x] HOW IT CLEANS: your things to the Trash first for 7 days, caches removed at once; saves inside a prefix offered to keep; nothing an open app or running game uses; system parts through hearth-admin with the admin password (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::h2::<Msg>(&p, \"How it cleans\")"
- [x] NEVER: the Hearth OS version to go back to, saves, settings and .bak copies, Steam's own files, your folders' files you didn't pick, a Store part's built-in copy (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "cap(&p, \"Never\")"
- [x] LAST TIME: date and size freed, what's still in the Trash and until when, Put them back (CI picture cleanup-2-clean-up; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::chip(&p, \"Put them back\", Ch::Plain, Sz::Sm, (!l.trashed.is_empty()).then_some(Msg::PutBack))"

## Board 3 (03-big-and-old): Big and old files

- [x] Not opened in a year / Biggest / Downloads (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "(\"Not opened in a year\".into(), a.big_tab == 0, Msg::BigTab(0))"
- [x] The table: tick, file, where, size, last opened, and Show or Move to a drive / Hearth Storage (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "hdr(\"Last opened\", Length::FillPortion(1))"
- [x] "Picked N GB · goes to the Trash for 7 days", Move picked…, Put picked in the Trash (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::chip(&p, \"Put picked in the Trash\", Ch::Acc, Sz::Md, (picked > 0).then_some(Msg::TrashPicked))"
- [x] Copies of the same file: total, "Same bytes, checked byte for byte. One copy is always kept."; each set with its copies, which is kept, which go, what it frees; big model files linked instead of removed (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"Same bytes, checked byte for byte. One copy is always kept.\""
- [x] CLEAN UP BY ITSELF: Clean caches and the Trash (switch), How often (Weekly / When space runs low), Low means less than (10 / 15 / 20%), Empty the Trash after (7 days / 30 days / Never), Never while a game runs; what it never picks by itself (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "k::kv(&p, \"Empty the Trash after\""
- [x] ALSO IN: Game Mode › Quick settings › Storage (Clean up), Settings › Storage (Open Hearth Cleanup), the low space notice (Clean up N GB) (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "(\"Settings › Storage\", \"Open Hearth Cleanup\".to_string())"
- [x] LEAVE OUT: folders left out with ✕, ＋ Leave a folder out (CI picture cleanup-3-big-and-old; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"＋ Leave a folder out\""
- [x] Settings kept with the safe writers (docs/SETTINGS-PERSISTENCE.md) (CI picture cleanup.sh "opening it wrote nothing"; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/main.rs: "hearth_oss_kit_a::save_settings(APP, m)"

## Board 4 (04-controller): the controller view

- [x] Switches to the controller view by itself when a controller is used, and back with the mouse or touch; "A controller was found: Hearth Cleanup switched to its controller view · the mouse or touch switches back" (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"A controller was found: Hearth Cleanup switched to its controller view · the mouse or touch switches back\""
- [x] The header: the mark, Hearth Cleanup, the device, its drive and how full; LB / RB and the pages (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "tabs = tabs.push(btn_hint(&p, \"RB\", \"\", false));"
- [x] The list as big rows with switches, grouped with their totals; the picked row marked (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "fn big_row<'a>(p: &Pal, sel: bool"
- [x] Picked: the size, how full before and after, Clean up (Y) (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"{}% full → {}% · caches go now, your things to the Trash for {} days\""
- [x] This drive: its fill and an idea (move games to the microSD card) (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "lbl(&p, \"This drive\")"
- [x] Never touched (saves and settings, the Hearth OS to go back to, your files unless picked, never while a game runs) (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "\"Saves and settings\", \"The Hearth OS you can go back to\""
- [x] The button row: A On / off, B Back, X Look inside, Y Clean up, LB RB Pages (CI picture cleanup-5-controller; needs testing on a device) — hosts/hearth-ui/apps/cleanup/src/view.rs: "(\"X\", \"Look inside\", false), (\"Y\", \"Clean up\", false)"
- [x] Works in Game Mode too (CI picture Hearth Game Mode Quick settings; needs testing on a device) — ui/index.html: "case 'cleanupOpen': return call('storeApp.open',{id:'cleanup'})"
