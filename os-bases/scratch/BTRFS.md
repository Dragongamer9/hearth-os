# Btrfs for your files

**The owner said yes to it for new installs (Dec 26, 2026).** Every start, update and Recovery now knows both kinds; **the installer still makes ext4**
until a system that opens both has been in use, so nobody can go back to one that can't. Then it's one word in `init/src/install.rs` (`"files"` in the
plan; a test asks for it already). An ext4 PC stays ext4, the USB stick is ext4, and a PC that moved from Debian keeps its files where they are.

**What you'd get:** Previous versions of your files, as on Debian; a damaged file is noticed instead of read wrong; files packed as they're written.

## What's built, and what tried it

All of it in virtual PCs. No real PC has run it.

| | How it is | Tried by |
| --- | --- | --- |
| Which kind | looked up at every start from the partition itself; the installer's note (`hearth/files` on the start-up partition) helps when its first block is gone. ext4's repair never runs on a Btrfs, not even with an old ext4's first block whole in front of it | `init/src/held.rs`, `tests.d/87-btrfs-starts.sh` |
| Damage | first block: put right from its copy. One of two copies of its records: nothing noticed, scrub mends it. Its log, or both copies of the newest records: opened to read, everybody signs in with their files, and what's changed is kept in memory. Everything gone: said, nothing written | the same |
| Recovery from the stick | mends the first block and the log (without its log the last seconds before the PC went off are lost, and it says so); newest records gone: files copied off, then factory reset. Never `btrfs check --repair` | the same |
| Older systems | one that knows only ext4 is refused by an update and by Recovery, with nothing changed (`/usr/share/hearth/files-kinds` in each system says what it opens) | the same |
| Power cuts | 80 moments of saving, snapshots, growing and an update, on a drive that loses what it hadn't really written: whole each time, nothing saved was lost | `tests.d/89-btrfs-cuts.sh` |
| Full | made 2 GB smaller than its partition; grows into it at a start or when the desktop warns, made smaller again when there's room (`hearth-update room`, `hearth-diskguard`) | `tests.d/86-btrfs-full.sh`, `tests.d/88-btrfs-days.sh` |
| Previous versions, checking the drive, swap file | Debian's own helpers. Off until you turn them on, and never from the stick | `tests.d/88-btrfs-days.sh`; a moved PC: `tests.d/78-home-elsewhere.sh` |
| Trouble is told | an ordinary notice on the desktop (`SpaceWatch.qml` reads `/run/hearth/files-said`) | not seen on a screen yet |

**Limits, honestly**

- After each save only Btrfs' first block says where the newest seconds are. Damaged just after a power cut, they can't be found: it says so.
- When both copies of its newest records are gone, Linux only reads it, on purpose. ext4 might be repaired there; this needs the copy and the reset.
- A damaged file is noticed and can't be read. Checking the drive says that there is one, not yet which.
- Growing takes two steps: given everything at once on a drive of 50 GB or more, records took all of it and no file fitted (`btrfs.rs`, `grow_when_full`).
- A real drive that says "written" when it isn't can't be shown by a test, and harms Btrfs more than ext4.
- When the drive is low on room, Debian's rule for old snapshots does it (`hearth-storage-helper auto`); not tried here with a full drive that snapshots hold.

**Still to do before the installer makes it:** the installer's, updates' and desktop's other tests once on Btrfs; a power cut while installing; the notice seen
on a screen; Settings' and Files' pages opened on such a PC.

The plan as it was written before, with the reasons, follows. Where it differs, the above is what's there.

---

## The plan

**What doesn't change:** the two system slots, the start-up partition (starting a PC never reads your files' partition before the kernel runs) and the USB
stick (ext4). A Hearth that's already installed on ext4 stays on ext4 and is never converted. Both kinds are opened from then on, for good.

## How the partition would be laid out

`HEARTH-DATA` with one folder of its own (subvolume) each, all opened once at `/data` with `noatime,compress=zstd:1`:

| Subvolume | Snapshots | Why apart |
| --- | --- | --- |
| `home` | yes | Previous versions. Same name and shape as Debian's, so the same helpers find it |
| in each new person's folder: `AppData/Local/Steam`, `AppData/Local/Temp` | no (a snapshot stops at a subvolume inside it) | deleted games and caches held in snapshots are what filled the owner's Legion Go (about 440 GB) |
| `games`, `apps` | no | the same |
| `programdata` (`/var/lib`), `programdata/swap` | no | containers, and the swap file, which Btrfs only takes uncompressed and never in a snapshot |
| `system` | no | update sets, `/etc`'s changes, logs. Going back stays the slots' and sets' work, never a snapshot's |

