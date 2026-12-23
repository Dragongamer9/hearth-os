# Hearth from scratch (test branch only)

> **Being worked on again (the owner, Dec 23, 2026: "Work on Hearth from scratch", then "Needs to function like a normal
> operating system").** Work lands on `hearth/scratch` (made from bughunt) and its `hearth/scratch-*` branches, never on
> bughunt or main, and nothing is released until he says so. Known and accepted: Fortnite doesn't run here (its
> anti-cheat wants a kernel and boot chain Epic recognizes, and this has its own).

**What changed on Dec 23, 2026.** The desktop is Mantel (QML, `hosts/linux/desktop/shell`) on Firebox (`hosts/firebox`), the same as
Hearth OS on Debian; Firehold and Mantel in Rust, which this used until now, are archived and stay only until the new one runs.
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

## Installing, updating and starting (the install part, Dec 23, 2026)

**The disk** (GPT): `HEARTH-ESP` (hearth-boot, each start-up entry's kernel), `HEARTH-SYSTEM-A` and `-B` (the system,
squashfs, read-only) and `HEARTH-DATA` (ext4, everything of yours; why ext4: disk.sh). `hearth-install` makes them on a PC (1 GiB, 2 x
12 GiB or 8 on a small drive, the rest); `disk.sh` makes the test disks and the USB stick, whose data partition fills the stick
at its first start (only because the stick's EFI partition has `\hearth\grow`). Hearth's partitions are always looked up on the
disk it started from, so a stick and a PC with Hearth on both are never mixed up.

**Starting**: hearth-boot (`boot/`) starts an *entry*, a folder in `\hearth`: `a`, `b`, or `g1`, `g2`... (a slot with Store updates on
top, with its own kernel when an update brought one). What starts next is in `\hearth\state` (`state/`, shared by hearth-boot,
hearth-init and hearth-update): one disk sector with a sum, written over in place, the backup first, so a power cut leaves one
whole copy. An update gets one try. It's kept only when something makes `/run/hearth/started-ok` (the sign-in screen or the
desktop is really on the screen); otherwise the next start goes back. A main one that doesn't get to the screen twice goes back to
the one before it. The start menu shows when a key is held, when asked for (`hearth-update menu`), or after a failed start.
**Secure Boot has to be off**: nothing here is signed with a key firmware knows.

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
with. This system's `os` in the list is `scratch` (`/usr/share/nimbus/version`), so nothing built for Debian is ever put in.

**The installer**: the stick starts `hearth-install-app` (`install/app`, the approved screens drawn in Rust) through the session
part's stage; "Try Hearth OS from this USB stick" is in its start menu. It's the approved page (`ui/installer.html`) with its looks,
screen rotation, Bluetooth controllers paired by themselves, the language button and hold to erase; what's added or still open is in
`docs/mockups/checklists/installer-from-scratch.md`. Making Windows smaller isn't in it: it uses space that's free already. In a
test's virtual PC only, it also says in its log where its controls are (`stops.rs`, `telling`).

**Not done**: updating hearth-boot itself (it needs a try of its own through the firmware's BootNext, or a bad one could stop a PC
starting); a page in the Store and Settings for system parts (hearth-update gives them the JSON); building and publishing
layers (nothing is published); Recovery (put Hearth back, keeping your files).

Tests: `tests.d/70-install.sh`, `tests.d/71-updates.sh` (virtual PCs, `install/vm.sh`); `tests.d/72-install-screens.sh`, which installs by
using the installer with a keyboard, a controller and a finger, each alone (`session/drive_install.py`, `install/test/hands.rs`); and the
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
- **Programs**: `qt/programs.list` has every program Mantel and its helpers start: there (`have`), another part's, or missing and what that
  means. `qt/programs.py` reads them from the source; the test fails when Mantel starts using one that isn't on the list.
- **Fonts**: `qt/fonts.list` (font files as their makers release them, pinned and checked). Prebuilt: fonts are drawn, not compiled.
- **Checked** in the started system (`checks.d/10-qt.sh`): the programs run, Python has what the helpers import, all of Mantel's QML files (but the one
  that wants QtMultimedia) load, a window is drawn with OpenGL, and Mantel itself comes up (picture: hearth-scratch-mantel.png). `qt/desk.py` starts the
  desktop for it: labwc without a screen, or Firehold until that's gone. Drawn in software on a virtual PC; no real graphics card yet.
- **`recipes/list.d/89-qt-needs.list`** repeats lines of 30-session so this part builds by itself: delete it where 30-session.list is in.
- **Left out**: QtMultimedia (one page of Settings, Boot & startup's full video, which goes on without it), Qt's Material, Universal and other
  styles, and the parts of Mantel's folder that are only for KDE, GNOME and COSMIC.

## What's Rust

Everything Hearth writes, and the Rust versions of standard parts where they're good: uutils coreutils, sudo-rs.
The kernel (Linux), the graphics drivers, sound and Steam stay what they are (C and C++, or Valve's).

**Might do later:** a Rust kernel underneath (Asterinas, which runs Linux programs, or Hearth's own made from it).
Tried on this branch on Nov 29, then put on the roadmap's Later list; it waits on real graphics card drivers.
