# Legacy Lumen cursor artwork

Lumen now uses GNOME's system **Adwaita** cursor theme by default, including
for native apps and Xwayland. Existing `Lumen` and former Breeze defaults
resolve to Adwaita; unrelated installed theme choices are preserved. Startup
does not generate or export a custom theme, and the installer no longer
installs one. Install Adwaita through your distribution's cursor-theme package.

The artwork below remains available as an emergency fallback if a cursor shape
cannot be loaded from either the selected theme or Adwaita, and as an optional
standalone exporter for the legacy assets.

Original GPL-3.0-or-later artwork, designed for Lumen. No KDE/Breeze assets,
inheritance, generator, or runtime dependency. The source of truth is
[`src/cursor/theme.rs`](../../src/cursor/theme.rs): code-native SVG paths on a
24-unit grid, rendered with resvg/tiny-skia into premultiplied ARGB pixels.
Black silhouettes, white rims, rounded corners and round line caps provide
contrast on light and dark backgrounds. Hotspots are explicit design coordinates.

All 36 CursorIcon roles are provided. Wait and progress have twelve 75 ms frames;
progress retains the arrow hotspot. Each of the eight directional resize cursors
has an edge stop; axis/diagonal resizing and row/column splitting are separate.
Pointer, open hand and closed hand have different silhouettes. Move/all-resize/
all-scroll intentionally share the four-way arrow; help/dnd-ask share a question.

Generate a real XCursor theme and optional light/dark contact sheet (no install):

```sh
toolbox run -c lumen-dev cargo run -p lumen --example cursor-theme -- /tmp/Lumen shots/lumen-cursors.png
```

The exporter writes index.theme, multiresolution binary XCursor files, and relative
symlinks for standard CSS/Wayland names, X11 names and common toolkit hashes. It
uses no external xcursorgen tool. Sizes range from 16 to 128 physical pixels;
frames and hotspots are encoded for each size. The compositor renders exact
requested sizes for these legacy assets instead of upscaling a bitmap.

Optional exports carry a Lumen ownership marker; uninstallation only removes a
marked legacy theme. XCURSOR_THEME and XCURSOR_SIZE propagate the selected system
theme to session activation, X11 resources, and XSettings. No global GTK/GNOME/KDE
preferences or default-theme symlinks are overwritten. Default migration happens
in memory without rewriting the user's config.

Tests cover premultiplied pixels, contrast, clipping, distinguishable silhouettes,
scaled hotspots, animation, XCursor parsing/roundtrip, export and relative aliases,
nearest-size selection and default migration.
