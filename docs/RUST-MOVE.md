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
| hearth-home-server | 4587 | Settings › Home server, Quick Settings, Game Mode's Quick Access, Server mode | Half in Rust, tested side by side (below); the rest answers from the Python one | |
| hearth-flatpak | 283 | Settings › Apps, Files, hearth-store | Rust, tested side by side | |
| hearth-flatpak-perms | 173 | Settings › Apps › App permissions | Rust, tested side by side | |
| hearth-server-mode | 2170 | Server mode's dashboard, Settings, Quick Access, Hearth Link | Written in Rust, not built or tested yet (below) | |
| hearth-server-apps | 1659 | Settings › Home server, Server mode, Quick Access | What looks and what saves a choice is in Rust, not built or tested yet (below); every container command answers from the Python one | |
| hearth-store-units | 118 | Mantel, a few seconds after it starts | Rust, tested side by side | |

## Not moved, and why

| Program | Why |
|---|---|
| hearth-pad's `--plasma`, `--osk`, `--gnome` and `--cosmic` | KDE Plasma, GNOME and COSMIC are retired; those modes stay in the Python file, which runs them itself |

## The home server, the Store and services: what's moved and what's next

**hearth-home-server.** In Rust: `status`, `quick`, every `set` but the four AI app switches, shares, people, the backup
jobs' settings, backups from other devices, `drives`, `format-plan`, `format`, `apply`, passwords, share links, drop-off,
alerts, Show log, `ts-status`, `ts-ping`, `ts-start`, `ts-logout`. The program decides from the command alone, before it reads or runs anything;
all others go to the Python one: AI pictures, voices, Voice Studio and Colibri (install, switch, run, remove), the media and
AI service's install and removal, models, folder sync, Tailscale's sign-in and sending, a new backup, restoring, Files' scan and clean-up, Safety,
gaming, family. So the Rust one has no command that stops, removes or changes a server app or a container; a test says so.
- Everything that needs root still goes through `hearth-home-server-helper` (Python, unchanged), which checks it all again.
- Once root was asked for a change, a crash says "That stopped before it finished" instead of doing it again in Python.
- Different on purpose: link and web password files are private (0600) from their first byte (the Python one tightens them after writing);
  a share name in a hand-edited file that's missing no longer crashes the page.
- Stand-ins answer for pkexec, systemctl, findmnt, lsblk, tailscale, hearth-link, journalctl, podman and docker. Changing commands are
  compared word for word, in order; the ones that only look aren't compared, only what comes of them.

**hearth-server-mode.** In Rust: everything the dashboard asks for and does (`dash`, `summary`, `ithil-brain`, services, power,
idle power, switching, countdown, requests, the ad blocker's, cache's and rules' switches) and the `agent` that stays. Still the Python one's: what the PC
starts in (`start-in`, `start-mode`, `session-check`), the PIN, the web page (`serve`), and starting, showing, restarting or putting Ithil to sleep.
- Ithil's log is an SQLite file: the program carries SQLite itself (the `rusqlite` package; SQLite is public domain), opened read only.
- Two faults found while moving it. Fixed in both: the Server apps tile never counted a running app (it looked for "running", they say "active").
  Also fixed in both: with a drive record over 6 hours old, every ask (every 4 seconds) started another look at the drives until the first was done;
  now at most one in 30 minutes.

**hearth-server-apps.** In Rust: `list`, `quick`, `logs`, `set`, `opt`, `password`, `https-renew`, `worlds`, `worlds-set`, `ntfy`, `ntfy-set`. Still the
Python one's: everything that starts, stops, installs, updates, removes, backs up or restores an app (`run`, `stop`, `install`, `update`, `job`, `remove`,
`world-backup`, `world-restore`, `worlds-run`), and `https`, `ntfy-test`, `ntfy-forward`.
- The list of apps and their services is made from the Python one's (`catalog.json`, `units.json`); a test fails when they differ.
- Different on purpose: when the saved passwords' file is damaged, the Rust one refuses to save a password and says so. The Python one starts the
  file over with only the new password, which loses the other apps' passwords and Immich's database key. **Not fixed in the Python one yet.**

