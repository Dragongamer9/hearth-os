# Live wallpapers

A Hearth Store app (people Get it; never built in) that plays Wallpaper Engine's wallpapers, and your own videos and
pictures, behind Mantel's icons. The owner, Dec 26, 2026: "can we make an app that plays Wallpaper engine wallpaper?",
"Yes let's do the wallpaper engine deal." This page is about the player, `hosts/hearth-live-wallpaper`; the app's pages
(three approved boards, Dec 26) come on top of it, in `hosts/hearth-ui`, and talk to it over JSON only.

**Status: being built.** What has really been tried is under "What was tried".

## What it's built on, and why

[frame-rust](https://github.com/aliumutidiz/frame-rust) 3.3.0, its libraries, unmodified, at exactly commit
`f2ddd42d200d60a9e3ce2eda7160db099b7824b3`, with Hearth's own player on top.

| Looked at | Found (Dec 26, 2026) | |
| --- | --- | --- |
| frame-rust 3.3.0 | Rust. Scenes, videos, web pages, sound. Has a Linux side since 3.0, with a background layer made for Hyprland, so GNOME isn't needed. **GPL-3.0-only** since after 2.5.0 (before that MIT or Apache-2.0) | used |
| our own on hearth-ui's wgpu | Reading the packages is a week; Wallpaper Engine's shader language, effects, particles, puppets and scripts are what frame-rust has 1.5 MB of source for | no |
| wallr 0.12 (MIT) | Pictures, GIFs and videos on the background layer. No scenes, no web pages, and frame-rust has that layer too. Only its README and manifests were read | no |
| linux-wallpaperengine (GPL-3.0) | C++. Its license would allow it; the owner wants Rust | no |

**Its license decides one thing**: Hearth's crates are GPL-3.0-or-later, so they may be combined with it, but the result
is GPL version 3 only. So the player is a program and crate of its own. Nothing else of Hearth's links it.

What was checked in its source, by reading and searching it (not by running it on a network):
- Its authors say the file readers and the shader translation are their own, written from format notes, and that nothing
  of Wallpaper Engine's is in it. Its rules for contributors say so too, and nothing found contradicts it. That can't be
  proved from outside.
- No telemetry was found. Its updater, Workshop browser and YouTube parts are in programs of its own that aren't used.
  One library it shares has an internet client, for album covers: nothing here calls it, CI proves it isn't in the
  finished program, and the player's box has no network anyway.
- Its readers check every length and have size limits (a texture at most 256 MB unpacked, a package's list 250,000 names).
- On compositors other than Hyprland it only pauses for a focused full-screen window, never a maximized one. Hearth
  decides pausing itself (`cover.rs`).

**The source that's built is proved each time** (`tools/check-pin.sh`): the commit in `FRAME-RUST.pin`, `Cargo.toml` and
`Cargo.lock` must be one and the same, everything else must come from crates.io with its checksum, the build is
`--locked`, and the unpacked source must be that commit with no file changed.

License: GPL-3.0-only (`LICENSE`). Credits and where to get every source: `NOTICE`, also `hearth-live-wallpaper license`.

## How it works

- **One process decides** (`daemon.rs`). It draws nothing. It starts a player per screen, pauses them and answers.
  With nothing chosen it ends.
- **A player per screen, each in a box** (`sandbox.rs`, bubblewrap): no network, a home folder that holds only that
  wallpaper (read only) and its own cache, no session bus. Your Steam sign-in, passwords and files aren't there to read.
  A web page is also in WebKit's own sandbox. Without a sandbox on the PC, web wallpapers don't play at all.
- **Wallpaper Engine**: it reads what Steam already downloaded, in every Steam library (Debian's Steam and the Flatpak).
  Of Steam's own files it opens only `libraryfolders.vdf`. It never signs in, reads a token or downloads anything.
- **Windows-program wallpapers never run.** The list says so.
- **Under the icons**: a player is on the background layer, above Mantel's own wallpaper, which stays there, still. If a
  player stops for any reason, the normal wallpaper is simply uncovered. Icons, blocks and widgets are a layer above.
  Mantel (`LiveWall.qml`) reads `$XDG_RUNTIME_DIR/hearth-live-wallpaper.json`: which screens have one, its main color, a
  still picture for the glass. When Mantel starts again it asks the player to go above again.
- **It pauses** when a game or full-screen window covers it, a maximized window covers it, on battery (each has a
  switch), and always when the screen is locked or off. After 20 seconds a paused scene gives its graphics memory back.
- **A wallpaper that fails twice** within ten minutes, or takes over 3 GB, steps aside until you choose it or Try again.
  Your choice stays saved, the reason is kept, and you're told once.
- **Settings**: `~/.config/nimbus/live-wallpaper.json`, through `settings_file.rs` (red flag 9).

## The commands (JSON)

`hearth-live-wallpaper help` lists them. `list` and `options ID` read; the rest ask the running player, over
`$XDG_RUNTIME_DIR/hearth-live-wallpaper/socket`, one JSON object a line, one answer a line, `{"ok": false, "error": "..."}`
in plain words when it can't.

`state` gives, per screen: what's wanted and playing, why it's paused (`paused`, and `paused_why` in words), pictures a
second and how long each takes, memory, processor and graphics card seconds (`gpu_seconds` is null when the driver
doesn't say, as NVIDIA's doesn't), its list and when each is due, `problem` or `stepped_aside` with the reason.

Starting settings, until the owner says otherwise: sound off, 30 pictures a second, pause on battery, in games and when
covered.

## What it can't do

- The frame limit is for scenes and web pages. A video plays at its own rate.
- A web page's sound is on or off; its volume can't be set. The title and cover of what you're listening to aren't given
  to wallpapers. Clicks aren't passed on; the pointer's place is.
- Live2D models, and one wallpaper across two screens, aren't in it yet.
- Not every scene looks exactly as in Wallpaper Engine (frame-rust says so too).

## What was tried

Nothing yet.
