# Screenshot

Lumen's native screenshot app uses the compositor connected to its Wayland
display. No external screenshot application is required.

Choose **Area**, **Window**, or **Screen**, then **Capture**. Area selection
remains open for review: drag inside the outline to move it, drag any of its
eight handles to resize, and choose **Capture** or press **Enter** to save.
**Reselect** / **R** starts over; **Cancel**, **Escape**, or right-click cancels.
Window mode also requires confirmation. Screen mode captures the display under
the pointer immediately. Capture controls and the pointer are omitted from PNGs.

Saved captures appear in the app with **Open image** and **Open folder** actions.
The UI supports Tab/Shift+Tab focus, arrow-key mode selection, and Enter/Space
activation. A mouse action requires a matching press and release inside the same
enabled control. The crop toolbar has larger hit targets than its visible handles.

The app saves to `Pictures/Screenshots` (or `$XDG_PICTURES_DIR/Screenshots`).
Image clipboard copying, annotation, and a custom save-location dialog are not
implemented. Save paths and failures remain visible in the app.

## Verification

```sh
toolbox run -c lumen-dev cargo test --workspace --offline
toolbox run -c lumen-dev cargo build --release --workspace --offline
capture_dir=$(mktemp -d)
LUMEN_TEST_CAPTURE_DIR="$capture_dir" \
  LUMEN_DEV_SPAWN='target/release/lumen-calculator & sleep 0.4; target/release/lumen-screenshot' \
  target/release/lumen --nested
cat "$capture_dir/result"
```

The opt-in nested GPU regression checks real PNG crops against full-image pixels
at 1×, 1.25×, and rotated 2× outputs, including nonzero/negative output origins.
It exercises crop movement/resize, review-before-save, toolbar capture/cancel,
Escape/right-click cancellation, and selected-window dimensions. It also saves
selection UI images for visual inspection and checks that toolbar texture sources
cover the full HiDPI buffer instead of stretching a cropped logical-sized source.
Physical mixed-DPI multi-monitor and HDR capture still need hardware testing.

To open the current build interactively:

```sh
PROFILE=release LUMEN_DEV_SPAWN='lumen-screenshot' sh tools/dev.sh
```

Compositor changes apply immediately in this nested preview. An already-running
login session must be restarted to load a newly installed compositor; rebuilding
or reinstalling alone does not replace the running process.