Next, by how much it would save on a PC that's always on:

| Program | Lines | Runs | Why it's where it is |
|---|---|---|---|
| hearth-home-server-web | 380 | all the time while Files on the web or a link is on | Serves files to others: needs its own path and sign-in tests |
| hearth-vnc | 1454 | all the time while Remote desktop is on | Encryption and the keyring; needs a real desktop |
| hearth-ai-share | 1192 | all the time while AI sharing is on | |
| hearth-server-apps, the rest | 1659 | `run` for each server app, all the time | Containers with people's data: only with every podman command compared first |
| hearth-remote-desktop | 1254 | on demand; `awake` during a stream | Its `quick` is already in Rust, inside Home server's |
| hearth-briefcase | 2359 | `autosync`, only when a Briefcase wants it | Copies and encrypts files |
| hearth-winapps, hearth-debbox, hearth-store, hearth_store_extras.py | 1205, 904, 508, 412 | on demand | |
| hearth_accounts.py, hearth_model_store.py, hearth-ai-check, hearth-secrets, hearth-room-pc | 1407, 1309, 616, 286, 345 | on demand | hearth_accounts.py and hearth_model_store.py are also loaded by Python programs that stay for now |
| hearth_net.py | 218 | inside ten others | In Rust as `src/common/net.rs`; the Python file stays for the ones still in Python |

## The system's own Python (os/system_files, os/live, os/recovery)

What each program may do as root, and who may run it: [ROOT-PROGRAMS.md](ROOT-PROGRAMS.md).

None is moved. Stock taken only; no tests or recorded behaviour yet. Nothing here may be switched to Rust before that.

| Kind | Programs |
|---|---|
| Root through pkexec, asked by a page | hearth-admin (3490), hearth-home-server-helper (4169), hearth-storage-helper (1076), hearth-hwset (1077), hearth-memory (1259), hearth-files-admin (346), hearth-firewall (476), hearth-sysset-admin (402), hearth-usb (675), hearth-server-dns (807), hearth-server-rules (633), hearth-ai-share-helper (150), hearth-link-firewall (143), hearth-lights-admin (41), hearth-hwinfo (190), hearth-dvd-decoding (228), hearth-decky (1633) |
| Starting, signing in, updating, recovering: last, and only on the owner's word | hearth-boot-guard (366), hearth-boot-first (90), hearth-boot-look (335), hearth-login-screen (799), hearth-session-start (131), hearth-greeter-pad (169), greeter-info (199), hearth-signin-setup.py (223), hearth-fingerprint-pam (228), hearth-machine-fit (548), hearth-home-repair (303), hearth-hosts (151), hearth-oem-account (286), hearth-clean-install (726), hearth-update-mirror (779), hearth-steamos-update (152), hearth-system-part (555), hearth-part (329), hearth-flatpak-setup (209), both hearth-recovery (376, 1794), recovery-pad (196), hearth-install (1652), hearth-autoinstall (128), hearth-live-prep (250), hearth-takeover (290), hearth-space (1128) |
| As you, or small services | hearth-app-kinds (641), hearth-import (1096), hearth-steam-import (443), hearth-disc-notify (240), hearth-diskguard (133), hearth-dns-client (228), hearth-game-card (167), hearth-screen (346), hearth-screen-psr (309), hearth-send-to-tv (162), hearth-askpass (45), hearth_askpass.py (88), pinentry-hearth (126), hearth-browser (177), install-firefox (225), hearth-pad-held (69), hearth-wallpaper (55) |
| Experimental (several people on one PC) | hearth-seats (2009), hearth-seat-input (172), hearth-coop (1953) |
