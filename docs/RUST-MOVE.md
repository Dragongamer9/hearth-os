# Hearth's own programs, from Python to Rust

The owner, Dec 26, 2026: "Do it make it all rust except the ones that don't need to be done". One program,
`hosts/hearth-helpers` (one file, `hearth-helpers`), acts as each helper by the name it's started with. The Python ones
stay until the owner says they can go; nobody who calls them changes anything.

## Which one runs

`desktop/shell/hearth_rust.py` (and `hearth_rust.sh` for shell scripts), the first thing each moved helper does:

1. `hearth-helpers` is beside it, runs here (asked once per copy) and knows this helper: it becomes the helper.
2. Not there, damaged, for another processor, or it failed as this helper since you signed in: the Python one goes on.
3. The Rust one crashes: a helper that does one thing is answered by the Python one in the same go, with nothing printed
   twice. One that stays (the controller) is watched by a small keeper: however it dies, the kernel closes its devices,
   which lets go of every key, button and held controller, and the Python one starts at once. Stuck for 5 seconds counts as dead.

`HEARTH_HELPERS=python` in the environment goes without Rust.

## The programs

Lines: the Python one's. Numbers: Python → Rust as Hearth starts it (through the switch, which still starts Python for a
moment), then Rust alone (what's left when the Python goes); CI's machine.

| Program | Lines | Who uses it | Status | Numbers |
|---|---|---|---|---|
| hearth-posture | 115 | Firehold.qml (Couch, a hidden preview) | Rust written, not proven yet | |
| hearth-kbd-lights | 148 | KbdLights.qml | Rust written, not proven yet | |
| hearth-screen-power | 48 (shell) | IdlePower.qml, Server mode, hearth-core | Rust written, not proven yet | |
| hearth-files | 4,667 | Files (Rust and QML), Mantel's desktop, Briefcase, the file chooser | Rust written, never compiled: most commands. Still answered by the Python: `places`, `this-pc`, `installed-apps`, `app-sizes`, `cdrive`, `recent`, `search`, `compress`, `extract`, `compare`, `clip-*`, `thumbs`, `eject`, `mount`, `unmount`, `appimage-menu-add`, `net-*`, `devices-refresh`, `account-open`, `sort-*`, `home-blocks`, `pictures-seen`, hearth_files_extras' commands, and everything about `hearth://` | |
| hearth_settings_io.py | 444 | SettingsWriter.qml, nimbus-session, shell scripts (Python programs keep importing the Python file) | Rust written, never compiled | |
| hearth_drive_letters.py | 515 | WinTools.qml, nimbus-session, the shell's Windows commands (Disks and Python programs keep importing it) | Rust written, never compiled | |
| hearth-menu | 228 | Settings › App menu editor | Rust written, never compiled | |
| hearth-notify | 100 | Settings › Notifications | Rust written, never compiled | |
| hearth-phone | 150 | Settings › Phone, Quick Access | Rust written, never compiled | |
| hearth-printq | 173 | Settings › Print queue, Scanners | Rust written, never compiled | |
| hearth-saves | 100 | Settings › Saved Games | Rust written, never compiled | |
| hearth-services | 145 | Settings › Background services | Rust written, never compiled | |

## Where the Rust one does something else on purpose

Each has a test in `hosts/hearth-helpers/test/test_files.py` ("OwnPromises", "OtherDrive") or in the module, except
where it says so. The Python ones still do it the old way.

| What | The Python one | The Rust one |
|---|---|---|
| Moving to another drive | deletes the original right after copying: a power cut then can lose both | deletes it only once the copy is on the drive (no test can cut the power; that nothing is deleted before that step is tested) |
| Moving something that can't all be copied (a pipe, a link onto a FAT stick, a file still being written) | leaves that out and deletes the original | keeps the original and says so (`kept`; Files doesn't show it yet) |
| Replace, when one is a file and the other a folder | deletes the old one first | the old one waits beside it until the new one is whole |
| A name taken at the very last moment | can write over it, or delete it while cleaning up | takes the next free name |
| Deleting a folder with another drive open inside it | empties that drive | says it's in use (no test yet) |
| Adding or removing a bookmark | drops other programs' network bookmarks | keeps every other line |
| Bookmarks, default apps or settings that are there but can't be read | treats them as empty and writes over them (bookmarks, default apps) | says so, changes nothing |
| A crash in the middle of a copy or move | | says it stopped; the Python one doesn't do it a second time |

The same "can't be read isn't empty" fix is in hearth-core's `settings_file.rs`, which every Rust app uses.

## Not moved, and why

| Program | Why |
|---|---|
| hearth-pad's `--plasma`, `--osk`, `--gnome` and `--cosmic` | KDE Plasma, GNOME and COSMIC are retired; those modes stay in the Python file, which runs them itself |
