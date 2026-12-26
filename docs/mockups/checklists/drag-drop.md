# Drag and drop, everything customizable: the desktop and every app (approved Nov 26, 2026; source: hearth-workspace hearth/mockups/1.18-desktop-drag-drop)

Mockups: drag-drop/drag-drop-1.png, drag-drop/drag-drop-2.png, drag-drop/drag-drop-3.png
Release: next

The owner (Nov 26): "the blocks for the Desktop lay out need to be better, need to be a drag and drop system with 100%
customization", "Desktop Layout needs to be the same way, need 100% custimization instead of suggestions were things
go", "i like drag dop 1, need to expand on it in every app", "as i said i want to be able to create anything i can
think of", then on boards 2 and 3: "yep sounds good". No fixed places: any block anywhere, any size, any look; blocks
you make yourself; Describe it makes one when Hearth hasn't got it. Nothing changes until Keep this; Undo always works;
nothing made here can stop the desktop or an app from starting.

## 1. Editing your real desktop (board 1)
- [x] Edited over the real desktop (not a picture of it): the bar, the panels and their items; the desktop's own blocks in the block editor (the one edit system, the owner, Dec 22: "everything needs to be under the new one") — hosts/linux/desktop/shell/BarDockEdit.qml: "WlrLayershell.namespace: \"hearth-bardock-edit\""
- [x] A label under each one: what it is and its size ("TOP BAR · 44 px · FULL WIDTH", "LEFT PANEL · FLOATING · DRAG ITS ENDS", "CLOCK WIDGET · ON THE DESKTOP · 420 × 210") — hosts/linux/desktop/shell/desktop-edit.js: "\" · ON THE DESKTOP · \""
- [x] Everything that can be added, beside the bars and panels it goes in; the sheet moves by its title — hosts/linux/desktop/shell/BarItemsEdit.qml: "// ---- Add: everything the picked bar or panel can hold"
- [x] Find an item, and kinds: All, Bar items, Widgets, Launchers, Info, Media, Your own (blocks your AI made go on the desktop: the block editor's Your AI) — hosts/linux/desktop/shell/BarItemsEdit.qml: "[\"media\", \"Media\"], [\"own\", \"Your own\"]]"
- [x] BAR ITEMS: App menu, Open apps, Clock, Quick Access, Downloads, Tray (and every other bar block Mantel has) — hosts/linux/desktop/shell/widget-tools.js: "{ id: \"quickaccess\", name: \"Quick Access\", icon: \"grid\", zone: \"end\", extra: true },"
- [x] WIDGETS · ANYWHERE ON THE DESKTOP: Big clock, Weather, Now playing (and the rest; Friends online taken off the board by the owner, Nov 26: "Take it off") — hosts/linux/desktop/shell/widget-layout.js: "{ type: \"media\", settings: false, name: \"Now playing\""
- [x] MAKE YOUR OWN: Button · runs anything; Words, Picture, Space — hosts/linux/desktop/shell/BarItemsEdit.qml: "[\"button\", \"Button · runs anything\", \"rocket\"], [\"text\", \"Words\", \"edit\"], [\"picture\", \"Picture\", \"image\"], [\"spacer\", \"Space\", \"dot\"]"
- [x] Drag a block from Blocks onto any bar, any panel or straight onto the desktop — hosts/linux/desktop/shell/desktop-edit.js: "function drop(draft, id, from, target, widgetInfo, newId) {"
- [x] Drag a block that's already placed to anywhere else: along its bar (the real one too), to another bar or panel, or out; Move to › the desktop — hosts/linux/desktop/shell/Islands.qml: "if (d.out) BarLayout.editRemove(d.id); else if (d.other) BarLayout.editBeside(d.id, d.other, d.after);"
- [x] The block follows the pointer while dragged (tilted) — hosts/linux/desktop/shell/BarItemsEdit.qml: "// ---- the item being dragged: it follows the pointer, tilted, and says where it will land"
- [x] A lit line where it will land in a bar, and a note saying where ("Drop: the bar's end, after the clock") — hosts/linux/desktop/shell/BarItemsEdit.qml: "note = \"Drop: \" + a.says + (i > 0 ? \", after the \""
- [x] Snap guides that line things up, with a note ("Lined up with the clock") — hosts/linux/desktop/shell/desktop-edit.js: "note = \"Lined up with \" + (o.name || \"it\");"
- [x] Panels anywhere on the screen, not locked to the four sides (the owner, Nov 26: "i want to be able to place pannes ect anywere i want, dont want them locked to just 4 sides"): dragged to any spot, any length and thickness, across or up and down; an edge is only a snap you can use — hosts/linux/desktop/shell/desktop-edit.js: "function placePanel(rec, r, sw, sh, snapEdges) {"
- [x] A panel's ends and sides dragged to size it (handles on the real panel) — hosts/linux/desktop/shell/BarDockEdit.qml: "else if (how === \"len1\") { if (vert) b.h += dy; else b.w += dx; }"
- [x] An empty edge shows "+" while editing; pressing it makes a new panel there — hosts/linux/desktop/shell/BarDockEdit.qml: "\"Add a panel on the \" + edge"
- [x] Blocks free on the desktop at any place and size (grips on every side and corner) — hosts/linux/desktop/shell/BlockEditor.qml: "model: [[0, -1], [1, 0], [0, 1], [-1, 0], [1, -1], [1, 1], [-1, 1]]"
- [x] A floating panel holds blocks too — hosts/linux/desktop/shell/BarDraft.qml: "e ? {} : { place: \"free\", orient: \"across\", fx: 0.5, fy: 0.5, length: 480 }"
- [x] The toolbar: Undo, Redo — hosts/linux/desktop/shell/BarDockEdit.qml: "Pill { label: \"↷ Redo\"; enabled: root.redoList.length > 0;"
- [x] Snaps to an 8 px grid with guides (Alt held: anywhere); every bar, panel and item listed (Layers); Screen (which screen) — hosts/linux/desktop/shell/BarDockEdit.qml: "E.snap(b, others, 8, true)"
- [x] + Panel, and the ready-made layouts to start from — hosts/linux/desktop/shell/BarDockEdit.qml: "label: \"Ready-made layouts ›\""
- [x] Every change is on the real bar as it's made (no Try it needed), Put it all back is Cancel, Done — hosts/linux/desktop/shell/BarDockEdit.qml: "label: \"Put it all back\""
- [x] A line saying what to do (the owner, Dec 22: "the blocks are confusing"; it replaces "EDITING YOUR DESKTOP · …") — hosts/linux/desktop/shell/BarDockEdit.qml: "\"press an item in the bar to pick it, drag it along or out\""
- [x] Kept the safe way (merged, atomic, a .bak; nothing saved over a file that can't be read); Game Mode stays in a bar — hosts/linux/desktop/shell/BarDraft.qml: "const plan = BL.keepPlan(BarLayout.readOk, c.bar);"

## 2. One block picked: everything about it (board 2)
- [x] The picked block lit in its place, on the real bar — hosts/linux/desktop/shell/Islands.qml: "BarLayout.editor.blk.id === slot.modelData"
- [x] Right-click a block: Customize…, Copy its look, Paste a look, Duplicate, Move to › (any bar, panel, the desktop), Hide (keep it here), Take it out — hosts/linux/desktop/shell/BarDraft.qml: "{ label: hiddenLook(id) ? \"Show it again\" : \"Hide (keep it here)\""
- [x] Says how: pick an item, or right-click it — hosts/linux/desktop/shell/BarItemsEdit.qml: "Right-click an item for more."
- [x] The side panel: the block's name, where it is ("· in the top bar"), Reset — hosts/linux/desktop/shell/BarItemsEdit.qml: "label: \"Reset\"; onClicked: { if (iv.forBlock) ed.resetLook(); else ed.resetBar(); }"
- [x] Tabs: Look, Shows, Does, Place, When, Motion — hosts/linux/desktop/shell/BarItemsEdit.qml: "model: [[\"look\", \"Look\"], [\"shows\", \"Shows\"], [\"does\", \"Does\"], [\"place\", \"Place\"], [\"when\", \"When\"], [\"motion\", \"Motion\"]]"
- [x] SIZE AND PLACE: Width (Fit, Fixed, Fill, and its px), Height, Space around it (each side), Space inside — hosts/linux/desktop/shell/BlockLook.qml: "readonly property real innerW: look.w === \"fixed\" && look.wpx > 0 ? look.wpx : contentW + padIn * 2"
- [x] BACKGROUND AND EDGE: Fill (colours and any colour), See-through, Blur behind it, Corners, Edge (None, Line, Glow; colour; width), Shadow (None, Soft, Deep) — hosts/linux/desktop/shell/BlockLook.qml: "model: bk.look.shadow === \"deep\" ? 3 : bk.look.shadow === \"soft\" ? 2 : 0"
- [x] ICON AND WORDS: Icon (pick any; colour; size), Words (with {count}-style values), Font (font, size, Light/Medium/Bold), Show (Icon, Words, Both) — hosts/linux/desktop/shell/block-look.js: "function fillWords(tpl, v) {"
- [x] WHEN IT'S POINTED AT · PRESSED: Hover look (Same, Lighter, Accent, Own…), Pressed look (Same, Darker, Own…) — hosts/linux/desktop/shell/BlockLook.qml: "readonly property string prs: bk.pressedNow ? BL.pressWash(bk.look) : \"\""
- [x] Shows: what's in it (a count, a list, a picture, a clock…) — hosts/linux/desktop/shell/BarItemsEdit.qml: "Choices { options: [[\"own\", \"Its own (what Hearth shows)\"], [\"count\", \"A count\"], [\"list\", \"A list\"], [\"picture\", \"A picture\"], [\"clock\", \"A clock\"], [\"words\", \"Words\"]]"
- [x] Does: press, right-click, middle-click, scroll, hover — open, run, show a panel, nothing — hosts/linux/desktop/shell/BlockLook.qml: "onClicked: m => bk.run(BL.action(bk.look, bk.which(m.button)))"
- [x] Place: which bar, panel or the desktop, which screen, which desktops, above or under windows — hosts/linux/desktop/shell/block-look.js: "if (n.desktops.length && c.desk > 0 && n.desktops.indexOf(c.desk) < 0) return false;"
- [x] When: always, only on hover, only when there's something to show, only in some apps — hosts/linux/desktop/shell/block-look.js: "if (n.when === \"something\" && c.something === false) return false;"
- [x] Motion: how it appears, bounces when something new comes — hosts/linux/desktop/shell/BlockLook.qml: "onCountNowChanged: { if (look.bounce && lastCount >= 0 && countNow > lastCount && !Settings.reduceMotion) bounceAnim.restart(); lastCount = countNow; }"
- [x] Save as my own block…, Copy its look, Apply to every bar item — hosts/linux/desktop/shell/BarItemsEdit.qml: "SmallBtn { label: \"Apply to every bar item\"; onClicked: ed.applyAll() }"
- [x] The bar itself picked (its empty space): Edge Top · Bottom · Left · Right · Floating anywhere — hosts/linux/desktop/shell/Islands.qml: "margins.left: free && screen ? Math.round(mb.fx * Math.max(0, screen.width - implicitWidth))"
- [x] The bar's Length (full, fit to its blocks, any % or px) and Offset from the corner — hosts/linux/desktop/shell/widget-tools.js: "function lengthOf(len, lenV, along, want) {"
- [x] The bar's Thickness, Corners, Fill, see-through, blur, Gap between blocks — hosts/linux/desktop/shell/Islands.qml: "rowSpacing: isl.mb.gap >= 0 ? isl.mb.gap : isl.floating ? 10 : 6"
- [x] The bar's line-up: start · centre · end · spread · Islands or one strip — hosts/linux/desktop/shell/ExtraPanels.qml: "model: T.lineup(pw.p.items, pw.p.lineup)"
- [x] The bar's Hide until pointed at, Above windows or keep their space, Which screen — hosts/linux/desktop/shell/ExtraPanels.qml: "exclusiveZone: p.free || p.over || p.autoHide || p.dodge ? 0 : size + gap * 2"
- [x] More than one panel on any edge, panels inside panels — hosts/linux/desktop/shell/NestedPanel.qml: "readonly property bool wanted: !!p && depth <= 3 && pid !== \"\""
- [x] While a block is picked: Undo, Redo, Put it all back, Done, in the same place — hosts/linux/desktop/shell/BarDockEdit.qml: "Pill { label: \"↶ Undo\"; enabled: root.undoList.length > 0;"

## 3. The same in every app (board 3, Hearth Files shown)
- [x] The app's window marked EDITING; every part of it outlined (dashed, accent) — hosts/hearth-ui/src/studio.rs: "marks.push(Mark::Dash(r, soft));"
- [x] A label on each part with its size ("COMMAND BAR · 48 px", "SIDEBAR · 216 px · DRAG ITS EDGE") — hosts/hearth-ui/src/studio.rs: "format!(\"{name} · {} px · DRAG ITS EDGE\", r.w.round() as i64)"
- [x] The app's own blocks window ("Files' blocks", "drag into Files"): Find a block (count), All, Buttons, Panes, Info, Your own — hosts/hearth-ui/src/studio.rs: "let kinds = [\"All\", \"Buttons\", \"Panes\", \"Info\", \"Your own\"];"
- [x] BUTTONS (Files: Sort my Downloads, Share, Open in terminal, Compress, and the rest) — hosts/hearth-ui/apps/files/src/view.rs: "tile(\"open-in-terminal\", \"Open in terminal\", G::Keyboard),"
- [x] PANES (Files: Preview, Details, Folder tree, Second folder) — hosts/hearth-ui/apps/files/src/view.rs: "tile(\"tree\", \"Folder tree\", G::Folder), tile(\"second\", \"Second folder\", G::Columns)"
- [x] MAKE YOUR OWN: Button · runs anything; Count · words · spacer — hosts/hearth-ui/src/studio.rs: "[(\"own:button\", \"Button · runs anything\"), (\"own:words\", \"Count · words · spacer\")]"
- [x] A block dragged into a bar of the app, with a lit line where it lands — hosts/hearth-ui/src/studio.rs: "marks.push(Mark::Fill(l, p.accent));"
- [x] A pane sized by dragging its edge, with a guide and a note ("Preview: 514 px · lined up with Search") — hosts/hearth-ui/src/studio.rs: "Some(n) => format!(\"{title}: {size} · lined up with {n}\"),"
- [x] The sidebar sized by dragging its edge — hosts/hearth-ui/src/studio.rs: "sm::size_side(&mut rs, i, sd, v, whole)"
- [x] The same toolbar: Undo, Redo, Snap to grid · 8 px, Guides, Layers, Start from, Menus…, Cancel, Try it, Done (Keep this until Dec 22, when it became the one Blocks system) — hosts/hearth-ui/src/studio.rs: "tbtn(&p, \"Menus…\".into(), st.pop == Pop::Menus, false, Some(s(SMsg::Pop(Pop::Menus)))),"
- [x] Right-click any part › Customize opens board 2's side panel for it — hosts/hearth-ui/src/studio.rs: "let tabs = [\"Look\", \"Shows\", \"Does\", \"Place\", \"When\", \"Motion\"];"
- [x] One line under the window saying what to do (the owner, Dec 22: the old caption, "THE SAME IN EVERY HEARTH APP…", was confusing) — hosts/hearth-ui/src/studio.rs: "Drag a part to move it · drag any edge to size it"
- [x] Files (Rust and Mantel's; Mantel's Settings, Task Manager, Capture, Resource monitor, System Restore and Reliability history have it too) — hosts/linux/desktop/shell/FileManager.qml: "{ id: \"terminal\", label: \"Open in terminal\", icon: \"window\" }, { id: \"compress\", label: \"Compress\", icon: \"archive\" },"
- [x] Settings — hosts/hearth-ui/apps/settings/src/main.rs: ".with_pages(STATIC_BLOCKS).with_kit(&frame::KIT)"
- [x] Task Manager — hosts/hearth-ui/apps/task-manager/src/main.rs: ".with_pages(pages::BLOCKS).with_kit(&pages::KIT)"
- [x] Capture — hosts/hearth-ui/apps/capture/src/main.rs: ".with_pages(pages::BLOCKS).with_kit(&pages::KIT)"
- [x] Notes — hosts/hearth-ui/apps/notes/src/main.rs: ".with_pages(side::BLOCKS).with_kit(&side::KIT)"
- [x] Hearth Store — hosts/hearth-ui/apps/store/src/main.rs: ".with_pages(view::BLOCKS).with_kit(&view::KIT)"
- [x] G15, Family, Server mode, Resource monitor, System Restore, Reliability history, Ideas — hosts/hearth-ui/apps/g15/src/app/main.rs: ".with_pages(view::BLOCKS).with_kit(&view::KIT)"
