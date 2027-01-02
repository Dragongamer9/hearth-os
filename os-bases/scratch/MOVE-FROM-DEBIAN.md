# Moving a PC from Hearth OS on Debian to this one

The engine is `hearth-move` (`init/src/moving.rs`, `home.rs`, `btrfs.rs`). Its pages are the ones the owner said yes to on Dec 26, 2026
(`docs/mockups/move-from-debian`; below, "The pages"). It has never been on a real PC and is offered to nobody. What was tried, and how it went, is in
"What was tried" below; what isn't there isn't tried.

| Command | Where | What |
| --- | --- | --- |
| `look` | the stick, or Debian | what's there, what comes along, what doesn't, what's in the way. Changes nothing (`--read-all` also reads the whole drive) |
| `run` | the stick | makes room, puts this Hearth beside Debian, and has the PC start it once |
| `keep`, `back` | this Hearth | which of the two starts first from now on; `back` also says what was changed and what stays here |
| `changed`, `restore PERSON/FILE` | either | every file in people's folders that isn't what it was before; one of them back as it was, the newer kept beside it |
| `undo` | the stick, or Debian | takes this Hearth out and gives Debian its room back |
| `clear --for-good` | this Hearth, once it was kept and is first | Hearth OS on Debian is taken off for good: its start-up files and lines, its kernels, its system and apps, and how the files were before. People's folders stay on that partition. Without `--for-good` it only says whether it can be done |
| `status` | this Hearth | is another Hearth beside it, and which starts first, as the PC's own list says now |

How far a move got is never written down and believed: it's read from the drive each time, so `run` goes on after a power cut and `undo` works from
anywhere.

The rule: **the PC can always start the Hearth it has now**, and nobody's files are copied, moved or converted until they say the old
one can go. So the new system goes *beside* the old one on the same drive, both use the same home folder where it lies, and going back
is picking the old one. Nothing here happens by itself or with an update: a person asks for it.

## What's on a Hearth OS (Debian) PC today (`os/live/src/hearth-install`)

| Partition | What | In the move |
| --- | --- | --- |
| EFI System, 600 MB | Debian's start programs | not touched: Hearth makes its own (`HEARTH-ESP`) |
| boot, 2 GB, ext4 | Debian's kernels | not touched |
| hearth, the rest, btrfs | `root` (the system, its versions, `/var`, `/etc`) and `home` (yours: files, settings, Store apps, Steam and its games) | made smaller, `home` used by both |

Hearth OS is found by what's on the drive, not only by those names: the first one was put on by Fedora's installer, which names its partitions otherwise
(`olds` in `moving.rs`; the owner's laptop was offered only "erase it all" because of that, Dec 31, 2026).

## The steps

1. **A look first, which changes nothing.** Is there room (the installer needs 28 GiB in one piece today; with `home` staying where it is, less would do)? Is every part of the PC
   supported (`devices/coverage.py`, from the PC itself)? Is btrfs healthy (a scrub)? Is Secure Boot off? What won't come along (below)? It ends in
   a page that says all of it in plain words. Anything wrong: it stops here.
2. **Tried from the USB stick** on that very PC, without installing: screen, sound, Wi-Fi, controller, sleep. This is the step that finds
   what no virtual PC can.
3. **A snapshot of `home`**, read-only (btrfs: at once, no extra room until things change). It stays until step 7.
4. **Room.** The btrfs partition is made smaller from its end, while it's in use or from the stick (`docs/MOVE-AND-GROW.md` has the ways and
   what can go wrong; the installer's "beside another Linux" already does this for the Debian edition). The file system first, then the partition: a
   power cut in between leaves a partition that's too big, which is harmless.
5. **The new system beside it** in the free space: what `hearth-install` does today (`beside`: tested to leave every other partition byte
   for byte alone, also when the power goes), with three things it doesn't have yet:
   - `HEARTH-DATA` is small (system things only), and `/home` is Debian's `home` subvolume, opened by its UUID (btrfs is built into the kernel).
     When it can't be opened, Hearth starts to the sign-in and says so, never with an empty home that looks like lost files.
   - The person comes from Debian's account files: the same name, number (1000), groups and password hash. Homes are `/var/home/NAME` there and `/home/NAME`
     here: a link `/var/home` → `/home` keeps every path that's written down somewhere working (Steam's libraries, Flatpak, shortcuts).
   - Brought over once, only read from the old system: Wi-Fi networks, Bluetooth pairings, printers, the PC's name, time zone, keyboard, how
     signing in goes, `/var/lib/flatpak` and drive letters. The list is short and named, so nothing else sneaks in.
