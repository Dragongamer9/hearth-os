# Lumen

[![Lumen desktop with its blue wallpaper, Personalization settings, Files app, and bottom taskbar](assets/lumen-desktop.png)](assets/lumen-desktop.png)

[View the original full-resolution screenshot (3838 × 2158)](assets/lumen-desktop.png).

**A familiar desktop, built for Linux.**

Lumen is a Wayland desktop written in Rust and built on Smithay. It brings
together a compositor, desktop shell, and a growing collection of native apps
with one consistent design. A bottom taskbar, searchable app menu, rounded
windows, and straightforward settings make it feel familiar from the start.

The goal is a responsive everyday desktop for browsing, managing files, and
gaming—without making native Wayland and older X11 apps feel like separate
worlds.

## A desktop that feels connected

- **Your colours, throughout the desktop.** Wallpaper-derived Material You
  palettes, selectable accents, light and dark appearances, and optional
  window and workspace animations. Solid controls use the exact selected accent
  in both appearances; menu and selection highlights use soft accent shading
  in both light and dark modes.
- **Familiar window management.** Move, resize, maximize, snap, and switch
  between windows and workspaces. Fading snapshot ghosts keep transitions
  smooth while live windows redraw at their native size, without stretched UI.
- **Native apps with a shared design.** Files, Terminal, Calculator, an image
  viewer, video player, archive manager, and screenshot tool.
- **Files and file picking that match.** The native open-file picker reuses
  Files' actual interface, including its icons, navigation, and thumbnails.
- **Built-in screenshots.** Capture a screen, window, or selected area with
  an adjustable crop outline.
- **Audio settings.** Speaker volume, microphone gain and mute, and a live
  microphone level bar. Microphone testing is active only while the Audio page
  is open; samples are not saved as a recording.
- **Recorder.** Native desktop WebM recording at 30/60/120 fps, VP9 quality
  controls, optional desktop or microphone audio, and a global stop shortcut.
  See the [Recorder guide](apps/recorder/README.md).
- **Task Manager.** A native Windows 10-style system monitor with processes,
  live performance graphs, system services and End task. Open it from Start or
  press Ctrl+Shift+Esc. See the [Task Manager guide](apps/monitor/README.md).
- **Connectivity tools.** Native Wi-Fi and Bluetooth managers share the app
  colors and controls. Open them from Settings or the launcher to choose a
  network, pair a device, and manage connections.
- **GNOME cursors.** The system Adwaita cursor theme is shared by the desktop,
  native apps, and Xwayland applications.
- **Wayland and X11 together.** Xwayland integration for applications such as
  Steam, with dedicated resize handling and scaling support. Scaled X11 moves
  preserve client shadows, dialogs retain their requested title bars, and
  client-side close buttons remain clickable. Proton game icons come from
  native or Flatpak Steam's icon folders, game artwork cache, or the game's own
  X11 window icon. Steam's `STEAM_GAME` ID also identifies games with ordinary
  window classes. Icon loading and application discovery run in background
  workers; fullscreen desktop updates follow the display refresh period.
- **Mouse defaults.** Neutral speed and adaptive acceleration approximate the
  Windows pointer-precision behavior. Existing saved speed settings take precedence.
- **Display controls.** Per-display scaling, VRR modes, and HDR controls for
  supported hardware. Displays reconnect automatically after a disconnect;
  open windows stay in the session and move to a remaining screen when available.

## Shared controls

The desktop and native applications use [shared control styling](crates/lumen-ui/src/controls.rs)
for slider colors, 52×32 switches, disabled states, and button colors. Draw sliders
with `Canvas::control_slider` and switches with `Canvas::toggle`, using the current
palette's `controls()` roles. This keeps Settings, desktop sound, Videos, Network,
and Bluetooth consistent as the accent or light/dark theme changes. Native apps
also load the desktop's configured font from `appearance.font`; reopen an app
after changing that setting.

`cargo run -p lumen-ui --example controls-preview -- /tmp/controls.png` renders a
light/dark comparison sheet for visual review.

## Files shortcuts and Trash

- **Ctrl+Shift+C** copies the selected file paths as plain text (or the current
  folder when nothing is selected). **Ctrl+L**, then **Ctrl+C**, copies the
  location-bar path. **Ctrl+C** outside the location bar still copies files.
- In **Trash**, **Delete** requests permanent deletion of selected items.
  **Empty Trash…** in its context menu includes hidden items. Both operations
  ask for confirmation; permanent deletion cannot be undone.
- Files remembers its zoom level and starts at the smallest size when no saved
  preference exists.

## Videos playback statistics

