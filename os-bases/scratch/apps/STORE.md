# The Hearth Store on Hearth from scratch: every item

There's no apt and no dpkg here, and the system is read-only. This is every item in the live list (the `store` branch, Dec 26, 2026: 122 entries
and 3 test versions) and in the lists beside it: how it's put in, whether that works here, and what was missing.

**Looked at** means: downloaded from its real place, its checksum compared, and every program and library in it held against this system
(`apps/store_audit.py`: libraries it asks for, versions of the C and C++ library). That says it *can* start. What was really got, opened,
updated and removed in the started system is what `tests.d/52-store.sh` does, and its last run is named under **Tried**.

**Tried** in the started system on Dec 26, 2026: the Store's items in 52041421970, bad programs and Hearth's apps in 51966806911, an app opened as the Store closes in 52036342772, Claude in 51981188671, Home server in 52005927065, 52016685371, 52020480045, 52024152922 and 52036342772.

## How things are put in

| Way | For | Where it goes | Password | Updates | Back | Off |
| --- | --- | --- | --- | --- | --- | --- |
| `hearth-part` | Hearth's own apps, Mantel | your home folder | no | Store, Update all | `hearth-part previous`; the built-in one by itself when a copy doesn't start | to the Trash; your files stay |
| AppImage | the AI Command Center, ArtCraft's apps... | your home folder | no | Store, or the app itself | the Store keeps the one before until the new one ran | your files stay unless you say so |
| Flatpak | Flathub | for you, or for everyone | for everyone: yes | Store | - | Flatpak's |
| `hearth-extra` | programs for the whole PC (`extras.json`) | `/data/system/extras`, beside the system | yes | Store | `hearth-extra back ID` | nothing is left; what it kept stays unless you say so |
| `hearth-system-part` | Hearth's helpers that run as root | `/var/lib/hearth/system-parts` | yes | Store | the one before, by itself | the built-in one is back |
| `hearth-update` | the system's own parts (kernel, Mesa, Firebox, Mantel...) | a layer over the system | yes | Store list's `layers`; **nothing is published yet** | Settings › Updates | at the next restart |

Only the last one needs a restart; it says so and never restarts by itself.

## The table

| Items | Way | Works here? | What was missing |
| --- | --- | --- | --- |
| Hearth's built-in apps: G15, Notes, Task Manager, Capture, Family, Server mode, System Restore, Reliability, Resource monitor, Controller, File chooser, Desktop layouts, Hearth Link, Ideas, Controller Lab, Saves, Mods, Hearth Games, Calculator, Camera, Clock, Contacts, Disks, Documents, Emoji, Fonts, Connect, Player, Write, Maps, Nearby, Paint, Photos, Recorder, Share Screen, System Info, Terminal, Text Editor | `hearth-part` | yes: the copies made for Debian | the Store said none of them was made for this Hearth, so they never updated |
| The ones inside those: Calendar, Weather, Notes (Clock), Sheets, Slides (Write), Disk Usage, Benchmark, Logs, Network Tools, Passwords & Keys, Printers, Welcome (System Info), USB maker (Disks), Accessibility (Settings), Wallpapers, Sounds, AI engines (Mantel) | with the app they're in | yes | the same |
| **Mantel, Files, Settings, the Hearth Store** | `hearth-part` | **only copies that know this Hearth.** One made from bughunt before this work is merged there is refused, in words, and the built-in one stays | what makes them work here is only in the from-scratch branches |
| Hearth's Store apps: Game Fixer, Proton Manager, Imagine, Retro, Retro to Steam, Beat Maker, Forge, Listen, Bottles, 3D, Cleanup, PC Remote Play, Helper, Passwords, Cloud, Trivet, Pilot, Cooler screen | `hearth-part` | yes | they all said "Coming" and couldn't be got |
| Test versions: Trivet | `hearth-part` | yes | the same |
| Test version: Mantel 1.17.5 | - | no: made for 1.17 (on Debian 1.18 too) | - |
| AI Command Center | AppImage (Electron) | yes, through Xwayland: on Wayland its window never shows here (it waits to be drawn first; the app has to mend that) | NSS: now in the system (`recipes/list.d/58-store.list`) |
| Capture Card; ArtCraft's 17 apps; SolidCraft | AppImage | yes | nothing |
| ArtCraft | AppImage | starts; one library in it asks for JACK, which only matters for sound tools that use it | not tried |
| **Console Remote Play 1.0.0** | AppImage | **no**, and not on Debian 13 either: it was built on a newer system (glibc 2.44). Says so; the next version is offered | it has to be built on an older system |
| Hearth AI | `hearth-extra`, from its `.deb` | yes | its newest release has only a `.deb` |
| Home server, Storage and AI sharing helpers | `hearth-system-part` | yes | made for Debian: the same Python |
| Tailscale, Syncthing, Podman, Ludusavi, restic, rclone | `hearth-extra` | yes | Debian's image has them, this one didn't. Now apps to Get |
| Ollama, Jellyfin, ComfyUI, voices, and Home server's apps | their own downloads or containers, as on Debian | yes: `HOME-SERVER.md`. Voice Studio, Colibri and the graphics card: not tried | the services, Python's `ensurepip` |
| Claude (Settings › Claude, not in the list) | `hearth-claude`, Anthropic's own package in the home folder | yes: got, sign-in page, back from the browser, daily update, Claude Code, Hearth Helper. Really signing in: not tried | its daily timer; `gio-launch-desktop` for links |
| Moonlight, and everything on Flathub | Flatpak | yes | nothing |
| Windows apps, Hearth Browser | in the system | yes | nothing |
| Session (Firebox, gamescope, sign-in) | `hearth-update` | nothing to get: part of the system | - |
| Drivers (Settings › Drivers) | in the system | nothing to get: says so | asked apt |
| Boot checks, Recovery | - | no: made for how Debian starts | says what to do instead |
| Hearth Sync, Link and Music in Steam; Sync's test version | Decky | no: Decky Loader isn't here | - |
| Hearth's own Game Mode, Hearth Core | - | no: archived; Steam's Game Mode is used | - |
| Theater | - | no: its windows are drawn by Hearth's own Chromium (`hearth-electron`), which isn't here yet | that Chromium |
| Beacon | - | no: only a `.deb` from its own project | an AppImage of it would do |
| Reader (Okular) | - | no: KDE's libraries. Documents, or Okular from Flathub | - |
| Overlay | - | no: MangoHud isn't here | MangoHud |
| Remap | - | no: Input Remapper only comes from Debian | - |
| Memory | - | no: its administrator half is a Debian package, for Debian's boot menu | - |
| Hearth Buddy | - | not out yet anywhere | - |
| Any `.deb` or `.rpm` from Files or the web | - | no, on purpose: says what it is and what to use instead | offered an Install button that failed |

## Things to know

- **`also-for.json` has to be brought up to date with every merge from bughunt**: `builtIn` says what the built-in copies are as new as. Too old and the
  Store offers an update that is older than what's here; too new and one is missed until the next.
- **A copy that's refused isn't offered again**; the next version is.
- **`extras.json` has its makers' own files**, each with its size and SHA-256. Newer ones: `apps/extras_newest.py` says what's out and whether its
  maker's own list has the same checksum; a person writes it in. Or, without a new system: an `"extras"` block in the Store's signed list
  (nothing publishes one yet).
- **Going back a version has no button** for Hearth's apps and for programs beside the system; the commands above do it. A button would be a new
  look, so it needs a picture first.
- **Update all** covers Hearth's built-in apps from another PC (`--update-all`), and everything that's in the Store's window. Programs beside the system ask
  for the password, one each.

