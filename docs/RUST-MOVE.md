# Hearth's own programs, from Python to Rust

The owner, Dec 26, 2026: "Do it make it all rust except the ones that don't need to be done". One program,
`hosts/hearth-helpers` (one file, `hearth-helpers`), acts as each helper by the name it's started with. The Python ones
stay until the owner says they can go; nobody who calls them changes anything.

## Which one runs

`desktop/shell/hearth_rust.py` (and `hearth_rust.sh` for shell scripts), the first thing each moved helper does:

1. `hearth-helpers` is beside it, runs here (asked once per copy) and knows this helper: it becomes the helper.
2. Not there, damaged, for another processor, or it failed as this helper since you signed in: the Python one goes on.
3. The Rust one crashes: a helper that does one thing is answered by the Python one in the same go, with nothing printed
   twice. One that stays (the controller) is watched by a small keeper: however it dies, the kernel closes its devices,
   which lets go of every key, button and held controller, and the Python one starts at once. Stuck for 5 seconds counts as dead.

`HEARTH_HELPERS=python` in the environment goes without Rust.

## The programs

Lines: the Python one's. Numbers: Python → Rust as Hearth starts it (through the switch, which still starts Python for a
moment), then Rust alone (what's left when the Python goes); CI's machine.

| Program | Lines | Who uses it | Status | Numbers |
|---|---|---|---|---|
| hearth-posture | 115 | Firehold.qml (Couch, a hidden preview) | Rust; device list the same (run 51928363252), watching not tested yet | |
| hearth-kbd-lights | 148 | KbdLights.qml | Rust, the same side by side (run 51928363252) | |
| hearth-screen-power | 48 (shell) | IdlePower.qml, Server mode, hearth-core | Rust, the same side by side (run 51928363252) | |
| hearth-pad (Mantel, `--standalone`, Game Mode's `--game`) | 2469 | Pad.qml, hearth-core padmouse.rs, Hearth Files' picker | Rust written, not built or tested yet | |
| hearth-buttons | 412 | shell.qml's Buttons.qml, hearth-core guide.rs, labwc's keys (`sleep`) | Rust written, not built or tested yet | |
| hearth-ptt | 176 | PushToTalk.qml | Rust written for Firebox, not built or tested yet | |
| hearth-powerset | 307 | Settings › Power | Rust written, not built or tested yet | |
| hearth-gputune | 290 | Task Manager › GPU › Tuning | Rust written, not built or tested yet | |
| hearth-stats | 263 | Mantel's dashboard and performance island | Rust written, not built or tested yet | |
| hearth-hhd | 611 | SetHandheld.qml, hearth-core hhd.rs, hearth-controller, hearth-power | Rust written, not built or tested yet | |
| hearth-controller | 556 | SetController.qml, hearth-core guide.rs, nimbus-session (`watch`) | Rust written, not built or tested yet | |
| hearth-power | 439 | Quick Access, Settings › Power, hearth-core, the Hearth Link plugin | Rust written, not built or tested yet | |
| hearth-access | 818 | SetAccessibility.qml, hearth-core access.rs, nimbus-session; hearth-system loads the Python file itself for rc.xml | Rust written (Firebox, labwc, Game Mode), not built or tested yet | |
| hearth-screens | 1980 | Settings › Display, shell.qml, ScreenSwitcher.qml, Capture, RoomPc.qml, hearth-core display.rs, nimbus-session | Rust written (Firebox, labwc), not built or tested yet | |
| hearth-input | 2016 | nimbus-session (`serve`), hearth-core input_map.rs over its socket | Rust written, not built or tested yet | |

## Not moved, and why

| Program | Why |
|---|---|
| hearth-dwell | Only for Mantel on KWin, which is retired; Firebox has its own dwell click (hosts/firebox/src/input/dwell.c) |
| hearth-type | On Firebox and labwc it only becomes `wtype`; the rest (its own typing service) is for KWin, which is retired |
| hearth-overlay | A shell script that sets up Hearth Overlay's programs, not Python; its app is already Rust (hosts/hearth-ui/apps/overlay) |
| hearth-controller with InputPlumber | Not on Hearth OS any more (Handheld Daemon is); where it does run, the Rust one hands over to the Python one |
| hearth-ptt, hearth-access and hearth-screens on KWin | KWin is retired; the Rust ones hand that back to the Python ones |
| hearth-screens' auto-brightness loop | It has to stay connected to the light sensor's own service; the Rust one hands it to the Python one |
| hearth-pad's `--plasma`, `--osk`, `--gnome` and `--cosmic` | KDE Plasma, GNOME and COSMIC are retired; those modes stay in the Python file, which runs them itself |
