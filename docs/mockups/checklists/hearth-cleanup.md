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

- [ ] CL mark, Hearth Cleanup, the page's subtitle, Overview / Clean up / Big and old files / Settings tabs (the page's own picked), – ▢ ✕
- [ ] The credit at the bottom right of each board

## Board 1 (01-overview): Overview

### Drives (left)
- [ ] DRIVES: each drive with its name, kind, a fill bar (red when low), "free of" sizes; the picked one marked (This PC, Games, USB · BACKUP)
- [ ] LAST CLEANED: when, by itself or not, how much, "went to the Trash first; emptied N days later"
- [ ] NEVER TOUCHED: saves, settings and their backups, your own files unless you pick them, the Hearth OS version in the boot menu

### Middle
- [ ] "This PC is 88% full" with a LOW tag; "Clean up 46.8 GB safely" (opens the Clean up list)
- [ ] "Only things that are made again by themselves or that you no longer use. You see the list first."
- [ ] The blocks: what fills the drive, sized by space, each with its name, size and parts (Games by store, Your files by folder, AI models, Apps, Caches "can go", Hearth OS "this and the last version", Proton and Wine with what removed games left, Trash "can go", Other)
- [ ] Four totals: caches that rebuild themselves, left behind by removed apps and games, copies of the same file, big files not opened in a year

### Right
- [ ] What filled up lately: the biggest changes in the last 7 days with their marks and sizes, "In the last 7 days · N GB more used"
- [ ] AT THIS RATE: when the drive fills up; "Hearth tells you a week before, and again at 95%"
- [ ] IDEAS: Move N games to another drive (frees, its free space, Move them); old recordings to a backup drive or Hearth Storage (Choose)

## Board 2 (02-clean-up): Clean up

- [ ] "N GB can go", "Picked: N GB of N GB", Clean up N GB
- [ ] Caches that rebuild themselves (SAFE, ticked): shader caches of games not played in 60 days, Steam's download leftovers, app caches, Debian's downloaded packages, unused Flatpak runtimes, picture thumbnails, system logs older than 2 weeks (kept for Send logs till then), each with its size
- [ ] The Trash: its files, the oldest's date, Look inside
- [ ] Left behind by removed apps and games (CHECK, partly ticked): a prefix with saves not ticked with Keep the saves; prefixes with no saves ticked; a removed Store app's data not ticked; old Store app versions kept as a fallback (each app keeps the last one)
- [ ] Bigger things you decide on (never picked by itself): Docker images not used in 90 days, Ollama models not used in 60 days, Bottles snapshots older than 30 days; "these can't be made again without downloading them"
- [ ] Tick boxes on every row and group (a group's box shows part-ticked)
- [ ] HOW IT CLEANS: your things to the Trash first for 7 days, caches removed at once; saves inside a prefix offered to keep; nothing an open app or running game uses; system parts through hearth-admin with the admin password
- [ ] NEVER: the Hearth OS version to go back to, saves, settings and .bak copies, Steam's own files, your folders' files you didn't pick, a Store part's built-in copy
- [ ] LAST TIME: date and size freed, what's still in the Trash and until when, Put them back

## Board 3 (03-big-and-old): Big and old files

- [ ] Not opened in a year / Biggest / Downloads
- [ ] The table: tick, file, where, size, last opened, and Show or Move to a drive / Hearth Storage
- [ ] "Picked N GB · goes to the Trash for 7 days", Move picked…, Put picked in the Trash
- [ ] Copies of the same file: total, "Same bytes, checked byte for byte. One copy is always kept."; each set with its copies, which is kept, which go, what it frees; big model files linked instead of removed
- [ ] CLEAN UP BY ITSELF: Clean caches and the Trash (switch), How often (Weekly / When space runs low), Low means less than (10 / 15 / 20%), Empty the Trash after (7 days / 30 days / Never), Never while a game runs; what it never picks by itself
- [ ] ALSO IN: Game Mode › Quick settings › Storage (Clean up), Settings › Storage (Open Hearth Cleanup), the low space notice (Clean up N GB)
- [ ] LEAVE OUT: folders left out with ✕, ＋ Leave a folder out
- [ ] Settings kept with the safe writers (docs/SETTINGS-PERSISTENCE.md)

## Board 4 (04-controller): the controller view

- [ ] Switches to the controller view by itself when a controller is used, and back with the mouse or touch; "A controller was found: Hearth Cleanup switched to its controller view · the mouse or touch switches back"
- [ ] The header: the mark, Hearth Cleanup, the device, its drive and how full; LB / RB and the pages
- [ ] The list as big rows with switches, grouped with their totals; the picked row marked
- [ ] Picked: the size, how full before and after, Clean up (Y)
- [ ] This drive: its fill and an idea (move games to the microSD card)
- [ ] Never touched (saves and settings, the Hearth OS to go back to, your files unless picked, never while a game runs)
- [ ] The button row: A On / off, B Back, X Look inside, Y Clean up, LB RB Pages
- [ ] Works in Game Mode too
