# Hearth from scratch (test branch only)

> **Being worked on again (the owner, Dec 23, 2026: "Work on Hearth from scratch", then "Needs to function like a normal
> operating system").** Work lands on `hearth/scratch` (made from bughunt) and its `hearth/scratch-*` branches, never on
> bughunt or main, and nothing is released until he says so. Known and accepted: Fortnite doesn't run here (its
> anti-cheat wants a kernel and boot chain Epic recognizes, and this has its own).

**What still stands between this and a first public version**, and what the owner has to decide: `OUT.md`.

**What changed on Dec 23, 2026.** The desktop is Mantel (QML, `hosts/linux/desktop/shell`) on Firebox (`hosts/firebox`), the same as
Hearth OS on Debian; Firehold and Mantel in Rust, which this used until then, are out.
Mantel's helpers are Python, so Python is part of the system.

**How the parts plug in** (so people can work on them side by side): `recipes/list.d/*.list` (more C libraries, in order),
`recipes/build.d/<name>.sh` (a way of building of its own), `parts.d/NN-name.sh` (puts a part into the system),
`checks.d/NN-name.sh` (run inside the started system by the build machines, exit 0 = right), `tests.d/NN-name.sh` (a test
on the build machine, with virtual PCs of its own), `apt.d/*.list` (more tools on the build machine), `BUILT` (the run
whose built parts are used instead of building everything again).

The owner, Nov 29, 2026: "Let's do it, obviously would be on a test branch until it's been perfected."

A Hearth base built from source by us instead of on Debian, on the Linux kernel (the owner, Nov 29: "let's go back
to the Linux kernel, put the rust kernel on the road map as a might do later deal"): our own build of Linux, our own
startup program and Rust tools wherever good ones exist, the whole base shipped as one system image (swapped in whole by an
update, the one before kept so a bad one never stops a device starting), and apps on top through the Hearth Store
(Flatpak and AppImage). It lives only on the `test/from-scratch` branch and is never merged or released until the
owner says it's ready. Hearth OS stays on Debian until then.

## Everything updates from the Hearth Store (the owner, Dec 7, 2026)

"Hearth from scratch will be Setup to were EVERYTHING can be updated form our store": the kernel, the drivers and
their firmware, Mesa, Firehold, Mantel, every app and helper are each a Store part with its own version, never a
whole-system release. Each part keeps the copy the system came with to fall back to, and an update that needs a
restart says so and never restarts by itself (CLAUDE.md red flags 2 and 14). The slots (a and b) stay as the safety
net under it. Not built yet: today the system is one image.

## Other people's apps (the owner, Dec 7, 2026: "Need to add them all except the packages")

Hearth from scratch runs, besides Hearth's own apps: Steam and Proton games; AppImages; Flatpak apps (Flathub);
programs that come as a plain download; Windows programs (Proton, and Wine on its own). Not `.deb`, `.rpm` or Arch
packages (no "box" with another Linux inside). glibc (toolchain.sh) is what makes these possible. Order, each a part
of its own (never built in when it's an app; red flag 15), each findable in the Hearth Store:

1. What they all stand on: sound (PipeWire), D-Bus, fonts and fontconfig, udev rules for controllers, user namespaces.
2. 32-bit: glibc, the C groundwork and Mesa built for i686 too (the Steam app and many older games are 32-bit).
3. Steam (Valve's own, in its runtime) and Proton; then gamescope: Game Mode.
4. AppImage: a helper that opens them (FUSE or unpacking), and "Open with Hearth".
5. Flatpak (with bubblewrap, ostree, the portals Firehold has to answer) and Flathub in the Hearth Store.
6. Wine on its own for Windows programs outside Steam.

## Signing in and the session (part 30, Dec 23, 2026)

From hearth-init to your desktop, the way a normal system does it; nothing of the desktop runs as root.

- **Services** (`init/src/services.rs`): order (`after`, `needs`), readiness (`ready = path`, `bus`, `notify`), oneshots, `user =`, a control
  group each, and a log each in `/run/log` (put aside over 2 MB). hearth-init runs the PC's (`/etc/hearth/services`), `hearth-session` yours
  (`/etc/hearth/user-services`: the message bus, sound). Both read systemd's unit files and timers too (`units.rs`, `timers.rs`; not sockets,
  paths or its sandboxing; `systemd-run --on-active` waits as it should, `--on-calendar` is refused), and `hearth-ctl` is `systemctl`, `journalctl` and `systemd-run` for Hearth's helpers. `systemctl disable NAME` keeps one of Hearth's
  own off (`/etc/hearth/services-off`). One that fails is said and holds nothing up.
- **Signing in**: Linux-PAM (`session/pam.d`), greetd, Hearth's login screen on stock labwc (`hearth-stage`), as its own account
  (`greeter`). `hearth-login` runs it: with the card's own driver, else drawn on the processor, else a text sign-in; `/run/hearth/started-ok` is made
  only once the login screen or the desktop is really there: it says so, and a look at the screen itself (grim) finds more than one color on it. A start
  straight into Game Mode counts when gamescope's own picture has something on it, or, when there's no picture yet (Steam downloading itself),
  once gamescope has run for a minute without a break with its display answering and Steam's program there. How signing in goes is `/etc/hearth/signin.json` (auto, start, always).
- **The installer** (`hearth.installer=1`, the USB stick) opens in place of the login screen: its window manager is the `greeter` account's, the app
  itself root's, because it writes disks.
- **Accounts** are the usual `/etc` files, kept on the data partition. With none yet, the first start's page (`session/first-start`) makes one, through a
  socket only the greeter can open and only then (`hearth-people first`). The stand-in account `hearth` holds its place until then and can't sign in.
- **An administrator's things**: sudo-rs, and polkit with Hearth's rules and Mantel's own password window.
- **logind** is elogind: seats, `/run/user`, the power button, the lid, sleep. Its restart and turning off end in hearth-init, which stops
  everything in order and closes the disks.
- **The desktop**: nimbus-session, unchanged, starting in Desktop Mode; Firebox (`hosts/firebox`, wlroots and SceneFX inside), stock labwc when it can't run, Xwayland
  for X11 programs. Firehold and Mantel in Rust are out of this system.
- **A cooler's little screen** (`session/hearth-stage-screens`, with Mantel's own rule for which one that is): the first start's page, the
  sign-in and the installer are never on it while there's another screen, one that comes late too (`tests.d/74-two-screens.sh`).
- **Tests**: `checks.d/30-session.sh` (services, PAM, sudo, accounts) and `tests.d/30-session.sh`, which uses it in a virtual PC with keys and pictures (`session/drive.py`; the log says what's written on each picture);
  `tests.d/72-install-screens.sh` installs from the USB stick with the keyboard and starts the result (`session/drive_install.py`).
  `tests.d/35-first-day.sh` is the least a first day needs, on a PC that starts from its own drive at 1920x1080; the long parts
  (`qt/life.sh`) run in `scratch-everyday.yml`, on the same built system.
- **Our commands' names**: `names.list`. Each hearth-… and nimbus-… is brackhorn-… too (`parts.d/99-names.sh`, the last part: links, or a tiny program where the
  old name matters), Tab offers only the new ones (`session/names.bash`), and the log says them. The old ones are still the real ones. `tests.d/36-names.sh`.
- **Windows programs**: `/bin/brackhorn-exe` (`exe/README.md`, `parts.d/59-windows-layer.sh`), others' finished parts for it in `/usr/share/brackhorn/windows`
  (`parts.d/42-windows-programs.sh`), and the desktop's `brackhorn-programs`, which starts each in a box of its own. `tests.d/37-windows-programs.sh` opens a
  real 32 bit one and a real 64 bit one on the finished system. Nothing that starts the PC or the session asks for any of it.
- **bash** is `/bin/sh` and `/bin/bash` (nimbus-session and the helpers are written for it); brush stays as `brush`.

## Installing, updating and starting (the install part, Dec 23, 2026)

**The disk** (GPT): `HEARTH-ESP` (hearth-boot, each start-up entry's kernel), `HEARTH-SYSTEM-A` and `-B` (the system,
squashfs, read-only) and `HEARTH-DATA` (ext4, everything of yours; why ext4: disk.sh). `hearth-install` makes them on a PC (1 GiB, 2 x
12 GiB, 8 on a drive under 120 GiB or 4 on a 32 GB one, the rest); `disk.sh` makes the test disks and the USB stick, whose data partition fills the stick
at its first start (only because the stick's EFI partition has `\hearth\grow`). Hearth's partitions are always looked up on the
disk it started from, so a stick and a PC with Hearth on both are never mixed up.

**How it's packed** (`pack.sh`, one place for the drive, the stick and the Store): zstd since Dec 26, 2026, xz before. In a virtual PC, reading the
browser's files once from a drive took 0.9 s in place of 17.5 s, and its first window 20 to 23 s in place of more than 25, for about 7 % more room. A PC with an xz system updates to it and goes back (`tests.d/77`); `disk.sh` stops when the system wouldn't fit a 32 GB drive.

**Starting**: hearth-boot (`boot/`) starts an *entry*, a folder in `\hearth`: `a`, `b`, or `g1`, `g2`... (a slot with Store updates on
top, with its own kernel when an update brought one). What starts next is in `\hearth\state` (`state/`, shared by hearth-boot,
hearth-init and hearth-update): one disk sector with a sum, written over in place, the backup first, so a power cut leaves one
whole copy. An update gets one try. It's kept only when something makes `/run/hearth/started-ok` (the sign-in screen or the
desktop is really on the screen); otherwise the next start goes back. A main one that doesn't get to the screen twice goes back to
the one before it. The start menu shows when a key is held, when asked for (`hearth-update menu`), or after a failed start.
**Secure Boot has to be off**: nothing here is signed with a key firmware knows ("Secure Boot" below says what it would take).
Opening the start menu says nothing about Hearth: Windows started from it, or the PC turned off there, isn't a start that failed.

**hearth-boot updates itself** by the same rules (`init/src/loader.rs`, `newer_one` in `boot/`). The one the installer put where the firmware
looks is **never written over**. A newer one goes beside it (`\hearth\boot\g1.efi`, with its size and CRC), and the first one starts it in its place: one try,
kept once Hearth is on the screen, back to the one before when it's damaged, ends, hangs (the firmware's watchdog restarts the PC after a minute) or
never gets there. Which one is in `\hearth\loader`, written the way `\hearth\state` is. It needs nothing of the firmware (no BootNext), so it's the same on a
Chromebook. A mistake inside hearth-boot counts as a failed start: the PC starts again only while there's something before it to go to, else it's
turned off, so it never goes round for ever; and it says nothing through a console that refused a line. The price: the first one stays for good, so what it does is little and must stay right. `hearth-update boot FILE | back`, or the Store's part `hearth-boot`.

