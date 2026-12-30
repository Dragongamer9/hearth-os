# Lumen picker

The native portal picker uses the actual Files [view](../files/src/ui.rs),
[directory model](../files/src/model.rs), [file kinds](../files/src/kind.rs), and
[thumbnail workers](../files/src/thumbs.rs) as Rust path modules. This keeps the
toolbar, breadcrumbs, sidebar, grid/list spacing, icons, colours, and thumbnail
rendering in sync without a separate copy or changes to Files. Its optional
context menu is unused; the picker does not expose file mutation operations.

The picker adds a filter selector and Cancel/Open footer. The sidebar uses the
same XDG quick-access directories and mounted devices as Files, excluding Trash.
Search is local to the current directory. Click the filter label to cycle the
portal-provided filters. Directories remain navigable under file filters.

## Keyboard and selection

- Ctrl+L selects the current location for replacement. Enter navigates; Escape
  dismisses the editor. Absolute paths, relative paths, `~`, and `~/…` work.
  Failed navigation retains the text, directory, and selection for correction.
- Location/search editing supports UTF-8, Left/Right, Home/End, Shift selection,
  Backspace/Delete, Ctrl+A, and clipboard Ctrl+C/X/V. Long text scrolls to keep
  the caret within the field.
- The first Right focuses the first item; the next Right advances to the next
  item. Single-selection requests select the focused item. Multiple-selection
  requests retain selections while moving focus; Space or Ctrl-click toggles an
  item, Shift extends a range, and Ctrl+A selects the requested item type.
- Enter or double-click opens a directory or accepts files. Ctrl+Enter accepts
  the selection. In a directory request, Open accepts selected directories, or
  the current directory when nothing is selected.
- Alt+Left/Right navigates history; Backspace or Alt+Up goes to the parent.
  Ctrl+H toggles hidden files, Ctrl+F searches, and F5 refreshes.
- Sorting, refreshing, and changing filters retain selected paths still visible
  in the result. Selection does not transfer to unrelated indices.
- Escape outside an editor, Cancel, or closing the window cancels the request.

## Portal contract

[The protocol](src/protocol.rs) is unchanged: `lumen-picker --request JSON`
receives the request in argv and emits one JSON response to stdout only on
acceptance. Cancellation emits nothing. Paths remain raw Unix byte arrays;
display labels never replace response paths. Acceptance revalidates the selected
paths against the requested type and active filter. No host installation or
session restart is needed to build or test.

## Verification

From the workspace root, inside the existing development toolbox:

```sh
toolbox run -c lumen-dev cargo test -p lumen-picker -p lumen-portal
toolbox run -c lumen-dev cargo build --release -p lumen-picker -p lumen-portal
```

[Tests](src/tests.rs) cover glob/MIME filters, directory selection, missing
files, keyboard selection, sorting, raw filename bytes, location/history,
search, grid/list hit testing and scrolling, and actual shared thumbnail output.
[Editor tests](src/editor.rs) cover UTF-8 selection, deletion, and paste.
End-to-end portal cancellation and response tests are run by the coordinating
session against the release binaries.

Render the actual UI without a compositor or any host input:

```sh
toolbox run -c lumen-dev env \
  LUMEN_PICKER_SHOTS=/tmp/lumen-picker-review \
  XDG_CACHE_HOME=/tmp/lumen-picker-review/cache \
  cargo test -p lumen-picker tests::offscreen_visual_review -- --ignored --exact
```

This opt-in test writes grid, list, minimum-window, HiDPI, and long-location PNGs
to the specified directory. It uses disposable fixture files and the shared
thumbnail workers. The fixtures are removed when the test completes.
