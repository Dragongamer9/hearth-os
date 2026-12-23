# The apps part (50, "apps")

What's here: Hearth's own apps, Hearth Browser, the app menu and what opens what, sound and video, AppImage, Flatpak and the
portals. How it plugs in: `recipes/list.d/50-apps.list` and `webkit.list` here (libraries), `recipes/build.d/ap-*.sh`,
`parts.d/50-apps.sh` (puts it in), `checks.d/50-apps.sh` with `apps/checks/apps_check.py`, `tests.d/50-apps.sh` (every app's
window, with pictures), `apt.d/apps.list`.

| File here | What it is |
| --- | --- |
| `apps.list` | Hearth's built-in apps: program, folder, kind, how it's started |
| `applications/` | their menu entries (the ones `os-bases/peppermint/build.sh` writes while it builds; the rest come from `os/system_files`) |
| `firefox` | the Firefox that Hearth Browser is, and the test AppImage's runtime: versions and sha256 |
| `flathub.flatpakrepo` | Flathub's address and signing key |
| `built.sh`, `tools.sh`, `build-all.sh` | bring what earlier runs built (several runs can go together), the build machine's tools, every library going on past one that fails (`scratch-apps.yml`) |

## Hearth's apps

Built in here is what's built in on Debian, nothing more (red flag 15). State: **in** = built and started by the checks.
The checks' latest result is in this run's `test-50-apps-full.log` and the picture `hearth-scratch-apps.png`.

| App | Program | Written in | Needs | State |
| --- | --- | --- | --- | --- |
| Hearth Files | `hearth-files-app`, `hearth-file-chooser` | Rust (iced) | Python's `hearth-files` for the file work (the Rust one isn't complete: `hosts/hearth-files-rs/PARITY.md`) | |
| Hearth Settings | `hearth-settings-app` | Rust (iced) | Mantel's helpers (Python) | |
| Hearth Store | `hearth-store-app` | Rust (iced) | curl, Flatpak, `hearth-part` (Python) | |
| Task Manager, Resource Monitor | `hearth-task-manager`, `hearth-resmon-app` | Rust (iced) | | |
| Hearth Notes | `hearth-notes-app` | Rust (iced) | git for syncing (not in the system yet) | |
| Capture | `hearth-capture-app` (and Mantel's own) | Rust (iced), QML | grim, slurp | |
| System Restore, Reliability history | `hearth-system-restore`, `hearth-reliability-history` | Rust (iced) | the slots (install part) | |
| Server mode, Hearth Ideas, Family and friends, G15 | `hearth-server-app`, `hearth-ideas-app`, `hearth-family-app`, `hearth-g15-app` | Rust (iced) | | |
| Terminal | `hearth-terminal` | Rust, web view | WebKitGTK; foot stands in | |
| Text Editor, Photos, Documents, Player | `hearth-text`, `hearth-photos`, `hearth-documents`, `hearth-player` | Rust, web view | WebKitGTK; Player: GStreamer, ffmpeg | |
| Calculator, Paint, Emoji & Symbols, Fonts | `hearth-calculator`, `hearth-paint`, `hearth-emoji`, `hearth-fonts` | Rust, web view | WebKitGTK | |
| Clock, Calendar, Notes, Weather | `hearth-time` | Rust, web view | WebKitGTK | |
| Disk Usage, System Info, Logs, Network Tools, Passwords & Keys, Printers, Welcome, Benchmark | `hearth-tools` | Rust, web view | WebKitGTK; a keyring, CUPS, SANE for theirs | |
| Write, Sheets, Slides | `hearth-office` | Rust, web view | WebKitGTK | |
| Disks (and Make a bootable USB) | `hearth-disks` | Rust, web view | WebKitGTK; udisks2, parted | |
| Recorder, Camera, Share Screen | `hearth-recorder`, `hearth-camera`, `hearth-share` | Rust, web view | WebKitGTK; ffmpeg, GStreamer with PipeWire, wf-recorder | |
| Contacts, Maps, Nearby Share, Hearth Connect | `hearth-contacts`, `hearth-maps`, `hearth-nearby`, `hearth-connect` | Rust, web view | WebKitGTK | |
| Controller Lab, Saves, Mods, Hearth Games | `hearth-gaming` | Rust, web view | WebKitGTK | |
| Hearth Browser | `hearth-browser` | Firefox (Mozilla's build), Python start | GTK 3, FFmpeg for H.264 and AAC, libpulse | |

Not here, and why: **Theater** and Game Mode's Quick Access overlay are Electron (Chromium, only sensible as Electron's
published build); **Reader** is KDE's Okular (KDE's libraries; Documents opens the same files); **Beacon** comes from its own repository
as a `.deb`; **Hearth's own Game Mode** (`hosts/hearth-rs`) is archived on Debian too (Steam's Game Mode is the games part's).

## The web view

Every "web view" row is Tauri: Rust with its pages drawn by WebKitGTK 4.1. WebKitGTK is the one huge piece (44 MB of
source, hours on a free build machine), so `scratch-apps.yml` builds it in a job of its own with ccache and BUILT carries it
to every other run (`built.sh` puts it on the list only when it's there). It's built with only what these apps use (no introspection, spell checking, gamepads, or driver for tests).

## Choices

- Hearth Browser is Mozilla's own Firefox build, as on Debian: checked against Mozilla's signature by the same
  `install-firefox`, and against the sha256 in `firefox`.
- Flatpak installs "for you" (`--user`); "for everyone" needs its system helper, which waits for polkit (session part).
- AppImages open with Files' own page: FUSE 2 and 3 are in, and the unpack-and-run way is the fallback.
- An app that can't find all its libraries is left out with its menu entry, so nothing in the menu does nothing.