**Before anything else runs** (`init/src/early.rs`): the data partition is checked and repaired (e2fsck) and opened, this start's
updates go on top of the slot (overlay) and hearth-init starts again from there; then `/etc` with this PC's changes on top
(`etc.rs`: kept on the data partition; files that say how the system works, like `/etc/hearth/services`, are always the running
system's, and new system accounts come in without touching people's), and the last five starts' logs (`/data/system/log/0` to `4`).

**Updates from the Hearth Store** (`hearth-update`, `init/src/update.rs`). Apps are parts in your home folder as today
(`hearth-part`, here in Rust, same commands and files). The system's own parts (kernel, Mesa, glibc, firmware, Firebox, Mantel...) are
*layers*: one squashfs file with the part's files at their usual places (a kernel's has `/boot/linux.efi` and its `/lib/modules`),
listed in the Store's signed list under `"layers"` (`id`, `name`, `version`, `os`, `url`, `sha256`, `size`, `notes`, `needs`). The
list's signature and each file's size and SHA-256 are checked; all of them need a restart, which is never done by itself.
`hearth-update updates | install | remove | back | cancel | status --json`. A whole new system goes into the other slot
(`apply`), and Store updates newer than what it comes with stay on top. `/usr/share/hearth/parts.json` says what the system came
with. This system's `os` in the list is `scratch` (`/usr/share/nimbus/version`), so no part of the system built for Debian is ever put in.