6. **One try.** The firmware is told to start the new one *once* (BootNext); its list keeps Debian first. Only when Hearth is on the screen and
   the person presses "Keep using this one" does the new one go first. No answer, no picture, a crash, the power off: the next start is
   Debian. Firmware that can't do BootNext: the person picks it in the PC's own start menu, and Debian stays first until they press it.
7. **Living with both, for as long as they like.** Each start menu lists the other. "Remove the old system" is a button, never a timer: it takes out
   Debian's partitions, keeps `home`, and gives the room back. Until it's pressed, going back is one choice in a menu.

## Without a stick

`hearth-move` on Hearth OS (`init/src/moving/memory.rs`), asked by the app "Update to Brackhorn" (`move-app/`, its root part `init/src/moving/desk.rs`):

1. `get`: the newest Brackhorn in the Store's signed list that has a `start.efi` (made with the system, `publish/make.sh`, WITH_START=1), into `/var/lib/brackhorn-setup`.
2. `ready`: start.efi and a note of where the system is go on Debian's start-up partition, and BootNext asks for it **once**. Debian's own line is made sure of first.
3. That start (`step/`) makes the stick again in memory, checks the system by the number inside start.efi, closes the drive, and starts the stick's own system from a drive
   in memory (`hearth.step=1`). The installer's screen then runs `hearth-move step`, which is `run`, writes down how it went, and restarts.
4. `brackhorn-after.service` on Debian looks how it went (`after`): for the app, and the setup's files are taken out again.

It needs as much memory as the system is big and 1.8 GB. Tried in `tests.d/98` (a damaged download, too little memory, the power cut three times) and `99` (its own screen, nobody touching it).

## Going back, and what can differ then

- Files, games and saves are the same ones: nothing to bring back.
- **Settings**: both write the same files in the home folder. Hearth's own apps must read each other's (one source: the same app versions, and red flag 9's
  "never save over what you can't read"). An app here never writes a format the Debian edition's newest version can't read while both are there. If something did
  go wrong, the snapshot of step 3 can give back the settings folders alone, without touching newer documents.
- Saved passwords: the same GNOME Keyring files in both. An older version may refuse a newer file: to be tested both ways before anything else.

## What doesn't come along, and has to be said in step 1

- `.deb` packages and everything unlocked into Debian's system (this one has no packages); programs from a Debian box.
- What this system hasn't got. The look reads that from the system itself, never from a list made by hand (`what_stays` in `moving.rs`): Decky (its
  plugins are in the shared home, so they're simply there once Decky Loader is), fingerprints (put in again), and the Hearth Store's apps this
  Hearth doesn't come with, counted and by name. For the rest see README, "Not here yet".
- Fortnite (its anti-cheat wants a kernel it knows). Secure Boot stays off until the README's part on it is done.
- What a home server kept in Debian's `/var` (containers, shared folders): its own plan, or the PC stays on Debian.

## People's files, with two systems using them

Both systems use the same folders. Until "Keep using this one", Debian has to be able to open everything this one wrote. Risk by risk:

