# Firebox in Rust

The owner, Dec 26, 2026: "The Goal is Pure Rust so mantel / firebox gets remade". This is Firebox's part.

**Today's Firebox stays what everyone runs** (`hosts/firebox`: C, from labwc 0.20.3 with SceneFX) until the Rust one
(`hosts/firebox-rs`) does everything in the list below. An earlier Rust Mantel was archived because it was swapped in too
early. Nothing here changes a default, a session or a Store part, and nothing starts the Rust one but its own test.

It began as a copy of `hosts/firehold-comp` (Rust on Smithay, shelved; `docs/FIREHOLD.md`), on Smithay 0.7.1.

## License

`hosts/firebox-rs` is **GPL-3.0-or-later**, like the rest of Hearth. What is left of Smithay's example compositor Anvil in
it is MIT; that notice stays in `LICENSE-SMITHAY-ANVIL.txt`.

labwc is **GPL-2.0-only**, which can't be mixed into GPL-3.0 code. So no labwc code is copied or translated into this
crate. What labwc does is written again from its manual pages (labwc(1), labwc-config(5), labwc-actions(5),
labwc-theme(5)), from its file formats, and from measuring it running. Its artwork (the icon on windows whose app has
none) isn't taken either. Six files in `hosts/firebox/src` were added by Hearth and aren't labwc's: `motion.c`,
`floating-video.c`, `background-effect.c`, `input/access-keys.c`, `input/dwell.c` and `input/mouse-buttons.c`. They carry
a GPL-2.0-only line because they're built into labwc. **For the owner to confirm**: that what they do may be made again
here under GPL-3.0-or-later.

## How it's proven

`.github/workflows/firebox-rs.yml`, started by hand only (nothing of `hearth/scratch-*` may be waiting):

1. **build**: Debian trixie, `Cargo.lock` kept to, unit tests. The compiler's words go to the branch `ci/firebox-rs-build`.
2. **side by side** (`.github/scripts/firebox-rs-test.py`), in Hearth OS's own image: the same script on both, with the
   very files Mantel gives today's. Today's is the answer sheet. After each step the taskbar's state, every window's place
   and the picture are compared. Results and pictures go to the branch `ci/firebox-rs-shots` (`results.txt`,
   `NAME-today.png`, `NAME-rust.png`).

A missing, empty or one-color picture fails. "Nothing on either side", starting and ending are never counted as the same.
A step counts only when its state, place and picture all match.

| Run | Commit | Steps wholly the same | Single comparisons the same |
|---|---|---|---|
| 51926998494 | 5d1a615 (test), 99cd94c (program) | 1 of 71 | 87 of 339 |
| 51929227485 | c11e31a | not measured | not measured: it built, its 65 unit tests passed, then the run was cancelled before the Rust side started |

So nothing marked **written** below has been seen running yet. The protocols marked **written, not compiled** came after
that build.

## The list

**Offered, same version**: the first side by side run shows it. **Written**: in the code, built and unit-tested where it says
so, not shown to match yet. **To do**: not there.

### What apps and Mantel can ask for (each protocol today's offers, read from the running program)

| Protocol | For | Rust |
|---|---|---|
| wl_shm, wl_subcompositor, wl_output, wl_seat, wl_data_device_manager, wp_viewporter, wp_presentation, wp_single_pixel_buffer | every app | offered, same version |
| wl_compositor | every app | offered at 5, today's is 6 |
| xdg_wm_base, xdg_activation_v1, zxdg_decoration_manager_v1, zxdg_output_manager_v1, zxdg_exporter/importer_v2 | windows | offered, same version |
| zwlr_layer_shell_v1 | Mantel's bar, dock, wallpaper, menus | offered; Mantel itself not run on it yet |
| zwlr_foreign_toplevel_manager_v1 | the taskbar | offered; titles and app ids matched, states only in the steps where no key was needed |
| ext_session_lock_manager_v1 | the lock screen | offered; to be compared |
| ext_idle_notifier_v1, zwp_idle_inhibit_manager_v1 | screen off and sleep timers, videos | offered; to be compared |
| zwlr_screencopy_manager_v1, ext_image_copy_capture_manager_v1, ext_output_image_capture_source_manager_v1 | pictures, recording, sharing | offered; grim works |
| zwlr_output_manager_v1 | Settings › Display | offered; scale and turning in the test |
| zwlr_gamma_control_manager_v1 | Night light | offered; needs a real screen |
| zwp_virtual_keyboard_manager_v1, zwp_input_method_manager_v2, zwp_text_input_manager_v3 | the on-screen keyboard | offered; typed keys reach Mantel's shortcuts: written |
| zwlr_virtual_pointer_manager_v1 | remote desktop, a controller as a mouse | written |
| zwp_primary_selection, zwlr_data_control, ext_data_control | the clipboard and its history | offered, same version |
| zwp_pointer_constraints_v1, zwp_relative_pointer_manager_v1, zwp_pointer_gestures_v1, zwp_tablet_manager_v2 | games, touchpads, pens | offered (the two in the middle only on a real or pretend card) |
| wp_fractional_scale_manager_v1, wp_security_context_manager_v1, wp_tearing_control_manager_v1 | scaling, sandboxed apps, games | offered, same version |
| zwp_linux_dmabuf_v1, wl_drm, wp_drm_lease_device_v1 | graphics cards, VR | on a card only; not compared yet |
| ext_background_effect_manager_v1 | the blur behind glass | to do |
| ext_workspace_manager_v1 | the desktop buttons | written, not compiled |
| ext_foreign_toplevel_list_v1 | the list of windows newer programs read | written, not compiled |
| ext_foreign_toplevel_image_capture_source_manager_v1 | pictures of one window | to do |
| zwlr_output_power_manager_v1 | screens off | to do |
| zwlr_export_dmabuf_manager_v1 | recording without copies | to do |
| wp_cursor_shape_manager_v1, wp_alpha_modifier_v1 | newer apps | written, not compiled |
| wp_color_representation_manager_v1, wl_fixes | newer apps | to do |
| org_kde_kwin_server_decoration_manager | older KDE apps | written, not compiled |
| zxdg_exporter/importer_v1 | older apps | to do |
| xdg_toplevel_icon_manager_v1, xdg_wm_dialog_v1 | icons, dialogs | offered to apps: written, not compiled; the icons are not drawn yet |