## Part by part

"Size" is new or changed lines with their tests, estimated from the files as they are.

| Part | What changes | Files | Tests it needs | Size |
| --- | --- | --- | --- | --- |
| **Installer** | Makes Btrfs (`mkfs.btrfs`, its own records kept twice) and the subvolumes; `mke2fs` stays for the stick. No question about it on any page | `init/src/install.rs` (`ext4_options`, `fill`), `init/src/btrfs.rs` (`create` is there, on replace-debian), `parts.d/70-install.sh` | `tests.d/70`, `72`, `75`, `80`; new: the subvolumes, eMMC not told to erase itself, Windows beside it byte for byte the same | 150 |
| **First start, every start** | Looks which kind it is and opens that; today `"ext4"` is written in two places, and a Btrfs one would mean **your files in memory until restart**. Growing: `btrfs::resize`. New people get the two subvolumes; moving a file between subvolumes is a copy, so what moves files in and out of `Temp` is looked at | `init/src/early.rs` (`open_data`, `repair`, `grow_files`), `layout.rs` (`setup`, `person_folders`), `main.rs` | ext4 and Btrfs each: `tests.d/30`, `35`, `70`; new: every start test once on Btrfs; `/etc`'s overlay on Btrfs | 250 |
| **Update** | The code stays: a file is written, flushed, renamed, and the start-up partition changes last. "Is there room" asks Btrfs itself (`btrfs::free`), as the usual answer can promise room that isn't there | `init/src/update.rs`, `layout.rs` (`free_bytes`) | `tests.d/71`, `77` on Btrfs: full, cut, back, removed | 60 |
| **Going back** | A Hearth that knows only ext4 must never be startable on a Btrfs PC. Both slots get the installer's own system, so this holds for a new install; Recovery must refuse to put an older system on one (each system says in a file which kinds it opens) | `init/src/slots.rs`, `update.rs`, `recovery.rs` | new: an older system offered by an update and by an older stick: refused, nothing written | 80 |
| **Repair at a start** | No `e2fsck`. In order: open it (it plays its log back itself); an older root (`rescue=usebackuproot`); open it only to read, with a sentence on the screen and the way to Recovery. **Never** `btrfs check --repair` by itself: it can make things worse | `init/src/early.rs`, `home.rs` (its "nobody signs in to an empty folder" is right here too) | new: damage to one copy of its records, both copies, the first block, the log; each ends in a sign-in with the files, or a plain sentence | 250 |
| **Recovery from the stick** | `mend` for Btrfs: the steps above, then `btrfs rescue zero-log` when only the log is bad (says the last seconds are lost), else files copied off read-only (`rescue=all`), then factory reset. `btrfs` here is built without zstd (`recipes/build.d/svc-btrfs.sh`), so `btrfs restore` couldn't read packed files: build it in | `init/src/recovery.rs` (`mend`, `open`, `summary` say `"ext4"`), `svc-btrfs.sh` | `tests.d/83` once on each kind, plus each damage above | 250 |
| **Drive lock** | Little: `keep.rs` already tells a clean Btrfs from one with a log and opens it without playing it back. A copied drive has the same Btrfs number as its original, and Linux won't open both: said in words | `init/src/keep.rs`, `drives.rs` | `tests.d/73`: Hearth's own Btrfs drive beside the stick, and a copy of a drive | 40 |
| **Power cuts** | `install/powercut.py` tries drives that lose what they hadn't written, for the start-up partition; `movecut.py` (replace-debian) does it for a Btrfs. Joined for `HEARTH-DATA`. Not shown by any test: a real drive that says "written" when it isn't, which harms Btrfs more than ext4 | `install/{powercut,movecut}.py`, `run-disk.sh` | new: cuts while installing, updating, snapshotting, deleting snapshots, growing: `btrfs check` clean, starts, files whole | 200 |
| **Trimming** | Kernel 6.18 trims Btrfs as it goes; the weekly `parity/fstrim.service` stays for the rest. Off for eMMC and SD cards that are slow at it | `early.rs` (options), `parity/fstrim.service` | the weekly trim on Btrfs; the drive image gets smaller after deleting | 20 |
| **A monthly look** (scrub) | Debian's `hearth-scrub`, off from the stick, on battery and while a game runs. It mends Btrfs' own records from the second copy; a damaged file can only be named, and is | `parity/services.list` lines 41–44, `hearth-hwset scrub` | a flipped byte in a file is found and named; one in the records is mended | 60 |
| **Swap file** | `hearth-memory` already asks Btrfs to make its own kind; it needs its subvolume | `hearth-memory` (`make_swapfile`) | made, used, resized, a snapshot of `home` at the same time | 20 |
| **Tests' own drives** | About ten tests make an ext4 `HEARTH-DATA` themselves; one shared helper with the kind as a choice. The desktop and games tests run on Btrfs (what new PCs have), the start and update tests on both | `tests.d/{24,30,32,34,40,41,58,73}*.sh`, `session/{drive,own_drives}.py`, `services/test/person.py` | they are the tests | 200 |