In Videos, enable **Show dropped frames** in the playback controls (or press
**D**) to display player-side frame statistics. The preference is saved.
Counts describe decoded frames, frames skipped because they were late, and
frames sent to the window; they do not measure physical display drops. A new
playback or seek starts a new set of counts. Variable-frame-rate input is
normalized to the playback cadence before delivery; FFmpeg's normalization
drops/duplicates are not included in this counter (see the
[FFmpeg frame-rate documentation](https://www.ffmpeg.org/ffmpeg.html)).

## Development status

Lumen is under active development. Its appearance and behaviour are evolving,
and it is not yet a production-ready replacement for an established desktop.
Game compatibility, display behaviour, and application integration still need
real-world testing; VRR and HDR depend on the GPU, driver, and monitor.

The file chooser portal currently uses the native picker for supported open
requests. Save dialogs and requests with custom choices fall back to the GTK
portal. Flatpak Chromium's native-picker routing has been tested, but end-to-end
sandboxed file reading/document export is not yet fully verified. See the
[portal documentation](apps/portal/README.md) for details.

## Build

Build on Linux with a Rust toolchain supporting edition 2024, a C linker,
`pkg-config`, and the development libraries required by Smithay, including
GBM/EGL, libseat, libudev, libinput, and libxkbcommon. Package names vary by
distribution. Xwayland is required to run X11 applications; portal integration
also requires `xdg-desktop-portal` and its GTK backend.
Install the Adwaita cursor theme for the default GNOME pointers.
Audio controls require WirePlumber's `wpctl`; microphone testing uses
PipeWire's `pw-record` and `stdbuf` (GNU coreutils). The [Network tool](apps/network/README.md) uses
NetworkManager, and the [Bluetooth tool](apps/bluetooth/README.md) uses BlueZ
on the system D-Bus. Those services must be installed and running.
The video player uses `ffmpeg`, `ffprobe`, and PipeWire's `pw-cat` at runtime.

```sh
cargo build --release --workspace --bins
```

If using an already configured `lumen-dev` Toolbox, run the same build there:

```sh
toolbox run -c lumen-dev cargo build --release --workspace --bins
```

Linker errors such as `unable to find library -lgbm` indicate missing development
libraries in the build environment, even if runtime libraries are installed.

## Try it in a window

From an existing graphical desktop, launch the built compositor in nested mode:

```sh
PATH="$PWD/target/release:$PATH" \
  LUMEN_DEV_SPAWN=lumen-files \
  target/release/lumen --nested
```

This opens Lumen inside a window without replacing your current desktop.
The host may intercept shortcuts such as Alt+Tab; nested mode also provides
Shift+Tab for Lumen's window switcher.

For development with the configured Toolbox:

```sh
PROFILE=release sh tools/dev.sh
```

The helper rebuilds the workspace, replaces existing nested Lumen previews,
and writes its log to `shots/nested.log`. It does not restart the installed
desktop session.

## Install as a desktop session

After building, run:

```sh
sh tools/install.sh --no-build
```

The installer places Lumen and its apps in the user's data directory, installs
portal registration, and adds a **Lumen** login-screen
entry. Adding that system session entry may request administrator authorization.
It does not restart your current session. Log out, select Lumen at the login
screen, and sign in to use the installed version.

Settings are stored in `~/.config/lumen/config.toml`; see the
[example configuration](config/default.toml). Session logs are written to
`~/.local/state/lumen/lumen.log`. **Ctrl+Alt+Backspace** is the emergency exit
shortcut for the Lumen session.

## Explore the project

- [Desktop and compositor](src/)
- [Native applications](apps/)
- [Shared app and UI libraries](crates/)
- [Native screenshot tool](apps/screenshot/README.md)
- [Files-style picker](apps/picker/README.md)
- [File chooser portal](apps/portal/README.md)
- [Legacy cursor artwork and emergency fallback](assets/cursors/README.md)

Run the workspace tests with `cargo test --workspace`. The
[nested test harness](tools/test-nested.py) supports isolated compositor tests;
its virtual KWin host is test infrastructure, not a Lumen runtime dependency.
After building, `sh tools/test-layout.sh` checks live scale changes in all window
modes and simulates losing and reconnecting the last output inside a nested
Smithay window. Physical cable reconnection still needs a hardware test.
`sh tools/test-snap.sh` drags a live client to the left, right, and top edges,
releases each move grab, and checks the committed geometry and pointer recovery.
`python3 tools/test-nested.py --scale 2 -- sh tools/test-x11-windows.sh` checks
scaled X11 popup placement, modal closing, shadow-preserving movement and client
button clicks. Run it at `--scale 1.25` for fractional scaling coverage too.

Lumen's package metadata declares **GPL-3.0-or-later**. Bundled fonts carry
their own license files in [assets/fonts](assets/fonts/).