**A PC whose firmware keeps no start-up list** (a Chromebook with MrChromebox's RW_LEGACY): the install goes on without an entry of its own, and the
firmware finds `EFI\BOOT\BOOTX64.EFI` on the drive by itself. Built-in storage (`/dev/mmcblk0`) is a drive like any other, but isn't erased
piece by piece first. Both are tried in `tests.d/70-install.sh`, in a virtual PC.

**The installer**: the stick starts `hearth-install-app` (`install/app`, the approved screens drawn in Rust) through the session
part's stage; "Try Hearth OS from this USB stick" is in its start menu. It's the approved page (`ui/installer.html`) with its looks,
screen rotation, Bluetooth controllers paired by themselves, the language button and hold to erase; what's added or still open is in
`docs/mockups/checklists/installer-from-scratch.md`. Making Windows smaller isn't in it: it uses space that's free already. In a
test's virtual PC only, it also says in its log where its controls are (`stops.rs`, `telling`).

**An install that was stopped halfway** (the power) leaves partitions named `HEARTH-UNFINISHED-...`; the next install takes their place, and nothing takes
them for a Hearth. Two drives that look the same (no serial number) are told apart by where they're plugged in and what's on them, and a drive that's picked stays
that drive when the list changes on the screen.

**Publishing an update**: `.github/workflows/scratch-publish.yml`, by hand, from a whole run that passed, with the owner's number. Without "publish" it only makes
the files and what would go into the list (`publish/publish.py`, checked by `tools/store-check.py`). With it, only from main: a GitHub release, the `store` branch's
list, and the website's workflow signs it, as for every other quick update. **Never run yet**: nothing for this system is published, so a real PC finds no updates.

**Not done**: a page in the Store and Settings for system parts (hearth-update gives them the JSON); parts other than `hearth-boot` made ready one by one (kernel,
Mesa...: today that's a whole system); Recovery (put Hearth back, keeping your files).

Tests, in virtual PCs (`install/vm.sh`): `tests.d/70-install.sh`; `71-updates.sh` (parts, power cuts); `76-start-program.sh` (hearth-boot: newer ones that
don't work; every moment the power can go, on a drive that loses what it hadn't written: `install/powercut.py`); `77-updates-whole.sh` (from an older system to a newer
one and back from a pretend hearthos.fun on a bad line, looking at everything of the person's each time); `75-install-drives.sh` (beside another Linux on NVMe, SATA, USB and
eMMC, its partitions byte for byte the same, and every refusal); `tests.d/72-install-screens.sh`, which installs by
using the installer with a keyboard, a controller, a finger and a mouse, each alone (`session/drive_install.py`, `install/test/hands.rs`); and the
quick workflows `scratch-install-quick.yml`, `scratch-install-app.yml` (pictures beside the page) and `scratch-install-use.yml`.

## Steps

1. **Boots in a virtual machine on GitHub** (done, Nov 29): the Linux kernel built from kernel.org's source (checked against
   its published checksum), `hearth-init` (Rust, the first program that runs), uutils (the basic commands in Rust),
   in a small startup image; QEMU boots it on GitHub and checks it says `HEARTH-BOOT-OK`. Workflow: `scratch-base.yml`.
2. **No C at all in Hearth's own programs**: today they use a C library underneath (musl inside the static ones, glibc for the desktop), like every Rust program on Linux;
   Eyra (Rust in place of the C library) takes it out.
3. **Starting from a disk, with updates that can't stop it starting** (done, Nov 29): `hearth-boot` (our UEFI boot loader,
   Rust) and two system slots, a and b (squashfs, read-only), on a GPT disk with the EFI partition and a data
   partition (`disk.sh`). An update goes into the other slot and gets one try; hearth-init makes it the main one
   once it has started, and if it doesn't start, the next start goes back to the old slot by itself (tested on
   GitHub: a broken update falls back, a good one is kept).
4. A shell, users and sign-in (sudo-rs), networking, logs, a service manager in Rust. Started: brush (a Rust shell
   that works like bash) as /bin/sh, users (root and hearth), the network set up by the kernel (ip=dhcp), and
   hearth-init's service manager (`/etc/hearth/services/*.service`: run =, restart =; started again when they
   stop, waiting longer each time). Next: sudo-rs with sign-in (PAM), logs.
5. **Hearth's own toolchain and the C groundwork** (done, Nov 29): binutils, GCC (C, C++) and glibc, built from source
   (`toolchain.sh`; glibc since Dec 7, 2026, musl before: Steam, Proton, games and Nvidia's own driver are made for
   glibc, and the owner said "go glibc"; about 45 minutes once, then kept), then the C libraries the desktop needs
   (`recipes/list`, `cbase.sh`: kernel headers, libudev-zero, mtdev, libevdev, libinput, pixman, xkeyboard-config,
   xkbcommon, zlib, expat, libffi, libdrm, Wayland, wayland-protocols, seatd, Mesa), each download checked against
   its recorded sha256; a recipe's own fixes in `recipes/patches/`. Programs that use C libraries are linked to them
   dynamically (Mesa loads drivers while running); the start-up tools stay single static files.
   **Your files, the Windows C: way** (the owner, Nov 29: Windows names): the top of the disk is Users\<you>
   (Desktop, Documents, Downloads, Music, Pictures, Videos), Program Files (Store apps), Games (Steam's library) and
   Windows (Hearth itself, read-only), as Hearth Files' C: view names them; USB sticks and other disks are D:, E:...
   in Files. Linux's own folders stay where programs expect them, hidden (`/.hidden`). Users, Program Files and Games
   are on the data partition, kept across starts and updates (tested on GitHub). `init/src/layout.rs`.
   **Drive letters**: every drive plugged in gets D: to Y: (Z: is how Windows apps see the whole system) and keeps it,
   by the Debian edition's rules and in its file (`~/.config/hearth/drive-letters.json`, hearth_drive_letters.py's);
   `hearth-drives` (init/src/drives.rs) opens each at /run/media/<letter> (tested: a USB stick is D: twice).
6. **Graphics** (done in a virtual machine, Nov 29): Firehold (`hosts/firehold-comp`, Rust on Smithay) runs on the
   graphics card through seatd, with Mantel in Rust (its bar, dock and wallpaper), hearth-hello and Hearth Files
   (Win+E opens it on This PC): tested on GitHub with a screenshot (hearth-scratch-firehold.png), drawn by Mesa in
   software.
7. **Real PCs** (now, Dec 2): the kernel's drivers for real parts as modules (AMD, Intel and Nvidia graphics; Wi-Fi
   and Bluetooth from Intel, MediaTek, Qualcomm and Realtek; sound; pads and handheld buttons; wired network), and
   NVMe, SATA and simpledrm (the screen the PC's firmware set up) built in, so there's always a picture.
   **Hearth loads drivers itself, in Rust** (`init/src/modules.rs`, what udev and kmod do elsewhere): hearth-init
   finds every part's modalias in /sys and loads its driver with what it needs first, before the desktop;
   `hearth-devices` (a service) does the same for what's plugged in later and passes the kernel's news on to
   libinput (libudev-zero). A misbehaving driver is kept off with the kernel's `module_blacklist=`. Firmware from
   kernel.org's linux-firmware, checked, only the makers in `firmware.list`, packed (xz) (`firmware.sh`). The test
   on GitHub checks that the virtual sound and network cards' drivers are ones Hearth loaded. Mesa's AMD driver (radv) and zink and
   the Vulkan loader are in the build, with Intel's (anv, iris) and, from Dec 7 on Mesa 25.3, Nvidia's (NVK: GTX 16 /
   RTX 20 and newer, the RTX 50s included; its firmware is in firmware.list). On a normal start `hearth-desktop`
   (a service) puts Firehold and Mantel on the graphics card with the card's own driver (`init/src/graphics.rs`
   picks it: iris for Intel, zink on radv for AMD, zink on NVK for Nvidia), tries again in software if that
   doesn't come up, and leaves the text prompt if nothing does. Not tried on a real PC yet.
