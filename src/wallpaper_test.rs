//! Opt-in GPU regression; writes only inside the private nested test directory.
use crate::{state::Lumen, ui::settings::{Page, SetHit, ToggleId}};
use smithay::{input::pointer::MotionEvent, reexports::calloop::timer::{Timer, TimeoutAction}, utils::SERIAL_COUNTER};
use std::{path::Path, time::Duration};

pub fn install(state: &mut Lumen) {
    if !matches!(state.backend, crate::backend::Backend::Winit(_))
        || std::env::var_os("LUMEN_TEST_WALLPAPER").is_none() { return; }
    assert!(std::env::var("XDG_CONFIG_HOME").unwrap_or_default().starts_with("/tmp/lumen-test-"), "use tools/test-nested.py");
    assert!(std::env::var("XDG_STATE_HOME").unwrap_or_default().starts_with("/tmp/lumen-test-"));
    let mut step = 0;
    let mut previous = None;
    let started = std::time::Instant::now();
    let _ = state.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(3)), move |_, _, state| {
        assert!(started.elapsed() < Duration::from_secs(25), "wallpaper worker timed out");
        if step > 0 && !ready(state) {
            state.queue_redraw_all();
            return TimeoutAction::ToDuration(Duration::from_millis(16));
        }
        if exercise(state, step, &mut previous).expect("wallpaper regression") {
            tracing::info!("wallpaper regression: completed passed=true");
            state.loop_signal.stop();
            return TimeoutAction::Drop;
        }
        step += 1;
        TimeoutAction::ToDuration(Duration::from_millis(16))
    });
}

fn capture(state: &mut Lumen, path: &Path) -> Result<image::RgbaImage, String> {
    let output = state.outputs[0].clone();
    let settings = state.ui.settings.take();
    let result = crate::backend::screenshot_to(state, &output, path);
    state.ui.settings = settings;
    result?;
    image::open(path).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

fn ready(state: &Lumen) -> bool {
    let output = &state.outputs[0];
    let geo = state.output_geometry(output).unwrap();
    let scale = smithay::utils::Scale::from(output.current_scale().fractional_scale());
    let size = geo.size.to_f64().to_physical(scale).to_i32_round::<i32>();
    state.wallpapers.get(&output.name()).is_some_and(|w|
        w.generation == state.wallpaper_generation && w.size == (size.w, size.h))
}

fn exercise(state: &mut Lumen, step: usize, previous: &mut Option<image::RgbaImage>) -> Result<bool, String> {
    let dir = crate::config::state_dir().join("wallpaper-regression");
    let red = dir.join("red.png");
    let blue = dir.join("blue.png");
    match step {
        0 => {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for (path, color) in [(&red, [230, 20, 30, 255]), (&blue, [20, 40, 230, 255])] {
                image::RgbaImage::from_pixel(64, 64, image::Rgba(color)).save(path).map_err(|e| e.to_string())?;
            }
            let output = state.outputs[0].clone();
            let geo = state.output_geometry(&output).unwrap();
            state.pointer.clone().motion(state, None, &MotionEvent {
                location: (geo.loc.x as f64 + 20.0, geo.loc.y as f64 + 20.0).into(),
                serial: SERIAL_COUNTER.next_serial(), time: smithay::backend::input::InputTime::now(),
            });
            state.ui.open_settings(Page::Personalization);
            state.ui.settings.as_mut().unwrap().wallpapers = vec![(None, None), (Some(red), None), (Some(blue), None)];
            state.apply_setting(SetHit::Accent(1));
            state.apply_setting(SetHit::Wallpaper(1));
        }
        1 | 2 => {
            let color = if step == 1 { [230, 20, 30, 255] } else { [20, 40, 230, 255] };
            let image = capture(state, &dir.join(format!("selected-{step}.png")))?;
            assert_eq!(image.get_pixel(image.width() / 2, image.height() / 2).0, color);
            if step == 1 {
                state.apply_setting(SetHit::Wallpaper(2));
            } else {
                // Recolouring a photo must retain decoded pixels AND the GPU cache.
                let decoded = state.theme.wallpaper.clone().unwrap();
                let generation = state.wallpaper_generation;
                state.apply_setting(SetHit::Accent(6));
                assert!(std::sync::Arc::ptr_eq(&decoded, state.theme.wallpaper.as_ref().unwrap()), "accent changes must not copy the decoded wallpaper");
                state.apply_setting(SetHit::Accent(0));
                state.apply_setting(SetHit::Toggle(ToggleId::Dark));
                assert!(std::sync::Arc::ptr_eq(&decoded, state.theme.wallpaper.as_ref().unwrap()), "appearance changes must not copy the decoded wallpaper");
                assert_eq!(generation, state.wallpaper_generation);
                assert!(ready(state));
                let accent = state.theme.palette.primary_container;
                assert!(accent.b > accent.r && accent.b > accent.g);
                let saved: crate::config::Config = toml::from_str(&std::fs::read_to_string(crate::config::Config::path()).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                assert_eq!(saved.appearance.wallpaper, Some(blue));
                state.apply_setting(SetHit::Wallpaper(0));
                state.apply_setting(SetHit::Accent(1));
            }
        }
        3 => {
            *previous = Some(capture(state, &dir.join("generated-blue.png"))?);
            state.apply_setting(SetHit::Accent(6));
            assert!(!state.wallpapers.is_empty(), "keep the old buffer while rendering");
        }
        4 => {
            let image = capture(state, &dir.join("generated-yellow.png"))?;
            assert_ne!(previous.as_ref().unwrap().as_raw(), image.as_raw());
            *previous = Some(image);
            state.apply_setting(SetHit::Toggle(ToggleId::Dark));
        }
        5 => {
            let image = capture(state, &dir.join("generated-other-mode.png"))?;
            assert_ne!(previous.as_ref().unwrap().as_raw(), image.as_raw());
            *previous = Some(image);
            // Force each request through scene assembly without yielding to the
            // completion callback. The final even toggle must win over all stale jobs.
            let start = std::time::Instant::now();
            for _ in 0..20 {
                state.apply_setting(SetHit::Toggle(ToggleId::Dark));
                let output = state.outputs[0].clone();
                let mut elements = Vec::new();
                crate::render::push_wallpaper(state, &output, &mut elements);
            }
            tracing::info!(elapsed_ms = start.elapsed().as_millis(), "wallpaper regression: 20 rapid toggles queued");
            assert!(!ready(state));
        }
        6 => {
            let image = capture(state, &dir.join("generated-latest.png"))?;
            assert_eq!(previous.as_ref().unwrap().as_raw(), image.as_raw(), "latest request wins");
            return Ok(true);
        }
        _ => unreachable!(),
    }
    Ok(false)
}
