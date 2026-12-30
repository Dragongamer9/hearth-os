//! Opt-in private nested regression for mode transitions and actual move grabs.
use std::time::Duration;
use smithay::{
    backend::input::{ButtonState, InputTime},
    input::pointer::MotionEvent,
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
};
use crate::state::{Lumen, WindowMode, wstate};

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_ANIM").is_none() { return; }
    let mut step = 0;
    let mut case = 0;
    let mut passed = true;
    let mut float = None;
    let mut pointer_origin: Point<f64, Logical> = (0.0, 0.0).into();
    let mut fx = 0.0;
    let mut grab_y = 0.0;
    let late = std::env::var("LUMEN_ANIM_DELAY_MS").ok().and_then(|v| v.parse::<u64>().ok()).is_some_and(|ms| ms > 350);
    let mut checked_late = false;
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        let Some(window) = state.focused_window() else {
            tracing::error!("animation regression: no window");
            state.loop_signal.stop();
            return TimeoutAction::Drop;
        };
        let st = wstate(&window);
        let frame = state.frame_rect(&window).unwrap();
        let mode = [WindowMode::Maximized, WindowMode::TiledLeft, WindowMode::TiledRight][case];
        let mut delay = 1000;
        let mut ok = true;
        match step {
            0 => {
                float = Some(frame);
                state.set_window_mode(&window, mode);
            }
            1 => {
                state.set_window_mode(&window, WindowMode::Floating);
                ok = st.anim.get().is_some_and(|a| a.stationary && a.to == float.map(|r| r.to_f64()))
                    && state.ghosts.iter().any(|g| g.window_id == window.id()
                        && g.kind == crate::anim::GhostKind::Reconfigure && g.from.size == frame.size.to_f64());
                delay = 65;
            }
            2 => {
                ok = st.anim.get().is_some_and(|a| {
                    let shown = a.shown(frame.to_f64());
                    shown.size == frame.size.to_f64()
                });
                ok &= state.ghosts.iter().filter(|g| g.window_id == window.id())
                    .all(|g| g.kind == crate::anim::GhostKind::Reconfigure);
                delay = 280;
            }
            3 => {
                if !checked_late {
                    if late {
                        let bounded = st.anim.get().is_none()
                            && !state.ghosts.iter().any(|g| g.window_id == window.id() && !g.done());
                        tracing::info!(case, bounded, "animation regression: late buffer cannot prolong ghost");
                        passed &= bounded;
                    }
                    checked_late = true;
                    return TimeoutAction::ToDuration(Duration::from_millis(720));
                }
                ok = frame == float.unwrap() && st.anim.get().is_none();
                state.set_window_mode(&window, mode);
            }
            4 => {
                fx = 0.37;
                grab_y = 12.0;
                pointer_origin = (frame.loc.x as f64 + frame.size.w as f64 * fx, frame.loc.y as f64 + grab_y).into();
                motion(state, pointer_origin);
                let seat = state.seat.clone();
                state.start_move(&seat, &window, None);
                ok = state.pointer.is_grabbed() && st.anim.get().is_some_and(|a| a.stationary);
                delay = 20;
            }
            5..=10 => {
                let pos = pointer_origin + Point::from(((step - 4) as f64 * 13.0, (step - 4) as f64 * 5.0));
                motion(state, pos);
                let actual = state.frame_rect(&window).unwrap().to_f64();
                ok = st.anim.get().is_some_and(|a| {
                    let shown = a.shown(actual);
                    let target = a.to.unwrap();
                    shown.size == actual.size
                        && (target.loc.x + target.size.w * fx - pos.x).abs() <= 1.1
                        && (target.loc.y + grab_y - pos.y).abs() <= 1.1
                });
                if step == 10 {
                    state.dispatch_pointer_button(0x110, ButtonState::Released, InputTime::from_millis(500));
                    float = st.anim.get().and_then(|a| a.to).map(|r| r.to_i32_round());
                } else { delay = 20; }
            }
            11 => {
                ok = !state.pointer.is_grabbed() && st.anim.get().is_none() && Some(frame) == float;
                if case < 2 {
                    case += 1;
                    step = 0;
                    checked_late = false;
                    passed &= ok;
                    return TimeoutAction::ToDuration(Duration::from_millis(20));
                }
                state.set_window_mode(&window, WindowMode::Maximized);
            }
            12 => {
                state.set_window_mode(&window, WindowMode::Floating);
                delay = 60;
            }
            13 => {
                let before = transition_origin(state, &window, frame);
                state.set_window_mode(&window, WindowMode::Maximized);
                ok = st.restore.get() == float && st.anim.get().is_some_and(|a| close(a.from, before));
                delay = 60;
            }
            14 => {
                let before = transition_origin(state, &window, frame);
                state.set_window_mode(&window, WindowMode::Floating);
                ok = st.anim.get().is_some_and(|a| close(a.from, before) && a.to == float.map(|r| r.to_f64()));
            }
            15 => {
                ok = Some(frame) == float && st.anim.get().is_none();
                state.set_window_mode(&window, WindowMode::Maximized);
                crate::ui::set_animations(false);
                state.set_window_mode(&window, WindowMode::Floating);
                ok &= st.anim.get().is_none();
            }
            16 => {
                crate::ui::set_animations(true);
                state.minimize_window(&window);
                ok = state.ghosts.iter().any(|g| g.window_id == window.id()
                    && g.kind == crate::anim::GhostKind::Minimize);
                state.unminimize_window(&window);
                ok &= st.anim.get().is_some_and(|a| a.shown(frame.to_f64()).size == frame.size.to_f64());
            }
            17 => {
                state.set_window_mode(&window, WindowMode::Maximized);
                let visible = state.ghosts.iter().find(|g| g.window_id == window.id()).map(|g| g.from);
                state.set_window_mode(&window, WindowMode::Floating);
                ok = visible.is_some() && state.ghosts.iter().find(|g| g.window_id == window.id())
                    .map(|g| g.from) == visible;
            }
            18 => state.set_window_mode(&window, WindowMode::TiledLeft),
            19 => {
                let output = state.outputs[0].clone();
                let area = state.work_area(&output);
                let same_size = crate::shell::tile_rect(area, false).size == crate::shell::tile_rect(area, true).size;
                state.set_window_mode(&window, WindowMode::TiledRight);
                ok = st.anim.get().is_some_and(|a| !same_size || a.start.is_some());
            }
            20 => state.set_window_mode(&window, WindowMode::Floating),
            _ => {
                passed &= Some(frame) == float && st.anim.get().is_none();
                tracing::info!(passed, "animation regression: completed");
                state.loop_signal.stop();
                return TimeoutAction::Drop;
            }
        }
        tracing::info!(case, step, ok, ?frame, "animation regression: assertion");
        passed &= ok;
        step += 1;
        TimeoutAction::ToDuration(Duration::from_millis(delay))
    });
}