8. Sound (PipeWire), Bluetooth, controllers; gamescope and Steam: Game Mode.
9. The system image: installed to a disk, swapped whole on update, the last one kept; the installer.
10. A spare device (the owner's pick), then side by side with the Debian edition.

## Qt, Quickshell, Python (the qt part)

What Mantel stands on, and Mantel itself. Recipes: `recipes/list.d/10-qt.list` (text and pictures: harfbuzz, FreeType again with it,
ICU, libpng, libjpeg-turbo, libwebp; Qt 6.8.3; then fribidi, cairo, pango, libxml2, gdk-pixbuf, librsvg), `25-qt-python.list` (Python
3.13 with gi, dbus, evdev and yaml; GNU's grep, sed, gawk, tar, gzip, find...; jq, lspci; the clipboard, typing, screenshot, screen and
brightness tools; xdg-utils; foot, the terminal to fall back on; Breeze's pointer and icons), `90-qt-shell.list` (Quickshell 0.3.2, last,
because it uses the session part's PAM and polkit).

- **Qt's version** is the one Hearth OS on Debian has (trixie's 6.8), so Mantel draws the same. Quickshell uses Qt's private parts: it has to be
  built again with every new Qt (changing qt.sh or a Qt line does that for Qt; bump Quickshell's line too).
- **Qt is built twice** (`recipes/build.d/qt.sh`): for the build machine first (`out/host/qt`: moc, qsb, qmlcachegen..., kept with BUILT), then
  for Hearth, with Mesa's OpenGL ES, Vulkan and Wayland, and no X11. Python the same (`out/host/python`).
- **`out/bin/hearth-python3`** runs Hearth's own Python on the build machine (Hearth's glibc is the build machine's version): use it to build
  Python modules.
- **Quickshell** has the Debian edition's options (no Hyprland, no i3, no crash handler), and no X11.
- **Programs**: `qt/programs.list` has every program Mantel, Settings, Files and their helpers start, and what's true of it: in the system,
  done by another, or not there and said so by the control. `programs/README.md` (part 58).
- **Fonts**: `qt/fonts.list` (font files as their makers release them, pinned and checked). Prebuilt: fonts are drawn, not compiled.
- **Checked** in the started system (`checks.d/10-qt.sh`): the programs run, Python has what the helpers import, all of Mantel's QML files (but the one
  that wants QtMultimedia) load, a window is drawn with OpenGL, and Mantel itself comes up (picture: hearth-scratch-mantel.png). `qt/desk.py` starts the
  desktop for it: labwc without a screen, or Firehold until that's gone. Drawn in software on a virtual PC; no real graphics card yet.
- **Used like a person would** (`tests.d/32-qt-desktop.sh`, `qt/use.py`): signs up, then with a mouse and a keyboard: the app menu and its
  search, quick settings, the volume, notifications, Settings and its pages (every 7th; all of them with `USE_EVERY_PAGE=1`), the look, the
  accent, the wallpaper, a new folder in Files, a terminal, snapping, lock and unlock, and Shut down. It fails on a raw error on a page, and
  prints every warning Mantel gave. Pictures: hearth-scratch-use-*.png.
- **The quick way to try a change to Mantel** (`.github/workflows/scratch-qt-use.yml`, branch hearth/scratch-qt only): lays this branch's Mantel
  over a finished run's system and runs that test, without building anything.
- **An app that crashes** (`init/src/bin/hearth-crash.rs`, started by the kernel): it's noted for its person in `/var/lib/hearth/crashes/UID.jsonl`,
  which Reliability history reads through `journalctl`, and said on the screen when it was an app from the menu, at most once in five minutes.
  What was in its memory is never kept. A crashed app isn't opened again by itself, and Text doesn't bring back what wasn't saved.
- **A first day** (`qt/life.py`, started by `qt/life.sh` on a PC with its own drive at 1920x1080): signing up, Wi-Fi with a wrong and a right
  password, every app, every kind of file, every page of Settings, settings kept over signing out, a full drive, the browser, the Store, crashes on purpose, and
  hours at rest. Too long for the whole run: `.github/workflows/scratch-everyday.yml` does it by hand, on a system another run built, with
  this branch's changed files put over it (`qt/life-over.sh`), and puts its pictures on `ci/scratch-everyday-PART`. The whole run has only the short
  one, `tests.d/35-first-day.sh`: programs, files and a page open, and a restart comes back with the files there.
- **"Which file?"** (`qt/answers`, Rust): Mantel's pages ask `kdialog`; here that name opens Hearth Files' own picker.
- **`runuser`** (`hearth-ctl`, Rust; the session part): root's helpers do one thing as the person with it. Without it "change your password" couldn't work.
- **Updates in Settings** ask this system's own updater (`hearth-update`) through hearth-admin, never bootc.
- **sh and bash** are GNU bash (the session part), so Mantel's shell lines run in the shell they were written for; brush stays as `brush`.
- **Hibernating isn't offered** (`programs/README.md` says why).

### Saved passwords (part 55, `keyring/`)

Browsers, Flatpak apps and Hearth's apps keep sign-ins through org.freedesktop.secrets. It's **GNOME Keyring**, not one of Hearth's own:
it has been looked at and used for many years, Hearth OS on Debian has the same one, and Settings' Passwords page and the session are
written for it. The window that asks for a password is GNOME's too (gcr).

- **Encrypted with your sign-in password**: signing in opens it (`session/pam.d/system-login`), signing out shuts it. Signing in by itself
  leaves it locked until you unlock the screen or answer its window. Nothing is kept unprotected unless you choose an empty password for it.
- **A copied file is slower to guess at** than GNOME's own: 400,000 rounds or more (`recipes/patches/gnome-keyring.sh`).
- **A new password** goes to it too (Settings, or `passwd`). When an administrator sets one, its window asks for the one before.
- **`hearth-keyring`** (Rust) keeps NAME.keyring.bak beside each file and puts it back at sign-in when the file is broken; the broken one
  stays as NAME.keyring.broken. It only copies the encrypted files.
- **Left out**: QtMultimedia (one page of Settings, Boot & startup's full video, which goes on without it), Qt's Material, Universal and other
  styles, and the parts of Mantel's folder that are only for KDE, GNOME and COSMIC.
## Chromebooks (the first real PC: an HP x360, board BLOOGUARD)

- **Speakers**: `modules.rs` asks for the sound processor's driver (SOF) on a Chromebook's own firmware, whoever its maker is; its firmware,
  wiring and profiles (Dialog and Realtek headphones) are in `firmware.list` and checked by name in `firmware.sh`.
- **Touchscreen**: `touch.rs`: several are listed on one power pin, so they're tried one at a time, at start and after a sleep.
- **The charger**: Linux 6.19 to 7.3.4 stopped dead when it went in or out on some of these (CVE-2026-99581). Hearth from scratch's
  kernel (7.3.11) has the fix, so the driver stays in; Hearth OS on Debian keeps it off (`hearth-machine-fit`).
- **For Hearth OS on Debian**: `hearth-machine-fit` does the sound and the touchscreen there since Dec 24, 2026; `devices/for-debian/` was the first try. What the board is made of: `devices/parts/hp-blooguard.txt`.
- **Not tried on the real one yet**: all of it.

## Games (the games part)

- **32-bit** (`recipes/build.d/gcc32.sh`, `i686.sh`, the `-32` lines of `recipes/list.d/40-games.list`): a second compiler with a glibc of its
  own, so the 64-bit one is never built again for it; libraries in `/usr/lib32`, the loader at `/lib/ld-linux.so.2`. Mesa (radv, anv,
  NVK, zink, iris), the Vulkan loader, libglvnd, X11, Wayland, ALSA, PulseAudio's and PipeWire's client libraries.
- **OpenGL and Vulkan for both kinds of window**: Mesa is built for X11 and Wayland behind libglvnd, so Nvidia's own driver can sit beside it.
- **Steam is never in the system** (red flag 15). Its page is in the Hearth Store (`hosts/hearth-ui/apps/store/src/steam.rs`), only on a system
  with `/usr/share/hearth/steam-from-valve` (this one; Hearth OS on Debian comes with Steam and shows no such page). **Get** runs
  `hearth-steam get`: Valve's launcher from Valve, checked, set up in the person's folder, with how far it is; what goes wrong is said in
  plain words, with Try again. `steam.sh` goes in last, so a Steam that's half there never counts as installed. `run`, `status`, `check` and
  `remove` are the rest: uninstalling closes Steam first and leaves games, saves and Steam's settings. Hearth never signs in to it.
  `/bin/bash` is GNU's, because Valve's scripts are written for it.
- **Proton**: the GE-Proton Hearth OS has built in, the same release and checksum (`games/versions.conf`), started by hearth-proton-run:
  offline and without Steam. Ready-made: it only exists that way (Steam and Nvidia's driver too).
- **gamescope** with Hearth's change for a cooler's screen; Game Mode itself is nimbus-session's, which goes back to the desktop when
  Steam or gamescope can't run.
- **gamescope goes on when nothing has the keyboard** (`recipes/patches/gamescope-no-surface.patch`): it stopped with an assert when the
  keyboard or the pointer went to a window without a surface. `games/tests/xnosurface.c` makes that happen in the test. gamescope 3.16.22,
  which Debian has, has the same code: Hearth OS there has the same patch in the Session part's gamescope (`hosts/gamescope-hearth`).
- **The first sign-in to Steam is in Desktop Mode**: `/usr/share/nimbus/steam-sign-in-first` tells nimbus-session so. With nobody signed in,
  Game Mode isn't started; Mantel's card says to sign in first and opens Steam (or, without Steam, opens its page in the Store). Hearth OS on
  Debian doesn't have that file, and signs in on Steam's own big screen as before.
- **Starting straight into Game Mode**: Settings' "Start in", the same line of `session.conf` as on Debian (`NIMBUS_START_MODE`); here it's
  Desktop Mode until you pick it. No Steam, nobody signed in, or gamescope failing: the desktop, with the reason. `hearth-login` looks at
  gamescope's own picture, so such a start counts as a good one (an update being tried is kept) and isn't taken for an empty screen, which
  it ended after 150 seconds before.
- **Controllers**: `games/60-hearth-controllers.rules` (udev, logind): the person signed in may use pads' raw side; never a keyboard's. Every
  controller in Valve's own rules (in Steam's launcher) is in it: `games/tests/pads.py` compares them. A handheld's buttons are Handheld
  Daemon's, the same version as on Debian.
- **Nvidia's own driver**: a layer that goes on top only on a PC with a card it's for ("Real PCs" below).
- **MangoHud with mangoapp, and GameMode** (`recipes/list.d/52-games-overlay.list`, `parts.d/51-games-overlay.sh`), 64-bit and 32-bit.
  nimbus-session starts gamescope with mangoapp when it's there: that's Steam's performance overlay in Game Mode. MangoHud goes into a
  game only when it's asked (`MANGOHUD=1`, `mangohud`); GameMode is started by the message bus when a game asks for it.
- **Decky Loader with Hearth Sync, Hearth Link and Hearth Music** (`parts.d/52-decky.sh`): the same release and checksum as on Debian, the same
  service (`hearth-decky@NAME`), run only while Steam's Game Mode is. A person may start and stop their own, and nothing else of the PC's,
  without a password while they're in front of it (`init/src/control.rs`, the same rule as `49-hearth-decky.rules`). When it doesn't start,
  Steam goes on without it. It only exists ready-made; it runs as root, as it does on Debian.
- **`hearth-library`** (`games/library`, Rust): Hearth's own list of your games for Hearth Sync, which `nimbus` answers on Debian. Cloud games
  aren't on it: they need Hearth's older Game Mode, which isn't here.
- **The 32-bit libraries** are those Valve's own list asks of a system (`steam-libs-i386`, checked in `checks.d/40-games.sh`), but
  NetworkManager's, and what Proton's own parts are linked to; `games/tests/libs32.py` reads every 32-bit file of Steam's and Proton's for
  that. Three parts of Proton (speech, video streamed off the internet, GStreamer's 3D effects) only find theirs in Steam's own box, which is
  where Steam starts Proton: a 32-bit Windows program started without Steam goes on without them.
- **Checked** by `checks.d/40-games.sh` (in the started system), `tests.d/40-games.sh` (a virtual PC with a software graphics card brought by the test:
  Vulkan draws in 64-bit and 32-bit, gamescope runs an X11 program, Proton runs a 64-bit and a 32-bit Windows program that draw with
  DXVK, MangoHud and GameMode with both kinds of program, Steam sets itself up, updates itself and shows its sign-in window with Decky Loader
  beside it, its big screen in gamescope, and it's taken off again), `tests.d/41-games-mode.sh`
  (Steam's page in the Store with the keyboard: offline, Try again, got from Valve, uninstalled; then Game Mode and back with a stand-in for
  Steam: no Steam, nobody signed in, gamescope failing, and two runs that work, with sound, a controller, the overlay's numbers on the
  screen, Decky Loader with the three plugins loaded and then one that doesn't start, and "Switch to Desktop" while Steam doesn't close:
  the desktop is back each time; then a PC that starts straight into Game Mode, and the starts where it can't)
  and `tests.d/45-games-nvidia.sh` (the kernel takes Nvidia's module).
- **Only a real PC can show**: gamescope on a real screen (the tests run it without one), games on radv, anv and NVK, controllers'
  rights, and a game started from Steam, its overlay in the game, cloud saves, Steam Input, and what Decky's plugins show inside Steam (all need
  somebody signed in; nobody signs in here).
- **A handheld's memory card** is opened by `hearth-drives` as any drive (ext4, Btrfs, exFAT...), then `hearth-game-card`, the same as on
  Debian, gives it to Steam once Steam runs (for ten minutes). Never one that can't be written to, never a USB drive, and nothing is ever
  formatted. The test has a card in a virtual reader: in at the start, taken out, put in again.
- **Game cores** (Task Manager): `systemctl set-property --runtime system.slice AllowedCPUs=` is the service manager's own (`init/src/cgroup.rs`):
  every service of the PC but signing in goes on those cores, one that starts later too. It's over when the service that asked for it ends,
  however that happens, so a crash never leaves the PC on half its cores.
- Build paths creep in through pkg-config's folder names (Xwayland's place in gamescope, Mesa's drivers in Xwayland): the recipes put
  `/usr` back, and gamescope's stops when it didn't work.
- Proton needs a display: without one, the test's Windows programs hung in Direct3D until they were stopped.

What runs behind the desktop (`services/README.md`): NetworkManager with wpa_supplicant, BlueZ, UPower, sound's own programs (PipeWire with
Bluetooth sound, pactl, pw-play), the certificates, time zones and languages, a firewall that's on from the first start, and **hearth-sys**
(Rust), which answers to the names systemd's small services, power-profiles-daemon, rtkit and udisks have, so Settings, Files and Mantel find
what they ask for. Printers on the network work without a driver (CUPS, only while somebody prints), `.local` names are found, sticks are
yours to write on, format and rename, and the drive Hearth runs from can't be erased by anybody. What you choose is kept in `/etc`, `/var/lib/hearth/system` and `/var/lib/NetworkManager`, on the data partition. Checked by
`checks.d/20-services.sh` (inside the system: wired, https and a refused certificate, Wi-Fi and Bluetooth with the kernel's pretend cards,
sound recorded back, the firewall from another network), `checks.d/24-services-printing.sh` (a pretend printer), `tests.d/20-services.sh` (a
restart keeps all of it) and `tests.d/24-services-person.sh` (a normal person, not root, uses all of it).

## Apps (the apps part)

- **Hearth's own apps** (`apps/apps.list`, the table in `apps/README.md`): the same built-in ones as on Debian, each with the Hearth Store's
  two-line start, its menu entry, icon and file types; one that can't find a library is left out with its entry.
- **Hearth Browser** is Mozilla's own Firefox (ready-made: checked against Mozilla's signature and the sha256 in `apps/firefox`) with Hearth's settings, on GTK 3 built here.
- **WebKitGTK** (Terminal, Text, Photos, Player, Clock and the other web-view apps) takes hours: `scratch-apps.yml` builds it in a job of its own, `BUILT` brings it.
- **Sound and video**: FFmpeg and GStreamer with their own free decoders (H.264, H.265, AV1, VP9, AAC, MP3, Opus, FLAC), hardware decoding through VA-API and Vulkan.
- **AppImages** open from Files (FUSE 2 and 3; unpack-and-run otherwise); **Flatpak** with Flathub, for you or for everyone; the portals use Hearth Files as the file chooser.
- **Checked** by `checks.d/50-apps.sh` (in the started system) and `tests.d/50-apps.sh` (each app's window with a picture, an https page and a video in the browser, an AppImage, a Flatpak app).
- `BUILT` can name several runs, one a line, each with the name of its files when that isn't `scratch-built`; the newer copy of a file wins (`apps/built.sh`).

## The Hearth Store (the store part, `apps/STORE.md`)

Every item in the live list, how it's put in here, and what it lacked, is in `apps/STORE.md`. In short:

- **Hearth's apps from the Store** (`hearth-part`, your home folder): the copies made for Hearth OS on Debian are used here too, but only after
  every library and version they ask for was looked up in this system (`init/src/elf.rs`). One that can't start is refused with the reason, isn't
  offered again, and what was there stays. `apps/also-for.json` says which Hearth OS versions count, what the built-in copies are as new
  as (**bring that up to date with every merge from bughunt**), what a copy must know to work here, and what can't work here with what to use instead.
- **Programs for the whole PC** (`hearth-extra`, `init/src/extras.rs`, `apps/extras.json`): what Debian has in its image or gets with apt, and
  isn't here: Tailscale, Podman, Syncthing, Ludusavi, restic, rclone, the Developer tools (`devtools/`), and Hearth AI from its `.deb`. They go *beside* the read-only system
  (`/data/system/extras`), with the administrator's password, through the same `hearth-admin system-part-install` the Store has for system parts.
  Nothing of them is used before the screen is up, none can take the place of a program the system has, and one that stops the PC
  within a minute, two starts in a row, is left off and said. System updates leave them alone and ask again whether they can run.
  Taking one off leaves nothing (`remove`), and `back` is the version before.
- **`.deb` and `.rpm` files**: opening one says it's for another system, and what to use instead. There's no button to install it.
- **Home server** (Ollama, Jellyfin, Podman's apps, the AI engines): their services are in, off until turned on. Sharing folders with Windows
  PCs is the programs part's (Samba); drive health (smartctl) and UPSes (nut) aren't here yet.
- **`.brackhorn`**, Brackhorn's own package: designed on `hearth-extra` in `apps/BRACKHORN-PACKAGE.md`, not built (the owner wants pictures first).
- **Tried** by `checks.d/57-store.sh` and `tests.d/52-store.sh`: real items from the live list, over the internet, in the started system.

## Secure Boot (not done: what it would take, Dec 26, 2026)

Today it has to be off. The firmware only starts what's signed with a key it knows, and it knows Microsoft's. Nobody has made or handled any key for this.

**Way 1, for everybody: Microsoft signs a small first program (shim).** What a PC in a shop needs.
1. The owner registers a company or himself with Microsoft's Hardware Dev Center. That takes an **EV code signing certificate** in his name (from a certificate company,
   on a hardware token or in a cloud key store; paid each year) and proof of who he is. Only he can do this.
2. He makes **Hearth's own signing key**, kept offline on a hardware token (a YubiKey or an HSM), and says where it lives and who can use it. The certificate that goes
   with it is built into shim. This key is the crown: whoever has it can sign something every such PC starts.
3. shim (its source, unchanged, built so others get the same bytes) goes to the **shim review board** (rhboot/shim-review), with answers about how the key is kept, which
   kernel and patches, and how bad ones are taken back (SBAT). Expect questions and weeks. Then Microsoft signs it.
   Since the end of June 2026 that's only with its newer certificate (Microsoft UEFI CA 2023), so a PC whose firmware never got that one won't start it: a check
   to make before anybody moves. (Sources: [Microsoft's page on submitting UEFI files](https://learn.microsoft.com/windows-hardware/drivers/dashboard/file-signing-reqs),
   [Debian on the new certificates](https://wiki.debian.org/SecureBoot/CAChanges).)
4. `EFI\BOOT\BOOTX64.EFI` becomes shim, and hearth-boot the program it starts (`grubx64.efi` to it).

**Way 2, for his own PCs: his own key in the firmware.** No Microsoft, no money: he makes the three keys (PK, KEK, db) on his PC, and puts them in each PC's firmware settings by hand
("setup mode"). Microsoft's stay beside them, or Windows and some graphics cards' own firmware stop working. A step a person has to do at each PC; not for others.

**What has to be built, for either** (none of it is there):
- hearth-boot signed, and checking what *it* starts: today it hands the kernel to the firmware from memory, which refuses an unsigned one; with shim it has to ask shim's
  protocol (`MokManager` for people's own keys), also for a newer hearth-boot (`\hearth\boot\g1.efi`).
- Each kernel signed, and hearth-boot's start line and microcode covered too (a unified image: kernel, line and microcode in one signed file), or somebody could change the line.
- The kernel then in lockdown, so every driver signed: ours are (a key made in each build), Nvidia's too. A Store kernel brings its own.
- The system itself checked at start (dm-verity over the slot and each layer, its root hash in the signed file), or signing the kernel protects little.
- An SBAT number in each signed file, and a plan for taking a bad one back.
- **Signing on a machine that isn't GitHub's**, or with a hosted key that only signs when the owner says so: the key must never be a repository secret a branch can read.
- Tests: OVMF with Secure Boot on and *test* keys made in the run: ours starts, a changed byte anywhere doesn't, a taken-back one doesn't, and the fallbacks still work.

**What the owner would have to decide**: way 1, way 2 or neither for now; and for way 1, the certificate, where the key lives, and who may ask for a signature.

## What's Rust

Everything Hearth writes, and the Rust versions of standard parts where they're good: uutils coreutils, sudo-rs.
The kernel (Linux), the graphics drivers, sound and Steam stay what they are (C and C++, or Valve's).

**Might do later:** a Rust kernel underneath (Asterinas, which runs Linux programs, or Hearth's own made from it).
Tried on this branch on Nov 29, then put on the roadmap's Later list; it waits on real graphics card drivers.

## Real PCs (part 60, `devices/`)

**Other systems' drives** (`init/src/keep.rs`, the only place a drive is opened): from the stick, every drive the PC has is locked
(BLKROSET), one that shows up or is plugged in later too: from the stick, only the stick itself can be written to. When one can't be
locked Hearth says so and turns the PC off. The installer
unlocks the one drive that was picked, after it was confirmed, while it installs. Installed, a drive is opened writable only when it was
closed properly: a Windows that's asleep (Fast Startup is that too; its other drives count as well), a dirty NTFS, an ext4 or Btrfs with a
journal to play back, and another system's own drive open read-only, with the reason in Files (`why` in `/run/hearth/drives.json`), and
without playing the journal back. One Hearth itself had open when the power went is its own to put right. Start-up, recovery and swap
partitions inside the PC are never opened; swap, LVM, RAID, bcache and hibernation images never started. A Btrfs over
several drives (a mirror, Home server's too) isn't put together from the stick, not even to look; a UPS (NUT) isn't talked to there. `tests.d/73-other-systems-drives.sh`
compares every byte of a PC's two drives and its UEFI variables. The finished USB image goes through all of its parts from the stick too (all but "installed", which needs no stick), and
is looked into (`install/usb-check.sh`), before it's handed out. An XFS drive always opens read-only (how it was
left can't be told). Known limit: a Btrfs that Hearth had open when the power went, then used and put to sleep by another system, counts as Hearth's own.

**What a PC keeps besides its drives** is left alone from the stick too. Its own clock is never written (Windows keeps it on local time):
hearth-sys sets only the running one, and doesn't start ntp-daemon, which has the kernel copy the time to it (`timedate.rs`). No power mode is
set by itself; one you pick is put back when the PC turns off or restarts, not when its power is cut (some makers' firmware keeps it).
Handheld Daemon doesn't start: it writes a handheld's button settings into the handheld, so the pad works the plain way. `tests.d/73` starts
the stick on a PC whose clock is hours off and looks at all three; the power mode's way back is tested on a made-up `/sys` (a virtual PC has
no such switch).

**Trying it on a PC from a USB stick** (16 GB stick or bigger, everything on the stick is erased). The PC's own drives are locked by
the kernel before anything else runs (`init/src/keep.rs` says what that stops): files on them can be opened and copied, not changed.
So is any USB drive that's plugged in, but the stick itself; the PC's start-up list is read-only as well. Images made before Dec 26, 2026 (runs 51671333714 and 51684522956, and older) did **not** do
that: they opened every drive for writing. Don't use those on a PC with something on it.

1. On GitHub: Actions › Brackhorn OS › the newest run with a green check › at the bottom, **Brackhorn-OS-(version)-usb**.
   It's a zip with one file in it, `Brackhorn-OS-(version)-usb.img.xz`.
   One named **DO-NOT-USE-on-a-PC-no-drive-lock** is from before Hearth kept its hands off the PC's own drives: never put that on a stick.
2. Put it on the stick with balenaEtcher (Windows, Mac or Linux; free, from balena.io): pick the file, pick the stick, start.
   Nothing needs unpacking first except the zip.
3. Turn the PC off, put the stick in, turn it on and keep pressing the key for its start menu: **F12** on the Lenovo laptop,
   **F11** or **F12** on the desktop, **Volume down** held on the ROG Ally. Pick the stick (its name, or "UEFI: ...").
   If the PC says the stick isn't allowed, turn Secure Boot off in its settings (Hearth from scratch isn't signed yet).
4. The stick asks what should start. Press the Down arrow once, to **Try Hearth OS from this USB stick (nothing is installed)**, and
   Enter. Left alone for 15 seconds the installer opens instead: it writes nothing until a drive is picked and confirmed; turn
   the PC off to get out of it. The flame shows, then a page to make an account (on the stick), then the desktop. If the screen
   stays black, hold the power button until the PC is off, start again and pick **Try it with safe graphics**.
   Take the stick out only after turning off.
5. To go back: turn off, take the stick out, turn on. The PC starts what it had.

Worth trying on each: touchpad, touchscreen, the brightness keys, sound from the speakers, the microphone, Wi-Fi, Bluetooth,
closing the lid and opening it again, the power button. What went wrong last time is in `/run/hearth/last-start.json` and
`/data/system/log` (the last five starts), for Send logs.

**Kernel**: Linux 7.3.11 (`kernel.config`, which says why). Version 7.3 is what Hearth's Debian edition runs on these PCs today and
the series announced as the 2026 longterm one. What's on, for the other parts:

| For | What |
| --- | --- |
| Start | UEFI, squashfs (xz, zstd, lz4), overlayfs, loop, ext4, FAT, NVMe, SATA, Intel VMD, UFS, USB, SD: built in |
| Files | btrfs, exFAT, NTFS, ISO, UDF, FUSE built in; XFS, F2FS, HFS+, EROFS, NFS and SMB as modules |
| Steam, Flatpak, bubblewrap | user and other namespaces, cgroups v2 with every controller, seccomp, BPF, 32-bit programs, ntsync, binfmt. No BTF, so no sched_ext and no HID-BPF (it would double the kernel's build) |
| Network | nftables with NAT, bridge, TUN, WireGuard, IPsec, PPP, CAKE, fq_codel; Wi-Fi 4 to 7 from Intel, MediaTek, Qualcomm, Realtek, Broadcom, Marvell |
| Sound | HDA, USB, Intel SOF and AMD's sound processors, SoundWire, the Cirrus and TI amplifiers |
| Tests | `mac80211_hwsim` (pretend Wi-Fi), `hci_vhci` (pretend Bluetooth), `snd_aloop`, `snd_dummy`, `uinput`, `uhid`, `i6300esb` |
| Security | hardened usercopy, stack protector, KASLR, zeroed memory, Landlock, Yama, lockdown there and off; drivers signed with a key made in the build and thrown away (one without a signature still loads, and shows as tainted) |

`devices/kernel-config.sh` stops the build when something Hearth can't be without is missing, and the run says every switch
that didn't take. `kernel-devel` in the build is for a driver built apart (Nvidia's own).

**Nvidia** (`games/nvidia-layer.sh`, `devices/nvidia*`, `init/src/gpu.rs`): Nvidia's own driver is in the system as a layer of its own
(`/usr/share/hearth/layers`) that goes on top only on a PC with a card it's for (GTX 16, RTX 20 and newer: Nvidia's list of cards for
its open modules, `/usr/share/hearth/nvidia-cards`). Its kernel modules are built from their source and signed with the kernel's
own key. The rest (OpenGL, Vulkan, Wayland's EGL and GBM, video, CUDA, DLSS, `nvidia-smi`, 64-bit and 32-bit, the card's own
firmware) only exists prebuilt: byte for byte Nvidia's, as its license asks (`/usr/share/licenses/nvidia/LICENSE`; a new driver
version means reading the license again). Everywhere else, and when it goes wrong, the card runs on nouveau and Mesa's NVK:

- its driver doesn't load or gives no screen: nouveau is loaded in the same start;
- nothing gets to the screen (a start that never reaches the sign-in or the desktop): the next start goes without it, then it's
  tried once more, then left off until another version comes or a person asks. The power going at that moment counts as one too.

It's said on the desktop, with a button to try again. `hearth-graphics` (what's used and why), `hearth-graphics again`, `hearth-graphics
open` (nouveau from the next start); `hearth.nvidia=0` on the start line leaves it out once. A driver from the Hearth Store takes
the built-in one's place when it's made for the running kernel. That it draws on a real card has to be tried on one.

**Sensors** (`services/sensors.service`, iio-sensor-proxy): only on a PC with one. Settings › Display › "Turn the screen by itself"
is on by itself on a tablet or a laptop that turns into one, off elsewhere; auto-brightness is off until turned on. A
controller's motion sensor never turns the screen.

**Send logs** (`devices/sendlogs`, `hosts/hearth-core/src/lastlogs.rs`): with the usual report goes how the last start ended, the
kernel's last words, and this start's and the last one's logs, personal details taken out. After a kernel crash the desktop asks once;
nothing is sent unless "Send logs" is pressed.

**udev** is systemd's own, version 257, only that part of it, built alone (`recipes/build.d/dev-udev.sh`). libudev-zero gave libinput
too little (no touchpad, tablet or pad tags), no `/dev/disk/by-*`, no rights for whoever is signed in; eudev does all that but its last
release is from 2023 and its hardware lists don't know newer PCs. `hearth-devices` runs it and loads the drivers itself, several
side by side; it reads `/usr/lib/modprobe.d` and `/etc/modprobe.d` as modprobe does. `/run/hearth/devices-ready` is there when a PC's
parts are ready; `hearth-devices wait` waits for it. Network cards have predictable names (`wlp2s0`), as on the Debian edition.

**Who may read what's typed**: only the window manager, through logind. Whoever is at the PC gets controllers, their motion sensors and
touchpads (`devices/udev/72-hearth-only-pads.rules`), never a keyboard, a mouse or a power button, also when a device is several of
these at once; and nobody is in the group `input`, which could read them all. The power and volume buttons reach Mantel through the
window manager's keys. The G15's screen works; its G-keys and macros need a helper of their own first.

**Kept by hearth-devices** (`/var/lib/hearth/hardware-state`): each screen's brightness (never put back darker than a twentieth),
the keyboard light, Bluetooth, Wi-Fi and mobile data turned off.

**Firmware** (`firmware.list`): graphics, Wi-Fi, Bluetooth, wired network, amplifiers, webcams, and Intel's sound firmware from the SOF
project. These only exist prebuilt, from their makers. The processors' own fixes are `ucode.img`, an uncompressed start-up image
that hearth-boot hands the kernel first. ALSA's use case files (which speaker is wired where) are in `/usr/share/alsa/ucm2`.

**Logs of a start that never got to the screen**: the USB stick has a small partition any PC can read (`HEARTH-LOGS`). Each start from the
stick writes "Hearth log N.txt" there every ten seconds until Hearth is on the screen (`hearth-send-logs --stick`), personal details
taken out. Nothing is sent: open the stick on another PC and attach the newest file (`tests.d/65-logs-on-the-stick.sh`).

**Firmware updates** (fwupd, `parts.d/75-firmware.sh`): Settings' Firmware & device security, as on Debian: docks, mice, SSDs and the like, from the LVFS
(the makers' own shared list). It runs only while something asks and ends ten minutes after. Nothing goes in by itself, nothing from the USB stick, nothing on
a laptop without its charger or with its battery under 20 %, and nothing is sent to the LVFS. A PC whose power goes says so in the history afterwards and offers the
update again (`docs/SYSTEM-SETTINGS.md`, "When the power goes": what the part does then is its maker's doing). The PC's own firmware (UEFI) and parts that take
theirs at a restart are only shown, on Debian too. `tests.d/76-firmware.sh` puts pretend firmware into fwupd's own pretend webcam, and cuts the power halfway: no real
part's firmware was ever written by a test.

**Sleep**: `hearth-sleep pre` and `post` run around every sleep (`/usr/lib/elogind/system-sleep/hearth`); `hearth-sleep now` sleeps
without logind. Hibernating isn't offered (`programs/README.md`).

**Written down, not built: "write here" for a clean Windows drive.** An installed Hearth opens a Windows C: read-only even when Windows was
shut down properly. A person could choose, drive by drive, to write there: in Files, right-click the drive (and in its Properties), "Let Hearth
write here", with a question that says what it means and a way back in the same place. What it needs: a picture the owner approves first; the
choice kept by the drive's own number, never by its letter, and off by default; at every start and every plugging in, the same checks as now
(`init/src/keep.rs`), so an asleep Windows (Fast Startup too), a dirty NTFS or an XFS still opens read-only and says why; never from the USB
stick; and test 73 with it on: every byte of an asleep or unclean Windows unchanged. What the Debian edition does there hasn't been compared.

**The screen goes and comes back** (a TV switched off and on, a cable): the desktop and what was open on it are there again
(`ScreenBack.qml` in Mantel; `tests.d/68-screen-back.sh`, with sleeping, on Firebox and on labwc). Not tried: Game Mode (gamescope has no screen in
the virtual PCs), and any real graphics card. The virtual 3D card is black after sleeping until the next sign-in; the plain one isn't.

**When it goes wrong**: a kernel crash restarts the PC after 10 seconds (3 in the tests); its last words are kept in the PC's own
memory (pstore) and put with that start's logs. The PC's watchdog restarts it when hearth-init hasn't answered for 45 seconds and
another minute has gone by (`hearth.watchdog=0` on the start line turns it off).

**Handhelds**: Handheld Daemon, the same version as the Debian edition, starts by itself on a handheld only (`devices/handheld-start`), not from the USB stick.
On a Legion Go it sets the power modes and limits through Linux's own drivers (`devices/handheld-lenovo-linux.patch`): the Debian edition uses
`acpi_call`, a driver from outside Linux, which isn't here. The fan curve, full fan speed, the power light and the 80 % charge limit aren't
offered that way, so its page doesn't show them. **Not tried on a real one yet.**

**The owner's PCs' parts** are in `devices/parts`, from the logs he sent; `tests.d/61-parts-covered.sh` says which has no driver.
