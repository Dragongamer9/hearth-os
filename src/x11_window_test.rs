//! Exercises X11 geometry and input on the private nested display only.
use std::time::Duration;
use smithay::{backend::input::{ButtonState, InputTime}, desktop::Window,
    input::pointer::MotionEvent, reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{Point, SERIAL_COUNTER}};
use crate::{focus::PointerFocusTarget, state::{Lumen, WindowMode, wstate}};
fn find(state: &Lumen, instance: &str) -> Option<Window> {
    state.space().elements().find(|w| w.x11_surface().is_some_and(|s| s.instance() == instance)).cloned()
}
pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_X11_WINDOWS").is_none() { return; }
    let mut step = 0;
    let mut passed = true;
    let mut initial = None;
    let mut origin = Point::from((0.0, 0.0));
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        let Some(window) = find(state, "geometry-fixture") else {
            tracing::error!("X11 windows regression: missing fixture");
            state.loop_signal.stop(); return TimeoutAction::Drop;
        };
        let x11 = window.x11_surface().unwrap();
        let mut ok = true;
        let mut delay = 400;
        match step {
            0 => {
                let app_id = crate::handlers::xdg::window_app_id(&window);
                let real_game = std::env::var("LUMEN_TEST_STEAM_ID").ok();
                ok = app_id == format!("steam_app_{}", real_game.as_deref().unwrap_or("4294967"));
                let icon = state.ui.icon_for_app_id(&app_id);
                ok &= icon.as_ref().and_then(|name| state.ui.icons.get(name, 48))
                    .is_some_and(|image| image.data().chunks_exact(4).any(|p| {
                        if real_game.is_some() { p[3] > 0 } else { p == [0x12, 0xab, 0x34, 0xff] }
                    }));
                tracing::info!(%app_id, ?icon, ok, "X11 windows regression: Steam game artwork");
                initial = Some(window.geometry().size);
                let popup = find(state, "popup-fixture");
                let scale = state.outputs[0].current_scale().fractional_scale();
                let expected = Point::from((320.0 / scale, 180.0 / scale)).to_i32_round();
                ok &= popup.as_ref().and_then(|w| state.space().element_location(w)) == Some(expected);
                if let Some(popup) = popup {
                    let focus = state.focus_under((expected + Point::from((10, 10))).to_f64());
                    ok &= matches!(focus, Some((PointerFocusTarget::X11Surface(ref s), _)) if Some(s) == popup.x11_surface());
                }
                if let Some(dialog) = find(state, "dialog-fixture") {
                    ok &= wstate(&dialog).ssd.get();
                    state.close_window(&dialog);
                } else { ok = false; }
            }
            1 => {
                ok = find(state, "dialog-fixture").is_none();
                state.focus_window(Some(&window));
                state.set_window_mode(&window, WindowMode::Maximized);
            }
            2 => {
                ok = state.frame_rect(&window) == Some(state.work_area(&state.outputs[0]))
                    && wstate(&window).anim.get().is_none()
                    && !state.ghosts.iter().any(|g| g.window_id == window.id() && !g.done());
                state.set_window_mode(&window, WindowMode::Floating);
            }
            3 => {
                ok = Some(window.geometry().size) == initial;
                let frame = state.frame_rect(&window).unwrap();
                origin = frame.loc.to_f64() + Point::from((100.0, 80.0));
                motion(state, origin);
                state.start_move(&state.seat.clone(), &window, None);
                delay = 20;
            }
            4..=8 => {
                motion(state, origin + Point::from(((step - 3) as f64 * 12.0, (step - 3) as f64 * 7.0)));
                delay = 25;
            }
            9 => {
                state.dispatch_pointer_button(0x110, ButtonState::Released, InputTime::from_millis(400));
            }
            10 => {
                let visible = x11.last_configure() - x11.frame_extents();
                ok = Some(window.geometry().size) == initial
                    && state.space().element_location(&window) == Some(visible.loc)
                    && !state.pointer.is_grabbed();
                let scale = state.client_scale_of(&x11.wl_surface().unwrap());
                // Aim at an actual CSD button in X11 buffer pixels after the move.
                let raw_origin = visible.loc - window.geometry().loc;
                let raw_size = x11.last_configure().size;
                let pos = raw_origin.to_f64() + Point::from((raw_size.w as f64 - 40.0 / scale, 40.0 / scale));
                let focus = state.focus_under(pos);
                tracing::info!(?pos, ?focus, ?raw_size, ?raw_origin, "X11 windows regression: click target");
                motion(state, pos);
                state.dispatch_pointer_button(0x110, ButtonState::Pressed, InputTime::from_millis(410));
                state.dispatch_pointer_button(0x110, ButtonState::Released, InputTime::from_millis(420));
            }
            _ => {
                let result = std::env::var("LUMEN_X11_CLICK_RESULT").ok().and_then(|p| std::fs::read_to_string(p).ok());
                passed &= result.as_deref() == Some("passed");
                tracing::info!(passed, "X11 windows regression: completed");
                state.loop_signal.stop(); return TimeoutAction::Drop;
            }
        }
        passed &= ok;
        tracing::info!(step, ok, "X11 windows regression: assertion");
        step += 1;
        TimeoutAction::ToDuration(Duration::from_millis(delay))
    });
}
fn motion(state: &mut Lumen, location: Point<f64, smithay::utils::Logical>) {
    let pointer = state.pointer.clone();
    let focus = state.focus_under(location);
    pointer.motion(state, focus, &MotionEvent { location, serial: SERIAL_COUNTER.next_serial(), time: InputTime::from_millis(100) });
    pointer.frame(state);
}