fn motion(state: &mut Lumen, location: Point<f64, Logical>) {
    let pointer = state.pointer.clone();
    let focus = state.focus_under(location);
    pointer.motion(state, focus, &MotionEvent { location, serial: SERIAL_COUNTER.next_serial(), time: InputTime::from_millis(100) });
    pointer.frame(state);
}

fn transition_origin(state: &Lumen, window: &smithay::desktop::Window, frame: Rectangle<i32, Logical>) -> Rectangle<f64, Logical> {
    let animation = wstate(window).anim.get().unwrap();
    if animation.start.is_none()
        && let Some(ghost) = state.ghosts.iter().find(|g| g.window_id == window.id()
            && g.kind == crate::anim::GhostKind::Reconfigure) {
        // An interrupted late redraw retains the existing snapshot, rather
        // than recapturing the live buffer at a different mapping.
        return ghost.from;
    }
    animation.shown(frame.to_f64())
}

fn close(a: Rectangle<f64, Logical>, b: Rectangle<f64, Logical>) -> bool {
    (a.loc.x - b.loc.x).abs() < 2.0 && (a.loc.y - b.loc.y).abs() < 2.0
        && (a.size.w - b.size.w).abs() < 2.0 && (a.size.h - b.size.h).abs() < 2.0
}
