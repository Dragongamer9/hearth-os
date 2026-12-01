# The Hearth menu ring (approved Dec 1, 2026; sources: hearth-workspace hearth/mockups/2026-12-01-hearth-menu-ring)

Mockups: hearth-menu-ring/01-ring.png, hearth-menu-ring/02-windows.png, hearth-menu-ring/03-apps.png, hearth-menu-ring/04-quick.png, hearth-menu-ring/05-themes.png
Release: next

The owner, Dec 1: "Improve the ring, update it. Make it have submenus as well. Also needs to follow the global theme or
theme the user sets"; "It would be nice to have the ring completely replace the windows/ super button app menu"; then
"Nice nice both look good". Ships as a Mantel update in the Hearth Store (RadialMenu.qml, hearth-pad, shell.qml).

## Every board

- [x] Super or Guide opens the ring (it takes the Start menu's and the Guide menu's place) — hosts/linux/desktop/shell/shell.qml: "radial.show(true)"
- [x] The same ring with the keyboard, the mouse, touch and the controller — hosts/linux/desktop/shell/RadialMenu.qml: "onEntered: { root.sel = slot.index; root.tellPad(); }"
- [x] › on a place that opens a ring of its own — hosts/linux/desktop/shell/RadialMenu.qml: "visible: !!slot.modelData.more; text: \"›\""
- [x] The wedge the stick points at, and its mark on the inner edge — hosts/linux/desktop/shell/RadialMenu.qml: "g.arc(cx, cx, root.size * 0.245, a - 0.09, a + 0.09)"
- [x] Names outside the circle: beside it on the sides, above or below at the top and bottom — hosts/linux/desktop/shell/RadialMenu.qml: "readonly property bool side: Math.abs(sx) > 0.35"
- [x] The middle: the pointed place's name in big letters and a line under it — hosts/linux/desktop/shell/RadialMenu.qml: "text: root.lit ? root.lit.label : root.titles[root.ring]"
- [x] Where you are with Back (‹ Hearth › Windows), which goes back when clicked — hosts/linux/desktop/shell/RadialMenu.qml: "MouseArea { id: backArea; anchors.fill: parent; hoverEnabled: true; onClicked: root.back() }"
- [x] The button hints under the ring, the first in the accent — hosts/linux/desktop/shell/RadialMenu.qml: "color: index === 0 ? Theme.accent : Theme.text"
- [x] Never takes the keyboard or a controller app's controller when the controller opened it — hosts/linux/desktop/shell/RadialMenu.qml: "WlrLayershell.keyboardFocus: open && byKeys ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None"

## Board 1 (01-ring): the first ring

- [x] Windows ›, Apps ›, Quick Access ›, Keyboard, Screenshot ›, Game Mode, Controller mouse, Power › — hosts/linux/desktop/shell/RadialMenu.qml: "{ label: \"Power\", icon: \"power\", more: \"power\" }"
- [x] Windows shows how many are open — hosts/linux/desktop/shell/RadialMenu.qml: "badge: wins.length || 0"
- [x] The Hearth mark in the middle, in the accent — hosts/linux/desktop/shell/RadialMenu.qml: "stop-color=\"' + Theme.accent + '\""
- [x] The line under the name (Windows: 4 open · switch, close, snap) — hosts/linux/desktop/shell/RadialMenu.qml: "Windows: wins.length + \" open · switch, close, snap\""
- [x] Type to search in the middle; typing goes straight into the search — hosts/linux/desktop/shell/RadialMenu.qml: "text: root.query !== \"\" ? root.query : \"Type to search\""
- [x] Hints: A Open, B Close, LS Point; Type Search — hosts/linux/desktop/shell/RadialMenu.qml: "main: [[\"A\", \"Open\"], [\"B\", \"Close\"], [\"LS\", \"Point\"]]"
- [x] Point either stick, the D-pad or the arrow keys, hover or tap — hosts/linux/desktop/shell/hearth-pad: "self.radial_set({'up': 0, 'right': 1, 'down': 2, 'left': 3}[name] * n // 4 % n)"

## Board 2 (02-windows): Windows

- [x] Every open window as a picture with its app's mark — hosts/linux/desktop/shell/RadialMenu.qml: "sourceComponent: ScreencopyView { captureSource: slot.modelData.win; live: false }"
- [x] Close window (red), Minimise, Full screen, Snap left, Snap right, Show desktop — hosts/linux/desktop/shell/RadialMenu.qml: "{ label: \"Show desktop\", icon: \"desktop\", wact: \"desktop\" }"
- [x] A switches to the window — hosts/linux/desktop/shell/RadialMenu.qml: "if (it.win) { try { it.win.activate(); } catch (e) {} close(); return; }"
- [x] X closes the window pointed at, Y snaps it — hosts/linux/desktop/shell/RadialMenu.qml: "if (b === \"x\") winAct(\"close\", it.win);"
- [x] The actions work on the window you were in — hosts/linux/desktop/shell/RadialMenu.qml: "target = WinList.activeToplevel || null;"
- [x] A switches to it / X closes it · Y snaps it under the name — hosts/linux/desktop/shell/RadialMenu.qml: "\"A switches to it<br>X closes it · Y snaps it\""
- [x] Keyboard: Super, then W, then the arrows — hosts/linux/desktop/shell/RadialMenu.qml: "// Super, then W, then the arrows"
- [x] Hints: A Switch to it, X Close it, Y Snap, B Back; LS Point — hosts/linux/desktop/shell/RadialMenu.qml: "windows: [[\"A\", \"Switch to it\"], [\"X\", \"Close it\"], [\"Y\", \"Snap\"], [\"B\", \"Back\"], [\"LS\", \"Point\"]]"