| What | Done about it |
| --- | --- |
| Hearth's apps from the Store (`.local/share/hearth/parts`) | each system has its own, laid over the other's (`home.rs`, `OWN`) |
| Hearth Browser's profile | a Firefox refuses a profile a newer Firefox used. This Hearth goes on with a copy of its own from its first start (`COPIED`); Debian's is never written to. What's done in the browser here isn't on Debian, and `back` says so |
| The drives' letters | one file, the same form in both |
| Steam | one Steam for both, where it is: Debian keeps it in `~/.steam/debian-installation`, and `hearth-steam` and the Store go by the same links Debian does, so Get never makes a second one beside it (Debian would use that one too, without the games). The menu entry Debian's Steam writes starts `/usr/games/steam`; that's `hearth-steam` here |
| Everything else (settings, keyring, Flatpak's data) | shared. The folders as they were are kept (a snapshot, until `undo`), `changed` names what's different, `restore` puts one back |

An app from Flathub that's updated here may use its data in a newer form than Debian's copy of the app reads. So the apps that came along keep the
version they have until somebody has chosen "keep" (`hold` in `moving.rs`); after that they update as always. Holding them needs no
internet (the Store's Library says how many wait, and Choose opens the page where that's done); if Flatpak doesn't answer in 30 seconds the move says so and goes on, and `status` lists only what's really held. Not solved: an app that's got here and
not on Debian, or one updated after "keep" and used on Debian again later.

## What was tried

All in virtual PCs, none on a real one.

| What | How | Result |
| --- | --- | --- |
| Beside a made-up Hearth OS on Debian and back three times | `tests.d/79` | every file the same each time; Debian starts after every step; nothing left on the drive; a home server, a sleeping Debian and a full drive refused with nothing written |
| Beside the released Hearth OS on Debian and back three times | `install/real-debian.sh` | files, settings, passwords, network and a Flatpak app the same in both, each time; the app waits with its update until "keep" |
| The power going at 24 moments of the move | `tests.d/82` | Debian's drive readable and every file the same each time; eight of those drives really started, then the move finished or undone; both copies of the partition table right after an undo (`sgdisk -v` and byte for byte) |
| The power going at any write to the start-up partition: installing, a new system and back, Recovery | `tests.d/85` | no drive that couldn't start |
| The new Hearth signed in to and used, then Debian again | `install/after-session.sh` | the table below |

What the new Hearth writes in a person's folder, and whether Debian minds. Every file it changes is judged by the test on Debian (`install/test/still-opens.py`); one
nobody has explained fails it.

| File | Who writes it | On Debian afterwards |
| --- | --- | --- |
| The keyring (`keyrings/login.keyring`, and its copy) | both systems, one file | the password from before the move, the one added in the new Hearth and one added on Debian since are all there |
| Hearth Link's key (`link/identity.key`) | whichever system first runs Hearth Link; a key that's there is never replaced (`hosts/hearth-link/src/state.rs`) | the same key, so paired devices stay paired |
| Settings (JSON, ini) | Hearth's apps and Mantel, the same code on both | read, nothing gone |
| The theme (colours, window pictures) | Mantel, when it starts | the same files Debian's Mantel makes |
| Add-ons to Hearth's own services (`systemd/user/*.d/hearth-store.conf`) | Mantel (`hearth-store-units`, `hearth-search`) | they start helpers that are in Debian's Mantel too; the ones for services an older Debian doesn't have are read by nothing there |
| Default apps, the Store's launcher | the Hearth Store | the apps they name are there |
| Terminal's, Text's and Welcome's web view | WebKit | Debian's own apps open with it |
| "Welcome was shown" | Welcome | Debian doesn't show it again |
| Empty lock files, sound's cookie, a timer's date | the settings code, the sound programs, this Hearth's timers | nothing to mind |
| The browser's profile | nobody: this Hearth uses its own copy | untouched |

| A home server (in a test only: the move says no to one until every row of `apps/HOME-SERVER.md` was tried) | `tests.d/86` | a shared folder opens with the password from before; people who only share keep their numbers; Debian's files the same; undone |
| Vaultwarden, with a vault it made before the move | `tests.d/87` | got again by itself after signing in; it answers with the account from before, from this Hearth's own copy; open to nobody new |
| Nextcloud (SQLite) and Immich (PostgreSQL), each with an account and a file from before | `tests.d/91` | got again by themselves after signing in; each answers the account from before with its file, from this Hearth's own copy |
| The look on the stick, by hand: put beside with a pretend controller, taken out with a pretend finger | `tests.d/90` | both Hearths start as the page says; partitions and files as before |
| The PC's start-up list changed, wiped, or only Debian's line gone | `tests.d/94` | Debian starts until "keep"; after it something of Hearth's always does |
| Jellyfin, with an account and a film in its library from before | `tests.d/92` | it starts with the PC, before anybody signs in and without getting anything again; the account sees the film and it plays |
| "Keep using this one", "Restart and try again", "Start the Hearth from before", with a pretend controller and finger | `tests.d/89` | each does it, without a password; anything more of `hearth-move` asks for one |
| "Go back" on the card | `tests.d/87`, `92` | the same virtual PC restarts into Debian |

## The pages

| Page | Where it is | Tried |
|---|---|---|
| The stick's start menu, with the line that repairs | `boot/src/main.rs` | `tests.d/88`, a virtual PC with Windows |
| The look before anything changes, and taking it out again | the installer, `install/app/src/{look,pages}.rs` | `tests.d/90`, with a pretend controller and finger |
| Keep using this one, or go back | Mantel after signing in, `MoveCards.qml`; both Settings › Updates | `hosts/linux/test/move-cards`, `tests.d/89` |
| Finish moving your home server | the same card, `finish.rs`'s `lines`; both Settings › Home server | `hosts/linux/test/move-cards`, `tests.d/87` |
| Your files can't be opened | instead of the sign-in, `session/files-missing` | `hosts/linux/test/move-cards`, `tests.d/89` |
| Hearth Recovery | `os/recovery/src/ui/Board.qml` | `hosts/linux/test/recovery-ui/board.sh`; by hand from the start menu, `tests.d/93` |

Which Hearth starts first needs no password (`session/49-hearth-move.rules`): the PC's own start menu does the same without one. Everything else of `hearth-move` asks.

## The PC's own start-up list

- No line that's there is touched, and none is moved. This Hearth's goes last; the one start after the move is asked for with BootNext.
- Hearth OS on Debian has to have a line of its own, switched on and in the order, before this Hearth can start even once (`make_sure_of` in `init/src/moving.rs`).
  Debian's installer makes one. Some firmware forgets it and starts the drive by a line it made up, which it may throw away and put behind the network's.
  Then one is made: "Hearth OS (Debian)", behind installed systems and USB sticks that already went first, before what else the firmware made up.
- Every start of this Hearth looks again (`services/move-list.service`), and so do "Keep using this one" and "Go back".
- With everything forgotten (a battery, a BIOS update) the firmware starts `\EFI\BOOT\BOOTX64.EFI` of the drive's first start-up partition, which is Debian's, also
  after "keep". "Keep using this one" puts this Hearth's line in again.
- Taking this Hearth out leaves the line that was made for Debian: without it the PC could be where it was, with no line that lasts.
- `hearth-move list` says the list in words. `tests.d/94` changes and wipes it in a virtual PC.

## A home server

- Outside people's folders (`init/src/server.rs`): Samba with its passwords, the people who only share, settings, backups' passwords, Tailscale's name for the PC, Jellyfin,
  AI models: copied into this Hearth, with their owners and rights. Debian's are only read. The game cache isn't copied.
- What the server apps keep in a person's folder (`SERVER_DATA` in `init/src/home.rs`): databases, and two systems may not share one. This Hearth has a copy of
  its own, made during the move, when nothing runs, on the same file system (the blocks are shared, so it takes little room). It stays this Hearth's own after
  "keep" too. Going back says that what was saved here stays here. If the copy can't be opened, those folders are empty and can't be written to.
- When such a folder is really on another drive (a link), the move says no: there's no copy to make there.
- Other drives: their places come along when they're written down by the drive's own number, and are named and left out when it's by order (/dev/sdb1). UrBackup's
  backups can be on such a drive; both systems then write there, and the look says so.
- What's left after the move this Hearth does by itself (`init/src/finish.rs`, `services/server-finish.service`): AI sharing's firewall rule and the server rules
  first, then the switches from the person's settings, then the programs from the Hearth Store that were used (Tailscale, Podman, Syncthing, restic, rclone), and
  after somebody has signed in the images of the servers in containers. The yes to the move is the yes for this; the look says so before it (`serverStarts`).
  Without internet it tries every minute, after half an hour every ten. `hearth-move finish --state` says how far each part is ("On" when it answers or runs right
  now, and how much of a download is on the drive); the card after signing in and Settings show it.
- It opens nothing to the network that wasn't open on Debian (`no_wider`): that's compared with what Debian's helper had really made, not with the settings. With a
  firewall added to Debian the switches wait for a person. What somebody changes in Settings here isn't narrowed again. A server that was there but off stays off.
- Some server apps are got in their newest version, so an app here can be newer than Debian's. Debian's data isn't touched by that.
- Not tried after a move: Home Assistant and the other server apps, the AI models, the DNS and game cache, server rules, Tailscale signed in.

Not tried: a real PC; firmware that forgets or reorders its list; a drive with read errors; most servers in containers (below); a game really played in Steam (nobody signs in to it in the tests: `install/steam-both.sh` opens the real Steam up to its
sign-in on Debian, here and on Debian again, with a pretend game, its Proton folder and saves compared each time).

## The owner's to decide

- When this is offered, and on which PC first.
- "Put Brackhorn beside it anyway" on a home server (`2c-home-server-anyway-undecided.png`): built, on the owner's word of Jan 1, 2027. The plan has to say `"homeServer": "anyway"`; without it a home server is left as it is.
- Whether the new system may have fewer things than Debian has on that PC, or waits until the "Not here yet" list is empty.
- How long the old system stays by default (the plan: until the person removes it).