## When the drive is full

The hard part. A full Btrfs can refuse even deleting, and deleting a file that a snapshot holds frees nothing.

1. `hearth-diskguard`'s 2 GB file is the wrong reserve: taking it out may not give Btrfs the kind of room it lacks. Instead the **file system is made 2 GB
   smaller than its partition**; when it's nearly full, the guard (or the start, before the sign-in) lets it grow into that. *Try first: does
   growing work with not one block left? If not, this plan needs another answer before anything else is built.*
2. The oldest snapshots go by themselves when room is low, and it says so (`hearth-storage-helper`, `rp_auto`, is Debian's and does this).
3. Cleanup and Storage say "restore points hold N GB of this", as on Debian. Later, once there's room again, the reserve is taken back.

Files: `os/system_files/usr/libexec/nimbus/{hearth-diskguard,hearth-storage-helper}`, `init/src/{early,btrfs}.rs`. Tests: filled to the last byte with large files, and with
a million tiny ones; then sign in, delete, empty the bin, update, restart; with and without snapshots. About 250 lines.

## Previous versions, and System Restore

- **Previous versions** then work with Debian's own code: `hearth-hwset snapshot` (24 hourly, 14 daily, none under 10 GB free), `hearth-storage-helper`, Settings ›
  Restore points, and Files' Previous versions (they look in `/home/.hearth-snapshots`). To do: the `no` lines in `parity/services.list`, the rights the
  helpers need, `hearth-hwset`'s "Compress files" (it remounts what it finds as home), and checking that `C:` views hide the snapshot folder. On Debian they're off until
  the person turns them on; the same here. No new page. Files on ext4 PCs keep saying there are none, and why. Test: a changed and a deleted file brought
  back from Files, a pinned point kept, the timer off from the stick. About 150 lines.
- **System Restore** doesn't change: it copies small settings files and never used Btrfs. The version still won't go back with it until a system here
  says its number (the owner's). Test: the one there is, on Btrfs.

## A PC that moved from Debian

Its files already are on Btrfs (Debian's `home`, opened by `init/src/home.rs`), and its small `HEARTH-DATA` holds system things only.

- That `HEARTH-DATA` **stays ext4**: nothing in it wants snapshots. The two kinds side by side is what `tests.d/78` and `79` already try.
- Previous versions could come here **first, without any of the table above**: the snapshots Debian made are in the shared folder already. While
  both systems are there only one may make and tidy them: the one the PC starts first. Steam is an ordinary folder in that `home`, so its games are held by
  snapshots exactly as on Debian; it is never rearranged by itself.
- Repair, full drive and scrub are needed for that partition too, but never by growing (Debian is in it). A problem opens it read-only, and says so.
- When Debian is removed, `home` stays where it is. Debian's snapshots stay until the person deletes them.
- "Factory reset" then makes the new layout. `undo` is refused only by what it's refused by today; a snapshot in `home` must not stop it.

Files: `init/src/{home,moving}.rs`, `hearth-hwset`, `hearth-storage-helper`. Tests: `tests.d/78`, `79`, `82` with snapshots in `home`; two systems taking turns. About 150 lines.

## The size of it, honestly

- **About 2,100 lines** with their tests, in some twenty files; six of those decide whether a PC starts. The code is the smaller part.
- **The runs are the larger part**: two whole builds at least (hours each) and many runs of the install, update, Recovery and power cut tests, which
  get longer (a guess: by half), because the start tests run on both kinds from then on.
- **What only real PCs can show**: cheap drives that lie about writing, eMMC handhelds, years of filling and emptying. ext4 needs none of that proof.
- **It can't be taken back quietly**: a PC installed with Btrfs has to be supported for good.

**The order, each step useful alone:** (1) try growing a completely full one, a day-one yes or no; (2) Previous versions on PCs that moved from Debian; (3) every
start, update and Recovery opens both kinds, with nothing making Btrfs yet; (4) the installer makes it. Step 4 comes only after 3 has been in a system that people have
run, so no version anyone could go back to is without it.

**For the owner:** Btrfs for new installs at all, or only step 2? And if so, before the first real installs (nobody is left on ext4) or after (both kinds from the start)?