## Board 3 (03-apps): Apps

- [x] Before typing: your pinned apps, then All apps › — hosts/linux/desktop/shell/RadialMenu.qml: ".concat([{ label: \"All apps\", icon: \"apps\", more: \"all\" }]);"
- [x] All apps: every app A to Z, a ring at a time; LB and RB turn the page — hosts/linux/desktop/shell/RadialMenu.qml: "if (ring === \"all\") { page = (page + d + pages) % pages; sel = 0; tellPad(); return; }"
- [x] Typing searches apps, files and Settings; the best matches take the ring's places, the best at the top — hosts/linux/desktop/shell/RadialMenu.qml: "launcher.answersFor(query)"
- [x] The search shows what's typed with a caret, and how many were found — hosts/linux/desktop/shell/RadialMenu.qml: "\" found for “\" + query + \"”\""
- [x] Y pins an app to this ring or takes it off; right-click does the same — hosts/linux/desktop/shell/RadialMenu.qml: "else if (b === \"y\" && it.entry) { DeskState.togglePin(it.entry.id); rebuild(); }"
- [x] Pins are kept with your settings and never change by themselves (the dock's pins) — hosts/linux/desktop/shell/RadialMenu.qml: "(DeskState.pins || [])"
- [x] Hints: A Open, Y Pin, B Back; Type Search, LB RB More apps — hosts/linux/desktop/shell/RadialMenu.qml: "apps: [[\"A\", \"Open\"], [\"Y\", \"Pin\"], [\"B\", \"Back\"], [\"LB RB\", \"More apps\"]]"

## Board 4 (04-quick): Quick Access

- [x] Sound and Brightness with how high they are as a line around their circle — hosts/linux/desktop/shell/RadialMenu.qml: "visible: slot.modelData.value !== undefined"
- [x] Turned with ◀ ▶, the right stick or the mouse wheel — hosts/linux/desktop/shell/hearth-pad: "self.out.send({'t': 'radial', 'open': True, 'turn': 1 if rx > 0 else -1})"
- [x] Wi-Fi · Home, Bluetooth · 2, Do not disturb, Performance ›, Controller mouse, Controls — hosts/linux/desktop/shell/RadialMenu.qml: "{ label: \"Performance\", icon: \"bolt\", more: \"perf\" }"
- [x] A switches Wi-Fi, Bluetooth and Do not disturb (and mutes Sound) — hosts/linux/desktop/shell/RadialMenu.qml: "else if (it.qact === \"wifi\") quick.setWifi(!quick.wifiOn);"
- [x] Holding A opens their page in Settings — hosts/linux/desktop/shell/hearth-pad: "held = now - self.radial_a >= 0.6"
- [x] ◀ ▶ or the right stick to change / A mutes under the name — hosts/linux/desktop/shell/RadialMenu.qml: "\"◀ ▶ or the right stick to change<br>A mutes\""
- [x] Hints: ◀ ▶ Change, A Mute, B Back; LS Point, RS Change — hosts/linux/desktop/shell/RadialMenu.qml: "[\"A\", lit && lit.qact === \"volume\" ? \"Mute\" : \"Switch\"]"

## Board 5 (05-themes): the person's theme

- [x] Every colour from Settings › Personalise: the accent, light or dark, the glass and the font — hosts/linux/desktop/shell/RadialMenu.qml: "Rectangle { anchors.fill: parent; radius: width / 2; color: Theme.glass; border.color: Theme.line; border.width: 1 }"
- [x] The Hearth mark takes the accent too — hosts/linux/desktop/shell/RadialMenu.qml: "readonly property string mark:"

## Screenshot and Power (named on board 1)

- [x] Screenshot › the whole screen, this window, an area, record — hosts/linux/desktop/shell/RadialMenu.qml: "{ label: \"Record the screen\", icon: \"record\", shot: \"record\" }"
- [x] Power › sleep, lock, restart, sign out, turn off (Log out asks first, as the power menu does) — hosts/linux/desktop/shell/RadialMenu.qml: "if (it.pidx !== undefined) { close(); power.pick(it.pidx); return; }"

## Settings

- [x] Super opens the ring; the app menu stays a choice (superMenu: menu) — hosts/linux/desktop/shell/Settings.qml: "property string superMenu: \"\""
- [x] Settings › Personalisation › Super key: Hearth menu ring or App menu — hosts/hearth-ui/apps/settings/src/cats/pers/desk.rs: "(\"App menu\".into(), sm == \"menu\", Some(Msg::Set(json!({\"superMenu\": \"menu\"}))))"
