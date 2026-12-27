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

**What "works" means here**: its window came, stayed for six seconds, and changed when a key was pressed or the mouse clicked; a command answered `--version` or `--help`; a service
stayed up for eight seconds. Not: that everything in it works. Signing in, sound, a camera, a game, printing: not tried. The graphics are a virtual PC's (Mesa); **Nvidia isn't
tried at all**.

The test is `test/convert.py` (`.github/workflows/scratch-convert.yml`), in a virtual PC with Hearth from scratch in it.

## Known, and not solved yet

- **A light app gets no caches made**: settings of GTK apps (their "schemas") aren't put together, so most GTK apps go on to their own little system. That works, but it's bigger than it has to be.
- **A command that's only made by a package's script** isn't there in a light app (VS Code's `code`; its window is).
- **The box has the PC's own network while it gets things.** It should reach the package servers only.
- **A small system is the newest its distribution publishes** when it's first needed. The design has one a month, named in the Store's signed list.
- A service isn't started by Hearth's service manager yet, only tried. One that needs full rights over the PC isn't started at all.
- Updates, asking for the maker's licence, the search by name: not built.
