//! Opt-in regression on a nested compositor; never touches the host's outputs.
use std::time::Duration;
use smithay::{
    output::Scale,
    reexports::calloop::timer::{Timer, TimeoutAction},
    utils::{IsAlive, Logical, Rectangle},
};
use crate::{
    state::{Lumen, WindowMode, wstate},
    ui::settings::{ChoiceId, SCALES, SetHit},
};

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_LAYOUT").is_none() { return; }
    let mut step = 0;
    let mut target = None;
    let mut expected = None;
    let mut floating_area: Option<Rectangle<i32, Logical>> = None;
    let mut detached = None;
    let mut checks = 0;
    state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        if target.is_none() { target = state.focused_window(); }
        let window = target.as_ref().expect("layout regression: no app mapped");
        assert!(window.alive() && state.workspace_of(window).is_some(), "layout regression: client lost");
        if let Some(rect) = expected.take() {
            assert_eq!(state.frame_rect(window), Some(rect), "layout regression: geometry after client commit");
            checks += 1;
        }
        if let Some(area) = floating_area.take() {
            assert!(area.contains_rect(state.frame_rect(window).unwrap()), "layout regression: floating frame offscreen");
            checks += 1;
        }
        // Exercise settings changes in every mode, waiting for real client
        // buffers between changes. Odd widths exercise fractional tile splits.
        let modes = [WindowMode::Floating, WindowMode::Maximized,
            WindowMode::TiledLeft, WindowMode::TiledRight, WindowMode::Fullscreen];
        if step < SCALES.len() * modes.len() {
            let output = state.outputs[0].clone();
            let scale_index = step % SCALES.len();
            let mode = modes[step / SCALES.len()];
            state.set_window_mode(window, mode);
            if mode == WindowMode::Floating {
                // Begin with a window beyond the newly shrunken work area.
                let ws = state.workspace_of(window).unwrap();
                state.workspaces[ws].map_element(window.clone(), (3000, 1800), false);
            }
            state.apply_setting(SetHit::Choice(ChoiceId::Scale, scale_index));
            let area = state.work_area(&output);
            let geo = state.output_geometry(&output).unwrap();
            assert_eq!(area.size.w, geo.size.w, "layout regression: cached layer width");
            assert_eq!(area.size.h, geo.size.h - crate::ui::BAR_HEIGHT, "layout regression: cached layer height");
            assert!(geo.to_f64().contains(state.pointer.current_location()), "layout regression: pointer offscreen");
            expected = match mode {
                WindowMode::Floating => None,
                WindowMode::Maximized => Some(area),
                WindowMode::TiledLeft => Some(crate::shell::tile_rect(area, false)),
                WindowMode::TiledRight => Some(crate::shell::tile_rect(area, true)),
                WindowMode::Fullscreen => Some(geo),
            };
            if mode == WindowMode::Floating { floating_area = Some(area); }
            if let Some(restore) = wstate(window).restore.get() {
                assert!(area.contains_rect(restore), "layout regression: restore offscreen");
            }
            tracing::info!(step, scale = SCALES[scale_index], ?mode, "layout regression: configured");
        } else if step == SCALES.len() * modes.len() {
            let output = state.outputs[0].clone();
            state.set_window_mode(window, WindowMode::Floating);
            state.set_window_mode(window, WindowMode::TiledRight);
            // Simulate losing the last output, keeping the live Wayland client
            // and all spaces. DRM hotplug uses these same map/unmap operations.
            for space in &mut state.workspaces { space.unmap_output(&output); }
            state.outputs.clear();
            detached = Some(output);
        } else if let Some(output) = detached.take() {
            output.change_current_state(None, None, Some(Scale::Fractional(1.75)), Some((2400, 80).into()));
            for space in &mut state.workspaces { space.map_output(&output, (2400, 80)); }
            state.outputs.push(output.clone());
            state.relayout_output(&output);
            expected = Some(crate::shell::tile_rect(state.work_area(&output), true));
        } else {
            // Restore geometry must also follow the reconnected output origin.
            let output = state.outputs[0].clone();
            state.set_window_mode(window, WindowMode::Floating);
            let restore = state.work_area(&output);
            let loc = state.frame_rect(window).unwrap().loc;
            assert!(restore.contains(loc));
            tracing::info!(checks, passed = true, "layout regression: completed");
            state.loop_signal.stop();
            return TimeoutAction::Drop;
        }
        step += 1;
        TimeoutAction::ToDuration(Duration::from_millis(400))
    }).expect("install nested layout regression");
}
