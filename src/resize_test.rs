//! Opt-in, nested-only regression exercise using the actual pointer resize grab.
use smithay::{
    backend::input::ButtonState,
    input::pointer::MotionEvent,
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{IsAlive, Point, Logical, SERIAL_COUNTER},
};
use std::time::Duration;
use crate::state::Lumen;

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_RESIZE").is_none() { return; }
    let edge = std::env::var("LUMEN_TEST_RESIZE").unwrap_or_default();
    let left = edge.contains('l');
    let top = edge.contains('t');
    let horizontal = left || edge.contains('r') || edge == "1";
    let vertical = top || edge.contains('b') || edge == "1";
    let x11_fixture = std::env::var_os("LUMEN_X11_FIXTURE").is_some();
    let steps = if x11_fixture { 1000 } else { 100 };
    let interval_ms = if x11_fixture {
        // Keep a broken sync client grabbed past Smithay's one-second timeout.
        if std::env::var("LUMEN_X11_FIXTURE").unwrap_or_default().contains("broken") { 2 } else { 1 }
    } else { 10 };
    let settle_steps = if x11_fixture { 1500 } else { 50 };
    let mut anchor_errors = 0;
    let mut tick = 0u32;
    let mut prepared = false;
    let mut target = None;
    let mut initial = None;
    let mut initial_loc = None;
    let mut origin: Point<f64, Logical> = (0.0, 0.0).into();
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        if !prepared {
            // Keep every tested edge away from the panel and dock. Files can
            // initially be taller than the nested work area, leaving its top
            // edge behind the panel rather than available for a resize grab.
            if let Some(window) = state.focused_window()
                && let Some(output) = state.outputs.first()
                && let Some(geo) = state.output_geometry(output)
            {
                let title = crate::shell::titlebar_height(&window);
                let size = window.geometry().size;
                let (min, _) = crate::shell::size_constraints(&window);
                if let Some(toplevel) = window.toplevel() {
                    toplevel.with_pending_state(|s| {
                        s.size = Some((size.w.min(geo.size.w - 220).max(min.w),
                            size.h.min(geo.size.h - 220 - title).max(min.h)).into());
                    });
                    toplevel.send_pending_configure();
                }
                if let Some(ws) = state.workspace_of(&window) {
                    state.workspaces[ws].map_element(window, geo.loc + Point::from((110, 110 + title)), false);
                }
                state.queue_redraw_all();
            }
            prepared = true;
            return TimeoutAction::ToDuration(Duration::from_millis(500));
        }
        let pointer = state.pointer.clone();
        let serial = SERIAL_COUNTER.next_serial();
        let time = smithay::backend::input::InputTime::from_millis(tick * interval_ms);
        if tick == 0 {
            target = state.focused_window();
            if let Some(window) = &target {
                initial = Some(window.geometry().size);
                let frame = state.frame_rect(window).unwrap();
                initial_loc = state.space().element_location(window);
                origin = (frame.loc.x as f64 + if left { 3.0 } else if horizontal { frame.size.w as f64 - 3.0 } else { frame.size.w as f64 / 2.0 }, frame.loc.y as f64 + if top { 3.0 } else if vertical { frame.size.h as f64 - 3.0 } else { frame.size.h as f64 / 2.0 }).into();
                let focus = state.focus_under(origin);
                pointer.motion(state, focus, &MotionEvent { location: origin, serial, time });
                state.dispatch_pointer_button(0x110, ButtonState::Pressed, time);
                tracing::info!(?initial, "resize regression: begin");
            } else {
                tracing::error!("resize regression: no app mapped");
                state.loop_signal.stop();
                return TimeoutAction::Drop;
            }
        } else if tick <= steps {
            // Repeated reversals keep 1000 samples distinct while staying
            // inside the output. End at exactly +100 for the final assertion.
            let distance = if x11_fixture && tick != steps {
                let phase = tick % 200;
                if phase <= 100 { phase as f64 } else { (200 - phase) as f64 }
            } else { tick as f64 * 100.0 / steps as f64 };
            let location = origin + Point::from((if horizontal { if left { -distance } else { distance } } else { 0.0 }, if vertical { if top { -distance } else { distance } } else { 0.0 }));
            let focus = state.focus_under(location);
            pointer.motion(state, focus, &MotionEvent { location, serial, time });
            pointer.frame(state);
        } else if tick == steps + 1 {
            state.dispatch_pointer_button(0x110, ButtonState::Released, time);
            pointer.frame(state);
        } else if tick == steps + 1 + settle_steps {
            let alive = target.as_ref().is_some_and(|w| w.alive() && state.workspace_of(w).is_some());
            let actual = target.as_ref().map(|w| w.geometry().size);
            let location = target.as_ref().and_then(|w| state.space().element_location(w));
            let anchored = location == initial_loc.map(|p| p - Point::from((if left { 100 } else { 0 }, if top { 100 } else { 0 })));
            let passed = alive && actual == initial.map(|s| (s.w + if horizontal { 100 } else { 0 }, s.h + if vertical { 100 } else { 0 }).into()) && anchored && anchor_errors == 0 && !pointer.is_grabbed();
            tracing::info!(edge, alive, ?actual, ?initial, anchored, anchor_errors, passed, "resize regression: completed");
            state.loop_signal.stop();
            return TimeoutAction::Drop;
        }
        if x11_fixture && let (Some(window), Some(initial), Some(loc)) = (&target, initial, initial_loc) {
            let size = window.geometry().size;
            let expected = loc + Point::from((if left { initial.w - size.w } else { 0 }, if top { initial.h - size.h } else { 0 }));
            if state.workspace_of(window).and_then(|ws| state.workspaces[ws].element_location(window)) != Some(expected) {
                anchor_errors += 1;
            }
        }
        tick += 1;
        TimeoutAction::ToDuration(Duration::from_millis(interval_ms as u64))
    });
}
