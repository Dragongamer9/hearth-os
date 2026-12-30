//! Opt-in private nested regression through the production keyboard filter.
use std::time::Duration;
use smithay::{
    backend::input::{InputTime, KeyState},
    input::pointer::MotionEvent,
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::SERIAL_COUNTER,
    wayland::{keyboard_shortcuts_inhibit::KeyboardShortcutsInhibitorSeat,
        pointer_constraints::with_pointer_constraint, seat::WaylandFocus},
};
use crate::state::{Lumen, WindowMode, wstate};

fn key(state: &mut Lumen, evdev: u32, pressed: bool) {
    state.dispatch_keyboard((evdev + 8).into(), if pressed { KeyState::Pressed } else { KeyState::Released }, InputTime::now());
}
fn tap(state: &mut Lumen, evdev: u32) { key(state, evdev, true); key(state, evdev, false); }
fn alt_tab(state: &mut Lumen) { key(state, 56, true); tap(state, 15); key(state, 56, false); }

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_)) { return; }
    let Ok(mode) = std::env::var("LUMEN_TEST_KEYBOARD") else { return; };
    let mut tick = 0;
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        let windows = state.window_list();
        let game = windows.iter().find(|w| crate::handlers::xdg::window_title(w) == "Lumen keyboard game").expect("game fixture mapped").clone();
        let desktop = windows.iter().find(|w| crate::handlers::xdg::window_title(w) == "Lumen keyboard desktop").expect("desktop fixture mapped").clone();
        let output = state.outputs[0].clone();
        let surface = game.wl_surface().unwrap().into_owned();
        let pointer = state.pointer.clone();
        match tick {
            0 => {
                state.set_window_mode(&game, WindowMode::Fullscreen);
                state.focus_window(Some(&game));
                // Place the pointer inside the game, outside the small desktop.
                let pos = (20.0, 100.0).into();
                let focus = state.focus_under(pos);
                pointer.motion(state, focus, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time: InputTime::now() });
                pointer.frame(state);
                with_pointer_constraint(&surface, &pointer, |c| { if let Some(c) = c { c.activate(); } });
            }
            1 => {
                assert_eq!(state.fullscreen_window(&output).as_ref(), Some(&game));
                let inhibited = state.seat.keyboard_shortcuts_inhibitor_for_surface(&surface).is_some_and(|i| i.is_active());
                assert_eq!(inhibited, mode == "inhibited");
                let constrained = with_pointer_constraint(&surface, &pointer, |c| c.is_some_and(|c| c.is_active()));
                assert!(constrained, "fixture must have a real active pointer constraint");
                if mode == "x11" { assert!(state.keyboard.is_grabbed(), "Xwayland fixture must install a real keyboard grab"); }
                tracing::info!(mode, inhibited, constrained, grabbed = state.keyboard.is_grabbed(), "keyboard regression: fixture ready");
                // Ordinary game input and Alt+letter are delivered untouched.
                tap(state, 30); // A
                key(state, 56, true); tap(state, 48); key(state, 56, false); // Alt+B
                if inhibited {
                    key(state, 56, true); tap(state, 62); key(state, 56, false); // Alt+F4 stays with client
                    key(state, 42, true); tap(state, 15); key(state, 42, false); // nested shortcut stays with client
                    assert!(state.ui.switcher.is_none());
                }
                // Real implicit pointer grab, held across keyboard switching.
                state.dispatch_pointer_button(0x110, smithay::backend::input::ButtonState::Pressed, InputTime::now());
                assert!(pointer.is_grabbed());
                key(state, 56, true); tap(state, 15);
                assert!(state.ui.switcher.is_some());
                assert_eq!(state.focused_window().as_ref(), Some(&game));
                // Leave a frame for the fullscreen switcher to actually render.
            }
            2 => {
                // Render assertion: fullscreen now includes a switcher element.
                let path = std::path::PathBuf::from(std::env::var_os("LUMEN_KEYBOARD_SHOT").expect("screenshot path"));
                crate::backend::screenshot_to(state, &output, &path).expect("fullscreen switcher screenshot");
                let switcher = state.ui.switcher.take();
                let baseline = path.with_file_name(format!("{mode}-without-switcher.png"));
                crate::backend::screenshot_to(state, &output, &baseline).expect("fullscreen baseline screenshot");
                state.ui.switcher = switcher;
                let shown = image::open(&path).unwrap().into_rgba8();
                let hidden = image::open(&baseline).unwrap().into_rgba8();
                assert_eq!(shown.dimensions(), hidden.dimensions());
                let changed = shown.pixels().zip(hidden.pixels()).filter(|(a, b)| a != b).count();
                assert!(changed > 1000, "fullscreen switcher must change rendered pixels: {changed}");
                key(state, 56, false); // historically completed inside the filter
                assert!(state.ui.switcher.is_none());
                assert_eq!(state.focused_window().as_ref(), Some(&desktop));
                assert_eq!(state.space().elements().last(), Some(&desktop));
                assert!(state.fullscreen_window(&output).is_none());
                assert_eq!(wstate(&game).mode.get(), WindowMode::Fullscreen, "preserve game fullscreen mode");
                assert!(!state.keyboard.is_grabbed());
                assert!(!pointer.is_grabbed());
                assert!(!with_pointer_constraint(&surface, &pointer, |c| c.is_some_and(|c| c.is_active())));
                assert!(!state.constraint_focus_allowed(&surface));
                smithay::wayland::pointer_constraints::PointerConstraintsHandler::new_constraint(state, &surface, &pointer);
                assert!(!with_pointer_constraint(&surface, &pointer, |c| c.is_some_and(|c| c.is_active())), "background game cannot reactivate capture");
                assert!(smithay::wayland::xwayland_keyboard_grab::XWaylandKeyboardGrabHandler::keyboard_focus_for_xsurface(state, &surface).is_none());
                state.dispatch_pointer_button(0x110, smithay::backend::input::ButtonState::Released, InputTime::now());
            }
            3 => {
                // Allow the X11 fixture to process FocusOut and release its
                // own X-server grab before asserting new-client key delivery.
                tap(state, 46); // C goes to the new client
            }
            4 => {
                alt_tab(state); // return to fullscreen game
                assert_eq!(state.focused_window().as_ref(), Some(&game));
                assert_eq!(state.fullscreen_window(&output).as_ref(), Some(&game));
                // Reverse cycling; releasing Shift must not finish an Alt cycle.
                key(state, 56, true); key(state, 42, true); tap(state, 15);
                key(state, 42, false);
                assert!(state.ui.switcher.is_some());
                key(state, 56, false);
                assert!(state.ui.switcher.is_none());
                assert_eq!(state.focused_window().as_ref(), Some(&desktop));
                // Repeat cycles to detect sticky suppressed Tab/modifier state.
                for _ in 0..4 { alt_tab(state); }
                assert!(state.suppressed_keys.is_empty());
                assert!(!state.keyboard.modifier_state().alt);
                assert!(!state.keyboard.modifier_state().shift);
                // Lock arriving while a switcher is open must never activate it
                // or switch workspace on a modifier release.
                key(state, 56, true); tap(state, 15);
                assert!(state.ui.switcher.is_some());
                let focus = state.keyboard.current_focus();
                let ws = state.active_ws;
                state.locked = true;
                key(state, 56, false);
                alt_tab(state);
                state.activate_window(&desktop);
                assert_eq!(state.keyboard.current_focus(), focus);
                assert_eq!(state.active_ws, ws);
                assert!(state.ui.switcher.is_none());
                state.locked = false;
            }
            _ => {
                tracing::info!(mode, passed = true, "keyboard regression: completed");
                state.loop_signal.stop();
                return TimeoutAction::Drop;
            }
        }
        tick += 1;
        TimeoutAction::ToDuration(Duration::from_millis(250))
    });
}
