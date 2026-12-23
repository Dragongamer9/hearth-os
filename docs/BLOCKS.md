# Blocks: the one block system (the Mantel overhaul)

Approved Dec 12, 2026 (boards `docs/mockups/mantel-overhaul/`, checklist `docs/mockups/checklists/mantel-overhaul.md`).
The desktop, the bar and dock, the lock screen, Game Mode, Today, quick settings and apps' pages are made of the same
blocks: one format, one catalog, one grid, one set of keys and one undo/redo, per room.

## Where things are

- The rules (no Qt, tested by `hosts/linux/test/test_blocks.py` with node): `hosts/linux/desktop/shell/blocks.js`:
  the file format, the catalog (each block's own sizes and kind), the grid that fits each screen (`fit`), placement
  with no overlaps (`findSpot`, `makeRoom`, `moveTo`, `resize`, `alignLines`), sizes (`snapSize`, `sizeStep`,
  `tooSmall`), smart stacks (`makeStack`, `turn`), undo/redo (`history`, `remember`, `undo`, `redo`) and the keys
  (`keyAction`, `nearest`).
- The store: `BlockStore.qml` (`~/.config/nimbus/blocks.json`, merged in through SettingsWriter: atomic, `.bak`).
- A room's desktop: `Blocks.qml` (one `BlockWindow.qml` per block, Bottom layer, Liquid Glass through Frame.qml),
  what a block shows: `BlockFace.qml`, the editor: `BlockEditor.qml`, a room drawn small: `RoomMini.qml`.
- One edit system (the owner, Dec 22, 2026: "everything needs to be under the new one"). Every way in opens one of these:
  - `BlockEditor.qml`: a room's desktop, Today, the lock screen and whole-screen layouts (Build anything:
    `ScreenEdit.qml` keeps them in screen.json and lock-screen.json as before, `BlockInspect.qml` is everything about the
    picked block, `MadeCard.qml` a block your AI made).
  - `BarDockEdit.qml`: the bar, the dock and the panels, over the real ones (`BarItemsEdit.qml`: each item's look, what it
    shows and does; `BarDraft.qml`: what a change does, kept in bar.json).
  - Quick settings edit in their own panel (`QuickAccess.qml`), Mantel's own app windows in `AppBlocksEditor.qml`.
  - All have Describe it built in (`SayBox.qml`), Undo and Redo.
- Rooms: `ActivitySwitcher.qml` ("Where are you?"), `RoomPeek.qml` (the room chip's peek), `RoomAsk.qml` (the
  walk-in question); walk-in rules in `activities.js` (`rules`, `matchRule`, `ruleStopped`) and `Activities.qml`.

## The file

`~/.config/nimbus/blocks.json`, one top-level key per block so a change merges in alone:

- `"b:<room>|<surface>|<id>": {kind, page, x, y, w, h, float, items, cfg, from}`: x, y, w, h in grid squares;
  `float`: may sit over other blocks (nothing else overlaps); `items`: a smart stack's blocks; `from`: where the
  one-time move found it, with the record it came from.
- `"s:<room>|<surface>": {pages, density}`; `"moved": {"<old file>": "<when>"}`.
- Rooms are activities.js ids (`default` is Desk; `*` is every room). Surfaces: `desktop`, `bar`, `dock`, `lock`,
  `gamemode.home|library|quick`, `today`, `quick`, `app.<app>.<page>`.

## The one-time move (red flag 9)

`hearth_blocks_move.py run` (once each session, by BlockStore.qml) moves widgets.json, screen.json, lock-screen.json,
bar.json, game-mode-ui.json's blocks and `apps/<app>.json` layouts into blocks.json. The old files are never changed or
deleted; each gets a `FILE.pre-blocks.bak` copy first. No widget is lost (one this Mantel can't draw becomes a `kept`
block with everything it had). A file that can't be read is left alone and tried again next time; if blocks.json
itself can't be read nothing is written. Until the move has run (or if widgets.json couldn't be read) the 1.14
widgets draw the desktop as before.

## Keys (every editor)

Controller: A pick up / put down · D-pad a square (or the next block) · LB/RB smaller / bigger · X its options ·
Y the blocks · View undo, hold: redo · B done, twice: put back. Keyboard: arrows, Shift+arrows, Enter, Delete,
Ctrl+Z, Ctrl+Shift+Z, Esc. Mouse and touch: drag, the grips (40 px) on every side, drop one block on another for a
stack. hearth-pad sends the controller's buttons to the editor as they are (keys "block editor", like Firehold).
