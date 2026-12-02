# The keyboard under the text (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-keyboard-under-the-text)

Mockups: keyboard-under-the-text/01-under-the-text.png, keyboard-under-the-text/02-opens-above.png, keyboard-under-the-text/03-controller.png, keyboard-under-the-text/04-docked-and-settings.png
Release: next

The owner, Dec 1: "it should appear below were the typing is taking place"; approved ("Nice nice both look good"), then "I like
the mockups of the new onscreen keyboard" and "I liked the new style". Ships as a Mantel update (the keyboard, hearth-labwc-im
built with it) and a Settings update (Settings › Keyboard). Paste on the bottom row is the owner's later ask (Dec 1).

## Every board

- [x] Opens right under the text being typed, with a point at the text cursor — hosts/linux/desktop/shell/Keyboard.qml: "margins.top: floating ? Math.max(0, Math.min(screen.height - implicitHeight, (above ?"
- [x] Knows where the text cursor is from the app (input method on labwc) — hosts/linux/desktop/labwc-helpers/hearth-labwc-im.c: "zwp_input_method_v2_get_input_popup_surface(im, mark_surf)"
- [x] Types straight into the box: letters, accents and emoji — hosts/linux/desktop/labwc-helpers/hearth-labwc-im.c: "zwp_input_method_v2_commit_string(im, line + 2);"
- [x] Follows the text box as it moves (placed again after typing) — hosts/linux/desktop/shell/Keyboard.qml: "Timer { id: relocate; interval: 700;"
- [x] Colours from the person's theme — hosts/linux/desktop/shell/Keyboard.qml: "readonly property var themeLook: ({ mantel: {"
- [x] Never covers the line being typed on; fits short screens — hosts/linux/desktop/shell/Keyboard.qml: "readonly property bool above: floating && roomBelow < wantH && roomAbove > roomBelow"

## Board 1 (01-under-the-text)

- [x] Four rows: q-p, a-l, ⇧ z-m ⌫, ?123 ☺ , space . ↵ — ui/osk/hearth-osk.js: "rows.push([K('shift', '', LABELS.shift, 1.4, { on: E.shift || E.caps, lock: E.caps })].concat(chars(L.rows[2])).concat([K('bksp', '', LABELS.bksp, 1.4)]));"
- [x] Paste on the bottom row (the owner's later ask, Dec 1) — ui/osk/hearth-osk.js: "if (host !== 'web') cb.push(K('paste', '', LABELS.paste, 1.3));"
- [x] Word suggestions as chips, the best one tinted; a tap or A uses it — hosts/linux/desktop/shell/OskBoard.qml: "color: sel ? board.th.sel : board.chips && sug.index === 0 ?"
- [x] ⤢ Move, ▁ Dock and ✕ at the top right — hosts/linux/desktop/shell/Keyboard.qml: "model: [[\"⤢\", \"Move\", \"move\"], [\"▁\", \"Dock\", \"dock\"], [\"✕\", \"\", \"close\"]]"
- [x] The lit key in the accent — hosts/linux/desktop/shell/OskBoard.qml: "readonly property var th: lookOverride ||"

## Board 2 (02-opens-above)

- [x] No room below: opens above, pointing down at the cursor — hosts/linux/desktop/shell/Keyboard.qml: "x: root.notchX - 14; y: root.above ? parent.height - 14 : 0"
- [x] ⤢ Move: drag it anywhere — hosts/linux/desktop/shell/Keyboard.qml: "onPositionChanged: m => { if (modelData[2] === \"move\" && pressed) { root.moveX += m.x - from.x; root.moveY += m.y - from.y; } }"
- [x] …or move it with the right stick (R3, then the stick) — hosts/linux/desktop/shell/Keyboard.qml: "if (moving) { if (Math.abs(rx) > 0.2) moveX += rx * 14;"
- [x] Remembers where you like it in each app — hosts/linux/desktop/shell/Keyboard.qml: "readonly property string placesFile: dataDir + \"/nimbus/osk-places.json\""
- [x] ▁ Dock puts it along the bottom, like before — hosts/linux/desktop/shell/Keyboard.qml: "if (modelData[2] === \"dock\") { root.dockedNow = true; root.at = null; }"

## Board 3 (03-controller)

- [x] Bigger with a controller, still right under the text — hosts/linux/desktop/shell/Keyboard.qml: "readonly property bool bigPad: floating && cfg.padBig !== false && !!(vm && vm.hints)"
- [x] The buttons it uses shown on its keys (LT, X, Y, RT, L3) — hosts/linux/desktop/shell/OskBoard.qml: "function glyph(k) {"
- [x] Guide + X still opens it anywhere — hosts/linux/desktop/shell/hearth-pad: "def osk_chord(self"

## Board 4 (04-docked-and-settings)

- [x] Docked for an older app, with "Docked: this app doesn’t say where its cursor is" and ✕ — hosts/linux/desktop/shell/Keyboard.qml: "Docked: this app doesn’t say where its cursor is"
- [x] Settings › Keyboard › Where it opens: Under the text / Docked — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "[(\"text\", \"Under the text\"), (\"dock\", \"Docked\")]"
- [x] Size (Small, Medium, Large) — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "[(\"s\", \"Small\"), (\"m\", \"Medium\"), (\"l\", \"Large\")]"
- [x] Bigger with a controller, by itself — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "\"Bigger with a controller, by itself\""
- [x] Look: Follows Settings › Personalise / Your theme — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "(\"personalise\", \"Follows Settings › Personalise\"), (\"own\", \"Your theme\")"
- [x] Suggest words — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "(\"suggestions\", \"Word suggestions\""
- [x] Open by itself on a text box (right after using the controller) — hosts/linux/desktop/shell/Keyboard.qml: "if (on && !root.open && root.cfg.autoOpen !== false && root.pad && Date.now() - root.pad.usedAt < 15000)"
- [x] Your choices are kept and never change by themselves (only the changed key merged) — hosts/hearth-ui/apps/settings/src/cats/bt_kbd.rs: "/// Only the changed key is merged into osk.json"