HDR: today's asks for it only with a renderer that has it; its own (SceneFX, GLES) doesn't, so `wp_color_manager_v1` isn't
offered today and there is nothing to match yet.

### Settings files (only read)

| What | Rust |
|---|---|
| rc.xml: every key of labwc-config(5), `<default/>`, attributes or elements | read whole; a unit test reads Mantel's own file with nothing left over |
| rc.xml again on SIGHUP (`LABWC_PID`), a broken file keeps the settings from before | written |
| themerc-override: frame colors | written; menu, switcher and overlay colors to do |
| environment, environment.d, autostart, shutdown; telling D-Bus and systemd | written |
| firebox.conf (blur, quality, own_frames, animations, reduce_motion, ring, apps) | read; own_frames used, the rest to do |
| menu.xml | to do |
| kaccessrc, kcminputrc, accessibility.json (sticky, slow, bounce, toggle and mouse keys; buttons; dwell) | to do |
| `<libinput>`, `<touch>`, `<tablet>`, `<tabletTool>` | read, not applied yet: to do |
| The command line (`-C -c -m -s -S -d -V -v -r -e`), `--check-gpu` | written |
| The words helpers look for: `LABWC_PID` | set. `FIREBOX_KEY_PAIRS`, `FIREBOX_ACCESS`, `FIREBOX_POINTER`, `FIREBOX_MOTION`, `FIREBOX_FLOATING_VIDEO` aren't: each only once its part is made |

### Windows

| What | Rust |
|---|---|
| Shortcuts: press, release, Super alone, when locked, for apps that take every key | written, unit tests; the test tries every one in Mantel's rc.xml |
| Execute, Close, Kill, Focus, Unfocus, Raise, Lower, Iconify, Exit, Reconfigure | written |
| Maximize (both ways or one), full screen, UnSnap | written |
| SnapToEdge, SnapToRegion and Mantel's 12 regions, the gap | written; the sums match today's measured places (unit tests) |
| MoveTo, MoveRelative, MoveToEdge, ResizeTo, ResizeRelative, GrowToEdge, ShrinkToEdge, FitToOutput, AutoPlace | written |
| GoToDesktop, SendToDesktop, on every desktop | written |
| Always on top, always below | written |
| If and ForEach with every query | written; a `<prompt>` does nothing yet and says so in the log |
| NextWindow, PreviousWindow | goes straight there; the switcher with pictures: to do |
| MoveToOutput, FocusOutput | written |
| ToggleShowDesktop, ToggleKeybinds, SetDecorations, ToggleDecorations | written |
| Window rules: actions, serverDecoration, skipWindowSwitcher | written; skipTaskbar, ignoreFocusRequest, ignoreConfigureRequest, allowAlwaysOnTop, fixedPosition, iconPriority, matchOnce, sandbox names: to do |
| Dragging: pulling a snapped window off, edges, corners, top to maximize, regions with a modifier | written; the preview, resistance at edges: to do |
| Mouse bindings from rc.xml (contexts, drag, double click, wheel) | read; the frame still has its own built-in ones: to do |
| Placing new windows: cascade, center, least covered, under the pointer | written |
| Frames: title bar, border, colors, rounded corners, buttons | written; the app's icon, shadows, the font's weight, other button layouts: to do |
| Windows that bring their own frame (Mantel's) | written |
| Menus (title bar, desktop), the desktop's name when switching, the size while resizing | to do |
| Shade, small floating video, magnifier, WarpCursor, HideCursor, virtual screens, scroll wheel and tablet emulation, key-state display | to do |

### Pictures, screens, input, games

| What | Rust |
|---|---|
| Glass: blur per shape, strength, light quality, see-through Hearth apps | to do |
| Window animations (open, close, minimize, glide, desktops; Off, Fast, Normal, Slow; reduce motion; never on a slow PC) | to do |
| Several screens, scale, turning | from Firehold; scale and turning are in the test, two screens aren't yet |
| Real screens (DRM), libinput, consoles | from Firehold; needs a PC |
| Direct to the screen, VRR | from Firehold; `<adaptiveSync>` not followed yet |
| Tearing | the hint is kept; a real mid-frame flip needs more than Smithay 0.7 has |
| Several graphics cards, Nvidia | from Firehold; never tried on Nvidia |
| XWayland: windows, clipboard | from Firehold; started at once (today's starts it when needed) |
| Touch, pens, gestures | the basics from Firehold; needs a device |
| Accessibility: sticky, slow, bounce, toggle and mouse keys, dwell click, extra buttons, magnifier | to do |
| Push to talk (a key's press and release each do something) | written, unit test |

Firebox itself has no IPC of its own: Mantel talks to it through the protocols above, the files, the shortcuts and SIGHUP.
The Rust one still has Firehold's (`ipc.rs`, `game.rs`), which nothing of Mantel's uses with Firebox.

## Only a real PC can show

Real screens, VRR, tearing, Nvidia, sleep and waking, real touch, pens and touchpads, games in full screen, and how it
feels. None of that has been tried.
