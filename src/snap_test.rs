//! Exercise real move grabs in a nested compositor, including their release.
use std::time::Duration;
use smithay::{
    backend::input::{ButtonState, InputTime},
    input::pointer::{ButtonEvent, MotionEvent},
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{Point, SERIAL_COUNTER},
};
use crate::state::{Lumen, WindowMode, wstate};

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_SNAP").is_none() { return; }
    let mut tick = 0;
    let mut target = None;
    // Include a move without snapping and an externally ended grab (e.g. a
    // display layout change), both of which must leave the pointer usable.
    let modes = [WindowMode::TiledLeft, WindowMode::TiledRight,
        WindowMode::Maximized, WindowMode::Floating, WindowMode::TiledRight];
    state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        if target.is_none() { target = state.focused_window(); }
        let window = target.as_ref().expect("snap regression: no app mapped");
        let pointer = state.pointer.clone();
        let output = state.outputs[0].clone();
        let geo = state.output_geometry(&output).unwrap();
        let area = state.work_area(&output);
        let case = tick / 5;
        let mode = modes[case];
        let serial = SERIAL_COUNTER.next_serial();
        let time = InputTime::now();
        match tick % 5 {
            0 => {
                state.set_window_mode(window, WindowMode::Floating);
                wstate(window).anim.set(None);
            }
            1 => {}
            2 => {
                let frame = state.frame_rect(window).unwrap();
                let location = Point::from((frame.loc.x as f64 + frame.size.w as f64 / 2.0,
                    frame.loc.y as f64 + 12.0));
                let focus = state.focus_under(location);
                pointer.motion(state, focus, &MotionEvent { location, serial, time });
                pointer.button(state, &ButtonEvent { button: 0x110, state: ButtonState::Pressed, serial, time });
                let seat = state.seat.clone();
                state.start_move(&seat, window, None);
                assert!(pointer.is_grabbed(), "snap regression: move not grabbed");
                let location = match mode {
                    WindowMode::TiledLeft => (geo.loc.x as f64 + 1.0, geo.loc.y as f64 + geo.size.h as f64 / 2.0),
                    WindowMode::TiledRight => ((geo.loc.x + geo.size.w) as f64 - 1.0, geo.loc.y as f64 + geo.size.h as f64 / 2.0),
                    WindowMode::Maximized => (geo.loc.x as f64 + geo.size.w as f64 / 2.0, geo.loc.y as f64 + 1.0),
                    _ => (geo.loc.x as f64 + geo.size.w as f64 / 2.0, geo.loc.y as f64 + geo.size.h as f64 / 2.0),
                }.into();
                pointer.motion(state, None, &MotionEvent { location, serial, time });
                pointer.frame(state);
                if case == 0 && std::env::var_os("LUMEN_TEST_SNAP_PREVIEW").is_some() {
                    let targets = [crate::shell::tile_rect(area, false), crate::shell::tile_rect(area, true), area];
                    let scale = output.current_scale().fractional_scale();
                    let started = std::time::Instant::now();
                    for i in 0..600 {
                        state.ui.set_snap_preview(Some(targets[i % targets.len()]));
                        let elements = state.ui.snap_elements(state.backend.renderer(), geo, scale);
                        assert_eq!(elements.len(), 11, "snap preview must remain complete when targets alternate");
                    }
                    tracing::info!(switches = 600, elapsed = ?started.elapsed(), "snap preview stress: complete");
                    if let Some(directory) = std::env::var_os("LUMEN_TEST_SNAP_CAPTURE_DIR") {
                        std::fs::create_dir_all(&directory).unwrap();
                        for (i, target) in targets.into_iter().enumerate() {
                            state.ui.set_snap_preview(Some(target));
                            let path = std::path::Path::new(&directory).join(format!("snap-{i}.png"));
                            crate::backend::screenshot_to(state, &output, &path).expect("snap preview capture");
                        }
                    }
                    state.ui.set_snap_preview(Some(targets[0]));
                }
                // Begin, move, and release in the same turn so host mouse
                // and configure events cannot interrupt the artificial drag.
                tracing::info!(case, ?mode, "snap regression: releasing grab");
                if case == modes.len() - 1 { state.finish_layout_grab(); }
                pointer.button(state, &ButtonEvent { button: 0x110, state: ButtonState::Released, serial, time });
                pointer.frame(state);
                assert!(!pointer.is_grabbed(), "snap regression: grab still active");
                assert_eq!(wstate(window).mode.get(), mode);
                if mode != WindowMode::Floating {
                    assert!(wstate(window).anim.get().is_some_and(|a| a.stationary && a.opacity() < 1.0),
                        "snap regression: destination must fade in on every edge");
                    assert!(state.ghosts.iter().any(|g| g.window_id == window.id()
                        && g.kind == crate::anim::GhostKind::Reconfigure),
                        "snap regression: every edge must retain its native-size ghost");
                }
                tracing::info!(case, "snap regression: grab released");
            }
            3 => {}
            _ => {
                let expected = match mode {
                    WindowMode::TiledLeft => Some(crate::shell::tile_rect(area, false)),
                    WindowMode::TiledRight => Some(crate::shell::tile_rect(area, true)),
                    WindowMode::Maximized => Some(area),
                    _ => None,
                };
                if let Some(expected) = expected {
                    assert_eq!(state.frame_rect(window), Some(expected), "snap regression: geometry after client commit");
                }
                if case == modes.len() - 1 {
                    tracing::info!(cases = modes.len(), passed = true, "snap regression: completed");
                    state.loop_signal.stop();
                    return TimeoutAction::Drop;
                }
            }
        }
        tick += 1;
        TimeoutAction::ToDuration(Duration::from_millis(300))
    }).expect("install nested snap regression");
}
