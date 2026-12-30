//! Nested-only regression for shell/client cursor ownership and stationary focus.
use smithay::{
    input::pointer::{CursorIcon, CursorImageStatus, MotionEvent},
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{Point, SERIAL_COUNTER},
};
use std::time::Duration;
use crate::state::{Lumen, wstate};

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_CURSOR").is_none()
    {
        return;
    }
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), |_, _, state| {
        let passed = exercise(state);
        tracing::info!(passed, "cursor regression: completed");
        state.loop_signal.stop();
        TimeoutAction::Drop
    });
}

fn exercise(state: &mut Lumen) -> bool {
    let Some(window) = state.focused_window() else { return false };
    let Some(ws) = state.workspace_of(&window) else { return false };
    wstate(&window).anim.set(None);
    state.workspaces[ws].map_element(window.clone(), (150, 180), false);
    let Some(frame) = state.frame_rect(&window) else { return false };
    let pointer = state.pointer.clone();
    let border = (frame.loc.x as f64 + 2.0, frame.loc.y as f64 + 100.0).into();
    let time = smithay::backend::input::InputTime::from_millis(1);
    let focus = state.focus_under(border);
    pointer.motion(state, focus, &MotionEvent {
        location: border, serial: SERIAL_COUNTER.next_serial(), time,
    });
    // Simulate a late client shape request: it must not override the shell edge.
    state.cursor_status = CursorImageStatus::Named(CursorIcon::Text);
    state.refresh_pointer_focus();
    let border_ok = state.shell_cursor == Some(CursorIcon::WResize)
        && pointer.current_focus().is_none();

    // Move the window under a stationary mouse. No physical pointer event is
    // sent: housekeeping must clear the shell cursor and enter the client.
    state.workspaces[ws].map_element(window.clone(), (50, 180), false);
    state.refresh_pointer_focus();
    let stationary_ok = state.shell_cursor.is_none()
        && pointer.current_focus().is_some()
        && state.cursor_status == CursorImageStatus::default_named();

    // A client's requested I-beam remains intact on subsequent idle refreshes.
    state.cursor_status = CursorImageStatus::Named(CursorIcon::Text);
    state.refresh_pointer_focus();
    let client_ok = state.cursor_status == CursorImageStatus::Named(CursorIcon::Text);

    // Re-enter through the actual border, then move into the content. Files
    // never sets its own cursor, so it must receive the default arrow.
    let frame = state.frame_rect(&window).unwrap();
    for (index, pos) in [
        Point::from((frame.loc.x as f64 + 2.0, frame.loc.y as f64 + 100.0)),
        Point::from((frame.loc.x as f64 + 100.0, frame.loc.y as f64 + 100.0)),
    ].into_iter().enumerate() {
        let focus = state.focus_under(pos);
        pointer.motion(state, focus, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        if index == 0 && state.shell_cursor != Some(CursorIcon::WResize) { return false; }
    }
    let reentry_ok = state.shell_cursor.is_none()
        && state.cursor_status == CursorImageStatus::default_named();
    tracing::info!(border_ok, stationary_ok, client_ok, reentry_ok, "cursor regression: assertions");
    border_ok && stationary_ok && client_ok && reentry_ok
}
