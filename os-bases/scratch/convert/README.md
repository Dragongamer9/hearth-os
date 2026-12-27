# Other systems' packages as a `.hearth`: the proof

`hearth-convert` makes a `.deb`, an `.rpm`, an Arch package or one of Nix's into Hearth's own package, and tries it. The design is in `../apps/HEARTH-PACKAGE.md`
("Converting"). **It's a proof**: no page leads to it, it's in no system, and nobody but a test has used an app it made.

| File | What |
| --- | --- |
| `src/read.rs` | reads a `.deb`, `.rpm`, Arch package without running anything of it |
| `src/words.rs` | what it brings, what its scripts would do, what can't come along, what's no app at all |
| `src/boxed.rs` | the closed box: the distribution's own tools and the makers' scripts run in it, as nobody on the PC |
| `src/get.rs` | the distribution's smallest system, as it publishes it, each part checked |
| `src/main.rs` | the steps: get, light, tried, its own little system, tried, packed |
| `src/view.rs` | what an app sees when it runs (bubblewrap) |
| `src/screen.rs` | a screen nobody sees: does the window come, does it answer a key or a click |
| `src/package.rs` | the one file: written, signed, checked |
| `src/installed.rs` | put in by one write, one press back |

**What "works" means here**: its window came, was left alone until it had settled, and then changed somewhere else than where it moves by itself after a key or a click; a command
answered `--version` or `--help`; a service stayed up for eight seconds; one without a window answered as a web page. The pictures were looked at by hand too, and three that had passed
were struck out by that (the test was made stricter for it). Not shown: that everything in an app works. Signing in, sound, a camera, a game, printing: not tried. The graphics are
a virtual PC's (Mesa); **Nvidia isn't tried at all**. Nobody has used one of these on a real PC.

The test is `test/convert.py` (`.github/workflows/scratch-convert.yml`), in a virtual PC with Hearth from scratch in it.

## Sixty-one packages, Dec 26, 2026

Runs 52037826288, 52042228443 and 52044478750. **46 work** (13 light, 33 with their own little system), **5 are refused as they should be**, **8 don't work**, **2 can't be told**.

| From | Works light | Works with its own little system |
| --- | --- | --- |
| Makers' `.deb` | 1Password, VS Code | Discord, Zoom; HP's printer tools (only that a command answers: the driver stays behind) |
| Debian | Firefox, Thunderbird, HandBrake, Syncthing (a page), nginx (a command) | OBS, Blender, GIMP, LibreOffice, VLC, Inkscape, Audacity, Kdenlive, qBittorrent, FileZilla, RetroArch, Node (a command), Piper (its mouse service is Hearth's own) |
| Fedora | | OBS, GIMP, LibreOffice, Kdenlive, Krita, Wireshark, Dolphin; Zoom's own `.rpm` |
| Arch | | OBS, LibreOffice, Firefox, Telegram, mpv, Prism Launcher, Proton VPN (the window; no VPN was connected), Neovim and btop (commands) |
| Nix | VS Code, Slack, Spotify, Signal, Obsidian, Blender | |

| Refused, in words | Why |
| --- | --- |
| Steam (its `.deb`, and Arch's) | it's in the Hearth Store |
| v4l2loopback | a driver |
| Epson's printer driver | a part of printing |
| Plasma | a desktop |

| Doesn't work, or can't be told | Why |
| --- | --- |
| TeamViewer | its window ends at once; it has a service of its own that wants full rights |
| Docker | the same. Podman is in the Store |
| Minecraft's own launcher | wants a library Debian 13 doesn't have any more. Prism Launcher works |
| Lutris | Debian 13 doesn't have it |
| GNOME Boxes | opens, but can't reach the program that runs its virtual PCs |
| Discord from Nix | opens and crashes while it loads. The `.deb` works |
| Proton VPN from Nix | Nix's own list couldn't build it that day. Arch's works |
| RustDesk from Nix | has to be built here, and that failed |
| Heroic from Nix | opens; no key or click was seen to change anything |
| Element from Nix | opens, and asks about passwords: the test's screen has no keyring. A real session has one |

**Room**: the shared small system is 861 MB for Debian, 948 MB for Fedora, 1,292 MB for Arch, once. Each app comes on top (2 MB to 1.5 GB). Nix's apps carry
everything themselves: 1.2 to 4.5 GB each, and the graphics driver once (0.3 to 0.9 GB). As signed files they're smaller: Debian's small system is 327 MB.

**One signed file, one press back**: 26 checks, all right (`FILE` in the same runs). Made, signed, checked, put in and started from the file; a changed or cut off one refused; a newer
one put in and gone back from with one press; one from another PC not put in without a yes; there again after a restart; a damaged one left out and said while the others go on; taken off
without a trace. The restart was made by closing everything, not by restarting the PC, and no power was cut during the one write.

## Known, and not solved yet

- **A light app gets no caches made**: settings of GTK apps (their "schemas") aren't put together, so most GTK apps go on to their own little system. That works, but it's bigger than it has to be.
- **A command that's only made by a package's script** isn't there in a light app (VS Code's `code`; its window is).
- **The box has the PC's own network while it gets things.** It should reach the package servers only.
- **A small system is the newest its distribution publishes** when it's first needed. The design has one a month, named in the Store's signed list.
- **The window that came isn't judged for what it says**: an app that only shows an error box counts as one that answers. The pictures have to be looked at.
- **A download place can say "too many"** (it did): there's a second one for each small system now.
- A service isn't started by Hearth's service manager yet, only tried. One that needs full rights over the PC isn't started at all.
- Updates, asking for the maker's licence, the search by name: not built.
